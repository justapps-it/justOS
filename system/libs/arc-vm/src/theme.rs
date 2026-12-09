//! The colors and measures of just UI (github.com/justapps-it/justUi), the
//! only look of justScript views: the dark glass of justOS, white text,
//! white pills and translucent white surfaces.
//!
//! A window's `accent` colors toggles, bars and the selected day; the rest
//! of the palette is fixed. Pure data with no GUI dependency, shared by the
//! renderers (the egui window here, justOS's own).

#[allow(unused_imports)]
use crate::prelude::*;
use arcc_core::ui::{Color, ColorToken};

/// The palette and measures of just UI (`src/styles` of justUi).
pub mod just {
    /// Window body, the glass the compositor blurs: the sidebar glass,
    /// rgba(16, 18, 26, .68), for active and inactive windows.
    pub const GLASS: [u8; 4] = [16, 18, 26, 173];
    pub const GLASS_INACTIVE: [u8; 4] = [16, 18, 26, 199];
    /// Opaque stand-in for the glass where nothing blurs behind it.
    pub const WINDOW: [u8; 4] = [24, 26, 34, 255];
    /// The content panel on the glass: MainContent, rgba(12, 14, 20, .68).
    pub const CONTENT: [u8; 4] = [12, 14, 20, 173];
    /// Border of glass panels: white at 12 %.
    pub const CONTENT_BORDER: [u8; 4] = [255, 255, 255, 31];
    /// Highlight along the top edge of glass panels: white at 18 %.
    pub const CONTENT_HIGHLIGHT: [u8; 4] = [255, 255, 255, 46];
    /// The sidebar of a `split`: rgba(16, 18, 26, .68).
    pub const SIDEBAR: [u8; 4] = [16, 18, 26, 173];
    /// GlassPanel, tooltips, menus and toasts: `--glass-bg`, rgba(16, 18, 26, .85).
    pub const POPUP: [u8; 4] = [16, 18, 26, 217];
    /// SidePanel: rgba(24, 24, 28, .74) docked, rgba(14, 16, 22, .94) as a sheet.
    pub const DRAWER: [u8; 4] = [24, 24, 28, 189];
    pub const SHEET: [u8; 4] = [14, 16, 22, 240];
    /// Text on white pills.
    pub const INK: [u8; 4] = [0, 0, 0, 255];
    /// Text in the light theme (#1d1d1f).
    pub const INK_LIGHT: [u8; 4] = [0x1d, 0x1d, 0x1f, 255];
    /// `--brand-purple`: the accent unless the window sets one.
    pub const BRAND: [u8; 4] = [0x86, 0x52, 0xff, 255];
    /// StatusPill when active, the "success" Notice and Tag.
    pub const SUCCESS: [u8; 4] = [0x4a, 0xde, 0x80, 255];
    /// Gold tags and middle scores of the HealthBar.
    pub const WARNING: [u8; 4] = [0xfc, 0xd3, 0x4d, 255];
    /// Errors, low scores, the icon of the Alert.
    pub const DANGER: [u8; 4] = [0xf8, 0x71, 0x71, 255];
    /// Danger button and Alert: red 12–14 % fill, 30 % border, #fca5a5 text.
    pub const DANGER_FILL: [u8; 4] = [239, 68, 68, 36];
    pub const DANGER_BORDER: [u8; 4] = [239, 68, 68, 77];
    pub const DANGER_TEXT: [u8; 4] = [0xfc, 0xa5, 0xa5, 255];
    /// Grey of inactive group items, section titles and list captions (#888).
    pub const MUTED: [u8; 4] = [0x88, 0x88, 0x88, 255];
    /// Chevrons and other faint marks (#666).
    pub const FAINT: [u8; 4] = [0x66, 0x66, 0x66, 255];
    /// Secondary button text (#eee) and the text of rows (#ccc).
    pub const SOFT: [u8; 4] = [0xee, 0xee, 0xee, 255];
    pub const DIM: [u8; 4] = [0xcc, 0xcc, 0xcc, 255];

    /// White at `opacity` (0–1).
    pub const fn white(opacity: f32) -> [u8; 4] {
        [255, 255, 255, (opacity * 255.0 + 0.5) as u8]
    }

    /// Black at `opacity` (0–1).
    pub const fn black(opacity: f32) -> [u8; 4] {
        [0, 0, 0, (opacity * 255.0 + 0.5) as u8]
    }

    /// `color` with its alpha at `opacity` (0–1).
    pub const fn with_alpha(color: [u8; 4], opacity: f32) -> [u8; 4] {
        [color[0], color[1], color[2], (opacity * 255.0 + 0.5) as u8]
    }

