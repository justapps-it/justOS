//! The compositor proper: one client of the Wayland socket, served by a
//! thread of its own. Clients draw into shared memory (`wl_shm` pools: a
//! memfd passed with SCM_RIGHTS); on each commit the compositor copies what
//! changed, composes the surfaces of a window (the toplevel, its
//! subsurfaces, its popups) and hands the result to the desktop through
//! the bridge ([`crate::bridge`]), which shows it in a justOS window, with
//! justOS's frame: decorations are the server's (`xdg-decoration`, and
//! KDE's protocol, which GTK reads). Pointer and keyboard come back as
//! `wl_pointer` and `wl_keyboard` events, the keys through an XKB keymap
//! of our own ([`keymap`]).
//!
//! What is there: `wl_compositor`, `wl_subcompositor`, `wl_shm` (ARGB8888,
//! XRGB8888), `wl_output` (one for each monitor, the primary first, with
//! the screen's scale, for sharp HiDPI drawing), `wl_seat` with pointer and
//! keyboard, `xdg_wm_base` with toplevels and popups (placed with their
//! positioner inside the window), `wp_viewporter` (surfaces cropped and
//! scaled: Wine's windows), and the data device's selection: the
//! clipboard, its text shared with justOS's own, the rest (images,
//! formatted text, files) between programs (copy and paste; no drag and
//! drop yet), and pointer constraints with relative motion (a game locks the
//! pointer, a CAD program confines it to its window). A
//! toplevel's parent (`set_parent`: a dialog's window) goes to the
//! desktop, which keeps the dialog above it; so do the owner of a Windows
//! program's window and its place over it, which Wine tells with a protocol
//! of ours (`justos_placement_v1`).

use crate::bridge::{self, Inbox, Input};
use crate::keymap;
use justdk::wlbridge as wb;
use crate::sys::{self, PollFd, Shm};
use crate::wire::{self, Args, Out};
use justgfx::gfx::{self, Canvas, Rect};
use std::collections::{BTreeMap, VecDeque};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Largest window content (units), as for justOS's own programs.
const MAX_W: i32 = 2560;
const MAX_H: i32 = 1600;
/// A client whose socket stays full this long is stuck: it is let go.
const MAX_OUT: usize = 8 << 20;
/// Most pending incoming file descriptors kept per client.
const MAX_INFDS: usize = 64;

/// A lock that a panicking thread does not spoil.
struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    fn new(v: T) -> Mutex<T> {
        Mutex(std::sync::Mutex::new(v))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A window on the desktop: its handle and what it was last told.
struct Win {
    handle: u64,
    title: String,
    size: (i32, i32),
    resizable: bool,
    /// The composed content.
    frame: Canvas,
    generation: u64,
    /// The size the desktop shows it at, and whether it has the focus.
    area: (i32, i32),
    focused: bool,
    /// The client let go of it.
    ended: bool,
    /// The parent window's handle (0: none).
    parent: u64,
    /// A title row of the program's own ([`own_title`]).
    own_title: bool,
    /// It is a sheet of the desktop's, with no frame ([`Top::spot`]).
    sheet: bool,
    /// What the desktop was told last.
    sent: (String, bool, u64, bool),
}

impl Win {
    fn new(title: String, w: i32, h: i32, handle: u64, parent: u64) -> Arc<Mutex<Win>> {
        Arc::new(Mutex::new(Win {
            handle,
            sent: (title.clone(), true, parent, false),
            title,
            size: (w, h),
            resizable: true,
            frame: Canvas::new_layer(w, h),
            generation: 0,
            area: (w, h),
            focused: false,
            ended: false,
            parent,
            own_title: false,
            sheet: false,
        }))
    }

    /// Tells the desktop what changed.
    fn sync(&mut self) {
        if self.handle == 0 {
            return;
        }
        if self.ended {
            bridge::close(self.handle);
            self.handle = 0;
            return;
        }
        if self.sheet {
            return;
        }
        if self.sent.0 != self.title {
            bridge::set_title(self.handle, &self.title);
            self.sent.0 = self.title.clone();
        }
        if self.sent.1 != self.resizable {
            bridge::set_resizable(self.handle, self.resizable);
            self.sent.1 = self.resizable;
        }
        if self.sent.2 != self.parent {
            bridge::set_parent(self.handle, self.parent);
            self.sent.2 = self.parent;
        }
        if self.sent.3 != self.own_title {
            bridge::set_own_title(self.handle, self.own_title);
            self.sent.3 = self.own_title;
        }
    }
}

impl Drop for Win {
    /// The window goes with the client (or its thread, should it panic).
    fn drop(&mut self) {
        bridge::close(self.handle);
    }
}

// ----------------------------------------------------------------------------
// Objects

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Iface {
    Display,
    Registry,
    Callback,
    Compositor,
    Surface,
    Region,
    Shm,
    Pool,
    Buffer,
    Subcompositor,
    Subsurface,
    WmBase,
    Positioner,
    XdgSurface,
    Toplevel,
    Popup,
    Seat,
    Pointer,
    Keyboard,
    Touch,
    Output,
    DataManager,
    DataSource,
    DataDevice,
    DataOffer,
    DecoManager,
    Deco,
    KdeManager,
    KdeDeco,
    Viewporter,
    Viewport,
    Constraints,
    LockedPointer,
    ConfinedPointer,
    RelManager,
    RelPointer,
    Dmabuf,
    DmabufFeedback,
    DmabufParams,
    Placement,
    Tray,
    TrayIcon,
    IconManager,
    WindowIcon,
    XdgOutputs,
    XdgOutput,
    CursorShapes,
    CursorShape,
}

/// The globals, by name (index + 1), with the versions offered.
const GLOBALS: &[(&str, u32, Iface)] = &[
    ("wl_compositor", 6, Iface::Compositor),
    ("wl_subcompositor", 1, Iface::Subcompositor),
    ("wl_shm", 1, Iface::Shm),
    ("wl_output", 4, Iface::Output),
    ("wl_seat", 7, Iface::Seat),
    ("wl_data_device_manager", 3, Iface::DataManager),
    ("xdg_wm_base", 5, Iface::WmBase),
    ("zxdg_decoration_manager_v1", 1, Iface::DecoManager),
    ("org_kde_kwin_server_decoration_manager", 1, Iface::KdeManager),
    ("wp_viewporter", 1, Iface::Viewporter),
    ("zwp_pointer_constraints_v1", 1, Iface::Constraints),
    ("zwp_relative_pointer_manager_v1", 1, Iface::RelManager),
    // Ours: Wine tells which window an owned one belongs to, and where it
    // goes over it (tools/linux/wine/winewayland-placement.patch).
    ("justos_placement_v1", 2, Iface::Placement),
    // Ours too: the icons of Windows's notification area, next to the dock's
    // status (tools/linux/wine/winewayland-tray.patch).
    ("justos_tray_v1", 2, Iface::Tray),
    // The icon of a window (Wine gives the one Windows would show).
    ("xdg_toplevel_icon_manager_v1", 1, Iface::IconManager),
    // Where each monitor is in units (Wine goes by this, not by wl_output).
    ("zxdg_output_manager_v1", 3, Iface::XdgOutputs),
    // The pointer by name: the desktop has a picture of its own for each.
    ("wp_cursor_shape_manager_v1", 2, Iface::CursorShapes),
    // Only offered with a GPU's render node (render_node()).
    ("zwp_linux_dmabuf_v1", 4, Iface::Dmabuf),
];

/// The GPU's render node (its device number), when the kernel has one: the
/// dma-buf feedback names it, which is how EGL finds the GPU to draw with
/// (Mesa's zink, on Vulkan through venus). The frames still come here in
/// shared memory: zink shows them through Vulkan's WSI, which on justOS
/// draws into wl_shm buffers (MESA_VK_WSI_DEBUG=sw); dma-buf buffers
/// themselves are refused.
fn render_node() -> Option<u64> {
    static NODE: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *NODE.get_or_init(|| {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/dev/dri/renderD128").ok().map(|m| m.rdev())
    })
}

/// DRM_FORMAT_ARGB8888 and DRM_FORMAT_XRGB8888, with the linear layout:
/// the dma-buf format table (format, padding, modifier).
const DMABUF_FORMATS: [u32; 2] = [0x3432_5241, 0x3432_5258];

/// The monitors in units, the primary first.
fn screens() -> Vec<Rect> {
    bridge::monitors()
}

/// Monitor `i`; the primary if it is gone.
fn monitor(i: usize) -> Rect {
    let all = screens();
    all.get(i).or(all.first()).copied().unwrap_or(Rect::new(0, 0, 1024, 768))
}

/// A region: rectangles added and taken away, in order.
#[derive(Clone, Default)]
struct Region(Vec<(bool, Rect)>);

impl Region {
    fn contains(&self, x: i32, y: i32) -> bool {
        let mut inside = false;
        for (add, r) in &self.0 {
            if r.contains(x, y) {
                inside = *add;
            }
        }
        inside
    }
}

/// A buffer in a pool.
#[derive(Clone)]
struct Buf {
    shm: Option<Arc<Shm>>,
    off: u64,
    w: i32,
    h: i32,
    stride: i32,
    format: u32,
}

/// The largest picture taken for a window's icon, in pixels a side.
const MAX_ICON: i32 = 256;

const FORMAT_ARGB: u32 = 0;
const FORMAT_XRGB: u32 = 1;

#[derive(Clone, Copy, Default)]
struct Positioner {
    w: i32,
    h: i32,
    anchor: Rect,
    edge: u32,
    gravity: u32,
    adjust: u32,
    off: (i32, i32),
}

enum Data {
    None,
    Region(Region),
    Pool(Option<Arc<Shm>>),
    Buffer(Buf),
    Positioner(Positioner),
    /// The largest picture of a window's icon: pixels, how many in a row.
    Icon(Vec<u32>, i32),
    /// The wl_surface an xdg_surface, toplevel, popup, subsurface or
    /// decoration belongs to.
    Surface(u32),
    Source(Vec<String>),
    /// A data offer of files carried over a window: their list.
    Files(Arc<String>),
    /// The monitor a wl_output is: 0 the primary.
    Monitor(usize),
}

struct Obj {
    iface: Iface,
    version: u32,
    data: Data,
}

// ----------------------------------------------------------------------------
// Surfaces

#[derive(Default)]
struct Pending {
    /// attach: a buffer, or 0 to take the content away.
    buffer: Option<u32>,
    /// Damage in surface units, and in buffer pixels.
    damage: Rect,
    bdamage: Rect,
    frames: Vec<u32>,
    scale: Option<i32>,
    /// set_input_region: Some(None) is all of the surface.
    input: Option<Option<Region>>,
    /// set_opaque_region: Some(None) is none of it.
    opaque: Option<Option<Region>>,
    /// wp_viewport's source and destination (Some(None): unset).
    view_src: Option<Option<[i32; 4]>>,
    view_dst: Option<Option<(i32, i32)>>,
}

/// An xdg_surface's part of a toplevel or popup.
#[derive(Default)]
struct Xdg {
    id: u32,
    geometry: Option<Rect>,
    /// The first configure went out, and the client answered one.
    sent: bool,
    acked: bool,
}

struct Top {
    xdg: Xdg,
    id: u32,
    win: Option<Arc<Mutex<Win>>>,
    title: String,
    /// What the program calls itself (a Windows program: its file name).
    app_id: String,
    min: (i32, i32),
    max: (i32, i32),
    /// Popups, bottom to top (their surfaces).
    popups: Vec<u32>,
    /// The size last asked for (0: the client chooses).
    asked: (i32, i32),
    /// When the desktop asked for that, and the size of the window at its
    /// last commit (see [`grows_itself`]).
    asked_at: u64,
    was: (i32, i32),
    /// The program asked to be maximised (a Windows program saved so):
    /// it is told it is, filling the desktop's window.
    maximized: bool,
    /// Minimised: [`Iconic::Asked`] by the program, [`Iconic::Small`] once
    /// it drew its iconic caption (Wine's minimised window).
    iconic: Iconic,
    /// The frame a Windows program drew around its content (left, top,
    /// right, bottom, units): left out, as the desktop frames the window.
    nc: Option<[i32; 4]>,
    /// A number of its own, for the desktop (see [`next_key`]).
    key: u64,
    /// The toplevel it belongs to (`set_parent`: a dialog's window; its
    /// wl_surface, 0 for none).
    parent: u32,
    /// The toplevel that owns it, of a Windows program (0: none), and where
    /// it goes over it (None: in its middle). Not its `parent`: an owned
    /// window can draw a title row of its own.
    owner: u32,
    at: Option<(i32, i32)>,
    /// A window without a frame, at a place of its own on the screen, and
    /// whether it takes the keys: the menu of a tray icon, a notice in the
    /// corner. It is a sheet of the desktop's, not a window.
    spot: Option<((i32, i32), bool)>,
    /// Where the window's content is on the screen, once the desktop said.
    screen: Option<(i32, i32)>,
    /// The icon its program gave it: pixels, and how many in a row.
    icon: Option<Box<(Vec<u32>, i32)>>,
}

/// A sheet of the desktop's ([`wb::SHEET`]): a popup, or a floating
/// subsurface of a Windows program (a menu, a tip), with what is on it. It
/// is shown whole where it is, out of its window too.
struct Sheet {
    handle: u64,
    /// The desktop was told: its window, its place there and how it takes
    /// the pointer.
    told: (u64, (i32, i32), u64),
    frame: Canvas,
    /// What changed since its last frame (window units; empty: only that
    /// the client committed something).
    dirty: Option<Rect>,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        bridge::close(self.handle);
    }
}

/// An icon of the tray ([`wb::TRAY`]).
#[derive(Default)]
struct TrayIcon {
    handle: u64,
    /// The program's file name, and what it says of itself.
    program: String,
    tip: String,
    /// Its picture: pixels, and how many in a row.
    px: Vec<u32>,
    w: i32,
    /// Not in the dock: there for its program's notifications.
    hidden: bool,
    /// The desktop was not told of the last change yet.
    changed: bool,
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        bridge::tray_close(self.handle);
    }
}

/// A toplevel's minimised state ([`Top::iconic`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Iconic {
    #[default]
    No,
    Asked,
    Small,
}

/// An iconic caption (Wine's minimised window, 160x24 or so) is this small
/// at most; a window drawn bigger after it was restored by its program.
fn iconic_size(w: i32, h: i32) -> bool {
    w <= 320 && h <= 48
}

/// Keys for toplevels: never the same twice, across clients, so that the
/// desktop can tell which window a dialog belongs to.
fn next_key() -> u64 {
    static NEXT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, core::sync::atomic::Ordering::Relaxed)
}

struct Pop {
    xdg: Xdg,
    id: u32,
    /// The parent's wl_surface.
    parent: u32,
    /// Where it is, relative to the parent's window geometry.
    rect: Rect,
    grab: bool,
}

struct Sub {
    parent: u32,
    x: i32,
    y: i32,
    /// A window of its own to its program (a menu, a tip): a sheet.
    float: bool,
}

enum Role {
    None,
    /// An xdg_surface waiting for get_toplevel or get_popup.
    Xdg(Xdg),
    Top(Top),
    Popup(Pop),
    Sub(Sub),
    /// The pointer's picture, and where its point is in it.
    Cursor((i32, i32)),
}

struct Surface {
    pend: Pending,
    /// The content: a copy of the last buffer (straight alpha), its size
    /// in pixels and the pixels per unit.
    px: Vec<u32>,
    pw: i32,
    ph: i32,
    scale: i32,
    mapped: bool,
    /// Where it takes input; None is all of it.
    input: Option<Region>,
    /// Where the client says its content is opaque: there the buffer's
    /// alpha is not looked at, as Weston does (Wine's Direct3D windows
    /// leave it at 0 in buffers that have one, and showed nothing).
    opaque: Option<Region>,
    role: Role,
    /// Its subsurfaces and itself, bottom to top.
    stack: Vec<u32>,
    /// Frame callbacks for the next time it is shown.
    frames: Vec<u32>,
    /// wp_viewport: the part of the content shown (x, y, w, h in surface
    /// units before scaling, 24.8 fixed point) and the size it is shown at
    /// (units). Unset: all of it, at its own size.
    view_src: Option<[i32; 4]>,
    view_dst: Option<(i32, i32)>,
}

impl Surface {
    fn new(id: u32) -> Surface {
        Surface {
            pend: Pending::default(),
            px: Vec::new(),
            pw: 0,
            ph: 0,
            scale: 1,
            mapped: false,
            input: None,
            opaque: None,
            role: Role::None,
            stack: vec![id],
            frames: Vec::new(),
            view_src: None,
            view_dst: None,
        }
    }

    /// The size in units: the viewport's destination, else its source,
    /// else the content's.
    fn size(&self) -> (i32, i32) {
        if let Some(d) = self.view_dst {
            return d;
        }
        if let Some([_, _, w, h]) = self.view_src {
            return ((w >> 8).max(1), (h >> 8).max(1));
        }
        (self.pw / self.scale, self.ph / self.scale)
    }

    fn viewported(&self) -> bool {
        self.view_src.is_some() || self.view_dst.is_some()
    }

    /// The part of the content shown, in its pixels (x, y, w, h).
    fn source_px(&self) -> (i32, i32, i32, i32) {
        let Some([x, y, w, h]) = self.view_src else { return (0, 0, self.pw, self.ph) };
        let k = self.scale.max(1) as i64;
        let px = |v: i32| ((v as i64 * k) >> 8) as i32;
        let (x, y) = (px(x).clamp(0, self.pw), px(y).clamp(0, self.ph));
        (x, y, px(w).clamp(1, (self.pw - x).max(1)), px(h).clamp(1, (self.ph - y).max(1)))
    }

    /// Pixels per unit the content has where it is shown (at least 1): the
    /// frame is made with as many, to keep it sharp.
    fn pixel_scale(&self) -> i32 {
        if !self.viewported() {
            return self.scale;
        }
        let (_, _, sw, _) = self.source_px();
        let w = self.size().0.max(1);
        let near = (sw + w / 2) / w;
        let k = if near > 0 && as_drawn(sw, w * near, near) { near } else { (sw + w - 1) / w };
        k.clamp(1, gfx::MAX_SCALE)
    }

    fn xdg(&self) -> Option<&Xdg> {
        match &self.role {
            Role::Xdg(x) => Some(x),
            Role::Top(t) => Some(&t.xdg),
            Role::Popup(p) => Some(&p.xdg),
            _ => None,
        }
    }

    fn xdg_mut(&mut self) -> Option<&mut Xdg> {
        match &mut self.role {
            Role::Xdg(x) => Some(x),
            Role::Top(t) => Some(&mut t.xdg),
            Role::Popup(p) => Some(&mut p.xdg),
            _ => None,
        }
    }

    /// Where the window geometry starts on the surface: as the client set
    /// it, else inside a Windows program's own frame.
    fn geometry_offset(&self) -> (i32, i32) {
        if let Role::Top(Top { nc: Some(n), .. }) = &self.role {
            return (n[0], n[1]);
        }
        self.client_geometry_offset()
    }

    /// The window geometry's offset as the client set it: what its popups
    /// are placed from.
    fn client_geometry_offset(&self) -> (i32, i32) {
        self.xdg().and_then(|x| x.geometry).map_or((0, 0), |g| (g.x, g.y))
    }
}

/// Clamps what clients send as "everything" (INT32_MAX) to sizes that add
/// up without overflowing.
fn sane_rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    const M: i32 = 1 << 16;
    Rect::new(x.clamp(-M, M), y.clamp(-M, M), w.clamp(0, M), h.clamp(0, M))
}

fn now() -> u32 {
    crate::sys::uptime_ms() as u32
}

// ----------------------------------------------------------------------------
// A client

struct Client {
    sock: UnixStream,
    pid: u32,
    /// A Windows program (Wine): it draws a frame of its own.
    windows: bool,
    inbuf: Vec<u8>,
    infds: VecDeque<OwnedFd>,
    out: Out,
    objs: BTreeMap<u32, Obj>,
    surfs: BTreeMap<u32, Surface>,
    /// The popups and floating subsurfaces shown, by their surface.
    sheets: BTreeMap<u32, Sheet>,
    /// The icons in the tray, by their object.
    icons: BTreeMap<u32, TrayIcon>,
    inbox: Arc<Inbox>,
    serial: u32,
    keymap: keymap::Keymap,
    /// The surface under the pointer (and its window), and where.
    pointer: Option<(u32, u32)>,
    /// The surface with the pointer's picture (0: none, or a named shape).
    cursor: u32,
    /// The surface with the keyboard, and the modifiers it was last told.
    keyboard: Option<u32>,
    mods: u32,
    /// The modifiers held, as the desktop last said (`MOD_*`).
    held: u64,
    /// Frame callbacks of surfaces on no window: when to answer them.
    timers: Vec<(u64, u32)>,
    /// The toplevel that lost the focus on the desktop, and when the client
    /// is told: at once, or not at all, if another of its windows gets it.
    unfocus: Option<(u64, u32)>,
    /// The buttons held since a press on one of its surfaces, and whether
    /// the pointer is on none of them now: the one pressed has it still.
    buttons: Vec<u32>,
    outside: bool,
    clip: Clip,
    drag: Option<Drag>,
    dead: bool,
}

