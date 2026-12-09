//! The launchpad's grid: columns and rows for the screen, pages, and the
//! search that ignores case and accents.

use alloc::string::String;

/// Width of an icon cell's row, and the gap between rows.
pub const ROW_H: i32 = 118;
pub const ROW_GAP: i32 = 28;
pub const ICON: i32 = 78;
/// The page dots under the grid.
pub const DOTS_GAP: i32 = 22;
pub const DOT: i32 = 8;
/// The grid sits higher than the middle by this (the bar is under it).
pub const BOTTOM_PAD: i32 = 96;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub cols: usize,
    pub rows: usize,
    /// The grid's width and top-left corner, and one page's height.
    pub w: i32,
    pub x: i32,
    pub y: i32,
    pub page_h: i32,
}

impl Layout {
    pub fn per_page(&self) -> usize {
        self.cols * self.rows
    }

    /// How many pages `n` apps fill (at least one).
    pub fn pages(&self, n: usize) -> usize {
        n.div_ceil(self.per_page()).max(1)
    }

    /// The cell of the `i`th app on its page: x, y, width.
    pub fn cell(&self, i: usize) -> (i32, i32, i32) {
        let i = i % self.per_page();
        let cw = self.w / self.cols as i32;
        let (c, r) = ((i % self.cols) as i32, (i / self.cols) as i32);
        (self.x + c * cw, self.y + r * (ROW_H + ROW_GAP), cw)
    }

    /// Where the page dots go (their row's top).
    pub fn dots_y(&self) -> i32 {
        self.y + self.page_h + DOTS_GAP
    }
}

/// The grid for a screen of `sw` x `sh`.
pub fn layout(sw: i32, sh: i32) -> Layout {
    let w = 1080.min(sw * 92 / 100);
    let cols = if w > 980 {
        7
    } else if w > 800 {
        6
    } else if w > 620 {
        5
    } else {
        4
    };
    let rows = if sh > 840 { 4 } else { 3 };
    let page_h = rows as i32 * ROW_H + (rows as i32 - 1) * ROW_GAP;
    let block = page_h + DOTS_GAP + DOT;
    let y = ((sh - BOTTOM_PAD - block) / 2).max(16);
    Layout { cols, rows, w, x: (sw - w) / 2, y, page_h }
}

/// The app library: when nothing is typed the launchpad shows folders,
/// one per kind of app, as wide cards of glass. A card holds four big icons
/// in a row; with more apps the last place is a cluster of four small ones
/// that opens the folder.
pub const LIB_ICON: i32 = 56;
pub const LIB_GAP: i32 = 12;
pub const LIB_PAD: i32 = 14;
pub const LIB_CARD_W: i32 = 4 * LIB_ICON + 3 * LIB_GAP + 2 * LIB_PAD;
pub const LIB_CARD_H: i32 = LIB_ICON + 2 * LIB_PAD;
/// The card's corner: the icons' own (215 of 824) and the padding, so that
/// the two are concentric.
pub const LIB_CARD_R: i32 = LIB_ICON * 215 / 824 + LIB_PAD;
/// The folder's name under its card.
pub const LIB_TITLE_H: i32 = 26;
pub const LIB_COL_GAP: i32 = 24;
pub const LIB_ROW_GAP: i32 = 16;
/// The cluster: four icons in the last big place.
pub const LIB_MINI_GAP: i32 = 6;
pub const LIB_MINI: i32 = (LIB_ICON - LIB_MINI_GAP) / 2;

/// The folders in the order they come; any other after them, "Altre" last.
pub const GROUPS: [&str; 13] = [
    "Suggerite",
    "Sistema",
    "Produttività",
    "Multimedia",
    "Creatività",
    "Internet",
    "Ufficio",
    "Just Apps",
    "Giochi",
    "Strumenti",
    "Sviluppatori",
    "Windows",
    "Android",
];

