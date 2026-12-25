//! The tray: small icons next to the dock's status, of programs that go on
//! with no window open (Discord, Steam, Telegram: closing their window only
//! hides it). Wine gives them to the compositor (`justos_tray_v1`), which
//! brings them here; the dock draws them and hands back the clicks.

use super::super::{err, user_bytes};
use super::{user_text, Bridge, NEXT};
use crate::gui::gfx::Canvas;
use crate::sync::Mutex;
use alloc::string::String;
use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};
use justdk::wlbridge::{self as wb, Event};

/// The biggest picture taken (pixels a side), and the most icons.
const MAX_SIDE: u64 = 256;
const MAX_ICONS: usize = 32;

/// An icon of the tray.
#[derive(Clone)]
pub struct Icon {
    handle: u64,
    /// The program's file name, in lower case ("discord.exe").
    program: String,
    /// What it says of itself ("Discord", "3 unread messages").
    pub tip: String,
    pub picture: Arc<Canvas>,
    /// Not in the dock: only its program's notifications are shown.
    hidden: bool,
    bridge: Weak<Bridge>,
}

static ICONS: Mutex<Vec<Icon>> = Mutex::new(Vec::new());
/// Goes up when an icon comes, goes or changes.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// The icons, the oldest first.
pub fn icons() -> Vec<Icon> {
    ICONS.lock().iter().filter(|i| !i.hidden).cloned().collect()
}

pub fn changes() -> u64 {
    CHANGES.load(Ordering::Acquire)
}

fn changed() {
    CHANGES.fetch_add(1, Ordering::AcqRel);
    crate::dev::input::wake_gui_soon();
}

/// Is there any?
pub fn any() -> bool {
    ICONS.lock().iter().any(|i| !i.hidden)
}

impl Icon {
    /// A press on it: `button` (evdev), `clicks` in a row, at (x, y) of the
    /// screen (units).
    pub fn press(&self, button: u64, clicks: u64, x: i32, y: i32) {
        if let Some(b) = self.bridge.upgrade() {
            b.push(Event { handle: self.handle, kind: wb::EV_TRAY, a: button, b: clicks, c: x as u32 as u64 | (y as u32 as u64) << 32 });
        }
    }
}

/// The user opened a notification of the program of icon `handle`: a press
/// with no button.
pub fn opened(handle: u64) {
    let icon = ICONS.lock().iter().find(|i| i.handle == handle).cloned();
    if let Some(i) = icon {
        i.press(0, 1, 0, 0);
    }
}

/// The ioctls about the tray.
pub(super) fn ioctl(b: &Arc<Bridge>, req: u64, w: &[u64; 8]) -> i64 {
    match req {
        wb::TRAY => set(b, w),
        wb::TRAY_CLOSE => {
            ICONS.lock().retain(|i| i.handle != w[0]);
            changed();
            0
        }
        _ => note(w),
    }
}

/// The picture of an icon: `[pixels ptr, width, height]`, none without
/// pixels.
pub(super) fn picture(w: &[u64]) -> Result<Option<Canvas>, i64> {
    let &[at, pw, ph] = w else { return Err(-err::EINVAL) };
    if at == 0 {
        return Ok(None);
    }
    if pw == 0 || ph == 0 || pw > MAX_SIDE || ph > MAX_SIDE {
        return Err(-err::EINVAL);
    }
    let px = user_bytes(at, pw * ph * 4)?;
    let mut c = Canvas::new_layer(pw as i32, ph as i32);
    for (to, from) in c.px.iter_mut().zip(px.as_chunks::<4>().0) {
        *to = u32::from_le_bytes(*from);
    }
    Ok(Some(c))
}

fn set(b: &Arc<Bridge>, w: &[u64; 8]) -> i64 {
    let (tip, program) = match (user_text(w[4], w[5] & 0xffff_ffff), user_text(w[6], w[5] >> 32)) {
        (Ok(t), Ok(p)) => (t, p.to_ascii_lowercase()),
        (Err(e), _) | (_, Err(e)) => return e,
    };
    let picture = match picture(&w[1..4]) {
        Ok(p) => p.map(Arc::new),
        Err(e) => return e,
    };
    let mut icons = ICONS.lock();
    if w[0] != 0 {
        let Some(i) = icons.iter_mut().find(|i| i.handle == w[0]) else { return -err::ENOENT };
        i.tip = tip;
        if let Some(p) = picture {
            i.picture = p;
        }
        changed();
        return w[0] as i64;
    }
    if icons.len() >= MAX_ICONS {
        return -err::ENOSPC;
    }
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    let picture = picture.unwrap_or_else(|| Arc::new(Canvas::new_layer(1, 1)));
    let hidden = w[7] & wb::TRAY_HIDDEN != 0;
    if !hidden {
        crate::info!("wayland", "tray: {program} has an icon ({tip})");
    }
    icons.push(Icon { handle, program, tip, picture, hidden, bridge: Arc::downgrade(b) });
    changed();
    handle as i64
}

/// A name for a program the desktop has none of: "Chat" for "chat.exe".
fn name_of(program: &str) -> String {
    let stem = program.strip_suffix(".exe").unwrap_or(program);
    let mut chars = stem.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// A notification: the desktop's, with the program's icon.
fn note(w: &[u64; 8]) -> i64 {
    let (title, text) = match (user_text(w[1], w[2] & 0xffff_ffff), user_text(w[3], w[2] >> 32)) {
        (Ok(t), Ok(b)) => (t, b),
        (Err(e), _) | (_, Err(e)) => return e,
    };
    let Some(program) = ICONS.lock().iter().find(|i| i.handle == w[0]).map(|i| i.program.clone()) else { return -err::ENOENT };
    let icon = crate::gui::window::icon_for_class(&program).unwrap_or_else(|| crate::gui::window::icon_for(&program));
    let app = crate::gui::program_face("", Some(&program)).map(|(name, _)| name).unwrap_or_else(|| name_of(&program));
    let title = if title.is_empty() { app.clone() } else { title };
    crate::info!("wayland", "notification of {program}");
    crate::gui::show_notice(crate::gui::Notice { title, body: text, icon, app: Some(app), from: w[0] });
    0
}

/// The compositor ended: its icons go.
pub(super) fn close(b: &Bridge) {
    ICONS.lock().retain(|i| !core::ptr::eq(i.bridge.as_ptr(), b));
    changed();
}
