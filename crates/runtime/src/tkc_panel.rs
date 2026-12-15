//! One editor and layout for the game's GFx renderer and the startup fallback.
use crate::config::{key_code, key_name, Config, Steering};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use truekeys_controls::tkc_overlay as overlay;

pub const PAGES: [&str; 14] = [
    "MOUSE",
    "ON FOOT",
    "AIMING",
    "MELEE",
    "LAND VEHICLES",
    "WATERCRAFT",
    "AIRCRAFT",
    "BICYCLE",
    "SWIMMING",
    "PARACHUTE",
    "MENU AND MAP",
    "CONTEXT",
    "KEY PRESSURE",
    "SYSTEM",
];
pub const SYSTEM: usize = PAGES.len() - 1;
pub const RESET_ROW: usize = 2;
pub const PRESSURE: usize = SYSTEM - 1;
const PRESSURE_LABELS: [&str; 7] = [
    "PROGRESSIVE STEERING", "INITIAL STRENGTH", "TIME TO FULL TURN", "RETURN TO CENTER",
    "MAXIMUM STRENGTH", "STEERING CURVE", "TRIGGER PRESSURE KEY",
];

struct Range {
    key: &'static str,
    value: u16,
    min: u16,
    max: u16,
    step: u16,
}

fn steering_range(s: Steering, index: usize) -> Option<Range> {
    let (key, value, min, max, step) = match index {
        1 => ("steering_initial", s.initial.min(s.maximum), 1, s.maximum, 1),
        2 => ("steering_rise_ms", s.rise_ms, 25, 1500, 25),
        3 => ("steering_return_ms", s.return_ms, 0, 500, 10),
        4 => ("steering_max", s.maximum, s.initial.min(s.maximum), 100, 1),
        _ => return None,
    };
    Some(Range { key, value, min, max, step })
}

const MOUSE: [(&str, &str); 5] = [
    ("sensitivity", "LOOK"),
    ("aim_sensitivity", "AIM"),
    ("vehicle_sensitivity", "VEHICLE"),
    ("vertical_sensitivity", "VERTICAL"),
    ("wheel_sensitivity", "RADIAL WHEEL"),
];
pub const VISIBLE: usize = 9;
const LIST_TOP: i32 = 184;
const ROW_STEP: i32 = 57;
const TRACK_H: i32 = VISIBLE as i32 * ROW_STEP - 6;
const TRACK_X: i32 = 1120;
const FRAME: u32 = 0x344555;
const STATUS: u32 = 0x9EAEBD;
const WHITE: u32 = 0xF5F7FA;
const MINT: u32 = 0x55E0BF;
const NAVY: u32 = 0x111921;
const GOLD: u32 = 0xFFC970;

#[derive(Clone, Debug)]
pub struct Row {
    line: usize,
    section: String,
    target: String,
    code: u16,
    pub title: String,
    page: usize,
}

fn native_page(a: &str) -> usize {
    let any = |names: &[&str]| names.iter().any(|n| a.starts_with(n));
    if any(&[
        "VEH_FLY_",
        "VEH_PLANE_",
        "VEH_HELI_",
        "VEH_DROP_PROJECTILE",
        "VEH_RAPPEL",
        "SCRIPTED_FLY_",
    ]) {
        6
    } else if any(&["VEH_BOAT_", "VEH_OAR_", "VEH_DOCK", "VEH_UNDOCK"]) {
        5
    } else if any(&["VEH_PUSHBIKE_", "VEH_BICYCLE"]) {
        7
    } else if any(&["VEH_", "VEHICLE_"]) {
        4
    } else if a.starts_with("MELEE_") || a == "SHOVE" {
        3
    } else if any(&["PARACHUTE_"]) {
        9
    } else if any(&["DIVE", "SWIM"]) {
        8
    } else if any(&[
        "AIM",
        "ATTACK",
        "DRAW_WEAPON",
        "RELOAD",
        "COVER_AIM",
        "INTERACT_LOCKON",
        "SNIPER",
        "TOGGLE_WEAPON_SCOPE",
        "SWITCH_SHOULDER",
        "QUICK_THROW_AIM",
    ]) {
        2
    } else if any(&[
        "FRONTEND_",
        "GAME_MENU_",
        "MAP_",
        "SHOP_",
        "HUD_",
        "RADIAL_MENU_",
        "DOCUMENT_",
        "POI_",
        "FEED_",
    ]) {
        10
    } else if any(&[
        "MINIGAME_",
        "CONTEXT",
        "SCRIPT_",
        "ID_",
        "DANCE_",
        "SPORTS_",
        "LOCKPICK_",
        "AMBIENT_",
    ]) {
        11
    } else {
        1
    }
}

