//! File: the file manager, in just UI. Places on the left as a sidebar's
//! navigation (rows joined in a group, the one open a white pill, its
//! neighbours rounding round it: just UI's corner game), the folder on the
//! right: a header with the back button, the folder's name and how many
//! things it holds, then the items as tiles with Lucide's symbols (pictures
//! as thumbnails). Tabs above it, as a ButtonGroup, when more than one
//! folder is open.

use crate::fs::{self, Path};
use crate::gui::dnd;
use crate::gui::gfx::{Canvas, Rect};
use crate::gui::res;
use crate::gui::text::{self, Font};
use crate::gui::thumbs::{self, Thumb};
use crate::gui::ui;
use crate::gui::wm::{Action, App};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

const SIDEBAR: i32 = 196;
const TILE_W: i32 = 104;
const TILE_H: i32 = 108;
const HEADER: i32 = 66;
/// A place's row in the sidebar, and the step to the next (3 apart).
const PLACE_H: i32 = 36;
const PLACE_STEP: i32 = 39;
/// An item's icon (the icon theme's picture), across.
const ICON: i32 = 64;
/// The tab bar's height, when there are tabs.
const TABS_H: i32 = 38;
/// The box a picture's thumbnail fits in, centred where the icon would be.
const THUMB_W: i32 = 76;
const THUMB_H: i32 = 56;
/// The middle of the icon (and of a thumbnail), from the top of its tile.
const ICON_MID: i32 = 38;

const PLACES: [(&str, &str); 9] = [
    ("Home", "sys:/home"),
    ("Scrivania", "sys:/home/Scrivania"),
    ("Documenti", "sys:/home/Documenti"),
    ("Scaricati", "sys:/home/Scaricati"),
    ("Immagini", "sys:/home/Immagini"),
    ("Musica", "sys:/home/Musica"),
    ("Video", "sys:/home/Video"),
    ("Cestino", "sys:/home/Cestino"),
    ("Sistema", "sys:/"),
];

struct Item {
    name: String,
    dir: bool,
    size: u64,
    modified: u64,
    preview: Preview,
}

/// What a tile shows in place of the type icon.
enum Preview {
    /// Nothing: not a picture, or one without a thumbnail (too large, not
    /// readable).
    None,
    /// A picture whose thumbnail is being made: the type icon meanwhile.
    Wanted,
    Ready(Arc<Canvas>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Do {
    Open,
    Rename,
    ToBin,
    Delete,
    NewFolder,
    EmptyBin,
    OpenTab,
}

/// What a click on a selected item does once the button goes up without a
/// drag (with a drag, the whole selection goes).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Up {
    Nothing,
    /// That item alone stays selected.
    Only,
    /// Ctrl+click: that item leaves the selection.
    Deselect,
}

/// What the pointer is over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hot {
    Place(usize),
    Tab(usize),
    Item(usize),
    Back,
    NewTab,
}

/// Where files carried over the window would land.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A folder in the grid.
    Item(usize),
    /// The folder shown.
    Here,
    Place(usize),
    Tab(usize),
}

pub struct Files {
    trash: bool,
    /// The folder of each tab; the one shown is `dir`.
    tabs: Vec<Path>,
    tab: usize,
    dir: Path,
    items: Vec<Item>,
    /// The items selected, and the one the keyboard is on (the last clicked).
    selection: Vec<usize>,
    selected: Option<usize>,
    /// A press on an item: where (in the content), which, and what the
    /// selection becomes if the button goes up without a drag.
    press_at: Option<(i32, i32, usize, Up)>,
    /// Files dragged out of the window, for the desktop to take.
    out: Option<Vec<String>>,
    /// Where files carried over the window would land now.
    drop_at: Option<Target>,
    scroll: i32,
    /// A menu from the right button: where, and its choices.
    menu: Option<(Rect, Vec<(&'static str, Do)>)>,
    /// An item being renamed, and the name typed so far.
    renaming: Option<(usize, String)>,
    hover_menu: Option<usize>,
    /// What the pointer is over (outside the menu).
    hot: Option<Hot>,
    /// The grid's rectangle at the last drawing.
    grid_at: Rect,
    /// Items whose thumbnail arrived since the last drawing.
    fresh: Vec<usize>,
}

const MENU_ROW: i32 = 36;
/// A place that takes the files carried over it.
const DROP_FILL: u32 = 0x1FFF_FFFF;
const DROP_EDGE: u32 = 0xB3FF_FFFF;

/// The icon of a file or folder.
pub fn icon_for(name: &str, dir: bool) -> &'static str {
    if dir {
        return match name {
            "Documenti" => "folder-documents",
            "Scaricati" => "folder-downloads",
            "Immagini" => "folder-pictures",
            "Musica" => "folder-music",
            "Video" => "folder-videos",
            "home" => "folder-home",
            "Scrivania" => "folder-desktop",
            "Cestino" => "trash",
            _ => "folder",
        };
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" => "file-pdf",
        "jpg" | "jpeg" | "png" | "qoi" | "bmp" | "gif" => "file-image",
        "txt" | "md" | "odt" | "doc" | "docx" | "rtf" => "file-text",
        "zip" | "tar" | "gz" | "xz" | "jdp" | "7z" => "file-archive",
        "as" | "arcs" | "arc" | "py" | "rs" | "c" | "h" | "js" | "sh" | "toml" | "json" | "html" | "css" => "file-code",
        "mp3" | "wav" | "ogg" | "flac" => "file-audio",
        "exe" => "file-exe",
        "app" => "window",
        _ => "file",
    }
}

impl Files {
    pub fn new(path: &str) -> Files {
        let dir = fs::abs(path).unwrap_or_else(|_| Path::root("sys"));
        let mut f = Files {
            trash: false,
            tabs: alloc::vec![dir.clone()],
            tab: 0,
            dir,
            items: Vec::new(),
            selection: Vec::new(),
            selected: None,
            press_at: None,
            out: None,
            drop_at: None,
            scroll: 0,
            menu: None,
            renaming: None,
            hover_menu: None,
            hot: None,
            grid_at: Rect::EMPTY,
            fresh: Vec::new(),
        };
        f.reload();
        f
    }

