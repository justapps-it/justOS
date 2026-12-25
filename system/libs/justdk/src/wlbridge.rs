//! The bridge between the Wayland compositor and the desktop.
//!
//! The compositor (`justwl`) is a Linux program, outside the kernel: a bug
//! in it ends it, not the system, and the kernel starts it again. It serves
//! the Wayland clients on their socket and composes each window's surfaces;
//! the desktop shows the windows, with justOS's frame. Between the two is
//! one device, [`DEVICE`], that only the compositor may open:
//!
//! * `ioctl` calls ([`CREATE`], [`PRESENT`], ...) open, draw and change
//!   windows; their argument points to eight 64-bit words, in and out.
//! * `read` gives what happened to the windows ([`Event`]s, whole ones
//!   only), and `poll` says when there is something to read.
//!
//! Closing the device (the compositor ending) closes all its windows.

/// The device, as a Linux path.
pub const DEVICE: &str = "/dev/justos/wayland";

/// The compositor, as a Linux path: the one program that may open
/// [`DEVICE`].
pub const COMPOSITOR: &str = "/usr/libexec/justos/justwl";

/// `[client pid, width, height, parent, title ptr, title len | app id len
/// << 32, app id ptr, place]` -> the window's handle: a window of the
/// client's (its icon is the program's), content `width` x `height` units,
/// kept above window `parent` (0: none), at `place` over it (see
/// [`PLACE`]). It shows once it has a frame.
pub const CREATE: u64 = 0x4a57_0001;
/// `[handle, pixels ptr, width, height, scale, dirty x | y << 32, dirty w |
/// h << 32]`: a frame of `width` x `height` pixels of 0xAARRGGBB at `scale`
/// pixels per unit; of it, only the dirty part (pixels) changed since the
/// last frame of that size (all of it when the size or scale changed).
pub const PRESENT: u64 = 0x4a57_0002;
/// `[handle, title ptr, title len]`
pub const TITLE: u64 = 0x4a57_0003;
/// `[handle, parent]`: kept above window `parent` (0: none).
pub const PARENT: u64 = 0x4a57_0004;
/// `[handle, resizable]`
pub const RESIZABLE: u64 = 0x4a57_0005;
/// `[handle]`: the window goes.
pub const CLOSE: u64 = 0x4a57_0006;
/// `[pid, buf ptr, cap]` -> the length of the name process `pid` runs as.
pub const NAME: u64 = 0x4a57_0007;
/// out: `[scale, largest width, largest height, monitors]`: the pixels per
/// unit of the screen, the biggest content a window should ask for
/// (units), and the number of monitors.
pub const INFO: u64 = 0x4a57_0008;
/// `[index]`, out: `[x, y, width, height]` of a monitor (units), the
/// primary first.
pub const MONITOR: u64 = 0x4a57_0009;
/// `[handle, own]`: the window draws a title row of its own, with its own
/// buttons at the right (the desktop's frame has none then, and puts its
/// buttons over the program's).
pub const OWN_TITLE: u64 = 0x4a57_000a;
/// `[handle]`: the client asked to move the window with the pointer (after
/// a press on its content: `xdg_toplevel.move`).
pub const MOVE: u64 = 0x4a57_000b;
/// `[buf ptr, cap]` -> the length (bytes) of the text on justOS's
/// clipboard, of which the first `cap` bytes go to `buf`; out: word 2 is
/// the number of the clipboard's last copy (it grows with each copy).
pub const CLIP_GET: u64 = 0x4a57_000c;
/// `[text ptr, len]`: the text (UTF-8) goes on justOS's clipboard; out:
/// word 2 is the number of that copy.
pub const CLIP_SET: u64 = 0x4a57_000d;
/// The most text the clipboard takes from a program (bytes).
pub const CLIP_MAX: u64 = 16 << 20;
/// `[handle, mode]`: the window holds the pointer while it has the focus
/// and the pointer is on its content: [`POINTER_FREE`], [`POINTER_LOCKED`]
/// (the arrow stays where it is and movements come as [`EV_RELATIVE`]: games,
/// 3D programs) or [`POINTER_CONFINED`] (the arrow stays on the content).
pub const CONSTRAIN: u64 = 0x4a57_000e;
/// `[handle, on]`: the client asked for the window to be minimised
/// (`xdg_toplevel.set_minimized`; [`EV_RESTORE`] tells it when it comes
/// back), or (on 0) restored itself and is to be shown again.
pub const MINIMIZE: u64 = 0x4a57_000f;
/// `[handle, parent, place]`: the window belongs to window `parent` (0:
/// none), with its top left corner at `place` from that one's: `x | y <<
/// 32` (units), or [`NO_PLACE`] (in the middle of it when it opens, where
/// it is when it is open already).
pub const PLACE: u64 = 0x4a57_0010;
pub const NO_PLACE: u64 = 0x8000_0000_8000_0000;
/// `[handle, width, height]`: the program made its window's content this
/// size by itself (units).
pub const RESIZE: u64 = 0x4a57_0011;
/// `[icon, pixels ptr, width, height, tip ptr, tip len | program len << 32,
/// program ptr, flags]` -> the icon's handle: an icon next to the dock's status, of
/// a program that goes on with no window open (Discord, Steam). `icon` 0
/// makes one, else that one changes. The picture is `width` x `height`
/// pixels of 0xAARRGGBB (none: the one it has stays); `tip` says what it is;
/// `program` is its file name ("discord.exe").
pub const TRAY: u64 = 0x4a57_0012;
/// A flag of a new icon: it is not in the dock, only the notifications of
/// its program are shown.
pub const TRAY_HIDDEN: u64 = 1;
/// `[icon]`: the icon goes.
pub const TRAY_CLOSE: u64 = 0x4a57_0013;
/// `[icon, title ptr, title len | text len << 32, text ptr]`: a notification
/// of the program of that icon.
pub const TRAY_NOTE: u64 = 0x4a57_0014;
/// `[sheet, parent, x | y << 32, input]` -> the sheet's handle: something a
/// program shows with no frame round it (a menu, the list of a box, a tip, a
/// notice in the corner). `sheet` 0 makes one, else that one changes. Its
/// top left corner is at x, y (units, signed): from the corner of window
/// `parent`'s content, to which it belongs (the pointer on it is that
/// window's, at the place it has there, out of its content too), or, when
/// `parent` is 0, from the screen's (the pointer on it is the sheet's).
/// `input` is [`SHEET_BLIND`], [`SHEET_POINTER`] or [`SHEET_KEYS`]. Its
/// frames come with [`PRESENT`]; it goes with [`CLOSE`].
pub const SHEET: u64 = 0x4a57_0015;
/// The pointer goes through the sheet, or is taken by it.
pub const SHEET_BLIND: u64 = 0;
pub const SHEET_POINTER: u64 = 1;
/// A menu at a place of its own (a tray icon's): the keys are its as well,
/// until the user presses somewhere else ([`EV_FOCUS`] says so).
pub const SHEET_KEYS: u64 = 2;
/// `[handle, x | y << 32, serial]`: the program moved its window by itself:
/// its content is to start at x, y of the screen (units, signed), as
/// [`EV_MOVED`] says it. That event answers with the serial, also when the
/// desktop kept the window where it was or put it a little aside.
pub const MOVE_TO: u64 = 0x4a57_0016;
/// `[handle]`: the program brought its window to the front by itself.
pub const RAISE: u64 = 0x4a57_0017;
/// `[handle, pixels ptr, width, height]`: the icon a program gave its
/// window (0xAARRGGBB), for one the desktop knows no better icon of.
pub const ICON: u64 = 0x4a57_0018;
/// `[handle, buf ptr, cap]` -> the length of the list of the files carried
/// over the window ([`EV_DROP`]), of which the first `cap` bytes go to
/// `buf`: their paths as Linux has them, each ended by a 0.
pub const DROP_GET: u64 = 0x4a57_0019;
/// `[handle, shape, pixels ptr, width, height, hot x | y << 32, units wide |
/// high << 32]`: what the pointer looks like over the window (or the
/// sheet, when it has the pointer to itself): a `shape`, by its number in
/// Wayland's cursor-shape-v1, or [`CURSOR_NONE`]; or, with pixels
/// (0xAARRGGBB, straight alpha), the program's own picture, shown so many
/// units big, whose point is at `hot`.
pub const CURSOR: u64 = 0x4a57_001a;
pub const CURSOR_NONE: u64 = 0;
/// The largest picture of a pointer (pixels, and units).
pub const CURSOR_MAX: u64 = 512;
pub const POINTER_FREE: u64 = 0;
pub const POINTER_LOCKED: u64 = 1;
pub const POINTER_CONFINED: u64 = 2;