/// Files carried with the pointer over one of the client's surfaces.
struct Drag {
    /// The surface they are over.
    surface: u32,
    /// What the client heard of them: its data devices, each with its offer.
    offers: Vec<(u32, u32)>,
    /// The client takes them (`None`: it has not said yet).
    accepted: Option<bool>,
    /// They were let go: the client hears of it once it said that.
    dropped: bool,
}

/// Paths as a `text/uri-list`.
fn uri_list(paths: &[String]) -> String {
    let mut list = String::new();
    for p in paths {
        list.push_str("file://");
        for &b in p.as_bytes() {
            if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
                list.push(b as char);
            } else {
                list.push_str(&format!("%{b:02X}"));
            }
        }
        list.push_str("\r\n");
    }
    list
}

/// The selection (the clipboard), between this client and justOS.
struct Clip {
    /// The copy on justOS's clipboard the client was last told of (or
    /// that is its own): 0, none yet.
    told: u64,
    /// The client's data source on justOS's clipboard, if any.
    source: Option<u32>,
    /// The number of the copy the client's source made, once its text is
    /// on justOS's clipboard (from the thread that reads it).
    own: Arc<AtomicU64>,
    /// The text of the copy the client was last offered.
    text: Arc<String>,
    /// The next id for an object of ours (data offers).
    next_id: u32,
}

/// The last copy a client made: what it can give besides the text, which is
/// on justOS's clipboard. The others are offered that too (an image from
/// Firefox in a Windows program, formatted text the other way), and what
/// they take is asked of the client itself.
struct Copied {
    /// Its number on justOS's clipboard: over once that has another.
    serial: u64,
    types: Vec<String>,
    from: std::sync::Weak<Inbox>,
}

static COPIED: std::sync::Mutex<Option<Copied>> = std::sync::Mutex::new(None);

fn copied() -> std::sync::MutexGuard<'static, Option<Copied>> {
    COPIED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Of a data source's types, those only its client can give. Not text, and
/// not the marks by which programs know their own copies.
fn rich_types(all: &[String]) -> Vec<String> {
    let rich = |t: &&String| {
        t.contains('/') && t.len() < 200 && !t.starts_with("text/plain") && !t.contains("winewayland.tag") && !t.starts_with("application/x-moz-")
    };
    all.iter().filter(rich).take(32).cloned().collect()
}

/// Puts `text` on justOS's clipboard with what else `from` can give: the
/// copy's number (0: justOS did not take it).
fn put(text: &str, types: Vec<String>, from: &Arc<Inbox>) -> u64 {
    // Held meanwhile: whoever sees the new copy finds the rest there.
    let mut c = copied();
    let serial = bridge::clip_set(text);
    *c = (serial != 0 && !types.is_empty()).then(|| Copied { serial, types, from: Arc::downgrade(from) });
    serial
}

