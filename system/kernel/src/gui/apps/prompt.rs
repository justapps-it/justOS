//! Dialogs the system shows for programs, outside them: may this app have a
//! permission ([`crate::sandbox`]), and the file picker that hands an app
//! the file the user chooses (`PICK_FILE`). Each is a small window of its
//! own over the window of the program that asked, which waits for the
//! answer.
//!
//! The permission question is not a window: the dynamic bar becomes it
//! (see `desktop::shell`), as on a phone: the app's icon beside the
//! permission's symbol, the question ("Consentire a Disegno di usare la
//! fotocamera?") and three buttons, "Non consentire", "Solo questa volta"
//! and "Consenti". [`question`] gives it to the bar, [`answer_question`]
//! takes the answer.

use super::picker::{Picked, Picker};
use crate::dev::input::KeyEvent;
use crate::gui::gfx::{Canvas, Rect};
use crate::gui::wm::{Action, App};
use crate::sandbox::Choice;
use crate::sync::{IrqLock, Mutex};
use crate::task::WaitQueue;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

enum Ask {
    /// May `app` have `perm`? `pids`: the asking process and the ones it
    /// came from, whose window the popup goes over.
    Permission { app: crate::sandbox::App, perm: String, pids: Vec<u32> },
    Pick { app: String, save: bool, name: String },
}

enum Answer {
    Chose(Choice),
    Path(String),
    /// Closed, or the program stopped.
    Cancel,
}

struct Request {
    ask: Ask,
    answer: Option<Answer>,
    /// The answer was taken (or the asker gave up): the window goes.
    done: bool,
}

type Shared = Arc<Mutex<Request>>;

/// Dialogs for the desktop to open.
static NEW: IrqLock<Vec<Shared>> = IrqLock::new(Vec::new());
static ANSWERED: WaitQueue = WaitQueue::new();
/// The permission questions waiting for an answer, for [`pending`].
static OPEN: IrqLock<Vec<Shared>> = IrqLock::new(Vec::new());

/// Shows the dialog and waits for the answer.
fn ask(req: Shared) -> Answer {
    // A question asked for a process (through `just.permissions`, by a
    // thread of the kernel) goes when that process ends.
    let asker = match &req.lock().ask {
        Ask::Permission { pids, .. } => pids.first().copied().filter(|p| *p != 0),
        Ask::Pick { .. } => None,
    };
    NEW.lock().push(req.clone());
    crate::dev::input::wake_gui_soon();
    loop {
        let got = ANSWERED.wait_for_timeout(100, || {
            let mut r = req.lock();
            r.answer.take().map(|a| {
                r.done = true;
                a
            })
        });
        if let Some(a) = got {
            return a;
        }
        if crate::user::kill_requested() || asker.is_some_and(|p| !crate::user::alive(p)) {
            req.lock().done = true;
            return Answer::Cancel;
        }
    }
}

/// Asks whether `app` may have `perm`, over the window of one of `pids`.
pub fn permission(app: &crate::sandbox::App, perm: &str, pids: &[u32]) -> Choice {
    let req = Arc::new(Mutex::new(Request {
        ask: Ask::Permission { app: app.clone(), perm: String::from(perm), pids: pids.to_vec() },
        answer: None,
        done: false,
    }));
    OPEN.lock().push(req.clone());
    let answer = ask(req.clone());
    OPEN.lock().retain(|r| !Arc::ptr_eq(r, &req));
    match answer {
        Answer::Chose(c) => c,
        _ => Choice::Dismiss,
    }
}

/// The permission question on the screen, if one is: the app's id and
/// name, and the permission. For `sandbox test`, which answers it as the
/// user would ([`answer`]).
pub fn pending() -> Option<(String, String, String)> {
    let open: Vec<Shared> = OPEN.lock().clone();
    open.iter().find_map(|r| {
        let r = r.lock();
        match &r.ask {
            Ask::Permission { app, perm, .. } if r.answer.is_none() && !r.done => Some((app.id.clone(), app.name.clone(), perm.clone())),
            _ => None,
        }
    })
}

/// A permission question as the bar shows it.
#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    /// Which one it is (for [`answer_question`]).
    pub key: usize,
    /// The app's icon, the permission, the question and the line under it.
    pub icon: String,
    pub perm: String,
    pub text: String,
    pub detail: String,
}

/// The first permission question waiting for an answer.
pub fn question() -> Option<Question> {
    let open: Vec<Shared> = OPEN.lock().clone();
    open.iter().find_map(|req| {
        let r = req.lock();
        match &r.ask {
            Ask::Permission { app, perm, .. } if r.answer.is_none() && !r.done => Some(Question {
                key: Arc::as_ptr(req) as *const () as usize,
                icon: app.icon.clone(),
                perm: perm.clone(),
                text: crate::sandbox::question(&app.name, perm),
                detail: String::from(crate::sandbox::detail(perm)),
            }),
            _ => None,
        }
    })
}

