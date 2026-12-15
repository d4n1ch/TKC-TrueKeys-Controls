//! The mod worker owns the editor. Only the game thread can touch GFx.
//! Both renderers share the input and reload gate. Only the game renderer
//! publishes a picture for the pressure-meter movie.
use crate::host::lock::Lock;
use crate::meter;
use alloc::{string::String, sync::Arc};
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
static VODKA: AtomicBool = AtomicBool::new(false);
pub fn set_vodka(on: bool) { VODKA.store(on, Release); }
pub fn vodka() -> bool { VODKA.load(Acquire) }
static DESKTOP: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static BOUND: AtomicUsize = AtomicUsize::new(0);
static FRAME: AtomicU64 = AtomicU64::new(0);
/// Save changes immediately but leave the current input routing and prompt
/// config paired until after the editor closes and active input hints clear.
/// All deadlines use win::now_ms(), including on the game's UI thread.
const QUIET_MS: u64 = 750;
static LAST_CLOSE: AtomicU64 = AtomicU64::new(0);
static LAST_HINT: AtomicU64 = AtomicU64::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
static WAIT: AtomicUsize = AtomicUsize::new(0);
static PROMPT_CONFIG: Lock<Option<String>> = Lock::new(None);

pub fn pending() -> bool { PENDING.load(Acquire) }
pub fn queued() { PENDING.store(true, Release); }
pub fn input_hint(now: u64) {
    LAST_HINT.fetch_max(now, Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    Ready,
    Editor,
    Closing,
    Popup,
    Mapper,
}

pub fn reload_gate(now: u64, editor: bool, closed: u64, hint: u64, rebuilding: bool) -> Wait {
    let recent = |at| at != 0 && now.saturating_sub(at) < QUIET_MS;
    if editor { Wait::Editor }
    else if recent(closed) { Wait::Closing }
    else if recent(hint) { Wait::Popup }
    else if rebuilding { Wait::Mapper }
    else { Wait::Ready }
}

pub fn wait_at(now: u64, rebuilding: bool) -> Wait {
    reload_gate(now, open(), LAST_CLOSE.load(Acquire), LAST_HINT.load(Relaxed), rebuilding)
}

pub fn can_reload(rebuilding: bool) -> bool {
    queued();
    let reason = wait_at(crate::host::win::now_ms(), rebuilding);
    if WAIT.swap(reason as usize, AcqRel) != reason as usize && reason != Wait::Ready {
        crate::host::log::line(format_args!("TKC reload deferred: {reason:?}"));
    }
    reason == Wait::Ready
}

// Transfer the validated text only after the control thread has applied it.
// Glyphs must never independently consume a just-saved file during a popup.
pub fn applied(text: String) {
    *PROMPT_CONFIG.lock() = Some(text);
    WAIT.store(0, Release);
    PENDING.store(false, Release);
}
pub fn take_prompt_config() -> Option<String> {
    PROMPT_CONFIG.try_lock()?.take()
}
static PICTURE: Lock<Option<Arc<String>>> = Lock::new(None);
pub fn enable() {
    DESKTOP.store(true, Release);
}
pub fn desktop() -> bool {
    DESKTOP.load(Acquire)
}
pub fn open() -> bool {
    OPEN.load(Acquire)
}
pub fn bound() -> usize {
    BOUND.load(Acquire)
}
pub fn set_bound(n: usize) {
    let old = BOUND.swap(n, AcqRel);
    if n != old && (old == 0 || n == 0) {
        crate::host::log::line(format_args!("Native actions bound = {n}"));
    }
}
pub fn publish(p: Option<String>) {
    set_editor(p.is_some(), p);
}

/// A Windows overlay still owns input and defers reloads. No second editor
/// should appear in the game's HUD underneath it.
pub fn publish_window() {
    set_editor(true, None);
}

fn set_editor(on: bool, p: Option<String>) {
    let next = p.map(Arc::new);
    *PICTURE.lock() = next;
    if !on && open() {
        LAST_CLOSE.store(crate::host::win::now_ms(), Release);
    }
    if !on {
        FRAME.store(0, Release);
    }
    OPEN.store(on, Release);
}
pub fn picture() -> Option<Arc<String>> {
    PICTURE.lock().clone()
}
pub fn presented(now: u64) {
    if FRAME.swap(now, AcqRel) == 0 {
        crate::host::log::line(format_args!("TKC menu on game draw list"));
    }
}
pub fn visible(now: u64) -> bool {
    let t = FRAME.load(Acquire);
    t != 0 && now.saturating_sub(t) < 650
}
pub fn block(s: &mut String, colour: u32, x: f32, y: f32, w: f32, h: f32) {
    meter::rect(s, colour, 1.0, x, y, x + w, y + h)
}
pub fn label(s: &mut String, colour: u32, t: &str, x: f32, y: f32, size: f32, max_width: f32) {
    let width = meter::width(t, size);
    let sz = if width > max_width {
        size * max_width / width
    } else {
        size
    };
    meter::text(s, colour, 1.0, t, x, y, sz, meter::Align::Left);
}
