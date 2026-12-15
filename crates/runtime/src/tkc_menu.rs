//! Independent, foreground-only menu. No title callback needed to open it.
use crate::{
    config::{key_code, key_name},
    tkc_fallback::Fallback,
    tkc_panel::{set_value, Editor, Focus, PRESSURE, RESET_ROW, SYSTEM, VISIBLE},
    tkc_standalone::Sleep,
    tkc_title as title,
};
use alloc::{format, string::String};
use truekeys_controls::tkc_overlay as overlay;
use truekeys_host::{
    log,
    sys::{self, WidePath},
    win,
};
const LIMIT: usize = 1 << 20;
const DEFAULT: &str = include_str!("../../../config/truekeys.ini");
const PREFS: &str = include_str!("../../../config/tkc.ini");
const ESC: u16 = 27;
const ENTER: u16 = 13;
const LEFT: u16 = 0x25;
const UP: u16 = 0x26;
const RIGHT: u16 = 0x27;
const DOWN: u16 = 0x28;

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> usize;
    fn GetWindowThreadProcessId(hwnd: usize, pid: *mut u32) -> u32;
}
#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetCurrentProcessId() -> u32;
    fn GetLastError() -> u32;
}
fn foreground() -> Option<usize> {
    unsafe {
        let window = GetForegroundWindow();
        let mut owner = 0;
        if window == 0 {
            return None;
        }
        GetWindowThreadProcessId(window, &mut owner);
        (owner == GetCurrentProcessId()).then_some(window)
    }
}
fn read(path: &WidePath) -> Option<String> {
    String::from_utf8(sys::read_file(path, LIMIT)?).ok()
}
fn ensure(path: &WidePath, defaults: &str) {
    if sys::file_attributes(path).is_none() {
        let ok = sys::replace_file(path, defaults.as_bytes());
        log::line(format_args!(
            "Initialize {} = {ok}",
            String::from_utf16_lossy(path.units())
        ));
    }
}
fn check_current(path: &WidePath, old: &str) -> Result<(), &'static str> {
    if old.is_empty() {
        return Err("FILE UNAVAILABLE");
    }
    if read(path).as_deref() != Some(old) {
        return Err("FILE CHANGED / REOPEN MENU");
    }
    Ok(())
}
fn save(path: &WidePath, old: &str, new: &str) -> Result<(), &'static str> {
    if new.len() > LIMIT {
        return Err("FILE TOO LARGE");
    }
    check_current(path, old)?;
    if new == old {
        return Ok(());
    }
    if !sys::replace_file(path, new.as_bytes()) {
        log::line(format_args!(
            "Atomic save failed for {}, error {}",
            String::from_utf16_lossy(path.units()),
            unsafe { GetLastError() }
        ));
        return Err("SAVE FAILED / ORIGINAL PRESERVED");
    }
    if read(path).as_deref() != Some(new) {
        return Err("CANNOT VERIFY SAVED FILE");
    }
    log::line(format_args!(
        "Saved and verified {}",
        String::from_utf16_lossy(path.units())
    ));
    Ok(())
}
#[derive(Clone, Copy)]
pub struct Prefs {
    pub enabled: bool,
    pub debug: bool,
    pub toggle: u16,
    window_menu: Option<bool>,
}
fn valid_toggle(c: u16) -> bool {
    (8..=254).contains(&c)
        && !matches!(c,9|13|27|0x25..=0x28|0xA0..=0xA5)
        && key_code(&key_name(c)) == Some(c)
}
impl Prefs {
    pub fn read(path: &WidePath) -> Self {
        ensure(path, PREFS);
        let text = read(path);
        if text.is_none() {
            log::line(format_args!("tkc.ini not readable, using Home"));
        }
        Self::parse(text.as_deref().unwrap_or(""))
    }
    fn parse(text: &str) -> Self {
        let mut p = Self {
            enabled: true,
            debug: false,
            toggle: 0x24,
            window_menu: None,
        };
        for l in text.trim_start_matches('\u{feff}').lines() {
            if let Some((key, value)) = l.split('#').next().unwrap_or("").split_once('=') {
                let v = value.trim();
                if key.trim().eq_ignore_ascii_case("toggle") {
                    p.toggle = key_code(v).filter(|c| valid_toggle(*c)).unwrap_or(0x24);
                } else if key.trim().eq_ignore_ascii_case("menu_renderer") {
                    p.window_menu = match v.to_ascii_lowercase().as_str() {
                        "desktop" => Some(true),
                        "game" => Some(false),
                        _ => None,
                    };
                } else if key.trim().eq_ignore_ascii_case("debug") {
                    p.debug = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
                } else if key.trim().eq_ignore_ascii_case("enabled") {
                    p.enabled = !matches!(
                        v.to_ascii_lowercase().as_str(),
                        "0" | "off" | "false" | "no"
                    );
                }
            }
        }
        p
    }
}
struct Settings {
    root: WidePath,
    ini: WidePath,
    prefs: Prefs,
}
impl Settings {
    fn open(&self) -> Editor {
        Editor::new(
            read(&self.ini).unwrap_or_default(),
            self.prefs.enabled,
            self.prefs.toggle,
        )
    }
    fn update(&mut self, editor: &mut Editor, key: &str, v: &str) -> Result<(), &'static str> {
        let old = read(&self.root).ok_or("TKC INI UNAVAILABLE")?;
        let new = set_value(&old, "", key, v);
        save(&self.root, &old, &new)?;
        self.prefs = Prefs::parse(&new);
        editor.enabled = self.prefs.enabled;
        editor.toggle = self.prefs.toggle;
        editor.status = if key == "toggle" {
            format!(
                "MENU KEY / {}",
                key_name(editor.toggle).to_ascii_uppercase()
            )
        } else {
            "SAVED / RESTART LARP TO SWITCH CONTROLS".into()
        };
        Ok(())
    }
    fn input(&mut self, e: &mut Editor, k: u16, shift: bool) -> Result<(), &'static str> {
        let resetting = matches!(e.focus, Focus::Reset { .. });
        let changed = match e.focus {
            Focus::Reset { confirm } => match k {
                LEFT | RIGHT => {
                    e.focus = Focus::Reset { confirm: k == RIGHT };
                    return Ok(());
                }
                ESC | ENTER => {
                    e.focus = Focus::Settings;
                    if k == ESC || !confirm {
                        e.status = "RESET CANCELLED".into();
                        return Ok(());
                    }
                    // Re-check the snapshot before touching even the rolling backup.
                    check_current(&self.ini, &e.ini)?;
                    let defaults = control_defaults(overlay::vodka());
                    if defaults == e.ini {
                        e.status = "ALREADY AT DEFAULTS".into();
                        return Ok(());
                    }
                    let backup = self.ini.with_suffix(".tkc-backup");
                    if !sys::replace_file(&backup, e.ini.as_bytes())
                        || read(&backup).as_deref() != Some(&e.ini)
                    {
                        return Err("BACKUP FAILED / RESET CANCELLED");
                    }
                    defaults
                }
                _ => return Ok(()),
            },
            Focus::Capture => {
                e.focus = Focus::Settings;
                if k == ESC {
                    e.status = "CANCELLED".into();
                    return Ok(());
                }
                if e.page == SYSTEM {
                    if !valid_toggle(k) {
                        return Err("UNAVAILABLE MENU KEY");
                    }
                    return self.update(e, "toggle", &key_name(k));
                }
                if let Some((name, from)) = e.binding() {
                    log::line(format_args!("TKC rebind {name}: {} -> {}", key_name(from), key_name(k)));
                }
                e.changed(k)?
            }
            Focus::Slider(value) => match k {
                LEFT | RIGHT => {
                    e.adjust(value, k == RIGHT, shift);
                    return Ok(());
                }
                ESC => {
                    e.focus = Focus::Settings;
                    e.status = "CANCELLED".into();
                    return Ok(());
                }
                ENTER => {
                    e.focus = Focus::Settings;
                    let next = e.slider_change(value)?;
                    if next == e.ini {
                        e.status = "NO CHANGES".into();
                        return Ok(());
                    }
                    next
                }
                _ => return Ok(()),
            },
            Focus::Settings if k == ENTER && e.page == PRESSURE => {
                let Some(next) = e.pressure_enter()? else { return Ok(()) };
                next
            }
            Focus::Categories | Focus::Settings => {
                match (e.focus, k) {
                    (_, 9) => e.section(if shift { -1 } else { 1 }),
                    (Focus::Categories, UP) => e.section(-1),
                    (Focus::Categories, DOWN) => e.section(1),
                    (Focus::Categories, RIGHT) => e.focus = Focus::Settings,
                    (Focus::Settings, LEFT | ESC) => e.focus = Focus::Categories,
                    (Focus::Settings, UP) => e.shift(-1),
                    (Focus::Settings, DOWN) => e.shift(1),
                    (Focus::Settings, 0x21) => e.shift(-(VISIBLE as i32)),
                    (Focus::Settings, 0x22) => e.shift(VISIBLE as i32),
                    (Focus::Settings, ENTER) if e.page == 0 => e.start_slider()?,
                    (Focus::Settings, ENTER) if e.page == SYSTEM && e.index == 0 => {
                        return self.update(e, "enabled", if e.enabled { "off" } else { "on" });
                    }
                    (Focus::Settings, ENTER) if e.page == SYSTEM && e.index == RESET_ROW => {
                        check_current(&self.ini, &e.ini)?;
                        e.focus = Focus::Reset { confirm: false };
                    }
                    (Focus::Settings, ENTER) if e.count() > 0 => e.focus = Focus::Capture,
                    _ => {}
                }
                return Ok(());
            }
        };
        if changed == e.ini {
            e.status = "NO CHANGES".into();
            return Ok(());
        }
        save(&self.ini, &e.ini, &changed)?;
        if overlay::desktop() && self.prefs.enabled {
            overlay::queued();
            log::line(format_args!("TKC settings saved and queued until editor and active hints clear"));
        }
        e.accept(changed);
        if resetting {
            e.status = "DEFAULTS RESTORED / BACKUP SAVED".into();
            log::line(format_args!("TKC reset controls to defaults, previous settings backed up"));
        }
        Ok(())
    }
}

