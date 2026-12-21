// Copyright © 2026 9hao.maker. See LICENSE.txt.
use std::{
    ptr,
    sync::{Mutex, OnceLock},
    thread,
};
use windows_sys::Win32::{
    Foundation::GlobalFree,
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
            GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow},
};

include!("../../common/delivery.rs");

const CF_UNICODETEXT: u32 = 13;
const CF_TEXT: u32 = 1;
const CF_OEMTEXT: u32 = 7;
const MAX_CLIPBOARD_BYTES: usize = 64 * 1024 * 1024;
const RESTORE_DELAY_MS: u64 = 450;

struct PendingClipboard {
    token: u64,
    seq: u32,
    backup: Vec<(u32, Vec<u8>)>,
}

struct ClipboardState {
    next_token: u64,
    pending: Option<PendingClipboard>,
}

fn clipboard_state() -> &'static Mutex<ClipboardState> {
    static STATE: OnceLock<Mutex<ClipboardState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(ClipboardState {
            next_token: 0,
            pending: None,
        })
    })
}

fn has_newline(s: &str) -> bool {
    s.contains(['\r', '\n'])
}

fn normalize_crlf(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push_str("\r\n");
        } else if c == '\n' {
            out.push_str("\r\n");
        } else {
            out.push(c);
        }
    }
    out
}

fn delete_count(s: &str) -> usize {
    let mut count = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' && chars.peek() == Some(&'\n') {
            chars.next();
        }
        count += 1;
    }
    count
}

fn target() -> usize {
    unsafe { GetForegroundWindow() as usize }
}

fn modifiers_clear() -> bool {
    unsafe {
        [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .all(|k| GetAsyncKeyState(*k as i32) >= 0)
    }
}

fn send_events(seq: &[INPUT]) -> bool {
    if seq.is_empty() {
        return true;
    }
    for batch in seq.chunks(64) {
        let sent = unsafe {
            SendInput(batch.len() as u32, batch.as_ptr(), size_of::<INPUT>() as i32)
        };
        if sent != batch.len() as u32 {
            return false;
        }
        if seq.len() > batch.len() {
            thread::sleep(Duration::from_millis(1));
        }
    }
    true
}

fn push_key(seq: &mut Vec<INPUT>, vk: u16, scan: u16, flags: u32) {
    seq.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    });
}

fn build_inputs(clear: bool, back: usize, text: &str, enter: bool) -> Vec<INPUT> {
    let mut seq = Vec::new();
    if clear {
        push_key(&mut seq, VK_CONTROL, 0, 0);
        push_key(&mut seq, VK_A, 0, 0);
        push_key(&mut seq, VK_A, 0, KEYEVENTF_KEYUP);
        push_key(&mut seq, VK_CONTROL, 0, KEYEVENTF_KEYUP);
    }
    for _ in 0..back {
        push_key(&mut seq, VK_BACK, 0, 0);
        push_key(&mut seq, VK_BACK, 0, KEYEVENTF_KEYUP);
    }
    let mut buf = [0u16; 2];
    for c in text.chars() {
        for &unit in c.encode_utf16(&mut buf).iter() {
            push_key(&mut seq, 0, unit, KEYEVENTF_UNICODE);
            push_key(&mut seq, 0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
        }
    }
    if enter {
        push_key(&mut seq, VK_RETURN, 0, 0);
        push_key(&mut seq, VK_RETURN, 0, KEYEVENTF_KEYUP);
    }
    seq
}

fn build_paste_inputs() -> Vec<INPUT> {
    let mut seq = Vec::new();
    push_key(&mut seq, VK_CONTROL, 0, 0);
    push_key(&mut seq, VK_V, 0, 0);
    push_key(&mut seq, VK_V, 0, KEYEVENTF_KEYUP);
    push_key(&mut seq, VK_CONTROL, 0, KEYEVENTF_KEYUP);
    seq
}

fn build_enter_inputs() -> Vec<INPUT> {
    let mut seq = Vec::new();
    push_key(&mut seq, VK_RETURN, 0, 0);
    push_key(&mut seq, VK_RETURN, 0, KEYEVENTF_KEYUP);
    seq
}

fn is_copyable_format(fmt: u32) -> bool {
    // Skip GDI handles and owner-display pseudo-formats that cannot be duplicated as HGLOBAL bytes.
    !matches!(
        fmt,
        2 | 3 | 9 | 14 | 0x80 | 0x81 | 0x82 | 0x83 | 0x8E
    )
}

unsafe fn open_clipboard_retry() -> bool {
    for attempt in 0..6 {
        if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
            return true;
        }
        if attempt < 5 {
            thread::sleep(Duration::from_millis(15));
        }
    }
    false
}

