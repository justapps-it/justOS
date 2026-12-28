//! A D-Bus session bus for the programs that end without one.
//!
//! Programs made with KDE's libraries register their name on the session bus
//! as they start, and those that register it the usual way (KDBusService:
//! Kdenlive, Kate, Dolphin) end at once when there is none. The rest do
//! without, so only the first of these programs starts the bus, and only
//! they are told of it. The bus is Debian's `dbus-daemon`, which comes with
//! the packages of the programs that need it.

use alloc::string::String;
use alloc::vec::Vec;

use crate::sync::Mutex;

const DAEMON: &str = "sys:/usr/bin/dbus-daemon";
/// Where it listens: not at `bus` in the runtime folder, where every
/// program would look.
const SOCKET: &str = "/home/tmp/session-bus";
/// How long a program waits for it to listen.
const WAIT_MS: u64 = 1500;

/// The variable that names the bus.
pub const VAR: &str = "DBUS_SESSION_BUS_ADDRESS";

/// Whether a program (an ELF file) is linked to KDE's D-Bus library.
pub fn wanted(elf: &[u8]) -> bool {
    // The names of its libraries are in its string table, early in the file.
    [b"libKF6DBusAddons.so".as_slice(), b"libKF5DBusAddons.so"].iter().any(|n| find(elf, n))
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    let first = needle[0];
    let mut at = 0;
    while let Some(i) = hay[at..].iter().position(|&b| b == first) {
        at += i;
        if hay[at..].starts_with(needle) {
            return true;
        }
        at += 1;
    }
    false
}

/// The bus, started if it isn't running: its address as "NAME=value", or
/// None if this system hasn't got one.
pub fn session() -> Option<String> {
    static BUS: Mutex<u32> = Mutex::new(0);
    let socket = crate::fs::abs(&alloc::format!("sys:{SOCKET}")).ok()?;
    let mut pid = BUS.lock();
    if *pid == 0 || !crate::user::alive(*pid) {
        let daemon = crate::fs::abs(DAEMON).ok().filter(|p| crate::fs::exists(p))?;
        let args = alloc::format!("--session --address=unix:path={SOCKET} --nofork --nopidfile --nosyslog");
        // As a user, like the programs of the desktop.
        *pid = crate::user::spawn_desktop(&daemon, &args, crate::fs::Path::root("sys"), Vec::new()).ok()?;
        crate::info!("dbus", "session bus started (process {})", *pid);
        let from = crate::time::uptime_ms();
        while !super::unix::is_listening(&socket) && crate::time::uptime_ms() - from < WAIT_MS && crate::user::alive(*pid) {
            crate::task::sleep_ms(10);
        }
    }
    super::unix::is_listening(&socket).then(|| alloc::format!("{VAR}=unix:path={SOCKET}"))
}
