//! Load only the packaged TKC DLL in a disposable console process.
use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(path: *const u16) -> usize;
}
fn load(p: &Path) -> usize {
    let path: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
    let m = unsafe { LoadLibraryW(path.as_ptr()) };
    assert_ne!(m, 0, "{:?}", std::io::Error::last_os_error());
    m
}
fn wait(log: &Path, term: &str) -> String {
    let start = Instant::now();
    loop {
        let text = fs::read_to_string(log).unwrap_or_default();
        if text.contains(term) {
            return text;
        }
        assert!(start.elapsed().as_secs() < 8, "missing {term}\n{text}");
        sleep(Duration::from_millis(20));
    }
}
fn main() {
    let root = std::env::current_dir()
        .unwrap()
        .join(std::env::args_os().nth(1).unwrap());
    assert!(root.join("tkc-smoke-only").is_file());
    let log = root.join("logs/tkc.log");
    let quiet = !root.join("tkc.ini").exists() || root.join("quiet").exists();
    let previous = fs::read(&log).ok();
    load(&root.join("mods/tkc-controls.dll"));
    if quiet {
        let vodka = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().eq_ignore_ascii_case("vodka.exe");
        wait(&root.join(if vodka {"truekeys.ini"} else {"bin/truekeys.ini"}), "[native]");
        sleep(Duration::from_millis(300));
        assert_eq!(fs::read(&log).ok(), previous);
        for dir in [root.clone(), root.join("logs"), root.join("bin")] {
            if dir.exists() {
                for f in fs::read_dir(dir).unwrap().flatten() {
                    let name = f.file_name().to_string_lossy().to_lowercase();
                    assert!(!(name.starts_with("truekeys") && name.ends_with(".log")), "{name}");
                }
            }
        }
        if !root.join("quiet").exists() {
            assert!(fs::read_to_string(root.join("tkc.ini")).unwrap().contains("debug = off"));
        }
        println!("Quiet launch passed");
        return;
    }
    let text = wait(&log, "listener ready");
    assert!(text.contains("TKC 0.3.7") && text.contains("functions found"));
    assert!(root.join("bin/truekeys.ini").is_file());
    assert!(root.join("tkc.ini").is_file());
    assert!(!root.join("bin/logs/tkc.log").exists());
    if root.join("fixture.dll").exists() {
        assert!(text.contains("toggle=Home"));
        // This synthetic DLL has a single zero-filled section, no code, no
        // imports and no entrypoint. Deliberately omit the UI call signature.
        let m = load(&root.join("fixture.dll"));
        unsafe {
            let nt = m + ((m + 60) as *const u32).read_unaligned() as usize;
            assert_eq!(((nt + 24 + 56) as *const u32).read_unaligned(), 0xb06d000);
            assert_eq!(((nt + 8) as *const u32).read_unaligned(), 0x6af783d4);
            for i in 0..68 {
                let offset = 0x6793490 + i * 72;
                ((m + 0x6791ab4 + i * 20 + 16) as *mut u32).write_unaligned(offset as u32);
                for k in 0..if i == 67 { 51 } else { 8 } {
                    ((m + offset + k * 8) as *mut u64).write_volatile(0x7ff000010000);
                }
            }
            ((m + 0x67948f8) as *mut u64).write_volatile(0x6798600);
            ((m + 0x619130c) as *mut u32).write_volatile(0x07ce1e61);
            wait(&log, "Checking imports");
            sleep(Duration::from_millis(100));
            assert!(!fs::read_to_string(&log).unwrap().contains("imports bound"));
            ((m + 0x67948f8) as *mut u64).write_volatile(0x7ff000010000);
        }
        println!("{}", wait(&log, "Skipping hooks"));
    } else if text.contains("enabled=false") {
        assert!(text.contains("toggle=F4"));
        assert!(!text.contains("Waiting for title"));
        println!("{text}");
    } else {
        assert!(text.contains("toggle=Home"));
        println!("{}", wait(&log, "Waiting for title"));
    }
}
