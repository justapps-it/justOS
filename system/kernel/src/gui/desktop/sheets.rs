//! What programs show with no frame, over the windows: their menus, lists
//! and tips, which reach out of their window as far as they need, the menus
//! of the tray and notices in the corner (see
//! [`crate::linux::wayland::sheet`]).
//!
//! The pointer on a sheet of a window is the window's, at the place it has
//! there. A sheet on its own hears of the pointer itself; one that takes
//! the keys (the menu of a tray icon) has them until a press anywhere else,
//! which tells it, and it goes.

use super::*;
use crate::linux::wayland::sheet::{self, Sheet};
use crate::sync::Mutex;
use alloc::sync::Arc;
use justdk::wlbridge as wb;

/// The room of a sheet's shadow round it.
const SHADOW: i32 = 16;

/// A sheet as it is on the screen.
struct Shown {
    sheet: Arc<Mutex<Sheet>>,
    handle: u64,
    /// The window it belongs to; None: it is on its own.
    of: Option<u32>,
    at: Rect,
    input: u64,
    generation: u64,
    /// No window over its own covers it.
    clear: bool,
}

/// The sheets, bottom to top.
#[derive(Default)]
pub(super) struct Sheets {
    shown: Vec<Shown>,
    /// [`sheet::changes`] when they were last looked at.
    seen: u64,
    /// The one that has the keys.
    keys: Option<u64>,
    /// The one on its own that the pointer is on.
    over: Option<u64>,
}

impl Sheets {
    /// Did something change since they were last looked at?
    pub(super) fn stale(&self) -> bool {
        sheet::changes() != self.seen
    }

    pub(super) fn has_keys(&self) -> bool {
        self.keys.is_some()
    }

    fn push(&self, handle: u64, kind: u64, a: u64, b: u64) {
        if let Some(s) = self.shown.iter().find(|s| s.handle == handle) {
            s.sheet.lock().push(kind, a, b);
        }
    }

    /// The pointer at (x, y) of the screen, for sheet `handle`.
    fn motion(&self, handle: u64, x: i32, y: i32) {
        if let Some(s) = self.shown.iter().find(|s| s.handle == handle) {
            s.sheet.lock().push(wb::EV_MOTION, (x - s.at.x) as i64 as u64, (y - s.at.y) as i64 as u64);
        }
    }
}

impl Desktop {
    /// Follows the sheets: those that came, went, moved (or their window
    /// did) or have a new frame are drawn again.
    pub(super) fn sync_sheets(&mut self, l: &mut Looper) {
        if self.sheets.shown.is_empty() && !self.sheets.stale() {
            return;
        }
        self.sheets.seen = sheet::changes();
        let mut next: Vec<Shown> = Vec::new();
        for s in sheet::list() {
            let g = s.lock();
            if !g.drawn {
                continue;
            }
            let (of, at) = if g.parent == 0 {
                (None, g.rect((0, 0)))
            } else {
                let Some(w) = self.windows.iter().find(|w| w.app.ident() == g.parent) else { continue };
                if !w.shown(self.space) || self.moving(w.id) {
                    continue;
                }
                (Some(w.id), g.rect(w.app.origin(w.body())))
            };
            let clear = of.is_none_or(|id| {
                let above = self.windows.iter().skip_while(|w| w.id != id).skip(1);
                !above.filter(|w| w.shown(self.space)).any(|w| w.rect.overlaps(&at))
            });
            let (handle, input, generation) = (g.handle, g.input, g.generation);
            drop(g);
            next.push(Shown { sheet: s, handle, of, at, input, generation, clear });
        }
        let old = core::mem::replace(&mut self.sheets.shown, next);
        for n in &self.sheets.shown {
            let was = old.iter().find(|o| o.handle == n.handle);
            if was.is_some_and(|o| (o.at, o.generation, o.clear) == (n.at, n.generation, n.clear)) {
                continue;
            }
            l.damage_over(was.map_or(n.at, |o| o.at.union(&n.at)).grow(SHADOW));
            // Its frame is shown with this drawing of the screen.
            if was.is_none_or(|o| o.generation != n.generation) {
                n.sheet.lock().push(wb::EV_DRAWN, 0, 0);
            }
        }
        for o in old.iter().filter(|o| !self.sheets.shown.iter().any(|n| n.handle == o.handle)) {
            l.damage_over(o.at.grow(SHADOW));
        }
        // The keys: a menu on its own takes them when it comes.
        let has = |h: u64| self.sheets.shown.iter().any(|s| s.handle == h);
        if self.sheets.keys.is_some_and(|h| !has(h)) {
            self.give_keys(l, None);
        }
        if self.sheets.keys.is_none() {
            let new = |s: &&Shown| s.input == wb::SHEET_KEYS && !old.iter().any(|o| o.handle == s.handle);
            if let Some(h) = self.sheets.shown.iter().rev().find(new).map(|s| s.handle) {
                self.give_keys(l, Some(h));
            }
        }
    }

