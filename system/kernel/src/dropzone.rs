//! Drop Zone: what the bar offers to do with files carried over it.
//!
//! Three actions: send them to the phone over Link, put them in a zip
//! archive beside them, take the text out of them (text files and PDFs)
//! onto the clipboard and into a `.txt` beside them. Each runs on a thread
//! of its own and tells how it went with a notification.
//!
//! The bar (`gui::desktop::shell`) only reads [`offers`] and calls [`run`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fs::{self, Path};

/// The biggest the files of one archive or one text may be, all together.
const MAX_BYTES: u64 = 512 * 1024 * 1024;
/// The most files one archive takes.
const MAX_FILES: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Phone,
    Compress,
    Text,
}

pub const ACTIONS: [Action; 3] = [Action::Phone, Action::Compress, Action::Text];

/// One of the bar's tiles: what it says, its symbol, and why it cannot be
/// done now (None when it can).
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub action: Action,
    pub label: &'static str,
    pub icon: &'static str,
    pub refused: Option<&'static str>,
}

fn ext(p: &Path) -> String {
    p.name().rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

/// A file whose text can be taken: a PDF, or one that reads as UTF-8.
fn has_text(p: &Path) -> bool {
    if fs::is_dir(p) {
        return false;
    }
    if ext(p) == "pdf" {
        return true;
    }
    let mut head = [0u8; 512];
    match fs::read_at(p, 0, &mut head) {
        Ok(n) => n > 0 && !head[..n].contains(&0) && core::str::from_utf8(&head[..n]).map_or_else(|e| e.valid_up_to() + 4 >= n, |_| true),
        Err(_) => false,
    }
}

/// The tiles for `paths`, in the bar's order.
pub fn offers(paths: &[String]) -> Vec<Offer> {
    let abs: Vec<Path> = paths.iter().filter_map(|p| fs::abs(p).ok()).collect();
    let files = abs.iter().filter(|p| !fs::is_dir(p)).count();
    ACTIONS
        .iter()
        .map(|&a| {
            let (label, icon, refused) = match a {
                Action::Phone => (
                    "Invia al telefono",
                    "phone",
                    if !crate::connect::enabled() {
                        Some("Link è spento")
                    } else if crate::connect::paired().is_empty() {
                        Some("Nessun telefono")
                    } else if files == 0 {
                        Some("Solo file, non cartelle")
                    } else {
                        None
                    },
                ),
                Action::Compress => ("Comprimi", "archive", if abs.is_empty() { Some("Niente da comprimere") } else { None }),
                Action::Text => ("Estrai testo", "file-text", if abs.iter().any(has_text) { None } else { Some("Nessun testo") }),
            };
            Offer { action: a, label, icon, refused }
        })
        .collect()
}

/// Does `action` on `paths`, on a thread of its own; a notification says
/// how it went.
pub fn run(action: Action, paths: Vec<String>) {
    crate::task::spawn("dropzone", move || {
        let (title, icon) = match action {
            Action::Phone => ("Link", "phone"),
            Action::Compress => ("Comprimi", "archive"),
            Action::Text => ("Estrai testo", "file-text"),
        };
        let body = match action {
            Action::Phone => send(&paths),
            Action::Compress => compress(&paths),
            Action::Text => text(&paths),
        };
        let body = body.unwrap_or_else(|e| e);
        crate::gui::notify(title, &body, icon);
        crate::dev::input::wake_gui_soon();
    });
}

fn send(paths: &[String]) -> Result<String, String> {
    let mut sent = 0;
    let mut last = Err(String::from("Nessun file da inviare."));
    for p in paths {
        let Ok(a) = fs::abs(p) else { continue };
        if fs::is_dir(&a) {
            continue;
        }
        match crate::connect::send_file(None, p) {
            Ok(()) => sent += 1,
            Err(e) => last = Err(format!("Non inviato: {e}.")),
        }
    }
    match sent {
        0 => last,
        1 => Ok(String::from("Il file va al telefono.")),
        n => Ok(format!("{n} file vanno al telefono.")),
    }
}

/// A name in `dir` like `name` that no file has yet: "Archivio.zip",
/// "Archivio 2.zip", ...
fn free_name(dir: &Path, stem: &str, ext: &str) -> Path {
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") };
        let p = dir.join(&name);
        if !fs::exists(&p) {
            return p;
        }
        n += 1;
    }
}

