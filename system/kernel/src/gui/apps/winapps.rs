//! Programs installed inside Wine's C: drive, for the launcher.
//!
//! When an installer makes a Start-menu shortcut, Wine's `winemenubuilder`
//! writes a `.desktop` file (and the program's icon as PNG files) under
//! `$HOME/.local/share/applications/wine` and `.../icons/hicolor`: that is
//! the source here, as Wine has parsed the shortcut and pulled the icon out
//! of the program. An entry only counts while the shortcut it names still
//! exists (an uninstaller removes it, `winemenubuilder` leaves its files).
//! Shortcuts on the Windows desktop (`users/*/Desktop/*.lnk`) are listed too,
//! with the generic icon when Wine made none. A click opens the shortcut
//! through Wine's `start` ([`super::for_file`]), so its folder and arguments
//! are Wine's.

use super::{Entry, Launch};
use crate::fs;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

/// A Windows program the launcher lists.
#[derive(Clone)]
pub struct Program {
    pub name: String,
    /// The icon as the desktop names pictures ("@sys:/…png"), or "window".
    pub icon: String,
    /// The shortcut (a Linux path on the system volume, "sys:/…").
    pub lnk: String,
    /// The name Wine gives the program's windows (`StartupWMClass`, the
    /// program's file name), when known.
    pub class: String,
    /// The folder it runs in (the `.desktop` file's `Path`, a Linux path),
    /// when Wine gave one: the uninstaller is looked for by it.
    pub dir: String,
    /// The `.desktop` file Wine made for it (empty for a shortcut on the
    /// Windows desktop).
    pub desktop: String,
}

/// Sizes of icon to look for, best first.
const SIZES: [&str; 5] = ["128x128", "256x256", "64x64", "48x48", "32x32"];

/// Entries that are not programs.
const NOISE: [&str; 14] = [
    "uninstall",
    "disinstall",
    "remove",
    "rimuovi",
    "readme",
    "leggimi",
    "manual",
    "help",
    "website",
    "sito web",
    "documentation",
    "licen",
    "release notes",
    "guida",
];

fn home() -> String {
    crate::linux::extra_env().iter().find_map(|v| v.strip_prefix("HOME=").map(String::from)).unwrap_or_else(|| String::from("/home"))
}

fn prefix() -> String {
    let dir = crate::linux::extra_env().iter().find_map(|v| v.strip_prefix("WINEPREFIX=").map(String::from));
    format!("sys:{}", dir.unwrap_or_else(|| format!("{}/.wine", home())))
}

/// Whether `path` is a shortcut in the Wine prefix (the launcher's way to
/// name a Windows program).
pub fn is_link(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".lnk") && path.starts_with(&prefix())
}

fn exists(path: &str) -> bool {
    fs::abs(path).is_ok_and(|p| fs::exists(&p))
}

/// A Windows path from an Exec line ("C:\\\\users\\\\a\\\\x.lnk", spaces as
/// "\\ ") to the Linux path of the file on the system volume.
fn link_path(exec: &str) -> Option<String> {
    let end = exec.rfind(".lnk")? + 4;
    let b = exec.as_bytes();
    let start = (0..end.saturating_sub(2)).find(|&i| b[i].is_ascii_alphabetic() && b[i + 1] == b':' && b[i + 2] == b'\\')?;
    let raw = &exec[start..end];
    // Runs of backslashes: one separator, or the escape of a space.
    let mut win = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            while chars.peek() == Some(&'\\') {
                chars.next();
            }
            win.push(if chars.peek() == Some(&' ') { ' ' } else { '\\' });
            if chars.peek() == Some(&' ') {
                chars.next();
            }
        } else {
            win.push(c);
        }
    }
    let (drive, rest) = win.split_at(2);
    let rest = rest.trim_start_matches('\\').replace('\\', "/");
    Some(if drive.eq_ignore_ascii_case("c:") {
        format!("{}/drive_c/{rest}", prefix())
    } else if drive.eq_ignore_ascii_case("z:") {
        format!("sys:/{rest}")
    } else {
        return None;
    })
}

fn noise(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    NOISE.iter().any(|w| n.contains(w))
}

/// The best PNG of an icon Wine made.
fn icon_file(icon: &str) -> Option<String> {
    let base = format!("sys:{}/.local/share/icons/hicolor", home());
    SIZES.iter().map(|s| format!("{base}/{s}/apps/{icon}.png")).find(|f| exists(f)).map(|f| format!("@{f}"))
}

fn walk(dir: &str, out: &mut Vec<String>, depth: u32) {
    let Some(list) = fs::abs(dir).ok().and_then(|p| fs::list_dir(&p).ok()) else { return };
    for (e, s) in list {
        let path = format!("{dir}/{}", e.name);
        if s.kind == justfs::Kind::Dir && depth < 5 {
            walk(&path, out, depth + 1);
        } else if e.name.ends_with(".desktop") {
            out.push(path);
        }
    }
}

