// Copyright © 2026 9hao.maker. See LICENSE.txt.
mod input;
#[path = "../../common/log.rs"]
mod log;
#[path = "../../common/network.rs"]
mod network;
#[path = "../../common/server.rs"]
mod server;
use qrcode::{Color, EcLevel, QrCode};
use rand::Rng;
use serde_json::json;
use std::{
    ffi::{CStr, CString, c_char},
    fs,
    io::{self, Write},
    path::Path,
    sync::{Arc, OnceLock, atomic::Ordering},
};

struct Service {
    hub: Arc<server::Hub>,
    _runtime: tokio::runtime::Runtime,
    _lock: fs::File,
}
static SERVICE: OnceLock<Service> = OnceLock::new();

fn pairing(home: &Path) -> io::Result<(fs::File, String)> {
    fs::create_dir_all(home)?;
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(home.join("running.lock"))?;
    lock.try_lock()?;
    let path = home.join("pairing.txt");
    if !path.try_exists()? {
        let mut opts = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.write(true).create_new(true).open(&path)?;
        write!(
            file,
            "{:012}",
            rand::rng().random_range(0u64..1_000_000_000_000)
        )?;
    }
    let pin = fs::read_to_string(path)?.trim().to_owned();
    if pin.len() != 12 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "配对文件格式有误，已保留原文件",
        ));
    }
    Ok((lock, pin))
}
fn start(home: &str, resources: &str, name: &str) -> io::Result<()> {
    log::init(Path::new(home));
    log::info(
        "startup",
        &format!("novmic Lite {} starting on macOS", env!("CARGO_PKG_VERSION")),
    );
    let apk = Path::new(resources).join(server::APK);
    if !apk.is_file() {
        log::error("startup", "bundled Android package is missing");
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "缺少内置安卓包，请重新复制完整应用",
        ));
    }
    let (lock, pin) = match pairing(Path::new(home)) {
        Ok(value) => value,
        Err(error) => {
            if error.kind() == io::ErrorKind::InvalidData {
                log::error("startup", "pairing file format is invalid");
            } else {
                log::error(
                    "startup",
                    &format!("pairing initialization failed: {}", error.kind()),
                );
            }
            return Err(error);
        }
    };
    let hub = Arc::new(server::Hub::new(
        pin,
        name.chars().take(48).collect(),
        "macOS",
        apk,
    ));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    rt.spawn(server::serve(hub.clone()));
    log::info("startup", "service started");
    SERVICE
        .set(Service {
            hub,
            _runtime: rt,
            _lock: lock,
        })
        .map_err(|_| {
            log::warn("startup", "another instance is already running");
            io::Error::other("已经运行")
        })
}
fn string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("未知错误").expect("literal has no NUL"))
        .into_raw()
}
// AppKit passes non-null UTF-8 strings valid for this call and frees results with nm_free.
#[unsafe(no_mangle)]
unsafe extern "C" fn nm_start(
    home: *const c_char,
    resources: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    let read = |p: *const c_char| {
        if p.is_null() {
            std::borrow::Cow::Borrowed("")
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy()
        }
    };
    match start(&read(home), &read(resources), &read(name)) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => {
            log::error("startup", &format!("failed: {e}"));
            string(e.to_string())
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn nm_free(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) })
    }
}
fn snapshot(h: &server::Hub, selection: usize, mode: u8) -> String {
    let ips = h.ips.lock().unwrap().clone();
    let mut state = json!({
        "count": ips.len(),
        "online": h.online.load(Ordering::Relaxed),
        "ips": ips.iter().map(|ip| ip.to_string()).collect::<Vec<_>>()
    });
    if !ips.is_empty() {
        let ip = ips[selection % ips.len()];
        let address = format!("{ip}:{}", server::PORT);
        state["address"] = json!(address);
        if mode != 0 {
            let data = if mode == 1 {
                state["pin"] = json!(h.pin);
                h.pairing_payload(ip)
            } else {
                format!("http://{address}/{}", server::APK)
            };
            if let Ok(qr) = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::L) {
                state["width"] = json!(qr.width());
                let bits: String = qr
                    .to_colors()
                    .iter()
                    .map(|c| if *c == Color::Dark { '1' } else { '0' })
                    .collect();
                state["bits"] = json!(bits);
                if mode == 2 {
                    state["url"] = json!(data);
                }
            }
        }
    }
    state.to_string()
}
#[unsafe(no_mangle)]
extern "C" fn nm_state(selection: usize, mode: u8) -> *mut c_char {
    match SERVICE.get() {
        Some(service) => string(snapshot(&service.hub, selection, mode)),
        None => std::ptr::null_mut(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    #[test]
    fn pairing_and_download_are_separate() {
        let h = server::Hub::new(
            "012345678901".into(),
            "测试 Mac".into(),
            "macOS",
            server::APK.into(),
        );
        let state = |mode| serde_json::from_str::<Value>(&snapshot(&h, 1, mode)).unwrap();
        assert!(state(1)["bits"].is_null());
        *h.ips.lock().unwrap() = vec!["10.0.0.1".parse().unwrap(), "192.168.1.5".parse().unwrap()];
        let pair = state(1);
        let download = state(2);
        assert_eq!(pair["pin"], h.pin);
        assert_eq!(pair["address"], "192.168.1.5:9757");
        assert_eq!(
            pair["bits"].as_str().unwrap().len(),
            (pair["width"].as_u64().unwrap() as usize).pow(2)
        );
        assert_eq!(
            download["url"],
            format!("http://192.168.1.5:9757/{}", server::APK)
        );
        assert!(download["pin"].is_null() && state(0)["pin"].is_null());
    }
    #[test]
    fn pairing_is_persistent_and_exclusive() {
        let dir = std::env::temp_dir().join(format!("novmic-test-{}", rand::random::<u64>()));
        let (lock, pin) = pairing(&dir).unwrap();
        assert!(pairing(&dir).is_err());
        drop(lock);
        assert_eq!(pin, pairing(&dir).unwrap().1);
        let file = dir.join("pairing.txt");
        fs::write(&file, "invalid").unwrap();
        assert!(pairing(&dir).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "invalid");
        fs::remove_file(file).unwrap();
        fs::remove_file(dir.join("running.lock")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
