// Copyright © 2026 9hao.maker. See LICENSE.txt.
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow,
};

include!("../../common/delivery.rs");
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
fn build_inputs(clear: bool, back: usize, text: &str, enter: bool) -> Vec<INPUT> {
    let mut seq = Vec::new();
    let mut emit = |vk, scan, flags| {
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
        })
    };
    if clear {
        emit(VK_CONTROL, 0, 0);
        emit(VK_A, 0, 0);
        emit(VK_A, 0, KEYEVENTF_KEYUP);
        emit(VK_CONTROL, 0, KEYEVENTF_KEYUP);
    }
    for _ in 0..back {
        emit(VK_BACK, 0, 0);
        emit(VK_BACK, 0, KEYEVENTF_KEYUP);
    }
    let mut chars = text.chars().peekable();
    let mut buf = [0u16; 2];
    while let Some(c) = chars.next() {
        if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            emit(VK_RETURN, 0, 0);
            emit(VK_RETURN, 0, KEYEVENTF_KEYUP);
        } else {
            for &unit in c.encode_utf16(&mut buf).iter() {
                emit(0, unit, KEYEVENTF_UNICODE);
                emit(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
            }
        }
    }
    if enter {
        emit(VK_RETURN, 0, 0);
        emit(VK_RETURN, 0, KEYEVENTF_KEYUP);
    }
    seq
}
fn write(hwnd: usize, clear: bool, back: usize, text: &str, enter: bool) -> bool {
    let seq = build_inputs(clear, back, text, enter);
    unsafe {
        hwnd != 0
            && hwnd == target()
            && !seq.is_empty()
            && [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                .iter()
                .all(|k| GetAsyncKeyState(*k as i32) >= 0)
            && SendInput(seq.len() as u32, seq.as_ptr(), size_of::<INPUT>() as i32)
                == seq.len() as u32
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn newlines_emit_return_keys_and_count_crlf_once() {
        assert_eq!(delete_count("第一行\r\n第二行\n第三行"), 11);
        let events = build_inputs(false, 0, "a\nb\r\nc", false);
        let summary: Vec<(u16, u16, u32)> = events
            .iter()
            .map(|e| unsafe {
                (
                    e.Anonymous.ki.wVk,
                    e.Anonymous.ki.wScan,
                    e.Anonymous.ki.dwFlags,
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (0, b'a' as u16, KEYEVENTF_UNICODE),
                (0, b'a' as u16, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                (VK_RETURN, 0, 0),
                (VK_RETURN, 0, KEYEVENTF_KEYUP),
                (0, b'b' as u16, KEYEVENTF_UNICODE),
                (0, b'b' as u16, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                (VK_RETURN, 0, 0),
                (VK_RETURN, 0, KEYEVENTF_KEYUP),
                (0, b'c' as u16, KEYEVENTF_UNICODE),
                (0, b'c' as u16, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        );
    }
}
