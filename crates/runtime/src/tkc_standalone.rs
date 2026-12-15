//! Windows loads this DLL before the title exists. Nothing before init_desktop
//! may allocate, open the TrueKeys filesystem or rely on game imports.
use crate::{tkc_menu, tkc_title};
use alloc::{string::String, vec::Vec};
use core::ffi::c_void;
use truekeys_host::{fs, log, sys, win};

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleFileNameW(module: usize, out: *mut u16, size: u32) -> u32;
    fn GetModuleHandleW(name: *const u16) -> usize;
    fn GetProcAddress(module: usize, name: *const u8) -> usize;
    fn CreateThread(
        attrs: usize,
        size: usize,
        start: unsafe extern "system" fn(usize) -> u32,
        arg: usize,
        flags: u32,
        id: usize,
    ) -> usize;
    fn CloseHandle(h: usize) -> i32;
    fn CreateDirectoryW(path: *const u16, attrs: usize) -> i32;
    fn CreateFileW(
        p: *const u16,
        access: u32,
        share: u32,
        sa: usize,
        creation: u32,
        flags: u32,
        template: usize,
    ) -> usize;
    fn WriteFile(h: usize, b: *const u8, n: u32, done: *mut u32, o: usize) -> i32;
    fn GetStdHandle(which: u32) -> usize;
    fn OutputDebugStringA(s: *const u8);
    fn GetLastError() -> u32;
    fn SetEnvironmentVariableW(name: *const u16, data: *const u16) -> i32;
    fn GetModuleHandleExW(flags: u32, addr: usize, out: *mut usize) -> i32;
    pub fn Sleep(ms: u32);
}
const INVALID: usize = usize::MAX;