/// The programs Wine's shortcuts lead to.
pub fn programs() -> Vec<Program> {
    let mut v: Vec<Program> = Vec::new();
    let mut files = Vec::new();
    walk(&format!("sys:{}/.local/share/applications/wine", home()), &mut files, 0);
    for f in files {
        let Some(text) = fs::abs(&f).ok().and_then(|p| fs::read_file(&p).ok()) else { continue };
        let text = String::from_utf8_lossy(&text);
        let (mut name, mut exec, mut icon, mut class, mut dir) = (String::new(), String::new(), String::new(), String::new(), String::new());
        let mut hidden = false;
        let mut main = false;
        for line in text.lines() {
            if line.starts_with('[') {
                main = line.trim() == "[Desktop Entry]";
            } else if let (true, Some((k, val))) = (main, line.split_once('=')) {
                match k.trim() {
                    "Name" => name = val.trim().into(),
                    "Exec" => exec = val.trim().into(),
                    "Icon" => icon = val.trim().into(),
                    "StartupWMClass" => class = val.trim().into(),
                    "Path" => dir = val.trim().into(),
                    "NoDisplay" | "Hidden" if val.trim() == "true" => hidden = true,
                    _ => {}
                }
            }
        }
        let Some(lnk) = link_path(&exec) else { continue };
        if hidden || name.is_empty() || noise(&name) || !exists(&lnk) || v.iter().any(|p| p.lnk == lnk) {
            continue;
        }
        let icon = icon_file(&icon).unwrap_or_else(|| String::from("window"));
        v.push(Program { name, icon, lnk, class, dir, desktop: f });
    }
    // Shortcuts on the Windows desktop that Wine made no entry for.
    let users = format!("{}/drive_c/users", prefix());
    if let Some(list) = fs::abs(&users).ok().and_then(|p| fs::list_dir(&p).ok()) {
        for (u, _) in list {
            let desk = format!("{users}/{}/Desktop", u.name);
            for (e, s) in fs::abs(&desk).ok().and_then(|p| fs::list_dir(&p).ok()).unwrap_or_default() {
                let stem = e.name.strip_suffix(".lnk").unwrap_or("");
                let lnk = format!("{desk}/{}", e.name);
                if s.kind == justfs::Kind::File && !stem.is_empty() && !noise(stem) && !v.iter().any(|p| p.lnk == lnk || p.name == stem) {
                    v.push(Program { name: String::from(stem), icon: String::from("window"), lnk, class: String::new(), dir: String::new(), desktop: String::new() });
                }
            }
        }
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// The launcher entries.
pub fn entries() -> Vec<Entry> {
    programs().into_iter().map(|p| Entry { name: p.name, icon: p.icon, launch: Launch::Spawn(p.lnk), group: String::from("Windows") }).collect()
}

pub fn find(lnk: &str) -> Option<Program> {
    programs().into_iter().find(|p| p.lnk == lnk)
}

/// The icon for the window of a Windows program by the name its window
/// class has (its file name, "steam.exe").
pub fn icon_for_class(class: &str) -> Option<String> {
    programs().into_iter().find(|p| !p.class.is_empty() && p.class.eq_ignore_ascii_case(class) && p.icon != "window").map(|p| p.icon)
}

/// The name and icon of a Windows program by its window class, as the
/// launcher shows it ("Blocco note"), for the sandbox's questions.
pub fn face_for_class(class: &str) -> Option<(String, String)> {
    programs().into_iter().find(|p| !p.class.is_empty() && p.class.eq_ignore_ascii_case(class)).map(|p| (p.name, p.icon))
}

// ----------------------------------------------------------------------------
// Uninstalling

/// How a program is taken away: Wine's loader with these arguments.
pub struct Uninstall {
    /// What Wine runs: a Windows command line (the program's own
    /// uninstaller, `MsiExec.exe /X{…}`) or a shortcut through `start`.
    pub args: String,
}

/// A program as Windows lists it in "Programs and Features" (the registry's
/// `…\CurrentVersion\Uninstall` keys, in Wine's `system.reg`).
struct Installed {
    name: String,
    command: String,
    location: String,
}

/// A value of `system.reg` as text: `"…"` with `\\` and `\"` escaped, or
/// `str(2):"…"` (an expandable string).
fn reg_string(raw: &str) -> Option<String> {
    let raw = raw.strip_prefix("str(2):").unwrap_or(raw);
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('0') => break,
                Some(e) => out.push(e),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// The programs Windows would list for uninstalling, from Wine's registry
/// (the 64-bit and the 32-bit view).
fn installed() -> Vec<Installed> {
    let Some(text) = fs::abs(&format!("{}/system.reg", prefix())).ok().and_then(|p| fs::read_file(&p).ok()) else { return Vec::new() };
    let text = String::from_utf8_lossy(&text);
    let mut out = Vec::new();
    let mut cur: Option<Installed> = None;
    let mut hidden = false;
    let flush = |cur: &mut Option<Installed>, hidden: bool, out: &mut Vec<Installed>| {
        if let Some(i) = cur.take() {
            if !hidden && !i.name.is_empty() && !i.command.is_empty() {
                out.push(i);
            }
        }
    };
    for line in text.lines() {
        if line.starts_with('[') {
            flush(&mut cur, hidden, &mut out);
            hidden = false;
            let key = line.split(']').next().unwrap_or("").to_ascii_lowercase();
            if key.contains("\\\\currentversion\\\\uninstall\\\\") {
                cur = Some(Installed { name: String::new(), command: String::new(), location: String::new() });
            }
            continue;
        }
        let Some(i) = cur.as_mut() else { continue };
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "\"DisplayName\"" => i.name = reg_string(v).unwrap_or_default(),
            "\"UninstallString\"" => i.command = reg_string(v).unwrap_or_default(),
            "\"InstallLocation\"" => i.location = reg_string(v).unwrap_or_default(),
            // Updates and parts of something else, which Windows hides too.
            "\"SystemComponent\"" if v == "dword:00000001" => hidden = true,
            "\"ParentKeyName\"" => hidden = true,
            _ => {}
        }
    }
    flush(&mut cur, hidden, &mut out);
    out
}

/// A name for comparing: letters and digits, lower case, one space between
/// words; the version and the architecture at the end are left out
/// ("7-Zip 23.01 (x64)" is "7 zip").
fn plain(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for w in name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        words.push(w.to_lowercase());
    }
    while words.last().is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()) || matches!(w.as_str(), "x64" | "x86" | "64" | "32" | "bit" | "version")) {
        words.pop();
    }
    words.join(" ")
}

