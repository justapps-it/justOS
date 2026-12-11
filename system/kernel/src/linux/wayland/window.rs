//! A window of the compositor as a window of the desktop: the desktop draws
//! its frame (title, buttons, glass) like every other window's, and the
//! content is the last frame the compositor presented. Pointer, keys, size
//! and focus go back to the compositor as bridge events.

use super::Bridge;
use crate::dev::input::KeyEvent;
use crate::gui::gfx::{Canvas, Rect};
use crate::gui::wm::{Action, App};
use crate::sync::{IrqLock, Mutex};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;
use justdk::syscall::{MOD_ALT, MOD_CTRL, MOD_SHIFT};
use justdk::wlbridge::{self as wb, Event};

/// A window's state, shared by the desktop and the bridge.
pub struct Win {
    pub title: String,
    /// The content size the compositor drew (units).
    pub size: (i32, i32),
    pub resizable: bool,
    /// The last frame.
    pub frame: Canvas,
    /// Changes with each new frame.
    pub generation: u64,
    /// The size the desktop shows it at, and whether it has the focus.
    pub area: (i32, i32),
    pub focused: bool,
    /// The compositor closed it, or ended.
    pub ended: bool,
    /// Its handle (also its [`App::ident`]), and its parent's (0: none).
    pub handle: u64,
    pub parent: u64,
    /// It draws a title row of its own ([`App::own_title`]).
    pub own_title: bool,
    /// The client asked for a move ([`App::take_move`]).
    pub move_asked: bool,
}

struct Opening {
    win: Arc<Mutex<Win>>,
    bridge: Weak<Bridge>,
    icon: String,
}

/// Windows opened since the desktop last looked.
static NEW: IrqLock<Vec<Opening>> = IrqLock::new(Vec::new());

/// Asks the desktop to show a window.
pub fn open(win: Arc<Mutex<Win>>, bridge: Weak<Bridge>, icon: String) {
    NEW.lock().push(Opening { win, bridge, icon });
    crate::dev::input::wake_gui_soon();
}

/// New windows for the desktop to open.
pub fn take_new() -> Vec<Box<dyn App>> {
    let list = core::mem::take(&mut *NEW.lock());
    list.into_iter()
        .map(|o| {
            let kind = crate::gui::window::intern(&o.icon);
            Box::new(WlWindow { kind, icon: o.icon, win: o.win, bridge: o.bridge, seen: u64::MAX, inside: false, button: 0 })
                as Box<dyn App>
        })
        .collect()
}

/// The modifiers held now, as `MOD_*` bits.
fn held() -> u64 {
    let (ctrl, alt, shift) = crate::dev::input::mods();
    (if ctrl { MOD_CTRL } else { 0 }) | (if alt { MOD_ALT } else { 0 }) | (if shift { MOD_SHIFT } else { 0 })
}

struct WlWindow {
    kind: &'static str,
    icon: String,
    win: Arc<Mutex<Win>>,
    bridge: Weak<Bridge>,
    seen: u64,
    inside: bool,
    /// The button held since a press on the content.
    button: u64,
}

impl WlWindow {
    fn push(&self, kind: u64, a: u64, b: u64) {
        if let Some(bridge) = self.bridge.upgrade() {
            let handle = self.win.lock().handle;
            bridge.push(Event { handle, kind, a, b, c: 0 });
        }
    }

    fn motion(&self, x: i32, y: i32) {
        self.push(wb::EV_MOTION, x as i64 as u64, y as i64 as u64);
    }
}

impl App for WlWindow {
    fn title(&self) -> String {
        self.win.lock().title.clone()
    }

    fn icon(&self) -> &str {
        &self.icon
    }