/// Where a folder goes among the others.
pub fn group_rank(name: &str) -> usize {
    match GROUPS.iter().position(|g| *g == name) {
        Some(i) => i,
        None if name == "Altre" => usize::MAX,
        None => GROUPS.len(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Library {
    pub cols: usize,
    pub rows: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub page_h: i32,
}

impl Library {
    pub fn per_page(&self) -> usize {
        self.cols * self.rows
    }

    pub fn pages(&self, n: usize) -> usize {
        n.div_ceil(self.per_page()).max(1)
    }

    /// The `i`th folder's card on its page: x, y (its name goes under it).
    pub fn card(&self, i: usize) -> (i32, i32) {
        let i = i % self.per_page();
        let (c, r) = ((i % self.cols) as i32, (i / self.cols) as i32);
        (self.x + c * (LIB_CARD_W + LIB_COL_GAP), self.y + r * (LIB_CARD_H + LIB_TITLE_H + LIB_ROW_GAP))
    }

    pub fn dots_y(&self) -> i32 {
        self.y + self.page_h + DOTS_GAP
    }
}

/// The folders' grid for a screen of `sw` x `sh`.
pub fn library(sw: i32, sh: i32) -> Library {
    let room = 1280.min(sw * 92 / 100);
    let cols = ((room + LIB_COL_GAP) / (LIB_CARD_W + LIB_COL_GAP)).clamp(1, 4) as usize;
    let row_h = LIB_CARD_H + LIB_TITLE_H;
    let tall = sh - BOTTOM_PAD - 80 - DOTS_GAP - DOT;
    let rows = ((tall + LIB_ROW_GAP) / (row_h + LIB_ROW_GAP)).clamp(1, 4) as usize;
    let w = cols as i32 * LIB_CARD_W + (cols as i32 - 1) * LIB_COL_GAP;
    let page_h = rows as i32 * row_h + (rows as i32 - 1) * LIB_ROW_GAP;
    let y = ((sh - BOTTOM_PAD - page_h - DOTS_GAP - DOT) / 2).max(16);
    Library { cols, rows, x: (sw - w) / 2, y, w, page_h }
}

/// A card with `n` apps: how many big icons, and whether the last place
/// is the cluster (more than four apps).
pub fn card_slots(n: usize) -> (usize, bool) {
    if n > 4 {
        (3, true)
    } else {
        (n, false)
    }
}

/// An open folder: a panel of glass in the middle with the folder's name
/// and all its apps, icons with their names under them.
pub const FOLDER_ICON: i32 = 64;
pub const FOLDER_CELL_W: i32 = 112;
pub const FOLDER_CELL_H: i32 = 104;
pub const FOLDER_PAD: i32 = 24;
pub const FOLDER_HEAD: i32 = 62;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Folder {
    pub cols: usize,
    /// The rows shown at a time (the wheel scrolls the rest).
    pub rows: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Folder {
    /// The `j`th cell shown: x, y.
    pub fn cell(&self, j: usize) -> (i32, i32) {
        let (c, r) = ((j % self.cols) as i32, (j / self.cols) as i32);
        (self.x + FOLDER_PAD + c * FOLDER_CELL_W, self.y + FOLDER_HEAD + r * FOLDER_CELL_H)
    }
}

/// The open folder with `n` apps on a screen of `sw` x `sh`.
pub fn folder(sw: i32, sh: i32, n: usize) -> Folder {
    let max_cols = (((sw * 86 / 100) - 2 * FOLDER_PAD) / FOLDER_CELL_W).clamp(2, 6) as usize;
    let cols = n.clamp(3, max_cols);
    let max_rows = ((sh - BOTTOM_PAD - 120 - FOLDER_HEAD - FOLDER_PAD) / FOLDER_CELL_H).clamp(1, 4) as usize;
    let rows = n.div_ceil(cols).clamp(1, max_rows);
    let w = cols as i32 * FOLDER_CELL_W + 2 * FOLDER_PAD;
    let h = FOLDER_HEAD + rows as i32 * FOLDER_CELL_H + FOLDER_PAD - 12;
    Folder { cols, rows, x: (sw - w) / 2, y: ((sh - BOTTOM_PAD - h) / 2).max(16), w, h }
}

/// Lowercase, without accents (the search matches "citta" with "Città").
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Does `name` contain what was typed?
pub fn matches(name: &str, query: &str) -> bool {
    let q = fold(query.trim());
    q.is_empty() || fold(name).contains(q.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_and_rows_follow_the_screen() {
        assert_eq!(layout(1440, 1024).cols, 7);
        assert_eq!(layout(1440, 1024).rows, 4);
        assert_eq!(layout(1024, 768).cols, 6); // 942
        assert_eq!(layout(1024, 768).rows, 3);
        assert_eq!(layout(800, 600).cols, 5); // 736
        assert_eq!(layout(600, 600).cols, 4);
        assert_eq!(layout(1920, 1080).w, 1080);
    }

    #[test]
    fn pages_and_cells() {
        let l = layout(1440, 1024);
        assert_eq!(l.per_page(), 28);
        assert_eq!(l.pages(0), 1);
        assert_eq!(l.pages(28), 1);
        assert_eq!(l.pages(29), 2);
        let (x0, y0, cw) = l.cell(0);
        assert_eq!((x0, y0), (l.x, l.y));
        assert_eq!(l.cell(7), (l.x, l.y + ROW_H + ROW_GAP, cw));
        assert_eq!(l.cell(28), l.cell(0));
        assert_eq!(l.page_h, 4 * 118 + 3 * 28);
    }

    #[test]
    fn library_cards_and_folders() {
        assert_eq!(LIB_CARD_W, 288);
        assert_eq!(LIB_CARD_H, 84);
        let l = library(1024, 768);
        assert_eq!((l.cols, l.rows), (3, 4));
        assert!(l.x >= 0 && l.x + l.w <= 1024);
        assert!(l.dots_y() + DOT <= 768 - BOTTOM_PAD);
        assert_eq!(l.card(0), (l.x, l.y));
        assert_eq!(l.card(4), (l.x + LIB_CARD_W + LIB_COL_GAP, l.y + LIB_CARD_H + LIB_TITLE_H + LIB_ROW_GAP));
        assert_eq!(library(1920, 1080).cols, 4);
        assert_eq!(card_slots(2), (2, false));
        assert_eq!(card_slots(4), (4, false));
        assert_eq!(card_slots(9), (3, true));
        let f = folder(1024, 768, 8);
        assert_eq!((f.cols, f.rows), (6, 2));
        assert!(f.x >= 0 && f.x + f.w <= 1024 && f.y + f.h <= 768 - BOTTOM_PAD);
        assert_eq!(folder(1024, 768, 2).cols, 3);
        assert_eq!(folder(1024, 768, 60).rows, 4);
    }

    #[test]
    fn folders_in_order() {
        assert!(group_rank("Suggerite") < group_rank("Sistema"));
        assert!(group_rank("Giochi") < group_rank("Windows"));
        assert!(group_rank("Da GitHub") < group_rank("Altre"));
        assert_eq!(group_rank("Altre"), usize::MAX);
    }

    #[test]
    fn search_ignores_case_and_accents() {
        assert!(matches("Città", "citta"));
        assert!(matches("Impostazioni", "POST"));
        assert!(matches("Note", ""));
        assert!(!matches("Musica", "foto"));
        assert_eq!(fold("Perché È"), "perche e");
    }
}
