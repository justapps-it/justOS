//! Windows, in just UI: a frame of dark glass (the blurred wallpaper under
//! a dark tint, a thin white line all round, a lighter one along the top)
//! with the app's name at the top left and three round buttons at the top
//! right in a pill with a thin outline (minimise, full screen, and close,
//! always orange; as ArcBase's window decoration); the content
//! sits in a darker pane inside the frame. An app with a sidebar is a split
//! window instead (just UI's SplitWindow): two panels of glass a gap apart,
//! big corners outside and small ones where they face each other (just
//! UI's corner game), so they still read as one window; in full screen it
//! goes back to two panes in one frame. The panes have no line of their own. Eight
//! handles resize it; maximised it fills the desktop above the bar, in full
//! screen all of the screen (square corners, the bar hides). Their content
//! is an [`App`].

use super::gfx::{Canvas, Rect};
use super::text::{self, Font};
use super::ui;
use crate::dev::input::KeyEvent;
use alloc::boxed::Box;
use alloc::string::String;
pub use justshell::wm::{Handle, Mode, R};
use justshell::wm::{handle_at, MIN_H, MIN_W};

/// The title row.
pub const TITLE_H: i32 = 60;
/// The frame around the content pane, and the gap between panes (the same
/// for programs' windows: `WIN_PANE_GAP`).
pub const GAP: i32 = justdk::syscall::WIN_PANE_GAP;
const FRAME_RAD: i32 = 26;
/// The corners of the panes: their outer ones follow the frame's, the
/// inner ones are small (just UI's 10 and 6).
const PANE_RAD: i32 = FRAME_RAD - GAP;
const PANE_TOP: i32 = 12;
const PANE_JOIN: i32 = 6;
/// The buttons: 28 across, 8 apart, in a pill 40 high.
const CTL_BTN: i32 = 28;
const CTL_GAP: i32 = 8;
const CTL_PAD_X: i32 = 6;
const CTL_PAD_Y: i32 = 6;
/// The pill: white 9 % with a white line of 12 %.
const CTL_PILL: u32 = 0x17FF_FFFF;
const CTL_PILL_EDGE: u32 = 0x1FFF_FFFF;
/// The buttons in it: dark, lighter under the pointer, with a faint line.
const CTL_FILL: u32 = 0xEB25_222C;
const CTL_FILL_HOT: u32 = 0xF540_3C4A;
const CTL_EDGE: u32 = 0x1AFF_FFFF;
/// The frame's glass: rgba(16,18,26,.72) over the blurred wallpaper, a
/// little more opaque behind other windows.
const FRAME_TINT: u32 = 0xB810_121A;
const FRAME_TINT_IDLE: u32 = 0xD410_121A;
const FRAME_EDGE: u32 = 0x1FFF_FFFF;
const FRAME_SHEEN: u32 = 0x2EFF_FFFF;
/// The close button: justOS's orange, always (darker under the pointer).
const CTL_CLOSE: u32 = 0xFFFF_5A1F;
const CTL_CLOSE_HOT: u32 = 0xFFE8_4A12;
const TITLE_INK: u32 = 0xFFFF_FFFF;
const TITLE_INK_DIM: u32 = 0xFF88_8888;
/// The panes: black 30 %, the sidebar's white 2.5 %, with no line of their
/// own (the frame has one).
const PANE_FILL: u32 = 0x4D00_0000;
const SIDE_FILL: u32 = 0x06FF_FFFF;
/// A window with a sidebar is split in two panels of glass of its own, as
/// just UI's SplitWindow: big corners outside, small ones (10) where they
/// face each other across the gap, so the two still read as one window.
const SPLIT_JOIN: i32 = 10;
const SIDE_RADS: [i32; 4] = [FRAME_RAD, SPLIT_JOIN, SPLIT_JOIN, FRAME_RAD];
const MAIN_RADS: [i32; 4] = [SPLIT_JOIN, FRAME_RAD, FRAME_RAD, SPLIT_JOIN];
/// Their glass: rgba(16,18,26,.68) and the content's darker rgba(12,14,20),
/// a little more opaque behind other windows.
const SIDE_TINT: u32 = 0xB010_121A;
const SIDE_TINT_IDLE: u32 = 0xD010_121A;
const MAIN_TINT: u32 = 0xC80C_0E14;
const MAIN_TINT_IDLE: u32 = 0xDE0C_0E14;

