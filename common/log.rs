// Copyright © 2026 9hao.maker. See LICENSE.txt.
//! Small, dependency-free diagnostic log shared by the Windows and macOS apps.
//!
//! Only lifecycle, network, pairing and delivery metadata are written here.
//! Never pass message content, clipboard text, pairing codes, nonces or proofs.
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 512 * 1024;
const MAX_BACKUPS: u8 = 2;
const FILE_NAME: &str = "novmic-lite.log";
static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

/// Directory where the active log files live. UI code can use the same path.
pub fn directory(home: &Path) -> PathBuf {
    home.join("logs")
}

/// Path of the active log file. UI code can use the same path.
#[allow(dead_code)]
pub fn file(home: &Path) -> PathBuf {
    directory(home).join(FILE_NAME)
}

/// Enables file logging. Safe to call more than once; failures disable logging.
pub fn init(home: &Path) {
    if LOG_DIR.get().is_some() {
        return;
    }
    let dir = directory(home);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = LOG_DIR.set(dir);
}

pub fn info(tag: &str, message: &str) {
    write("INFO", tag, message);
}
pub fn warn(tag: &str, message: &str) {
    write("WARN", tag, message);
}
pub fn error(tag: &str, message: &str) {
    write("ERROR", tag, message);
}

fn write(level: &str, tag: &str, message: &str) {
    let Some(dir) = LOG_DIR.get() else {
        return;
    };
    let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ = append(dir, level, tag, message);
}

fn append(dir: &Path, level: &str, tag: &str, message: &str) -> std::io::Result<()> {
    let path = dir.join(FILE_NAME);
    if fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        rotate(dir);
    }
    let line = format!(
        "{} [{}] [{}] {}\n",
        timestamp(),
        level,
        tag,
        redact(message)
    );
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    file.flush()
}

fn rotate(dir: &Path) {
    let active = dir.join(FILE_NAME);
    for index in (1..=MAX_BACKUPS).rev() {
        let target = dir.join(format!("{FILE_NAME}.{index}"));
        let source = if index == 1 {
            active.clone()
        } else {
            dir.join(format!("{FILE_NAME}.{}", index - 1))
        };
        if source.exists() {
            if index == MAX_BACKUPS {
                let _ = fs::remove_file(&target);
            }
            let _ = fs::rename(&source, &target);
        }
    }
}

/// Keep log lines single-line and remove values that must never be persisted
/// even if a caller accidentally includes them.
pub fn redact(input: &str) -> String {
    let mut output = String::with_capacity(input.len().min(600));
    let bytes = input.as_bytes();
    let is_hex = |byte: u8| byte.is_ascii_hexdigit();
    let is_digit = |byte: u8| byte.is_ascii_digit();
    let mut index = 0;
    while index < bytes.len() {
        if output.chars().count() >= 600 {
            output.push('…');
            break;
        }
        let rest = &bytes[index..];
        let digit_run = rest.iter().take_while(|byte| is_digit(**byte)).count();
        if digit_run == 12
            && (index == 0 || !is_digit(bytes[index - 1]))
            && (index + 12 == bytes.len() || !is_digit(bytes[index + 12]))
        {
            output.push_str("[redacted]");
            index += 12;
            continue;
        }
        let hex_run = rest.iter().take_while(|byte| is_hex(**byte)).count();
        if hex_run >= 16
            && (index == 0 || !is_hex(bytes[index - 1]))
            && (index + hex_run == bytes.len() || !is_hex(bytes[index + hex_run]))
        {
            output.push_str("[redacted]");
            index += hex_run;
            continue;
        }
        let ch = input[index..].chars().next().unwrap();
        if ch == '\r' || ch == '\n' {
            output.push(' ');
        } else if !ch.is_control() {
            output.push(ch);
        }
        index += ch.len_utf8();
        if output.chars().count() >= 600 {
            output.push('…');
            break;
        }
    }
    output
}

fn timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = elapsed.as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3600;
    let minute = (day_seconds % 3600) / 60;
    let second = day_seconds % 60;
    format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
        elapsed.subsec_millis()
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + if month <= 2 { 1 } else { 0 }, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_codes_and_secrets() {
        let input = "peer=192.168.1.5 code=123456789012 nonce=0123456789abcdef0123456789abcdef";
        let line = redact(input);
        assert!(!line.contains("123456789012"));
        assert!(!line.contains("0123456789abcdef"));
        assert!(line.contains("192.168.1.5"));
        assert!(line.contains("[redacted]"));
    }

    #[test]
    fn redacts_newlines_and_limits_length() {
        let line = redact(&format!("a\nb\r{}", "x".repeat(1000)));
        assert!(!line.contains('\n') && !line.contains('\r'));
        assert!(line.chars().count() <= 601);
    }

    #[test]
    fn append_and_rotate() {
        let dir = std::env::temp_dir().join(format!("novmic-log-test-{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        append(&dir, "INFO", "test", "first line").unwrap();
        let text = fs::read_to_string(dir.join(FILE_NAME)).unwrap();
        assert!(text.contains("[INFO] [test] first line"));
        assert!(text.ends_with('\n'));
        fs::write(dir.join(FILE_NAME), vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&dir, "WARN", "test", "after rotate").unwrap();
        assert!(dir.join(format!("{FILE_NAME}.1")).exists());
        assert!(fs::read_to_string(dir.join(FILE_NAME)).unwrap().contains("after rotate"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn timestamps_are_utc() {
        let stamp = timestamp();
        assert_eq!(stamp.len(), 24);
        assert!(stamp.ends_with('Z'));
    }
}
