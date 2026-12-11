//! Emoji, simboli e appunti: the panel of Just+. and Just+V, as Windows
//! has it. It floats over the windows and never takes the focus, so what
//! is chosen goes to the window in front: an emoji or a symbol is typed
//! there, a text of the clipboard's history is put back on the clipboard
//! and pasted (Ctrl+V; Ctrl+Maiusc+V in the terminal).

use crate::dev::input::{self, Key, KeyEvent};
use crate::gui::gfx::{Canvas, Rect};
use crate::gui::text::{self, Font};
use crate::gui::ui;
use crate::gui::wm::{Action, App};
use crate::sync::IrqLock;
use alloc::string::String;
use alloc::vec::Vec;

const PAD: i32 = 14;
const TABS_H: i32 = 34;
const GROUPS_H: i32 = 34;
/// A cell of the emoji and symbol grids, and an emoji in it.
const CELL: i32 = 42;
const EMOJI: i32 = 28;
const CLIP_H: i32 = 58;
const CLEAR_H: i32 = 34;
/// How many emoji "Recenti" keeps.
const RECENT_MAX: usize = 32;

/// The symbols of the fonts, as the panel lists them.
const SYMBOLS: &str = "€£$§©®™°·•…–—«»‘’“”×÷±−²³½→←↑↓★✓✗♥♪àèéìòùÀÈÉÌÒÙçÇñÑäöüßøåæœ¿¡@#%&*~^|\\{}[]<>";

/// The group symbols, by the atlas' group names.
const GROUP_ICONS: [(&str, &str); 9] = [
    ("Faccine", "smile"),
    ("Persone", "hand"),
    ("Cuori", "heart"),
    ("Natura", "leaf"),
    ("Cibo", "apple"),
    ("Attività", "trophy"),
    ("Viaggi", "plane"),
    ("Oggetti", "lamp"),
    ("Simboli", "hash"),
];

/// The emoji chosen last, newest first.
static RECENT: IrqLock<Vec<char>> = IrqLock::new(Vec::new());

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Emoji,
    Symbols,
    Clips,
}

const TABS: [Tab; 3] = [Tab::Emoji, Tab::Symbols, Tab::Clips];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hot {
    Tab(usize),
    /// A group of emoji (0: Recenti).
    Group(usize),
    Cell(usize),
    Clip(usize),
    Forget(usize),
    Clear,
}

pub struct Panel {
    tab: Tab,
    /// The group of emoji shown (0: Recenti, then the atlas' groups).
    group: usize,
    scroll: i32,
    hot: Option<Hot>,
    area: Rect,
}

impl Panel {
    pub fn new(tab: Tab) -> Panel {
        let group = if RECENT.lock().is_empty() { 1 } else { 0 };
        Panel { tab, group, scroll: 0, hot: None, area: Rect::new(0, 0, 0, 0) }
    }

    fn tabs_rect(area: Rect) -> Rect {
        Rect::new(area.x + PAD, area.y + PAD, area.w - 2 * PAD, TABS_H)
    }

    /// The group bar (emoji only).
    fn groups_rect(area: Rect) -> Rect {
        Rect::new(area.x + PAD, area.y + PAD + TABS_H + 10, area.w - 2 * PAD, GROUPS_H)
    }

    /// Where the list or the grid scrolls.
    fn body(&self, area: Rect) -> Rect {
        let top = match self.tab {
            Tab::Emoji => Self::groups_rect(area).bottom() + 8,
            _ => area.y + PAD + TABS_H + 10,
        };
        let bottom = match self.tab {
            Tab::Clips if !ui::clip_history().is_empty() => area.bottom() - PAD - CLEAR_H - 8,
            _ => area.bottom() - PAD,
        };
        Rect::new(area.x + PAD, top, area.w - 2 * PAD, (bottom - top).max(0))
    }

    fn clear_rect(area: Rect) -> Rect {
        let w = 150;
        Rect::new(area.right() - PAD - w, area.bottom() - PAD - CLEAR_H, w, CLEAR_H)
    }