/// What an app asks the desktop to do after an event.
pub enum Action {
    None,
    /// Draw the content again.
    Redraw,
    /// Type a command line into the terminal (opening it).
    Run(String),
    /// Open a file with the app made for it.
    OpenFile(String),
    /// Open a built-in app.
    Open(&'static str),
    /// Start an installed program that opens its own window.
    Spawn(String),
    /// Show a notification: title, text, icon.
    Notify(String, String, &'static str),
    /// The wallpaper changed: draw everything again.
    Wallpaper,
}

/// What an app is doing that the dock shows while it lasts (see
/// [`App::activity`]).
#[derive(Clone, PartialEq, Eq)]
pub enum Live {
    /// A song loaded in the player: its title, its album, where it is and
    /// how long it is (seconds), whether it plays, and the player's
    /// shuffle and repeat.
    Music { title: String, album: String, pos: u32, len: u32, playing: bool, shuffle: bool, repeat: bool },
    /// A timer: the time left ("04:59"), its name, and whether it rings.
    Timer { left: String, label: String, ringing: bool },
}

/// The content of a window. Positions handed to it are relative to the
/// content area unless said otherwise.
/// What the bar's music player asks of the app playing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Media {
    Toggle,
    Next,
    Prev,
    /// Go to this thousandth of the song.
    Seek(u32),
    Shuffle,
    Repeat,
}

pub trait App {
    fn title(&self) -> String;
    fn icon(&self) -> &str;
    /// The size of the content area the app would like.
    fn size(&self) -> (i32, i32);
    /// Draws the content; `blur` is the blurred wallpaper (for glass).
    fn draw(&mut self, c: &mut Canvas, area: Rect, blur: &Canvas, focused: bool);
    fn press(&mut self, _x: i32, _y: i32, _double: bool, _area: Rect) -> Action {
        Action::None
    }
    /// The pointer moved with the button down, after a press on the content.
    fn drag(&mut self, _x: i32, _y: i32, _area: Rect) -> bool {
        false
    }
    fn release(&mut self, _area: Rect) -> Action {
        Action::None
    }
    /// The pointer moved over the content (`None`: it left).
    fn hover(&mut self, _at: Option<(i32, i32)>, _area: Rect) -> bool {
        false
    }
    /// The right button over the content.
    fn menu(&mut self, _x: i32, _y: i32, _area: Rect) -> Action {
        Action::None
    }
    fn key(&mut self, _ev: KeyEvent) -> Action {
        Action::None
    }
    /// Called ten times a second; true if the content changed.
    fn tick(&mut self) -> bool {
        false
    }
    /// After a [`tick`](Self::tick) that returned true: the part of the
    /// content that changed, when it is not all of it (on the screen;
    /// `area` is the content area). A blinking caret is a few pixels, not
    /// a window.
    fn changed(&mut self, _area: Rect) -> Option<Rect> {
        None
    }
    /// Does the app want a call to [`frame`](Self::frame) on every frame?
    fn animating(&self) -> bool {
        false
    }
    /// A frame while [`animating`](Self::animating); true to redraw.
    fn frame(&mut self) -> bool {
        false
    }
    /// A short name, to find an open window of the same kind.
    fn kind(&self) -> &'static str;
    /// Mouse wheel over the content.
    fn scroll(&mut self, _lines: i32) -> bool {
        false
    }
    /// Can the window be made bigger than [`size`](Self::size)?
    fn resizable(&self) -> bool {
        false
    }
    /// Width of a sidebar drawn as a card of its own at the left of the
    /// content area (0: none). The app still draws into the whole area;
    /// its main content starts at `sidebar() + GAP`.
    fn sidebar(&self) -> i32 {
        0
    }
    /// The window is closing (save what needs saving).
    fn close(&mut self) {}
    /// False when the window should go (its program ended).
    fn alive(&self) -> bool {
        true
    }
    /// Asked after each [`drag`](Self::drag): files the user started to
    /// carry out of the window (absolute paths), if any. The desktop then
    /// carries them until the button goes up.
    fn drag_files(&mut self) -> Option<alloc::vec::Vec<String>> {
        None
    }
    /// Files are carried over the content (`None`: they left); the app may
    /// light up the place they would land. True to redraw.
    fn drop_over(&mut self, _at: Option<(i32, i32)>, _paths: &[String], _area: Rect) -> bool {
        false
    }
    /// Files were let go over the content. `None`: the app does not take
    /// them (the desktop says so); otherwise what to do next.
    fn drop_files(&mut self, _paths: &[String], _x: i32, _y: i32, _area: Rect) -> Option<Action> {
        None
    }
    /// Files changed somewhere (a drop moved or copied some): show them again.
    fn refresh(&mut self) {}
    /// Something going on that the dock shows (music playing, a timer
    /// running), asked about ten times a second; None most of the time.
    fn activity(&self) -> Option<Live> {
        None
    }
    /// The bar's player controls the song (only an app that shows
    /// [`Live::Music`]); true if it did something.
    fn media(&mut self, _m: Media) -> bool {
        false
    }
    /// A number for the window that no other window has, for
    /// [`parent`](Self::parent) to name it (0: none).
    fn ident(&self) -> u64 {
        0
    }
    /// The [`ident`](Self::ident) of the window this one belongs to (a
    /// dialog's window), or 0. It opens over that window, stays above it,
    /// and is minimised and brought back with it.
    fn parent(&self) -> u64 {
        0
    }
}

/// A window: its frame on the screen (title row included), its content and
/// where it is.
pub struct Window {
    pub id: u32,
    pub app: Box<dyn App>,
    pub rect: Rect,
    pub minimized: bool,
    /// Normal, maximised (the bar stays) or full screen (the bar hides).
    pub mode: Mode,
    /// Snapped to half the screen: the frame it had before.
    pub snapped: Option<Rect>,
    /// The virtual desktop it is on.
    pub space: usize,
    /// The window button under the pointer.
    pub hover: Option<usize>,
    /// The title last drawn (a program may change it at any time).
    pub drawn_title: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Title,
    Minimize,
    /// The full-screen button.
    Full,
    Close,
    /// One of the eight resize handles.
    Edge(Handle),
    Body(i32, i32),
}

/// A rectangle for the shell's geometry.
pub fn to_r(r: Rect) -> R {
    R::new(r.x, r.y, r.w, r.h)
}

pub fn from_r(r: R) -> Rect {
    Rect::new(r.x, r.y, r.w, r.h)
}

/// The two panes of a window with a sidebar: big corners outside, small
/// ones where they meet (`left`: the sidebar), small ones at the top under
/// the title.
pub fn pane(c: &mut Canvas, r: Rect, left: bool, right: bool) {
    let (o, t, j) = (PANE_RAD, PANE_TOP, PANE_JOIN);
    let radii = match (left, right) {
        (true, false) => [t, j, j, o],
        (false, true) => [j, t, o, j],
        _ => [t, t, o, o],
    };
    c.fill_round_corners(r, radii, if left && !right { SIDE_FILL } else { PANE_FILL });
}

impl Window {
    pub fn new(id: u32, app: Box<dyn App>, x: i32, y: i32) -> Window {
        let (w, h) = app.size();
        let (w, h) = Window::outer_size(w, h);
        Window { id, app, rect: Rect::new(x, y, w, h), minimized: false, mode: Mode::Normal, snapped: None, space: 0, hover: None, drawn_title: String::new() }
    }

