// Copyright © 2026 9hao.maker. See LICENSE.txt.
#![windows_subsystem = "windows"]
mod input;
#[path = "../../common/log.rs"]
mod log;
mod network;
mod server;
mod ui;
use rand::Rng;
use std::{env, fs, path::PathBuf, sync::Arc};
use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let home =
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("找不到本地配置目录")?).join("novmic-lite");
    fs::create_dir_all(&home)?;
    log::init(&home);
    log::info(
        "startup",
        &format!("novmic Lite {} starting on Windows", env!("CARGO_PKG_VERSION")),
    );
    unsafe {
        let lock = CreateMutexW(
            std::ptr::null(),
            0,
            wide("Local\\NovmicLiteDesktop").as_ptr(),
        );
        if lock.is_null() {
            log::error("startup", "instance lock creation failed");
            return Err(std::io::Error::last_os_error().into());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            log::warn("startup", "another instance is already running");
            return Err("novmic Lite 已在运行，请从托盘打开或先退出旧版本。".into());
        }
    }
    let file = home.join("pairing.txt");
    if !file.try_exists()? {
        fs::write(
            &file,
            format!("{:012}", rand::rng().random_range(0u64..1_000_000_000_000)),
        )?;
    }
    let mut pin = fs::read_to_string(&file)?.trim().to_owned();
    if pin.len() != 12 || !pin.bytes().all(|c| c.is_ascii_digit()) {
        let backup = file.with_extension(format!("txt.bak-{}", rand::random::<u64>()));
        let _ = fs::rename(&file, backup);
        pin = format!("{:012}", rand::rng().random_range(0u64..1_000_000_000_000));
        fs::write(&file, &pin)?;
        log::warn("startup", "pairing file was invalid and regenerated");
    }
    let apk = env::current_exe()?.with_file_name(server::APK);
    if !apk.is_file() {
        return Err("缺少内置安卓包，请重新复制完整应用。".into());
    }
    let hub = Arc::new(server::Hub::new(
        pin,
        env::var("COMPUTERNAME").unwrap_or("Windows".into()),
        "Windows",
        apk,
    ));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    rt.spawn(server::serve(hub.clone()));
    ui::show(hub, &home)?;
    log::info("startup", "exiting");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        log::error("startup", &format!("failed: {e}"));
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                wide(&e.to_string()).as_ptr(),
                wide("novmic Lite").as_ptr(),
                MB_ICONWARNING,
            );
        }
    }
}
