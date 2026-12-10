//! Cameras: where a camera driver hands its pictures to the system, and
//! where the Fotocamera app takes them from.
//!
//! A driver registers a camera with [`register_driver`] (the
//! `camera_register` kernel call) and sends pictures with [`raw_frame`]
//! (`camera_frame`), in the format the camera sends: YUY2, NV12, Motion
//! JPEG or RGB. The kernel keeps only the newest and converts it when a
//! program asks for it ([`latest`]), so a camera nobody watches costs a
//! copy per picture at most.
//!
//! A driver's camera runs only while it is watched: the `camera` thread
//! starts it when a program asks for its pictures, and stops it two
//! seconds after the last one did.
//!
//! [`register`] and [`frame`] are for cameras the kernel makes itself (the
//! shell's test camera), which send RGB.

use crate::sync::IrqLock;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use justdk::{CameraDesc, Status, CAMERA_MJPEG, CAMERA_NV12, CAMERA_RGB32, CAMERA_YUY2, E_INVAL, OK};

/// A camera nobody looked at for this long is stopped.
const IDLE_MS: u64 = 2000;
/// Largest picture taken from a driver (8K by 8K at 4 bytes).
const MAX_BYTES: usize = 256 << 20;

/// A camera, as the system knows it.
#[derive(Clone)]
pub struct Camera {
    pub id: u32,
    pub name: String,
}

/// A picture as it came: format, width, height, bytes.
struct Raw {
    format: u32,
    w: u32,
    h: u32,
    data: Vec<u8>,
}

struct Slot {
    cam: Camera,
    /// The driver's camera: its device and descriptor (None: the kernel's).
    driver: Option<(u32, *const CameraDesc)>,
    /// The newest picture from the driver and its number.
    raw: Option<(Raw, u64)>,
    /// The last picture converted: width, height, pixels, and its number.
    last: Option<(u32, u32, Vec<u32>, u64)>,
    /// When a program last asked for a picture (uptime, ms).
    watched: u64,
    running: bool,
}

// SAFETY: the descriptor belongs to the driver; only the camera thread
// calls it.
unsafe impl Send for Slot {}

static CAMERAS: IrqLock<Vec<Slot>> = IrqLock::new(Vec::new());
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static THREAD: AtomicBool = AtomicBool::new(false);

fn new_slot(id: u32, name: &str, driver: Option<(u32, *const CameraDesc)>) -> Slot {
    Slot { cam: Camera { id, name: String::from(name) }, driver, raw: None, last: None, watched: 0, running: false }
}

/// A driver registered a camera (`camera_register`): returns its number.
pub fn register_driver(device: u32, desc: *const CameraDesc) -> Status {
    // SAFETY: the driver keeps the descriptor alive.
    let d = unsafe { &*desc };
    let len = d.name.iter().position(|&b| b == 0).unwrap_or(d.name.len());
    let name = core::str::from_utf8(&d.name[..len]).ok().filter(|n| !n.trim().is_empty()).unwrap_or("Webcam");
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    crate::info!("camera", "camera {id}: {name}");
    CAMERAS.lock().push(new_slot(id, name, Some((device, desc))));
    if !THREAD.swap(true, Ordering::AcqRel) && crate::task::spawn_raw("camera", camera_thread, core::ptr::null_mut()).is_none() {
        THREAD.store(false, Ordering::Release);
    }
    id as Status
}

/// A picture from a driver's camera (`camera_frame`): kept as it is.
pub fn raw_frame(id: u32, format: u32, w: u32, h: u32, data: &[u8]) -> Status {
    let need = match format {
        CAMERA_RGB32 => (w as usize * h as usize).checked_mul(4),
        CAMERA_YUY2 => (w as usize * h as usize).checked_mul(2),
        CAMERA_NV12 => (w as usize * h as usize).checked_mul(3).map(|n| n / 2),
        CAMERA_MJPEG => Some(4),
        _ => None,
    };
    let Some(need) = need else { return E_INVAL };
    if w == 0 || h == 0 || data.len() < need || data.len() > MAX_BYTES {
        return E_INVAL;
    }
    // Nobody looks: do not even copy it.
    if !CAMERAS.lock().iter().any(|s| s.cam.id == id && s.running) {
        return OK;
    }
    let raw = Raw { format, w, h, data: data.to_vec() };
    if let Some(s) = CAMERAS.lock().iter_mut().find(|s| s.cam.id == id) {
        let n = s.raw.as_ref().map_or(0, |r| r.1).max(s.last.as_ref().map_or(0, |l| l.3)) + 1;
        s.raw = Some((raw, n));
    }
    OK
}

/// The cameras of device `device` went away.
pub fn remove_device(device: u32) {
    CAMERAS.lock().retain(|s| s.driver.is_none_or(|(d, _)| d != device));
}

