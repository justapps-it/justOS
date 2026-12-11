//! justwl: justOS's Wayland compositor, a Linux program.
//!
//! It is how Linux programs with a graphical interface (GTK, Qt, SDL,
//! Firefox, Wine...) show windows on justOS. It listens at
//! `$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY` (`/home/tmp/wayland-0`) and serves
//! each client from a thread of its own ([`client`]); the windows go to the
//! desktop through the kernel's bridge device ([`bridge`]).
//!
//! It runs outside the kernel on purpose: a bug here ends this program,
//! not the system. The kernel starts it once the desktop runs, and again
//! if it ends; the programs that were connected lose their windows and
//! the connection, as on any Wayland desktop whose compositor restarts.

mod bridge;
mod client;
mod keymap;
mod sys;
mod wire;

use std::os::unix::net::UnixListener;

/// Where the clients connect.
const SOCKET: &str = "/home/tmp/wayland-0";

#[macro_export]
macro_rules! warn {
    ($($t:tt)*) => { eprintln!("justwl: {}", format_args!($($t)*)) };
}

#[macro_export]
macro_rules! info {
    ($($t:tt)*) => { eprintln!("justwl: {}", format_args!($($t)*)) };
}

#[macro_export]
macro_rules! debug {
    ($($t:tt)*) => {
        if $crate::verbose() {
            eprintln!("justwl: {}", format_args!($($t)*))
        }
    };
}

/// JUSTWL_DEBUG=1: say more.
pub fn verbose() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("JUSTWL_DEBUG").is_some_and(|v| v != "0"))
}

fn main() {
    sys::uptime_ms();
    if let Err(e) = bridge::open() {
        eprintln!("justwl: cannot open {}: {e}", justdk::wlbridge::DEVICE);
        std::process::exit(1);
    }
    // A socket left by a compositor that ended is in the way.
    let _ = std::fs::create_dir_all("/home/tmp");
    let _ = std::fs::remove_file(SOCKET);
    let listener = match UnixListener::bind(SOCKET) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("justwl: cannot listen at {SOCKET}: {e}");
            std::process::exit(1);
        }
    };
    // Every user's programs connect to it.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(SOCKET, std::fs::Permissions::from_mode(0o777));
    info!("listening at {SOCKET}");
    for conn in listener.incoming() {
        match conn {
            Ok(sock) => {
                let spawned = std::thread::Builder::new().name("justwl-client".into()).spawn(move || client::serve(sock));
                if let Err(e) = spawned {
                    warn!("no thread for a client: {e}");
                }
            }
            Err(e) => {
                warn!("accept: {e}");
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
}