    /// The keys go to sheet `to` (None: back to the window in front).
    fn give_keys(&mut self, l: &mut Looper, to: Option<u64>) {
        let front = self.focused();
        if let Some(h) = self.sheets.keys.take() {
            self.sheets.push(h, wb::EV_FOCUS, 0, 0);
        }
        self.sheets.keys = to;
        if let Some(h) = to {
            self.sheets.push(h, wb::EV_FOCUS, 1, 0);
        }
        // The name over the tray icon goes, or comes back.
        self.damage_bar(l);
        // The window in front looks it, or does not any more.
        for id in [front, self.focused()].into_iter().flatten() {
            if let Some(w) = self.window(id) {
                l.damage(w.bounds());
            }
        }
    }

    /// A press at (x, y): the menu with the keys goes, unless it is on it
    /// or on another sheet of its kind (a menu it opened).
    pub(super) fn press_beside_sheets(&mut self, l: &mut Looper, x: i32, y: i32) {
        if self.sheets.keys.is_some() && self.sheet_at(x, y).is_none_or(|s| s.1.is_some()) {
            self.give_keys(l, None);
        }
    }

    /// After a press: the menus of a window go when it did not hear of it
    /// itself (on the desktop, the dock, its frame, another window). `heard`
    /// is the window that did.
    pub(super) fn cancel_menus(&mut self, heard: Option<u32>) {
        let mut open: Vec<u32> = self.sheets.shown.iter().filter(|s| s.input == wb::SHEET_POINTER).filter_map(|s| s.of).collect();
        open.sort_unstable();
        open.dedup();
        for id in open.into_iter().filter(|&id| heard != Some(id)) {
            if let Some(w) = self.window_mut(id) {
                w.app.pressed_beside();
            }
        }
        // The ones on their own without the keys (a tray icon's, while its
        // program has a window in front): only if no window heard, for the
        // press on one, or the focus going to it, tells the program.
        if heard.is_none() && !matches!(self.drag, Some(Drag::Sheet(_))) {
            for s in self.sheets.shown.iter().filter(|s| s.of.is_none() && s.input == wb::SHEET_POINTER) {
                s.sheet.lock().push(wb::EV_CANCEL, 0, 0);
            }
        }
    }

    /// The sheet at (x, y), and the window it belongs to.
    pub(super) fn sheet_at(&self, x: i32, y: i32) -> Option<(u64, Option<u32>)> {
        let hit = |s: &&Shown| s.clear && s.input != wb::SHEET_BLIND && s.at.contains(x, y);
        self.sheets.shown.iter().rev().find(hit).map(|s| (s.handle, s.of))
    }

    /// A press of the left button: true if a sheet took it.
    pub(super) fn sheet_press(&mut self, l: &mut Looper, x: i32, y: i32, double: bool) -> bool {
        match self.sheet_at(x, y) {
            Some((_, Some(id))) => {
                self.shell_window_click(l);
                if self.focused() != Some(id) {
                    self.raise(l, id);
                }
                let Some(win) = self.window_mut(id) else { return true };
                let body = win.body();
                let action = win.app.press(x - body.x, y - body.y, double, body);
                self.drag = Some(Drag::Body(id));
                self.act(l, Some(id), action);
                true
            }
            Some((h, None)) => {
                // A press on a notice opens what it is about.
                self.called();
                self.sheets.motion(h, x, y);
                self.sheets.push(h, wb::EV_BUTTON, wb::BTN_LEFT, 1);
                self.drag = Some(Drag::Sheet(h));
                true
            }
            None => false,
        }
    }