fn label() -> String {
    let n = overlay::bound();
    if n > 0 {
        return format!("{n} ACTIONS BOUND");
    }
    match title::status() {
        title::WAITING => "WAITING FOR GAME",
        title::BINDING => "WAITING FOR IMPORTS",
        title::HOOKED => "WAITING FOR INPUT",
        title::DISABLED => "LARP CONTROLS",
        _ => "CHECK TKC LOG",
    }
    .into()
}
fn down(k: u16) -> bool {
    unsafe { GetAsyncKeyState(k as i32) < 0 }
}
const NAV: [u16; 9] = [ESC, ENTER, 9, 0x21, 0x22, 0x25, 0x26, 0x27, 0x28];
struct Keyboard {
    old: [bool; 256],
    repeat: u64,
    repeating: Option<u16>,
}
impl Keyboard {
    fn baseline(&mut self, down: impl Fn(u16) -> bool) {
        // An arrow held across a change of focus must be released before
        // it can move a slider or become a new binding.
        self.repeating = None;
        for k in 1..=254 {
            self.old[k as usize] = down(k);
        }
    }
    fn sample(&mut self, k: u16, held: bool, now: u64, repeat: bool) -> bool {
        let was = core::mem::replace(&mut self.old[k as usize], held);
        if held && (!was || repeat && self.repeating == Some(k) && now >= self.repeat) {
            self.repeating = repeat.then_some(k);
            self.repeat = now + if was { 105 } else { 385 };
            true
        } else {
            false
        }
    }
}
fn control_defaults(vodka: bool) -> String {
    set_value(DEFAULT, "options", "vodka", if vodka { "on" } else { "off" })
}

