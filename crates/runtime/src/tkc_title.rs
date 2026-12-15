//! Match a loaded Windows image, never an arbitrary readable memory region.
//! The header import directory points at Larp's empty table. The original
//! descriptors and IAT are still present at the supported title's RVAs.
use crate::tkc_standalone::Sleep;
use core::sync::atomic::{AtomicU8, Ordering};
use truekeys_host::{hooks, log, sys, win};
pub const WAITING: u8 = 0;
pub const BINDING: u8 = 1;
pub const HOOKED: u8 = 2;
pub const FAILED: u8 = 3;
pub const DISABLED: u8 = 4;
static STATUS: AtomicU8 = AtomicU8::new(WAITING);
pub fn state(s: u8) {
    STATUS.store(s, Ordering::Release);
}
pub fn status() -> u8 {
    STATUS.load(Ordering::Acquire)
}

#[repr(C)]
#[derive(Default)]
struct Module {
    base: usize,
    size: u32,
    entry: usize,
}
#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetCurrentProcess() -> usize;
    fn K32EnumProcessModules(process: usize, mods: *mut usize, size: u32, needed: *mut u32) -> i32;
    fn K32GetModuleInformation(process: usize, module: usize, info: *mut Module, size: u32) -> i32;
    fn GetModuleHandleExW(flags: u32, addr: usize, out: *mut usize) -> i32;
    fn FreeLibrary(module: usize) -> i32;
}

const SIZE: u32 = 0x0B06_D000;
const IMPORTS: usize = 0x0679_1AB4;
const ATTACK: usize = 0x0619_1240 + 4 * 0x33;
const UI_CALL: usize = 0x01A3_00B0;
fn signature(header: &[u8], attack: u32) -> bool {
    let word = |i: usize| {
        header
            .get(i..i + 4)
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
    };
    let Some(nt) = word(60).map(|n| n as usize) else {
        return false;
    };
    header.starts_with(b"MZ")
        && word(nt) == Some(0x4550)
        && word(nt + 8) == Some(0x6AF7_83D4)
        && word(nt + 24 + 56) == Some(SIZE)
        && attack == 0x07CE_1E61
}
fn readable(base: usize, rva: usize, len: usize) -> bool {
    let mut at = base + rva;
    let end = at + len;
    while at < end {
        let Some(r) = sys::query(at) else {
            return false;
        };
        if r.allocation_base != base || !r.readable() || r.base + r.size <= at {
            return false;
        }
        at = r.base + r.size;
    }
    true
}
unsafe fn supported(base: usize) -> bool {
    if !readable(base, 0, 4096)
        || !readable(base, ATTACK, 4)
        || !readable(base, IMPORTS, 0x6794900 - IMPORTS)
        || !readable(base, UI_CALL, 5)
    {
        return false;
    }
    signature(
        core::slice::from_raw_parts(base as *const u8, 4096),
        ((base + ATTACK) as *const u32).read_unaligned(),
    )
}

// Aligned reads of the actual slots written by Larp, including the final one.
// The original lookup entries are either RVAs or ordinal flags. Neither is
// a resolved Win64 function/data address.
fn imports_ready(mut desc: impl FnMut(usize) -> u32, mut slot: impl FnMut(usize) -> u64) -> bool {
    let mut count = 0;
    for n in 0..68 {
        let iat = desc(IMPORTS + n * 20 + 16) as usize;
        if !(0x0679_3490..=0x0679_48F8).contains(&iat) || iat % 8 != 0 {
            return false;
        }
        let mut at = iat;
        loop {
            if at > 0x0679_4900 {
                return false;
            }
            let value = slot(at);
            if value == 0 {
                break;
            }
            if !(0x10000..0x8000_0000_0000).contains(&value)
                || (0x0679_0000..0x067A_0000).contains(&value)
            {
                return false;
            }
            count += 1;
            at += 8;
        }
    }
    count == 587
}