/// What files carried over a window are offered as.
const FILES_TYPE: &str = "text/uri-list";
/// Text types a data source may offer, the best first; ours are all UTF-8.
const TEXT_TYPES: &[&str] = &["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "TEXT", "STRING"];
/// How long after a window lost the focus its client is told, if no other
/// window of its got it (ms): the desktop tells both within a frame.
const UNFOCUS_MS: u64 = 60;
/// How long a transfer of the clipboard's text may take (ms).
const CLIP_TIME: u64 = 5000;

/// Serves one client until it goes.
pub fn serve(sock: UnixStream) {
    let pid = sys::peer_pid(sock.as_raw_fd());
    let inbox = match Inbox::new() {
        Ok(i) => i,
        Err(e) => return crate::warn!("client {pid}: {e}"),
    };
    let name = bridge::name_of(pid);
    client(sock, pid, inbox, &name).run();
}

fn client(sock: UnixStream, pid: u32, inbox: Arc<Inbox>, name: &str) -> Client {
    let mut objs = BTreeMap::new();
    objs.insert(1, Obj { iface: Iface::Display, version: 1, data: Data::None });
    Client {
        sock,
        pid,
        windows: name.starts_with("wine"),
        inbuf: Vec::new(),
        infds: VecDeque::new(),
        out: Out::default(),
        objs,
        surfs: BTreeMap::new(),
        sheets: BTreeMap::new(),
        icons: BTreeMap::new(),
        inbox,
        serial: 0,
        keymap: keymap::Keymap::default(),
        pointer: None,
        cursor: 0,
        keyboard: None,
        mods: 0,
        held: 0,
        timers: Vec::new(),
        unfocus: None,
        buttons: Vec::new(),
        outside: false,
        clip: Clip { told: 0, source: None, own: Arc::new(AtomicU64::new(0)), text: Arc::new(String::new()), next_id: 0xff00_0000 },
        drag: None,
        dead: false,
    }
}

impl Client {
    fn run(mut self) {
        crate::debug!("client {} connected", self.pid);
        let mut checked = crate::sys::uptime_ms();
        loop {
            let wait = match self.timers.iter().map(|t| t.0).chain(self.unfocus.map(|u| u.0)).min() {
                Some(t) => t.saturating_sub(crate::sys::uptime_ms()).clamp(1, 1000),
                None => 1000,
            };
            // Asleep until the client writes or input comes.
            let mut fds = [
                PollFd { fd: self.sock.as_raw_fd(), events: sys::POLLIN, revents: 0 },
                PollFd { fd: self.inbox.woken.as_raw_fd(), events: sys::POLLIN, revents: 0 },
            ];
            sys::wait(&mut fds, wait as i32);
            let max_fds = MAX_INFDS.saturating_sub(self.infds.len());
            let mut fds_in = Vec::new();
            let open = match sys::receive(self.sock.as_raw_fd(), &mut self.inbuf, &mut fds_in, MAX_OUT, max_fds) {
                Ok(open) => open,
                Err(e) => {
                    crate::debug!("client {}: {e}", self.pid);
                    false
                }
            };
            self.infds.extend(fds_in);
            if self.inbuf.len() > MAX_OUT || self.infds.len() > MAX_INFDS {
                self.dead = true;
            }
            if !self.dead {
                self.requests();
            }
            for (id, ev) in self.inbox.take() {
                self.input(id, ev);
            }
            self.give_selection();
            self.sync_clip();
            self.fire_timers();
            self.sync_windows();
            self.sync_sheets();
            self.sync_icons();
            self.flush();
            if !open || self.dead {
                break;
            }
            // The process that connected ended, but the socket stayed open:
            // a descriptor of it still in flight in another socket (Wine's
            // named pipes pass socket pairs around). Its windows go anyway.
            let now = crate::sys::uptime_ms();
            if now >= checked + 2000 {
                checked = now;
                if !crate::sys::alive(self.pid) {
                    crate::debug!("client {}: its process ended", self.pid);
                    break;
                }
            }
        }
        // The windows go with the client.
        for s in self.surfs.values() {
            if let Role::Top(t) = &s.role {
                if let Some(w) = &t.win {
                    let mut w = w.lock();
                    w.ended = true;
                    w.sync();
                }
            }
        }
        crate::debug!("client {} gone", self.pid);
    }

    /// Tells the desktop of the windows' new titles, parents and sizes.
    fn sync_windows(&mut self) {
        let mut parents = Vec::new();
        for s in self.surfs.values() {
            if let Role::Top(t) = &s.role {
                if let Some(w) = &t.win {
                    let up = if t.parent != 0 { t.parent } else { t.owner };
                    parents.push((w.clone(), self.handle_of(up)));
                }
            }
        }
        for (w, p) in parents {
            let mut w = w.lock();
            w.parent = p;
            w.sync();
        }
    }

    fn flush(&mut self) {
        if self.out.data.is_empty() {
            return;
        }
        let out = core::mem::take(&mut self.out);
        if out.data.len() > MAX_OUT || !sys::send(self.sock.as_raw_fd(), &out.data, &out.fds) {
            self.dead = true;
        }
    }

    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    fn requests(&mut self) {
        let buf = core::mem::take(&mut self.inbuf);
        let mut at = 0;
        while let Some((obj, op, body, len)) = wire::next(&buf, at) {
            at += len;
            let body = body.to_vec();
            let mut fds = core::mem::take(&mut self.infds);
            {
                let mut a = Args::new(&body, &mut fds);
                self.request(obj, op, &mut a);
            }
            self.infds = fds;
            if self.out.fds.len() >= 8 {
                self.flush();
            }
            if self.dead {
                return;
            }
        }
        // Keep the start of a message that is not all there yet.
        self.inbuf = buf[at..].to_vec();
    }

    fn iface(&self, id: u32) -> Option<Iface> {
        self.objs.get(&id).map(|o| o.iface)
    }

    fn version(&self, id: u32) -> u32 {
        self.objs.get(&id).map_or(1, |o| o.version)
    }

    fn add(&mut self, id: u32, iface: Iface, version: u32, data: Data) {
        if id != 0 {
            self.objs.insert(id, Obj { iface, version, data });
        }
    }

    /// The client destroyed `id`: it may use the number again.
    fn destroyed(&mut self, id: u32) {
        self.objs.remove(&id);
        self.out.event(1, 1).uint(id);
    }

    /// A protocol error: the client is told and let go.
    fn error(&mut self, obj: u32, code: u32, msg: &str) {
        crate::warn!("client {}: {msg}", self.pid);
        self.out.event(1, 0).object(obj).uint(code).string(msg);
        self.dead = true;
    }

    fn objects_of(&self, iface: Iface) -> Vec<(u32, u32)> {
        self.objs.iter().filter(|(_, o)| o.iface == iface).map(|(&id, o)| (id, o.version)).collect()
    }

    fn surface_of(&self, id: u32) -> Option<u32> {
        match self.objs.get(&id)?.data {
            Data::Surface(s) => Some(s),
            _ => None,
        }
    }

    // ------------------------------------------------------------------------
    // Requests

    fn request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(iface) = self.iface(obj) else {
            // A request to an object the client just destroyed: nothing to do.
            return;
        };
        let ver = self.version(obj);
        match (iface, op) {
            // wl_display
            (Iface::Display, 0) => {
                let cb = a.uint();
                self.out.event(cb, 0).uint(self.serial);
                self.out.event(1, 1).uint(cb);
            }
            (Iface::Display, 1) => {
                let id = a.uint();
                self.add(id, Iface::Registry, 1, Data::None);
                for (i, (name, v, kind)) in GLOBALS.iter().enumerate() {
                    if *kind == Iface::Dmabuf && render_node().is_none() {
                        continue;
                    }
                    self.out.event(id, 0).uint(i as u32 + 1).string(name).uint(*v);
                }
                // A wl_output more for each monitor after the primary, named
                // after the fixed globals.
                for i in 1..screens().len() {
                    self.out.event(id, 0).uint((GLOBALS.len() + i) as u32).string("wl_output").uint(4);
                }
            }
            // wl_registry.bind
            (Iface::Registry, 0) => {
                let name = a.uint();
                let _iface = a.text();
                let v = a.uint();
                let id = a.uint();
                let monitor = (name as usize).checked_sub(GLOBALS.len()).filter(|&i| i > 0 && i < screens().len());
                match (GLOBALS.get((name as usize).wrapping_sub(1)), monitor) {
                    (Some(&(_, max, kind)), _) => self.bind(id, kind, v.clamp(1, max)),
                    (None, Some(i)) => {
                        let v = v.clamp(1, 4);
                        self.add(id, Iface::Output, v, Data::Monitor(i));
                        self.send_output(id, v, i);
                    }
                    (None, None) => self.error(obj, 0, "no such global"),
                }
            }
            // wl_compositor
            (Iface::Compositor, 0) => {
                let id = a.uint();
                self.add(id, Iface::Surface, ver, Data::None);
                self.surfs.insert(id, Surface::new(id));
            }
            (Iface::Compositor, 1) => {
                let id = a.uint();
                self.add(id, Iface::Region, 1, Data::Region(Region::default()));
            }
            // wl_region
            (Iface::Region, 0) => self.destroyed(obj),
            (Iface::Region, 1 | 2) => {
                let r = sane_rect(a.int(), a.int(), a.int(), a.int());
                if let Some(Obj { data: Data::Region(reg), .. }) = self.objs.get_mut(&obj) {
                    reg.0.push((op == 1, r));
                }
            }
            (Iface::Surface, _) => self.surface_request(obj, op, a),
            // wl_shm
            (Iface::Shm, 0) => {
                let id = a.uint();
                let fd = a.fd();
                let _size = a.int();
                let shm = fd.map(|f| Arc::new(Shm::new(f)));
                self.add(id, Iface::Pool, 1, Data::Pool(shm));
            }
            (Iface::Shm, 1) => self.destroyed(obj),
            // wl_shm_pool
            (Iface::Pool, 0) => {
                let id = a.uint();
                let (off, w, h, stride, format) = (a.int(), a.int(), a.int(), a.int(), a.uint());
                let shm = match &self.objs.get(&obj).map(|o| &o.data) {
                    Some(Data::Pool(s)) => s.clone(),
                    _ => None,
                };
                let ok = off >= 0 && w > 0 && h > 0 && stride >= w.saturating_mul(4) && w <= MAX_W * 4 && h <= MAX_H * 4;
                if !ok || (format != FORMAT_ARGB && format != FORMAT_XRGB) {
                    return self.error(obj, 0, "bad buffer");
                }
                self.add(id, Iface::Buffer, 1, Data::Buffer(Buf { shm, off: off as u64, w, h, stride, format }));
            }
            (Iface::Pool, 1) => self.destroyed(obj),
            (Iface::Pool, 2) => {
                // The memfd grew: map all of it.
                if let Some(Obj { data: Data::Pool(Some(s)), .. }) = self.objs.get(&obj) {
                    s.remap();
                }
            }
            (Iface::Buffer, 0) => self.destroyed(obj),
            // wl_subcompositor
            (Iface::Subcompositor, 0) => self.destroyed(obj),
            (Iface::Subcompositor, 1) => {
                let (id, surf, parent) = (a.uint(), a.uint(), a.uint());
                if !self.surfs.contains_key(&surf) || !self.surfs.contains_key(&parent) || surf == parent {
                    return self.error(obj, 0, "bad subsurface");
                }
                self.add(id, Iface::Subsurface, 1, Data::Surface(surf));
                if let Some(s) = self.surfs.get_mut(&surf) {
                    s.role = Role::Sub(Sub { parent, x: 0, y: 0, float: false });
                }
                if let Some(p) = self.surfs.get_mut(&parent) {
                    p.stack.push(surf);
                }
            }
            (Iface::Subsurface, _) => self.subsurface_request(obj, op, a),
            // xdg_wm_base
            (Iface::WmBase, 0) => self.destroyed(obj),
            (Iface::WmBase, 1) => {
                let id = a.uint();
                self.add(id, Iface::Positioner, 1, Data::Positioner(Positioner::default()));
            }
            (Iface::WmBase, 2) => {
                let (id, surf) = (a.uint(), a.uint());
                let Some(s) = self.surfs.get_mut(&surf) else { return self.error(obj, 0, "no surface") };
                s.role = Role::Xdg(Xdg { id, ..Xdg::default() });
                self.add(id, Iface::XdgSurface, ver, Data::Surface(surf));
            }
            (Iface::WmBase, 3) => {} // pong
            (Iface::Positioner, 0) => self.destroyed(obj),
            (Iface::Positioner, _) => {
                if let Some(Obj { data: Data::Positioner(p), .. }) = self.objs.get_mut(&obj) {
                    match op {
                        1 => (p.w, p.h) = (a.int().clamp(0, MAX_W), a.int().clamp(0, MAX_H)),
                        2 => p.anchor = sane_rect(a.int(), a.int(), a.int(), a.int()),
                        3 => p.edge = a.uint(),
                        4 => p.gravity = a.uint(),
                        5 => p.adjust = a.uint(),
                        6 => p.off = (a.int().clamp(-65536, 65536), a.int().clamp(-65536, 65536)),
                        _ => {}
                    }
                }
            }
            (Iface::XdgSurface, _) => self.xdg_surface_request(obj, op, a),
            (Iface::Toplevel, _) => self.toplevel_request(obj, op, a),
            (Iface::Popup, _) => self.popup_request(obj, op, a),
            // wl_seat
            (Iface::Seat, 0) => {
                let id = a.uint();
                self.add(id, Iface::Pointer, ver, Data::None);
            }
            (Iface::Seat, 1) => {
                let id = a.uint();
                self.add(id, Iface::Keyboard, ver, Data::None);
                self.send_keymap(id);
                if ver >= 4 {
                    // justOS repeats keys itself.
                    self.out.event(id, 5).int(0).int(0);
                }
                if let Some(s) = self.keyboard {
                    let serial = self.next_serial();
                    self.out.event(id, 1).uint(serial).object(s).array(&[]);
                    self.out.event(id, 4).uint(serial).uint(self.mods).uint(0).uint(0).uint(0);
                }
            }
            (Iface::Seat, 2) => {
                let id = a.uint();
                self.add(id, Iface::Touch, ver, Data::None);
            }
            (Iface::Seat, 3) | (Iface::Pointer, 1) | (Iface::Keyboard, 0) | (Iface::Touch, 0) | (Iface::Output, 0) => {
                self.destroyed(obj)
            }
            (Iface::Pointer, 0) => {
                let (_serial, surf, hot) = (a.uint(), a.uint(), (a.int(), a.int()));
                self.cursor = surf;
                match self.surfs.get_mut(&surf) {
                    Some(s) if matches!(s.role, Role::None | Role::Cursor(_)) => {
                        s.role = Role::Cursor(hot);
                        self.show_cursor();
                    }
                    Some(_) => {}
                    None => bridge::cursor(self.pointed(), wb::CURSOR_NONE),
                }
            }
            // wp_cursor_shape_manager_v1: destroy, get_pointer,
            // get_tablet_tool_v2; its device: destroy, set_shape.
            (Iface::CursorShapes, 0) | (Iface::CursorShape, 0) => self.destroyed(obj),
            (Iface::CursorShapes, 1 | 2) => {
                let id = a.uint();
                self.add(id, Iface::CursorShape, ver, Data::None);
            }
            (Iface::CursorShape, 1) => {
                let (_serial, shape) = (a.uint(), a.uint());
                if !(1..=if ver >= 2 { 36 } else { 34 }).contains(&shape) {
                    return self.error(obj, 1, "no such shape");
                }
                self.cursor = 0;
                bridge::cursor(self.pointed(), shape as u64);
            }
            (Iface::CursorShapes, _) | (Iface::CursorShape, _) => {}
            // The data device: the selection (the clipboard).
            (Iface::DataManager, 0) => {
                let id = a.uint();
                self.add(id, Iface::DataSource, ver, Data::Source(Vec::new()));
            }
            (Iface::DataManager, 1) => {
                let (id, _seat) = (a.uint(), a.uint());
                self.add(id, Iface::DataDevice, ver, Data::None);
            }
            (Iface::DataSource, 0) => {
                let mime = a.text();
                if let Some(Obj { data: Data::Source(m), .. }) = self.objs.get_mut(&obj) {
                    m.push(mime);
                }
            }
            (Iface::DataSource, 1) => {
                if self.clip.source == Some(obj) {
                    self.clip.source = None;
                }
                self.destroyed(obj);
            }
            (Iface::DataDevice, 1) => {
                let (source, _serial) = (a.uint(), a.uint());
                self.set_selection(source);
            }
            (Iface::DataDevice, 2) => self.destroyed(obj),
            (Iface::DataOffer, 0) => {
                let (_serial, mime) = (a.uint(), a.text());
                self.drag_answer(obj, !mime.is_empty());
            }
            // Justos keeps the files where they are: always a copy.
            (Iface::DataOffer, 4) => {
                let (actions, _preferred) = (a.uint(), a.uint());
                self.out.event(obj, 2).uint(actions & 1);
            }
            (Iface::DataOffer, 1) => {
                let mime = a.text();
                let Some(fd) = a.fd() else {
                    self.dead = true;
                    return;
                };
                if let Some(Obj { data: Data::Files(list), .. }) = self.objs.get(&obj) {
                    let list = if mime == FILES_TYPE { list.clone() } else { Arc::default() };
                    std::thread::spawn(move || {
                        sys::write_all(fd.as_raw_fd(), list.as_bytes(), CLIP_TIME);
                    });
                } else if !TEXT_TYPES.contains(&mime.as_str()) {
                    // From who made the copy, if it is still the last one;
                    // else the end of the descriptor says there is nothing.
                    let from = copied().as_ref().filter(|c| c.serial == self.clip.told && c.types.contains(&mime)).and_then(|c| c.from.upgrade());
                    if let Some(from) = from {
                        from.ask(mime, fd);
                    }
                } else {
                    let text = self.clip.text.clone();
                    std::thread::spawn(move || {
                        sys::write_all(fd.as_raw_fd(), text.as_bytes(), CLIP_TIME);
                    });
                }
            }
            // Ours: no delete_id.
            (Iface::DataOffer, 2) => {
                self.objs.remove(&obj);
            }
            (Iface::DataSource, _) | (Iface::DataDevice, _) | (Iface::DataOffer, _) => {}
            // Decorations: always the server's.
            // wp_viewporter
            (Iface::Viewporter, 0) => self.destroyed(obj),
            (Iface::Viewporter, 1) => {
                let (id, surf) = (a.uint(), a.uint());
                if !self.surfs.contains_key(&surf) {
                    return self.error(obj, 0, "no surface");
                }
                self.add(id, Iface::Viewport, 1, Data::Surface(surf));
            }
            (Iface::Viewport, _) => self.viewport_request(obj, op, a),
            // zwp_linux_dmabuf_v1: destroy, create_params,
            // get_default_feedback, get_surface_feedback.
            (Iface::Dmabuf, 0) => self.destroyed(obj),
            (Iface::Dmabuf, 1) => {
                let id = a.uint();
                self.add(id, Iface::DmabufParams, ver, Data::None);
            }
            (Iface::Dmabuf, 2 | 3) => {
                let id = a.uint();
                self.add(id, Iface::DmabufFeedback, ver, Data::None);
                self.send_dmabuf_feedback(id);
            }
            (Iface::DmabufFeedback, 0) => self.destroyed(obj),
            // zwp_linux_buffer_params_v1: the planes' descriptors are let
            // go; a buffer is never made (see render_node()).
            (Iface::DmabufParams, 0) => self.destroyed(obj),
            (Iface::DmabufParams, 1) => drop(a.fd()),
            (Iface::DmabufParams, 2) => {
                self.out.event(obj, 1); // failed
            }
            (Iface::DmabufParams, 3) => {
                return self.error(obj, 7, "dma-buf buffers are not taken: draw into wl_shm");
            }
            // zwp_pointer_constraints_v1: a game locks the pointer (it then
            // gets only relative motion), a CAD program confines it to its
            // window. The desktop does it, for the whole window.
            (Iface::Constraints, 0) => self.destroyed(obj),
            (Iface::Constraints, 1 | 2) => {
                let (id, surf) = (a.uint(), a.uint());
                let (iface, mode) = match op {
                    1 => (Iface::LockedPointer, wb::POINTER_LOCKED),
                    _ => (Iface::ConfinedPointer, wb::POINTER_CONFINED),
                };
                if !self.surfs.contains_key(&surf) {
                    return self.error(obj, 0, "no surface");
                }
                self.add(id, iface, 1, Data::Surface(surf));
                self.constrain(surf, mode);
                self.out.event(id, 0); // locked / confined
            }
            (Iface::LockedPointer | Iface::ConfinedPointer, 0) => {
                if let Some(surf) = self.surface_of(obj) {
                    self.constrain(surf, wb::POINTER_FREE);
                }
                self.destroyed(obj);
            }
            (Iface::LockedPointer | Iface::ConfinedPointer, _) => {}
            // zwp_relative_pointer_manager_v1
            (Iface::RelManager, 0) | (Iface::RelPointer, 0) => self.destroyed(obj),
            (Iface::RelManager, 1) => {
                let id = a.uint();
                self.add(id, Iface::RelPointer, 1, Data::None);
            }
            (Iface::RelManager, _) | (Iface::RelPointer, _) => {}
            // justos_placement_v1: place, center.
            (Iface::Placement, 0 | 1) => {
                let (surf, owner) = (a.uint(), a.uint());
                let at = (op == 0).then(|| (a.int(), a.int()));
                self.place_owned(surf, owner, at);
            }
            // detach: the subsurface is a window of its own.
            (Iface::Placement, 2) => {
                let surf = a.uint();
                if let Some(Surface { role: Role::Sub(b), .. }) = self.surfs.get_mut(&surf) {
                    b.float = true;
                }
            }
            // spot: the toplevel has no frame, and a place on the screen.
            (Iface::Placement, 3) => {
                let (surf, x, y, keys) = (a.uint(), a.int(), a.int(), a.uint());
                self.place_on_screen(surf, (x, y), keys != 0);
            }
            // move: the program put its window at a place of the screen.
            (Iface::Placement, 4) => {
                let (surf, x, y, serial) = (a.uint(), a.int(), a.int(), a.uint());
                if let Some(s) = self.surfs.get(&surf) {
                    let (gx, gy) = s.geometry_offset();
                    bridge::move_to(self.handle_of(surf), (x + gx, y + gy), serial);
                }
            }
            // raise: it brought it to the front.
            (Iface::Placement, 5) => {
                let surf = a.uint();
                bridge::raise(self.handle_of(surf));
            }
            (Iface::Placement, _) => {}
            // zxdg_output_manager_v1.get_xdg_output
            (Iface::XdgOutputs, 1) => {
                let (id, out) = (a.uint(), a.uint());
                self.add(id, Iface::XdgOutput, ver, Data::None);
                self.send_xdg_output(id, ver, out);
            }
            (Iface::XdgOutputs | Iface::XdgOutput, 0) => self.destroyed(obj),
            // justos_tray_v1: create_icon, create_hidden_icon.
            (Iface::Tray, 0 | 1) => {
                let (id, program) = (a.uint(), a.text());
                self.add(id, Iface::TrayIcon, 1, Data::None);
                let mut icon = TrayIcon::default();
                (icon.program, icon.changed, icon.hidden) = (program, true, op == 1);
                self.icons.insert(id, icon);
            }
            (Iface::Tray, _) => {}
            (Iface::TrayIcon, _) => self.tray_icon_request(obj, op, a),
            // xdg_toplevel_icon_manager_v1: destroy, create_icon, set_icon.
            (Iface::IconManager, 0) | (Iface::WindowIcon, 0) => self.destroyed(obj),
            (Iface::IconManager, 1) => {
                let id = a.uint();
                self.add(id, Iface::WindowIcon, 1, Data::Icon(Vec::new(), 0));
            }
            (Iface::IconManager, 2) => {
                let (top, icon) = (a.uint(), a.uint());
                let icon = match self.objs.get(&icon).map(|o| &o.data) {
                    Some(Data::Icon(px, w)) if *w > 0 => Some(Box::new((px.clone(), *w))),
                    _ => None,
                };
                let Some(Surface { role: Role::Top(t), .. }) = self.surface_of(top).and_then(|s| self.surfs.get_mut(&s)) else { return };
                if let (Some(i), Some(win)) = (&icon, &t.win) {
                    bridge::icon(win.lock().handle, &i.0, i.1);
                }
                t.icon = icon;
            }
            // xdg_toplevel_icon_v1.add_buffer: a copy, the buffer stays the
            // client's (it is not told of a release).
            (Iface::WindowIcon, 2) => {
                let b = a.uint();
                let Some(Data::Buffer(buf)) = self.objs.get(&b).map(|o| &o.data) else { return };
                if buf.w != buf.h || buf.w > MAX_ICON {
                    return;
                }
                let mut s = Surface::new(0);
                import(&mut s, buf, Rect::EMPTY);
                if let Some(Obj { data: Data::Icon(px, w), .. }) = self.objs.get_mut(&obj) {
                    if s.pw > *w {
                        (*px, *w) = (s.px, s.pw);
                    }
                }
            }
            (Iface::IconManager | Iface::WindowIcon, _) => {}
            (Iface::DecoManager, 0) => self.destroyed(obj),
            (Iface::DecoManager, 1) => {
                let (id, top) = (a.uint(), a.uint());
                let surf = self.surface_of(top).unwrap_or(0);
                self.add(id, Iface::Deco, 1, Data::Surface(surf));
                self.out.event(id, 0).uint(2);
                self.reconfigure_shown(surf);
            }
            (Iface::Deco, 0) => self.destroyed(obj),
            (Iface::Deco, _) => {
                self.out.event(obj, 0).uint(2);
                let surf = self.surface_of(obj).unwrap_or(0);
                self.reconfigure_shown(surf);
            }
            (Iface::KdeManager, 0) => {
                let (id, surf) = (a.uint(), a.uint());
                self.add(id, Iface::KdeDeco, 1, Data::Surface(surf));
                self.out.event(id, 0).uint(2);
            }
            (Iface::KdeDeco, 0) => self.destroyed(obj),
            (Iface::KdeDeco, _) => {
                // request_mode: the mode stays the server's, as the
                // decoration was told when it was made. Nothing changed, so
                // nothing is confirmed: told it again, Firefox asks again,
                // thousands of times a second for as long as it runs.
                let _mode = a.uint();
            }
            _ => crate::debug!("client {}: {:?} request {op} ignored", self.pid, iface),
        }
        if a.bad {
            self.error(obj, 1, "malformed request");
        }
    }

    fn bind(&mut self, id: u32, kind: Iface, v: u32) {
        self.add(id, kind, v, Data::None);
        match kind {
            Iface::Shm => {
                self.out.event(id, 0).uint(FORMAT_ARGB);
                self.out.event(id, 0).uint(FORMAT_XRGB);
            }
            Iface::Seat => {
                self.out.event(id, 0).uint(3); // pointer and keyboard
                if v >= 2 {
                    self.out.event(id, 1).string("seat0");
                }
            }
            Iface::Output => {
                self.add(id, kind, v, Data::Monitor(0));
                self.send_output(id, v, 0);
            }
            Iface::KdeManager => {
                self.out.event(id, 0).uint(2); // default mode: the server's
            }
            Iface::IconManager => {
                self.out.event(id, 0).int(MAX_ICON); // the size it likes best
                self.out.event(id, 1);
            }
            _ => {}
        }
    }

    /// A dma-buf feedback: the render node as the main device, with one
    /// tranche of the linear ARGB and XRGB formats.
    fn send_dmabuf_feedback(&mut self, id: u32) {
        let dev = render_node().unwrap_or(0).to_le_bytes();
        let mut table = Vec::new();
        for f in DMABUF_FORMATS {
            table.extend_from_slice(&f.to_le_bytes());
            table.extend_from_slice(&[0; 4]);
            table.extend_from_slice(&0u64.to_le_bytes());
        }
        let Some(d) = sys::memfd_with("dmabuf-formats", &table) else {
            crate::warn!("client {}: no memory for the dma-buf formats", self.pid);
            return;
        };
        let indices: Vec<u8> = (0..DMABUF_FORMATS.len() as u16).flat_map(|i| i.to_le_bytes()).collect();
        self.out.event(id, 1).fd(d).uint(table.len() as u32); // format_table
        self.out.event(id, 2).array(&dev); // main_device
        self.out.event(id, 4).array(&dev); // tranche_target_device
        self.out.event(id, 5).array(&indices); // tranche_formats
        self.out.event(id, 6).uint(0); // tranche_flags
        self.out.event(id, 3); // tranche_done
        self.out.event(id, 0); // done
    }

    /// What wl_output `id` (of version `v`) says about monitor `i`: where
    /// it is (in units), its size and its scale. Windows's programs draw a
    /// pixel for each unit: to them that is what the monitor has.
    fn send_output(&mut self, id: u32, v: u32, i: usize) {
        let k = if self.windows { 1 } else { bridge::info().scale };
        let r = monitor(i);
        let (pw, ph) = (r.w * k, r.h * k);
        // About 96 dots per inch at one pixel per unit.
        let (mw, mh) = (pw * 254 / 96 / 10 / k, ph * 254 / 96 / 10 / k);
        self.out.event(id, 0).int(r.x).int(r.y).int(mw).int(mh).int(0).string("justOS").string("Display").int(0);
        self.out.event(id, 1).uint(3).int(pw).int(ph).int(60_000);
        if v >= 2 {
            self.out.event(id, 3).int(k);
        }
        if v >= 4 {
            self.out.event(id, 4).string(&format!("justOS-{}", i + 1));
            self.out.event(id, 5).string("justOS display");
        }
        if v >= 2 {
            self.out.event(id, 2);
        }
    }

    /// The place and the size in units of the monitor wl_output `out` is.
    fn send_xdg_output(&mut self, id: u32, v: u32, out: u32) {
        let (i, out_v) = match self.objs.get(&out) {
            Some(Obj { data: Data::Monitor(i), version, .. }) => (*i, *version),
            _ => return,
        };
        let r = monitor(i);
        self.out.event(id, 0).int(r.x).int(r.y);
        self.out.event(id, 1).int(r.w).int(r.h);
        if v >= 2 {
            self.out.event(id, 3).string(&format!("justOS-{}", i + 1));
            self.out.event(id, 4).string("justOS display");
        }
        // From version 3 on, that is all when the wl_output says so.
        if v < 3 {
            self.out.event(id, 2);
        } else if out_v >= 2 {
            self.out.event(out, 2);
        }
    }

    fn send_keymap(&mut self, kb: u32) {
        let text = self.keymap.text();
        let Some(d) = sys::memfd_with("xkb-keymap", &text) else {
            crate::warn!("client {}: no memory for the keymap", self.pid);
            return;
        };
        self.out.event(kb, 0).uint(1).fd(d).uint(text.len() as u32);
    }

    fn surface_request(&mut self, id: u32, op: u16, a: &mut Args<'_>) {
        if op == 0 {
            self.destroy_surface(id);
            return self.destroyed(id);
        }
        if op == 3 {
            let cb = a.uint();
            self.add(cb, Iface::Callback, 1, Data::None);
            if let Some(s) = self.surfs.get_mut(&id) {
                s.pend.frames.push(cb);
            }
            return;
        }
        let input = if op == 4 || op == 5 {
            let r = a.uint();
            Some(match self.objs.get(&r).map(|o| &o.data) {
                Some(Data::Region(reg)) => Some(reg.clone()),
                _ => None,
            })
        } else {
            None
        };
        let buffer = if op == 1 { Some(a.uint()) } else { None };
        let Some(s) = self.surfs.get_mut(&id) else { return };
        match op {
            1 => {
                let _ = (a.int(), a.int());
                s.pend.buffer = buffer;
            }
            2 => s.pend.damage = s.pend.damage.union(&sane_rect(a.int(), a.int(), a.int(), a.int())),
            4 => s.pend.opaque = input,
            5 => s.pend.input = input,
            6 => self.commit(id),
            7 => {
                let _ = a.int(); // transforms are not supported: drawn as is
            }
            8 => s.pend.scale = Some(a.int().clamp(1, gfx::MAX_SCALE)),
            9 => s.pend.bdamage = s.pend.bdamage.union(&sane_rect(a.int(), a.int(), a.int(), a.int())),
            10 => {
                let _ = (a.int(), a.int());
            }
            _ => {}
        }
    }

    /// wp_viewport: what part of the surface's content to show, and at what
    /// size; both take effect on the surface's next commit.
    fn viewport_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(surf) = self.surface_of(obj) else { return };
        if op == 0 {
            self.destroyed(obj);
        }
        let Some(s) = self.surfs.get_mut(&surf) else { return };
        match op {
            0 => {
                s.pend.view_src = Some(None);
                s.pend.view_dst = Some(None);
            }
            1 => {
                let r = [a.int(), a.int(), a.int(), a.int()];
                const UNSET: i32 = -256; // -1.0
                if r == [UNSET; 4] {
                    s.pend.view_src = Some(None);
                } else if r[0] >= 0 && r[1] >= 0 && r[2] > 0 && r[3] > 0 {
                    s.pend.view_src = Some(Some(r));
                }
            }
            2 => {
                let (w, h) = (a.int(), a.int());
                if (w, h) == (-1, -1) {
                    s.pend.view_dst = Some(None);
                } else if w > 0 && h > 0 {
                    s.pend.view_dst = Some(Some((w.min(MAX_W), h.min(MAX_H))));
                }
            }
            _ => {}
        }
    }

    fn subsurface_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(surf) = self.surface_of(obj) else { return };
        match op {
            0 => {
                let root = self.root(surf);
                self.unparent(surf);
                if let Some(s) = self.surfs.get_mut(&surf) {
                    s.role = Role::None;
                }
                self.destroyed(obj);
                if let Some(t) = root {
                    self.compose(t, None);
                }
            }
            // A sheet follows once these requests are all read.
            1 => {
                let (x, y) = (a.int(), a.int());
                if let Some(Surface { role: Role::Sub(b), .. }) = self.surfs.get_mut(&surf) {
                    (b.x, b.y) = (x.clamp(-MAX_W, MAX_W), y.clamp(-MAX_H, MAX_H));
                }
            }
            2 | 3 => {
                let sibling = a.uint();
                let Some(Surface { role: Role::Sub(b), .. }) = self.surfs.get(&surf) else { return };
                let parent = b.parent;
                if let Some(p) = self.surfs.get_mut(&parent) {
                    p.stack.retain(|&c| c != surf);
                    let at = p.stack.iter().position(|&c| c == sibling).unwrap_or(p.stack.len().saturating_sub(1));
                    let at = if op == 2 { at + 1 } else { at };
                    p.stack.insert(at.min(p.stack.len()), surf);
                }
            }
            _ => {} // sync and desync: every commit shows at once here
        }
    }

    fn xdg_surface_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(surf) = self.surface_of(obj) else { return };
        match op {
            0 => self.destroyed(obj),
            1 => {
                let id = a.uint();
                let ver = self.version(obj);
                self.add(id, Iface::Toplevel, ver, Data::Surface(surf));
                let Some(s) = self.surfs.get_mut(&surf) else { return };
                let xdg = match core::mem::replace(&mut s.role, Role::None) {
                    Role::Xdg(x) => x,
                    _ => Xdg { id: obj, ..Xdg::default() },
                };
                s.role = Role::Top(Top {
                    xdg,
                    id,
                    win: None,
                    title: String::new(),
                    app_id: String::new(),
                    min: (0, 0),
                    max: (0, 0),
                    popups: Vec::new(),
                    asked: (0, 0),
                    asked_at: 0,
                    was: (0, 0),
                    maximized: false,
                    iconic: Iconic::No,
                    nc: None,
                    key: next_key(),
                    parent: 0,
                    owner: 0,
                    at: None,
                    spot: None,
                    screen: None,
                    icon: None,
                });
            }
            2 => {
                let (id, parent_xdg, positioner) = (a.uint(), a.uint(), a.uint());
                let ver = self.version(obj);
                self.add(id, Iface::Popup, ver, Data::Surface(surf));
                let parent = self.surface_of(parent_xdg).unwrap_or(0);
                let pos = match self.objs.get(&positioner).map(|o| &o.data) {
                    Some(Data::Positioner(p)) => *p,
                    _ => Positioner::default(),
                };
                let rect = self.place(parent, &pos);
                let Some(s) = self.surfs.get_mut(&surf) else { return };
                let xdg = match core::mem::replace(&mut s.role, Role::None) {
                    Role::Xdg(x) => x,
                    _ => Xdg { id: obj, ..Xdg::default() },
                };
                s.role = Role::Popup(Pop { xdg, id, parent, rect, grab: false });
                if let Some(t) = self.root(surf) {
                    if let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get_mut(&t) {
                        top.popups.push(surf);
                    }
                }
            }
            3 => {
                let g = sane_rect(a.int(), a.int(), a.int(), a.int());
                if let Some(x) = self.surfs.get_mut(&surf).and_then(|s| s.xdg_mut()) {
                    if !g.is_empty() {
                        x.geometry = Some(g);
                    }
                }
            }
            4 => {
                let _serial = a.uint();
                if let Some(x) = self.surfs.get_mut(&surf).and_then(|s| s.xdg_mut()) {
                    x.acked = true;
                }
            }
            _ => {}
        }
    }

    fn toplevel_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(surf) = self.surface_of(obj) else { return };
        let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&surf) else {
            if op == 0 {
                self.destroyed(obj);
            }
            return;
        };
        match op {
            0 => {
                if let Some(w) = t.win.take() {
                    w.lock().ended = true;
                }
                let up = t.parent;
                let xdg = core::mem::take(&mut t.xdg);
                if let Some(s) = self.surfs.get_mut(&surf) {
                    s.role = Role::Xdg(xdg);
                }
                self.orphan(surf, up);
                // The surface may stay (a window its program hid): the
                // client hears that it has no keys, a little later as when
                // the user leaves it, for another window often gets them.
                if self.has_keys(surf) {
                    self.unfocus = Some((crate::sys::uptime_ms() + UNFOCUS_MS, surf));
                }
                if self.pointer.is_some_and(|p| p.1 == surf) {
                    self.pointer = None;
                }
                self.destroyed(obj);
            }
            1 => {
                let p = a.uint();
                let parent = match self.objs.get(&p) {
                    Some(Obj { iface: Iface::Toplevel, data: Data::Surface(s), .. }) => *s,
                    _ => 0,
                };
                self.set_parent(surf, parent);
            }
            2 => {
                t.title = plain_title(&a.text());
                if let Some(w) = &t.win {
                    w.lock().title = t.title.clone();
                }
            }
            3 => {
                t.app_id = a.text();
                self.update_own_title(surf);
            }
            7 => {
                t.max = (a.int(), a.int());
                self.update_resizable(surf);
            }
            8 => {
                t.min = (a.int(), a.int());
                self.update_resizable(surf);
            }
            // move: a press on a title row the program drew itself; the
            // desktop moves the window from there.
            5 => {
                if let Some(w) = &t.win {
                    bridge::request_move(w.lock().handle);
                }
            }
            // maximise, unmaximise: a Windows program takes a size only
            // in a state, and keeps its own while it thinks it is
            // maximised; it is maximised within the desktop's window.
            9 | 10 => {
                let on = op == 9;
                if t.maximized != on {
                    t.maximized = on;
                    if t.xdg.sent {
                        self.reconfigure(surf);
                    }
                }
            }
            // minimise (a Windows program's own button, or one that starts
            // minimised): the desktop minimises the window, and tells when
            // it comes back (`Input::Restore`).
            13 => {
                crate::debug!("minimise asked ({:?}, window: {})", t.iconic, t.win.is_some());
                if t.iconic == Iconic::No {
                    t.iconic = Iconic::Asked;
                    if let Some(w) = &t.win {
                        bridge::request_minimize(w.lock().handle, true);
                    }
                }
            }
            // resize, fullscreen: the desktop's frame does these.
            _ => {}
        }
    }

    /// Toplevel `surf` belongs to toplevel `parent` now (0: to none), here
    /// and on the desktop, which keeps it above that one. A loop is not
    /// made: a toplevel cannot belong to one of its own.
    fn set_parent(&mut self, surf: u32, parent: u32) {
        let mut key = match self.surfs.get(&parent).map(|s| &s.role) {
            Some(Role::Top(t)) => t.key,
            _ => 0,
        };
        let mut up = parent;
        for _ in 0..64 {
            match self.surfs.get(&up).map(|s| &s.role) {
                _ if up == surf => {
                    key = 0;
                    break;
                }
                Some(Role::Top(t)) => up = t.parent,
                _ => break,
            }
        }
        let parent = if key == 0 { 0 } else { parent };
        if let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&surf) {
            if t.parent != parent {
                crate::debug!("toplevel {surf} belongs to {parent}");
            }
            t.parent = parent;
        }
        self.update_own_title(surf);
    }

    /// The window's handle of toplevel `surf`, when it is on the desktop.
    fn handle_of(&self, surf: u32) -> u64 {
        match self.surfs.get(&surf).map(|s| &s.role) {
            Some(Role::Top(t)) => t.win.as_ref().map_or(0, |w| w.lock().handle),
            _ => 0,
        }
    }

    /// Toplevel `surf` of a Windows program is owned by toplevel `owner`,
    /// and goes to `at` over it.
    fn place_owned(&mut self, surf: u32, owner: u32, at: Option<(i32, i32)>) {
        let parent = self.handle_of(owner);
        let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&surf) else { return };
        if surf == owner {
            return;
        }
        crate::debug!("toplevel {surf} is owned by {owner}, at {at:?}");
        (t.owner, t.at) = (owner, at);
        if let Some(w) = t.win.clone().filter(|_| parent != 0) {
            let mut w = w.lock();
            (w.parent, w.sent.2) = (parent, parent);
            bridge::place(w.handle, parent, at);
        }
    }

    /// Toplevel `surf` of a Windows program is a sheet, at `at` of the
    /// screen; with `keys`, it has the keyboard until the user turns to
    /// something else.
    fn place_on_screen(&mut self, surf: u32, at: (i32, i32), keys: bool) {
        let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&surf) else { return };
        t.spot = Some((at, keys));
        if let Some(w) = t.win.as_ref().map(|w| w.lock()).filter(|w| w.sheet) {
            bridge::sheet(w.handle, &self.inbox, surf, 0, at, sheet_input(keys));
        }
    }

    fn tray_icon_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        if op == 0 {
            self.icons.remove(&obj);
            return self.destroyed(obj);
        }
        let Some(icon) = self.icons.get_mut(&obj) else { return };
        match op {
            // set_image: a copy, the buffer is the client's again.
            1 => {
                let b = a.uint();
                if let Some(Data::Buffer(buf)) = self.objs.get(&b).map(|o| &o.data) {
                    let mut s = Surface::new(0);
                    import(&mut s, buf, Rect::EMPTY);
                    (icon.px, icon.w, icon.changed) = (s.px, s.pw, true);
                    self.out.event(b, 0);
                }
            }
            2 => (icon.tip, icon.changed) = (a.text(), true),
            // notify
            3 => {
                let (title, text) = (a.text(), a.text());
                self.sync_icons();
                if let Some(icon) = self.icons.get(&obj) {
                    bridge::tray_note(icon.handle, &title, &text);
                }
            }
            _ => {}
        }
    }

    /// Tells the desktop of the tray icons that changed.
    fn sync_icons(&mut self) {
        for (&id, i) in self.icons.iter_mut().filter(|(_, i)| i.changed) {
            i.changed = false;
            i.handle = bridge::tray(i.handle, &self.inbox, id, &i.program, &i.tip, (&i.px, i.w), i.hidden);
        }
    }

    /// Toplevel `owner` is on the desktop, as window `handle`: the ones it
    /// owns that are there already (it came later, or was hidden) are told.
    fn adopt(&mut self, owner: u32, handle: u64) {
        for s in self.surfs.values() {
            let Role::Top(Top { win: Some(w), owner: o, at, parent: 0, .. }) = &s.role else { continue };
            if *o != owner {
                continue;
            }
            let mut w = w.lock();
            // One that had its place stays there.
            let at = if w.parent == 0 { *at } else { None };
            (w.parent, w.sent.2) = (handle, handle);
            bridge::place(w.handle, handle, at);
        }
    }

    /// Toplevel `surf` went, and `up` was its parent: the toplevels that
    /// belonged to it belong to that one now, as xdg-shell says.
    fn orphan(&mut self, surf: u32, up: u32) {
        let kids: Vec<u32> =
            self.surfs.iter().filter(|(_, s)| matches!(&s.role, Role::Top(t) if t.parent == surf)).map(|(&id, _)| id).collect();
        for k in kids {
            self.set_parent(k, up);
        }
    }

    fn update_resizable(&mut self, surf: u32) {
        if let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get(&surf) {
            // A Windows window that cannot be resized has a thinner frame
            // (a dialog's 3 pixels, a sizing frame's 4).
            let fixed = (t.min.0 > 0 && t.min == t.max) || t.nc.is_some_and(|n| n[0] < 4);
            if let Some(w) = &t.win {
                w.lock().resizable = !fixed;
            }
        }
    }

    /// Whether a toplevel draws a title row of its own: a main window (no
    /// parent) of a Windows program known to draw one ([`OWN_TITLE`]),
    /// with no Windows frame on it.
    fn update_own_title(&mut self, surf: u32) {
        if let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get(&surf) {
            let own = self.windows && t.nc.is_none() && t.parent == 0 && own_title(&t.app_id);
            if let Some(w) = &t.win {
                w.lock().own_title = own;
            }
        }
    }

    fn popup_request(&mut self, obj: u32, op: u16, a: &mut Args<'_>) {
        let Some(surf) = self.surface_of(obj) else { return };
        match op {
            0 => {
                self.close_popup(surf);
                self.destroyed(obj);
            }
            1 => {
                let _ = (a.uint(), a.uint());
                if let Some(Surface { role: Role::Popup(p), .. }) = self.surfs.get_mut(&surf) {
                    p.grab = true;
                }
                // Keys go to the menu now.
                self.focus_keyboard(Some(surf));
            }
            2 => {
                let (positioner, token) = (a.uint(), a.uint());
                let pos = match self.objs.get(&positioner).map(|o| &o.data) {
                    Some(Data::Positioner(p)) => *p,
                    _ => Positioner::default(),
                };
                let parent = match self.surfs.get(&surf) {
                    Some(Surface { role: Role::Popup(p), .. }) => p.parent,
                    _ => return,
                };
                let rect = self.place(parent, &pos);
                if let Some(Surface { role: Role::Popup(p), .. }) = self.surfs.get_mut(&surf) {
                    p.rect = rect;
                    self.out.event(obj, 2).uint(token);
                }
                self.configure_popup(surf);
            }
            _ => {}
        }
    }

    /// A popup goes: off its window, and the keyboard back to what is below.
    fn close_popup(&mut self, surf: u32) {
        let root = self.root(surf);
        if let Some(s) = self.surfs.get_mut(&surf) {
            let xdg = match core::mem::replace(&mut s.role, Role::None) {
                Role::Popup(p) => p.xdg,
                other => {
                    s.role = other;
                    return;
                }
            };
            s.role = Role::Xdg(xdg);
        }
        if let Some(t) = root {
            if let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get_mut(&t) {
                top.popups.retain(|&p| p != surf);
            }
            if self.keyboard == Some(surf) {
                let next = self.keyboard_target(t);
                self.focus_keyboard(Some(next));
            }
            if self.pointer.is_some_and(|p| p.0 == surf) {
                self.pointer = None;
            }
            self.compose(t, None);
        }
    }

    fn destroy_surface(&mut self, id: u32) {
        let root = self.root(id);
        let mut up = None;
        if let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get(&id) {
            if let Some(w) = &t.win {
                w.lock().ended = true;
            }
            up = Some(t.parent);
        }
        if matches!(self.surfs.get(&id).map(|s| &s.role), Some(Role::Popup(_))) {
            self.close_popup(id);
        }
        self.unparent(id);
        // Its subsurfaces lose their parent.
        let children: Vec<u32> = self.surfs.get(&id).map_or(Vec::new(), |s| s.stack.iter().copied().filter(|&c| c != id).collect());
        for c in children {
            if let Some(s) = self.surfs.get_mut(&c) {
                s.role = Role::None;
            }
        }
        if let Some(s) = self.surfs.remove(&id) {
            for cb in s.frames.into_iter().chain(s.pend.frames) {
                self.objs.remove(&cb);
            }
        }
        if let Some(up) = up {
            self.orphan(id, up);
        }
        // Its number may be another surface's next.
        for s in self.surfs.values_mut() {
            match &mut s.role {
                Role::Top(t) if t.owner == id => t.owner = 0,
                _ => {}
            }
        }
        if self.keyboard == Some(id) {
            self.keyboard = None;
        }
        if self.pointer.is_some_and(|p| p.0 == id || p.1 == id) {
            self.pointer = None;
        }
        if self.drag.as_ref().is_some_and(|d| d.surface == id) {
            self.drag_leaves();
        }
        if let Some(t) = root.filter(|&t| t != id) {
            self.compose(t, None);
        }
    }

    /// Takes a subsurface out of its parent's stack.
    fn unparent(&mut self, id: u32) {
        if let Some(Surface { role: Role::Sub(b), .. }) = self.surfs.get(&id) {
            let parent = b.parent;
            if let Some(p) = self.surfs.get_mut(&parent) {
                p.stack.retain(|&c| c != id);
            }
        }
    }

    // ------------------------------------------------------------------------
    // Commit

    fn commit(&mut self, id: u32) {
        let Some(s) = self.surfs.get_mut(&id) else { return };
        let pend = core::mem::take(&mut s.pend);
        let old_size = s.size();
        let old_scale = s.scale;
        let was_mapped = s.mapped;
        if let Some(k) = pend.scale {
            s.scale = k;
        }
        if let Some(input) = pend.input {
            s.input = input;
        }
        if let Some(opaque) = pend.opaque {
            s.opaque = opaque;
        }
        if let Some(v) = pend.view_src {
            s.view_src = v;
        }
        if let Some(v) = pend.view_dst {
            s.view_dst = v;
        }
        s.frames.extend(pend.frames);
        let mut dirty = None;
        if let Some(b) = pend.buffer {
            let buf = match self.objs.get(&b).map(|o| &o.data) {
                Some(Data::Buffer(buf)) => Some(buf.clone()),
                _ => None,
            };
            let s = self.surfs.get_mut(&id).unwrap();
            match buf {
                Some(buf) => {
                    let k = s.scale;
                    let damage = pend.bdamage.union(&Rect::new(pend.damage.x * k, pend.damage.y * k, pend.damage.w * k, pend.damage.h * k));
                    let full = import(s, &buf, damage);
                    s.mapped = true;
                    dirty = Some(if full { Rect::new(0, 0, MAX_W * 4, MAX_H * 4) } else { damage });
                    self.out.event(b, 0); // released: we have our copy
                }
                None => {
                    s.mapped = false;
                    s.px = Vec::new();
                    (s.pw, s.ph) = (0, 0);
                }
            }
        }
        let mut framed = false;
        if self.windows && dirty.is_some() {
            let s = self.surfs.get_mut(&id).unwrap();
            // What is on a sheet is the program's to the edge.
            let sheet = matches!(&s.role, Role::Top(Top { spot: Some(_), .. }));
            let nc = if sheet { None } else { windows_frame(s) };
            if let Role::Top(t) = &mut s.role {
                framed = t.nc != nc;
                t.nc = nc;
            }
            if framed {
                crate::debug!("windows frame {:?}", nc);
                self.update_resizable(id);
                self.update_own_title(id);
            }
        }
        let s = self.surfs.get(&id).unwrap();
        // Damage on a cropped or scaled surface is not mapped: all of it.
        let changed = framed || s.size() != old_size || s.scale != old_scale || s.mapped != was_mapped || (dirty.is_some() && s.viewported());
        // What changed, in units of the surface.
        let dirty_units = dirty.map(|d| {
            let k = s.scale.max(1);
            Rect::new(d.x / k, d.y / k, (d.right() + k - 1) / k - d.x / k, (d.bottom() + k - 1) / k - d.y / k)
        });
        match &s.role {
            Role::Top(_) => self.commit_toplevel(id, changed, dirty_units),
            Role::Popup(_) => self.commit_popup(id),
            Role::Cursor(_) if self.cursor == id => self.show_cursor(),
            _ => {}
        }
        let root = self.root(id);
        let shown = root.and_then(|t| match self.surfs.get(&t).map(|s| &s.role) {
            Some(Role::Top(top)) => top.win.clone(),
            _ => None,
        });
        match (root, shown) {
            (Some(t), Some(_)) => {
                let full = changed || !matches!(self.surfs.get(&id).map(|s| &s.role), Some(Role::Top(_)) | Some(Role::Sub(_)));
                let (ox, oy) = self.origin(id, 0);
                let part = match dirty_units {
                    _ if full => None,
                    Some(d) => Some(Rect::new(d.x + ox, d.y + oy, d.w, d.h)),
                    None => Some(Rect::EMPTY),
                };
                let on = self.shown_on(id);
                if on == t {
                    self.compose(t, part);
                } else if let Some(s) = self.sheets.get_mut(&on) {
                    let all = Rect::new(-2 * MAX_W, -2 * MAX_H, 4 * MAX_W, 4 * MAX_H);
                    let part = part.unwrap_or(all);
                    s.dirty = Some(s.dirty.map_or(part, |d| d.union(&part)));
                } else {
                    self.drawn_soon(id);
                }
            }
            _ => self.drawn_soon(id),
        }
    }

    /// Surface `id` is not on the screen (or not yet): its frame callbacks
    /// are answered soon.
    fn drawn_soon(&mut self, id: u32) {
        let at = crate::sys::uptime_ms() + 16;
        let frames = core::mem::take(&mut self.surfs.get_mut(&id).unwrap().frames);
        self.timers.extend(frames.into_iter().map(|cb| (at, cb)));
    }

    fn commit_toplevel(&mut self, id: u32, _changed: bool, _dirty: Option<Rect>) {
        // Minimised, a Windows program draws its iconic caption; drawn
        // big again, the program restored the window itself (from its
        // tray icon): the desktop shows it again.
        if let Some(s) = self.surfs.get_mut(&id) {
            let ((w, h), mapped) = (s.size(), s.mapped);
            match &mut s.role {
                Role::Top(t) if mapped && t.iconic != Iconic::No && iconic_size(w, h) => t.iconic = Iconic::Small,
                Role::Top(t) if mapped && t.iconic == Iconic::Small => {
                    crate::debug!("restored by the program: {w}x{h}");
                    t.iconic = Iconic::No;
                    if let Some(win) = &t.win {
                        bridge::request_minimize(win.lock().handle, false);
                    }
                }
                _ => {}
            }
        }
        let Some(Surface { role: Role::Top(t), mapped, .. }) = self.surfs.get(&id) else { return };
        if !t.xdg.sent {
            return self.reconfigure(id);
        }
        if t.win.is_none() && t.xdg.acked && *mapped {
            self.map_window(id);
        }
        if self.windows {
            self.grow(id);
        }
    }

    /// Tells the desktop of a Windows program that gave its window another
    /// size by itself (`SetWindowPos`: a dialog showing its details).
    fn grow(&mut self, id: u32) {
        let now = self.window_size(id);
        let Some(Surface { role: Role::Top(t), mapped: true, .. }) = self.surfs.get_mut(&id) else { return };
        let Some(win) = t.win.as_ref().filter(|_| t.spot.is_none()) else { return };
        let was = core::mem::replace(&mut t.was, now);
        let still = t.iconic == Iconic::No && !t.maximized && !iconic_size(now.0, now.1);
        if still && grows_itself(was, now, t.asked, crate::sys::uptime_ms().saturating_sub(t.asked_at)) {
            crate::debug!("the program's own size: {now:?}, was {was:?}");
            bridge::resize(win.lock().handle, now.0, now.1);
        }
    }

    fn commit_popup(&mut self, id: u32) {
        let Some(Surface { role: Role::Popup(p), .. }) = self.surfs.get(&id) else { return };
        if !p.xdg.sent {
            self.configure_popup(id);
        }
    }

    /// Shows a toplevel on the desktop, the first time it has content.
    fn map_window(&mut self, id: u32) {
        let (w, h) = self.window_size(id);
        let (title, app_id, key, parent, at) = match self.surfs.get(&id).map(|s| &s.role) {
            Some(Role::Top(t)) if t.parent == 0 => (t.title.clone(), t.app_id.clone(), t.key, t.owner, t.at),
            Some(Role::Top(t)) => (t.title.clone(), t.app_id.clone(), t.key, t.parent, None),
            _ => return,
        };
        let _ = key;
        // Office draws a soft shadow around its windows with four untitled
        // windows of its own, a few pixels thick: the desktop draws its own
        // shadow, so they are not shown (and they would get a frame).
        if self.windows && title.is_empty() && own_title(&app_id) && (w < 48 || h < 48) {
            return;
        }
        // Windows programs keep hidden helper windows of a pixel or two
        // shown (Zoom: three of 1x1); Windows shows nothing for them, here
        // they would be empty frames. One that grows is shown then.
        if self.windows && title.is_empty() && (w <= 4 || h <= 4) {
            return;
        }
        let parent = self.handle_of(parent);
        let spot = match self.surfs.get(&id).map(|s| &s.role) {
            Some(Role::Top(t)) => t.spot,
            _ => None,
        };
        // A Windows program installed from the launcher has its own icon.
        let handle = match spot {
            Some((at, keys)) => bridge::sheet(0, &self.inbox, id, 0, at, sheet_input(keys)),
            None => bridge::create(&self.inbox, id, self.pid, w, h, parent, &title, &app_id, at),
        };
        if handle == 0 {
            return;
        }
        let win = Win::new(title.clone(), w, h, handle, parent);
        win.lock().sheet = spot.is_some();
        if let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&id) {
            t.win = Some(win.clone());
            if let Some(i) = t.icon.as_ref().filter(|_| spot.is_none()) {
                bridge::icon(handle, &i.0, i.1);
            }
            // It started minimised.
            if t.iconic != Iconic::No {
                bridge::request_minimize(handle, true);
            }
        }
        if spot.is_some() {
            self.compose(id, None);
            return crate::info!("sheet {w}x{h} at {:?} of process {}", spot.map(|s| s.0), self.pid);
        }
        self.adopt(id, handle);
        self.update_resizable(id);
        self.update_own_title(id);
        // It is on every monitor, as far as the program knows: they all
        // have the same scale.
        for (out, _) in self.objects_of(Iface::Output) {
            self.out.event(id, 0).object(out);
        }
        if self.version(id) >= 6 {
            self.out.event(id, 2).int(bridge::info().scale);
        }
        self.compose(id, None);
        crate::info!("window \"{title}\" {w}x{h} of process {}", self.pid);
    }

    /// The content size of a toplevel: its window geometry, or its surface
    /// (without a Windows program's frame).
    fn window_size(&self, id: u32) -> (i32, i32) {
        let Some(s) = self.surfs.get(&id) else { return (1, 1) };
        let (w, h) = match (&s.role, s.xdg().and_then(|x| x.geometry)) {
            (Role::Top(Top { nc: Some(n), .. }), _) => {
                let (w, h) = s.size();
                (w - n[0] - n[2], h - n[1] - n[3])
            }
            (_, Some(g)) => (g.w, g.h),
            _ => s.size(),
        };
        (w.clamp(1, MAX_W), h.clamp(1, MAX_H))
    }

    /// Sends a toplevel the size it should have and its state.
    fn reconfigure(&mut self, id: u32) {
        let serial = self.next_serial();
        // As big as one monitor at most.
        let largest = bridge::info().largest;
        let Some(Surface { role: Role::Top(t), .. }) = self.surfs.get_mut(&id) else { return };
        t.xdg.sent = true;
        let (tid, xid, asked, maximized) = (t.id, t.xdg.id, t.asked, t.maximized);
        // Sizes are the window's; a Windows program's frame comes on top.
        let (ew, eh) = t.nc.map_or((0, 0), |n| (n[0] + n[2], n[1] + n[3]));
        let asked = if asked == (0, 0) { asked } else { (asked.0 + ew, asked.1 + eh) };
        // Minimised, it is not active: an active one is restored.
        let focused = t.iconic == Iconic::No && t.win.as_ref().is_some_and(|w| w.lock().focused);
        let v = self.version(tid);
        if v >= 4 {
            self.out.event(tid, 2).int(largest.0 + ew).int(largest.1 + eh);
        }
        if v >= 5 {
            // The window menu and minimising are the desktop's; maximise
            // (full screen) and minimise are there.
            let caps: Vec<u8> = [2u32, 4].iter().flat_map(|c| c.to_le_bytes()).collect();
            self.out.event(tid, 3).array(&caps);
        }
        let mut states: Vec<u32> = if focused { vec![4] } else { Vec::new() };
        // Wine takes a size only with a state: else it keeps its own and a
        // program bigger than the window is cut. The desktop places and
        // sizes its windows, as tiled ones are: left, right, top, bottom.
        if self.windows && v >= 2 && asked != (0, 0) {
            states.extend([5, 6, 7, 8]);
        }
        if maximized && asked != (0, 0) {
            states.push(1);
        }
        let states: Vec<u8> = states.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.out.event(tid, 0).int(asked.0).int(asked.1).array(&states);
        self.out.event(xid, 0).uint(serial);
    }

    /// A decoration's mode applies with the next configure: sent now if
    /// the toplevel had its first one (else its initial commit sends it).
    fn reconfigure_shown(&mut self, id: u32) {
        if matches!(self.surfs.get(&id).map(|s| &s.role), Some(Role::Top(t)) if t.xdg.sent) {
            self.reconfigure(id);
        }
    }

    fn configure_popup(&mut self, id: u32) {
        let serial = self.next_serial();
        let Some(Surface { role: Role::Popup(p), .. }) = self.surfs.get_mut(&id) else { return };
        p.xdg.sent = true;
        let (pid, xid, r) = (p.id, p.xdg.id, p.rect);
        self.out.event(pid, 0).int(r.x).int(r.y).int(r.w).int(r.h);
        self.out.event(xid, 0).uint(serial);
    }

    // ------------------------------------------------------------------------
    // Where things are

    /// The toplevel a surface shows in (through subsurfaces and popups).
    fn root(&self, mut id: u32) -> Option<u32> {
        for _ in 0..32 {
            match &self.surfs.get(&id)?.role {
                Role::Top(_) => return Some(id),
                Role::Popup(p) => id = p.parent,
                Role::Sub(b) => id = b.parent,
                _ => return None,
            }
        }
        None
    }

    /// Where a surface's top-left corner is in its window (units; the
    /// window starts at the toplevel's window geometry).
    fn origin(&self, id: u32, depth: u32) -> (i32, i32) {
        let Some(s) = self.surfs.get(&id) else { return (0, 0) };
        if depth > 32 {
            return (0, 0);
        }
        let (gx, gy) = s.geometry_offset();
        match &s.role {
            Role::Top(_) => (-gx, -gy),
            Role::Popup(p) => {
                let (px, py) = self.geometry_origin(p.parent, depth + 1);
                (px + p.rect.x - gx, py + p.rect.y - gy)
            }
            Role::Sub(b) => {
                let (px, py) = self.origin(b.parent, depth + 1);
                (px + b.x, py + b.y)
            }
            _ => (0, 0),
        }
    }

    /// Where an xdg surface's window geometry starts in its window.
    fn geometry_origin(&self, id: u32, depth: u32) -> (i32, i32) {
        let (x, y) = self.origin(id, depth);
        let (gx, gy) = self.surfs.get(&id).map_or((0, 0), |s| s.client_geometry_offset());
        (x + gx, y + gy)
    }

    /// Where a popup goes, relative to its parent's window geometry: as its
    /// positioner says, then moved (flipped, slid, shrunk, as it allows) to
    /// stay on the monitor its window is on.
    fn place(&self, parent: u32, p: &Positioner) -> Rect {
        let (ox, oy) = self.geometry_origin(parent, 0);
        let (size, screen) = match self.root(parent).and_then(|t| self.surfs.get(&t)) {
            Some(Surface { role: Role::Top(t), .. }) => match &t.win {
                Some(w) => (w.lock().area, t.screen.or(t.spot.map(|s| s.0))),
                None => (self.window_size(parent), None),
            },
            _ => ((MAX_W, MAX_H), None),
        };
        let bounds = match screen {
            Some((x, y)) => {
                let m = monitor_of(Rect::new(x, y, size.0, size.1), &screens());
                Rect::new(m.x - x - ox, m.y - y - oy, m.w, m.h)
            }
            // The desktop has not said where the window is yet: inside it.
            None => Rect::new(-ox, -oy, size.0, size.1),
        };
        place(p, bounds)
    }

    /// Is `id` shown as a sheet, over its window?
    fn floats(&self, id: u32) -> bool {
        matches!(self.surfs.get(&id).map(|s| &s.role), Some(Role::Popup(_) | Role::Sub(Sub { float: true, .. })))
    }

    /// What surface `id` is drawn on: a sheet's surface, or its toplevel.
    fn shown_on(&self, mut id: u32) -> u32 {
        for _ in 0..32 {
            match self.surfs.get(&id).map(|s| &s.role) {
                Some(Role::Sub(b)) if !b.float => id = b.parent,
                _ => break,
            }
        }
        id
    }

    /// What floats over toplevel `t`: its popups and the floating
    /// subsurfaces, bottom to top.
    fn floating(&self, t: u32) -> Vec<u32> {
        let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get(&t) else { return Vec::new() };
        let mut found = top.popups.clone();
        let mut look = vec![t];
        while let Some(id) = look.pop() {
            for &c in self.surfs.get(&id).map_or(&[][..], |s| &s.stack).iter().filter(|&&c| c != id) {
                if self.floats(c) {
                    found.push(c);
                }
                look.push(c);
            }
        }
        found
    }

    /// The part of its window that `id` takes, with the subsurfaces on it
    /// (window units; also out of the window).
    fn reach(&self, id: u32, depth: u32) -> Rect {
        let Some(s) = self.surfs.get(&id).filter(|_| depth < 32) else { return Rect::EMPTY };
        let mut r = Rect::EMPTY;
        if s.mapped {
            let ((x, y), (w, h)) = (self.origin(id, 0), s.size());
            r = Rect::new(x, y, w, h);
        }
        for &c in s.stack.iter().filter(|&&c| c != id && !self.floats(c)) {
            r = r.union(&self.reach(c, depth + 1));
        }
        r
    }

    /// The surface at (x, y) of a window, and the point on it.
    fn hit(&self, t: u32, x: i32, y: i32) -> Option<(u32, i32, i32)> {
        for &f in self.floating(t).iter().rev() {
            if let Some(h) = self.hit_tree(f, x, y, 0) {
                return Some(h);
            }
        }
        self.hit_tree(t, x, y, 0)
    }

    fn hit_tree(&self, id: u32, x: i32, y: i32, depth: u32) -> Option<(u32, i32, i32)> {
        let s = self.surfs.get(&id)?;
        if depth > 32 {
            return None;
        }
        for &c in s.stack.iter().rev() {
            if c != id {
                if self.floats(c) {
                    continue;
                }
                if let Some(h) = self.hit_tree(c, x, y, depth + 1) {
                    return Some(h);
                }
                continue;
            }
            if !s.mapped {
                continue;
            }
            let (ox, oy) = self.origin(id, 0);
            let (lx, ly) = (x - ox, y - oy);
            let (w, h) = s.size();
            let inside = lx >= 0 && ly >= 0 && lx < w && ly < h && s.input.as_ref().is_none_or(|r| r.contains(lx, ly));
            if inside {
                return Some((id, lx, ly));
            }
        }
        None
    }

    // ------------------------------------------------------------------------
    // Composing a window

    /// Draws a window's surfaces into its frame: all of it, or the part
    /// `dirty` (window units) of it.
    fn compose(&mut self, t: u32, dirty: Option<Rect>) {
        let (w, h) = self.window_size(t);
        let Some(s @ Surface { role: Role::Top(top), .. }) = self.surfs.get(&t) else { return };
        let Some(win) = top.win.clone() else { return };
        let k = s.pixel_scale().clamp(1, gfx::MAX_SCALE);
        let mut win = win.lock();
        let mut dirty = dirty;
        if win.frame.w != w || win.frame.h != h || win.frame.scale() != k {
            win.frame = Canvas::new_layer_at(w, h, k);
            dirty = None;
        }
        win.size = (w, h);
        if win.sheet {
            win.area = (w, h);
        }
        let full = Rect::new(0, 0, win.frame.pixel_width(), win.frame.pixel_height());
        let clip = dirty.map_or(full, |d| Rect::new(d.x * k, d.y * k, d.w * k, d.h * k).intersect(&full));
        if !clip.is_empty() {
            clear(&mut win.frame, clip);
            self.paint(t, &mut win.frame, clip, (0, 0), 0);
        }
        win.generation += 1;
        let (pw, ph) = (win.frame.pixel_width(), win.frame.pixel_height());
        let d = if dirty.is_none() { full } else { clip };
        bridge::present(win.handle, &win.frame.px, pw, ph, k, (d.x, d.y, d.w, d.h));
    }

    /// Draws a surface and its subsurfaces, in their order, in a frame whose
    /// corner is at `from` of the window. What floats has a frame of its own.
    fn paint(&self, id: u32, frame: &mut Canvas, clip: Rect, from: (i32, i32), depth: u32) {
        let Some(s) = self.surfs.get(&id) else { return };
        if depth > 32 {
            return;
        }
        for &c in &s.stack {
            if c != id {
                if !self.floats(c) {
                    self.paint(c, frame, clip, from, depth + 1);
                }
            } else if s.mapped && !(depth > 0 && self.windows && shadow(s)) {
                let (x, y) = self.origin(id, 0);
                blit(frame, clip, s, x - from.0, y - from.1);
            }
        }
    }

    /// Shows what floats over the windows as it is now, each on a sheet, and
    /// takes the sheets away of what is gone.
    fn sync_sheets(&mut self) {
        let mut now: Vec<(u32, u64)> = Vec::new();
        for (&t, s) in &self.surfs {
            let Role::Top(Top { win: Some(w), .. }) = &s.role else { continue };
            // On a sheet itself (the menu of a tray icon): no window has it.
            let handle = w.lock().handle;
            if handle != 0 {
                now.extend(self.floating(t).into_iter().map(|f| (f, handle)));
            }
        }
        now.retain(|&(f, _)| !self.reach(f, 0).is_empty() && !(self.windows && self.surfs.get(&f).is_some_and(shadow)));
        self.sheets.retain(|id, _| now.iter().any(|n| n.0 == *id));
        for (id, parent) in now {
            self.show_sheet(id, parent);
        }
    }

    fn show_sheet(&mut self, id: u32, parent: u64) {
        let at = self.reach(id, 0);
        let (w, h) = (at.w.clamp(1, MAX_W), at.h.clamp(1, MAX_H));
        let Some(s) = self.surfs.get(&id) else { return };
        let k = s.pixel_scale().clamp(1, gfx::MAX_SCALE);
        // An input region with nothing in it: the pointer goes through.
        let blind = s.input.as_ref().is_some_and(|r| r.0.iter().all(|(add, r)| !add || r.is_empty()));
        let told = (parent, (at.x, at.y), if blind { wb::SHEET_BLIND } else { wb::SHEET_POINTER });
        let mut sheet = match self.sheets.remove(&id) {
            Some(mut s) => {
                if s.told != told {
                    s.told = told;
                    bridge::sheet(s.handle, &self.inbox, id, told.0, told.1, told.2);
                }
                s
            }
            None => {
                let handle = bridge::sheet(0, &self.inbox, id, told.0, told.1, told.2);
                if handle == 0 {
                    return;
                }
                Sheet { handle, told, frame: Canvas::new_layer(1, 1), dirty: Some(at) }
            }
        };
        if (sheet.frame.w, sheet.frame.h, sheet.frame.scale()) != (w, h, k) {
            sheet.frame = Canvas::new_layer_at(w, h, k);
            sheet.dirty = Some(at);
        }
        if let Some(d) = sheet.dirty.take() {
            let full = Rect::new(0, 0, w * k, h * k);
            let clip = Rect::new((d.x - at.x) * k, (d.y - at.y) * k, d.w * k, d.h * k).intersect(&full);
            if !clip.is_empty() {
                clear(&mut sheet.frame, clip);
                self.paint(id, &mut sheet.frame, clip, (at.x, at.y), 0);
            }
            let clip = if clip.is_empty() { Rect::EMPTY } else { clip };
            bridge::present(sheet.handle, &sheet.frame.px, w * k, h * k, k, (clip.x, clip.y, clip.w, clip.h));
        }
        self.sheets.insert(id, sheet);
    }

    // ------------------------------------------------------------------------
    // Input

    fn input(&mut self, t: u32, ev: Input) {
        // Input the desktop sent before the client closed the window (its
        // requests are read first): naming a surface the client destroyed
        // in an event is a protocol error for libwayland, and Wine then ends
        // the program with exit code 1 (the .NET installer AutoCAD runs
        // "failed" so, after installing everything).
        match ev {
            Input::Drawn if self.sheets.contains_key(&t) => return self.drawn(t),
            Input::Tray(button, clicks, x, y) => {
                if self.icons.contains_key(&t) {
                    self.out.event(t, 0).uint(button).uint(clicks).int(x).int(y);
                }
                return;
            }
            _ => {}
        }
        if !matches!(self.surfs.get(&t).map(|s| &s.role), Some(Role::Top(_))) {
            return;
        }
        let time = now();
        match ev {
            Input::Motion(x, y) => {
                let mut hit = self.hit(t, x, y);
                self.outside = false;
                if let Some((s, _)) = self.pointer.filter(|_| hit.is_none() && !self.buttons.is_empty()) {
                    // Dragged out of everything (text being selected): the
                    // surface that was pressed goes on hearing of it.
                    let (ox, oy) = self.origin(s, 0);
                    hit = Some((s, x - ox, y - oy));
                    self.outside = true;
                }
                let serial = self.next_serial();
                let pointers = self.objects_of(Iface::Pointer);
                match (self.pointer, hit) {
                    (Some((old, _)), Some((s, lx, ly))) if old == s => {
                        for &(p, _) in &pointers {
                            self.out.event(p, 2).uint(time).fixed(lx).fixed(ly);
                        }
                    }
                    (old, Some((s, lx, ly))) => {
                        for &(p, _) in &pointers {
                            if let Some((o, _)) = old {
                                self.out.event(p, 1).uint(serial).object(o);
                            }
                            self.out.event(p, 0).uint(serial).object(s).fixed(lx).fixed(ly);
                        }
                        self.pointer = Some((s, t));
                    }
                    (Some((o, _)), None) => {
                        for &(p, _) in &pointers {
                            self.out.event(p, 1).uint(serial).object(o);
                        }
                        self.pointer = None;
                    }
                    (None, None) => {}
                }
                self.pointer_frame(&pointers);
            }
            Input::Leave => self.pointer_leaves(),
            Input::Button(b, down) => {
                self.buttons.retain(|&x| x != b);
                let in_popup = self.pointer.is_some_and(|(s, _)| self.in_popup(s));
                if down && !in_popup && self.grabbing(t) {
                    // A click beside an open menu closes it.
                    self.dismiss_popups(t);
                    return;
                }
                if self.pointer.is_none() {
                    return;
                }
                let serial = self.next_serial();
                let pointers = self.objects_of(Iface::Pointer);
                for &(p, _) in &pointers {
                    self.out.event(p, 3).uint(serial).uint(time).uint(b).uint(down as u32);
                }
                self.pointer_frame(&pointers);
                if down {
                    self.buttons.push(b);
                } else if self.outside && self.buttons.is_empty() {
                    self.pointer_leaves();
                }
            }
            Input::Scroll(lines, cols) => {
                if self.pointer.is_none() {
                    return;
                }
                let pointers = self.objects_of(Iface::Pointer);
                for &(p, v) in &pointers {
                    if v >= 5 {
                        self.out.event(p, 6).uint(0); // a wheel
                    }
                    // Axis 0 is vertical, 1 horizontal; ten units a notch.
                    for (axis, n) in [(0, lines), (1, cols)] {
                        if n == 0 {
                            continue;
                        }
                        if v >= 5 {
                            self.out.event(p, 8).uint(axis).int(n);
                        }
                        self.out.event(p, 4).uint(time).uint(axis).fixed(n * 10);
                    }
                }
                self.pointer_frame(&pointers);
            }
            Input::Key(code, held) => {
                self.held = held;
                if let Some(k) = keymap::decode(code) {
                    self.key(t, k, time);
                }
            }
            Input::Focus(on, held) => {
                self.held = held;
                if let Some(Surface { role: Role::Top(Top { win: Some(w), .. }), .. }) = self.surfs.get(&t) {
                    w.lock().focused = on;
                }
                // Losing the focus takes the keys away only from this
                // window: they may have gone to another of the client's
                // already (its dialog, raised over it).
                if on {
                    let target = self.keyboard_target(t);
                    self.unfocus = None;
                    self.focus_keyboard(Some(target));
                } else if self.has_keys(t) {
                    // The client is told a little later: had it another
                    // window that gets them, it would think that the user
                    // left it (a game would pause for its own dialog).
                    self.unfocus = Some((crate::sys::uptime_ms() + UNFOCUS_MS, t));
                }
                // The user turned to something else: open menus go.
                if !on && self.grabbing(t) {
                    self.dismiss_popups(t);
                }
                if let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get(&t) {
                    if top.xdg.sent {
                        self.reconfigure(t);
                    }
                }
            }
            Input::Resize(w, h) => {
                let now = self.window_size(t);
                let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get_mut(&t) else { return };
                let before = core::mem::replace(&mut top.asked, (w, h));
                if (before, now) != ((w, h), (w, h)) {
                    top.asked_at = crate::sys::uptime_ms();
                }
                if let Some(win) = &top.win {
                    win.lock().area = (w, h);
                }
                // A size asked before (that the program may have taken)
                // is put right as well.
                if before != (w, h) || self.window_size(t) != (w, h) {
                    self.reconfigure(t);
                }
                self.compose(t, None);
            }
            Input::Moved(x, y, serial) => {
                let Some(s) = self.surfs.get_mut(&t) else { return };
                let (gx, gy) = s.geometry_offset();
                if let Role::Top(top) = &mut s.role {
                    top.screen = Some((x, y));
                }
                for (p, v) in self.objects_of(Iface::Placement) {
                    if v >= 2 {
                        self.out.event(p, 0).object(t).int(x - gx).int(y - gy).uint(serial);
                    }
                }
            }
            Input::Drop(x, y, wb::DROP_OVER) => self.drag_over(t, x, y),
            Input::Drop(_, _, wb::DROP_DONE) => self.drag_done(),
            Input::Drop(..) => self.drag_leaves(),
            Input::Cancel => {
                self.dismiss_popups(t);
                for (p, v) in self.objects_of(Iface::Placement) {
                    if v >= 2 {
                        self.out.event(p, 1).object(t);
                    }
                }
            }
            Input::Relative(dx, dy) => {
                if self.pointer.is_none() {
                    return;
                }
                let us = crate::sys::uptime_ms().wrapping_mul(1000);
                let pointers = self.objects_of(Iface::Pointer);
                for (r, _) in self.objects_of(Iface::RelPointer) {
                    self.out.event(r, 0).uint((us >> 32) as u32).uint(us as u32).fixed(dx).fixed(dy).fixed(dx).fixed(dy);
                }
                self.pointer_frame(&pointers);
            }
            Input::Drawn => self.drawn(t),
            Input::Tray(..) => {}
            // Back from the dock: active, which a Windows program takes
            // as its restore.
            Input::Restore => {
                crate::debug!("restore from the desktop");
                let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get_mut(&t) else { return };
                top.iconic = Iconic::No;
                if let Some(w) = &top.win {
                    w.lock().focused = true;
                }
                if top.xdg.sent {
                    self.reconfigure(t);
                }
            }
            Input::Close => {
                if let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get(&t) {
                    let id = top.id;
                    self.out.event(id, 1);
                }
            }
        }
    }

    /// Tells the desktop how surface `surf`'s window holds the pointer
    /// (`wb::POINTER_*`).
    /// The desktop's handle of what the pointer is on: a window, or a sheet
    /// that has it to itself (0: nothing of this client's).
    fn pointed(&self) -> u64 {
        let Some((_, t)) = self.pointer else { return 0 };
        match self.surfs.get(&t).map(|s| &s.role) {
            Some(Role::Top(Top { win: Some(w), .. })) => w.lock().handle,
            _ => self.sheets.get(&t).map_or(0, |s| s.handle),
        }
    }

    /// The pointer gets the picture its surface has now.
    fn show_cursor(&self) {
        let Some(s) = self.surfs.get(&self.cursor) else { return };
        let Role::Cursor(hot) = s.role else { return };
        if s.mapped && s.pw > 0 {
            bridge::cursor_picture(self.pointed(), &s.px, s.pw, hot, s.size());
        } else {
            bridge::cursor(self.pointed(), wb::CURSOR_NONE);
        }
    }

    fn constrain(&mut self, surf: u32, mode: u64) {
        let Some(t) = self.root(surf) else { return };
        if let Some(Surface { role: Role::Top(Top { win: Some(w), .. }), .. }) = self.surfs.get(&t) {
            bridge::constrain(w.lock().handle, mode);
        }
    }

    fn pointer_frame(&mut self, pointers: &[(u32, u32)]) {
        for &(p, v) in pointers {
            if v >= 5 {
                self.out.event(p, 5);
            }
        }
    }

    fn in_popup(&self, mut s: u32) -> bool {
        for _ in 0..32 {
            match self.surfs.get(&s).map(|x| &x.role) {
                Some(Role::Popup(_)) => return true,
                Some(Role::Sub(b)) => s = b.parent,
                _ => return false,
            }
        }
        false
    }

    /// Does a menu of window `t` hold the pointer and keyboard?
    fn grabbing(&self, t: u32) -> bool {
        match self.surfs.get(&t).map(|s| &s.role) {
            Some(Role::Top(top)) => top.popups.iter().any(|p| matches!(self.surfs.get(p).map(|s| &s.role), Some(Role::Popup(pp)) if pp.grab)),
            _ => false,
        }
    }

    /// Tells every popup of window `t` to go, the top one first.
    fn dismiss_popups(&mut self, t: u32) {
        let popups = match self.surfs.get(&t).map(|s| &s.role) {
            Some(Role::Top(top)) => top.popups.clone(),
            _ => return,
        };
        for p in popups.into_iter().rev() {
            if let Some(Surface { role: Role::Popup(pp), .. }) = self.surfs.get(&p) {
                let id = pp.id;
                self.out.event(id, 1);
            }
        }
    }

    /// Where keys go in window `t`: its top grabbing menu, or itself.
    fn keyboard_target(&self, t: u32) -> u32 {
        if let Some(Surface { role: Role::Top(top), .. }) = self.surfs.get(&t) {
            for &p in top.popups.iter().rev() {
                if matches!(self.surfs.get(&p).map(|s| &s.role), Some(Role::Popup(pp)) if pp.grab) {
                    return p;
                }
            }
        }
        t
    }

    /// The client made `source` the selection: its text goes to justOS's
    /// clipboard, read by a thread of its own.
    fn set_selection(&mut self, source: u32) {
        let (mime, types) = match self.objs.get(&source) {
            Some(Obj { data: Data::Source(m), .. }) => {
                (TEXT_TYPES.iter().find(|t| m.iter().any(|x| x == *t)).map(|t| t.to_string()), rich_types(m))
            }
            _ => (None, Vec::new()),
        };
        if let Some(old) = self.clip.source.take() {
            if old != source && self.objs.contains_key(&old) {
                self.out.event(old, 2);
            }
        }
        let Some(mime) = mime else {
            // No text: an image, say.
            if !types.is_empty() {
                let n = put("", types, &self.inbox);
                self.clip.source = Some(source);
                self.clip.own.store(if n == 0 { u64::MAX } else { n }, Ordering::Relaxed);
            }
            return;
        };
        let Ok((r, w)) = sys::transfer_pipe() else { return };
        self.clip.source = Some(source);
        self.clip.own.store(0, Ordering::Relaxed);
        self.out.event(source, 1).string(&mime).fd(w);
        let own = self.clip.own.clone();
        let (pid, inbox) = (self.pid, self.inbox.clone());
        std::thread::spawn(move || {
            match sys::read_all(r.as_raw_fd(), wb::CLIP_MAX as usize, CLIP_TIME) {
                Some(b) => {
                    let text = String::from_utf8_lossy(&b);
                    let text = text.trim_end_matches('\0');
                    // 0: justOS did not take it (u64::MAX: no copy of its).
                    let n = put(text, types, &inbox);
                    own.store(if n == 0 { u64::MAX } else { n }, Ordering::Relaxed);
                }
                None => {
                    crate::debug!("client {pid}: the selection's text did not come");
                    own.store(u64::MAX, Ordering::Relaxed);
                }
            }
        });
    }

    /// Others want the client's selection: it writes it to them itself.
    fn give_selection(&mut self) {
        for (mime, to) in self.inbox.take_asks() {
            match self.clip.source {
                Some(src) if self.objs.contains_key(&src) => {
                    self.out.event(src, 1).string(&mime).fd(to);
                }
                _ => {}
            }
        }
    }

    /// A new data offer, told to data device `dev`.
    fn new_offer(&mut self, dev: u32, version: u32, data: Data) -> u32 {
        let id = self.clip.next_id;
        self.clip.next_id = if id == u32::MAX { 0xff00_0000 } else { id + 1 };
        self.objs.insert(id, Obj { iface: Iface::DataOffer, version, data });
        self.out.event(dev, 0).uint(id);
        id
    }

    /// Files are carried over toplevel `t`, at (x, y): as in any drag of
    /// Wayland's, whose source is justOS.
    fn drag_over(&mut self, t: u32, x: i32, y: i32) {
        let Some((s, lx, ly)) = self.hit(t, x, y) else { return self.drag_leaves() };
        if let Some(d) = self.drag.as_ref().filter(|d| d.surface == s && !d.dropped) {
            for &(dev, _) in &d.offers {
                self.out.event(dev, 3).uint(now()).fixed(lx).fixed(ly);
            }
            return;
        }
        self.drag_leaves();
        let list = Arc::new(uri_list(&bridge::drop_get(self.handle_of(t))));
        let serial = self.next_serial();
        let mut offers = Vec::new();
        for (dev, ver) in self.objects_of(Iface::DataDevice) {
            let id = self.new_offer(dev, ver, Data::Files(list.clone()));
            self.out.event(id, 0).string(FILES_TYPE);
            if ver >= 3 {
                self.out.event(id, 1).uint(1);
            }
            self.out.event(dev, 1).uint(serial).object(s).fixed(lx).fixed(ly).object(id);
            offers.push((dev, id));
        }
        self.drag = Some(Drag { surface: s, offers, accepted: None, dropped: false });
    }

    fn drag_leaves(&mut self) {
        for (dev, _) in self.drag.take().map_or(Vec::new(), |d| d.offers) {
            self.out.event(dev, 2);
        }
    }

    /// The files were let go: the client has them if it said it takes them.
    fn drag_done(&mut self) {
        match self.drag.as_mut() {
            Some(d) if d.accepted.is_none() => d.dropped = true,
            Some(d) if d.accepted == Some(true) => {
                for (dev, _) in self.drag.take().map_or(Vec::new(), |d| d.offers) {
                    self.out.event(dev, 4);
                }
            }
            _ => self.drag_leaves(),
        }
    }

    fn drag_answer(&mut self, offer: u32, takes: bool) {
        let Some(d) = self.drag.as_mut().filter(|d| d.offers.iter().any(|o| o.1 == offer)) else { return };
        d.accepted = Some(takes);
        if d.dropped {
            self.drag_done();
        }
    }

    /// Follows justOS's clipboard: a new copy cancels the client's source,
    /// and is offered to it when it has the keyboard. Wine's clients always
    /// hear of it: it keeps the clipboard in its desktop process
    /// (explorer.exe), which has no window.
    fn sync_clip(&mut self) {
        if self.objects_of(Iface::DataDevice).is_empty() && self.clip.source.is_none() {
            return;
        }
        let serial = bridge::clip_serial();
        if serial == 0 || serial == self.clip.told {
            return;
        }
        let own = self.clip.own.load(Ordering::Relaxed);
        if self.clip.source.is_some() && own == 0 {
            // Its text is on the way: nothing to tell yet.
            return;
        }
        if own == serial {
            // The client's own copy.
            self.clip.told = serial;
            return;
        }
        if let Some(src) = self.clip.source.take() {
            if self.objs.contains_key(&src) {
                self.out.event(src, 2);
            }
        }
        // The others hear of it with the keyboard, as the protocol has it:
        // Qt 6 falls over a selection that comes while it is starting.
        if !self.windows && self.keyboard.is_none() {
            return;
        }
        let (text, serial) = bridge::clip_get();
        self.clip.told = serial;
        self.clip.text = Arc::new(text);
        let mut types = copied().as_ref().filter(|c| c.serial == serial).map_or(Vec::new(), |c| c.types.clone());
        if !self.clip.text.is_empty() {
            types.extend(TEXT_TYPES.iter().map(|t| t.to_string()));
        }
        for (dev, ver) in self.objects_of(Iface::DataDevice) {
            if types.is_empty() {
                self.out.event(dev, 5).object(0);
                continue;
            }
            let id = self.new_offer(dev, ver, Data::None);
            for t in &types {
                self.out.event(id, 0).string(t);
            }
            self.out.event(dev, 5).object(id);
        }
    }

    fn focus_keyboard(&mut self, to: Option<u32>) {
        if self.keyboard == to {
            return;
        }
        let serial = self.next_serial();
        let keyboards = self.objects_of(Iface::Keyboard);
        if let Some(old) = self.keyboard.take() {
            for &(k, _) in &keyboards {
                self.out.event(k, 2).uint(serial).object(old);
            }
        }
        if let Some(new) = to {
            let (ctrl, alt, shift) = keymap::mods_of(self.held);
            self.mods = (shift as u32 * keymap::SHIFT) | (ctrl as u32 * keymap::CTRL) | (alt as u32 * keymap::ALT);
            for &(k, _) in &keyboards {
                self.out.event(k, 1).uint(serial).object(new).array(&[]);
                self.out.event(k, 4).uint(serial).uint(self.mods).uint(0).uint(0).uint(0);
            }
            self.keyboard = Some(new);
        }
    }

    fn set_mods(&mut self, mods: u32, keyboards: &[(u32, u32)]) {
        if mods == self.mods {
            return;
        }
        self.mods = mods;
        let serial = self.next_serial();
        for &(k, _) in keyboards {
            self.out.event(k, 4).uint(serial).uint(mods).uint(0).uint(0).uint(0);
        }
    }

    fn key(&mut self, t: u32, ev: keymap::KeyEvent, time: u32) {
        let Some((press, grew)) = self.keymap.press(ev.key) else { return };
        let target = self.keyboard_target(t);
        self.focus_keyboard(Some(target));
        let keyboards = self.objects_of(Iface::Keyboard);
        if grew {
            for &(k, _) in &keyboards {
                self.send_keymap(k);
            }
        }
        let shift = if matches!(ev.key, keymap::Key::Char(_)) { press.shift } else { ev.shift };
        let mods = (shift as u32 * keymap::SHIFT) | (ev.ctrl as u32 * keymap::CTRL) | (ev.alt as u32 * keymap::ALT);
        // The modifier keys go down before the key and up after it, as on a
        // keyboard: programs that keep a key state of their own from key
        // events (Windows programs, through Wine) see Shift held too.
        let modkeys: Vec<u32> = [(keymap::SHIFT, keymap::KEY_SHIFT), (keymap::CTRL, keymap::KEY_CTRL), (keymap::ALT, keymap::KEY_ALT)]
            .iter()
            .filter(|&&(m, _)| mods & m != 0)
            .map(|&(_, key)| key - 8)
            .collect();
        let send = |this: &mut Self, code: u32, state: u32| {
            let serial = this.next_serial();
            for &(k, _) in &keyboards {
                this.out.event(k, 3).uint(serial).uint(time).uint(code).uint(state);
            }
        };
        for &m in &modkeys {
            send(self, m, 1);
        }
        self.set_mods(mods, &keyboards);
        let code = press.code - 8;
        for state in [1u32, 0] {
            send(self, code, state);
        }
        for &m in modkeys.iter().rev() {
            send(self, m, 0);
        }
        // Back to what is held now.
        let (ctrl, alt, shift) = keymap::mods_of(self.held);
        let held = (shift as u32 * keymap::SHIFT) | (ctrl as u32 * keymap::CTRL) | (alt as u32 * keymap::ALT);
        self.set_mods(held, &keyboards);
    }

    /// The desktop showed window `t`: its frame callbacks are answered.
    fn drawn(&mut self, t: u32) {
        // On it, or on nothing any more (a popup that went).
        let mine = |s: u32| match self.shown_on(s) {
            on if on == t => true,
            on => self.root(s) == Some(t) && !self.sheets.contains_key(&on),
        };
        let ids: Vec<u32> = self.surfs.keys().copied().filter(|&s| mine(s)).collect();
        let time = now();
        for s in ids {
            let frames = core::mem::take(&mut self.surfs.get_mut(&s).unwrap().frames);
            for cb in frames {
                self.done(cb, time);
            }
        }
    }

    fn done(&mut self, cb: u32, time: u32) {
        if self.objs.get(&cb).is_some_and(|o| o.iface == Iface::Callback) {
            self.out.event(cb, 0).uint(time);
            self.destroyed(cb);
        }
    }

    fn fire_timers(&mut self) {
        let t = crate::sys::uptime_ms();
        let due: Vec<u32> = self.timers.iter().filter(|x| x.0 <= t).map(|x| x.1).collect();
        self.timers.retain(|x| x.0 > t);
        let time = now();
        for cb in due {
            self.done(cb, time);
        }
        if let Some((_, w)) = self.unfocus.filter(|u| u.0 <= t) {
            self.unfocus = None;
            if self.has_keys(w) {
                self.focus_keyboard(None);
            }
        }
    }

    /// Does toplevel `t`, or a menu of its, have the keys?
    fn has_keys(&self, t: u32) -> bool {
        self.keyboard.is_some_and(|k| self.root(k).is_none_or(|r| r == t))
    }

    fn pointer_leaves(&mut self) {
        self.buttons.clear();
        self.outside = false;
        let Some((o, _)) = self.pointer.take() else { return };
        let serial = self.next_serial();
        let pointers = self.objects_of(Iface::Pointer);
        for &(p, _) in &pointers {
            self.out.event(p, 1).uint(serial).object(o);
        }
        self.pointer_frame(&pointers);
    }
}

