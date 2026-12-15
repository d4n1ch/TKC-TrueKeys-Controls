//! Desktop menu for VODKA and fallback for hosts with no active GFx renderer.
//! The menu worker owns a click-through, non-activating layered popup. Retain
//! the whole bitmap in the compositor so game redraws cannot erase the panel.
use crate::tkc_panel::{Draw, View, H, W};
use crate::tkc_standalone::wide;
use truekeys_host::log;
#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn CreateWindowExW(
        e: u32,
        c: *const u16,
        n: *const u16,
        s: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        p: usize,
        m: usize,
        i: usize,
        l: usize,
    ) -> usize;
    fn GetClientRect(h: usize, r: *mut i32) -> i32;
    fn ClientToScreen(h: usize, xy: *mut i32) -> i32;
    fn ShowWindow(h: usize, c: i32) -> i32;
    fn SetWindowPos(h: usize, z: usize, x: i32, y: i32, w: i32, b: i32, f: u32) -> i32;
    fn PeekMessageW(msg: *mut usize, h: usize, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const usize) -> isize;
    fn FillRect(h: usize, r: *const i32, b: usize) -> i32;
    fn GetDC(h: usize) -> usize;
    fn ReleaseDC(h: usize, d: usize) -> i32;
    fn UpdateLayeredWindow(
        hwnd: usize,
        dst: usize,
        at: *const i32,
        size: *const i32,
        src: usize,
        origin: *const i32,
        key: u32,
        blend: *const u8,
        flags: u32,
    ) -> i32;
    fn DestroyWindow(h: usize) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn SetTextColor(d: usize, c: u32) -> u32;
    fn SetBkMode(d: usize, m: i32) -> i32;
    fn SetTextAlign(d: usize, a: u32) -> u32;
    fn CreateSolidBrush(c: u32) -> usize;
    fn SelectObject(d: usize, o: usize) -> usize;
    fn DeleteObject(o: usize) -> i32;
    fn CreateFontW(
        h: i32,
        w: i32,
        e: i32,
        o: i32,
        weight: i32,
        i: u32,
        u: u32,
        s: u32,
        set: u32,
        op: u32,
        clip: u32,
        q: u32,
        p: u32,
        f: *const u16,
    ) -> usize;
    fn TextOutW(d: usize, x: i32, y: i32, s: *const u16, n: i32) -> i32;
    fn CreateCompatibleDC(d: usize) -> usize;
    fn CreateCompatibleBitmap(d: usize, w: i32, h: i32) -> usize;
    fn DeleteDC(d: usize) -> i32;
}
fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}

unsafe fn paint(hwnd: usize, dc: usize, pos: [i32; 4], v: &View) -> bool {
    let [x, y, width, height] = pos;
    let d = CreateCompatibleDC(dc);
    if d == 0 {
        return false;
    }
    let bmp = CreateCompatibleBitmap(dc, width, height);
    if bmp == 0 {
        DeleteDC(d);
        return false;
    }
    let old = SelectObject(d, bmp);
    if old == 0 || old == usize::MAX {
        DeleteObject(bmp);
        DeleteDC(d);
        return false;
    }
    SetBkMode(d, 1);
    SetTextAlign(d, 24);
    let scale = |x: i32| x * width / W;
    let font = wide("Segoe UI");
    for item in &v.0 {
        match *item {
            Draw::Rect(x, y, w, h, c) => {
                let r = [
                    scale(x),
                    scale(y),
                    scale(x + w),
                    scale(y + h).max(scale(y) + 1),
                ];
                let b = CreateSolidBrush(bgr(c));
                FillRect(d, r.as_ptr(), b);
                DeleteObject(b);
            }
            Draw::Text(x, y, size, max, c, ref label) => {
                let n = label.len().max(1) as i32;
                let sz = size.min(max * 100 / (n * 69));
                let f = CreateFontW(
                    -scale(sz * 5 / 4).max(1),
                    0,
                    0,
                    0,
                    650,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    4,
                    0,
                    font.as_ptr(),
                );
                let prev = SelectObject(d, f);
                let text = wide(label);
                SetTextColor(d, bgr(c));
                TextOutW(
                    d,
                    scale(x),
                    scale(y),
                    text.as_ptr(),
                    (text.len() - 1) as i32,
                );
                SelectObject(d, prev);
                DeleteObject(f);
            }
        }
    }
    // ULW_OPAQUE: ignore the unused alpha byte in the GDI bitmap.
    let ok = UpdateLayeredWindow(
        hwnd,
        0,
        [x, y].as_ptr(),
        [width, height].as_ptr(),
        d,
        [0, 0].as_ptr(),
        0,
        core::ptr::null(),
        4,
    ) != 0;
    SelectObject(d, old);
    DeleteObject(bmp);
    DeleteDC(d);
    ok
}

// WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW |
// WS_EX_TRANSPARENT | WS_EX_TOPMOST. Never focus or capture the mouse.
const STYLE: u32 = 0x0800_0000 | 0x80000 | 0x80 | 0x20 | 0x08;
const HWND_TOPMOST: usize = usize::MAX;
const SHOW_NO_ACTIVATE: u32 = 0x40 | 0x10 | 0x02 | 0x01; // show, no activation, move or resize

fn placement([ox, oy]: [i32; 2], width: i32, height: i32) -> Option<[i32; 4]> {
    if !(260..=65535).contains(&width) || !(200..=65535).contains(&height) {
        return None;
    }
    // Scale with the displayed game client, never the internal render target.
    // Aim for the 1160 x 834 reference panel at 1080p and fit narrow windows.
    let w = (width * 95 / 100).min(height * W / 1080).min(2 * W);
    let h = w * H / W;
    Some([ox + (width - w) / 2, oy + (height - h) / 2, w, h])
}

#[derive(Default)]
pub struct Fallback {
    hwnd: usize,
    pos: [i32; 4],
    raised: u64,
    visible: bool,
    failed: bool,
}

impl Fallback {
    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                ShowWindow(self.hwnd, 0);
            }
            self.visible = false;
        }
    }

    pub unsafe fn pump(&self) {
        let mut msg = [0usize; 8];
        if self.hwnd != 0 {
            while PeekMessageW(msg.as_mut_ptr(), self.hwnd, 0, 0, 1) != 0 {
                DispatchMessageW(msg.as_ptr());
            }
        }
    }

    fn fail(&mut self, step: &str) -> bool {
        self.hide();
        self.failed = true;
        log::line(format_args!("TKC desktop menu failed during {step}"));
        false
    }

    /// False means the native renderer must take over. A minimized or
    /// temporarily unavailable game client only suspends the popup.
    pub unsafe fn draw(&mut self, owner: usize, v: &View, now: u64, dirty: bool) -> bool {
        if self.failed {
            return false;
        }
        let mut r = [0i32; 4];
        let mut origin = [0i32; 2];
        if GetClientRect(owner, r.as_mut_ptr()) == 0
            || ClientToScreen(owner, origin.as_mut_ptr()) == 0
        {
            self.hide();
            return true;
        }
        let Some(pos) = placement(origin, r[2], r[3]) else {
            self.hide();
            return true;
        };
        let [x, y, w, h] = pos;
        if self.hwnd == 0 {
            // Keep the worker's input queue independent of the game's UI thread.
            self.hwnd = CreateWindowExW(
                STYLE,
                wide("STATIC").as_ptr(),
                wide("TKC Controls").as_ptr(),
                0x80000000,
                x,
                y,
                w,
                h,
                0,
                0,
                0,
                0,
            );
            if self.hwnd == 0 {
                return self.fail("creation");
            }
        }
        let moved = self.pos != pos;
        if dirty || moved || !self.visible {
            let dc = GetDC(0);
            if dc == 0 {
                return self.fail("display context");
            }
            let ok = paint(self.hwnd, dc, pos, v);
            ReleaseDC(0, dc);
            if !ok {
                return self.fail("bitmap presentation");
            }
            self.pos = pos;
        }
        if !self.visible || moved || now.saturating_sub(self.raised) >= 300 {
            if SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SHOW_NO_ACTIVATE) == 0 {
                return self.fail("window ordering");
            }
            if !self.visible {
                log::line(format_args!(
                    "TKC desktop menu visible at {x},{y} ({w}x{h})"
                ));
            }
            self.visible = true;
            self.raised = now;
        }
        true
    }
}

