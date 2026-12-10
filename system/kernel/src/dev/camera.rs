//! Cameras: where a camera driver hands its pictures to the system, and
//! where the Fotocamera app takes them from.
//!
//! A driver registers a camera with [`register`] and gives each new
//! picture to [`frame`] (RGB, top row first, `0xAARRGGBB`). There is no
//! such driver yet: USB webcams (the video class) send their pictures by
//! isochronous transfers, which the xHCI driver does not do yet.

use crate::sync::IrqLock;
use alloc::string::String;
use alloc::vec::Vec;

/// A camera, as the system knows it.
#[derive(Clone)]
pub struct Camera {
    pub id: u32,
    pub name: String,
}

struct Slot {
    cam: Camera,
    /// The last picture: width, height, pixels, and its number.
    last: Option<(u32, u32, Vec<u32>, u64)>,
}

static CAMERAS: IrqLock<Vec<Slot>> = IrqLock::new(Vec::new());

/// A driver found camera `id`, called `name`.
pub fn register(id: u32, name: &str) {
    let mut c = CAMERAS.lock();
    c.retain(|s| s.cam.id != id);
    c.push(Slot { cam: Camera { id, name: String::from(name) }, last: None });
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
/// height, pixels and its number.
pub fn latest(id: u32, after: u64) -> Option<(u32, u32, Vec<u32>, u64)> {
    let c = CAMERAS.lock();
    let l = c.iter().find(|s| s.cam.id == id)?.last.as_ref()?;
    (l.3 > after).then(|| l.clone())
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
