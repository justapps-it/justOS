//! Color strings accepted by color attributes.
//!
//! ```text
//! "#rgb"  "#rgba"  "#rrggbb"  "#rrggbbaa"     literal sRGB colors
//! "text"  "muted"  "accent"  "success"  ...   colors of just UI (see ColorToken)
//! "accent/40"  "#000000/50"                   any of the above at 40 % / 50 % opacity
//! "transparent"
//! ```
//!
//! The colors of just UI are resolved by the renderer: `accent` follows the
//! window's `accent`, the others are the fixed colors of the dark glass.

#[allow(unused_imports)]
use crate::prelude::*;
use crate::suggest::best_match;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    /// Straight (non-premultiplied) sRGB with alpha.
    Rgba([u8; 4]),
    /// A color of just UI, with an opacity from 0 to 100 %.
    Token { token: ColorToken, opacity: u8 },
}

macro_rules! color_tokens {
    ($( $(#[$doc:meta])* $name:ident = $text:literal, )*) => {
        /// The colors of just UI, by role.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ColorToken { $( $(#[$doc])* $name, )* }

        impl ColorToken {
            pub const ALL: &'static [ColorToken] = &[$( ColorToken::$name, )*];

            pub fn name(self) -> &'static str {
                match self { $( ColorToken::$name => $text, )* }
            }

            pub fn from_name(name: &str) -> Option<ColorToken> {
                match name { $( $text => Some(ColorToken::$name), )* _ => None }
            }
        }
    };
}

color_tokens! {
    /// Text: white.
    Text = "text",
    /// Secondary text: white at 65 %.
    Secondary = "secondary",
    /// Captions, inactive items and section titles: #888.
    Muted = "muted",
    /// Chevrons and other faint marks: #666.
    Faint = "faint",
    /// The window's `accent`: the brand purple #8652ff unless it sets one.
    Accent = "accent",
    /// Text on white pills: black.
    Ink = "ink",
    /// Primary buttons and toggles that are on: white.
    White = "white",
    /// GlassPanel, menus and toasts: rgba(16, 18, 26, .85).
    Glass = "glass",
    /// MainContent, the content panel of a window: rgba(12, 14, 20, .68).
    Content = "content",
    /// The Sidebar of a `split`: rgba(16, 18, 26, .68).
    Sidebar = "sidebar",
    /// ModularPanel and list rows: white at 3.5 %.
    Panel = "panel",
    /// Secondary buttons: white at 6 %.
    Surface = "surface",
    /// The active item of a ButtonGroup: white at 16 %.
    Selected = "selected",
    /// Text fields: black at 45 %.
    Field = "field",
    /// Borders of panels and rows: white at 8 %.
    Border = "border",
    /// Lines and stronger borders: white at 12 %.
    Line = "line",
    /// StatusPill when active, success notices: #4ade80.
    Success = "success",
    /// Gold tags, middle scores: #fcd34d.
    Warning = "warning",
    /// Errors and low scores: #f87171.
    Danger = "danger",
}

impl Color {
    pub const TRANSPARENT: Color = Color::Rgba([0, 0, 0, 0]);

    pub fn token(token: ColorToken) -> Color {
        Color::Token { token, opacity: 100 }
    }

    pub fn parse(text: &str) -> Result<Color, String> {
        let text = text.trim();
        let (base, opacity) = match text.split_once('/') {
            Some((base, pct)) => {
                let pct = pct.trim().strip_suffix('%').unwrap_or(pct.trim());
                match pct.parse::<u8>() {
                    Ok(p) if p <= 100 => (base.trim(), p),
                    _ => return Err(format!("invalid opacity in color {text:?}: expected a percentage from 0 to 100")),
                }
            }
            None => (text, 100),
        };
        let color = if let Some(hex) = base.strip_prefix('#') {
            Color::Rgba(parse_hex(hex).ok_or_else(|| format!("invalid color {text:?}: expected #rgb, #rgba, #rrggbb or #rrggbbaa"))?)
        } else if base == "transparent" {
            Color::TRANSPARENT
        } else if let Some(token) = ColorToken::from_name(base) {
            Color::token(token)
        } else {
            let mut msg =
                format!("unknown color {text:?}: expected a hex color such as \"#8652ff\" or a color of just UI such as \"accent\"");
            if let Some(similar) = best_match(base, ColorToken::ALL.iter().map(|t| t.name())) {
                msg.push_str(&format!(" (did you mean {similar:?}?)"));
            }
            return Err(msg);
        };
        Ok(color.with_opacity(opacity))
    }

    /// Scale the alpha by `percent` (0–100).
    pub fn with_opacity(self, percent: u8) -> Color {
        let percent = percent.min(100);
        match self {
            Color::Rgba([r, g, b, a]) => Color::Rgba([r, g, b, ((a as u16 * percent as u16 + 50) / 100) as u8]),
            Color::Token { token, opacity } => Color::Token { token, opacity: ((opacity as u16 * percent as u16 + 50) / 100) as u8 },
        }
    }
}

fn parse_hex(hex: &str) -> Option<[u8; 4]> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let nibble = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17);
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(match hex.len() {
        3 => [nibble(0)?, nibble(1)?, nibble(2)?, 255],
        4 => [nibble(0)?, nibble(1)?, nibble(2)?, nibble(3)?],
        6 => [byte(0)?, byte(2)?, byte(4)?, 255],
        8 => [byte(0)?, byte(2)?, byte(4)?, byte(6)?],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_forms() {
        assert_eq!(Color::parse("#fff"), Ok(Color::Rgba([255, 255, 255, 255])));
        assert_eq!(Color::parse("#0f08"), Ok(Color::Rgba([0, 255, 0, 136])));
        assert_eq!(Color::parse("#6750A4"), Ok(Color::Rgba([0x67, 0x50, 0xa4, 255])));
        assert_eq!(Color::parse("#6750a480"), Ok(Color::Rgba([0x67, 0x50, 0xa4, 0x80])));
        assert_eq!(Color::parse(" accent "), Ok(Color::token(ColorToken::Accent)));
        assert_eq!(Color::parse("text/60"), Ok(Color::Token { token: ColorToken::Text, opacity: 60 }));
        assert_eq!(Color::parse("#000/50%"), Ok(Color::Rgba([0, 0, 0, 128])));
        assert_eq!(Color::parse("transparent"), Ok(Color::TRANSPARENT));
    }

    #[test]
    fn rejects_garbage_with_hints() {
        for bad in ["#12", "#12345", "#ggg", "#+1f", "red", "accent/101", "accent/x", "primary", "on-surface", ""] {
            assert!(Color::parse(bad).is_err(), "{bad:?} accepted");
        }
        assert!(Color::parse("sucess").unwrap_err().contains("\"success\""));
        for t in ColorToken::ALL {
            assert_eq!(ColorToken::from_name(t.name()), Some(*t));
        }
    }
}
