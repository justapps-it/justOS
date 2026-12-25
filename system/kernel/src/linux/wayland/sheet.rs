//! Sheets: what a program shows with no frame round it. A menu, the list
//! of a box, a tip: they belong to a window and may reach out of it, as
//! far as the screen goes. And what is at a place of its own on the
//! screen: the menu of a tray icon, a notice in the corner.
//!
//! The compositor makes, draws and moves them ([`wb::SHEET`]); the desktop
//! shows them over the windows and gives the pointer on them back: to
//! their window, as if it reached that far, or to the sheet itself when it
//! has none.

use super::super::err;
use super::window::held;
use super::{unpack, Bridge, NEXT};
use crate::dev::input::KeyEvent;
use crate::gui::gfx::{Canvas, Rect};
use crate::sync::Mutex;
use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};
use crate::gui::cursor::Look;
use justdk::wlbridge::{self as wb, Event};

/// The most sheets there are at once.
const MAX_SHEETS: usize = 128;

pub struct Sheet {
    pub handle: u64,
    /// The window it belongs to ([`App::ident`](crate::gui::wm::App::ident);
    /// 0: none).
    pub parent: u64,
    /// Its top left corner: from that window's content, or on the screen.
    pub at: (i32, i32),
    /// How it takes the pointer (`wb::SHEET_*`).
    pub input: u64,
    pub frame: Canvas,
    /// It has had a frame.
    pub drawn: bool,
    /// The pointer over it, when it has it to itself ([`wb::CURSOR`]).
    pub look: Look,
    /// Changes with each frame.
    pub generation: u64,
    bridge: Weak<Bridge>,
}

impl Sheet {
    /// Where it is, its corner's place counted from `origin`.
    pub fn rect(&self, origin: (i32, i32)) -> Rect {
        let k = self.frame.scale().max(1);
        Rect::new(origin.0 + self.at.0, origin.1 + self.at.1, self.frame.pixel_width() / k, self.frame.pixel_height() / k)
    }

    /// A key, while it has them.
    pub fn key(&self, ev: KeyEvent) {
        let code = crate::user::key_code(ev);
        if code as u32 != 0 {
            self.push(wb::EV_KEY, code, held());
        }
    }

    /// Tells it of the pointer, the keys or the focus.
    pub fn push(&self, kind: u64, a: u64, b: u64) {
        if let Some(bridge) = self.bridge.upgrade() {
            bridge.push(Event { handle: self.handle, kind, a, b, c: 0 });
        }
    }
}

/// The sheets, bottom to top.
static SHEETS: Mutex<Vec<Arc<Mutex<Sheet>>>> = Mutex::new(Vec::new());
/// Goes up when a sheet comes, goes, moves or is drawn.
static CHANGES: AtomicU64 = AtomicU64::new(0);

pub fn list() -> Vec<Arc<Mutex<Sheet>>> {
    SHEETS.lock().clone()
}

pub fn changes() -> u64 {
    CHANGES.load(Ordering::Acquire)
}

pub(super) fn find(handle: u64) -> Option<Arc<Mutex<Sheet>>> {
    SHEETS.lock().iter().find(|s| s.lock().handle == handle).cloned()
}

pub(super) fn changed() {
    CHANGES.fetch_add(1, Ordering::AcqRel);
    crate::dev::input::wake_gui_soon();
}

/// [`wb::SHEET`].
pub(super) fn set(b: &Arc<Bridge>, w: &[u64; 8]) -> i64 {
    let (parent, at, input) = (w[1], unpack(w[2]), w[3]);
    if input > wb::SHEET_KEYS {
        return -err::EINVAL;
    }
    if w[0] != 0 {
        let Some(s) = find(w[0]) else { return -err::ENOENT };
        let mut s = s.lock();
        if (s.parent, s.at, s.input) != (parent, at, input) {
            (s.parent, s.at, s.input) = (parent, at, input);
            changed();
        }
        return w[0] as i64;
    }
    let mut all = SHEETS.lock();
    if all.len() >= MAX_SHEETS {
        return -err::ENOSPC;
    }
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    let frame = Canvas::new_layer(1, 1);
    all.push(Arc::new(Mutex::new(Sheet { handle, parent, at, input, frame, drawn: false, look: Look::numbered(1), generation: 0, bridge: Arc::downgrade(b) })));
    handle as i64
}

/// Sheet `handle` goes; false if there is none.
pub(super) fn close(handle: u64) -> bool {
    let mut all = SHEETS.lock();
    let before = all.len();
    all.retain(|s| s.lock().handle != handle);
    if all.len() == before {
        return false;
    }
    drop(all);
    changed();
    true
}

/// The compositor ended: its sheets go.
pub(super) fn close_all(b: &Bridge) {
    SHEETS.lock().retain(|s| !core::ptr::eq(s.lock().bridge.as_ptr(), b));
    changed();
}