    /// The bin: a Files window of its own kind.
    pub fn trash() -> Files {
        let mut f = Files::new("sys:/home/Cestino");
        f.trash = true;
        f
    }

    fn reload(&mut self) {
        self.items = fs::list_dir(&self.dir)
            .map(|list| list.into_iter().filter(|(_, st)| !st.hidden).map(|(e, st)| self.item(e.name, &st)).collect())
            .unwrap_or_default();
        self.selection.clear();
        self.selected = None;
        self.scroll = 0;
        self.fresh.clear();
    }

    /// An entry of the folder. A picture shows the thumbnail made before
    /// at once, so listing the folder again does not flash its icon.
    fn item(&self, name: String, st: &fs::Stat) -> Item {
        let dir = st.kind == justfs::Kind::Dir;
        let mut it = Item { name, dir, size: st.size, modified: st.modified, preview: Preview::None };
        if !dir && st.size <= thumbs::MAX_FILE && thumbs::is_picture(&it.name) {
            it.preview = match thumbs::cached(&self.thumb_key(&it, crate::gui::scale())) {
                Some(t) => Preview::Ready(t),
                None => Preview::Wanted,
            };
        }
        it
    }

    /// Which thumbnail an item shows, at `scale` pixels per unit.
    fn thumb_key(&self, it: &Item, scale: i32) -> thumbs::Key {
        thumbs::Key { path: format!("{}", self.dir.join(&it.name)), size: it.size, modified: it.modified, w: THUMB_W, h: THUMB_H, scale }
    }

    /// The items in sight in the grid at the last drawing.
    fn in_sight(&self) -> core::ops::Range<usize> {
        let g = self.grid_at;
        let cols = (g.w / TILE_W).max(1) as usize;
        let first = (self.scroll / TILE_H) as usize * cols;
        let last = ((self.scroll + g.h) / TILE_H + 1) as usize * cols;
        first.min(self.items.len())..last.min(self.items.len())
    }

    /// Item `i`'s tile in the grid.
    fn tile(&self, grid: Rect, cols: i32, i: usize) -> Rect {
        let (col, row) = (i as i32 % cols, i as i32 / cols);
        Rect::new(grid.x + col * TILE_W, grid.y + row * TILE_H - self.scroll, TILE_W, TILE_H)
    }

    /// Only item `i` selected.
    fn select_only(&mut self, i: usize) {
        self.selection.clear();
        self.selection.push(i);
        self.selected = Some(i);
    }

    fn select_none(&mut self) {
        self.selection.clear();
        self.selected = None;
    }

    /// The names of the selected items, in the folder's order.
    fn selected_names(&self) -> Vec<String> {
        self.items.iter().enumerate().filter(|(i, _)| self.selection.contains(i)).map(|(_, it)| it.name.clone()).collect()
    }

    /// The selected items as absolute paths.
    fn selected_paths(&self) -> Vec<String> {
        self.selected_names().iter().map(|n| format!("{}", self.dir.join(n))).collect()
    }

    /// The item under a point of the window (absolute coordinates).
    fn item_at(&self, ax: i32, ay: i32, area: Rect) -> Option<usize> {
        let (grid, cols) = self.grid(area);
        if !grid.contains(ax, ay) {
            return None;
        }
        let col = (ax - grid.x) / TILE_W;
        let row = (ay - grid.y + self.scroll) / TILE_H;
        let i = (row * cols + col) as usize;
        (col < cols && i < self.items.len()).then_some(i)
    }

    fn place_rect(i: usize, area: Rect) -> Rect {
        Rect::new(area.x + 12, area.y + 44 + i as i32 * PLACE_STEP, SIDEBAR - 26, PLACE_H)
    }

    /// The back button, in the folder's header.
    fn back_btn(&self, area: Rect) -> Rect {
        let c = self.content(area);
        Rect::new(c.x + 16, c.y + 15, 36, 36)
    }