    /// The pointer moved with the button down since a press on sheet `h`:
    /// from a menu to the one it opened, too.
    pub(super) fn sheet_drag(&mut self, h: u64, x: i32, y: i32) {
        let h = self.sheet_held(h, x, y);
        self.sheets.motion(h, x, y);
    }

    pub(super) fn sheet_release(&mut self, h: u64) {
        let h = self.sheet_held(h, self.mouse.0, self.mouse.1);
        self.sheets.push(h, wb::EV_BUTTON, wb::BTN_LEFT, 0);
    }

    fn sheet_held(&self, h: u64, x: i32, y: i32) -> u64 {
        self.sheet_at(x, y).filter(|s| s.1.is_none()).map_or(h, |s| s.0)
    }

    /// A right click: true if a sheet took it.
    pub(super) fn sheet_menu(&mut self, l: &mut Looper, x: i32, y: i32) -> bool {
        match self.sheet_at(x, y) {
            Some((_, Some(id))) => {
                if let Some(win) = self.window_mut(id) {
                    let b = win.body();
                    let action = win.app.menu(x - b.x, y - b.y, b);
                    self.act(l, Some(id), action);
                }
                true
            }
            Some((h, None)) => {
                self.sheets.motion(h, x, y);
                self.sheets.push(h, wb::EV_BUTTON, wb::BTN_RIGHT, 1);
                self.sheets.push(h, wb::EV_BUTTON, wb::BTN_RIGHT, 0);
                true
            }
            None => false,
        }
    }

    /// The wheel over a sheet (lines down, columns right): true if there is
    /// one under the pointer.
    pub(super) fn sheet_wheel(&mut self, lines: i32, cols: i32) -> bool {
        match self.sheet_at(self.mouse.0, self.mouse.1) {
            Some((_, Some(id))) => {
                if let Some(win) = self.window_mut(id) {
                    if lines != 0 {
                        win.app.scroll(lines);
                    }
                    if cols != 0 {
                        win.app.hscroll(cols);
                    }
                }
                true
            }
            Some((h, None)) => {
                self.sheets.push(h, wb::EV_SCROLL, lines as i64 as u64, cols as i64 as u64);
                true
            }
            None => false,
        }
    }

    /// The pointer is at (x, y), over sheet `on` or none: the ones on their
    /// own hear of it.
    pub(super) fn sheet_hover(&mut self, on: Option<(u64, Option<u32>)>, x: i32, y: i32) {
        let on = on.filter(|s| s.1.is_none()).map(|s| s.0);
        if self.sheets.over != on {
            if let Some(h) = self.sheets.over {
                self.sheets.push(h, wb::EV_LEAVE, 0, 0);
            }
            self.sheets.over = on;
        }
        if let Some(h) = on {
            self.sheets.motion(h, x, y);
        }
    }

    /// A key for the menu that has them.
    pub(super) fn sheet_key(&mut self, k: KeyEvent) {
        let keys = self.sheets.keys;
        if let Some(s) = self.sheets.shown.iter().find(|s| Some(s.handle) == keys) {
            s.sheet.lock().key(k);
        }
    }

    /// Draws the sheets inside `r`.
    pub(super) fn draw_sheets(&self, c: &mut Canvas, r: Rect) {
        for s in self.sheets.shown.iter().filter(|s| s.clear && r.overlaps(&s.at.grow(SHADOW))) {
            let g = s.sheet.lock();
            let f = &g.frame;
            // A plain menu stands out with a soft shadow; one that is see-
            // through at its corners is round, or has a shadow of its own.
            let (w, h) = (f.pixel_width(), f.pixel_height());
            let solid = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|&(x, y)| f.pixel(x, y) >> 24 == 0xFF);
            if solid && g.input != wb::SHEET_BLIND {
                c.shadow(s.at, 2, SHADOW / 2, 70);
            }
            c.draw_image(f, s.at.x, s.at.y, 255);
        }
    }
}