    /// Is it on desktop `space` and not minimised?
    pub fn shown(&self, space: usize) -> bool {
        !self.minimized && self.space == space
    }

    /// The frame around a content area of `w` x `h`.
    pub fn outer_size(w: i32, h: i32) -> (i32, i32) {
        (w + 2 * GAP, h + TITLE_H + GAP)
    }

    /// Full screen (the bar hides over it).
    pub fn full(&self) -> bool {
        self.mode.is_full()
    }

    /// Maximised or full screen: it does not move or resize by hand.
    pub fn zoomed(&self) -> bool {
        !self.mode.free()
    }

    pub fn title_rect(&self) -> Rect {
        Rect::new(self.rect.x, self.rect.y, self.rect.w, TITLE_H)
    }

    pub fn body(&self) -> Rect {
        Rect::new(self.rect.x + GAP, self.rect.y + TITLE_H, self.rect.w - 2 * GAP, self.rect.h - TITLE_H - GAP)
    }

    /// The pill of window buttons at the right of the title row.
    pub fn controls(&self) -> Rect {
        let w = 3 * CTL_BTN + 2 * CTL_GAP + 2 * CTL_PAD_X;
        let h = CTL_BTN + 2 * CTL_PAD_Y;
        Rect::new(self.rect.right() - GAP - w, self.rect.y + (TITLE_H - h) / 2, w, h)
    }