    /// What is under a point of the window (absolute coordinates).
    fn hot_at(&self, ax: i32, ay: i32, area: Rect) -> Option<Hot> {
        if let Some(i) = (0..PLACES.len()).find(|&i| Self::place_rect(i, area).contains(ax, ay)) {
            return Some(Hot::Place(i));
        }
        if self.tabs.len() > 1 {
            let (rects, plus) = self.tab_rects(area);
            if let Some(i) = rects.iter().position(|r| r.contains(ax, ay)) {
                return Some(Hot::Tab(i));
            }
            if plus.contains(ax, ay) {
                return Some(Hot::NewTab);
            }
        }
        if self.back_btn(area).contains(ax, ay) {
            return Some(Hot::Back);
        }
        if !self.trash && self.new_tab_btn(area).contains(ax, ay) {
            return Some(Hot::NewTab);
        }
        self.item_at(ax, ay, area).map(Hot::Item)
    }

    /// Where files carried to a point of the window would land.
    fn target_at(&self, ax: i32, ay: i32, area: Rect, paths: &[String]) -> Option<Target> {
        if self.trash {
            return (self.content(area).contains(ax, ay) || area.contains(ax, ay)).then_some(Target::Here);
        }
        if let Some(i) = (0..PLACES.len()).find(|&i| Self::place_rect(i, area).contains(ax, ay)) {
            return Some(Target::Place(i));
        }
        if self.tabs.len() > 1 {
            let (rects, _) = self.tab_rects(area);
            if let Some(i) = rects.iter().position(|r| r.contains(ax, ay)) {
                return (i != self.tab).then_some(Target::Tab(i));
            }
        }
        if let Some(i) = self.item_at(ax, ay, area) {
            let it = &self.items[i];
            let path = format!("{}", self.dir.join(&it.name));
            if it.dir && !paths.contains(&path) {
                return Some(Target::Item(i));
            }
        }
        if !self.content(area).contains(ax, ay) {
            return None;
        }
        // Here: unless everything comes from here (moving it would do nothing).
        let here = format!("{}", self.dir);
        let from_here = paths.iter().all(|p| fs::abs(p).is_ok_and(|p| format!("{}", p.parent()) == here));
        (!from_here || dnd_copy_held()).then_some(Target::Here)
    }

    /// The folder a target stands for.
    fn target_dir(&self, t: Target) -> Option<Path> {
        match t {
            Target::Item(i) => self.items.get(i).map(|it| self.dir.join(&it.name)),
            Target::Here => Some(self.dir.clone()),
            Target::Place(i) => {
                let p = fs::abs(PLACES.get(i)?.1).ok()?;
                if !fs::exists(&p) {
                    let _ = fs::make_dir(&p);
                }
                Some(p)
            }
            Target::Tab(i) => self.tabs.get(i).cloned(),
        }
    }

    fn do_action(&mut self, act: Do) -> Action {
        let selected = self.selected.and_then(|i| self.items.get(i).map(|it| (i, it.name.clone())));
        match act {
            Do::Open => {
                if let Some((i, _)) = selected {
                    return self.open_item(i);
                }
            }
            Do::Rename => {
                if let Some((i, name)) = selected {
                    self.renaming = Some((i, name));
                }
            }
            Do::ToBin => {
                let paths = self.selected_paths();
                if !paths.is_empty() {
                    let r = dnd::to_bin(&paths);
                    self.reload();
                    if let Err(e) = r {
                        return Action::Notify(String::from("Cestino"), format!("Non si può spostare nel Cestino: {e}"), "trash");
                    }
                }
            }
            Do::Delete => {
                let names = self.selected_names();
                for name in names {
                    if let Err(e) = fs::remove_all(&self.dir.join(&name)) {
                        self.reload();
                        return Action::Notify(name, format!("Non si può eliminare: {e}"), "trash");
                    }
                }
                self.reload();
            }
            Do::NewFolder => {
                let mut name = String::from("Nuova cartella");
                let mut n = 2;
                while fs::exists(&self.dir.join(&name)) {
                    name = format!("Nuova cartella {n}");
                    n += 1;
                }
                if let Err(e) = fs::make_dir(&self.dir.join(&name)) {
                    return Action::Notify(String::from("Nuova cartella"), format!("Non si può creare: {e}"), "folder");
                }
                self.reload();
                if let Some(i) = self.items.iter().position(|it| it.name == name) {
                    self.select_only(i);
                    self.renaming = Some((i, name));
                }
            }
            Do::EmptyBin => {
                for it in &self.items {
                    let p = self.dir.join(&it.name);
                    let _ = if it.dir { fs::remove_all(&p) } else { fs::remove(&p) };
                }
                self.reload();
            }
            Do::OpenTab => {
                if let Some((_, name)) = selected {
                    self.new_tab(self.dir.join(&name));
                }
            }
        }
        Action::Redraw
    }

    /// Opens `path` in a new tab after the others, and shows it.
    fn new_tab(&mut self, path: Path) {
        if !fs::is_dir(&path) {
            return;
        }
        self.renaming = None;
        self.tabs.push(path.clone());
        self.tab = self.tabs.len() - 1;
        self.dir = path;
        self.reload();
    }

