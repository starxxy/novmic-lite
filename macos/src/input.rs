// Copyright © 2026 9hao.maker. See LICENSE.txt.
include!("../../common/delivery.rs");
#[cfg(not(test))]
unsafe extern "C" {
    fn nm_focus() -> usize;
    fn nm_count(text: *const u8, len: usize) -> usize;
    fn nm_write(
        focus: usize,
        clear: bool,
        back: usize,
        text: *const u8,
        len: usize,
        enter: bool,
    ) -> bool;
}
#[cfg(not(test))]
fn delete_count(text: &str) -> usize {
    unsafe { nm_count(text.as_ptr(), text.len()) }
}
#[cfg(not(test))]
fn target() -> usize {
    unsafe { nm_focus() }
}
#[cfg(not(test))]
fn write(focus: usize, clear: bool, back: usize, text: &str, enter: bool) -> bool {
    focus != 0 && unsafe { nm_write(focus, clear, back, text.as_ptr(), text.len(), enter) }
}
#[cfg(test)]
fn delete_count(text: &str) -> usize {
    text.chars().count()
}
#[cfg(test)]
fn target() -> usize {
    0
}
#[cfg(test)]
fn write(_: usize, _: bool, _: usize, _: &str, _: bool) -> bool {
    false
}