    fn kind(&self) -> &'static str {
        self.kind
    }

    fn size(&self) -> (i32, i32) {
        self.win.lock().size
    }

    fn resizable(&self) -> bool {
        self.win.lock().resizable
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, focused: bool) {
        let mut evs = Vec::new();
        {
            let mut w = self.win.lock();
            if w.area != (area.w, area.h) {
                w.area = (area.w, area.h);
                evs.push((wb::EV_RESIZE, area.w.max(0) as u64, area.h.max(0) as u64));
            }
            if w.focused != focused {
                w.focused = focused;
                evs.push((wb::EV_FOCUS, focused as u64, held()));
            }
            if self.seen != w.generation {
                self.seen = w.generation;
                evs.push((wb::EV_DRAWN, 0, 0));
            }
            let old = c.clip();
            c.set_clip(old.intersect(&area));
            c.draw_image(&w.frame, area.x, area.y, 255);
            if w.own_title {
                hide_edge(c, &w.frame, area);
                cover_buttons(c, &w.frame, area);
            }
            c.set_clip(old);
        }
        for (k, a, b) in evs {
            self.push(k, a, b);
        }
    }

    fn press(&mut self, x: i32, y: i32, _double: bool, _area: Rect) -> Action {
        self.motion(x, y);
        self.button = wb::BTN_LEFT;
        self.push(wb::EV_BUTTON, wb::BTN_LEFT, 1);
        Action::None
    }

    fn drag(&mut self, x: i32, y: i32, _area: Rect) -> bool {
        self.motion(x, y);
        false
    }

    fn release(&mut self, _area: Rect) -> Action {
        // A move asked for after the button went up is too late.
        self.win.lock().move_asked = false;
        if self.button != 0 {
            self.push(wb::EV_BUTTON, self.button, 0);
            self.button = 0;
        }
        Action::None
    }

    fn hover(&mut self, at: Option<(i32, i32)>, _area: Rect) -> bool {
        match at {
            Some((x, y)) => {
                self.inside = true;
                self.motion(x, y);
            }
            None if self.inside => {
                self.inside = false;
                self.push(wb::EV_LEAVE, 0, 0);
            }
            None => {}
        }
        false
    }

    fn menu(&mut self, x: i32, y: i32, _area: Rect) -> Action {
        self.motion(x, y);
        self.push(wb::EV_BUTTON, wb::BTN_RIGHT, 1);
        self.push(wb::EV_BUTTON, wb::BTN_RIGHT, 0);
        Action::None
    }

    fn key(&mut self, ev: KeyEvent) -> Action {
        let code = crate::user::key_code(ev);
        if code as u32 != 0 {
            self.push(wb::EV_KEY, code, held());
        }
        Action::None
    }

    fn scroll(&mut self, lines: i32) -> bool {
        self.push(wb::EV_SCROLL, lines as i64 as u64, 0);
        false
    }

    fn animating(&self) -> bool {
        self.win.lock().generation != self.seen
    }

    fn frame(&mut self) -> bool {
        true
    }

    fn close(&mut self) {
        self.push(wb::EV_CLOSE, 0, 0);
    }

    fn alive(&self) -> bool {
        !self.win.lock().ended && self.bridge.strong_count() > 0
    }

    fn ident(&self) -> u64 {
        self.win.lock().handle
    }

    fn own_title(&self) -> bool {
        self.win.lock().own_title
    }

    fn title_colour(&self) -> Option<u32> {
        let w = self.win.lock();
        let k = w.frame.scale().max(1);
        let (fw, fh) = (w.frame.pixel_width() / k, w.frame.pixel_height() / k);
        (w.own_title && fw > 8 && fh > 8).then(|| w.frame.get(fw - 3, 2) | 0xFF00_0000)
    }

    fn title_height(&self) -> i32 {
        let w = self.win.lock();
        if w.own_title { title_row(&w.frame) } else { 0 }
    }

    fn take_move(&mut self) -> bool {
        core::mem::take(&mut self.win.lock().move_asked)
    }

    fn parent(&self) -> u64 {
        self.win.lock().parent
    }
}

/// The height of a program's own title row (units): down the right edge,
/// as far as the row's colour goes (Office's buttons reach the edge and
/// are of the row's colour until the pointer is on them; the desktop's
/// buttons cover them). 0: not known.
fn title_row(frame: &Canvas) -> i32 {
    let k = frame.scale().max(1);
    let (w, h) = (frame.pixel_width() / k, frame.pixel_height() / k);
    if w < 200 || h < 80 {
        return 0;
    }
    let colour = frame.get(w - 3, 2) & 0xFF_FFFF;
    let near = |c: u32| (0..3).all(|i| ((c >> (8 * i)) & 0xFF).abs_diff((colour >> (8 * i)) & 0xFF) <= 6);
    let rows = (2..72).take_while(|&y| near(frame.get(w - 3, y))).count() as i32 + 2;
    // On a dark theme Office's tab row is of the title row's colour too:
    // past 48 units the two are one, and the title row is Office's usual.
    match rows {
        ..24 => 0,
        24..48 => rows,
        _ => 36,
    }
}

/// The program's own window buttons, at the top right of its title row,
/// covered with the row's colour: the desktop's buttons go over them.
/// Office's are 46 units across each (at the usual 96 dots per inch); the
/// cover is a little wider.
/// Windows programs that draw their own title (Office's dialogs) also draw
/// a one-pixel line around themselves; inside justOS's frame it would be a
/// second border, so it takes the colour just inside it.
fn hide_edge(c: &mut Canvas, frame: &Canvas, area: Rect) {
    let k = frame.scale().max(1);
    let (w, h) = ((frame.pixel_width() / k).min(area.w), (frame.pixel_height() / k).min(area.h));
    if w < 48 || h < 48 {
        return;
    }
    let rgb = |x: i32, y: i32| frame.get(x, y) & 0xFF_FFFF;
    let line = rgb(w / 2, h - 1);
    let inner = rgb(w / 2, h - 3);
    if line == inner {
        return;
    }
    let n = 12;
    let on_edge = (0..=n).all(|i| {
        let (x, y) = (w * i / (n + 1) + w / (2 * (n + 1)), h * i / (n + 1) + h / (2 * (n + 1)));
        rgb(x, h - 1) == line && rgb(0, y) == line && rgb(w - 1, y) == line
    });
    if !on_edge {
        return;
    }
    let colour = inner | 0xFF00_0000;
    c.fill(Rect::new(area.x, area.y, w, 1), colour);
    c.fill(Rect::new(area.x, area.y + h - 1, w, 1), colour);
    c.fill(Rect::new(area.x, area.y, 1, h), colour);
    c.fill(Rect::new(area.x + w - 1, area.y, 1, h), colour);
}

fn cover_buttons(c: &mut Canvas, frame: &Canvas, area: Rect) {
    const W: i32 = 150;
    let k = frame.scale().max(1);
    let shown = (frame.pixel_width() / k).min(area.w);
    let h = title_row(frame);
    if shown < W + 40 || h == 0 {
        return;
    }
    let colour = frame.get(shown - 3, 2) | 0xFF00_0000;
    c.fill(Rect::new(area.x + shown - W, area.y, W, h), colour);
}