/// Answers question `key` (a click on one of the bar's buttons). False if
/// it is no longer waiting.
pub fn answer_question(key: usize, choice: Choice) -> bool {
    let open: Vec<Shared> = OPEN.lock().clone();
    let Some(req) = open.iter().find(|r| Arc::as_ptr(r) as *const () as usize == key) else { return false };
    let mut r = req.lock();
    if r.answer.is_some() || r.done {
        return false;
    }
    r.answer = Some(Answer::Chose(choice));
    drop(r);
    ANSWERED.notify_all();
    true
}

/// The Lucide symbol of a permission, on the white tile beside the app's
/// icon.
pub fn symbol(perm: &str) -> &'static str {
    match perm {
        "camera" => "camera",
        "microphone" => "mic",
        "location" => "map-pin",
        "network" => "globe",
        "bluetooth" => "bt",
        "notifications" => "bell",
        p if p.ends_with(':') => "hard-drive",
        _ => "folder",
    }
}

/// Answers the permission question on the screen as a click on one of its
/// buttons would. False if there is none.
pub fn answer(choice: Choice) -> bool {
    let open: Vec<Shared> = OPEN.lock().clone();
    let Some(req) = open.iter().find(|r| {
        let r = r.lock();
        r.answer.is_none() && !r.done
    }) else {
        return false;
    };
    let mut r = req.lock();
    if r.answer.is_some() || r.done {
        return false;
    }
    r.answer = Some(Answer::Chose(choice));
    drop(r);
    ANSWERED.notify_all();
    true
}

pub fn pick(app: &str, save: bool, name: &str) -> Option<String> {
    let req = Arc::new(Mutex::new(Request { ask: Ask::Pick { app: String::from(app), save, name: String::from(name) }, answer: None, done: false }));
    match ask(req) {
        Answer::Path(p) => Some(p),
        _ => None,
    }
}

pub fn take_new() -> Vec<Box<dyn App>> {
    let list = core::mem::take(&mut *NEW.lock());
    list.into_iter()
        .filter_map(|req| {
            // A permission question goes to the bar (see `question`).
            let picker = match &req.lock().ask {
                Ask::Pick { save: true, name, .. } => Picker::save("sys:/home/Documenti", name),
                Ask::Pick { save: false, .. } => Picker::open("sys:/home/Documenti", &[]),
                Ask::Permission { .. } => return None,
            };
            Some(Box::new(Prompt { req, picker }) as Box<dyn App>)
        })
        .collect()
}

/// The file picker's window.
struct Prompt {
    req: Shared,
    picker: Picker,
}

impl Prompt {
    fn answer(&self, a: Answer) {
        let mut r = self.req.lock();
        if r.answer.is_none() && !r.done {
            r.answer = Some(a);
        }
        drop(r);
        ANSWERED.notify_all();
    }

    fn picked(&mut self, p: Picked) -> Action {
        match p {
            Picked::Nothing => return Action::Redraw,
            Picked::Cancel => self.answer(Answer::Cancel),
            Picked::Open(path) | Picked::Save(path) => self.answer(Answer::Path(path)),
        }
        Action::Redraw
    }
}

impl App for Prompt {
    fn title(&self) -> String {
        match &self.req.lock().ask {
            Ask::Pick { app, save: true, .. } => format!("{app}: salva"),
            Ask::Pick { app, .. } => format!("{app}: apri"),
            Ask::Permission { .. } => String::from("Privacy"),
        }
    }

    fn icon(&self) -> &str {
        "settings"
    }

    fn kind(&self) -> &'static str {
        "prompt"
    }

    fn size(&self) -> (i32, i32) {
        (600, 410)
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, _focused: bool) {
        self.picker.draw(c, area);
    }

    fn press(&mut self, x: i32, y: i32, double: bool, area: Rect) -> Action {
        let got = self.picker.press(area.x + x, area.y + y, double, area);
        self.picked(got)
    }

    fn hover(&mut self, at: Option<(i32, i32)>, area: Rect) -> bool {
        self.picker.hover(at.map(|(x, y)| (area.x + x, area.y + y)), area)
    }

    fn key(&mut self, ev: KeyEvent) -> Action {
        let got = self.picker.key(ev);
        self.picked(got)
    }

    fn scroll(&mut self, lines: i32) -> bool {
        self.picker.scroll(lines)
    }

    fn close(&mut self) {
        self.answer(Answer::Cancel);
    }

    fn alive(&self) -> bool {
        let r = self.req.lock();
        r.answer.is_none() && !r.done
    }
}