pub fn prepare_controls(vodka: bool) {
    let path = WidePath::join(&[&sys::exe_dir()], "truekeys.ini");
    let mode = if vodka { "on" } else { "off" };
    if sys::file_attributes(&path).is_none() {
        ensure(&path, &control_defaults(vodka));
        return;
    }
    let Some(old) = read(&path) else {
        log::line(format_args!("TKC cannot read truekeys.ini, host setting applied in memory"));
        return;
    };
    let next = set_value(&old, "options", "vodka", mode);
    if let Err(message) = save(&path, &old, &next) {
        log::line(format_args!("TKC host setting applied in memory only: {message}"));
    }
}

pub unsafe fn run(root: WidePath, prefs: Prefs) -> u32 {
    let ini = WidePath::join(&[&sys::exe_dir()], "truekeys.ini");
    session(
        Settings { root, ini, prefs },
        || Some(foreground()),
        down,
        |ms| Sleep(ms),
    );
    0
}

unsafe fn session(
    mut settings: Settings,
    mut poll: impl FnMut() -> Option<Option<usize>>,
    down: impl Fn(u16) -> bool + Copy,
    pause: impl Fn(u32),
) {
    let prefs = settings.prefs;
    let mut fallback = Fallback::default();
    let mut window_menu = prefs.window_menu.unwrap_or_else(overlay::vodka);
    log::line(format_args!("TKC menu renderer = {}", if window_menu { "desktop" } else { "game" }));
    let mut editor = None;
    let mut keyboard = Keyboard {
        old: [false; 256],
        repeat: 0,
        repeating: None,
    };
    let mut focus = false;
    let mut view = None;
    let mut last_status = String::new();
    let mut opened = 0;
    log::line(format_args!(
        "Menu listener ready: toggle={} vk={:#x} enabled={}",
        key_name(prefs.toggle),
        prefs.toggle,
        prefs.enabled
    ));
    while let Some(w) = poll() {
        fallback.pump();
        let Some(window) = w else {
            if focus {
                focus = false;
                fallback.hide();
                overlay::publish(None);
                if editor.take().is_some() {
                    log::line(format_args!("Menu closed on loss of focus"));
                }
            }
            pause(25);
            continue;
        };
        if !focus {
            focus = true;
            log::line(format_args!("Game window focused, menu key armed"));
        }
        let now = win::now_ms();
        let toggle = settings.prefs.toggle;
        let hit = keyboard.sample(toggle, down(toggle), now, false);
        let mut dirty = false;
        if hit {
            log::line(format_args!("Menu key {} pressed", key_name(toggle)));
            if editor.is_some() {
                editor = None;
                fallback.hide();
                overlay::publish(None);
                log::line(format_args!("Menu closed"));
            } else {
                editor = Some(settings.open());
                keyboard.baseline(down);
                opened = now;
                dirty = true;
                log::line(format_args!("Menu opened"));
            }
        }
        if let Some(e) = editor.as_mut() {
            if !hit {
                let key = if e.focus == Focus::Capture {
                    (1..=254)
                        .filter(|k| *k != toggle && !matches!(k, 16..=18))
                        .find(|k| {
                            keyboard.sample(*k, down(*k), now, false)
                                && key_code(&key_name(*k)).is_some()
                        })
                } else {
                    NAV.into_iter().find(|k| {
                        let repeat = match e.focus {
                            Focus::Slider(_) => matches!(*k, LEFT | RIGHT),
                            Focus::Reset { .. } => false,
                            _ => matches!(*k, UP | DOWN),
                        };
                        keyboard.sample(*k, down(*k), now, repeat)
                    })
                };
                if let Some(k) = key {
                    if k == ESC && e.focus == Focus::Categories {
                        editor = None;
                        fallback.hide();
                        overlay::publish(None);
                        log::line(format_args!("Menu closed with Escape"));
                        continue;
                    }
                    let before = core::mem::discriminant(&e.focus);
                    if let Err(message) = settings.input(e, k, down(16)) {
                        e.status = message.into();
                        log::line(format_args!("Menu: {message}"));
                    }
                    if core::mem::discriminant(&e.focus) != before {
                        keyboard.baseline(down);
                    }
                    dirty = true;
                }
            }
            let status = label();
            if dirty || last_status != status {
                view = Some(e.view(&status));
                last_status = status;
                dirty = true;
            }
            if let Some(v) = &view {
                if window_menu {
                    if !overlay::open() {
                        overlay::publish_window();
                    }
                    // VODKA can report successful HUD draws even when the pause
                    // sidebar covers them. Do not use the GFx heartbeat here.
                    if !fallback.draw(window, v, now, dirty) {
                        window_menu = false;
                        dirty = true;
                        log::line(format_args!("TKC desktop menu unavailable, using game renderer"));
                    }
                }
                if !window_menu {
                    if dirty {
                        overlay::publish(Some(v.native()));
                    }
                    if overlay::visible(now) {
                        fallback.hide();
                    } else if now.saturating_sub(opened) > 220 {
                        fallback.draw(window, v, now, dirty);
                    }
                }
            }
        }
        pause(if editor.is_some() { 12 } else { 15 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_fires_once_per_press_and_never_repeats() {
        let mut keys = Keyboard {
            old: [false; 256],
            repeat: 0,
            repeating: None,
        };
        let k = Prefs::parse(PREFS).toggle;
        assert_eq!(k, 36);
        assert!(keys.sample(k, true, 0, false));
        assert!(!keys.sample(k, true, 750, false));
        assert!(!keys.sample(k, false, 800, false));
        assert!(keys.sample(k, true, 900, false));
    }
    #[test]
    fn held_arrow_cannot_carry_over_into_slider_editing() {
        let mut keyboard = Keyboard { old: [false; 256], repeat: 0, repeating: None };
        assert!(keyboard.sample(RIGHT, true, 0, false));
        keyboard.baseline(|key| key == RIGHT);
        assert!(!keyboard.sample(RIGHT, true, 500, true));
        assert!(!keyboard.sample(RIGHT, false, 600, true));
        assert!(keyboard.sample(RIGHT, true, 700, true));
        assert!(!keyboard.sample(RIGHT, true, 800, true));
        assert!(keyboard.sample(RIGHT, true, 1100, true));
        keyboard.baseline(|key| key == RIGHT);
        assert!(!keyboard.sample(RIGHT, true, 1400, true));
    }
    #[test]
    fn debug_requires_explicit_opt_in() {
        for ini in [PREFS, "", "enabled = on", "debug = off", "debug = unknown", "debug=0"] {
            assert!(!Prefs::parse(ini).debug);
        }
        for ini in ["debug=1", "Debug = ON # diagnostics", "debug=true", "debug=yes"] {
            assert!(Prefs::parse(ini).debug);
        }
    }
    #[test]
    fn menu_renderer_defaults_and_overrides() {
        for ini in [PREFS, "", "menu_renderer=unknown"] {
            assert_eq!(Prefs::parse(ini).window_menu, None);
        }
        assert_eq!(Prefs::parse("menu_renderer=desktop").window_menu, Some(true));
        assert_eq!(Prefs::parse("menu_renderer = Game # fullscreen").window_menu, Some(false));
    }
    #[test]
    fn config_accepts_previous_and_current_versions() {
        assert_eq!(
            Prefs::parse("# TKC TrueKeys Controls 0.2.0\ntoggle = Home\n").toggle,
            0x24
        );
        let x = Prefs::parse("\u{feff}toggle=Insert # alt\nenabled = OFF");
        assert!(!x.enabled);
        assert_eq!(x.toggle, 45);
        assert_eq!(Prefs::parse("toggle = Unknown").toggle, 36);
    }
    #[test]
    fn editor_reads_writes_and_verifies_real_files_including_phone_up_during_popup() {
        use std::{env, fs, os::windows::ffi::OsStrExt};
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleW(p: *const u16) -> usize;
            fn GetProcAddress(m: usize, p: *const u8) -> usize;
        }
        unsafe {
            let m = GetModuleHandleW(crate::tkc_standalone::wide("kernel32.dll").as_ptr());
            assert!(win::init_desktop(|name| GetProcAddress(m, name.as_ptr())));
        }
        let dir = env::current_dir()
            .unwrap()
            .join("../../target")
            .join(format!("test-editor-{}-{}", std::process::id(), win::now_ms()));
        fs::create_dir_all(&dir).unwrap();
        let path = |p: &str| {
            WidePath::from_units(&dir.join(p).as_os_str().encode_wide().collect::<Vec<_>>())
        };
        let mut settings = Settings {
            root: path("tkc.ini"),
            ini: path("truekeys.ini"),
            prefs: Prefs::parse(PREFS),
        };
        ensure(&settings.ini, DEFAULT);
        ensure(&settings.root, PREFS);
        use std::os::windows::io::AsRawHandle;
        let session_log = fs::File::create(dir.join("tkc.log")).unwrap();
        log::use_session(session_log.as_raw_handle() as usize);
        overlay::enable();
        // Script the same foreground polling loop without sending user input.
        let key = core::cell::Cell::new(0);
        let mut frames = [
            (false, 36, false),
            (true, 0, false),
            (true, 36, true),
            (true, 36, true),
            (true, 0, true),
            (true, 9, true),
            (true, 0, true),
            (true, 36, false),
            (true, 0, false),
            (true, 36, true),
            (false, 0, false),
            (true, 0, false),
            (true, 36, true),
            (true, 0, true),
            (true, RIGHT, true),
            (true, 0, true),
            (true, ENTER, true),
            (true, 0, true),
            (true, RIGHT, true),
            (true, 0, true),
            (true, ESC, true), // discard the slider preview
            (true, 0, true),
            (true, ESC, true), // return to categories
            (true, 0, true),
            (true, ESC, false),
        ]
        .into_iter();
        let mut expected = false;
        let test_settings = Settings {
            root: settings.root.clone(),
            ini: settings.ini.clone(),
            prefs: settings.prefs,
        };
        unsafe {
            session(
                test_settings,
                || {
                    assert_eq!(overlay::open(), expected);
                    if expected {
                        assert!(overlay::picture().unwrap().len() > 10000);
                    }
                    let (focused, k, open) = frames.next()?;
                    key.set(k);
                    expected = open;
                    Some(focused.then_some(0))
                },
                |vk| key.get() == vk,
                |_| {},
            );
        }
        assert!(!overlay::open());
        // VODKA keeps editor input ownership even when the game reports a
        // recent (but obscured) movie frame. Closing must resume reload gating.
        overlay::set_vodka(true);
        overlay::presented(win::now_ms());
        let mut frames = [(true, 36, false), (true, 0, true), (true, RIGHT, true),
                          (false, 0, true), (true, 0, false)].into_iter();
        unsafe {
            session(
                Settings { root: settings.root.clone(), ini: settings.ini.clone(), prefs: settings.prefs },
                || {
                    let (focused, k, is_open) = frames.next()?;
                    assert_eq!(overlay::open(), is_open);
                    assert!(overlay::picture().is_none());
                    if is_open {
                        assert_eq!(overlay::wait_at(win::now_ms(), false), overlay::Wait::Editor);
                    }
                    key.set(k);
                    Some(focused.then_some(0))
                },
                |vk| key.get() == vk,
                |_| {},
            );
        }
        assert!(!overlay::open());
        overlay::set_vodka(false);
        phone_up_during_popup(&mut settings);
        key_pressure_settings(&mut settings);
        fs::write(dir.join("truekeys.ini"), DEFAULT).unwrap();
        let mut e = settings.open();
        assert_eq!(e.focus, Focus::Categories);
        for k in [LEFT, ENTER, RIGHT, RIGHT, DOWN, UP, LEFT, RIGHT] {
            settings.input(&mut e, k, false).unwrap();
        }
        assert_eq!(e.focus, Focus::Settings);
        assert_eq!((e.page, e.index), (0, 0));
        assert_eq!(read(&settings.ini).unwrap(), DEFAULT);
        settings.input(&mut e, ENTER, false).unwrap();
        assert_eq!(e.focus, Focus::Slider(100));
        settings.input(&mut e, LEFT, true).unwrap();
        assert_eq!(e.focus, Focus::Slider(75));
        settings.input(&mut e, DOWN, false).unwrap();
        assert_eq!(e.index, 0);
        settings.input(&mut e, ESC, false).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        assert_eq!(read(&settings.ini).unwrap(), DEFAULT);
        settings.input(&mut e, ENTER, false).unwrap();
        settings.input(&mut e, RIGHT, false).unwrap();
        assert_eq!(e.focus, Focus::Slider(105));
        assert_eq!(read(&settings.ini).unwrap(), DEFAULT);
        settings.input(&mut e, ENTER, false).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        assert_eq!(
            crate::config::Config::parse(&read(&settings.ini).unwrap())
                .0
                .mouse
                .sensitivity,
            1.05
        );
        settings.input(&mut e, LEFT, false).unwrap();
        for _ in 0..4 {
            settings.input(&mut e, DOWN, false).unwrap();
        }
        assert_eq!((e.focus, e.page, e.index), (Focus::Categories, 4, 0));
        settings.input(&mut e, ENTER, false).unwrap();
        assert_eq!(e.focus, Focus::Categories);
        settings.input(&mut e, RIGHT, false).unwrap();
        settings.input(&mut e, 0x22, false).unwrap();
        assert_eq!(e.index, VISIBLE);
        settings.input(&mut e, LEFT, false).unwrap();
        settings.input(&mut e, RIGHT, false).unwrap();
        assert_eq!(e.index, VISIBLE);
        settings.input(&mut e, 0x21, false).unwrap();
        settings.input(&mut e, ENTER, false).unwrap();
        assert_eq!(e.focus, Focus::Capture);
        settings.input(&mut e, ESC, false).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        settings.input(&mut e, ENTER, false).unwrap();
        settings.input(&mut e, 74, false).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        assert!(read(&settings.ini).unwrap().contains("\nJ = VEH_HORN"));
        settings.input(&mut e, ESC, false).unwrap();
        for _ in 0..5 {
            settings.input(&mut e, 9, true).unwrap();
        }
        assert_eq!((e.page, e.focus), (SYSTEM, Focus::Categories));
        settings.input(&mut e, ENTER, false).unwrap();
        assert!(Prefs::read(&settings.root).enabled);
        settings.input(&mut e, RIGHT, false).unwrap();
        settings.input(&mut e, ENTER, false).unwrap();
        assert!(!Prefs::read(&settings.root).enabled);
        e.index = 1;
        settings.input(&mut e, ENTER, false).unwrap();
        settings.input(&mut e, 45, false).unwrap();
        assert_eq!(Prefs::read(&settings.root).toggle, 45);
        fs::write(dir.join("truekeys.ini"), "externally changed").unwrap();
        settings.input(&mut e, 9, false).unwrap();
        assert_eq!((e.page, e.focus), (0, Focus::Categories));
        for k in [RIGHT, ENTER, RIGHT] {
            settings.input(&mut e, k, false).unwrap();
        }
        assert!(settings.input(&mut e, ENTER, false).is_err());
        assert_eq!(read(&settings.ini).unwrap(), "externally changed");
        // Share the single Windows API and overlay test session.
        reset_controls(&mut settings, &dir);
        #[cfg(all(target_env = "msvc", windows))]
        unsafe {
            // Confirm real exception logging into the isolated session file.
            assert!(crate::tkc_popup::fields(1).is_none());
        }
        log::use_session(usize::MAX);
        drop(session_log);
        let lines = fs::read_to_string(dir.join("tkc.log")).unwrap();
        assert!(lines.contains("TKC rebind PHONE: N -> Up"));
        assert!(lines.contains("TKC reload deferred: Editor"));
        #[cfg(all(target_env = "msvc", windows))]
        assert!(lines.contains("exception=0xc0000005"));
    }

    #[test]
    fn defaults_use_the_detected_host() {
        for vodka in [true, false] {
            let (cfg, notes) = crate::config::Config::parse(&control_defaults(vodka));
            assert!(notes.is_empty());
            assert_eq!(cfg.vodka, vodka);
            assert_eq!(cfg.mouse.sensitivity, 1.0);
        }
    }

    fn reset_controls(settings: &mut Settings, dir: &std::path::Path) {
        use std::fs;
        let prefs = read(&settings.root).unwrap();
        let backup = dir.join("truekeys.ini.tkc-backup");
        let ini = dir.join("truekeys.ini");
        let mut press = |e: &mut Editor, keys: &[u16]| -> Result<(), &'static str> {
            for &key in keys {
                settings.input(e, key, false)?;
            }
            Ok(())
        };
        let custom = DEFAULT.replace("G = VEH_HORN", "J = VEH_HORN")
            .replace("aim_sensitivity = 0.7", "aim_sensitivity = 2.5");
        fs::write(&ini, &custom).unwrap();
        let mut e = Editor::new(custom.clone(), false, 45);
        press(&mut e, &[UP, RIGHT, DOWN, DOWN, ENTER]).unwrap();
        assert_eq!((e.page, e.index, e.focus), (SYSTEM, RESET_ROW, Focus::Reset { confirm: false }));
        press(&mut e, &[ENTER, ENTER, RIGHT, ESC, ENTER, RIGHT, LEFT, ENTER]).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        assert_eq!(fs::read_to_string(&ini).unwrap(), custom);
        assert!(!backup.exists());
        press(&mut e, &[ENTER, RIGHT]).unwrap();
        fs::write(&ini, "another editor").unwrap();
        assert!(press(&mut e, &[ENTER]).is_err());
        assert_eq!(fs::read_to_string(&ini).unwrap(), "another editor");
        assert!(!backup.exists());
        fs::write(&ini, &custom).unwrap();
        fs::create_dir(&backup).unwrap();
        assert_eq!(press(&mut e, &[ENTER, RIGHT, ENTER]), Err("BACKUP FAILED / RESET CANCELLED"));
        assert_eq!(fs::read_to_string(&ini).unwrap(), custom);
        fs::remove_dir(&backup).unwrap();

        for vodka in [true, false] {
            overlay::set_vodka(vodka);
            let before = e.ini.clone();
            press(&mut e, &[ENTER, RIGHT, ENTER]).unwrap();
            assert_eq!(e.focus, Focus::Settings);
            assert_eq!(e.ini, control_defaults(vodka));
            assert!(e.ini.contains("G = VEH_HORN"));
            assert!(e.ini.contains("aim_sensitivity = 0.7"));
            assert_eq!(fs::read_to_string(&ini).unwrap(), e.ini);
            assert_eq!(fs::read_to_string(&backup).unwrap(), before);
            assert_eq!((e.enabled, e.toggle), (false, 45));
            press(&mut e, &[ENTER, RIGHT, ENTER]).unwrap();
            assert_eq!(e.status, "ALREADY AT DEFAULTS");
            assert_eq!(fs::read_to_string(&backup).unwrap(), before);
        }
        assert_eq!(read(&settings.root).unwrap(), prefs);
    }

    fn key_pressure_settings(settings: &mut Settings) {
        use crate::config::Config;
        // A 0.3.6 configuration has no steering entries.
        let previous = read(&settings.ini).unwrap();
        let legacy = previous.lines().filter(|l| !l.starts_with("steering_"))
            .collect::<Vec<_>>().join("\r\n");
        save(&settings.ini, &previous, &legacy).unwrap();
        let mut e = settings.open();
        for key in [UP, UP, RIGHT, DOWN, ENTER, RIGHT] {
            settings.input(&mut e, key, false).unwrap();
        }
        assert_eq!((e.page, e.focus), (PRESSURE, Focus::Slider(11)));
        settings.input(&mut e, ESC, false).unwrap();
        assert_eq!(read(&settings.ini).unwrap(), legacy);
        for (index, arrow) in [(1, RIGHT), (2, RIGHT), (3, LEFT), (4, LEFT)] {
            e.index = index;
            settings.input(&mut e, ENTER, false).unwrap();
            settings.input(&mut e, arrow, true).unwrap();
            settings.input(&mut e, ENTER, false).unwrap();
        }
        for index in [0, 5, 6] {
            e.index = index;
            settings.input(&mut e, ENTER, false).unwrap();
        }
        assert_eq!(e.focus, Focus::Capture);
        settings.input(&mut e, 0xA5, false).unwrap();
        assert_eq!(e.focus, Focus::Settings);
        let saved = settings.open().ini;
        let (cfg, notes) = Config::parse(&saved);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(cfg.steering, crate::config::Steering {
            enabled: false, initial: 15, maximum: 95, rise_ms: 475, return_ms: 50, progressive: false,
        });
        assert_eq!(cfg.pressure_key, Some(0xA5));
        assert!(saved.contains("Up = PHONE"));
        assert!(overlay::pending());
        overlay::applied(saved);
        let _ = overlay::take_prompt_config();
    }

    fn phone_up_during_popup(settings: &mut Settings) {
        use overlay::Wait;
        use crate::{config::Config, icons};
        let mut e = settings.open();
        let before = Config::parse(&e.ini).0;
        overlay::publish(Some(e.view("TEST").native()));
        for k in [DOWN, RIGHT] {
            settings.input(&mut e, k, false).unwrap();
        }
        for _ in 0..e.count() {
            if e.binding() == Some(("PHONE", 0x4e)) { break; }
            settings.input(&mut e, DOWN, false).unwrap();
        }
        assert_eq!(e.binding(), Some(("PHONE", 0x4e)));
        settings.input(&mut e, ENTER, false).unwrap();
        assert_eq!(e.focus, Focus::Capture);
        settings.input(&mut e, UP, false).unwrap();
        assert_eq!(e.binding(), Some(("PHONE", UP)));
        assert_eq!(e.focus, Focus::Settings);
        assert!(overlay::pending());
        assert!(!overlay::can_reload(false));
        assert!(overlay::take_prompt_config().is_none());
        let saved = read(&settings.ini).unwrap();
        assert!(saved == DEFAULT.replacen("N = PHONE", "Up = PHONE", 1),
                "only the phone binding should change");
        assert_eq!(icons::key_for_action(&before, "foot", "PHONE"), Some(0x4e));
        overlay::publish(None);
        let now = win::now_ms();
        assert_eq!(overlay::wait_at(now, false), Wait::Closing);
        let popup = b"INPUT_PHONE_NOTIFICATION_REJECT\0";
        let at = now + 1_000;
        unsafe { crate::glyphs::observe_popup(0, 1, popup.as_ptr() as usize, at) };
        assert_eq!(overlay::wait_at(at + 749, false), Wait::Popup);
        assert!(overlay::take_prompt_config().is_none());
        assert_eq!(overlay::wait_at(at + 750, true), Wait::Mapper);
        assert_eq!(overlay::wait_at(at + 750, false), Wait::Ready);
        overlay::applied(saved);
        let (after, notes) = Config::parse(&overlay::take_prompt_config().unwrap());
        assert!(notes.is_empty());
        assert_eq!(icons::key_for_action(&after, "foot", "PHONE"), Some(UP));
        assert_eq!(icons::key_for_action(&after, "menu", "FRONTEND_UP"), Some(UP));
        assert!(!overlay::pending());
        assert!(overlay::take_prompt_config().is_none());
    }
}