/// A Windows path ("C:\\Program Files\\X", maybe in quotes, maybe a file in
/// it) as Wine's Linux path in the prefix, lower case, for comparing.
fn win_dir(path: &str) -> Option<String> {
    let p = path.trim().trim_start_matches('"');
    let b = p.as_bytes();
    if b.len() < 3 || b[1] != b':' || !b[0].eq_ignore_ascii_case(&b'c') {
        return None;
    }
    let rest = p[2..].split('"').next().unwrap_or("").replace('\\', "/");
    Some(format!("drive_c{}", rest.trim_end_matches('/')).to_ascii_lowercase())
}

/// The folder of a `.desktop` file's `Path` in the same form as [`win_dir`]
/// ("/home/u/.wine/dosdevices/c:/Program Files/X" is "drive_c/program files/x").
fn unix_dir(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let at = lower.find("/dosdevices/c:").map(|i| i + "/dosdevices/c:".len()).or_else(|| lower.find("/drive_c").map(|i| i + "/drive_c".len()))?;
    Some(format!("drive_c{}", lower[at..].trim_end_matches('/')))
}

/// How to uninstall the program of shortcut `lnk`: the uninstaller's
/// shortcut beside it in the Start menu, else its entry in the registry
/// (by the folder it is in, else by its name). None when nothing says.
pub fn uninstaller(lnk: &str) -> Option<Uninstall> {
    let prog = find(lnk)?;
    // "Uninstall X" in the same Start-menu folder.
    if let Some(folder) = prog.desktop.rsplit_once('/').map(|(d, _)| d) {
        let list = fs::abs(folder).ok().and_then(|p| fs::list_dir(&p).ok()).unwrap_or_default();
        for (e, _) in list {
            if !e.name.ends_with(".desktop") {
                continue;
            }
            let Some(text) = fs::abs(&format!("{folder}/{}", e.name)).ok().and_then(|p| fs::read_file(&p).ok()) else { continue };
            let text = String::from_utf8_lossy(&text);
            let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k).map(|v| String::from(v.trim())));
            let (Some(name), Some(exec)) = (field("Name="), field("Exec=")) else { continue };
            let n = name.to_ascii_lowercase();
            if ["uninstall", "disinstall", "rimuovi", "remove"].iter().any(|w| n.contains(w)) {
                if let Some(u) = link_path(&exec).filter(|p| exists(p)) {
                    let unix = u.strip_prefix("sys:").unwrap_or(&u);
                    return Some(Uninstall { args: format!("start /wait /unix \"{unix}\"") });
                }
            }
        }
    }
    let list = installed();
    // By folder: where it runs is where it was installed, or under it.
    if let Some(dir) = unix_dir(&prog.dir) {
        let by_dir = list.iter().find(|i| {
            let loc = win_dir(&i.location).filter(|l| l.len() > "drive_c/".len());
            let cmd = win_dir(&i.command).and_then(|c| c.rsplit_once('/').map(|(d, _)| String::from(d))).filter(|d| d.len() > "drive_c/program files".len());
            [loc, cmd].into_iter().flatten().any(|d| dir == d || dir.starts_with(&format!("{d}/")))
        });
        if let Some(i) = by_dir {
            return Some(Uninstall { args: i.command.clone() });
        }
    }
    // By name: "7-Zip File Manager" is part of "7-Zip 23.01 (x64)".
    let name = plain(&prog.name);
    list.iter()
        .filter(|i| {
            let other = plain(&i.name);
            !other.is_empty() && (other == name || name.starts_with(&format!("{other} ")) || other.starts_with(&format!("{name} ")))
        })
        .max_by_key(|i| plain(&i.name).len())
        .map(|i| Uninstall { args: i.command.clone() })
}

