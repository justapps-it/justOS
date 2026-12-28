//! The keyboard as Wayland clients see it: an XKB keymap of our own and
//! the key codes in it.
//!
//! justOS turns key presses into characters itself, with the user's
//! layout. Clients get a US-shaped keymap (so that shortcuts such as Ctrl+C
//! sit where programs expect them), and every character that is not on it
//! (è, €, ß...) gets a key of its own: the letters and signs of western
//! Europe always the same, others what is left, the keymap sent again when
//! one is new.
//! The text is complete in itself (no `include`), so a client needs no XKB
//! data files.

use std::fmt::Write;

/// A key as the desktop sends it (see [`decode`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    F(u8),
}

/// A key event: the key and the modifiers that went with it.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Modifiers as (ctrl, alt, shift), from `MOD_*` bits.
pub fn mods_of(bits: u64) -> (bool, bool, bool) {
    use justdk::syscall as s;
    (bits & s::MOD_CTRL != 0, bits & s::MOD_ALT != 0, bits & s::MOD_SHIFT != 0)
}

/// A key code of the desktop's (a character or a `KEY_*`, with `MOD_*`
/// bits) as a key event; None for keys clients never get.
pub fn decode(v: u64) -> Option<KeyEvent> {
    use justdk::syscall as s;
    let code = (v & 0xffff_ffff) as u32;
    let key = match code {
        s::KEY_ENTER => Key::Enter,
        s::KEY_BACKSPACE => Key::Backspace,
        s::KEY_DELETE => Key::Delete,
        s::KEY_TAB => Key::Tab,
        s::KEY_ESCAPE => Key::Escape,
        s::KEY_UP => Key::Up,
        s::KEY_DOWN => Key::Down,
        s::KEY_LEFT => Key::Left,
        s::KEY_RIGHT => Key::Right,
        s::KEY_HOME => Key::Home,
        s::KEY_END => Key::End,
        s::KEY_PAGE_UP => Key::PageUp,
        s::KEY_PAGE_DOWN => Key::PageDown,
        s::KEY_INSERT => Key::Insert,
        c if c > s::KEY_F && c <= s::KEY_F + 24 => Key::F((c - s::KEY_F) as u8),
        0 => return None,
        c if c < s::KEY_SPECIAL => Key::Char(char::from_u32(c)?),
        _ => return None,
    };
    let (ctrl, alt, shift) = mods_of(v);
    Some(KeyEvent { key, ctrl, alt, shift })
}

/// The modifier bits of `wl_keyboard.modifiers`: XKB's real modifiers.
pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 4;
pub const ALT: u32 = 8;

/// XKB key codes (evdev + 8) of the modifier keys.
pub const KEY_SHIFT: u32 = 50;
pub const KEY_CTRL: u32 = 37;
pub const KEY_ALT: u32 = 64;
const KEY_SUPER: u32 = 133;

/// The US layout: (key code, unshifted, shifted).
const US: &[(u32, char, char)] = &[
    (10, '1', '!'), (11, '2', '@'), (12, '3', '#'), (13, '4', '$'), (14, '5', '%'), (15, '6', '^'),
    (16, '7', '&'), (17, '8', '*'), (18, '9', '('), (19, '0', ')'), (20, '-', '_'), (21, '=', '+'),
    (24, 'q', 'Q'), (25, 'w', 'W'), (26, 'e', 'E'), (27, 'r', 'R'), (28, 't', 'T'), (29, 'y', 'Y'),
    (30, 'u', 'U'), (31, 'i', 'I'), (32, 'o', 'O'), (33, 'p', 'P'), (34, '[', '{'), (35, ']', '}'),
    (38, 'a', 'A'), (39, 's', 'S'), (40, 'd', 'D'), (41, 'f', 'F'), (42, 'g', 'G'), (43, 'h', 'H'),
    (44, 'j', 'J'), (45, 'k', 'K'), (46, 'l', 'L'), (47, ';', ':'), (48, '\'', '"'), (49, '`', '~'),
    (51, '\\', '|'), (52, 'z', 'Z'), (53, 'x', 'X'), (54, 'c', 'C'), (55, 'v', 'V'), (56, 'b', 'B'),
    (57, 'n', 'N'), (58, 'm', 'M'), (59, ',', '<'), (60, '.', '>'), (61, '/', '?'), (65, ' ', ' '),
];

