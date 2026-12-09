//! Where a program's `print` goes and `input` reads from.
//!
//! Started from a terminal (`justscript prog.as`, or `prog.as`) the
//! program writes there. Opened from Files (or the desktop) it has no
//! terminal (`justscript --window prog.as`):
//! the first line it prints opens an output window in just UI, which shows
//! what it writes as it runs and asks for the lines it reads; when the
//! program ends without a view the window stays until the user closes it.
//! Once the program's view is open, what it prints goes to the system's
//! console only.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use justgfx::{Canvas, Font, Rect};
use justkit::color::*;
use justkit::{Field, FieldKind, Kit, Symbols};
use justui::{Event, Key, Window};

/// How a program ended, for the output window's last line.
pub enum Status {
    Done(i32),
    Failed(String),
}

pub struct Console {
    /// Whether output goes to a window (no terminal).
    pub gui: bool,
    pub title: String,
    pub lines: Vec<String>,
    win: Option<Window>,
    /// The program's view is open: printing goes to the system console.
    pub view_open: bool,
    /// The line being typed, while the program reads one.
    input: Option<String>,
    prompt: String,
    status: Option<Status>,
}

/// The symbols atlas, read once.
pub fn symbols() -> Option<&'static Symbols> {
    static mut SYMBOLS: Option<Option<&'static Symbols>> = None;
    // SAFETY: programs have a single thread.
    unsafe {
        if let Some(s) = SYMBOLS {
            return s;
        }
        let s = justrt::fs::read("sys:/system/gui/symbols.bin").ok().and_then(|d| Symbols::parse(&d)).map(|s| &*Box::leak(Box::new(s)));
        SYMBOLS = Some(s);
        s
    }
}

impl Console {
    pub fn new(gui: bool, title: &str) -> Console {
        Console {
            gui,
            title: title.to_string(),
            lines: Vec::new(),
            win: None,
            view_open: false,
            input: None,
            prompt: String::new(),
            status: None,
        }
    }

    pub fn print(&mut self, text: &str) {
        justrt::println!("{text}");
        if !self.gui || self.view_open {
            return;
        }
        self.lines.extend(text.split('\n').map(String::from));
        if self.open() {
            self.draw();
            self.pump(0);
        }
    }

    pub fn read_line(&mut self, prompt: Option<&str>) -> Option<String> {
        if !self.gui {
            if let Some(p) = prompt {
                justrt::print!("{p}");
            }
            return justrt::console::read_line();
        }
        if self.view_open || !self.open() {
            return None;
        }
        self.prompt = prompt.unwrap_or("").to_string();
        self.input = Some(String::new());
        loop {
            self.draw();
            let win = self.win.as_mut()?;
            match win.wait() {
                Event::Close => justrt::process::exit(0),
                Event::Key(k) => {
                    let line = self.input.as_mut()?;
                    match k.key {
                        Key::Enter => {
                            let done = core::mem::take(line);
                            self.input = None;
                            self.lines.push(alloc::format!("{}{done}", self.prompt));
                            self.draw();
                            return Some(done);
                        }
                        Key::Backspace => {
                            line.pop();
                        }
                        Key::Char(c) if !k.ctrl && !k.alt => line.push(c),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    /// The program ended without a view: show how, and wait until the
    /// window is closed (it opens now if something is to be said).
    pub fn finish(&mut self, status: Status) {
        if !self.gui {
            if let Status::Failed(e) = &status {
                justrt::eprintln!("{e}");
            }
            return;
        }
        let quiet = matches!(status, Status::Done(0)) && self.lines.is_empty() && self.win.is_none();
        self.status = Some(status);
        if quiet || !self.open() {
            return;
        }
        loop {
            self.draw();
            let Some(win) = self.win.as_mut() else { return };
            match win.wait() {
                Event::Close => return,
                Event::Key(k) if matches!(k.key, Key::Escape | Key::Enter) => return,
                _ => {}
            }
        }
    }

    /// The view is about to open: the output window goes.
    pub fn close(&mut self) {
        self.view_open = true;
        self.win = None;
    }

    fn open(&mut self) -> bool {
        if self.win.is_none() {
            let title = alloc::format!("{} — output", self.title);
            self.win = Window::with_flags(&title, 640, 440, justui::RESIZABLE).ok();
        }
        self.win.is_some()
    }

    /// Looks at the window's events without waiting (a program that prints
    /// in a loop can still be closed).
    fn pump(&mut self, ms: u64) {
        let Some(win) = self.win.as_mut() else { return };
        while let Some(ev) = win.event(ms.max(1)) {
            match ev {
                Event::Close => justrt::process::exit(0),
                Event::Resize { .. } => {
                    self.draw();
                    break;
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self) {
        let Some(win) = self.win.as_mut() else { return };
        let kit = Kit::new(win.fonts, symbols());
        let c: &mut Canvas = &mut win.canvas;
        c.px.fill(0);
        c.reset_clip();
        // Straight on the window's pane (the frame has the one line round it).
        let inner = c.bounds().grow(-24);
        // Header: the program and what this is.
        kit.text(c, Font::Strong20, inner.x, inner.y, &self.title, TEXT);
        let sub_y = inner.y + kit.line(Font::Strong20) + 2;
        kit.text(c, Font::Body, inner.x, sub_y, "Output del programma", MUTED);
        let mut top = sub_y + kit.line(Font::Body) + 16;
        kit.hline(c, inner.x, top - 8, inner.w, white(8));
        // The bottom: the line being typed, or how the program ended.
        let mut bottom = inner.bottom();
        match (&self.input, &self.status) {
            (Some(line), _) => {
                let h = kit.field_height(FieldKind::Input, 1);
                let r = Rect::new(inner.x, bottom - h, inner.w, h);
                let placeholder = if self.prompt.is_empty() { "Scrivi e premi Invio" } else { self.prompt.as_str() };
                let f = Field {
                    text: line,
                    placeholder,
                    focused: true,
                    caret: true,
                    icon: justkit::icon("chevron-right"),
                    lines: 1,
                    ..Field::default()
                };
                kit.field(c, r, &f);
                bottom = r.y - 12;
            }
            (None, Some(status)) => {
                let (tone, title, body) = match status {
                    Status::Done(0) => ("success", "Programma terminato", None),
                    Status::Done(code) => ("warning", "Programma terminato", Some(alloc::format!("Codice di uscita {code}"))),
                    Status::Failed(e) => ("danger", "Il programma si è fermato", Some(e.clone())),
                };
                let h = kit.alert_height(inner.w, tone, None, title, body.as_deref());
                let r = Rect::new(inner.x, bottom - h, inner.w, h);
                kit.alert(c, r, tone, None, title, body.as_deref());
                bottom = r.y - 12;
            }
            _ => {}
        }
        // The lines, the last ones in sight.
        let f = Font::Mono;
        let line_h = kit.line(f);
        let room = ((bottom - top) / line_h).max(0) as usize;
        let mut wrapped: Vec<String> = Vec::new();
        for l in &self.lines {
            if l.is_empty() {
                wrapped.push(String::new());
            } else {
                wrapped.extend(kit.wrap(f, l, inner.w));
            }
        }
        let skip = wrapped.len().saturating_sub(room);
        let old = c.clip();
        c.set_clip(Rect::new(inner.x, top, inner.w, (bottom - top).max(0)));
        for l in &wrapped[skip..] {
            kit.text(c, f, inner.x, top, l, DIM);
            top += line_h;
        }
        c.set_clip(old);
        win.present();
    }
}