// ----------------------------------------------------------------------------
// File kinds

/// A Windows program that opens a kind of file: what Wine's menu builder
/// wrote when the program registered the extension
/// (`wine-extension-<ext>.desktop`).
pub struct FileOpener {
    /// The kind's name as the program gave it ("7-Zip.7z" when it gave
    /// none).
    pub name: String,
    /// The kind's ProgID, for `start /ProgIDOpen`.
    pub progid: String,
}

/// The Windows programs that open the file at `path`, by its extension.
pub fn file_openers(path: &str) -> Vec<FileOpener> {
    let file = path.rsplit('/').next().unwrap_or(path);
    let Some(ext) = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) else { return Vec::new() };
    if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Vec::new();
    }
    let at = format!("sys:{}/.local/share/applications/wine-extension-{ext}.desktop", home());
    let Some(text) = fs::abs(&at).ok().and_then(|p| fs::read_file(&p).ok()) else { return Vec::new() };
    let text = String::from_utf8_lossy(&text);
    let (mut name, mut exec) = (String::new(), String::new());
    let mut main = false;
    for line in text.lines() {
        if line.starts_with('[') {
            main = line.trim() == "[Desktop Entry]";
        } else if main {
            if let Some(v) = line.strip_prefix("Name=") {
                name = String::from(v.trim());
            } else if let Some(v) = line.strip_prefix("Exec=") {
                exec = String::from(v.trim());
            }
        }
    }
    // `env WINEPREFIX="…" wine start /ProgIDOpen <progid> %f`
    let lower = exec.to_ascii_lowercase();
    let Some(at) = lower.find("/progidopen ") else { return Vec::new() };
    let rest = exec[at + "/progidopen ".len()..].trim_start();
    let progid: String = rest.split_whitespace().next().unwrap_or("").trim_matches('"').into();
    if progid.is_empty() || progid.starts_with('%') {
        return Vec::new();
    }
    if name.is_empty() {
        name = progid.clone();
    }
    alloc::vec![FileOpener { name, progid }]
}

// ----------------------------------------------------------------------------
// New programs

/// The shortcuts already announced; None until the first look.
static KNOWN: crate::sync::IrqLock<Option<Vec<String>>> = crate::sync::IrqLock::new(None);
static WATCHING: AtomicBool = AtomicBool::new(false);

/// Notifies about programs that are new since the last look (the first look
/// only remembers what is there). Returns their names.
pub fn announce() -> Vec<String> {
    let now = programs();
    let mut known = KNOWN.lock();
    let fresh: Vec<&Program> = match known.as_ref() {
        Some(k) => now.iter().filter(|p| !k.contains(&p.lnk)).collect(),
        None => Vec::new(),
    };
    let names: Vec<String> = fresh.iter().map(|p| p.name.clone()).collect();
    let icons: Vec<String> = fresh.iter().map(|p| p.icon.clone()).collect();
    *known = Some(now.iter().map(|p| p.lnk.clone()).collect());
    drop(known);
    for (n, i) in names.iter().zip(icons.iter()) {
        crate::gui::notify(&format!("«{n}» è installato"), "Lo trovi nel launcher.", i);
    }
    names
}

/// Starts looking, while Windows programs run, for programs an installer
/// makes: a notification for each new one.
pub fn watch() {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    announce();
    let started = crate::task::spawn("winwatch", || {
        let mut idle = 0;
        loop {
            crate::task::sleep_ms(4000);
            // Shortcuts come while the installer is still going: let it
            // finish what it is writing.
            let before = programs().len();
            crate::task::sleep_ms(3000);
            if programs().len() == before {
                announce();
            }
            if crate::user::processes().iter().any(|p| p.name.starts_with("wine")) {
                idle = 0;
            } else {
                idle += 1;
                if idle > 15 {
                    break;
                }
            }
        }
        announce();
        WATCHING.store(false, Ordering::SeqCst);
    });
    if started.is_none() {
        WATCHING.store(false, Ordering::SeqCst);
    }
}