/// The kernel made camera `id`, called `name`.
pub fn register(id: u32, name: &str) {
    let mut c = CAMERAS.lock();
    c.retain(|s| s.cam.id != id);
    c.push(new_slot(id, name, None));
}

/// Camera `id` went away.
pub fn remove(id: u32) {
    CAMERAS.lock().retain(|s| s.cam.id != id);
}

/// A new picture from camera `id`.
pub fn frame(id: u32, w: u32, h: u32, px: Vec<u32>) {
    if px.len() != (w * h) as usize {
        return;
    }
    if let Some(s) = CAMERAS.lock().iter_mut().find(|s| s.cam.id == id) {
        let n = s.last.as_ref().map_or(0, |l| l.3) + 1;
        s.last = Some((w, h, px, n));
    }
}

/// The cameras there are.
pub fn list() -> Vec<Camera> {
    CAMERAS.lock().iter().map(|s| s.cam.clone()).collect()
}

/// Camera `id`'s last picture, if newer than number `after`: width,
/// height, pixels and its number. Asking keeps a driver's camera running.
pub fn latest(id: u32, after: u64) -> Option<(u32, u32, Vec<u32>, u64)> {
    let now = crate::time::uptime_ms();
    let raw = {
        let mut c = CAMERAS.lock();
        let s = c.iter_mut().find(|s| s.cam.id == id)?;
        s.watched = now;
        let newer = s.raw.as_ref().is_some_and(|r| r.1 > s.last.as_ref().map_or(0, |l| l.3));
        if newer { s.raw.take() } else { None }
    };
    // Convert outside the lock: a big JPEG takes a while.
    if let Some((r, n)) = raw {
        if let Some((w, h, px)) = convert(&r) {
            if let Some(s) = CAMERAS.lock().iter_mut().find(|s| s.cam.id == id) {
                s.last = Some((w, h, px, n));
            }
        }
    }
    let c = CAMERAS.lock();
    let l = c.iter().find(|s| s.cam.id == id)?.last.as_ref()?;
    (l.3 > after).then(|| l.clone())
}

/// A driver's picture as 0xAARRGGBB pixels.
fn convert(r: &Raw) -> Option<(u32, u32, Vec<u32>)> {
    let img = match r.format {
        CAMERA_RGB32 => {
            let px = r.data.chunks_exact(4).take((r.w * r.h) as usize).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) | 0xFF00_0000);
            return Some((r.w, r.h, px.collect()));
        }
        CAMERA_YUY2 => justimage::yuv::yuy2(&r.data, r.w as usize, r.h as usize)?,
        CAMERA_NV12 => justimage::yuv::nv12(&r.data, r.w as usize, r.h as usize)?,
        CAMERA_MJPEG => justimage::decode(&r.data)?,
        _ => return None,
    };
    Some((img.w as u32, img.h as u32, img.px))
}

/// Starts the driver cameras someone watches and stops the others.
unsafe extern "C" fn camera_thread(_: *mut core::ffi::c_void) {
    loop {
        crate::task::sleep_ms(200);
        let now = crate::time::uptime_ms();
        // (id, descriptor, start?) for the cameras whose state changes.
        let todo: Vec<(u32, *const CameraDesc, bool)> = CAMERAS
            .lock()
            .iter()
            .filter_map(|s| {
                let (_, desc) = s.driver?;
                let want = s.watched != 0 && now.saturating_sub(s.watched) < IDLE_MS;
                (want != s.running).then_some((s.cam.id, desc, want))
            })
            .collect();
        for (id, desc, start) in todo {
            // SAFETY: the driver's descriptor; it outlives its device, and
            // only this thread calls it.
            let st = unsafe {
                let d = &*desc;
                if start { (d.start)(d.ctx) } else { (d.stop)(d.ctx) }
            };
            if start && st != OK {
                crate::warn!("camera", "camera {id} does not start ({st})");
            }
            if let Some(s) = CAMERAS.lock().iter_mut().find(|s| s.cam.id == id) {
                // A camera that does not start is tried again when watched anew.
                s.running = start && st == OK;
                if start && st != OK {
                    s.watched = 0;
                }
                if !start {
                    s.raw = None;
                }
            }
        }
    }
}

/// Colour bars of `w` x `h`, with a grey ramp under them: a picture for a
/// camera made to try things.
pub fn test_pattern(w: u32, h: u32) -> Vec<u32> {
    const BARS: [u32; 7] = [0xFFC0C0C0, 0xFFC0C000, 0xFF00C0C0, 0xFF00C000, 0xFFC000C0, 0xFFC00000, 0xFF0000C0];
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            px.push(if y < h * 3 / 4 {
                BARS[(x * 7 / w.max(1)) as usize]
            } else {
                let g = x * 255 / w.max(1);
                0xFF00_0000 | (g << 16) | (g << 8) | g
            });
        }
    }
    px
}
