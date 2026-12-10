//! "Da Windows a justOS": what is where for someone who comes from
//! Windows, two columns of cards. The first start points to it with a
//! notification.

use crate::gui::gfx::{Canvas, Rect};
use crate::gui::text::{self, Font};
use crate::gui::ui;
use crate::gui::wm::{Action, App};
use alloc::string::String;

const PAD: i32 = 24;
const HEAD_H: i32 = 84;
const CARD_H: i32 = 76;
const GAP: i32 = 12;

/// On Windows, here, and a Lucide symbol.
const TIPS: [(&str, &str, &str); 14] = [
    ("Menu Start", "Tasto Just, o Just+Spazio per cercare e aprire", "search"),
    ("Barra delle applicazioni", "Il dock in basso: le app aperte e quelle che tieni", "panel-bottom"),
    ("Esplora file (Win+E)", "File, con Just+E", "folder"),
    ("Pannello di controllo", "Impostazioni, con Just+,", "settings"),
    ("Task Manager (Ctrl+Maiusc+Esc)", "Gestione attività, con gli stessi tasti", "activity"),
    ("Alt+Tab, Alt+F4", "Uguali: la finestra dopo, chiudi la finestra", "app-window"),
    ("Win+D, Win+L", "Just+D mostra la scrivania, Just+L blocca", "monitor"),
    ("Visualizzazione attività (Win+Tab)", "Just+Tab: le finestre e le scrivanie", "layout-grid"),
    ("Cronologia appunti (Win+V)", "Just+V", "clipboard"),
    ("Emoji (Win+.)", "Just+.", "smile"),
    ("Strumento di cattura (Win+Maiusc+S)", "Just+Maiusc+S; Stamp per tutto lo schermo", "scissors"),
    ("Programmi .exe", "Si aprono con un doppio clic (Wine è già dentro)", "square-terminal"),
    ("Dischi NTFS e chiavette", "NTFS si legge; FAT32 ed exFAT si leggono e scrivono", "hard-drive"),
    ("Accessibilità", "Impostazioni › Accessibilità: lente, contrasto, tastiera su schermo", "accessibility"),
];

pub struct Welcome {
    scroll: i32,
    area: Rect,
    hot: bool,
}

impl Welcome {
    pub fn new() -> Welcome {
        Welcome { scroll: 0, area: Rect::new(0, 0, 0, 0), hot: false }
    }

    fn card(area: Rect, i: usize, scroll: i32) -> Rect {
        let w = (area.w - 2 * PAD - GAP) / 2;
        let (col, row) = ((i % 2) as i32, (i / 2) as i32);
        Rect::new(area.x + PAD + col * (w + GAP), area.y + HEAD_H + row * (CARD_H + GAP) - scroll, w, CARD_H)
    }

    fn ok_rect(area: Rect) -> Rect {
        Rect::new(area.right() - PAD - 130, area.y + 26, 130, 36)
    }

    fn content_h() -> i32 {
        (TIPS.len() as i32 + 1) / 2 * (CARD_H + GAP)
    }
}

impl App for Welcome {
    fn title(&self) -> String {
        String::from("Da Windows a justOS")
    }

    fn icon(&self) -> &str {
        "info"
    }

    fn kind(&self) -> &'static str {
        "welcome"
    }

    fn size(&self) -> (i32, i32) {
        (900, 640)
    }

    fn resizable(&self) -> bool {
        true
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, _focused: bool) {
        self.area = area;
        let kit = ui::kit();
        text::draw(c, Font::Title, area.x + PAD, area.y + 16, "Arrivi da Windows?", ui::text());
        text::draw(c, Font::Body, area.x + PAD, area.y + 58, "Ecco dove trovi quello che usavi.", ui::text_dim());
        ui::button(c, Self::ok_rect(area), "Ho capito", true, self.hot);
        let list = Rect::new(area.x, area.y + HEAD_H - 4, area.w, area.h - HEAD_H + 4);
        let saved = c.clip();
        c.set_clip(saved.intersect(&list));
        for (i, (win, here, icon)) in TIPS.iter().enumerate() {
            let r = Self::card(area, i, self.scroll);
            if r.bottom() < list.y || r.y > list.bottom() {
                continue;
            }
            c.fill_round(r, 14, ui::pane());
            c.stroke_round(r, 14, 1, ui::line());
            let ic = Rect::new(r.x + 14, r.y + (r.h - 40) / 2, 40, 40);
            c.fill_round(ic, 11, ui::cell());
            kit.icon_mid(c, icon, 20, ic.x + 20, ic.y + 20, ui::text());
            let tx = ic.right() + 14;
            kit.text_fit(c, Font::Small, tx, r.y + 24, r.right() - tx - 12, win, ui::text_dim());
            kit.text_fit(c, Font::Strong, tx, r.y + 48, r.right() - tx - 12, here, ui::text());
        }
        c.set_clip(saved);
    }

    fn press(&mut self, x: i32, y: i32, _double: bool, area: Rect) -> Action {
        if Self::ok_rect(area).contains(area.x + x, area.y + y) {
            return Action::Close(0);
        }
        Action::None
    }

    fn hover(&mut self, at: Option<(i32, i32)>, area: Rect) -> bool {
        let h = at.is_some_and(|(x, y)| Self::ok_rect(area).contains(area.x + x, area.y + y));
        let changed = h != self.hot;
        self.hot = h;
        changed
    }

    fn scroll(&mut self, lines: i32) -> bool {
        let max = (Self::content_h() - (self.area.h - HEAD_H) + PAD).max(0);
        let old = self.scroll;
        self.scroll = (self.scroll + lines * 40).clamp(0, max);
        old != self.scroll
    }
}