fn code_line(l: &str) -> &str {
    l.split('#')
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('\u{feff}')
}
fn section_name(l: &str) -> Option<&str> {
    code_line(l)
        .strip_prefix('[')?
        .strip_suffix(']')?
        .split(':')
        .next()
        .map(str::trim)
}
fn tokens(v: &str) -> impl Iterator<Item = &str> {
    v.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
}
fn clean(t: &str) -> String {
    t.trim_start_matches("INPUT_")
        .trim_start_matches('@')
        .replace(['_', ':', '*', '(', ')', '@', '.'], " ")
        .to_ascii_uppercase()
}
fn rows(ini: &str) -> Vec<Row> {
    let mut list = Vec::new();
    let mut sec = "";
    for (line, l) in ini.lines().enumerate() {
        if let Some(s) = section_name(l) {
            sec = s;
            continue;
        }
        if matches!(sec, "" | "options" | "mouse" | "groups") {
            continue;
        }
        let Some((key, rhs)) = code_line(l).split_once('=') else {
            continue;
        };
        let Some(code) = key_code(key) else { continue };
        if (0x7c..=0x87).contains(&code) || rhs.trim().is_empty() {
            continue;
        }
        if sec == "native" {
            for word in tokens(rhs) {
                let a = word.trim_start_matches("INPUT_");
                if a == "SPECIAL_ABILITY" {
                    continue;
                } // combined key, managed by [common]
                list.push(Row {
                    line,
                    section: sec.into(),
                    target: word.into(),
                    code,
                    title: clean(a),
                    page: native_page(a),
                });
            }
        } else {
            let page = match sec {
                "foot" | "common" => 1,
                "aim" => 2,
                "vehicle" | "car" | "motorbike" | "passenger" => 4,
                "boat" => 5,
                "plane" | "heli" => 6,
                "bicycle" => 7,
                "menu" | "map" | "wheel" => 10,
                _ => 11,
            };
            let first = tokens(rhs).next().unwrap_or("");
            let title = match first {
                "@LS_UP" => "MOVE FORWARD",
                "@LS_DOWN" => "MOVE BACK",
                "@LS_LEFT" => "MOVE LEFT",
                "@LS_RIGHT" => "MOVE RIGHT",
                "ID_132*-1" if sec == "car" => "FORKS / ARM UP",
                "ID_132" if sec == "car" => "FORKS / ARM DOWN",
                "VEH_PUSHBIKE_PEDAL" => "PEDAL",
                "LOCKPICK_LEFT_UD*-1" if sec == "vehicle" => "THROTTLE",
                "LOCKPICK_LEFT_LR*-1" if sec == "boat" => "TURN LEFT",
                "LOCKPICK_LEFT_LR" if sec == "boat" => "TURN RIGHT",
                _ => first,
            };
            list.push(Row {
                line,
                section: sec.into(),
                target: rhs.trim().into(),
                code,
                title: format!("{} / {}", clean(sec), clean(title)),
                page,
            });
        }
    }
    list.sort_by_key(|r| {
        (
            r.page,
            match r.title.as_str() {
                "VEH HORN"
                | "VEH DROP PROJECTILE"
                | "JUMP"
                | "AIM"
                | "PARACHUTE DEPLOY"
                | "DIVE"
                | "MELEE ATTACK" => 0,
                "CAR / FORKS / ARM UP" | "CAR / FORKS / ARM DOWN" => 0,
                "VEH HANDBRAKE" | "VEH EXIT" | "VEH BRAKE" | "VEH HEADLIGHT NEXT" => 1,
                _ if r.section != "native" => 1,
                _ => 2,
            },
        )
    });
    list
}

fn replace_line(text: &str, n: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len() + 48);
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        if idx != n {
            out.push_str(line);
            continue;
        }
        out.push_str(replacement);
        out.push_str(&line[line.trim_end_matches(['\r', '\n']).len()..]);
    }
    out
}
pub fn set_value(ini: &str, section: &str, key: &str, value: &str) -> String {
    let mut sec = "";
    let mut head = None;
    let mut found = None;
    for (idx, l) in ini.lines().enumerate() {
        if let Some(s) = section_name(l) {
            sec = s;
            if s == section {
                head = Some(idx)
            }
            continue;
        }
        if (sec == section || section.is_empty())
            && code_line(l)
                .split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        {
            found = Some((idx, l));
        }
    }
    let eol = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let val = format!("{key} = {value}");
    if let Some((idx, l)) = found {
        let comment = l
            .find('#')
            .map(|i| format!("  {}", &l[i..]))
            .unwrap_or_default();
        return replace_line(ini, idx, &format!("{val}{comment}"));
    }
    if let Some(i) = head {
        return replace_line(
            ini,
            i,
            &format!("{}{eol}{val}", ini.lines().nth(i).unwrap_or("")),
        );
    }
    let heading = if section.is_empty() {
        String::new()
    } else {
        format!("[{section}]{eol}")
    };
    format!("{ini}{eol}{heading}{val}{eol}")
}
fn rebind(ini: &str, row: &Row, new: u16) -> Result<String, &'static str> {
    if row.code == new {
        return Ok(ini.into());
    }
    let key = key_name(new);
    if key_code(&key) != Some(new) || !crate::glyphs::keycap_codes().contains(&new) {
        return Err("NO KEYCAP FOR THIS KEY");
    }
    let line = ini.lines().nth(row.line).ok_or("RELOAD SETTINGS")?;
    let (old, rhs) = code_line(line).split_once('=').ok_or("RELOAD SETTINGS")?;
    if key_code(old) != Some(row.code) {
        return Err("RELOAD SETTINGS");
    }
    let mut out;
    if row.section == "native" {
        let others: Vec<_> = tokens(rhs).filter(|w| *w != row.target).collect();
        let eol = if ini.contains("\r\n") { "\r\n" } else { "\n" };
        let comment = line
            .find('#')
            .map(|i| format!("  {}", &line[i..]))
            .unwrap_or_default();
        let keep = if others.is_empty() {
            String::new()
        } else {
            format!("{} = {}{eol}", old.trim(), others.join(" "))
        };
        out = replace_line(
            ini,
            row.line,
            &format!("{keep}{key} = {}{comment}", row.target),
        );
        if row.target == "AIM" {
            out = set_value(&out, "options", "aim_key", &key);
        }
    } else {
        // With two rows for the same key the parser keeps only the last.
        // Reject that collision, including empty overrides such as [plane] A=.
        let mut sec = "";
        for l in ini.lines() {
            if let Some(s) = section_name(l) {
                sec = s;
                continue;
            }
            if sec == row.section
                && code_line(l)
                    .split_once('=')
                    .is_some_and(|(k, _)| key_code(k) == Some(new))
            {
                return Err("KEY IN USE IN THIS SECTION");
            }
        }
        let (_, v) = line.split_once('=').ok_or("RELOAD SETTINGS")?;
        out = replace_line(ini, row.line, &format!("{key} ={v}"));
    }
    if !Config::parse(&out).1.is_empty() {
        return Err("CHECK TRUEKEYS INI");
    }
    Ok(out)
}