    /// Minimise, full screen, close.
    pub fn buttons(&self) -> [Rect; 3] {
        let p = self.controls();
        let b = |i: i32| Rect::new(p.x + CTL_PAD_X + i * (CTL_BTN + CTL_GAP), p.y + CTL_PAD_Y, CTL_BTN, CTL_BTN);
        [b(0), b(1), b(2)]
    }

    /// What it covers on the screen, its shadow included.
    pub fn bounds(&self) -> Rect {
        if self.full() {
            self.rect
        } else {
            shadow_area(self.rect)
        }
    }

    /// The resize handle under (`x`, `y`): only for a window that can be
    /// resized and is neither maximised nor full screen.
    pub fn handle_at(&self, x: i32, y: i32) -> Option<Handle> {
        if !self.app.resizable() || self.zoomed() {
            return None;
        }
        handle_at(to_r(self.rect), x, y)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if let Some(h) = self.handle_at(x, y) {
            return Some(Hit::Edge(h));
        }
        let [min, full, close] = self.buttons();
        if close.contains(x, y) {
            return Some(Hit::Close);
        } else if full.contains(x, y) {
            return Some(Hit::Full);
        } else if min.contains(x, y) {
            return Some(Hit::Minimize);
        } else if self.title_rect().contains(x, y) {
            return Some(Hit::Title);
        }
        let b = self.body();
        if self.rect.contains(x, y) {
            Some(Hit::Body((x - b.x).clamp(0, b.w - 1), (y - b.y).clamp(0, b.h - 1)))
        } else {
            None
        }
    }

    /// The two panels of a split window with a sidebar `side` units wide:
    /// the sidebar's (with the title) and the content's (with the buttons),
    /// a pane's gap apart.
    pub fn split_panels(&self, side: i32) -> (Rect, Rect) {
        let (f, b) = (self.rect, self.body());
        let x = b.x + side + GAP;
        (Rect::new(f.x, f.y, b.x + side - f.x, f.h), Rect::new(x, f.y, f.right() - x, f.h))
    }