unsafe fn write(h: usize, bytes: &[u8]) -> bool {
    let mut done = 0;
    h != 0
        && h != INVALID
        && WriteFile(h, bytes.as_ptr(), bytes.len() as u32, &mut done, 0) != 0
        && done as usize == bytes.len()
}
unsafe fn emergency(message: &[u8]) {
    OutputDebugStringA(message.as_ptr());
    write(GetStdHandle(-12i32 as u32), &message[..message.len() - 1]);
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

fn root_len(path: &[u16]) -> Option<usize> {
    let sep = |c: &u16| *c == 92 || *c == 47;
    let last = path.iter().rposition(sep)?;
    let dir = path[..last].iter().rposition(sep)? + 1;
    let mods = &path[dir..last];
    (mods.len() == 4
        && mods
            .iter()
            .zip(b"mods")
            .all(|(&c, &b)| c == b as u16 || c == b.to_ascii_uppercase() as u16))
    .then_some(dir)
}

fn is_vodka(path: &[u16]) -> bool {
    let name = path.rsplit(|c| matches!(c, 47 | 92)).next().unwrap_or_default();
    name.len() == 9 && name.iter().zip(b"vodka.exe").all(|(&c, &b)| {
        c <= 127 && (c as u8).eq_ignore_ascii_case(&b)
    })
}

#[test]
fn detects_host_by_filename() {
    for (name, expected) in [(r"D:\Games\Vodka\larp.exe", false), ("vodka-launcher.exe", false), ("games/VODKA.EXE", true)] {
        assert_eq!(is_vodka(&name.encode_utf16().collect::<Vec<_>>()), expected);
    }
}

unsafe fn vodka_process() -> bool {
    let mut exe = [0u16; 2048];
    let len = GetModuleFileNameW(0, exe.as_mut_ptr(), exe.len() as u32) as usize;
    len < exe.len() && is_vodka(&exe[..len])
}

unsafe extern "system" fn boot(module: usize) -> u32 {
    let mut path = [0u16; 2048];
    let len = GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) as usize;
    let Some(root) =
        root_len(&path[..len.min(path.len())]).filter(|r| len < path.len() && r + 24 < path.len())
    else {
        emergency(b"TKC 0.3.5 cannot find root from mods\\tkc-controls.dll\r\n\0");
        return 1;
    };
    let mut name = [0u16; 13];
    for (c, b) in name.iter_mut().zip(b"kernel32.dll") {
        *c = *b as u16;
    }
    let kernel = GetModuleHandleW(name.as_ptr());
    if kernel == 0 || !win::init_desktop(|name| GetProcAddress(kernel, name.as_ptr())) {
        emergency(b"TKC 0.3.5 cannot initialize Windows services\r\n\0");
        return 2;
    }
    log::set_debug(false);
    let settings = sys::WidePath::join(&[&path[..root]], "tkc.ini");
    let prefs = tkc_menu::Prefs::read(&settings);
    log::set_debug(prefs.debug);
    if prefs.debug {
        for (c, v) in path[root..]
            .iter_mut()
            .zip("logs\\tkc.log\0".encode_utf16())
        {
            *c = v;
        }
        path[root + 4] = 0;
        CreateDirectoryW(path.as_ptr(), 0);
        path[root + 4] = 92;
        let handle = CreateFileW(path.as_ptr(), 0x40000000, 1 | 4, 0, 2, 0x80, 0);
        let error = GetLastError();
        if !write(handle, b"TKC 0.3.5 | Windows mod worker started\r\n") {
            emergency(b"TKC 0.3.5 cannot write logs\\tkc.log. Check folder permissions.\r\n\0");
        }
        log::use_session(if handle == INVALID {
            GetStdHandle(-12i32 as u32)
        } else {
            handle
        });
        if handle == INVALID {
            log::line(format_args!("TKC log unavailable, Win32 error {error}"));
        }
    }
    let mut pinned = 0;
    // The host retains the DLL for the session. Callbacks also outlive the worker.
    if GetModuleHandleExW(1 | 4, module, &mut pinned) == 0 {
        log::line(format_args!(
            "Cannot retain DLL, Win32 error {}",
            GetLastError()
        ));
        return 3;
    }
    let root = &path[..root];
    log::line(format_args!("root = {}", String::from_utf16_lossy(root)));
    win::report();
    let mut bin = root.to_vec();
    let vodka = vodka_process();
    truekeys_controls::tkc_overlay::set_vodka(vodka);
    if !vodka { bin.extend("bin\\".encode_utf16()); }
    log::line(format_args!("TKC host mode = {}", if vodka { "VODKA" } else { "Larp" }));
    sys::use_plugin_dir(&bin);
    fs::init();
    if prefs.enabled { tkc_menu::prepare_controls(vodka); }
    truekeys_controls::tkc_overlay::enable();
    if prefs.enabled {
        // This is a process-only launch option. It leaves controls.ini, the
        // launcher and system environment intact. Avoid a second prompt hook.
        if SetEnvironmentVariableW(wide("LARP_PROMPTS").as_ptr(), wide("xbox").as_ptr()) == 0 {
            log::line(format_args!(
                "Cannot select stock prompts, Win32 error {}",
                GetLastError()
            ));
        } else {
            log::line(format_args!(
                "LARP_PROMPTS=xbox for this session, TKC handles keycaps"
            ));
        }
        let h = CreateThread(0, 0, tkc_title::discover, 0, 0, 0);
        if h == 0 {
            log::line(format_args!(
                "Game discovery thread failed, Win32 error {}",
                GetLastError()
            ));
        } else {
            CloseHandle(h);
        }
    } else {
        tkc_title::state(tkc_title::DISABLED);
        log::line(format_args!(
            "TrueKeys disabled in tkc.ini. Using Larp controls."
        ));
    }
    tkc_menu::run(settings, prefs)
}

#[no_mangle]
pub unsafe extern "system" fn truekeys_tkc_dll_main(
    module: usize,
    reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    if reason == 1 {
        let h = CreateThread(0, 0, boot, module, 0, 0);
        if h == 0 {
            emergency(b"TKC 0.3.5 failed to create startup thread\r\n\0");
            return 0;
        }
        CloseHandle(h);
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_uses_module_not_cwd() {
        for p in [
            r"D:\Games\Larp\mods\tkc-controls.dll",
            r"D:\Games\Ларп\MODS\tkc-controls.dll",
        ] {
            let w = wide(p);
            assert_eq!(
                String::from_utf16_lossy(&w[..root_len(&w).unwrap()]),
                &p[..p.len() - "mods\\tkc-controls.dll".len()]
            );
        }
        assert!(root_len(&wide(r"D:\Larp\bin\tkc-controls.dll")).is_none());
    }
}