    fn switch_tab(&mut self, i: usize) {
        if i == self.tab || i >= self.tabs.len() {
            return;
        }
        self.renaming = None;
        self.tab = i;
        self.dir = self.tabs[i].clone();
        self.reload();
    }

    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        if i < self.tab {
            self.tab -= 1;
        } else if i == self.tab {
            self.tab = i.min(self.tabs.len() - 1);
            self.dir = self.tabs[self.tab].clone();
            self.renaming = None;
            self.reload();
        }
    }

    fn tabs_h(&self) -> i32 {
        if self.tabs.len() > 1 {
            TABS_H
        } else {
            0
        }
    }

    /// The tabs, and the button that adds one, above the folder.
    fn tab_rects(&self, area: Rect) -> (Vec<Rect>, Rect) {
        let bar = Rect::new(area.x + SIDEBAR + 18, area.y + 8, area.w - SIDEBAR - 30, TABS_H - 8);
        let plus = Rect::new(bar.right() - bar.h, bar.y, bar.h, bar.h);
        let n = self.tabs.len() as i32;
        let w = ((bar.w - bar.h - 8 - (n - 1) * 3) / n.max(1)).min(200);
        let rects = (0..n).map(|i| Rect::new(bar.x + i * (w + 3), bar.y, w, bar.h)).collect();
        (rects, plus)
    }

    /// The button that opens a new tab, in the folder's header.
    fn new_tab_btn(&self, area: Rect) -> Rect {
        let c = self.content(area);
        Rect::new(c.right() - 16 - 36, c.y + 15, 36, 36)
    }

    fn finish_rename(&mut self) {
        let Some((i, name)) = self.renaming.take() else { return };
        let name = String::from(name.trim());
        let Some(old) = self.items.get(i).map(|it| it.name.clone()) else { return };
        if name.is_empty() || name == old || name.contains('/') || name.contains(':') {
            return;
        }
        if fs::rename(&self.dir.join(&old), &self.dir.join(&name)).is_ok() {
            self.reload();
            if let Some(i) = self.items.iter().position(|it| it.name == name) {
                self.select_only(i);
            }
        }
    }

    fn menu_rect(x: i32, y: i32, n: usize, area: Rect) -> Rect {
        let (w, h) = (220, n as i32 * MENU_ROW + 12);
        Rect::new(x.min(area.right() - w - 6), y.min(area.bottom() - h - 6), w, h)
    }

    fn go(&mut self, path: Path) {
        if fs::is_dir(&path) {
            self.tabs[self.tab] = path.clone();
            self.dir = path;
            self.reload();
        }
    }

    /// The folder's part of the window, under the tabs.
    fn content(&self, area: Rect) -> Rect {
        let t = self.tabs_h();
        Rect::new(area.x + SIDEBAR + 6, area.y + t, area.w - SIDEBAR - 6, area.h - t)
    }

    fn grid(&self, area: Rect) -> (Rect, i32) {
        let c = self.content(area);
        let g = Rect::new(c.x + 12, c.y + HEADER, c.w - 24, c.h - HEADER - 10);
        let cols = (g.w / TILE_W).max(1);
        (g, cols)
    }

    fn open_item(&mut self, i: usize) -> Action {
        let item = &self.items[i];
        let path = self.dir.join(&item.name);
        // A macOS app is a folder too: opening it says it cannot run.
        if item.dir && !super::mac_bundle(&format!("{path}")) {
            self.go(path);
            return Action::Redraw;
        }
        Action::OpenFile(format!("{path}"))
    }

    fn title_of(&self) -> String {
        Self::name_of(&self.dir)
    }

    /// A folder's name as shown: the place's name for the places.
    fn name_of(dir: &Path) -> String {
        match PLACES.iter().find(|(_, p)| fs::abs(p).is_ok_and(|q| q == *dir)) {
            Some((n, _)) => String::from(*n),
            None => {
                let n = dir.name();
                if n.is_empty() {
                    format!("{}:", dir.volume)
                } else {
                    String::from(n)
                }
            }
        }
    }
}

/// Lucide's symbol for a place in the sidebar, by its name.
fn place_symbol(name: &str) -> &'static str {
    match name {
        "Home" => "house",
        "Scrivania" => "monitor",
        "Documenti" => "folder-open",
        "Scaricati" => "folder-down",
        "Immagini" => "image",
        "Musica" => "music",
        "Video" => "film",
        "Cestino" => "trash-2",
        "Sistema" => "hard-drive",
        "Progetti" => "folder-code",
        _ => "folder",
    }
}

/// A picture's thumbnail in its tile `t`, where the icon would be: a
/// rounded tile with a faint pane under it (for pictures with transparent
/// parts), a small shadow and a thin line around, as the soft-pixel tiles.
fn draw_thumb(c: &mut Canvas, th: &Canvas, t: Rect) {
    let r = Rect::new(t.x + (TILE_W - th.w) / 2, t.y + ICON_MID - th.h / 2, th.w, th.h);
    let rad = 10.min(r.w / 4).min(r.h / 4);
    c.shadow(r, rad, 6, ui::shadow_strength(70));
    c.fill_round(r, rad, ui::pane());
    c.blit_round_from(th, 0, 0, r, rad, 0);
    c.stroke_round(r, rad, 1, ui::line());
}