    /// The group buttons: Recenti and each of the atlas.
    fn group_rects(area: Rect) -> Vec<Rect> {
        let r = Self::groups_rect(area);
        let n = 1 + justgfx::emoji::get().map_or(0, |e| e.groups().len()) as i32;
        let w = (r.w / n.max(1)).max(1);
        (0..n).map(|i| Rect::new(r.x + i * w, r.y, w, r.h)).collect()
    }

    /// The characters of the grid shown.
    fn chars(&self) -> Vec<char> {
        match self.tab {
            Tab::Emoji if self.group == 0 => RECENT.lock().clone(),
            Tab::Emoji => justgfx::emoji::get()
                .and_then(|e| e.groups().get(self.group - 1))
                .map(|g| g.1.clone())
                .unwrap_or_default(),
            Tab::Symbols => SYMBOLS.chars().collect(),
            Tab::Clips => Vec::new(),
        }
    }

    fn cols(body: Rect) -> i32 {
        (body.w / CELL).max(1)
    }

    /// Cell `i` of the grid, scrolled.
    fn cell_rect(&self, body: Rect, i: usize) -> Rect {
        let cols = Self::cols(body);
        // The cells spread over the width.
        let w = body.w / cols;
        let (col, row) = (i as i32 % cols, i as i32 / cols);
        Rect::new(body.x + col * w, body.y + row * CELL - self.scroll, w, CELL)
    }

    fn clip_rect(&self, body: Rect, i: usize) -> Rect {
        Rect::new(body.x, body.y + i as i32 * (CLIP_H + 8) - self.scroll, body.w, CLIP_H)
    }

    fn forget_rect(clip: Rect) -> Rect {
        Rect::new(clip.right() - 34, clip.y + 8, 26, 26)
    }

    /// How tall what scrolls is.
    fn content_h(&self, body: Rect) -> i32 {
        match self.tab {
            Tab::Clips => {
                let n = ui::clip_history().len() as i32;
                (n * (CLIP_H + 8) - 8).max(0)
            }
            _ => {
                let n = self.chars().len() as i32;
                let cols = Self::cols(body);
                (n + cols - 1) / cols * CELL
            }
        }
    }

    fn hit(&self, area: Rect, x: i32, y: i32) -> Option<Hot> {
        let tabs = Self::tabs_rect(area);
        if tabs.contains(x, y) {
            return ui::segments(tabs, TABS.len()).iter().position(|r| r.contains(x, y)).map(Hot::Tab);
        }
        if self.tab == Tab::Emoji {
            if let Some(i) = Self::group_rects(area).iter().position(|r| r.contains(x, y)) {
                return Some(Hot::Group(i));
            }
        }
        if self.tab == Tab::Clips && !ui::clip_history().is_empty() && Self::clear_rect(area).contains(x, y) {
            return Some(Hot::Clear);
        }
        let body = self.body(area);
        if !body.contains(x, y) {
            return None;
        }
        match self.tab {
            Tab::Clips => {
                let n = ui::clip_history().len();
                (0..n).find(|&i| self.clip_rect(body, i).contains(x, y)).map(|i| {
                    if Self::forget_rect(self.clip_rect(body, i)).contains(x, y) {
                        Hot::Forget(i)
                    } else {
                        Hot::Clip(i)
                    }
                })
            }
            _ => (0..self.chars().len()).find(|&i| self.cell_rect(body, i).contains(x, y)).map(Hot::Cell),
        }
    }

    /// Types `ch` into the window in front.
    fn type_char(ch: char) {
        input::inject(KeyEvent { key: Key::Char(ch), ctrl: false, alt: false, shift: false });
    }

    /// Pastes text `i` of the history into the window in front.
    fn paste(i: usize) {
        let Some(t) = ui::clip_history().get(i).cloned() else { return };
        paste_text(&t);
    }

    fn remember(ch: char) {
        let mut r = RECENT.lock();
        r.retain(|&c| c != ch);
        r.insert(0, ch);
        r.truncate(RECENT_MAX);
    }

