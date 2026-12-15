//! Same panel while waiting for GFx or while TrueKeys is disabled.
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
    fn SetLayeredWindowAttributes(h: usize, colour: u32, alpha: u8, flag: u32) -> i32;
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
    fn BitBlt(d: usize, x: i32, y: i32, w: i32, h: i32, src: usize, u: i32, v: i32, op: u32)
        -> i32;
}
fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}

unsafe fn paint(dc: usize, width: i32, height: i32, v: &View) -> bool {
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
                    -scale(sz),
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
    let ok = BitBlt(dc, 0, 0, width, height, d, 0, 0, 0xCC0020) != 0;
    SelectObject(d, old);
    DeleteObject(bmp);
    DeleteDC(d);
    ok
}

#[derive(Default)]
pub struct Fallback {
    hwnd: usize,
    pos: [i32; 4],
    last: u64,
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
    pub unsafe fn draw(&mut self, owner: usize, v: &View, now: u64, dirty: bool) {
        if self.failed {
            return;
        }
        let mut r = [0i32; 4];
        let mut origin = [0i32; 2];
        if GetClientRect(owner, r.as_mut_ptr()) == 0
            || ClientToScreen(owner, origin.as_mut_ptr()) == 0
            || r[2] < 260
            || r[3] < 200
        {
            self.hide();
            return;
        }
        let w = (r[2] * 95 / 100).min(r[3] * W / H * 94 / 100).min(W * 2);
        let h = w * H / W;
        let x = origin[0] + (r[2] - w) / 2;
        let y = origin[1] + (r[3] - h) / 2;
        let pos = [x, y, w, h];
        if self.hwnd == 0 {
            // The system STATIC class needs no window procedure. No activation.
            self.hwnd = CreateWindowExW(
                0x080800A8,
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
            if self.hwnd == 0 || SetLayeredWindowAttributes(self.hwnd, 0, 255, 2) == 0 {
                log::line(format_args!("TKC fallback overlay creation failed"));
                self.failed = true;
                return;
            }
        }
        let moved = self.pos != pos;
        if moved || !self.visible {
            SetWindowPos(self.hwnd, usize::MAX, x, y, w, h, 0x50);
            self.pos = pos;
        }
        if !dirty && self.visible && !moved && now.saturating_sub(self.last) < 300 {
            return;
        }
        self.pump();
        let dc = GetDC(self.hwnd);
        if dc == 0 {
            return;
        }
        let ok = paint(dc, w, h, v);
        ReleaseDC(self.hwnd, dc);
        if !self.visible {
            log::line(format_args!("TKC desktop fallback painted = {ok}"));
        }
        self.visible = true;
        self.last = now;
    }
}
