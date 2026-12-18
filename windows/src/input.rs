// Copyright © 2026 9hao.maker. See LICENSE.txt.
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow,
};

include!("../../common/delivery.rs");
fn delete_count(s: &str) -> usize {
    s.chars().count()
}
fn target() -> usize {
    unsafe { GetForegroundWindow() as usize }
}
fn write(hwnd: usize, clear: bool, back: usize, text: &str, enter: bool) -> bool {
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
    for unit in text.encode_utf16() {
        emit(0, unit, KEYEVENTF_UNICODE);
        emit(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
    }
    if enter {
        emit(VK_RETURN, 0, 0);
        emit(VK_RETURN, 0, KEYEVENTF_KEYUP);
    }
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