    pub fn draw(&mut self, c: &mut Canvas, blur: &Canvas, focused: bool, clip: Rect) {
        let body = self.body();
        let full = self.full();
        let frame = self.rect;
        let rad = if full { 0 } else { FRAME_RAD };
        let side = self.app.sidebar().min(body.w / 2);
        let split = (side > 0 && !full).then(|| self.split_panels(side));
        if clip.overlaps(&self.bounds()) {
            // Dark glass: the blurred wallpaper under the tint, a white
            // line inside the edge and a lighter one along the top; for a
            // split window, two panels of it.
            if let Some((sp, mp)) = split {
                for r in [sp, mp] {
                    c.shadow(r, FRAME_RAD, 40, if focused { 120 } else { 80 });
                    c.shadow(r, FRAME_RAD, 8, if focused { 70 } else { 45 });
                }
                let tints = if focused { (SIDE_TINT, MAIN_TINT) } else { (SIDE_TINT_IDLE, MAIN_TINT_IDLE) };
                for (r, rads, tint) in [(sp, SIDE_RADS, tints.0), (mp, MAIN_RADS, tints.1)] {
                    c.blit_round_corners(blur, r, rads, tint);
                    c.stroke_round_corners(r, rads, 1, FRAME_EDGE);
                    c.sheen_round_corners(r, rads, 1, FRAME_SHEEN);
                }
            } else {
                if !full {
                    c.shadow(frame, rad, 40, if focused { 140 } else { 90 });
                    c.shadow(frame, rad, 8, if focused { 80 } else { 50 });
                }
                c.blit_round(blur, frame, rad, if focused { FRAME_TINT } else { FRAME_TINT_IDLE });
                if !full {
                    c.stroke_round(frame, rad, 1, FRAME_EDGE);
                    c.sheen_round(frame, rad, 1, FRAME_SHEEN);
                }
            }
            let t = self.title_rect();
            let (lh, _) = text::metrics(Font::Strong15);
            let pill = self.controls();
            // The title counts as drawn only when all of the title bar (on
            // the screen) was: a repaint of a small part (the pointer
            // passing over it) would otherwise put only a piece of a new
            // title on the screen, and never repaint the bar for the rest.
            let title = self.app.title();
            let shown = t.intersect(&c.bounds());
            if clip.intersect(&shown) == shown {
                self.drawn_title = title.clone();
            }
            let room = split.map_or(pill.x, |(sp, _)| sp.right()) - t.x - 40;
            let name = text::fit(Font::Strong15, &title, room);
            let fg = if focused { TITLE_INK } else { TITLE_INK_DIM };
            text::draw(c, Font::Strong15, t.x + 22, t.y + (TITLE_H - lh) / 2, &name, fg);
            let full_icon = if full { "minimize-2" } else { "maximize-2" };
            let k = ui::kit();
            c.fill_round(pill, pill.h / 2, CTL_PILL);
            c.stroke_round(pill, pill.h / 2, 1, CTL_PILL_EDGE);
            for (i, (b, icon)) in self.buttons().iter().zip(["chevron-down", full_icon, "x"]).enumerate() {
                let hot = self.hover == Some(i);
                let (fill, edge, ink) = match (i == 2, hot) {
                    (true, true) => (CTL_CLOSE_HOT, 0x33FF_FFFF, ui::WHITE),
                    (true, false) => (CTL_CLOSE, 0x33FF_FFFF, ui::WHITE),
                    (_, true) => (CTL_FILL_HOT, 0x33FF_FFFF, ui::WHITE),
                    (_, false) => (CTL_FILL, CTL_EDGE, if focused { 0xFFE4_E4E7 } else { 0xFF88_8888 }),
                };
                let (cx, cy, r) = (b.x + b.w / 2, b.y + b.h / 2, b.w / 2);
                c.fill_circle(cx, cy, r, fill);
                c.stroke_round(*b, r, 1, edge);
                k.icon_mid(c, icon, 15, cx, cy, ink);
            }
        }
        if clip.overlaps(&body) {
            if split.is_some() {
                // The panels are the panes.
            } else if side > 0 {
                let sb = Rect::new(body.x, body.y, side, body.h);
                let main = Rect::new(body.x + side + GAP, body.y, body.w - side - GAP, body.h);
                pane(c, sb, true, false);
                pane(c, main, false, true);
            } else if full {
                c.fill(body, PANE_FILL);
            } else {
                pane(c, body, true, true);
            }
            let saved = c.clip();
            c.set_clip(saved.intersect(&body));
            self.app.draw(c, body, blur, focused);
            c.set_clip(saved);
        }
    }

    /// The window drawn on its own (for the animations): the picture and
    /// where it goes on the screen.
    pub fn snapshot(&mut self, blur: &Canvas, focused: bool) -> (Canvas, Rect) {
        let b = self.bounds();
        let local_blur = blur.crop(b);
        let mut layer = Canvas::new_layer_at(b.w, b.h, blur.scale());
        let saved = self.rect;
        self.rect = self.rect.offset(-b.x, -b.y);
        let all = layer.bounds();
        self.draw(&mut layer, &local_blur, focused, all);
        self.rect = saved;
        (layer, b)
    }

    /// The smallest frame: 460 x 320 for a window that can be resized (or
    /// its own size, if smaller), its size for one that cannot.
    pub fn min_size(&self) -> (i32, i32) {
        let (w, h) = Window::outer_size(self.app.size().0, self.app.size().1);
        if self.app.resizable() {
            (MIN_W.min(w), MIN_H.min(h))
        } else {
            (w, h)
        }
    }
}

/// What a framed window's shadow reaches.
pub fn shadow_area(r: Rect) -> Rect {
    r.grow(42).offset(0, 14)
}
