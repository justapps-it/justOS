//! The compositor's side of the bridge to the desktop ([`justdk::wlbridge`]):
//! windows opened, drawn and changed with ioctls, and what happens to them
//! read back and handed to the client that owns each.

use crate::sys;
use justdk::wlbridge::{self as wb, Event};
use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::sync::{Arc, Mutex, OnceLock};

/// What happened to a window, for its client's thread.
pub enum Input {
    Motion(i32, i32),
    Button(u32, bool),
    Leave,
    /// A key (`key_code` with `MOD_*` bits), and the modifiers held now.
    Key(u64, u64),
    /// Wheel lines (down positive), horizontal columns (right positive).
    Scroll(i32, i32),
    Resize(i32, i32),
    /// The focus came or went; the modifiers held.
    Focus(bool, u64),
    Drawn,
    Close,
    /// The pointer, locked, moved by (dx, dy) units.
    Relative(i32, i32),
    /// The window, minimised, came back.
    Restore,
    /// Its content is at (x, y) of the screen now; the last move of the
    /// client's own that counts in it.
    Moved(i32, i32, u32),
    /// A press beside the window while a menu of its is open.
    Cancel,
    /// Files are carried over it, at (x, y), or let go, or gone
    /// (`wb::DROP_*`).
    Drop(i32, i32, u64),
    /// A press on a tray icon: the button, how many in a row, and where on
    /// the screen.
    Tray(u32, u32, i32, i32),
}

/// Input of all the windows of one client: the dispatcher fills it and
/// pokes the client's thread awake.
pub struct Inbox {
    queue: Mutex<VecDeque<(u32, Input)>>,
    /// What others want of the client's selection: the type, and where to.
    asks: Mutex<Vec<(String, OwnedFd)>>,
    wake: OwnedFd,
    pub woken: OwnedFd,
}

impl Inbox {
    pub fn new() -> std::io::Result<Arc<Inbox>> {
        let (r, w) = sys::pipe()?;
        Ok(Arc::new(Inbox { queue: Mutex::new(VecDeque::new()), asks: Mutex::new(Vec::new()), wake: w, woken: r }))
    }

    fn push(&self, id: u32, ev: Input) {
        {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            // Moves pile up: keep only the latest.
            if let (Input::Motion(..), Some((last_id, last @ Input::Motion(..)))) = (&ev, q.back_mut()) {
                if *last_id == id {
                    *last = ev;
                    return;
                }
            }
            if q.len() < 512 {
                q.push_back((id, ev));
            }
        }
        sys::poke(self.wake.as_raw_fd());
    }