    /// MainContent and Sidebar: outer corners 26, the corners where they meet 10.
    pub const PANEL_RADIUS: f32 = 26.0;
    pub const PANEL_INNER_RADIUS: f32 = 10.0;
    /// ModularPanel, accordion rows and list rows (corner groups: 24 outside, 6 inside).
    pub const CARD_RADIUS: f32 = 24.0;
    /// Compact list rows (search results): 14 outside, 6 inside.
    pub const COMPACT_RADIUS: f32 = 14.0;
    /// GlassPanel.
    pub const GLASS_RADIUS: f32 = 18.0;
    /// Text fields (`.modular-input`) and the search bar.
    pub const INPUT_RADIUS: f32 = 12.0;
    pub const SEARCH_RADIUS: f32 = 16.0;
    /// Outer corners of a ButtonGroup.
    pub const GROUP_RADIUS: f32 = 20.0;
    /// Inner corners of joined segments; neighbours of the active pill get 14.
    pub const SEGMENT_RADIUS: f32 = 6.0;
    pub const NEIGHBOUR_RADIUS: f32 = 14.0;
    pub const WINDOW_RADIUS: f32 = 18.0;
    /// Alerts (14) and notices (10).
    pub const ALERT_RADIUS: f32 = 14.0;
    /// WidgetTile, the squircle of the widgets.
    pub const WIDGET_RADIUS: f32 = 28.0;
    /// Glass visible around the content panel, and between panels (AppWindow gap).
    pub const PANEL_MARGIN: f32 = 10.0;
    pub const PANEL_GAP: f32 = 12.0;
    /// Width of the SidePanel: 384, or 420 for wide content.
    pub const SIDE_PANEL_WIDTH: f32 = 384.0;
    /// Below this window width the SidePanel becomes a bottom sheet.
    pub const COMPACT_WIDTH: f32 = 860.0;
}

/// The light theme (justOS lets the user choose it): the tokens become
/// dark ink on light glass.
static LIGHT: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Chooses the light theme (true) or just UI's dark one.
pub fn set_light(on: bool) {
    LIGHT.store(on, core::sync::atomic::Ordering::Relaxed);
}

/// Is the light theme in use?
pub fn light() -> bool {
    LIGHT.load(core::sync::atomic::Ordering::Relaxed)
}

/// The colors of a window: just UI's palette with the window's accent.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Scheme {
    /// The window's `accent`, if it sets one.
    pub accent: Option<[u8; 4]>,
}

impl Scheme {
    pub fn new(accent: Option<[u8; 3]>) -> Scheme {
        Scheme { accent: accent.map(|[r, g, b]| [r, g, b, 255]) }
    }

    /// What toggles that are on, bars and the selected day are painted
    /// with: the window's accent, or the white of just UI.
    pub fn highlight(&self) -> [u8; 4] {
        self.accent.unwrap_or(if light() { just::INK_LIGHT } else { just::white(1.0) })
    }

    /// What is drawn on the highlight: black on white, white on a color.
    pub fn on_highlight(&self) -> [u8; 4] {
        match self.accent {
            Some(a) if contrast_ratio(a, just::INK) < 7.0 => just::white(1.0),
            Some(_) => just::INK,
            None if light() => just::white(1.0),
            None => just::INK,
        }
    }

    pub fn get(&self, token: ColorToken) -> [u8; 4] {
        use just::*;
        use ColorToken as T;
        if light() {
            return match token {
                T::Text | T::White => INK_LIGHT,
                T::Secondary => black(0.6),
                T::Muted => [0x6e, 0x6e, 0x73, 255],
                T::Faint => [0xa1, 0xa1, 0xa6, 255],
                T::Accent => self.accent.unwrap_or(BRAND),
                T::Ink => white(1.0),
                T::Glass => [248, 248, 250, 230],
                T::Content => [247, 247, 249, 208],
                T::Sidebar => [234, 234, 238, 188],
                T::Panel => black(0.03),
                T::Surface => black(0.05),
                T::Selected => black(0.1),
                T::Field => white(0.75),
                T::Border => black(0.08),
                T::Line => black(0.1),
                T::Success => [0x16, 0xa3, 0x4a, 255],
                T::Warning => [0xb4, 0x53, 0x09, 255],
                T::Danger => [0xdc, 0x26, 0x26, 255],
            };
        }
        match token {
            T::Text | T::White => white(1.0),
            T::Secondary => white(0.65),
            T::Muted => MUTED,
            T::Faint => FAINT,
            T::Accent => self.accent.unwrap_or(BRAND),
            T::Ink => INK,
            T::Glass => POPUP,
            T::Content => CONTENT,
            T::Sidebar => SIDEBAR,
            T::Panel => white(0.035),
            T::Surface => white(0.06),
            T::Selected => white(0.16),
            T::Field => black(0.45),
            T::Border => white(0.08),
            T::Line => white(0.12),
            T::Success => SUCCESS,
            T::Warning => WARNING,
            T::Danger => DANGER,
        }
    }