/// Only an explicit edit can consume arrow keys as a value change.
/// The slider holds a preview until Enter confirms it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Categories,
    Settings,
    Slider(u16),
    Capture,
    Reset { confirm: bool },
}

pub struct Editor {
    pub page: usize,
    pub index: usize,
    pub focus: Focus,
    first: usize,
    pub status: String,
    pub ini: String,
    pub enabled: bool,
    pub toggle: u16,
    sliders: [u16; 5],
    steering: Steering,
    pressure_key: Option<u16>,
    rows: Vec<Row>,
}
impl Editor {
    pub fn new(ini: String, enabled: bool, toggle: u16) -> Self {
        let (cfg, notes) = Config::parse(&ini);
        let m = cfg.mouse;
        let sliders = [
            m.sensitivity,
            m.aim_sensitivity,
            m.vehicle_sensitivity,
            m.vertical_sensitivity,
            m.wheel_sensitivity,
        ]
        .map(|v| (v * 100.0 + 0.5) as u16);
        let status = if ini.is_empty() {
            "TRUEKEYS INI UNAVAILABLE"
        } else if !notes.is_empty() {
            "CHECK TRUEKEYS INI"
        } else {
            ""
        };
        Self {
            rows: rows(&ini),
            page: 0,
            index: 0,
            focus: Focus::Categories,
            first: 0,
            status: status.into(),
            ini,
            enabled,
            toggle,
            sliders,
            steering: cfg.steering,
            pressure_key: cfg.pressure_key,
        }
    }
    fn items(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.page == self.page)
    }
    pub fn count(&self) -> usize {
        match self.page {
            0 => MOUSE.len(),
            SYSTEM => RESET_ROW + 1,
            PRESSURE => PRESSURE_LABELS.len(),
            _ => self.items().count(),
        }
    }
    pub fn section(&mut self, delta: i32) {
        self.page = (self.page as i32 + delta).rem_euclid(PAGES.len() as i32) as usize;
        self.index = 0;
        self.first = 0;
        self.focus = Focus::Categories;
    }
    // Move the viewport just far enough to reveal the selected row.
    fn reveal(&mut self, count: usize) {
        let min = (self.index + 1).saturating_sub(VISIBLE);
        let max = self.index.min(count.saturating_sub(VISIBLE));
        self.first = self.first.clamp(min, max);
    }
    pub fn shift(&mut self, delta: i32) {
        let count = self.count();
        let n = count.max(1) as i32;
        let pos = self.index as i32 + delta;
        self.index = if delta.abs() == 1 {
            pos.rem_euclid(n)
        } else {
            // Page keys scroll the whole view, keeping the cursor at the
            // same screen position until we reach an end of the list.
            self.first = (self.first as i32 + delta).max(0) as usize;
            pos.clamp(0, n - 1)
        } as usize;
        self.reveal(count);
    }
    pub fn pressure_enter(&mut self) -> Result<Option<String>, &'static str> {
        if self.ini.is_empty() {
            return Err("TRUEKEYS INI UNAVAILABLE");
        }
        let (key, value) = match self.index {
            0 => ("steering_enabled", if self.steering.enabled { "off" } else { "on" }),
            5 => ("steering_curve", if self.steering.progressive { "linear" } else { "progressive" }),
            6 => {
                self.focus = Focus::Capture;
                return Ok(None);
            }
            _ => {
                let r = steering_range(self.steering, self.index).ok_or("NO SLIDER")?;
                self.focus = Focus::Slider(r.value);
                return Ok(None);
            }
        };
        Ok(Some(set_value(&self.ini, "options", key, value)))
    }

    pub fn adjust(&mut self, value: u16, right: bool, shift: bool) {
        let (min, max, step) = if self.page == PRESSURE {
            let Some(r) = steering_range(self.steering, self.index) else { return };
            (r.min, r.max, r.step)
        } else {
            (5, 1000, 5)
        };
        let delta = if shift { step * 5 } else { step };
        let next = if right { value.saturating_add(delta) } else { value.saturating_sub(delta) };
        self.focus = Focus::Slider(next.clamp(min, max));
    }

    fn preview_steering(&self) -> Steering {
        let mut s = self.steering;
        if let Focus::Slider(v) = self.focus {
            match self.index {
                1 => s.initial = v,
                2 => s.rise_ms = v,
                3 => s.return_ms = v,
                4 => s.maximum = v,
                _ => {}
            }
        }
        s
    }

    pub fn start_slider(&mut self) -> Result<(), &'static str> {
        if self.ini.is_empty() {
            return Err("TRUEKEYS INI UNAVAILABLE");
        }
        self.focus = Focus::Slider(self.sliders[self.index]);
        Ok(())
    }
    pub fn slider_change(&self, value: u16) -> Result<String, &'static str> {
        if self.ini.is_empty() {
            return Err("TRUEKEYS INI UNAVAILABLE");
        }
        if self.page == PRESSURE {
            let r = steering_range(self.steering, self.index).ok_or("NO SLIDER")?;
            let next = value.clamp(r.min, r.max);
            if next == r.value { return Ok(self.ini.clone()); }
            return Ok(set_value(&self.ini, "options", r.key, &next.to_string()));
        }
        if value == self.sliders[self.index] {
            return Ok(self.ini.clone());
        }
        let v = value.clamp(5, 1000);
        Ok(set_value(
            &self.ini,
            "mouse",
            MOUSE[self.index].0,
            &format!("{}.{:02}", v / 100, v % 100),
        ))
    }
    pub fn binding(&self) -> Option<(&str, u16)> {
        self.items().nth(self.index).map(|row| (row.target.as_str(), row.code))
    }
    pub fn changed(&self, code: u16) -> Result<String, &'static str> {
        if code == self.toggle || code == 27 || (0x7c..=0x87).contains(&code) {
            return Err("RESERVED KEY");
        }
        if self.page == PRESSURE {
            let name = key_name(code);
            if key_code(&name) != Some(code) {
                return Err("UNAVAILABLE PRESSURE KEY");
            }
            return Ok(set_value(&self.ini, "options", "pressure_key", &name));
        }
        let r = self.items().nth(self.index).ok_or("NO BINDING")?;
        rebind(&self.ini, r, code)
    }
    pub fn accept(&mut self, ini: String) {
        let keep = self
            .items()
            .nth(self.index)
            .map(|r| (r.section.clone(), r.target.clone()));
        let mut next = Self::new(ini, self.enabled, self.toggle);
        next.page = self.page;
        let at = keep.and_then(|(section, target)| {
            next.items()
                .position(|r| r.section == section && r.target == target)
        });
        next.index = at.unwrap_or(self.index).min(next.count().saturating_sub(1));
        next.focus = Focus::Settings;
        next.first = self.first;
        next.reveal(next.count());
        next.status = "SAVED / APPLIES AFTER MENU AND POPUPS CLOSE".into();
        *self = next;
    }
    pub fn view(&self, runtime: &str) -> View {
        let mut v = View(Vec::new());
        v.rect(0, 0, W, H, NAVY);
        v.rect(0, 0, W, 6, MINT);
        v.text(38, 67, 39, 480, WHITE, "TRUEKEYS");
        v.text(310, 66, 19, 200, MINT, "TKC / 0.3.7");
        v.text(751, 63, 20, 365, MINT, runtime);
        let left = self.focus == Focus::Categories;
        let editing = matches!(self.focus, Focus::Slider(_) | Focus::Capture | Focus::Reset { .. });
        let accent = if editing { GOLD } else { MINT };
        v.frame(14, 282, left);
        v.frame(308, 838, !left);
        for (i, p) in PAGES.iter().enumerate() {
            let y = 119 + i as i32 * 42;
            let on = i == self.page;
            if on {
                v.rect(26, y, 258, 38, if left { 0x203D40 } else { 0x23303D });
                v.rect(26, y, 4, 38, if left { MINT } else { STATUS });
            }
            let colour = if !on { STATUS } else if left { MINT } else { WHITE };
            v.text(42, y + 27, 20, 230, colour, p);
        }
        let count = self.count();
        v.text(342, 154, 29, 530, WHITE, PAGES[self.page]);
        let counter = if left {
            let unit = match (self.page, count) {
                (0 | PRESSURE | SYSTEM, _) => "SETTINGS",
                (_, 1) => "BINDING",
                _ => "BINDINGS",
            };
            format!("{count} {unit}")
        } else {
            format!("{} / {}", (self.index + 1).min(count), count)
        };
        v.text(945, 152, 19, 174, STATUS, &counter);
        let scroll = scrollbar(count, self.first);
        let row_w = if scroll.is_some() { 782 } else { 802 };
        if let Some((top, height)) = scroll {
            v.rect(TRACK_X, LIST_TOP, 8, TRACK_H, 0x293746);
            v.rect(TRACK_X, top, 8, height, if left { STATUS } else { MINT });
        }
        for i in self.first..count.min(self.first + VISIBLE) {
            let j = (i - self.first) as i32;
            let y = LIST_TOP + j * if self.page == 0 { 93 } else { ROW_STEP };
            let sel = !left && self.index == i;
            let colour = if sel { accent } else { WHITE };
            let height = if self.page == 0 { 81 } else { ROW_STEP - 6 };
            let bg = if !sel { 0x19242E } else if editing { 0x403628 } else { 0x203D40 };
            v.rect(326, y, row_w, height, bg);
            if sel {
                v.rect(326, y, 5, height, accent);
            }
            let label = if self.page == 0 {
                let level = match self.focus {
                    Focus::Slider(value) if sel => i32::from(value),
                    _ => i32::from(self.sliders[i]),
                };
                v.rect(358, y + 58, 733, 5, 0x415263);
                let x = 733 * level.clamp(0, 1000) / 1000;
                v.rect(358, y + 58, x, 5, if sel { accent } else { 0x469F91 });
                v.rect(353 + x, y + 51, 11, 19, if sel { accent } else { WHITE });
                (MOUSE[i].1.to_string(), format!("{level}%"))
            } else if self.page == PRESSURE {
                let s = self.preview_steering();
                let value = if let Some(r) = steering_range(s, i) {
                    let unit = if matches!(i, 2 | 3) { " MS" } else { "%" };
                    let pos = 202 * i32::from(r.value) / i32::from(r.max);
                    v.rect(694, y + 24, 202, 5, FRAME);
                    v.rect(694, y + 24, pos, 5, if sel { accent } else { 0x469F91 });
                    v.rect(690 + pos, y + 18, 9, 17, if sel { accent } else { WHITE });
                    format!("{}{unit}", r.value)
                } else {
                    match i {
                        0 => if s.enabled { "ON" } else { "OFF" }.into(),
                        5 => if s.progressive { "PROGRESSIVE" } else { "LINEAR" }.into(),
                        _ => self.pressure_key.map(|k| key_name(k).to_ascii_uppercase())
                            .unwrap_or_else(|| "OFF".into()),
                    }
                };
                (PRESSURE_LABELS[i].into(), value)
            } else if self.page == SYSTEM {
                if i == RESET_ROW {
                    ("RESET TO DEFAULTS".into(), "REVIEW".into())
                } else if i == 0 {
                    (
                        "TRUEKEYS ON NEXT LAUNCH".into(),
                        if self.enabled { "ON" } else { "OFF" }.into(),
                    )
                } else {
                    (
                        "MENU KEY".into(),
                        key_name(self.toggle).to_ascii_uppercase(),
                    )
                }
            } else {
                let Some(row) = self.items().nth(i) else {
                    continue;
                };
                let title = match row.title.as_str() {
                    "VEH HORN" => "HORN",
                    "VEH HANDBRAKE" => "HANDBRAKE",
                    "VEH EXIT" => "EXIT VEHICLE",
                    "VEH BRAKE" => "BRAKE / REVERSE",
                    "VEH HEADLIGHT NEXT" => "CYCLE HEADLIGHTS",
                    "VEH DROP PROJECTILE" => "DROP PROJECTILE",
                    "VEHICLE / PAD LS UP" => "VEHICLE / LEAN FORWARD",
                    "VEHICLE / PAD LS DOWN" => "VEHICLE / LEAN BACK",
                    other => other,
                };
                (title.into(), key_name(row.code).to_ascii_uppercase())
            };
            let waiting = self.focus == Focus::Capture && sel;
            let width = if self.page == PRESSURE && (1..=4).contains(&i) { 315 } else { 540 };
            v.text(358, y + 34, 22, width, colour, &label.0);
            v.text(
                936,
                y + 34,
                22,
                168,
                if waiting { GOLD } else { colour },
                if waiting { "PRESS KEY" } else { &label.1 },
            );
        }
        if self.page == 0 {
            v.text(
                355,
                681,
                18,
                735,
                STATUS,
                if editing { "STEP   5%       SHIFT   25%       RANGE   5% - 1000%" }
                else { "SENSITIVITY RANGE    5% - 1000%" },
            );
        }
        if self.page == PRESSURE {
            let s = self.preview_steering();
            v.text(345, 614, 18, 740, STATUS, "STEERING INPUT BY HOLD TIME");
            for (i, ms) in [50, 150, 350].into_iter().enumerate() {
                let x = 342 + 260 * i as i32;
                let pct = (s.strength(ms) * 100.0 + 0.5) as i32;
                v.rect(x, 631, 242, 54, 0x19242E);
                v.text(x + 13, 665, 19, 110, STATUS, &format!("{ms} MS"));
                v.text(x + 151, 665, 22, 86, accent, &format!("{pct}%"));
                v.rect(x, 684, 242 * pct / 100, 4, accent);
            }
        }
        if let Focus::Reset { confirm } = self.focus {
            v.rect(326, 370, 801, 314, 0x19242E);
            v.text(355, 413, 23, 740, GOLD, "RESET ALL TRUEKEYS CONTROLS");
            v.text(355, 464, 19, 740, WHITE, "REPLACES BINDINGS / MOUSE / TRUEKEYS OPTIONS");
            v.text(355, 501, 19, 740, STATUS, "KEEPS MENU KEY / STARTUP MODE / DEBUG");
            v.text(355, 538, 19, 740, STATUS, "BACKUP / TRUEKEYS.INI.TKC-BACKUP");
            for (x, selected, title) in [(355, !confirm, "CANCEL"), (738, confirm, "RESET")] {
                let colour = if confirm { GOLD } else { MINT };
                v.rect(x, 579, 358, 66, if selected { colour } else { FRAME });
                v.text(x + 131, 621, 22, 185, if selected { NAVY } else { WHITE }, title);
            }
        } else if self.page == SYSTEM {
            v.text(355, 380, 20, 720, STATUS, "CONTROL SCHEME FOLLOWS THE GAME");
            v.text(355, 425, 18, 720, STATUS, "DEFAULT / CLASSIC / LEFT HANDED");
        }
        let message = match self.focus {
            Focus::Reset { confirm: false } => "RIGHT TO SELECT RESET",
            Focus::Reset { confirm: true } => "ENTER TO RESTORE DEFAULTS",
            Focus::Capture if self.page == PRESSURE => "PRESS A NEW TRIGGER PRESSURE KEY",
            Focus::Capture if self.page == SYSTEM => "PRESS A NEW MENU KEY",
            Focus::Capture => "PRESS A KEY OR MOUSE BUTTON",
            Focus::Slider(_) if self.page == PRESSURE => "ADJUST STEERING / SHIFT FOR LARGER STEPS",
            Focus::Slider(_) => "ADJUSTING SENSITIVITY",
            _ if !self.status.is_empty() => &self.status,
            Focus::Categories => "CHOOSE A CATEGORY",
            Focus::Settings if self.page == 0 => "SELECT A SLIDER",
            Focus::Settings if self.page == PRESSURE && self.index == 6 => "TAP TO TOGGLE THE METER OR HOLD TO ADJUST",
            Focus::Settings if self.page == PRESSURE => "CARS / MOTORBIKES / BICYCLES",
            Focus::Settings if self.page == SYSTEM => "SELECT A SETTING",
            Focus::Settings => "SELECT A BINDING",
        };
        v.text(34, 758, 19, 1092, accent, message);
        let hints = match self.focus {
            Focus::Categories => [
                ("UP / DOWN", "CATEGORY"), ("RIGHT", "SETTINGS"), ("TAB", "NEXT"), ("ESC", "CLOSE"),
            ],
            Focus::Settings => [
                ("UP / DOWN", "SELECT"), ("LEFT", "BACK"),
                ("ENTER", if self.page == 0 { "EDIT" } else { "CHANGE" }),
                if scroll.is_some() { ("PGUP / PGDN", "PAGE") } else { ("ESC", "BACK") },
            ],
            Focus::Slider(_) => [
                ("LEFT / RIGHT", "ADJUST"), ("SHIFT", if self.page == PRESSURE { "5X STEP" } else { "25%" }), ("ENTER", "SAVE"), ("ESC", "CANCEL"),
            ],
            Focus::Reset { .. } => [
                ("LEFT / RIGHT", "SELECT"), ("ENTER", "CHOOSE"), ("ESC", "CANCEL"), ("", ""),
            ],
            Focus::Capture => [("ESC", "CANCEL"), ("", ""), ("", ""), ("", "")],
        };
        for ((key, action), x) in hints.iter().zip([34, 362, 610, 864]) {
            if !key.is_empty() {
                v.hint(x, key, action);
            }
        }
        v
    }
}
// Integer projection keeps both ends of the thumb aligned with the track.
fn scrollbar(count: usize, first: usize) -> Option<(i32, i32)> {
    if count <= VISIBLE {
        return None;
    }
    let h = (TRACK_H as usize * VISIBLE / count).max(28);
    let last = count - VISIBLE;
    let offset = (TRACK_H as usize - h) * first.min(last) / last;
    Some((LIST_TOP + offset as i32, h as i32))
}