/// Are `have` pixels of content shown on `room` pixels as they are? Yes when
/// only the rounding to units (of `k` pixels) sets them apart: stretched,
/// one column in the middle would come twice.
fn as_drawn(have: i32, room: i32, k: i32) -> bool {
    (have - room).abs() <= k
}

/// Copies a buffer into a surface's content: what `damage` covers (buffer
/// pixels), or all of it when its size changed. True when it was all.
fn import(s: &mut Surface, b: &Buf, damage: Rect) -> bool {
    let Some(shm) = &b.shm else { return false };
    let size = shm.remap();
    let full = s.pw != b.w || s.ph != b.h || s.px.len() != (b.w * b.h) as usize;
    if full {
        s.px = vec![0; (b.w * b.h) as usize];
        (s.pw, s.ph) = (b.w, b.h);
    }
    let all = Rect::new(0, 0, b.w, b.h);
    let r = if full { all } else { damage.intersect(&all) };
    if r.is_empty() {
        return full;
    }
    // The damaged rows in one read (one syscall, not one per row): from the
    // first damaged pixel to the last, as far as the pool goes.
    let stride = b.stride as u64;
    let width = r.w as usize * 4;
    let first = b.off + r.y as u64 * stride + r.x as u64 * 4;
    let span = (r.h as u64 - 1) * stride + width as u64;
    let mut block = vec![0u8; span.min(size.saturating_sub(first)) as usize];
    let got = shm.read_at(first, &mut block, size);
    block.truncate(got);
    let mut row = vec![0u8; width];
    // Pixels to units, for the opaque region.
    let (sx0, sy0, sw, sh) = s.source_px();
    let (uw, uh) = s.size();
    let viewported = s.viewported();
    let k = s.scale.max(1);
    let opaque = s.opaque.take();
    let unit = |x: i32, y: i32| {
        if viewported {
            ((x - sx0) as i64 * uw as i64 / sw.max(1) as i64, (y - sy0) as i64 * uh as i64 / sh.max(1) as i64)
        } else {
            ((x / k) as i64, (y / k) as i64)
        }
    };
    for y in r.y..r.bottom() {
        let at = ((y - r.y) as u64 * stride) as usize;
        let have = block.get(at..).map_or(&[][..], |b| &b[..b.len().min(width)]);
        row[..have.len()].copy_from_slice(have);
        row[have.len()..].fill(0);
        let dst = &mut s.px[(y * b.w + r.x) as usize..(y * b.w + r.right()) as usize];
        for (i, (d, p)) in dst.iter_mut().zip(row.as_chunks::<4>().0).enumerate() {
            let v = u32::from_le_bytes(*p);
            let solid = b.format == FORMAT_XRGB
                || opaque.as_ref().is_some_and(|o| {
                    let (ux, uy) = unit(r.x + i as i32, y);
                    o.contains(ux as i32, uy as i32)
                });
            *d = if solid { v | 0xff00_0000 } else { unpremultiply(v) };
        }
    }
    s.opaque = opaque;
    full
}