    /// Resolve a color attribute value (straight alpha).
    pub fn resolve(&self, color: Color) -> [u8; 4] {
        match color {
            Color::Rgba(rgba) => rgba,
            Color::Token { token, opacity } => {
                let [r, g, b, a] = self.get(token);
                [r, g, b, ((a as u16 * opacity as u16 + 50) / 100) as u8]
            }
        }
    }

    /// Text, fill and border of a `tone` (alerts, notices, tags and toasts).
    pub fn tone(&self, tone: &str) -> Tone {
        use just::*;
        match tone {
            "success" => Tone { text: SUCCESS, fill: with_alpha(SUCCESS, 0.1), border: with_alpha(SUCCESS, 0.25), icon: SUCCESS },
            "warning" => Tone { text: WARNING, fill: [251, 191, 36, 20], border: [251, 191, 36, 46], icon: WARNING },
            "danger" => Tone { text: DANGER_TEXT, fill: [239, 68, 68, 31], border: DANGER_BORDER, icon: DANGER },
            "info" => Tone { text: white(1.0), fill: white(0.08), border: white(0.15), icon: white(1.0) },
            _ => Tone { text: DIM, fill: white(0.06), border: white(0.1), icon: DIM },
        }
    }
}

/// The colors of a tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub text: [u8; 4],
    pub fill: [u8; 4],
    pub border: [u8; 4],
    pub icon: [u8; 4],
}

/// The color of a score from 0 to 100 (HealthBar): green from 80, yellow
/// from 50, red below.
pub fn score_color(percent: f64) -> [u8; 4] {
    if percent >= 80.0 {
        just::SUCCESS
    } else if percent >= 50.0 {
        just::WARNING
    } else {
        just::DANGER
    }
}

/// WCAG 2 contrast ratio between two opaque colors (1 to 21).
pub fn contrast_ratio(a: [u8; 4], b: [u8; 4]) -> f32 {
    let lum = |c: [u8; 4]| {
        let [r, g, b] = [c[0], c[1], c[2]].map(|v| srgb_to_linear(v as f32 / 255.0));
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `top` blended over the opaque `bottom`.
    fn over(top: [u8; 4], bottom: [u8; 4]) -> [u8; 4] {
        let a = top[3] as f32 / 255.0;
        let mix = |i: usize| (top[i] as f32 * a + bottom[i] as f32 * (1.0 - a)).round() as u8;
        [mix(0), mix(1), mix(2), 255]
    }

    #[test]
    fn text_is_legible_on_the_glass() {
        let s = Scheme::default();
        let content = over(s.get(ColorToken::Content), [40, 44, 52, 255]);
        assert!(contrast_ratio(s.get(ColorToken::Text), content) > 12.0);
        assert!(contrast_ratio(over(s.get(ColorToken::Secondary), content), content) > 6.0);
        assert!(contrast_ratio(s.get(ColorToken::Muted), content) > 4.5);
        // The white pill and its black text.
        assert!(contrast_ratio(s.get(ColorToken::White), s.get(ColorToken::Ink)) > 20.0);
        for tone in ["neutral", "info", "success", "warning", "danger"] {
            let t = s.tone(tone);
            assert!(contrast_ratio(t.text, over(t.fill, content)) > 4.5, "{tone}");
        }
    }

    #[test]
    fn the_accent_follows_the_window() {
        assert_eq!(Scheme::default().get(ColorToken::Accent), just::BRAND);
        let s = Scheme::new(Some([0x33, 0x66, 0x99]));
        assert_eq!(s.get(ColorToken::Accent), [0x33, 0x66, 0x99, 255]);
        assert_eq!(s.resolve(Color::Token { token: ColorToken::Accent, opacity: 50 }), [0x33, 0x66, 0x99, 128]);
        assert_eq!(s.get(ColorToken::Text), [255; 4]);
        assert_eq!((Scheme::default().highlight(), Scheme::default().on_highlight()), (just::white(1.0), just::INK));
        assert_eq!(s.on_highlight(), just::white(1.0));
        assert_eq!(score_color(85.0), just::SUCCESS);
        assert_eq!(score_color(60.0), just::WARNING);
        assert_eq!(score_color(10.0), just::DANGER);
    }
}