    fn draw_grid(&self, c: &mut Canvas, body: Rect) {
        let chars = self.chars();
        if chars.is_empty() {
            let msg = if self.tab == Tab::Emoji && self.group == 0 { "Le emoji che scegli compaiono qui" } else { "" };
            text::draw_centered(c, Font::Body, body.x + body.w / 2, body.y + 40, msg, ui::text_dim());
            return;
        }
        let emoji = justgfx::emoji::get();
        for (i, &ch) in chars.iter().enumerate() {
            let r = self.cell_rect(body, i);
            if r.bottom() < body.y || r.y > body.bottom() {
                continue;
            }
            if self.hot == Some(Hot::Cell(i)) {
                c.fill_round(r.grow(-2), 10, ui::hover());
                c.stroke_round(r.grow(-2), 10, 1, ui::line());
            }
            match (self.tab, emoji) {
                (Tab::Emoji, Some(e)) => {
                    e.draw(c, ch, r.x + (r.w - EMOJI) / 2, r.y + (r.h - EMOJI) / 2, EMOJI);
                }
                _ => {
                    let mut s = String::new();
                    s.push(ch);
                    let (lh, _) = text::metrics(Font::Text20);
                    text::draw_centered(c, Font::Text20, r.x + r.w / 2, r.y + (r.h - lh) / 2, &s, ui::text());
                }
            }
        }
    }

    fn draw_clips(&self, c: &mut Canvas, body: Rect) {
        let list = ui::clip_history();
        if list.is_empty() {
            let kit = ui::kit();
            kit.icon_mid(c, "clipboard", 32, body.x + body.w / 2, body.y + 60, ui::text_faint());
            text::draw_centered(c, Font::Strong, body.x + body.w / 2, body.y + 92, "Niente negli appunti", ui::text());
            text::draw_centered(c, Font::Small, body.x + body.w / 2, body.y + 116, "Quello che copi resta qui finché non spegni", ui::text_dim());
            return;
        }
        let kit = ui::kit();
        let (bh, _) = text::metrics(Font::Body);
        for (i, t) in list.iter().enumerate() {
            let r = self.clip_rect(body, i);
            if r.bottom() < body.y || r.y > body.bottom() {
                continue;
            }
            let hot = matches!(self.hot, Some(Hot::Clip(j) | Hot::Forget(j)) if j == i);
            c.fill_round(r, 12, if hot { ui::hover() } else { ui::pane() });
            c.stroke_round(r, 12, 1, ui::line());
            // Up to two lines, spaces for the line breaks.
            let flat: String = t.chars().map(|ch| if ch == '\n' || ch == '\t' { ' ' } else { ch }).collect();
            let max = r.w - 24 - 34;
            let lines = text::wrap(Font::Body, flat.trim(), max);
            for (k, line) in lines.iter().take(2).enumerate() {
                let more = k == 1 && lines.len() > 2;
                let s = if more { text::fit(Font::Body, &alloc::format!("{line}…"), max) } else { line.clone() };
                text::draw(c, Font::Body, r.x + 12, r.y + 9 + k as i32 * (bh + 2), &s, ui::text());
            }
            if hot {
                let f = Self::forget_rect(r);
                let on = self.hot == Some(Hot::Forget(i));
                if on {
                    c.fill_round(f, 8, ui::hover());
                }
                kit.icon_mid(c, "x", 16, f.x + f.w / 2, f.y + f.h / 2, if on { ui::text() } else { ui::text_dim() });
            }
        }
    }
}

impl App for Panel {
    fn title(&self) -> String {
        String::from("Emoji e appunti")
    }

    fn icon(&self) -> &str {
        "emoji"
    }