/// Keys that are not characters: (key code, keysym name).
const SPECIAL: &[(u32, &str)] = &[
    (9, "Escape"), (22, "BackSpace"), (23, "Tab"), (36, "Return"), (KEY_CTRL, "Control_L"), (KEY_SHIFT, "Shift_L"),
    (KEY_ALT, "Alt_L"), (67, "F1"), (68, "F2"), (69, "F3"), (70, "F4"), (71, "F5"), (72, "F6"), (73, "F7"),
    (74, "F8"), (75, "F9"), (76, "F10"), (95, "F11"), (96, "F12"), (110, "Home"), (111, "Up"), (112, "Prior"),
    (113, "Left"), (114, "Right"), (115, "End"), (116, "Down"), (117, "Next"), (118, "Insert"), (119, "Delete"),
    (KEY_SUPER, "Super_L"),
];

/// Key codes that are no key to a program: Wine makes some of the others
/// keys of their own whatever the keymap says (evdev's KEY_CANCEL closes a
/// dialog, KEY_MAIL opens the mail), and of these it keeps seven bits only,
/// so no two here have the same.
const FREE: [u32; 90] = [
    93, 97, 98, 99, 100, 101, 102, 103, 120, 125, 129, 130, 131, 132, 137, 138, 139, 140,
    141, 143, 145, 148, 149, 151, 152, 153, 154, 155, 158, 159, 160, 161, 162, 168, 169, 170,
    175, 176, 177, 178, 179, 183, 184, 185, 186, 187, 188, 189, 190, 203, 204, 205, 206, 207,
    208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 219, 220, 222, 223, 224, 232, 233, 235,
    236, 237, 238, 239, 240, 241, 242, 243, 244, 245, 246, 247, 249, 250, 251, 252, 254, 255,
];

/// The characters off the US layout that always have a key: the first codes
/// of [`FREE`], in this order. The rest go to others, as they are typed.
const ALWAYS: &str = "àáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿßÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞ€£§°«»¿¡´¨·µªº";

/// The keymap one client has: the characters with a code of [`FREE`] so far.
pub struct Keymap {
    extra: Vec<char>,
}

impl Default for Keymap {
    fn default() -> Keymap {
        Keymap { extra: ALWAYS.chars().collect() }
    }
}

/// Where a key is: its code and whether Shift makes it.
pub struct Press {
    pub code: u32,
    pub shift: bool,
}

impl Keymap {
    /// The key for `k`, and whether the keymap had to grow for it (then it
    /// must be sent again first). None for keys clients never get.
    pub fn press(&mut self, k: Key) -> Option<(Press, bool)> {
        let plain = |code| Some((Press { code, shift: false }, false));
        let special = |name: &str| SPECIAL.iter().find(|(_, n)| *n == name).map(|&(c, _)| c);
        match k {
            Key::Char(c) => self.char(c),
            Key::Enter => plain(36),
            Key::Backspace => plain(22),
            Key::Tab => plain(23),
            Key::Escape => plain(9),
            Key::Delete => plain(119),
            Key::Insert => plain(118),
            Key::Home => plain(110),
            Key::End => plain(115),
            Key::PageUp => plain(112),
            Key::PageDown => plain(117),
            Key::Up => plain(111),
            Key::Down => plain(116),
            Key::Left => plain(113),
            Key::Right => plain(114),
            Key::F(n @ 1..=12) => plain(special(&format!("F{n}"))?),
            _ => None,
        }
    }

    fn char(&mut self, c: char) -> Option<(Press, bool)> {
        if let Some(&(code, lo, _)) = US.iter().find(|(_, lo, hi)| *lo == c || *hi == c) {
            return Some((Press { code, shift: c != lo }, false));
        }
        let u = c as u32;
        if u < 0x20 || u == 0x7f {
            return None;
        }
        if let Some(i) = self.extra.iter().position(|&e| e == c) {
            return Some((Press { code: FREE[i], shift: false }, false));
        }
        // A new one: the oldest of the others makes room when all are taken.
        if self.extra.len() == FREE.len() {
            self.extra.remove(ALWAYS.chars().count());
        }
        self.extra.push(c);
        Some((Press { code: FREE[self.extra.len() - 1], shift: false }, true))
    }