fn stem(p: &Path) -> String {
    let n = p.name();
    match n.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => String::from(s),
        _ => String::from(n),
    }
}

/// The files of `p` (itself, or what a folder holds, deep), named from
/// `base` inside the archive: (name, path or None for a folder).
fn gather(p: &Path, base: &str, out: &mut Vec<(String, Option<Path>)>, bytes: &mut u64) -> Result<(), String> {
    if out.len() >= MAX_FILES {
        return Err(String::from("Troppi file per un archivio."));
    }
    if fs::is_dir(p) {
        out.push((format!("{base}/"), None));
        let mut list = fs::list_dir(p).map_err(|_| format!("Non si legge {}.", p.name()))?;
        list.sort_by(|a, b| a.0.name.cmp(&b.0.name));
        for (e, st) in list {
            if st.kind == justfs::Kind::Link {
                continue;
            }
            gather(&p.join(&e.name), &format!("{base}/{}", e.name), out, bytes)?;
        }
    } else {
        *bytes += fs::stat(p).map(|s| s.size).unwrap_or(0);
        if *bytes > MAX_BYTES {
            return Err(String::from("Troppo grande per un archivio (oltre 512 MB)."));
        }
        out.push((String::from(base), Some(p.clone())));
    }
    Ok(())
}

fn compress(paths: &[String]) -> Result<String, String> {
    let abs: Vec<Path> = paths.iter().filter_map(|p| fs::abs(p).ok()).filter(fs::exists).collect();
    let first = abs.first().ok_or_else(|| String::from("Niente da comprimere."))?;
    let mut items = Vec::new();
    let mut bytes = 0;
    for p in &abs {
        gather(p, p.name(), &mut items, &mut bytes)?;
    }
    let mut data = Vec::with_capacity(items.len());
    for (name, p) in &items {
        let body = match p {
            Some(p) => fs::read_file(p).map_err(|_| format!("Non si legge {}.", p.name()))?,
            None => Vec::new(),
        };
        data.push((name.clone(), body));
    }
    let entries: Vec<justzip::NewEntry<'_>> = data.iter().map(|(n, d)| justzip::NewEntry { name: n, data: d, mode: 0 }).collect();
    let zip = justzip::zip(&entries);
    let dir = first.parent();
    let name = if abs.len() == 1 { stem(first) } else { String::from("Archivio") };
    let out = free_name(&dir, &name, "zip");
    fs::write_file(&out, &zip).map_err(|_| String::from("Non si scrive l'archivio qui."))?;
    Ok(format!("{}: {} → {}.", out.name(), crate::freeze::memory_text(bytes), crate::freeze::memory_text(zip.len() as u64)))
}

fn text(paths: &[String]) -> Result<String, String> {
    let abs: Vec<Path> = paths.iter().filter_map(|p| fs::abs(p).ok()).filter(has_text).collect();
    let first = abs.first().ok_or_else(|| String::from("Nessun testo in questi file."))?;
    let mut parts = Vec::new();
    let mut bytes = 0;
    for p in &abs {
        bytes += fs::stat(p).map(|s| s.size).unwrap_or(0);
        if bytes > MAX_BYTES {
            return Err(String::from("Troppo grande (oltre 512 MB)."));
        }
        let data = fs::read_file(p).map_err(|_| format!("Non si legge {}.", p.name()))?;
        let t = if ext(p) == "pdf" { justzip::pdf_text(&data) } else { Some(String::from_utf8_lossy(&data).into_owned()) };
        if let Some(t) = t.filter(|t| !t.trim().is_empty()) {
            parts.push(t);
        }
    }
    if parts.is_empty() {
        return Err(String::from("Nessun testo leggibile (forse è una scansione)."));
    }
    let all = parts.join("\n\n");
    crate::gui::set_clipboard(&all);
    let words = all.split_whitespace().count();
    // A PDF's text is also kept beside it; a text file already is text.
    if abs.iter().any(|p| ext(p) == "pdf") {
        let out = free_name(&first.parent(), &stem(first), "txt");
        fs::write_file(&out, all.as_bytes()).map_err(|_| String::from("Testo copiato, ma non si salva qui."))?;
        Ok(format!("{words} parole copiate negli appunti e in {}.", out.name()))
    } else {
        Ok(format!("{words} parole copiate negli appunti."))
    }
}