/// Whether a window that was `was` big and is `now` got that size from its
/// program: not the size the desktop asked for, `ago` ms before, nor the one
/// a program with sizes of its own (a terminal's cells) makes of it.
fn grows_itself(was: (i32, i32), now: (i32, i32), asked: (i32, i32), ago: u64) -> bool {
    const ANSWER_MS: u64 = 1500;
    was != (0, 0) && was != now && now != asked && (asked == (0, 0) || ago > ANSWER_MS)
}

/// The frame a Windows program draws around a window, as Wine does under
/// Wayland (it has no other way): borders, and a title bar in the colours
/// justOS's Wine settings give it (tools/linux/winelook.py), active and
/// not. Found on the content, it is left out of the window: the desktop
/// frames it, with its own title and buttons. Returns its edges in units
/// (left, top, right, bottom), None when there is none: windows without a
/// title bar, or programs that set a window geometry of their own (one
/// that is all of the surface, as Wine's, is none).
fn windows_frame(s: &Surface) -> Option<[i32; 4]> {
    const ACTIVE: u32 = 0x1b_1a1e;
    const INACTIVE: u32 = 0x1b_1a1d;
    if let Some(g) = s.xdg().and_then(|x| x.geometry) {
        if (g.x, g.y) != (0, 0) || (g.w, g.h) != s.size() {
            return None;
        }
    }
    // Only the part of the content that is shown (Wine's buffers are larger
    // than its windows, a viewport source cutting them).
    let (x0, y0, w, h) = s.source_px();
    let title = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && x < w
            && y < h
            && s.px.get(((y0 + y) * s.pw + x0 + x) as usize).is_some_and(|&v| matches!(v & 0xff_ffff, ACTIVE | INACTIVE))
    };
    // The border is as wide on every side; the title bar's two ends (the
    // icon is a little inside the left one, the buttons inside the right).
    let Some(b) = (0..12).find(|&b| title(b, b + 1) && title(w - 1 - b, b + 1)) else {
        // No title bar of Wine's: a frame of its alone, round a window
        // that has no caption (Office's installer, a dialog drawn as a
        // popup), unless the program draws its own title row there.
        if matches!(&s.role, Role::Top(t) if own_title(&t.app_id)) {
            return None;
        }
        return bare_frame(s);
    };
    let r = w - 1 - b;
    let mut bottom = b;
    while bottom < h && title(r, bottom) {
        bottom += 1;
    }
    if !(8..=96).contains(&(bottom - b)) || bottom + b >= h {
        return None;
    }
    let (uw, _) = s.size();
    // Up to the next unit: no line of the frame stays in sight.
    let units = |v: i32| ((v as i64 * uw as i64 + w as i64 - 1) / w.max(1) as i64) as i32;
    Some([units(b), units(bottom), units(b), units(b)])
}