    fn kind(&self) -> &'static str {
        "picker"
    }

    fn size(&self) -> (i32, i32) {
        (420, 470)
    }

    fn floating(&self) -> bool {
        true
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, _focused: bool) {
        self.area = area;
        let labels = ["Emoji", "Simboli", "Appunti"];
        let sel = TABS.iter().position(|t| *t == self.tab).unwrap_or(0);
        ui::segmented(c, Self::tabs_rect(area), &labels, sel);
        if self.tab == Tab::Emoji {
            let kit = ui::kit();
            let groups: Vec<String> = justgfx::emoji::get().map(|e| e.groups().iter().map(|g| g.0.clone()).collect()).unwrap_or_default();
            for (i, r) in Self::group_rects(area).into_iter().enumerate() {
                let icon = if i == 0 {
                    "clock"
                } else {
                    groups.get(i - 1).and_then(|g| GROUP_ICONS.iter().find(|(n, _)| n == g)).map_or("smile", |(_, ic)| *ic)
                };
                let on = i == self.group;
                let b = Rect::new(r.x + (r.w - 32) / 2, r.y + 1, 32, 32);
                if on {
                    c.fill_round(b, 9, ui::sel());
                } else if self.hot == Some(Hot::Group(i)) {
                    c.fill_round(b, 9, ui::hover());
                }
                kit.icon_mid(c, icon, 18, b.x + 16, b.y + 16, if on { ui::text() } else { ui::text_dim() });
            }
        }
        let body = self.body(area);
        let old = c.clip();
        c.set_clip(body.intersect(&old));
        match self.tab {
            Tab::Clips => self.draw_clips(c, body),
            _ => self.draw_grid(c, body),
        }
        c.set_clip(old);
        // The scroll bar, when there is more.
        let total = self.content_h(body);
        if total > body.h && body.h > 0 {
            let h = (body.h * body.h / total).max(24);
            let y = body.y + (body.h - h) * self.scroll / (total - body.h).max(1);
            c.fill_round(Rect::new(area.right() - 7, y, 4, h), 2, ui::text_faint());
        }
        if self.tab == Tab::Clips && !ui::clip_history().is_empty() {
            ui::button(c, Self::clear_rect(area), "Cancella tutto", false, self.hot == Some(Hot::Clear));
        }
    }

    fn press(&mut self, x: i32, y: i32, _double: bool, area: Rect) -> Action {
        let (x, y) = (area.x + x, area.y + y);
        match self.hit(area, x, y) {
            Some(Hot::Tab(i)) => {
                self.tab = TABS[i];
                self.scroll = 0;
            }
            Some(Hot::Group(i)) => {
                self.group = i;
                self.scroll = 0;
            }
            Some(Hot::Cell(i)) => {
                let Some(&ch) = self.chars().get(i) else { return Action::None };
                Self::type_char(ch);
                if self.tab == Tab::Emoji {
                    Self::remember(ch);
                }
            }
            Some(Hot::Clip(i)) => {
                Self::paste(i);
                return Action::Close(0);
            }
            Some(Hot::Forget(i)) => ui::forget_clip(Some(i)),
            Some(Hot::Clear) => {
                ui::forget_clip(None);
                self.scroll = 0;
            }
            None => return Action::None,
        }
        self.hot = self.hit(area, x, y);
        Action::Redraw
    }

    fn hover(&mut self, at: Option<(i32, i32)>, area: Rect) -> bool {
        let h = at.and_then(|(x, y)| self.hit(area, area.x + x, area.y + y));
        let changed = h != self.hot;
        self.hot = h;
        changed
    }

    fn scroll(&mut self, lines: i32) -> bool {
        let body = self.body(self.area);
        let max = (self.content_h(body) - body.h).max(0);
        let old = self.scroll;
        self.scroll = (self.scroll + lines * CELL).clamp(0, max);
        old != self.scroll
    }

    fn key(&mut self, ev: KeyEvent) -> Action {
        // It never has the focus; Esc closes it if it ever does.
        if ev.key == Key::Escape {
            return Action::Close(0);
        }
        Action::None
    }
}

/// Puts `text` on the clipboard (first in its history) and pastes it into
/// the window in front, as Ctrl+V there would. The bar's history (Just+V)
/// pastes with it too.
pub fn paste_text(text: &str) {
    ui::copy(text);
    // The terminal pastes with Maiusc too (Ctrl+V is a key of its own
    // there).
    let terminal = crate::gui::wm::open_windows().iter().rev().find(|w| !w.minimized && w.icon != "emoji").is_some_and(|w| w.icon == "terminal");
    input::inject(KeyEvent { key: Key::Char('v'), ctrl: true, alt: false, shift: terminal });
}