impl Drop for Fallback {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tkc_panel::Editor;

    #[test]
    fn panel_uses_display_size_and_monitor_origin() {
        assert_eq!(placement([0, 0], 1920, 1080), Some([380, 123, 1160, 834]));
        assert_eq!(
            placement([-1920, 20], 1920, 1080),
            Some([-1540, 143, 1160, 834])
        );
        assert_eq!(placement([0, 0], 3840, 2160), Some([760, 246, 2320, 1668]));
        assert!(placement([0, 0], 0, 0).is_none());
        for (w, h) in [
            (640, 480),
            (960, 544),
            (1280, 720),
            (3440, 1440),
            (600, 900),
        ] {
            let [x, y, pw, ph] = placement([0, 0], w, h).unwrap();
            assert!(x > 0 && y > 0 && (w - pw - 2 * x).abs() <= 1 && (h - ph - 2 * y).abs() <= 1);
        }
    }

    #[test]
    fn offscreen_layer_is_topmost_click_through_and_follows_client() {
        #[link(name = "user32")]
        extern "system" {
            fn GetWindowRect(h: usize, r: *mut i32) -> i32;
            fn GetWindowLongW(h: usize, i: i32) -> i32;
            fn IsWindowVisible(h: usize) -> i32;
            fn GetForegroundWindow() -> usize;
        }
        let editor = Editor::new(
            include_str!("../../../config/truekeys.ini").into(),
            true,
            36,
        );
        let view = editor.view("477 ACTIONS BOUND");
        unsafe {
            // Real Win32 windows outside the desktop. No game, focus changes or input events.
            let host = CreateWindowExW(
                0x08000080,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                0x80000000,
                -24000,
                -24000,
                1920,
                1080,
                0,
                0,
                0,
                0,
            );
            assert_ne!(host, 0);
            let mut popup = Fallback::default();
            assert!(popup.draw(host, &view, 1, true));
            let hwnd = popup.hwnd;
            assert_ne!(hwnd, 0);
            assert_ne!(IsWindowVisible(hwnd), 0);
            assert_ne!(GetForegroundWindow(), hwnd);
            assert_eq!(GetWindowLongW(hwnd, -20) as u32 & STYLE, STYLE);
            let mut rect = [0; 4];
            assert_ne!(GetWindowRect(hwnd, rect.as_mut_ptr()), 0);
            assert_eq!(rect, [-23620, -23877, -22460, -23043]);
            // Reclaim the topmost band on an unchanged frame.
            assert_ne!(SetWindowPos(hwnd, usize::MAX - 1, 0, 0, 0, 0, 0x13), 0);
            assert!(popup.draw(host, &view, 400, false));
            assert_ne!(GetWindowLongW(hwnd, -20) & 8, 0);
            assert_ne!(SetWindowPos(host, 0, -20000, -21000, 1280, 720, 0x14), 0);
            assert!(popup.draw(host, &view, 420, false));
            assert_ne!(GetWindowRect(hwnd, rect.as_mut_ptr()), 0);
            let [x, y, w, h] = placement([-20000, -21000], 1280, 720).unwrap();
            assert_eq!(rect, [x, y, x + w, y + h]);
            popup.hide();
            assert_eq!(IsWindowVisible(hwnd), 0);
            assert!(popup.draw(host, &view, 450, true));
            assert_ne!(IsWindowVisible(hwnd), 0);
            drop(popup);
            DestroyWindow(host);
        }
    }
}