pub const W: i32 = 1160;
pub const H: i32 = 834;
pub enum Draw {
    Rect(i32, i32, i32, i32, u32),
    Text(i32, i32, i32, i32, u32, String),
}
pub struct View(pub Vec<Draw>);
impl View {
    fn frame(&mut self, x: i32, w: i32, active: bool) {
        let (edge, colour) = if active { (4, MINT) } else { (2, FRAME) };
        self.rect(x, 102, w, 616, colour);
        self.rect(x + edge, 102 + edge, w - edge * 2, 616 - edge * 2, NAVY);
    }
    fn hint(&mut self, x: i32, key: &str, action: &str) {
        let w = 24 + key.len() as i32 * 12;
        self.rect(x, 778, w, 34, 0x293746);
        self.text(x + 12, 801, 17, w - 24, WHITE, key);
        self.text(x + w + 12, 801, 17, 114, STATUS, action);
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.0.push(Draw::Rect(x, y, w, h, c));
    }
    fn text(&mut self, x: i32, y: i32, z: i32, w: i32, c: u32, t: &str) {
        self.0.push(Draw::Text(x, y, z, w, c, t.into()));
    }
    pub fn native(&self) -> String {
        let mut s = String::with_capacity(150000);
        for command in &self.0 {
            match *command {
                Draw::Rect(x, y, w, h, c) => overlay::block(
                    &mut s,
                    c,
                    (380 + x) as f32,
                    (123 + y) as f32,
                    w as f32,
                    h as f32,
                ),
                Draw::Text(x, y, size, m, c, ref t) => overlay::label(
                    &mut s,
                    c,
                    t,
                    (380 + x) as f32,
                    (123 + y) as f32,
                    size as f32,
                    m as f32,
                ),
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{glyphs, icons};
    const DEFAULT: &str = include_str!("../../../config/truekeys.ini");
    #[test]
    fn all_pages_have_content_and_render() {
        let mut editor = Editor::new(DEFAULT.into(), true, 36);
        for page in 0..PAGES.len() {
            editor.page = page;
            assert!(editor.count() > 0, "{}", PAGES[page]);
            let spec = editor.view("WAITING FOR GAME").native();
            if matches!(page, 0 | 4 | 6) {
                std::fs::write(format!("../../target/panel-{page}.txt"), &spec).unwrap();
            }
            assert!(spec.starts_with("1120545,1.00,M,380.0,123.0"));
            let expected = editor.view("WAITING FOR GAME").0.len();
            assert!(expected >= 30);
            assert_eq!(spec.lines().count(), expected, "{}", PAGES[page]);
            assert!(!spec.contains('\0'));
        }
    }
    #[test]
    fn frames_follow_focus_and_short_pages_have_no_scrollbar() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        for page in 0..PAGES.len() {
            e.page = page;
            let count = e.count();
            for focus in [Focus::Categories, Focus::Settings] {
                e.focus = focus;
                let v = e.view("WAITING FOR GAME");
                let active = |x| v.0.iter().any(|d| matches!(d, Draw::Rect(px, 102, _, 616, MINT) if *px == x));
                assert_eq!(active(14), focus == Focus::Categories);
                assert_eq!(active(308), focus == Focus::Settings);
                let bars = v.0.iter().filter(|d| matches!(d, Draw::Rect(TRACK_X, _, 8, _, _))).count();
                assert_eq!(bars, if count > VISIBLE { 2 } else { 0 });
            }
        }
        for count in 0..=VISIBLE {
            assert_eq!(scrollbar(count, 0), None);
        }
        assert!(scrollbar(VISIBLE + 1, 0).is_some());
    }

    #[test]
    fn list_scrolls_one_row_at_a_time_and_reaches_the_last_binding() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = 4;
        e.focus = Focus::Settings;
        let n = e.count();
        e.shift(VISIBLE as i32);
        assert_eq!((e.index, e.first), (VISIBLE, VISIBLE));
        e.shift(-(VISIBLE as i32));
        assert_eq!((e.index, e.first), (0, 0));
        let (top, h) = scrollbar(n, 0).unwrap();
        assert_eq!(top, LIST_TOP);
        assert!(h < scrollbar(VISIBLE + 1, 0).unwrap().1);
        let mut prev = top;
        for i in 0..n {
            assert_eq!(e.index, i);
            assert_eq!(e.first, (i + 1).saturating_sub(VISIBLE));
            let (y, height) = scrollbar(n, e.first).unwrap();
            assert!(y >= prev && y + height <= LIST_TOP + TRACK_H);
            prev = y;
            if i + 1 < n {
                e.shift(1);
            }
        }
        assert_eq!(prev + h, LIST_TOP + TRACK_H);
        e.shift(VISIBLE as i32);
        assert_eq!(e.index, n - 1);
        e.shift(1);
        assert_eq!((e.index, e.first), (0, 0));
        e.shift(-1);
        assert_eq!((e.index, e.first), (n - 1, n - VISIBLE));
        e.section(1);
        assert_eq!((e.index, e.first, e.focus), (0, 0, Focus::Categories));
    }

    #[test]
    fn settings_and_edit_previews() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        let preview = |e: &Editor, name: &str| {
            let v = e.view("WAITING FOR GAME");
            let spec = v.native();
            assert_eq!(spec.lines().count(), v.0.len());
            assert!(v.0.iter().any(|d| matches!(d, Draw::Rect(308, 102, 838, 616, MINT))));
            std::fs::write(format!("../../target/panel-{}-{name}.txt", e.page), spec).unwrap();
        };
        e.focus = Focus::Settings;
        preview(&e, "Settings");
        e.focus = Focus::Slider(105);
        preview(&e, "Edit");
        e.focus = Focus::Settings;
        e.page = 4;
        preview(&e, "Settings");
        e.shift((e.count() / 2) as i32);
        preview(&e, "Middle");
        e.shift(-1);
        e.focus = Focus::Capture;
        preview(&e, "Edit");
        e.focus = Focus::Settings;
        e.shift(e.count() as i32);
        preview(&e, "Bottom");
        e.section((PRESSURE - e.page) as i32);
        e.focus = Focus::Settings;
        e.index = 2;
        preview(&e, "Settings");
        e.section((SYSTEM - e.page) as i32);
        e.shift(RESET_ROW as i32);
        e.focus = Focus::Reset { confirm: false };
        preview(&e, "Edit");
        e.focus = Focus::Reset { confirm: true };
        preview(&e, "Settings");
    }

