//! The Linux version of a program, instead of its Windows installer.
//!
//! Opening an installer (`gimp-3.0.4-setup.exe`) of a program the store has
//! for Linux installs the Linux one and opens it: it is made for this
//! system, needs no Wine and Debian keeps it up to date. With the Linux one
//! already there, that opens. Opening the same installer again goes to the
//! Windows version, for who wants that one; and so it does by itself when
//! the Linux one could not be installed.

mod names;

use super::{Opener, FIREFOX, STARTING};
use crate::store::{self, CatalogApp};
use crate::sync::IrqLock;
use alloc::string::String;
use alloc::vec::Vec;

/// Installers whose Linux version was put forward already.
static OFFERED: IrqLock<Vec<String>> = IrqLock::new(Vec::new());
/// What the desktop is to open now ([`take_ready`]).
static READY: IrqLock<Vec<String>> = IrqLock::new(Vec::new());

const HAVE: &str = "C'è già la versione per Linux: apro quella. Per quella di Windows, riapri il file.";
const FETCH: &str = "C'è la versione per Linux, che qui va meglio: installo quella. Per quella di Windows, riapri il file.";
const OPEN: &str = "Firefox per Linux è già aperto. Per quello di Windows, riapri il file.";
const FAILED: &str = "La versione per Linux non si è installata: apro quella di Windows.";

/// The files to open since the last call.
pub fn take_ready() -> Vec<String> {
    let mut q = READY.lock();
    if q.is_empty() {
        return Vec::new();
    }
    core::mem::take(&mut *q)
}

/// The catalog's program with a window that `file` installs.
fn find(file: &str) -> Option<CatalogApp> {
    store::catalog().into_iter().find(|a| {
        a.platform == store::Platform::Linux
            && !a.runtime
            && !a.desktop.is_empty()
            && (names::is_for(file, &a.name) || a.windows.iter().any(|n| names::is_for(file, n)))
    })
}

/// What opening the Windows installer `path` does instead of running it,
/// when there is a Linux version of its program. None: run it.
pub fn instead(path: &str) -> Option<Opener> {
    // What Wine's programs have on their C: drive is theirs.
    if super::winapps::in_prefix(path) || OFFERED.lock().iter().any(|p| p == path) {
        return None;
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    if super::firefox_installed() && names::is_for(file, "Firefox") {
        OFFERED.lock().push(String::from(path));
        if super::firefox_open() {
            let icon = super::start_for(&super::real_path(FIREFOX)).icon.unwrap_or_else(|| String::from("window"));
            return Some(Opener::Tell(String::from("Firefox"), String::from(OPEN), icon));
        }
        return Some(open(FIREFOX));
    }
    let app = find(file)?;
    OFFERED.lock().push(String::from(path));
    if let Some(p) = store::installed(&app.id) {
        return Some(open(&p.program));
    }
    let icon = String::from("store");
    // Already on its way, from the store.
    if store::job(&app.id).is_some_and(|j| j.result.is_none()) {
        return Some(Opener::Tell(app.name, String::from(FETCH), icon));
    }
    let (name, windows) = (app.name.clone(), String::from(path));
    let spawned = crate::task::spawn("linuxver", move || {
        let next = match store::install_queued(&app, app.name.clone()) {
            Ok(()) => store::installed(&app.id).map(|p| p.program),
            Err(e) => {
                crate::warn!("store", "{}: {e}", app.id);
                None
            }
        };
        if next.is_none() {
            crate::gui::notify(&app.name, FAILED, "store");
        }
        READY.lock().push(next.unwrap_or(windows));
    });
    // Without the memory for it, the installer runs as it would.
    spawned.map(|_| Opener::Tell(name, String::from(FETCH), icon))
}

fn open(program: &str) -> Opener {
    let mut s = super::start_for(&super::real_path(program));
    s.note = Some(String::from(if s.note.is_some() { HAVE } else { STARTING }));
    Opener::Start(s)
}