/// The frame Wine draws round a window without a caption, in the colours
/// winelook.py gives Windows's 3D elements (tools/linux/winelook.py): the
/// desktop frames the window, so it is left out, as a frame with a title
/// bar is ([`windows_frame`]). Known by its lines, each of one colour all
/// along its side:
///  - a thin border (`WS_BORDER`): one line of WindowFrame;
///  - a dialog frame (`WS_DLGFRAME`, `DS_MODALFRAME`): a raised edge
///    (ButtonLight then ButtonHilight at the left and top, ButtonDkShadow
///    then ButtonShadow at the right and bottom) and a line of ButtonFace;
///  - a sizing frame (`WS_THICKFRAME`): the same with two of ButtonFace.
/// Returns the frame's width on each side (left, top, right, bottom;
/// units), as [`windows_frame`].
fn bare_frame(s: &Surface) -> Option<[i32; 4]> {
    const FRAME: u32 = 0x0e_0d10;
    const LIGHT: u32 = 0x3c_3a42;
    const HILIGHT: u32 = 0x4e_4c54;
    const FACE: u32 = 0x2c_2b31;
    const SHADOW: u32 = 0x16_1519;
    const DARK: u32 = 0x0e_0d10;
    if let Some(g) = s.xdg().and_then(|x| x.geometry) {
        if (g.x, g.y) != (0, 0) || (g.w, g.h) != s.size() {
            return None;
        }
    }
    let (x0, y0, w, h) = s.source_px();
    if w < 48 || h < 32 {
        return None;
    }
    let px = |x: i32, y: i32| s.px.get(((y0 + y) * s.pw + x0 + x) as usize).map_or(u32::MAX, |&v| v & 0xff_ffff);
    // Line `k` in from a side (0: the outermost) is all of `colour`,
    // checked at 16 points along the side, away from its corners.
    let n = 16;
    let line = |side: usize, k: i32, colour: u32| {
        (0..n).all(|i| {
            let (x, y) = match side {
                0 => (k, 8 + (h - 16) * i / (n - 1)),
                1 => (8 + (w - 16) * i / (n - 1), k),
                2 => (w - 1 - k, 8 + (h - 16) * i / (n - 1)),
                _ => (8 + (w - 16) * i / (n - 1), h - 1 - k),
            };
            px(x, y) == colour
        })
    };
    let all = |k: i32, lt: u32, rb: u32| line(0, k, lt) && line(1, k, lt) && line(2, k, rb) && line(3, k, rb);
    let width = if all(0, LIGHT, DARK) && all(1, HILIGHT, SHADOW) && all(2, FACE, FACE) {
        // Two lines of ButtonFace: a sizing frame, unless the window's own
        // content goes on in that colour (a dialog's), where one line more
        // or less is not seen.
        if all(3, FACE, FACE) && !all(4, FACE, FACE) {
            4
        } else {
            3
        }
    } else if all(0, FRAME, FRAME) && !all(1, FRAME, FRAME) {
        1
    } else {
        return None;
    };
    let (uw, _) = s.size();
    let u = (width as i64 * uw as i64 / w.max(1) as i64) as i32;
    Some([u, u, u, u])
}