unsafe fn find() -> Option<usize> {
    let process = GetCurrentProcess();
    let mut list = [0usize; 2048];
    let mut needed = 0;
    if K32EnumProcessModules(
        process,
        list.as_mut_ptr(),
        size_of_val(&list) as u32,
        &mut needed,
    ) == 0
    {
        return None;
    }
    for &m in list.iter().take(needed as usize / size_of::<usize>()) {
        let mut info = Module::default();
        if K32GetModuleInformation(process, m, &mut info, size_of::<Module>() as u32) == 0
            || info.size != SIZE
            || info.base != m
        {
            continue;
        }
        let mut pinned = 0;
        if GetModuleHandleExW(4, m, &mut pinned) == 0 {
            continue;
        }
        if pinned == m && supported(m) {
            return Some(m);
        }
        FreeLibrary(pinned);
    }
    None
}

pub unsafe extern "system" fn discover(_: usize) -> u32 {
    log::line(format_args!("Waiting for title 1.0.2.1, size {SIZE:#x}"));
    let start = win::now_ms();
    let base = loop {
        if let Some(base) = find() {
            break base;
        }
        if win::now_ms().saturating_sub(start) > 180_000 {
            state(FAILED);
            log::line(format_args!(
                "No supported title after 180 s. Controls remain off."
            ));
            return 1;
        }
        Sleep(if win::now_ms().saturating_sub(start) < 15000 {
            10
        } else {
            150
        });
    };
    state(BINDING);
    log::line(format_args!(
        "Matched title at {base:#x}, INPUT_ATTACK[0x33] verified. Checking imports."
    ));
    let start = win::now_ms();
    while !imports_ready(
        |r| ((base + r) as *const u32).read_unaligned(),
        |r| ((base + r) as *const u64).read_volatile(),
    ) {
        if win::now_ms().saturating_sub(start) > 60_000 {
            state(FAILED);
            log::line(format_args!(
                "Title imports incomplete, controls remain off"
            ));
            FreeLibrary(base);
            return 2;
        }
        Sleep(1);
    }
    log::line(format_args!("587 title imports bound"));
    if core::slice::from_raw_parts((base + UI_CALL) as *const u8, 5) != [0xe8, 0x4b, 0, 0, 0]
        || !hooks::set_game_base(base)
    {
        log::line(format_args!(
            "UI lookup already modified or runtime already started. Skipping hooks."
        ));
        state(FAILED);
        FreeLibrary(base);
        return 3;
    }
    // Retain this module reference for the lifetime of the callbacks.
    let ok = crate::glyphs::install(base);
    state(if ok { HOOKED } else { FAILED });
    log::line(format_args!(
        "Prompt hooks complete = {ok}. Waiting for game UI callback."
    ));
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_checks_build_and_correct_action() {
        let mut h = [0u8; 4096];
        h[..2].copy_from_slice(b"MZ");
        h[60] = 120;
        h[120..122].copy_from_slice(b"PE");
        h[128..132].copy_from_slice(&0x6af783d4u32.to_le_bytes());
        h[200..204].copy_from_slice(&SIZE.to_le_bytes());
        assert_eq!(ATTACK, 0x619130c);
        assert!(signature(&h, 0x7ce1e61));
        assert!(!signature(&h, 0x2417f471));
        h[128] = 0;
        assert!(!signature(&h, 0x7ce1e61));
    }
    #[test]
    fn refuses_partial_bind() {
        let desc = |i| 0x6793490 + ((i - IMPORTS) / 20 * 9 * 8) as u32;
        let slot = |i| {
            if (i - 0x6793490) / 8 % 9 == 8 && i < 0x6793490 + 67 * 72 || i == 0x6794900 {
                0
            } else {
                0x7ff000010000
            }
        };
        assert!(imports_ready(desc, slot));
        assert!(!imports_ready(desc, |i| if i == 0x67948f8 {
            0x6798600
        } else {
            slot(i)
        }));
        assert!(!imports_ready(desc, |i| if i == 0x6793490 {
            0x8000000000000012
        } else {
            slot(i)
        }));
    }
}