unsafe fn snapshot_clipboard() -> Vec<(u32, Vec<u8>)> {
    let mut items = Vec::new();
    let mut has_unicode = false;
    let mut fmt = 0u32;
    loop {
        fmt = unsafe { EnumClipboardFormats(fmt) };
        if fmt == 0 {
            break;
        }
        if fmt == CF_UNICODETEXT {
            has_unicode = true;
            break;
        }
    }
    fmt = 0;
    loop {
        fmt = unsafe { EnumClipboardFormats(fmt) };
        if fmt == 0 {
            break;
        }
        if !is_copyable_format(fmt) {
            continue;
        }
        if has_unicode && (fmt == CF_TEXT || fmt == CF_OEMTEXT) {
            continue;
        }
        let handle = unsafe { GetClipboardData(fmt) };
        if handle.is_null() {
            continue;
        }
        let size = unsafe { GlobalSize(handle) };
        if size == 0 || size > MAX_CLIPBOARD_BYTES {
            continue;
        }
        let ptr = unsafe { GlobalLock(handle) } as *const u8;
        if ptr.is_null() {
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
        unsafe { GlobalUnlock(handle) };
        items.push((fmt, bytes));
    }
    items
}

unsafe fn set_clipboard_bytes(fmt: u32, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let block = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
    if block.is_null() {
        return false;
    }
    let dst = unsafe { GlobalLock(block) } as *mut u8;
    if dst.is_null() {
        unsafe { GlobalFree(block) };
        return false;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        GlobalUnlock(block);
    }
    if unsafe { SetClipboardData(fmt, block) }.is_null() {
        unsafe { GlobalFree(block) };
        return false;
    }
    true
}

fn register_format(name: &str) -> u32 {
    let mut wide: Vec<u16> = name.encode_utf16().collect();
    wide.push(0);
    unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
}

unsafe fn write_clipboard_text(text: &str) -> bool {
    let normalized = normalize_crlf(text);
    let mut utf16: Vec<u16> = normalized.encode_utf16().collect();
    utf16.push(0);
    let bytes = unsafe {
        std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2)
    };
    if unsafe { EmptyClipboard() } == 0 {
        return false;
    }
    if !unsafe { set_clipboard_bytes(CF_UNICODETEXT, bytes) } {
        return false;
    }
    // Hint Windows 10/11 Clipboard History & cloud sync not to store transient paste payloads.
    for name in [
        "CanIncludeInClipboardHistory",
        "CanUploadToCloudClipboard",
    ] {
        let fmt = register_format(name);
        if fmt != 0 {
            let zero = 0u32.to_le_bytes();
            unsafe {
                let _ = set_clipboard_bytes(fmt, &zero);
            }
        }
    }
    let exclude = register_format("ExcludeClipboardContentFromMonitorProcessing");
    if exclude != 0 {
        let one = 1u32.to_le_bytes();
        unsafe {
            let _ = set_clipboard_bytes(exclude, &one);
        }
    }
    true
}

fn restore_clipboard(token: u64) {
    let backup = {
        let Ok(mut state) = clipboard_state().lock() else {
            return;
        };
        let Some(ref pending) = state.pending else {
            return;
        };
        if pending.token != token {
            return;
        }
        let current_seq = unsafe { GetClipboardSequenceNumber() };
        if current_seq != pending.seq {
            // User copied something new while the paste was settling; preserve their new clipboard.
            state.pending = None;
            return;
        }
        state.pending.take().map(|p| (p.seq, p.backup))
    };
    let Some((expected_seq, items)) = backup else {
        return;
    };
    if !unsafe { open_clipboard_retry() } {
        return;
    }
    if unsafe { GetClipboardSequenceNumber() } == expected_seq && unsafe { EmptyClipboard() } != 0 {
        for (fmt, bytes) in items {
            unsafe {
                let _ = set_clipboard_bytes(fmt, &bytes);
            }
        }
    }
    unsafe { CloseClipboard() };
}