/// Is Ctrl or Alt (without Shift) held, so that a drop copies?
fn dnd_copy_held() -> bool {
    let (ctrl, alt, shift) = crate::dev::input::mods();
    (ctrl || alt) && !shift
}

/// The button that closes a tab, at its right end.
fn tab_close(tab: Rect) -> Rect {
    Rect::new(tab.right() - 28, tab.y + (tab.h - 20) / 2, 20, 20)
}

impl App for Files {
    fn title(&self) -> String {
        self.title_of()
    }

    fn icon(&self) -> &str {
        if self.trash {
            "trash"
        } else {
            "files"
        }
    }

    fn kind(&self) -> &'static str {
        if self.trash {
            "trash"
        } else {
            "files"
        }
    }

    fn resizable(&self) -> bool {
        true
    }

    fn sidebar(&self) -> i32 {
        SIDEBAR - 2
    }

    fn size(&self) -> (i32, i32) {
        (SIDEBAR + 18 + 24 + TILE_W * 4 + 8, 440)
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, _focused: bool) {
        let k = ui::kit();
        // Places: the sidebar's navigation, in a group.
        let open = PLACES.iter().position(|(_, path)| fs::abs(path).is_ok_and(|p| p == self.dir));
        k.caps(c, Font::Caps, area.x + 26, area.y + 18, "Risorse", 2, ui::text_faint());
        for (i, (name, _)) in PLACES.iter().enumerate() {
            let r = Self::place_rect(i, area);
            let radii = justkit::group_corners(i, PLACES.len(), open, 20, 6, false);
            k.segment(c, r, radii, name, ui::symbol(place_symbol(name)), open == Some(i), self.hot == Some(Hot::Place(i)), false, false);
            if self.drop_at == Some(Target::Place(i)) {
                c.fill_round(r, PLACE_H / 2, DROP_FILL);
                c.stroke_round(r, PLACE_H / 2, 2, DROP_EDGE);
            }
        }
        // The tabs: a ButtonGroup, the one shown a pill.
        if self.tabs.len() > 1 {
            let (rects, plus) = self.tab_rects(area);
            let n = rects.len();
            for (i, r) in rects.iter().enumerate() {
                let on = i == self.tab;
                let radii = justkit::group_corners(i, n, Some(self.tab), 20, 6, true);
                let name = Self::name_of(&self.tabs[i]);
                let hot = self.hot == Some(Hot::Tab(i));
                k.segment(c, *r, radii, "", None, on, hot, false, true);
                let ink = if on { ui::text() } else { ui::text_dim() };
                let mid = r.y + r.h / 2;
                k.icon(c, place_symbol(&name), 16, r.x + 14, mid - 8, ink);
                k.text_fit(c, if on { Font::Strong } else { Font::Body }, r.x + 38, mid, r.w - 72, &name, ink);
                let x = tab_close(*r);
                k.icon_mid(c, "x", 14, x.x + x.w / 2, x.y + x.h / 2, ui::text_dim());
                if self.drop_at == Some(Target::Tab(i)) {
                    c.fill_round(*r, r.h / 2, DROP_FILL);
                    c.stroke_round(*r, r.h / 2, 2, DROP_EDGE);
                }
            }
            ui::icon_button(c, plus, "plus", self.hot == Some(Hot::NewTab));
        }
        // The folder's header: back, its name, how many things it holds.
        let content = self.content(area);
        let back = self.back_btn(area);
        ui::icon_button(c, back, "chevron-left", self.hot == Some(Hot::Back));
        let nt = self.new_tab_btn(area);
        let count = match self.items.len() {
            1 => String::from("1 elemento"),
            n => format!("{n} elementi"),
        };
        let (tw, th) = k.tag_size(&count, false);
        let tag_x = if self.trash { content.right() - 16 - tw } else { nt.x - 10 - tw };
        let title_x = back.right() + 14;
        let mid = back.y + back.h / 2;
        k.text_fit(c, Font::Strong20, title_x, mid, tag_x - title_x - 12, &self.title_of(), ui::text());
        k.tag(c, tag_x, mid - th / 2, &count, None, "");
        if !self.trash {
            ui::icon_button(c, nt, "plus", self.hot == Some(Hot::NewTab) && self.tabs.len() <= 1);
        }
        // The items.
        let (grid, cols) = self.grid(area);
        let saved = c.clip();
        c.set_clip(saved.intersect(&grid));
        if self.items.is_empty() {
            let (body, title) = if self.trash { ("Ciò che elimini resta qui finché non svuoti il cestino.", "Il cestino è vuoto") } else { ("Trascina qui i file da copiare.", "La cartella è vuota") };
            let w = grid.w.min(420);
            let h = k.empty_height(w, true, title, Some(body));
            let r = Rect::new(grid.x + (grid.w - w) / 2, grid.y + 12, w, h);
            k.empty(c, r, ui::symbol(if self.trash { "trash-2" } else { "folder-open" }), title, Some(body));
        }
        for (i, item) in self.items.iter().enumerate() {
            let t = self.tile(grid, cols, i);
            if t.bottom() < grid.y || t.y > grid.bottom() {
                continue;
            }
            let card = t.grow(-3);
            let selected = self.selection.contains(&i);
            if selected {
                c.fill_round(card, 18, ui::sel());
                c.sheen_round(card, 18, 1, 0x33FF_FFFF);
            } else if self.hot == Some(Hot::Item(i)) {
                c.fill_round(card, 18, ui::hover());
            }
            if self.drop_at == Some(Target::Item(i)) {
                c.fill_round(card, 18, DROP_FILL);
                c.stroke_round(card, 18, 2, DROP_EDGE);
            }
            match &item.preview {
                // A thumbnail made for another scale waits for the next tick
                // to be made again; the symbol meanwhile.
                Preview::Ready(th) if th.scale() == c.scale() => draw_thumb(c, th, t),
                // The icon theme's picture of the folder or the file.
                _ => res::draw_icon(c, icon_for(&item.name, item.dir), ICON, t.x + (TILE_W - ICON) / 2, t.y + ICON_MID - ICON / 2),
            }
            match &self.renaming {
                Some((k2, name)) if *k2 == i => {
                    let w = (text::width(Font::Small, name) + 16).clamp(48, TILE_W + 20);
                    let f = Rect::new(t.x + TILE_W / 2 - w / 2, t.y + 74, w, 24);
                    c.fill_round(f, 8, ui::FIELD);
                    c.stroke_round(f, 8, 1, 0x66FF_FFFF);
                    let tw = text::draw(c, Font::Small, f.x + 8, f.y + 3, &text::fit(Font::Small, name, f.w - 14), ui::text());
                    c.fill(Rect::new(f.x + 9 + tw, f.y + 5, 1, 14), ui::ACCENT);
                }
                _ => {
                    let label = text::fit(Font::Small, &item.name, TILE_W - 12);
                    let ink = if selected { ui::text() } else { 0xFFDD_DDDD };
                    text::draw_centered(c, Font::Small, t.x + TILE_W / 2, t.y + 76, &label, ink);
                }
            }
        }
        c.set_clip(saved);
        if self.drop_at == Some(Target::Here) {
            // The whole folder takes them.
            c.stroke_round(content.grow(-4), 16, 2, DROP_EDGE);
        }
        self.grid_at = grid;
        if let Some((r, items)) = &self.menu {
            // just UI's popup: glass with rows that light up.
            ui::drop_shadow(c, *r, 18, 18, 110);
            ui::panel(c, *r, 18);
            for (n, (label, act)) in items.iter().enumerate() {
                let row = Rect::new(r.x + 6, r.y + 6 + n as i32 * MENU_ROW, r.w - 12, MENU_ROW - 2);
                let danger = matches!(act, Do::Delete | Do::EmptyBin);
                if self.hover_menu == Some(n) {
                    c.fill_round(row, 12, if danger { ui::DANGER_FILL | 0x2000_0000 } else { ui::sel() });
                }
                let ink = if danger { ui::DANGER_TEXT } else { ui::text() };
                let icon = match act {
                    Do::Open => "external-link",
                    Do::Rename => "pencil",
                    Do::ToBin => "trash-2",
                    Do::Delete => "trash-2",
                    Do::NewFolder => "folder-plus",
                    Do::EmptyBin => "trash-2",
                    Do::OpenTab => "panels-top-left",
                };
                let mid = row.y + row.h / 2;
                k.icon(c, icon, 16, row.x + 12, mid - 8, if danger { ui::DANGER_TEXT } else { ui::text_dim() });
                k.text_mid(c, Font::Body, row.x + 38, mid, label, ink);
            }
        }
    }

    fn menu(&mut self, x: i32, y: i32, area: Rect) -> Action {
        self.finish_rename();
        let (ax, ay) = (area.x + x, area.y + y);
        let (grid, _) = self.grid(area);
        if !grid.contains(ax, ay) {
            return Action::None;
        }
        let items: Vec<(&'static str, Do)> = if let Some(i) = self.item_at(ax, ay, area) {
            if !self.selection.contains(&i) {
                self.select_only(i);
            }
            self.selected = Some(i);
            if self.selection.len() > 1 {
                if self.trash {
                    alloc::vec![("Elimina definitivamente", Do::Delete)]
                } else {
                    alloc::vec![("Sposta nel Cestino", Do::ToBin)]
                }
            } else if self.trash {
                alloc::vec![("Elimina definitivamente", Do::Delete)]
            } else if self.items[i].dir {
                alloc::vec![("Apri", Do::Open), ("Apri in una nuova scheda", Do::OpenTab), ("Rinomina", Do::Rename), ("Sposta nel Cestino", Do::ToBin)]
            } else {
                alloc::vec![("Apri", Do::Open), ("Rinomina", Do::Rename), ("Sposta nel Cestino", Do::ToBin)]
            }
        } else if self.trash {
            if self.items.is_empty() {
                return Action::Redraw;
            }
            alloc::vec![("Svuota il Cestino", Do::EmptyBin)]
        } else {
            self.select_none();
            alloc::vec![("Nuova cartella", Do::NewFolder)]
        };
        self.menu = Some((Self::menu_rect(ax, ay, items.len(), area), items));
        self.hover_menu = None;
        Action::Redraw
    }

    fn hover(&mut self, at: Option<(i32, i32)>, area: Rect) -> bool {
        let Some((r, items)) = &self.menu else {
            let hot = at.and_then(|(x, y)| self.hot_at(area.x + x, area.y + y, area));
            let changed = hot != self.hot;
            self.hot = hot;
            return changed;
        };
        let h = at.and_then(|(x, y)| {
            let (ax, ay) = (area.x + x, area.y + y);
            (r.contains(ax, ay)).then(|| ((ay - r.y - 5) / MENU_ROW) as usize).filter(|&k| k < items.len())
        });
        let changed = h != self.hover_menu;
        self.hover_menu = h;
        changed
    }

    fn press(&mut self, x: i32, y: i32, double: bool, area: Rect) -> Action {
        let (ax, ay) = (area.x + x, area.y + y);
        if let Some((r, items)) = self.menu.take() {
            if r.contains(ax, ay) {
                let k = ((ay - r.y - 5) / MENU_ROW) as usize;
                if let Some(&(_, act)) = items.get(k) {
                    return self.do_action(act);
                }
            }
            return Action::Redraw;
        }
        self.finish_rename();
        if self.tabs.len() > 1 {
            let (rects, plus) = self.tab_rects(area);
            if let Some(i) = rects.iter().position(|r| tab_close(*r).grow(3).contains(ax, ay)) {
                self.close_tab(i);
                return Action::Redraw;
            }
            if let Some(i) = rects.iter().position(|r| r.contains(ax, ay)) {
                self.switch_tab(i);
                return Action::Redraw;
            }
            if plus.contains(ax, ay) {
                self.new_tab(self.dir.clone());
                return Action::Redraw;
            }
        }
        if !self.trash && self.new_tab_btn(area).contains(ax, ay) {
            self.new_tab(self.dir.clone());
            return Action::Redraw;
        }
        for (i, (_, path)) in PLACES.iter().enumerate() {
            if Self::place_rect(i, area).contains(ax, ay) {
                if let Ok(p) = fs::abs(path) {
                    if !fs::exists(&p) {
                        let _ = fs::make_dir(&p);
                    }
                    self.go(p);
                }
                return Action::Redraw;
            }
        }
        if self.back_btn(area).contains(ax, ay) {
            let parent = Path::parse("..", &self.dir).unwrap_or_else(|_| self.dir.clone());
            self.go(parent);
            return Action::Redraw;
        }
        let (grid, _) = self.grid(area);
        if grid.contains(ax, ay) {
            let (ctrl, _, shift) = crate::dev::input::mods();
            match self.item_at(ax, ay, area) {
                Some(i) if double => {
                    self.select_only(i);
                    return self.open_item(i);
                }
                // Ctrl: one more, or (without a drag: Ctrl also copies what
                // is dragged) one less.
                Some(i) if ctrl => {
                    let had = self.selection.contains(&i);
                    if !had {
                        self.selection.push(i);
                    }
                    self.selected = Some(i);
                    self.press_at = Some((x, y, i, if had { Up::Deselect } else { Up::Nothing }));
                }
                // Shift: all from the last one clicked.
                Some(i) if shift && self.selected.is_some() => {
                    let from = self.selected.unwrap_or(i);
                    self.selection = (from.min(i)..=from.max(i)).collect();
                    self.press_at = Some((x, y, i, Up::Nothing));
                }
                Some(i) => {
                    // A press on a selection keeps it (to drag it all);
                    // without a drag it ends up the only one selected.
                    let keep = self.selection.contains(&i);
                    if !keep {
                        self.select_only(i);
                    }
                    self.selected = Some(i);
                    self.press_at = Some((x, y, i, if keep && self.selection.len() > 1 { Up::Only } else { Up::Nothing }));
                }
                None if ctrl || shift => {}
                None => self.select_none(),
            }
            return Action::Redraw;
        }
        Action::None
    }

    fn drag(&mut self, x: i32, y: i32, _area: Rect) -> bool {
        let Some((px, py, _, _)) = self.press_at else { return false };
        if (x - px).abs() > 6 || (y - py).abs() > 6 {
            self.press_at = None;
            let paths = self.selected_paths();
            if !paths.is_empty() {
                self.out = Some(paths);
            }
        }
        false
    }

    fn release(&mut self, _area: Rect) -> Action {
        match self.press_at.take() {
            Some((_, _, i, Up::Only)) => {
                self.select_only(i);
                Action::Redraw
            }
            Some((_, _, i, Up::Deselect)) => {
                self.selection.retain(|&k| k != i);
                self.selected = self.selection.last().copied();
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    fn drag_files(&mut self) -> Option<Vec<String>> {
        self.out.take()
    }

    fn drop_over(&mut self, at: Option<(i32, i32)>, paths: &[String], area: Rect) -> bool {
        let t = at.and_then(|(x, y)| self.target_at(area.x + x, area.y + y, area, paths));
        let changed = t != self.drop_at;
        self.drop_at = t;
        changed
    }

    fn drop_files(&mut self, paths: &[String], x: i32, y: i32, area: Rect) -> Option<Action> {
        self.drop_at = None;
        let t = self.target_at(area.x + x, area.y + y, area, paths)?;
        let dir = self.target_dir(t)?;
        let r = if self.trash { dnd::to_bin(paths) } else { dnd::transfer(paths, &dir, dnd::copying(paths, &dir)) };
        Some(match r {
            Ok(_) => Action::Redraw,
            Err(e) => Action::Notify(String::from("File"), e, "files"),
        })
    }

    /// Lists the folder again, keeping what was selected and the scroll; a
    /// folder that went away gives way to the nearest one still there.
    fn refresh(&mut self) {
        while !fs::is_dir(&self.dir) && self.dir.inner != "/" {
            self.dir = self.dir.parent();
            self.tabs[self.tab] = self.dir.clone();
        }
        let names = self.selected_names();
        let scroll = self.scroll;
        self.reload();
        self.scroll = scroll;
        self.selection = self.items.iter().enumerate().filter(|(_, it)| names.contains(&it.name)).map(|(i, _)| i).collect();
        self.selected = self.selection.last().copied();
        self.renaming = None;
    }

    /// Asks for the thumbnails of the pictures in sight and takes those
    /// that are ready. The decoding happens in the thumbnails' own thread
    /// (see [`thumbs`]), never here or while drawing.
    fn tick(&mut self) -> bool {
        let k = crate::gui::scale();
        // From the last one up: the last asked for is made first, so the
        // grid fills from the top.
        for i in self.in_sight().rev() {
            let it = &self.items[i];
            match &it.preview {
                Preview::Ready(th) if th.scale() == k => continue,
                Preview::None => continue,
                _ => {}
            }
            let preview = match thumbs::get(&self.thumb_key(it, k)) {
                Thumb::Waiting => Preview::Wanted,
                Thumb::Never => Preview::None,
                Thumb::Ready(th) => {
                    self.fresh.push(i);
                    Preview::Ready(th)
                }
            };
            self.items[i].preview = preview;
        }
        !self.fresh.is_empty()
    }

    /// Only the tiles that got their thumbnail.
    fn changed(&mut self, area: Rect) -> Option<Rect> {
        let (grid, cols) = self.grid(area);
        let fresh = core::mem::take(&mut self.fresh);
        let r = fresh.into_iter().map(|i| self.tile(grid, cols, i)).reduce(|a, b| a.union(&b))?;
        Some(r.intersect(&grid))
    }

    fn key(&mut self, ev: crate::dev::input::KeyEvent) -> Action {
        use crate::dev::input::Key;
        if let Some((_, name)) = &mut self.renaming {
            match ev.key {
                Key::Enter => self.finish_rename(),
                Key::Escape => self.renaming = None,
                _ => {
                    crate::gui::ui::edit_text(name, &ev, 60);
                }
            }
            return Action::Redraw;
        }
        if self.menu.take().is_some() && ev.key == Key::Escape {
            return Action::Redraw;
        }
        let n = self.items.len();
        // Tabs: Ctrl+T opens one on this folder, Ctrl+W closes it, Ctrl+Tab
        // (with Shift backwards) goes to the next.
        if ev.ctrl && matches!(ev.key, Key::Char('a' | 'A')) {
            self.selection = (0..n).collect();
            self.selected = n.checked_sub(1);
            return Action::Redraw;
        }
        if ev.ctrl && !self.trash {
            match ev.key {
                Key::Char('t' | 'T') => self.new_tab(self.dir.clone()),
                Key::Char('w' | 'W') => self.close_tab(self.tab),
                Key::Tab if ev.shift => self.switch_tab((self.tab + self.tabs.len() - 1) % self.tabs.len()),
                Key::Tab => self.switch_tab((self.tab + 1) % self.tabs.len()),
                _ => return Action::None,
            }
            return Action::Redraw;
        }
        match ev.key {
            Key::Delete => self.do_action(if self.trash { Do::Delete } else { Do::ToBin }),
            Key::F(2) => self.do_action(Do::Rename),
            Key::Enter => match self.selected {
                Some(i) => self.open_item(i),
                None => Action::None,
            },
            Key::Backspace => {
                let parent = Path::parse("..", &self.dir).unwrap_or_else(|_| self.dir.clone());
                self.go(parent);
                Action::Redraw
            }
            Key::Right | Key::Down if n > 0 => {
                self.select_only(self.selected.map_or(0, |i| (i + 1).min(n - 1)));
                Action::Redraw
            }
            Key::Left | Key::Up if n > 0 => {
                self.select_only(self.selected.map_or(0, |i| i.saturating_sub(1)));
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    fn scroll(&mut self, lines: i32) -> bool {
        let rows = (self.items.len() as i32 + 3) / 4;
        let max = (rows * TILE_H - 300).max(0);
        let old = self.scroll;
        self.scroll = (self.scroll + lines * 40).clamp(0, max);
        old != self.scroll
    }
}