    /// The keymap in XKB's text format, ending with a zero byte.
    pub fn text(&self) -> Vec<u8> {
        let mut codes: Vec<u32> = US.iter().map(|k| k.0).chain(SPECIAL.iter().map(|k| k.0)).collect();
        codes.extend(&FREE[..self.extra.len()]);
        codes.sort_unstable();
        let mut t = String::new();
        t.push_str("xkb_keymap {\nxkb_keycodes \"justos\" {\n    minimum = 8;\n    maximum = 255;\n");
        for c in &codes {
            let _ = writeln!(t, "    <K{c}> = {c};");
        }
        t.push_str("};\n");
        t.push_str(concat!(
            "xkb_types \"justos\" {\n",
            "    type \"ONE_LEVEL\" { modifiers = none; level_name[Level1] = \"Any\"; };\n",
            "    type \"TWO_LEVEL\" { modifiers = Shift; map[Shift] = Level2; level_name[Level1] = \"Base\"; level_name[Level2] = \"Shift\"; };\n",
            "    type \"ALPHABETIC\" { modifiers = Shift + Lock; map[Shift] = Level2; map[Lock] = Level2; level_name[Level1] = \"Base\"; level_name[Level2] = \"Caps\"; };\n",
            "};\n",
            "xkb_compatibility \"justos\" {\n",
            "    interpret Shift_L { action = SetMods(modifiers = Shift); };\n",
            "    interpret Control_L { action = SetMods(modifiers = Control); };\n",
            "    interpret Alt_L { action = SetMods(modifiers = Mod1); };\n",
            "    interpret Super_L { action = SetMods(modifiers = Mod4); };\n",
            "};\n",
            "xkb_symbols \"justos\" {\n",
            "    name[Group1] = \"justOS\";\n",
        ));
        let sym = |c: char| format!("U{:04X}", c as u32);
        for &(code, lo, hi) in US {
            if lo == hi {
                let _ = writeln!(t, "    key <K{code}> {{ type = \"ONE_LEVEL\", [ {} ] }};", if lo == ' ' { String::from("space") } else { sym(lo) });
            } else {
                let ty = if lo.is_ascii_lowercase() { "ALPHABETIC" } else { "TWO_LEVEL" };
                let _ = writeln!(t, "    key <K{code}> {{ type = \"{ty}\", [ {}, {} ] }};", sym(lo), sym(hi));
            }
        }
        for &(code, name) in SPECIAL {
            let _ = writeln!(t, "    key <K{code}> {{ type = \"ONE_LEVEL\", [ {name} ] }};");
        }
        for (&c, code) in self.extra.iter().zip(FREE) {
            let _ = writeln!(t, "    key <K{code}> {{ type = \"ONE_LEVEL\", [ {} ] }};", sym(c));
        }
        let _ = writeln!(t, "    modifier_map Shift {{ <K{KEY_SHIFT}> }};");
        let _ = writeln!(t, "    modifier_map Control {{ <K{KEY_CTRL}> }};");
        let _ = writeln!(t, "    modifier_map Mod1 {{ <K{KEY_ALT}> }};");
        let _ = writeln!(t, "    modifier_map Mod4 {{ <K{KEY_SUPER}> }};");
        t.push_str("};\n};\n");
        let mut v = t.into_bytes();
        v.push(0);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use justdk::syscall as s;

    #[test]
    fn decodes_keys() {
        let e = decode('a' as u64 | s::MOD_CTRL).unwrap();
        assert_eq!(e.key, Key::Char('a'));
        assert!(e.ctrl && !e.alt && !e.shift);
        assert_eq!(decode((s::KEY_F + 5) as u64).unwrap().key, Key::F(5));
        assert_eq!(decode(s::KEY_ENTER as u64 | s::MOD_SHIFT).unwrap().key, Key::Enter);
        assert!(decode(0).is_none());
    }

    #[test]
    fn keymap_grows_for_new_characters() {
        let mut m = Keymap::default();
        assert!(!m.press(Key::Char('€')).unwrap().1);
        let (p, grew) = m.press(Key::Char('ж')).unwrap();
        assert!(grew && FREE.contains(&p.code));
        let (_, grew) = m.press(Key::Char('ж')).unwrap();
        assert!(!grew);
        let (p, _) = m.press(Key::Char('A')).unwrap();
        assert!(p.shift && p.code == 38);
        assert!(m.text().ends_with(&[0]));
        // Many of them: the letters of western Europe keep their keys.
        let e = m.press(Key::Char('è')).unwrap().0.code;
        for c in 'а'..='я' {
            assert!(!ALWAYS.contains(c) && FREE.contains(&m.press(Key::Char(c)).unwrap().0.code));
        }
        assert_eq!((m.press(Key::Char('è')).unwrap().0.code, m.extra.len()), (e, FREE.len()));
    }

    /// No code twice, not even in the seven bits Wine keeps of them, and
    /// none that is a key already.
    #[test]
    fn characters_have_codes_of_their_own() {
        for (i, &c) in FREE.iter().enumerate() {
            assert!(FREE[..i].iter().all(|&d| (c - 8) & 0x7f != (d - 8) & 0x7f), "{c}");
            assert!(US.iter().all(|k| k.0 != c) && SPECIAL.iter().all(|k| k.0 != c), "{c}");
        }
    }
}