fn write_multiline(hwnd: usize, clear: bool, back: usize, text: &str, enter: bool) -> bool {
    if hwnd == 0 || hwnd != target() || !modifiers_clear() {
        return false;
    }
    if !unsafe { open_clipboard_retry() } {
        return false;
    }
    let token_opt = (|| {
        let mut state = clipboard_state().lock().ok()?;
        let cur_seq = unsafe { GetClipboardSequenceNumber() };
        let backup = match state.pending.take() {
            Some(prev) if prev.seq == cur_seq => prev.backup,
            _ => unsafe { snapshot_clipboard() },
        };
        if !unsafe { write_clipboard_text(text) } {
            // Attempt immediate rollback if we emptied the clipboard before failing.
            let _ = unsafe { EmptyClipboard() };
            for (fmt, bytes) in backup {
                unsafe {
                    let _ = set_clipboard_bytes(fmt, &bytes);
                }
            }
            return None;
        }
        let written_seq = unsafe { GetClipboardSequenceNumber() };
        state.next_token = state.next_token.wrapping_add(1).max(1);
        let token = state.next_token;
        state.pending = Some(PendingClipboard {
            token,
            seq: written_seq,
            backup,
        });
        Some(token)
    })();
    unsafe { CloseClipboard() };

    let Some(token) = token_opt else {
        return false;
    };

    if (clear || back > 0)
        && (hwnd != target()
            || !modifiers_clear()
            || !send_events(&build_inputs(clear, back, "", false)))
    {
        restore_clipboard(token);
        return false;
    }
    if clear || back > 0 {
        thread::sleep(Duration::from_millis(25));
    }

    if hwnd != target() || !modifiers_clear() || !send_events(&build_paste_inputs()) {
        restore_clipboard(token);
        return false;
    }

    if enter {
        thread::sleep(Duration::from_millis(80));
        if hwnd != target() || !modifiers_clear() || !send_events(&build_enter_inputs()) {
            schedule_restore(token);
            return false;
        }
    }

    schedule_restore(token);
    true
}

fn schedule_restore(token: u64) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(RESTORE_DELAY_MS));
        restore_clipboard(token);
    });
}

fn write(hwnd: usize, clear: bool, back: usize, text: &str, enter: bool) -> bool {
    if has_newline(text) {
        return write_multiline(hwnd, clear, back, text, enter);
    }
    let seq = build_inputs(clear, back, text, enter);
    hwnd != 0 && hwnd == target() && !seq.is_empty() && modifiers_clear() && send_events(&seq)
}

#[cfg(test)]
mod input_tests {
    use super::*;

    fn summarize(events: &[INPUT]) -> Vec<(u16, u16, u32)> {
        events
            .iter()
            .map(|e| unsafe {
                (
                    e.Anonymous.ki.wVk,
                    e.Anonymous.ki.wScan,
                    e.Anonymous.ki.dwFlags,
                )
            })
            .collect()
    }

    #[test]
    fn normalize_crlf_and_delete_count() {
        assert_eq!(normalize_crlf("a\nb\rc\r\nd"), "a\r\nb\r\nc\r\nd");
        assert_eq!(normalize_crlf("单行文字"), "单行文字");
        assert_eq!(delete_count("第一行\r\n第二行\n第三行"), 11);
        assert_eq!(delete_count("一\r二\n三"), 5);
        assert!(has_newline("a\nb"));
        assert!(has_newline("a\rb"));
        assert!(!has_newline("单行文字"));
    }

    #[test]
    fn paste_inputs_emit_ctrl_v_without_inline_enter() {
        assert_eq!(
            summarize(&build_paste_inputs()),
            vec![
                (VK_CONTROL, 0, 0),
                (VK_V, 0, 0),
                (VK_V, 0, KEYEVENTF_KEYUP),
                (VK_CONTROL, 0, KEYEVENTF_KEYUP),
            ]
        );
        assert_eq!(
            summarize(&build_enter_inputs()),
            vec![(VK_RETURN, 0, 0), (VK_RETURN, 0, KEYEVENTF_KEYUP)]
        );
        assert_eq!(
            summarize(&build_inputs(false, 2, "", false)),
            vec![
                (VK_BACK, 0, 0),
                (VK_BACK, 0, KEYEVENTF_KEYUP),
                (VK_BACK, 0, 0),
                (VK_BACK, 0, KEYEVENTF_KEYUP),
            ]
        );
    }

    #[test]
    fn single_line_uses_unicode_events() {
        assert_eq!(
            summarize(&build_inputs(false, 0, "ab", false)),
            vec![
                (0, b'a' as u16, KEYEVENTF_UNICODE),
                (0, b'a' as u16, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                (0, b'b' as u16, KEYEVENTF_UNICODE),
                (0, b'b' as u16, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        );
    }
}
