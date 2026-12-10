//! Lente d'ingrandimento: a lens that follows the pointer and shows what is
//! under it bigger, as Windows' Magnifier in its lens view. It is drawn
//! over everything (the windows of programs too) after each frame, from
//! the picture just drawn.
//!
//! Just and + makes it bigger (it comes on at 2x), Just and - smaller (it
//! goes at 1x), Just and Esc takes it away; also from Impostazioni >
//! Accessibilità and the launcher.

use super::gfx::{Canvas, Rect};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The lens, in units.
pub const LENS_W: i32 = 520;
pub const LENS_H: i32 = 300;
const BORDER: i32 = 3;
pub const MAX: u32 = 8;

/// How much bigger (0: no lens).
static ZOOM: AtomicU32 = AtomicU32::new(0);
/// The lens changed (it came, went or zoomed): draw where it is again.
static CHANGED: AtomicBool = AtomicBool::new(false);

pub fn zoom() -> u32 {
    ZOOM.load(Relaxed)
}

pub fn on() -> bool {
    zoom() >= 2
}

/// Sets the zoom (0 or 1: off).
pub fn set(z: u32) {
    let z = if z < 2 { 0 } else { z.min(MAX) };
    if ZOOM.swap(z, Relaxed) != z {
        CHANGED.store(true, Relaxed);
        crate::dev::input::wake_gui_soon();
    }
}

/// One step bigger; the first one turns it on.
pub fn bigger() {
    set(if on() { zoom() + 1 } else { 2 });
}

/// One step smaller; below 2x it goes.
pub fn smaller() {
    set(zoom().saturating_sub(1));
}

pub fn toggle() {
    set(if on() { 0 } else { 2 });
}

pub fn take_changed() -> bool {
    CHANGED.swap(false, Relaxed)
}

/// The lens round the pointer at (`x`, `y`) on a screen `w` x `h`: below
/// and to the right of it, so that it does not hide what is being pointed
/// at... unless that leaves the screen; centred on it otherwise.
pub fn lens_at(x: i32, y: i32, w: i32, h: i32) -> Rect {
    let lw = LENS_W.min(w);
    let lh = LENS_H.min(h);
    let lx = (x - lw / 2).clamp(0, (w - lw).max(0));
    let ly = (y - lh / 2).clamp(0, (h - lh).max(0));
    Rect::new(lx, ly, lw, lh)
}

/// Draws the lens `lens` over `scene`, showing round (`x`, `y`) bigger:
/// `scene` must be up to date under all of the lens.
pub fn draw(scene: &mut Canvas, x: i32, y: i32, lens: Rect) {
    let z = zoom() as i32;
    if z < 2 {
        return;
    }
    let inner = Rect::new(lens.x + BORDER, lens.y + BORDER, lens.w - 2 * BORDER, lens.h - 2 * BORDER);
    let (sw, sh) = ((inner.w / z).max(1), (inner.h / z).max(1));
    let b = scene.bounds();
    let sx = (x - sw / 2).clamp(b.x, (b.right() - sw).max(b.x));
    let sy = (y - sh / 2).clamp(b.y, (b.bottom() - sh).max(b.y));
    let picture = scene.crop(Rect::new(sx, sy, sw, sh));
    scene.fill_round(lens, 4, 0xFF10_1218);
    scene.draw_scaled(&picture, inner, 255);
    // A frame in justOS's orange, and the zoom in a corner.
    scene.stroke_round(lens, 4, BORDER, 0xFFFF_5A1F);
    let label = alloc::format!("{z}x");
    let tw = super::text::width(super::text::Font::Strong, &label) + 14;
    let tag = Rect::new(lens.right() - BORDER - tw - 6, lens.y + BORDER + 6, tw, 22);
    scene.fill_round(tag, 11, 0xE010_1218);
    super::text::draw_centered(scene, super::text::Font::Strong, tag.x + tw / 2, tag.y + 3, &label, 0xFFFF_FFFF);
}