/// A title as it is shown: without the invisible marks that set the
/// direction of text (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069),
/// which Office puts round its windows' titles ("\u{202a}Microsoft 365 e
/// Office\u{202c}") and the desktop's typeface would draw as boxes.
fn plain_title(t: &str) -> String {
    t.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect()
}

/// Windows programs (as Wine names them: the program's file) whose main
/// windows draw their own title row, with their own window buttons at the
/// right: Microsoft Office's, and Adobe Acrobat's (Reader's too, which is
/// the same program).
const OWN_TITLE: &[&str] = &[
    "acrobat.exe",
    "acrord32.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "outlook.exe",
    "onenote.exe",
    "msaccess.exe",
    "mspub.exe",
    "visio.exe",
    "winproj.exe",
    // Programs with a title row of their own on Windows: Qt's frameless
    // windows, Electron's and Chromium's.
    "telegram.exe",
    "discord.exe",
    "code.exe",
    "cursor.exe",
    "spotify.exe",
    "slack.exe",
    "ms-teams.exe",
    "notion.exe",
    "obsidian.exe",
    "figma.exe",
    "whatsapp.exe",
    "signal.exe",
    "postman.exe",
    "githubdesktop.exe",
    "steamwebhelper.exe",
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    // WPF windows with a title row of their own (WindowChrome).
    "screentogif.exe",
    "flow.launcher.exe",
    // WinMerge 2.16 draws its title row and its menu in one.
    "winmergeu.exe",
];

fn own_title(app_id: &str) -> bool {
    OWN_TITLE.iter().any(|n| app_id.eq_ignore_ascii_case(n))
}

/// Wayland's ARGB is premultiplied; justOS's pictures are not.
fn unpremultiply(v: u32) -> u32 {
    let a = v >> 24;
    if a == 255 || a == 0 {
        return if a == 0 { 0 } else { v };
    }
    let ch = |c: u32| ((c * 255 + a / 2) / a).min(255);
    (a << 24) | (ch((v >> 16) & 0xff) << 16) | (ch((v >> 8) & 0xff) << 8) | ch(v & 0xff)
}

/// Draws a surface's content at (x, y) (units) of a frame, inside `clip`
/// (pixels of the frame).
/// A Windows program's drop shadow (Office draws one around its windows
/// and menus, in windows of its own): its alpha is lost on the way, so it
/// would be a solid black frame around an empty middle. Not drawn.
fn shadow(s: &Surface) -> bool {
    let (w, h) = (s.pw, s.ph);
    let (sw, sh) = s.size();
    if w < 8 || h < 8 || sw.min(sh) > 24 || s.px.len() < (w * h) as usize {
        return false;
    }
    // Shown as a thin strip, with a buffer all opaque black (Office crops
    // it with a viewport): checked on a 9 by 9 grid, corners included.
    let n = 8;
    (0..=n).all(|j| (0..=n).all(|i| s.px[((h - 1) * j / n * w + (w - 1) * i / n) as usize] == 0xFF00_0000))
}

fn blit(frame: &mut Canvas, clip: Rect, s: &Surface, x: i32, y: i32) {
    let k = frame.scale();
    let ss = s.scale.max(1);
    let (w, h) = s.size();
    let dst = Rect::new(x * k, y * k, w * k, h * k).intersect(&clip);
    if dst.is_empty() {
        return;
    }
    let fw = frame.pixel_width();
    if s.viewported() {
        // Cropped and scaled: each pixel of the frame from the nearest one
        // of the part shown.
        let (sx0, sy0, sw, sh) = s.source_px();
        let from = |d: i32, have: i32, room: i32| {
            if as_drawn(have, room, k) {
                d.min(have - 1)
            } else {
                (d as i64 * have as i64 / room.max(1) as i64) as i32
            }
        };
        for dy in dst.y..dst.bottom() {
            let sy = sy0 + from(dy - y * k, sh, h * k);
            if sy < 0 || sy >= s.ph {
                continue;
            }
            let src_row = (sy * s.pw) as usize;
            let dst_row = (dy * fw) as usize;
            for dx in dst.x..dst.right() {
                let sx = sx0 + from(dx - x * k, sw, w * k);
                if sx < 0 || sx >= s.pw {
                    continue;
                }
                let p = s.px[src_row + sx as usize];
                let a = p >> 24;
                let d = &mut frame.px[dst_row + dx as usize];
                if a == 255 {
                    *d = p;
                } else if a != 0 {
                    *d = gfx::over(*d, p, a);
                }
            }
        }
        return;
    }
    if ss == k {
        // Pixel for pixel: whole rows.
        for dy in dst.y..dst.bottom() {
            let at = ((dy - y * k) * s.pw + dst.x - x * k) as usize;
            let Some(src) = s.px.get(at..at + dst.w as usize) else { continue };
            let row = (dy * fw + dst.x) as usize;
            for (d, &p) in frame.px[row..row + dst.w as usize].iter_mut().zip(src) {
                let a = p >> 24;
                if a == 255 {
                    *d = p;
                } else if a != 0 {
                    *d = gfx::over(*d, p, a);
                }
            }
        }
        return;
    }
    for dy in dst.y..dst.bottom() {
        let sy = (dy - y * k) * ss / k;
        if sy < 0 || sy >= s.ph {
            continue;
        }
        let src_row = (sy * s.pw) as usize;
        let dst_row = (dy * fw) as usize;
        for dx in dst.x..dst.right() {
            let sx = (dx - x * k) * ss / k;
            if sx < 0 || sx >= s.pw {
                continue;
            }
            let p = s.px[src_row + sx as usize];
            let a = p >> 24;
            let d = &mut frame.px[dst_row + dx as usize];
            if a == 255 {
                *d = p;
            } else if a != 0 {
                *d = gfx::over(*d, p, a);
            }
        }
    }
}

fn sheet_input(keys: bool) -> u64 {
    if keys {
        wb::SHEET_KEYS
    } else {
        wb::SHEET_POINTER
    }
}

/// Empties a part (pixels) of a frame.
fn clear(frame: &mut Canvas, part: Rect) {
    let pw = frame.pixel_width();
    for y in part.y..part.bottom() {
        let row = (y * pw) as usize;
        frame.px[row + part.x as usize..row + part.right() as usize].fill(0);
    }
}

/// The monitor most of `r` is on (the primary if it is on none).
fn monitor_of(r: Rect, monitors: &[Rect]) -> Rect {
    let shared = |m: &Rect| {
        let i = m.intersect(&r);
        i.w.max(0) as i64 * i.h.max(0) as i64
    };
    let most = monitors.iter().map(shared).max().unwrap_or(0);
    let found = monitors.iter().find(|m| shared(m) == most);
    found.copied().unwrap_or(Rect::new(0, 0, MAX_W, MAX_H))
}

/// xdg_positioner's anchors and gravities: none, top, bottom, left, right,
/// top left, bottom left, top right, bottom right.
fn edge_point(r: Rect, e: u32) -> (i32, i32) {
    let x = match e {
        3 | 5 | 6 => r.x,
        4 | 7 | 8 => r.right(),
        _ => r.x + r.w / 2,
    };
    let y = match e {
        1 | 5 | 7 => r.y,
        2 | 6 | 8 => r.bottom(),
        _ => r.y + r.h / 2,
    };
    (x, y)
}

fn flip_x(e: u32) -> u32 {
    match e {
        3 => 4,
        4 => 3,
        5 => 7,
        7 => 5,
        6 => 8,
        8 => 6,
        e => e,
    }
}

fn flip_y(e: u32) -> u32 {
    match e {
        1 => 2,
        2 => 1,
        5 => 6,
        6 => 5,
        7 => 8,
        8 => 7,
        e => e,
    }
}

fn place_at(p: &Positioner, edge: u32, gravity: u32, off: (i32, i32)) -> Rect {
    let (w, h) = (p.w.max(1), p.h.max(1));
    let (ax, ay) = edge_point(p.anchor, edge);
    let x = match gravity {
        3 | 5 | 6 => ax - w,
        4 | 7 | 8 => ax,
        _ => ax - w / 2,
    };
    let y = match gravity {
        1 | 5 | 7 => ay - h,
        2 | 6 | 8 => ay,
        _ => ay - h / 2,
    };
    Rect::new(x + off.0, y + off.1, w, h)
}

