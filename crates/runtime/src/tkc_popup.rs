//! Borrow popup fields only during a UI callback. Never keep a widget pointer
//! for re-use after the callback or refresh a widget because an INI changed.
use alloc::string::String;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

extern "C" {
    fn tkc_hint_fields(widget: usize, flags: *mut u32, count: *mut i32, text: *mut usize) -> u32;
    fn tkc_hint_text(src: *const u8, dst: *mut u8, capacity: u32, copied: *mut u32) -> u32;
}

static ERRORS: AtomicU32 = AtomicU32::new(0);

fn report(op: &str, code: u32) {
    // At most the first four, then powers of two if a bad widget persists.
    let n = ERRORS.fetch_add(1, Relaxed).wrapping_add(1);
    if n <= 4 || n.is_power_of_two() {
        crate::log::line(format_args!(
            "TKC popup ERROR #{n} {op} exception={code:#010x}, keeping original result"
        ));
    }
}

pub unsafe fn fields(widget: usize) -> Option<(u32, i32, usize)> {
    let (mut flags, mut count, mut token) = (0, 0, 0);
    let code = tkc_hint_fields(widget, &mut flags, &mut count, &mut token);
    if code != 0 {
        report("fields", code);
        return None;
    }
    Some((flags, count, token))
}

pub unsafe fn text(src: *const u8, limit: usize) -> Option<String> {
    let mut buffer = [0u8; 96];
    let mut n = 0;
    let code = tkc_hint_text(src, buffer.as_mut_ptr(), limit.min(buffer.len()) as u32, &mut n);
    if code != 0 {
        report("token", code);
        return None;
    }
    Some(String::from_utf8_lossy(buffer.get(..n as usize)?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popup_seh_returns_after_access_violations_and_copies_a_valid_popup() {
        let start = ERRORS.load(Relaxed);
        // Both faults occur within the tiny guarded C reads in the test host.
        unsafe {
            assert_eq!(fields(1), None);
            assert_eq!(text(core::ptr::null(), 96), None);
            assert!(ERRORS.load(Relaxed) >= start + 2);
            let name = b"INPUT_PHONE\0padding";
            let token = name.as_ptr() as usize;
            let mut widget = [0u8; 0x1cc];
            widget[0x1c8..].copy_from_slice(&1i32.to_le_bytes());
            widget[0x160..0x168].copy_from_slice(&token.to_le_bytes());
            assert_eq!(fields(widget.as_ptr() as usize), Some((0, 1, token)));
            assert_eq!(text(name.as_ptr(), 96).as_deref(), Some("INPUT_PHONE"));
            assert_eq!(text(name.as_ptr(), 5).as_deref(), Some("INPUT"));
        }
    }
}