    #[test]
    fn pressure_preview_tracks_unsaved_edits_and_bounds() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = PRESSURE;
        e.index = 2;
        e.focus = Focus::Settings;
        assert_eq!(e.pressure_enter(), Ok(None));
        e.adjust(350, false, false);
        assert_eq!(e.preview_steering().rise_ms, 325);
        assert_eq!(e.steering.rise_ms, 350);
        e.adjust(25, false, true);
        assert_eq!(e.focus, Focus::Slider(25));
        e.index = 4;
        e.adjust(10, false, true);
        assert_eq!(e.focus, Focus::Slider(10));
        e.index = 6;
        assert!(e.changed(36).is_err());
        assert_eq!(e.changed(0xA4).unwrap(), DEFAULT);
    }
    #[test]
    fn sliders_preserve_comments_and_use_both_spacing_styles() {
        let mut e = Editor::new(
            "[mouse]\r\naim_sensitivity=0.65 # saved\r\nsensitivity = 2.25\r\n".into(),
            true,
            36,
        );
        assert_eq!(e.sliders[..3], [225, 65, 100]);
        e.index = 1;
        let s = e.slider_change(70).unwrap();
        assert!(s.contains("aim_sensitivity = 0.70  # saved\r\nsensitivity = 2.25\r\n"));
        e.index = 2;
        e.accept(e.slider_change(5000).unwrap());
        assert_eq!(e.sliders[2], 1000);
        e.accept(e.slider_change(0).unwrap());
        assert_eq!(e.sliders[2], 5);
    }
    #[test]
    fn horn_key_tracks_actual_native_binding_and_prompt() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = 4;
        assert_eq!(e.items().next().unwrap().target, "VEH_HORN");
        for key in ["G", "J", "G"] {
            let code = key_code(key).unwrap();
            e.accept(e.changed(code).unwrap());
            let (cfg, errors) = Config::parse(&e.ini);
            assert!(errors.is_empty(), "{errors:?}");
            let keycaps = glyphs::keycap_codes();
            assert_eq!(icons::key_for_action(&cfg, "car", "VEH_HORN"), Some(code));
            let map = icons::icon_map(&cfg, "car", &keycaps);
            let cap = map.iter().find(|(from, _)| *from == 16).unwrap().1;
            assert_eq!(keycaps[(cap - icons::KEYCAP_BASE) as usize], code);
            assert_eq!(
                cfg.keybind.iter().filter(|(a, _)| a == "VEH_HORN").count(),
                1
            );
        }
    }
    #[test]
    fn rebinding_forks_updates_both_axes_and_leaves_driving_intact() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = 4;
        for (title, key) in [("CAR / FORKS / ARM UP", 73), ("CAR / FORKS / ARM DOWN", 75)] {
            let pos = e.items().position(|r| r.title == title).unwrap();
            e.index = pos;
            e.accept(e.changed(key).unwrap());
        }
        let (cfg, notes) = Config::parse(&e.ini);
        assert!(notes.is_empty());
        for action in ["MOVE_UD", "VEH_MOVE_UD", "ID_132"] {
            assert_eq!(icons::prompt_axis_keys(&cfg, "car", action), Some([73, 75]));
        }
        assert_eq!(icons::key_for_action(&cfg, "car", "VEH_ACCELERATE"), key_code("W"));
        assert_eq!(icons::key_for_action(&cfg, "car", "VEH_BRAKE"), key_code("S"));
    }

    #[test]
    fn separating_one_action_does_not_move_others() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = 6;
        assert_eq!(e.items().next().unwrap().target, "VEH_DROP_PROJECTILE");
        let s = e.changed(b'K' as u16).unwrap();
        let (cfg, notes) = Config::parse(&s);
        assert!(notes.is_empty());
        for a in ["VEH_JUMP", "VEH_TRAVERSAL", "VEH_HELI_STRAFE"] {
            assert!(cfg.keybind.contains(&(a.into(), 32)));
        }
        assert_eq!(
            icons::key_for_action(&cfg, "plane", "VEH_DROP_PROJECTILE"),
            Some(75)
        );
        assert!(e.changed(36).is_err());
    }
    #[test]
    fn player_aim_key_and_context_are_updated_together() {
        let mut e = Editor::new(DEFAULT.into(), true, 36);
        e.page = 2;
        let (cfg, notes) = Config::parse(&e.changed(75).unwrap());
        assert!(notes.is_empty());
        assert_eq!(cfg.aim_key, Some(75));
        assert!(cfg.keybind.contains(&("AIM".into(), 75)));
        assert!(cfg.keybind.contains(&("MELEE_STRAFE".into(), 2)));
        let r = rows(DEFAULT)
            .into_iter()
            .find(|r| r.target == "@STEER_LEFT")
            .unwrap();
        assert!(rebind(DEFAULT, &r, 68).is_err());
        let next = rebind(DEFAULT, &r, 75).unwrap();
        assert!(next.contains("K = @STEER_LEFT"));
        assert!(!next.contains("A = @STEER_LEFT"));
    }
}