fn place(p: &Positioner, b: Rect) -> Rect {
    const SLIDE_X: u32 = 1;
    const SLIDE_Y: u32 = 2;
    const FLIP_X: u32 = 4;
    const FLIP_Y: u32 = 8;
    const RESIZE_X: u32 = 16;
    const RESIZE_Y: u32 = 32;
    let (edge, gravity, off) = (p.edge, p.gravity, p.off);
    let mut r = place_at(p, edge, gravity, off);
    let out_x = |r: &Rect| r.x < b.x || r.right() > b.right();
    let out_y = |r: &Rect| r.y < b.y || r.bottom() > b.bottom();
    if p.adjust & FLIP_X != 0 && out_x(&r) {
        let f = place_at(p, flip_x(edge), flip_x(gravity), (-off.0, off.1));
        if !out_x(&f) {
            r.x = f.x;
        }
    }
    if p.adjust & FLIP_Y != 0 && out_y(&r) {
        let f = place_at(p, flip_y(edge), flip_y(gravity), (off.0, -off.1));
        if !out_y(&f) {
            r.y = f.y;
        }
    }
    if p.adjust & SLIDE_X != 0 && out_x(&r) {
        r.x = r.x.min(b.right() - r.w).max(b.x);
    }
    if p.adjust & SLIDE_Y != 0 && out_y(&r) {
        r.y = r.y.min(b.bottom() - r.h).max(b.y);
    }
    if p.adjust & RESIZE_X != 0 && out_x(&r) {
        let x0 = r.x.max(b.x);
        r.w = (r.right().min(b.right()) - x0).max(1);
        r.x = x0;
    }
    if p.adjust & RESIZE_Y != 0 && out_y(&r) {
        let y0 = r.y.max(b.y);
        r.h = (r.bottom().min(b.bottom()) - y0).max(1);
        r.y = y0;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window `w` x `h` of `fill`, with lines round it: `lt[k]` and
    /// `rb[k]` the colours of line `k` from the outside, at the left and
    /// top and at the right and bottom.
    fn framed(w: i32, h: i32, fill: u32, lt: &[u32], rb: &[u32]) -> Surface {
        let mut s = Surface::new(1);
        (s.pw, s.ph) = (w, h);
        s.px = vec![0xff00_0000 | fill; (w * h) as usize];
        for (k, (&a, &b)) in lt.iter().zip(rb).enumerate() {
            let k = k as i32;
            for x in k..w - k {
                s.px[(k * w + x) as usize] = 0xff00_0000 | a;
                s.px[((h - 1 - k) * w + x) as usize] = 0xff00_0000 | b;
            }
            for y in k..h - k {
                s.px[(y * w + k) as usize] = 0xff00_0000 | a;
                s.px[(y * w + w - 1 - k) as usize] = 0xff00_0000 | b;
            }
        }
        s
    }

    const LT: [u32; 4] = [0x3c_3a42, 0x4e_4c54, 0x2c_2b31, 0x2c_2b31];
    const RB: [u32; 4] = [0x0e_0d10, 0x16_1519, 0x2c_2b31, 0x2c_2b31];

    #[test]
    fn dialog_frame() {
        // Office's installer: a dialog frame round white content.
        let s = framed(659, 403, 0xff_ffff, &LT[..3], &RB[..3]);
        assert_eq!(bare_frame(&s), Some([3, 3, 3, 3]));
        assert_eq!(windows_frame(&s), Some([3, 3, 3, 3]));
    }

    #[test]
    fn sizing_frame() {
        let s = framed(400, 300, 0xff_ffff, &LT, &RB);
        assert_eq!(bare_frame(&s), Some([4, 4, 4, 4]));
        // A dialog of ButtonFace: three lines, the rest is its content.
        let s = framed(400, 300, 0x2c_2b31, &LT[..3], &RB[..3]);
        assert_eq!(bare_frame(&s), Some([3, 3, 3, 3]));
    }

    #[test]
    fn thin_border() {
        let s = framed(300, 200, 0x24_2329, &[0x0e_0d10], &[0x0e_0d10]);
        assert_eq!(bare_frame(&s), Some([1, 1, 1, 1]));
    }

    #[test]
    fn no_frame() {
        // Content to the edge, or an edge of colours Wine does not use.
        assert_eq!(bare_frame(&framed(300, 200, 0xff_ffff, &[], &[])), None);
        assert_eq!(bare_frame(&framed(300, 200, 0xff_ffff, &[0xd0_d0d0], &[0xd0_d0d0])), None);
        // A raised edge on one side only.
        let mut s = framed(300, 200, 0xff_ffff, &LT[..3], &RB[..3]);
        for y in 0..200 {
            s.px[y * 300 + 299] = 0xffff_ffff;
        }
        assert_eq!(bare_frame(&s), None);
    }

    #[test]
    fn own_title_keeps_its_edge() {
        let mut s = framed(659, 403, 0xff_ffff, &LT[..3], &RB[..3]);
        s.role = Role::Top(Top {
            xdg: Xdg::default(),
            id: 2,
            win: None,
            title: String::new(),
            app_id: String::from("WINWORD.EXE"),
            min: (0, 0),
            max: (0, 0),
            popups: Vec::new(),
            asked: (0, 0),
            asked_at: 0,
            was: (0, 0),
            maximized: false,
            iconic: Iconic::No,
            nc: None,
            key: 1,
            parent: 0,
            owner: 0,
            at: None,
            spot: None,
            screen: None,
                    icon: None,
        });
        assert_eq!(windows_frame(&s), None);
    }

    #[test]
    fn titles_without_direction_marks() {
        assert_eq!(plain_title("\u{202a}Microsoft 365 e Office\u{202c}"), "Microsoft 365 e Office");
        assert_eq!(plain_title("\u{200f}Documento1 - Word"), "Documento1 - Word");
        assert_eq!(plain_title("Senza titolo"), "Senza titolo");
    }

    /// Sends a request with arguments of four bytes each.
    fn send(c: &mut Client, obj: u32, op: u16, args: &[u32]) {
        let body: Vec<u8> = args.iter().flat_map(|a| a.to_le_bytes()).collect();
        let mut fds = VecDeque::new();
        c.request(obj, op, &mut Args::new(&body, &mut fds));
        assert!(!c.dead);
    }

    /// A toplevel of surface `id`, as Wine makes it.
    fn toplevel(c: &mut Client, id: u32) {
        send(c, 3, 0, &[id]);
        send(c, 4, 2, &[id + 1, id]);
        send(c, id + 1, 1, &[id + 2]);
    }

    fn show(c: &mut Client, id: u32) {
        let s = c.surfs.get_mut(&id).unwrap();
        (s.pw, s.ph) = (200, 100);
        s.px = vec![0xffff_ffff; 200 * 100];
        s.mapped = true;
        c.map_window(id);
    }

    #[test]
    fn owned_windows_go_over_their_owner() {
        use justdk::wlbridge as wb;
        bridge::open_test();
        let mut c = client(UnixStream::pair().unwrap().0, 1, Inbox::new().unwrap(), "wine64");
        c.bind(3, Iface::Compositor, 4);
        c.bind(4, Iface::WmBase, 1);
        c.bind(5, Iface::Placement, 1);
        for id in [10, 20, 30] {
            toplevel(&mut c, id);
        }
        show(&mut c, 10);
        send(&mut c, 5, 0, &[20, 10, 40, -80i32 as u32]);
        show(&mut c, 20);
        send(&mut c, 5, 1, &[30, 10]);
        show(&mut c, 30);
        c.sync_windows();
        send(&mut c, 5, 0, &[20, 10, 300, 250]);
        c.sync_windows();
        let calls = bridge::calls();
        let made: Vec<_> = calls.iter().filter(|c| c.0 == wb::CREATE).map(|c| (c.1[3], c.1[7])).collect();
        assert_eq!(made, [(0, wb::NO_PLACE), (1, 40 | (-80i32 as u32 as u64) << 32), (1, wb::NO_PLACE)]);
        let moved: Vec<_> = calls.iter().filter(|c| c.0 == wb::PLACE).map(|c| (c.1[0], c.1[1], c.1[2])).collect();
        assert_eq!(moved, [(2, 1, 300 | 250 << 32)]);
        assert!(calls.iter().all(|c| c.0 != wb::PARENT), "still its owner's");
    }

    /// The pointer over a window: a name, a picture of the program's, none.
    #[test]
    fn the_pointer_looks_as_the_program_says() {
        use justdk::wlbridge as wb;
        bridge::open_test();
        let mut c = client(UnixStream::pair().unwrap().0, 1, Inbox::new().unwrap(), "wine64");
        c.bind(3, Iface::Compositor, 4);
        c.bind(4, Iface::WmBase, 1);
        c.bind(5, Iface::Seat, 7);
        c.bind(6, Iface::CursorShapes, 1);
        send(&mut c, 5, 0, &[7]);
        send(&mut c, 6, 1, &[8, 7]);
        toplevel(&mut c, 10);
        show(&mut c, 10);
        send(&mut c, 8, 1, &[0, 9]); // the pointer is not on it yet
        c.input(10, Input::Motion(5, 5));
        send(&mut c, 8, 1, &[0, 9]);
        send(&mut c, 3, 0, &[30]);
        send(&mut c, 7, 0, &[0, 30, 3, 4]); // nothing drawn on it yet
        let s = c.surfs.get_mut(&30).unwrap();
        (s.pw, s.ph, s.scale, s.mapped) = (32, 16, 2, true);
        s.px = vec![0xffff_ffff; 32 * 16];
        send(&mut c, 30, 6, &[]);
        send(&mut c, 7, 0, &[0, 0, 0, 0]);
        let told: Vec<_> = bridge::calls().iter().filter(|c| c.0 == wb::CURSOR).map(|c| c.1).collect();
        assert_eq!(told.len(), 4);
        let h = told[0][0];
        assert_eq!(told[0], [h, 9, 0, 0, 0, 0, 0, 0]);
        assert_eq!(told[1], [h, wb::CURSOR_NONE, 0, 0, 0, 0, 0, 0]);
        assert_eq!((told[2][0], told[2][3..].to_vec()), (h, vec![32, 16, 3 | 4 << 32, 16 | 8 << 32, 0]));
        assert_eq!(told[3], [h, wb::CURSOR_NONE, 0, 0, 0, 0, 0, 0]);
    }

    /// Wine's windows at two pixels a unit, whose sizes in pixels may be
    /// odd: each pixel once, nothing stretched.
    #[test]
    fn two_pixels_a_unit() {
        let mut s = Surface::new(1);
        (s.pw, s.ph) = (64, 4);
        s.px = (0..256).map(|i| 0xff00_0000 | i).collect();
        for (w, units) in [(41, 21), (41, 20), (40, 20), (39, 20)] {
            s.view_src = Some([0, 0, w << 8, 4 << 8]);
            s.view_dst = Some((units, 2));
            assert_eq!(s.pixel_scale(), 2, "{w} in {units}");
            let mut frame = Canvas::new_at(units, 2, 0, 2);
            let all = Rect::new(0, 0, units * 2, 4);
            blit(&mut frame, all, &s, 0, 0);
            for x in 0..units * 2 {
                assert_eq!(frame.px[x as usize], s.px[x.min(w - 1) as usize], "{w} in {units}: column {x}");
            }
        }
        // Really stretched, and one pixel a unit.
        s.view_src = Some([0, 0, 40 << 8, 4 << 8]);
        s.view_dst = Some((30, 4));
        assert_eq!(s.pixel_scale(), 2);
        s.view_dst = Some((40, 4));
        assert_eq!(s.pixel_scale(), 1);
    }

    /// Files carried over a window and let go on it.
    #[test]
    fn files_dropped_on_a_window() {
        use justdk::wlbridge as wb;
        assert_eq!(uri_list(&["/home/a b.txt".into(), "/è".into()]), "file:///home/a%20b.txt\r\nfile:///%C3%A8\r\n");
        let mut c = wine();
        c.add(20, Iface::DataDevice, 3, Data::None);
        toplevel(&mut c, 10);
        show(&mut c, 10);
        events(&mut c);
        let kinds = |c: &mut Client| events(c).into_iter().map(|e| (e.0, e.1)).collect::<Vec<_>>();
        let id = 0xff00_0000u32;
        c.input(10, Input::Drop(30, 40, wb::DROP_OVER));
        assert_eq!(kinds(&mut c), [(20, 0), (id, 0), (id, 1), (20, 1)], "an offer comes in");
        c.input(10, Input::Drop(31, 40, wb::DROP_OVER));
        let moved = events(&mut c);
        assert_eq!((moved[0].1, &moved[0].2[1..]), (3, &[31 * 256, 40 * 256][..]));
        // Let go before it answered: it hears of it when it does.
        c.input(10, Input::Drop(31, 40, wb::DROP_DONE));
        assert!(events(&mut c).is_empty());
        let (r, w) = sys::transfer_pipe().unwrap();
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend(14u32.to_le_bytes());
        body.extend(b"text/uri-list\0\0\0");
        c.request(id, 0, &mut Args::new(&body, &mut VecDeque::new()));
        assert_eq!(kinds(&mut c), [(20, 4)], "dropped");
        c.request(id, 1, &mut Args::new(&body[4..], &mut VecDeque::from([w])));
        let (mut r, mut got) = (std::fs::File::from(r), Vec::new());
        // The end read here does not wait: until the writer is done.
        while std::io::Read::read_to_end(&mut r, &mut got).is_err() {
            std::thread::yield_now();
        }
        assert_eq!(String::from_utf8(got).unwrap(), "file:///home/a%20b.txt\r\nfile:///home/%C3%A8.png\r\n");
        // Another drag, that the client does not take; and one that goes.
        c.input(10, Input::Drop(30, 40, wb::DROP_OVER));
        send(&mut c, id + 1, 0, &[1, 0]);
        events(&mut c);
        c.input(10, Input::Drop(30, 40, wb::DROP_DONE));
        assert_eq!(kinds(&mut c), [(20, 2)]);
        c.input(10, Input::Drop(30, 40, wb::DROP_OVER));
        events(&mut c);
        c.input(10, Input::Drop(0, 0, wb::DROP_LEFT));
        assert_eq!((kinds(&mut c), c.drag.is_none()), (vec![(20, 2)], true));
    }

    /// An image copied in one program and pasted in another: offered with
    /// its types (not the marks), asked of who made it; the next copy ends it.
    #[test]
    fn an_image_between_two_programs() {
        let (mut from, mut to) = (wine(), wine());
        for c in [&mut from, &mut to] {
            c.add(20, Iface::DataDevice, 3, Data::None);
            c.add(21, Iface::DataSource, 3, Data::Source(vec!["image/png".into(), "application/x.winewayland.tag".into()]));
            events(c);
        }
        from.set_selection(21);
        from.sync_clip();
        assert!(events(&mut from).is_empty(), "its own copy is not offered to it");
        to.sync_clip();
        let id = 0xff00_0000u32;
        let told = events(&mut to);
        assert_eq!(told.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), [(20, 0), (id, 0), (20, 5)], "one type");
        let (r, w) = sys::transfer_pipe().unwrap();
        let mut body = 10u32.to_le_bytes().to_vec();
        body.extend(b"image/png\0\0\0");
        to.request(id, 1, &mut Args::new(&body, &mut VecDeque::from([w])));
        from.give_selection();
        assert_eq!((from.out.fds.len(), events(&mut from)[0].0), (1, 21), "the source writes it");
        // A copy of the other's: the first source is over, and gives nothing.
        to.set_selection(21);
        from.sync_clip();
        assert_eq!(events(&mut from)[0], (21, 2, vec![]));
        from.give_selection();
        assert!(events(&mut from).is_empty());
        drop(r);
    }

    /// A Linux program hears of what is on the clipboard with the keyboard,
    /// not while it is starting.
    #[test]
    fn the_clipboard_comes_with_the_keyboard() {
        let (mut from, mut to) = (wine(), wine());
        to.windows = false;
        from.add(21, Iface::DataSource, 3, Data::Source(vec!["image/png".into()]));
        to.add(20, Iface::DataDevice, 3, Data::None);
        from.set_selection(21);
        events(&mut to);
        to.sync_clip();
        assert!(events(&mut to).is_empty());
        to.focus_keyboard(Some(10));
        events(&mut to);
        to.sync_clip();
        assert_eq!(events(&mut to).last().map(|e| (e.0, e.1)), Some((20, 5)));
        to.focus_keyboard(None);
        events(&mut to);
        to.sync_clip();
        assert!(events(&mut to).is_empty(), "once a copy");
    }

    /// A Wine client with the globals the tests use: 3 the compositor, 4
    /// xdg_wm_base, 5 justOS's placement, 6 wl_subcompositor, 7 a pointer
    /// and 8 a keyboard.
    fn wine() -> Client {
        bridge::open_test();
        let mut c = client(UnixStream::pair().unwrap().0, 1, Inbox::new().unwrap(), "wine64");
        c.bind(3, Iface::Compositor, 4);
        c.bind(4, Iface::WmBase, 1);
        c.bind(5, Iface::Placement, 2);
        c.bind(6, Iface::Subcompositor, 1);
        c.add(7, Iface::Pointer, 7, Data::None);
        c.add(8, Iface::Keyboard, 7, Data::None);
        c
    }

    /// The events sent since the last call: object, opcode, arguments.
    fn events(c: &mut Client) -> Vec<(u32, u16, Vec<i32>)> {
        let data = core::mem::take(&mut c.out.data);
        c.out.fds.clear();
        let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let (mut at, mut all) = (0, Vec::new());
        while at < data.len() {
            let (obj, head) = (word(at), word(at + 4));
            let len = (head >> 16) as usize;
            all.push((obj, head as u16, (at + 8..at + len).step_by(4).map(|a| word(a) as i32).collect()));
            at += len;
        }
        all
    }

    /// A subsurface `id` of `parent`, `w` x `h` of colour `px` at `at`.
    fn sub(c: &mut Client, id: u32, parent: u32, at: (i32, i32), size: (i32, i32), px: u32) {
        send(c, 3, 0, &[id]);
        send(c, 6, 1, &[id + 1, id, parent]);
        send(c, id + 1, 1, &[at.0 as u32, at.1 as u32]);
        let s = c.surfs.get_mut(&id).unwrap();
        (s.pw, s.ph) = size;
        s.px = vec![px; (size.0 * size.1) as usize];
        s.mapped = true;
    }

    fn at(x: i32, y: i32) -> u64 {
        x as u32 as u64 | (y as u32 as u64) << 32
    }

    #[test]
    fn menus_reach_out_of_their_window() {
        use justdk::wlbridge as wb;
        let mut c = wine();
        toplevel(&mut c, 10);
        show(&mut c, 10);
        // One inside the window, as a picture of Direct3D's; a menu.
        sub(&mut c, 20, 10, (10, 10), (20, 20), 0xff00_ff00);
        sub(&mut c, 30, 10, (150, 80), (120, 90), 0xffff_0000);
        send(&mut c, 5, 2, &[30]);
        c.compose(10, None);
        c.sync_sheets();
        let calls = bridge::calls();
        let sheets: Vec<_> = calls.iter().filter(|c| c.0 == wb::SHEET).map(|c| c.1).collect();
        assert_eq!(sheets, [[0, 1, at(150, 80), wb::SHEET_POINTER, 0, 0, 0, 0]]);
        let shown: Vec<_> = calls.iter().filter(|c| c.0 == wb::PRESENT && c.1[0] == 101).map(|c| (c.1[2], c.1[3])).collect();
        assert_eq!(shown, [(120, 90)]);
        let Some(Surface { role: Role::Top(Top { win: Some(w), .. }), .. }) = c.surfs.get(&10) else { panic!() };
        let w = w.lock();
        assert_eq!((w.frame.px[15 * 200 + 15], w.frame.px[90 * 200 + 160]), (0xff00_ff00, 0xffff_ffff));
        drop(w);
        // The pointer on it, past the window's edge; back in the window.
        c.input(10, Input::Motion(230, 130));
        c.input(10, Input::Motion(5, 5));
        let moves: Vec<_> = events(&mut c).into_iter().filter(|e| e.0 == 7 && e.1 == 0).map(|e| e.2[1..].to_vec()).collect();
        assert_eq!(moves, [vec![30, 80 * 256, 50 * 256], vec![10, 5 * 256, 5 * 256]]);
        // It moves; then it goes.
        send(&mut c, 31, 1, &[-20i32 as u32, 100]);
        c.sync_sheets();
        assert_eq!(bridge::calls().last().unwrap().1[..4], [101, 1, at(-20, 100), wb::SHEET_POINTER]);
        send(&mut c, 31, 0, &[]);
        c.sync_sheets();
        assert_eq!(bridge::calls().iter().filter(|c| c.0 == wb::CLOSE).map(|c| c.1[0]).collect::<Vec<_>>(), [101]);
    }

    #[test]
    fn windows_at_a_place_of_the_screen() {
        use justdk::wlbridge as wb;
        let mut c = wine();
        toplevel(&mut c, 10);
        send(&mut c, 5, 3, &[10, 900, 500, 1]);
        show(&mut c, 10);
        send(&mut c, 5, 3, &[10, 910, 500, 1]);
        let calls = bridge::calls();
        assert!(calls.iter().all(|c| c.0 != wb::CREATE), "it is no window");
        let sheets: Vec<_> = calls.iter().filter(|c| c.0 == wb::SHEET).map(|c| c.1[..4].to_vec()).collect();
        assert_eq!(sheets, [[0, 0, at(900, 500), wb::SHEET_KEYS], [101, 0, at(910, 500), wb::SHEET_KEYS]]);
        c.input(10, Input::Focus(true, 0));
        assert_eq!(c.keyboard, Some(10));
    }

    #[test]
    fn windows_moved_by_their_program() {
        use justdk::wlbridge as wb;
        let mut c = wine();
        toplevel(&mut c, 10);
        show(&mut c, 10);
        c.input(10, Input::Moved(40, 30, 0));
        send(&mut c, 5, 4, &[10, 300, -20i32 as u32, 7]);
        send(&mut c, 5, 5, &[10]);
        c.input(10, Input::Moved(300, 0, 7));
        let told: Vec<_> = events(&mut c).into_iter().filter(|e| e.0 == 5).map(|e| (e.1, e.2)).collect();
        assert_eq!(told, [(0, vec![10, 40, 30, 0]), (0, vec![10, 300, 0, 7])]);
        let calls = bridge::calls();
        assert!(calls.contains(&(wb::MOVE_TO, [1, at(300, -20), 7, 0, 0, 0, 0, 0])));
        assert!(calls.contains(&(wb::RAISE, [1, 0, 0, 0, 0, 0, 0, 0])));
    }

    #[test]
    fn focus_between_windows_of_one_program() {
        let mut c = wine();
        for id in [10, 20] {
            toplevel(&mut c, id);
            show(&mut c, id);
        }
        c.input(10, Input::Focus(true, 0));
        events(&mut c);
        let keys = |c: &mut Client| events(c).into_iter().filter(|e| e.0 == 8 && e.1 < 3).map(|e| (e.1, e.2[1])).collect::<Vec<_>>();
        c.input(10, Input::Focus(false, 0));
        c.fire_timers();
        assert_eq!(keys(&mut c), [], "not told yet");
        c.input(20, Input::Focus(true, 0));
        assert_eq!(keys(&mut c), [(2, 10), (1, 20)]);
        // Now to a window of another program.
        c.input(20, Input::Focus(false, 0));
        c.unfocus.as_mut().unwrap().0 = 0;
        c.fire_timers();
        assert_eq!(keys(&mut c), [(2, 20)]);
    }

    #[test]
    fn a_hidden_window_has_no_keys() {
        let mut c = wine();
        let keys = |c: &mut Client| events(c).into_iter().filter(|e| e.0 == 8 && e.1 < 3).map(|e| (e.1, e.2[1] as u32)).collect::<Vec<_>>();
        // Its surface stays, or goes too.
        for (id, gone) in [(10, false), (20, true)] {
            toplevel(&mut c, id);
            show(&mut c, id);
            c.input(id, Input::Focus(true, 0));
            assert_eq!(keys(&mut c), [(1, id)]);
            send(&mut c, id + 2, 0, &[]);
            send(&mut c, id + 1, 0, &[]);
            if gone {
                send(&mut c, id, 0, &[]);
            }
            if let Some(u) = c.unfocus.as_mut() {
                u.0 = 0;
            }
            c.fire_timers();
            assert_eq!(keys(&mut c), if gone { vec![] } else { vec![(2, id)] });
            assert_eq!(c.keyboard, None);
        }
    }

    #[test]
    fn icons_of_windows() {
        use justdk::wlbridge as wb;
        let mut c = wine();
        c.bind(9, Iface::IconManager, 1);
        let told = || bridge::calls().iter().filter(|c| c.0 == wb::ICON).map(|c| (c.1[0], c.1[2], c.1[3])).collect::<Vec<_>>();
        // The largest of its pictures; before the window is there and after.
        for (icon, n) in [(40, 48), (41, 32)] {
            send(&mut c, 9, 1, &[icon]);
            for (i, side) in [16, n, 24].into_iter().enumerate() {
                let b = icon * 10 + i as u32;
                let shm = Some(Arc::new(Shm::new(std::fs::File::open("/dev/zero").unwrap().into())));
                let buf = Buf { shm, off: 0, w: side, h: side, stride: side * 4, format: FORMAT_ARGB };
                c.add(b, Iface::Buffer, 1, Data::Buffer(buf));
                send(&mut c, icon, 2, &[b, 1]);
            }
        }
        toplevel(&mut c, 10);
        send(&mut c, 9, 2, &[12, 40]);
        send(&mut c, 40, 0, &[]);
        assert_eq!(told(), []);
        show(&mut c, 10);
        assert_eq!(told(), [(1, 48, 48)]);
        send(&mut c, 9, 2, &[12, 41]);
        assert_eq!(told(), [(1, 48, 48), (1, 32, 32)]);
        send(&mut c, 9, 2, &[12, 0]);
        assert_eq!(told().len(), 2);
    }

    #[test]
    fn dragging_out_of_a_window() {
        let mut c = wine();
        toplevel(&mut c, 10);
        show(&mut c, 10);
        c.input(10, Input::Motion(100, 50));
        c.input(10, Input::Button(0x110, true));
        events(&mut c);
        c.input(10, Input::Motion(100, 180));
        c.input(10, Input::Button(0x110, false));
        let told: Vec<_> = events(&mut c).into_iter().filter(|e| e.0 == 7 && e.1 != 5).map(|e| e.1).collect();
        assert_eq!(told, [2, 3, 1], "moved, let go, left");
        c.input(10, Input::Motion(100, 180));
        assert_eq!(c.pointer, None);
    }

    #[test]
    fn tray_icons() {
        use justdk::wlbridge as wb;
        let mut c = wine();
        c.bind(9, Iface::Tray, 1);
        let text = |s: &str| {
            let mut b = s.as_bytes().to_vec();
            b.push(0);
            let n = b.len() as u32;
            b.resize(b.len().div_ceil(4) * 4, 0);
            core::iter::once(n).chain(b.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap()))).collect::<Vec<u32>>()
        };
        send(&mut c, 9, 0, &[&[40], &text("discord.exe")[..]].concat());
        send(&mut c, 40, 2, &text("Discord"));
        c.sync_icons();
        c.sync_icons();
        send(&mut c, 40, 3, &[text("Ciao"), text("Un messaggio")].concat());
        c.input(40, Input::Tray(0x111, 1, 600, 700));
        assert_eq!(events(&mut c), [(40, 0, vec![0x111, 1, 600, 700])]);
        send(&mut c, 40, 0, &[]);
        // Of a program with none, only for its notifications.
        send(&mut c, 9, 1, &[&[41], &text("chat.exe")[..]].concat());
        c.sync_icons();
        c.input(41, Input::Tray(0, 1, 0, 0));
        assert_eq!(events(&mut c).last(), Some(&(41, 0, vec![0, 1, 0, 0])));
        let calls: Vec<_> = bridge::calls().iter().map(|c| (c.0, c.1[0], c.1[5], c.1[7])).collect();
        let icons = [(wb::TRAY, 0, 7 | 11 << 32, 0), (wb::TRAY_NOTE, 101, 0, 0), (wb::TRAY_CLOSE, 101, 0, 0)];
        assert_eq!(calls[..3], icons);
        assert_eq!(calls[3..], [(wb::TRAY, 0, 8 << 32, wb::TRAY_HIDDEN)]);
    }

    #[test]
    fn monitors_in_units() {
        let mut c = wine();
        c.bind(20, Iface::Output, 2);
        c.bind(21, Iface::XdgOutputs, 3);
        events(&mut c);
        send(&mut c, 21, 1, &[22, 20]);
        let told: Vec<_> = events(&mut c).into_iter().map(|e| (e.0, e.1)).collect();
        assert_eq!(told, [(22, 0), (22, 1), (22, 3), (22, 4), (20, 2)]);
        send(&mut c, 22, 0, &[]);
        assert!(!c.objs.contains_key(&22));
    }

    #[test]
    fn menus_stay_on_their_monitor() {
        let two = [Rect::new(0, 0, 1280, 800), Rect::new(1280, 0, 1920, 1080)];
        assert_eq!(monitor_of(Rect::new(1200, 100, 400, 300), &two), two[1]);
        assert_eq!(monitor_of(Rect::new(900, 100, 400, 300), &two), two[0]);
        assert_eq!(monitor_of(Rect::new(-900, 100, 400, 300), &two), two[0]);
        // A menu below the last line of a window at the bottom goes up.
        let p = Positioner { w: 100, h: 200, anchor: Rect::new(10, 280, 80, 20), edge: 6, gravity: 8, adjust: 8, ..Positioner::default() };
        assert_eq!(place(&p, Rect::new(-100, -450, 1280, 800)), Rect::new(10, 80, 100, 200));
    }

    #[test]
    fn sizes_of_the_programs_own() {
        assert!(!grows_itself((0, 0), (200, 100), (0, 0), 9000), "it just opened");
        assert!(grows_itself((200, 100), (200, 300), (200, 100), 9000));
        assert!(grows_itself((200, 100), (200, 300), (0, 0), 9000), "before the desktop asked for any");
        assert!(!grows_itself((200, 100), (640, 480), (640, 480), 9000), "a late answer");
        assert!(!grows_itself((200, 100), (640, 476), (640, 480), 20), "whole lines of text");
    }
}