/// An event, as `read` gives it: five 64-bit words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Event {
    pub handle: u64,
    pub kind: u64,
    pub a: u64,
    pub b: u64,
    pub c: u64,
}

pub const EVENT_SIZE: usize = 40;

impl Event {
    pub fn to_bytes(&self) -> [u8; EVENT_SIZE] {
        let mut b = [0u8; EVENT_SIZE];
        for (i, v) in [self.handle, self.kind, self.a, self.b, self.c].iter().enumerate() {
            b[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    pub fn from_bytes(b: &[u8]) -> Option<Event> {
        let w = |i: usize| Some(u64::from_le_bytes(b.get(i * 8..i * 8 + 8)?.try_into().ok()?));
        Some(Event { handle: w(0)?, kind: w(1)?, a: w(2)?, b: w(3)?, c: w(4)? })
    }
}

/// The pointer is at (a, b) of the content (units, signed).
pub const EV_MOTION: u64 = 1;
/// A button (evdev code a) went down (b = 1) or up (b = 0).
pub const EV_BUTTON: u64 = 2;
/// The pointer left the content.
pub const EV_LEAVE: u64 = 3;
/// A key: a is its code as `WIN_EV_KEY` has it (a character or a
/// `KEY_*`, with `MOD_*` bits), b the modifiers held now (`MOD_*`).
pub const EV_KEY: u64 = 4;
/// The wheel turned a lines (signed; down is positive), the horizontal
/// one b columns (right is positive).
pub const EV_SCROLL: u64 = 5;
/// The window shows its content at a x b units now.
pub const EV_RESIZE: u64 = 6;
/// The window got (a = 1) or lost (a = 0) the focus; b the modifiers held.
pub const EV_FOCUS: u64 = 7;
/// The desktop showed the last frame: time for the frame callbacks.
pub const EV_DRAWN: u64 = 8;
/// The user closed the window.
pub const EV_CLOSE: u64 = 9;
/// The pointer, locked, moved by (a, b) units (signed).
pub const EV_RELATIVE: u64 = 10;
/// The window, minimised, came back (from the dock or the taskbar).
pub const EV_RESTORE: u64 = 11;
/// A press on a tray icon: a is the button (evdev; 0: the user opened a
/// notification of its program instead), b how many in a row (2:
/// a double click), c where on the screen (`x | y << 32`, units).
pub const EV_TRAY: u64 = 12;
/// The window's content is at (a, b) of the screen now (units, signed); c
/// is the serial of the last [`MOVE_TO`] that counts in it (0: none).
pub const EV_MOVED: u64 = 13;
/// A press beside the window, that it does not hear of, while a menu or
/// another sheet of its is open: those go.
pub const EV_CANCEL: u64 = 14;
/// Files are carried over the window with the pointer, at (a, b) of its
/// content (units, signed): c is [`DROP_OVER`], [`DROP_LEFT`] (they went
/// elsewhere) or [`DROP_DONE`] (they were let go there).
pub const EV_DROP: u64 = 15;
pub const DROP_LEFT: u64 = 0;
pub const DROP_OVER: u64 = 1;
pub const DROP_DONE: u64 = 2;

/// evdev button codes.
pub const BTN_LEFT: u64 = 0x110;
pub const BTN_RIGHT: u64 = 0x111;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_round_trip() {
        let e = Event { handle: 7, kind: EV_MOTION, a: (-3i64) as u64, b: 9, c: 0 };
        assert_eq!(Event::from_bytes(&e.to_bytes()), Some(e));
        assert_eq!(Event::from_bytes(&[0; 39]), None);
    }
}