    pub fn take(&self) -> VecDeque<(u32, Input)> {
        sys::drain(self.woken.as_raw_fd());
        core::mem::take(&mut *self.queue.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Asks the client for its selection as `mime`, written to `to`. One
    /// that does not answer keeps a few asks; the others get nothing.
    pub fn ask(&self, mime: String, to: OwnedFd) {
        {
            let mut a = self.asks.lock().unwrap_or_else(|e| e.into_inner());
            if a.len() < 32 {
                a.push((mime, to));
            }
        }
        sys::poke(self.wake.as_raw_fd());
    }

    pub fn take_asks(&self) -> Vec<(String, OwnedFd)> {
        core::mem::take(&mut *self.asks.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

pub struct Bridge {
    dev: File,
    /// Each window's client and toplevel surface (a sheet's surface, a
    /// tray icon's object).
    owners: Mutex<BTreeMap<u64, (std::sync::Weak<Inbox>, u32)>>,
}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();

/// Opens the device and starts reading it.
pub fn open() -> std::io::Result<()> {
    let dev = std::fs::OpenOptions::new().read(true).write(true).open(wb::DEVICE)?;
    let _ = BRIDGE.set(Bridge { dev, owners: Mutex::new(BTreeMap::new()) });
    std::thread::Builder::new().name("justwl-events".into()).spawn(dispatch)?;
    Ok(())
}

fn get() -> &'static Bridge {
    BRIDGE.get().expect("bridge not open")
}

fn fd() -> RawFd {
    get().dev.as_raw_fd()
}

#[cfg(not(test))]
fn call(req: u64, w: &mut [u64; 8]) -> i64 {
    sys::ioctl8(fd(), req, w)
}

/// The bridge of the tests, to a desktop that keeps what it was asked.
#[cfg(test)]
pub fn open_test() {
    BRIDGE.get_or_init(|| Bridge { dev: File::open("/dev/null").unwrap(), owners: Mutex::new(BTreeMap::new()) });
}

#[cfg(test)]
thread_local! {
    static CALLS: std::cell::RefCell<Vec<(u64, [u64; 8])>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the desktop of this test was asked so far.
#[cfg(test)]
pub fn calls() -> Vec<(u64, [u64; 8])> {
    CALLS.with_borrow(|c| c.clone())
}

/// The tests' desktop: a monitor of 1280 x 800; windows get the handles 1,
/// 2..., sheets and icons 101, 102...
#[cfg(test)]
fn call(req: u64, w: &mut [u64; 8]) -> i64 {
    let mut calls = calls();
    calls.push((req, *w));
    CALLS.with_borrow_mut(|c| c.push((req, *w)));
    let made = |new: fn(&&(u64, [u64; 8])) -> bool| calls.iter().filter(new).count() as i64;
    match req {
        wb::CREATE => made(|c| c.0 == wb::CREATE),
        // Copies are numbered from 1; none has text here.
        wb::CLIP_SET | wb::CLIP_GET => {
            w[2] = made(|c| c.0 == wb::CLIP_SET) as u64;
            0
        }
        // Two files are carried over any window.
        wb::DROP_GET => {
            let list = b"/home/a b.txt\0/home/\xc3\xa8.png\0";
            // SAFETY: the caller's buffer, as long as it says.
            let buf = unsafe { std::slice::from_raw_parts_mut(w[1] as *mut u8, w[2] as usize) };
            buf[..list.len()].copy_from_slice(list);
            list.len() as i64
        }
        wb::SHEET | wb::TRAY if w[0] == 0 => 100 + made(|c| matches!(c.0, wb::SHEET | wb::TRAY) && c.1[0] == 0),
        wb::SHEET | wb::TRAY => w[0] as i64,
        wb::INFO => {
            *w = [1, 1200, 700, 1, 0, 0, 0, 0];
            0
        }
        wb::MONITOR => {
            *w = [0, 0, 1280, 800, 0, 0, 0, 0];
            0
        }
        _ => 0,
    }
}

/// Reads events for as long as the device is open.
fn dispatch() {
    let mut dev = &get().dev;
    let mut buf = vec![0u8; wb::EVENT_SIZE * 256];
    loop {
        let n = match dev.read(&mut buf) {
            Ok(0) => {
                eprintln!("justwl: the desktop closed the bridge");
                std::process::exit(1);
            }
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                eprintln!("justwl: reading the bridge: {e}");
                std::process::exit(1);
            }
        };
        for chunk in buf[..n].chunks_exact(wb::EVENT_SIZE) {
            if let Some(e) = Event::from_bytes(chunk) {
                route(e);
            }
        }
    }
}

fn route(e: Event) {
    let owner = get().owners.lock().unwrap_or_else(|e| e.into_inner()).get(&e.handle).cloned();
    let Some((inbox, surface)) = owner else { return };
    let Some(inbox) = inbox.upgrade() else { return };
    let (a, b) = (e.a as i64 as i32, e.b as i64 as i32);
    let ev = match e.kind {
        wb::EV_MOTION => Input::Motion(a, b),
        wb::EV_BUTTON => Input::Button(e.a as u32, e.b != 0),
        wb::EV_LEAVE => Input::Leave,
        wb::EV_KEY => Input::Key(e.a, e.b),
        wb::EV_SCROLL => Input::Scroll(a, b),
        wb::EV_RESIZE => Input::Resize(a, b),
        wb::EV_FOCUS => Input::Focus(e.a != 0, e.b),
        wb::EV_DRAWN => Input::Drawn,
        wb::EV_CLOSE => Input::Close,
        wb::EV_RELATIVE => Input::Relative(a, b),
        wb::EV_RESTORE => Input::Restore,
        wb::EV_MOVED => Input::Moved(a, b, e.c as u32),
        wb::EV_CANCEL => Input::Cancel,
        wb::EV_DROP => Input::Drop(a, b, e.c),
        wb::EV_TRAY => Input::Tray(e.a as u32, e.b as u32, e.c as u32 as i32, (e.c >> 32) as u32 as i32),
        _ => return,
    };
    inbox.push(surface, ev);
}

/// Opens a window of process `pid`'s, for toplevel `surface` of the
/// client with `inbox`: its handle (0 if the desktop said no).
pub fn create(inbox: &Arc<Inbox>, surface: u32, pid: u32, w: i32, h: i32, parent: u64, title: &str, app_id: &str, at: Option<(i32, i32)>) -> u64 {
    let lens = title.len() as u64 | (app_id.len() as u64) << 32;
    let mut a = [pid as u64, w as u64, h as u64, parent, title.as_ptr() as u64, lens, app_id.as_ptr() as u64, place_word(at)];
    let r = call(wb::CREATE, &mut a);
    if r <= 0 {
        eprintln!("justwl: no window for process {pid} ({r})");
        return 0;
    }
    let h = r as u64;
    get().owners.lock().unwrap_or_else(|e| e.into_inner()).insert(h, (Arc::downgrade(inbox), surface));
    h
}

/// A new frame of window `h`: `px` is `pw` x `ph` pixels at `scale`, of
/// which `dirty` (pixels: x, y, w, h) changed.
pub fn present(h: u64, px: &[u32], pw: i32, ph: i32, scale: i32, dirty: (i32, i32, i32, i32)) {
    if h == 0 || px.len() < (pw.max(0) as usize) * (ph.max(0) as usize) {
        return;
    }
    let pack = |a: i32, b: i32| (a as u32 as u64) | ((b as u32 as u64) << 32);
    let mut a = [h, px.as_ptr() as u64, pw as u64, ph as u64, scale as u64, pack(dirty.0, dirty.1), pack(dirty.2, dirty.3), 0];
    call(wb::PRESENT, &mut a);
}

pub fn set_title(h: u64, title: &str) {
    if h != 0 {
        call(wb::TITLE, &mut [h, title.as_ptr() as u64, title.len() as u64, 0, 0, 0, 0, 0]);
    }
}

pub fn set_parent(h: u64, parent: u64) {
    if h != 0 {
        call(wb::PARENT, &mut [h, parent, 0, 0, 0, 0, 0, 0]);
    }
}

fn place_word(at: Option<(i32, i32)>) -> u64 {
    at.map_or(wb::NO_PLACE, |(x, y)| (x as u32 as u64) | ((y as u32 as u64) << 32))
}

/// Window `h` belongs to `parent`, with its corner at `at` from that
/// one's (None: where the desktop has it).
pub fn place(h: u64, parent: u64, at: Option<(i32, i32)>) {
    if h != 0 {
        call(wb::PLACE, &mut [h, parent, place_word(at), 0, 0, 0, 0, 0]);
    }
}

pub fn set_resizable(h: u64, on: bool) {
    if h != 0 {
        call(wb::RESIZABLE, &mut [h, on as u64, 0, 0, 0, 0, 0, 0]);
    }
}

pub fn set_own_title(h: u64, on: bool) {
    if h != 0 {
        call(wb::OWN_TITLE, &mut [h, on as u64, 0, 0, 0, 0, 0, 0]);
    }
}

/// The pointer over window (or sheet) `h`: `shape`, numbered as
/// cursor-shape-v1 does ([`wb::CURSOR_NONE`]: none).
pub fn cursor(h: u64, shape: u64) {
    if h != 0 {
        call(wb::CURSOR, &mut [h, shape, 0, 0, 0, 0, 0, 0]);
    }
}

/// The pointer over window (or sheet) `h`: a picture `pw` pixels wide,
/// shown `size` units big, its point at `hot`.
pub fn cursor_picture(h: u64, px: &[u32], pw: i32, hot: (i32, i32), size: (i32, i32)) {
    let max = wb::CURSOR_MAX as usize;
    let (w, rows) = (pw as usize, px.len() / pw.max(1) as usize);
    if h != 0 && (1..=max).contains(&w) && (1..=max).contains(&rows) {
        call(wb::CURSOR, &mut [h, 0, px.as_ptr() as u64, w as u64, rows as u64, place_word(Some(hot)), place_word(Some(size)), 0]);
    }
}

/// How window `h` holds the pointer (`wb::POINTER_*`).
pub fn constrain(h: u64, mode: u64) {
    if h != 0 {
        call(wb::CONSTRAIN, &mut [h, mode, 0, 0, 0, 0, 0, 0]);
    }
}

/// The client asked to move window `h` with the pointer.
pub fn request_move(h: u64) {
    if h != 0 {
        call(wb::MOVE, &mut [h, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// The program gave its window another size.
pub fn resize(h: u64, w: i32, ht: i32) {
    if h != 0 {
        call(wb::RESIZE, &mut [h, w as u64, ht as u64, 0, 0, 0, 0, 0]);
    }
}

pub fn request_minimize(h: u64, on: bool) {
    if h != 0 {
        call(wb::MINIMIZE, &mut [h, on as u64, 0, 0, 0, 0, 0, 0]);
    }
}

pub fn close(h: u64) {
    if h != 0 {
        get().owners.lock().unwrap_or_else(|e| e.into_inner()).remove(&h);
        call(wb::CLOSE, &mut [h, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// The program moved window `h` itself: its content goes to `at` of the
/// screen ([`wb::MOVE_TO`]).
pub fn move_to(h: u64, at: (i32, i32), serial: u32) {
    if h != 0 {
        call(wb::MOVE_TO, &mut [h, place_word(Some(at)), serial as u64, 0, 0, 0, 0, 0]);
    }
}

/// The program brought window `h` to the front itself.
pub fn raise(h: u64) {
    if h != 0 {
        call(wb::RAISE, &mut [h, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// Sheet `h` (0: a new one, for surface `surface` of the client with
/// `inbox`), at `at` of window `parent`'s content (0: of the screen); `input`
/// is one of `wb::SHEET_*`. Its handle (0 if the desktop said no).
pub fn sheet(h: u64, inbox: &Arc<Inbox>, surface: u32, parent: u64, at: (i32, i32), input: u64) -> u64 {
    let r = call(wb::SHEET, &mut [h, parent, place_word(Some(at)), input, 0, 0, 0, 0]);
    if r <= 0 {
        if h == 0 {
            eprintln!("justwl: no sheet ({r})");
        }
        return h;
    }
    if h == 0 {
        get().owners.lock().unwrap_or_else(|e| e.into_inner()).insert(r as u64, (Arc::downgrade(inbox), surface));
    }
    r as u64
}

/// Window `h` has the icon `px`, `w` pixels wide, from its program.
pub fn icon(h: u64, px: &[u32], w: i32) {
    if h != 0 && w > 0 {
        call(wb::ICON, &mut [h, px.as_ptr() as u64, w as u64, px.len() as u64 / w as u64, 0, 0, 0, 0]);
    }
}

/// Tray icon `h` (0: a new one, for object `icon` of the client with
/// `inbox`) of `program`, with its tip and its picture `w` pixels wide.
/// Its handle (0 if the desktop said no).
pub fn tray(h: u64, inbox: &Arc<Inbox>, icon: u32, program: &str, tip: &str, (px, w): (&[u32], i32), hidden: bool) -> u64 {
    let rows = if w > 0 { px.len() as u64 / w as u64 } else { 0 };
    let picture = if rows > 0 { px.as_ptr() as u64 } else { 0 };
    let lens = tip.len() as u64 | (program.len() as u64) << 32;
    let flags = if hidden { wb::TRAY_HIDDEN } else { 0 };
    let r = call(wb::TRAY, &mut [h, picture, w as u64, rows, tip.as_ptr() as u64, lens, program.as_ptr() as u64, flags]);
    if r <= 0 {
        eprintln!("justwl: no tray icon for {program} ({r})");
        return h;
    }
    if h == 0 {
        get().owners.lock().unwrap_or_else(|e| e.into_inner()).insert(r as u64, (Arc::downgrade(inbox), icon));
    }
    r as u64
}

pub fn tray_close(h: u64) {
    if h != 0 {
        get().owners.lock().unwrap_or_else(|e| e.into_inner()).remove(&h);
        call(wb::TRAY_CLOSE, &mut [h, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// A notification of the program of tray icon `h`.
pub fn tray_note(h: u64, title: &str, text: &str) {
    if h != 0 {
        let lens = title.len() as u64 | (text.len() as u64) << 32;
        call(wb::TRAY_NOTE, &mut [h, title.as_ptr() as u64, lens, text.as_ptr() as u64, 0, 0, 0, 0]);
    }
}

/// The name process `pid` runs as.
pub fn name_of(pid: u32) -> String {
    let mut buf = [0u8; 256];
    let r = call(wb::NAME, &mut [pid as u64, buf.as_mut_ptr() as u64, buf.len() as u64, 0, 0, 0, 0, 0]);
    if r <= 0 {
        return String::new();
    }
    String::from_utf8_lossy(&buf[..(r as usize).min(buf.len())]).into_owned()
}

/// The screen: pixels per unit, the biggest content a window should ask
/// for (units), and the number of monitors.
pub struct Info {
    pub scale: i32,
    pub largest: (i32, i32),
    pub monitors: usize,
}

pub fn info() -> Info {
    let mut a = [0u64; 8];
    if call(wb::INFO, &mut a) < 0 {
        return Info { scale: 1, largest: (1000, 700), monitors: 1 };
    }
    Info { scale: (a[0] as i32).clamp(1, justgfx::gfx::MAX_SCALE), largest: (a[1] as i32, a[2] as i32), monitors: a[3] as usize }
}

/// The monitors in units, the primary first.
pub fn monitors() -> Vec<justgfx::gfx::Rect> {
    let n = info().monitors.clamp(1, 16);
    let mut list = Vec::new();
    for i in 0..n {
        let mut a = [i as u64, 0, 0, 0, 0, 0, 0, 0];
        if call(wb::MONITOR, &mut a) >= 0 {
            list.push(justgfx::gfx::Rect::new(a[0] as i64 as i32, a[1] as i64 as i32, a[2] as i32, a[3] as i32));
        }
    }
    list
}

/// The number of justOS's clipboard's last copy (0: not known).
pub fn clip_serial() -> u64 {
    let mut a = [0u64; 8];
    if call(wb::CLIP_GET, &mut a) < 0 {
        return 0;
    }
    a[2]
}

/// The text on justOS's clipboard, and the number of its copy.
pub fn clip_get() -> (String, u64) {
    let mut buf = vec![0u8; 64 << 10];
    for _ in 0..3 {
        let mut a = [buf.as_mut_ptr() as u64, buf.len() as u64, 0, 0, 0, 0, 0, 0];
        let r = call(wb::CLIP_GET, &mut a);
        if r < 0 {
            break;
        }
        let n = r as usize;
        if n <= buf.len() {
            buf.truncate(n);
            return (String::from_utf8_lossy(&buf).into_owned(), a[2]);
        }
        // Longer than the room: again, with room for all of it.
        buf = vec![0u8; n.min(wb::CLIP_MAX as usize)];
    }
    (String::new(), 0)
}

/// The files carried over window `handle`: their paths.
pub fn drop_get(handle: u64) -> Vec<String> {
    let mut buf = vec![0u8; 16 << 10];
    for _ in 0..3 {
        let mut a = [handle, buf.as_mut_ptr() as u64, buf.len() as u64, 0, 0, 0, 0, 0];
        let r = call(wb::DROP_GET, &mut a);
        if r < 0 {
            break;
        }
        let n = r as usize;
        if n <= buf.len() {
            return buf[..n].split(|&b| b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect();
        }
        buf = vec![0u8; n];
    }
    Vec::new()
}

/// Puts text on justOS's clipboard: the number of that copy.
pub fn clip_set(text: &str) -> u64 {
    let mut a = [text.as_ptr() as u64, text.len() as u64, 0, 0, 0, 0, 0, 0];
    if call(wb::CLIP_SET, &mut a) < 0 {
        return 0;
    }
    a[2]
}
