//! The mouse pointer: drawn straight on the framebuffer over the back
//! buffer, so moving it costs a few hundred pixels and no redraw.
//!
//! Its position is in units, like everything the interface draws; on a
//! screen with two pixels per unit the arrow is drawn with twice the detail.

use super::gfx::{blend, Canvas, Rect};
use super::Display;
use crate::dev::input;

const W: i32 = 23;
const H: i32 = 23;
/// Where the tip is in the picture: the room round it is for the shadow.
const HOT: i32 = 2;

pub struct Cursor {
    pub x: i32,
    pub y: i32,
    pub buttons: u8,
    img: Canvas,
    drawn: Option<Rect>,
    raw: Option<(i32, i32)>,
    /// A tablet's last position (units), for movements while locked.
    abs: Option<(i32, i32)>,
    wheel: Option<i32>,
    /// Wheel movement since the last poll (positive: towards the user).
    pub scrolled: i32,
    /// Not drawn: a window holds the pointer locked (a game).
    pub hidden: bool,
}

/// Is (`x`, `y`) inside the polygon? Even-odd rule.
fn inside(poly: &[(i32, i32)], x: i32, y: i32) -> bool {
    let mut odd = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// The arrow: a head pointing up and to the left with a notch at the
/// back, every corner rounded wide, white inside a thick black edge. In tenths of a unit, the tip
/// near (`HOT`, `HOT`).
const ARROW: [(i32, i32); 76] = [(21, 52), (20, 49), (19, 46), (19, 42), (19, 38), (20, 35), (22, 32), (24, 29), (26, 26), (29, 24), (32, 22), (35, 20), (38, 19), (42, 19), (46, 19), (49, 20), (52, 21), (169, 66), (172, 67), (175, 69), (178, 71), (183, 76), (185, 79), (186, 82), (188, 86), (188, 89), (189, 93), (189, 96), (189, 100), (188, 103), (187, 107), (185, 110), (183, 113), (181, 116), (179, 119), (176, 121), (173, 123), (170, 124), (166, 126), (161, 127), (158, 129), (155, 130), (152, 132), (149, 134), (146, 136), (143, 138), (141, 141), (138, 143), (136, 146), (134, 149), (132, 152), (130, 155), (129, 158), (127, 161), (126, 165), (124, 170), (123, 173), (121, 176), (119, 179), (116, 181), (113, 183), (110, 185), (107, 187), (103, 188), (100, 189), (96, 189), (93, 189), (89, 188), (86, 188), (82, 186), (79, 185), (76, 183), (73, 180), (69, 175), (67, 172), (66, 169)];
/// How thick the edge is, outside the shape, in tenths of a unit.
const EDGE: i64 = 17;
/// The edge's black.
const INK: u32 = 0x0E;

/// The shadow: how far down it falls and how soft it is, in pixels per
/// unit; how dark.
const SHADOW_DY: i32 = 1;
const SHADOW_BLUR: i32 = 1;
const SHADOW_ALPHA: u32 = 110;

/// Is (`x`, `y`) within `d` of the outline `poly`?
fn near(poly: &[(i32, i32)], x: i32, y: i32, d: i64) -> bool {
    let (x, y) = (x as i64, y as i64);
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (ax, ay) = (poly[j].0 as i64, poly[j].1 as i64);
        let (bx, by) = (poly[i].0 as i64, poly[i].1 as i64);
        j = i;
        let (dx, dy) = (bx - ax, by - ay);
        let len = dx * dx + dy * dy;
        // The nearest point of the side, as a fraction of it in 1/1024.
        let t = if len == 0 { 0 } else { (((x - ax) * dx + (y - ay) * dy) * 1024 / len).clamp(0, 1024) };
        let (px, py) = (ax + dx * t / 1024 - x, ay + dy * t / 1024 - y);
        if px * px + py * py <= d * d {
            return true;
        }
    }
    false
}

/// The arrow at `scale` pixels per unit, anti-aliased with 4x4 samples per
/// pixel, over its shadow.
fn arrow(scale: i32) -> Canvas {
    let q = 4 * scale;
    let shape: alloc::vec::Vec<(i32, i32)> = ARROW.iter().map(|&(x, y)| (x * q, y * q)).collect();
    let mut c = Canvas::new_at(W, H, 0, scale);
    let (pw, ph) = (c.pixel_width(), c.pixel_height());
    // How much of each pixel the arrow with its edge covers, and its white
    // inside (0 to 255).
    let mut cover = alloc::vec![0u32; (pw * ph) as usize];
    let mut white = alloc::vec![0u32; (pw * ph) as usize];
    for y in 0..ph {
        for x in 0..pw {
            let (mut n, mut e) = (0, 0);
            for sy in 0..4 {
                for sx in 0..4 {
                    // The sample's middle, in tenths of a quarter pixel.
                    let (px, py) = ((x * 4 + sx) * 10 + 5, (y * 4 + sy) * 10 + 5);
                    let i = inside(&shape, px, py);
                    n += i as u32;
                    e += (i || near(&shape, px, py, EDGE * q as i64)) as u32;
                }
            }
            cover[(y * pw + x) as usize] = e * 255 / 16;
            white[(y * pw + x) as usize] = n * 255 / 16;
        }
    }
    // The shadow: the cover moved down and blurred, twice across and down
    // with a box as wide as the blur.
    let r = SHADOW_BLUR * scale;
    let dy = SHADOW_DY * scale;
    let mut shadow = alloc::vec![0u32; (pw * ph) as usize];
    for y in 0..ph {
        for x in 0..pw {
            if y >= dy {
                shadow[(y * pw + x) as usize] = cover[((y - dy) * pw + x) as usize];
            }
        }
    }
    for _ in 0..2 {
        let src = shadow.clone();
        for y in 0..ph {
            for x in 0..pw {
                let (mut sum, mut n) = (0, 0);
                for k in -r..=r {
                    let xx = x + k;
                    if (0..pw).contains(&xx) {
                        sum += src[(y * pw + xx) as usize];
                    }
                    n += 1;
                }
                shadow[(y * pw + x) as usize] = sum / n;
            }
        }
        let src = shadow.clone();
        for y in 0..ph {
            for x in 0..pw {
                let (mut sum, mut n) = (0, 0);
                for k in -r..=r {
                    let yy = y + k;
                    if (0..ph).contains(&yy) {
                        sum += src[(yy * pw + x) as usize];
                    }
                    n += 1;
                }
                shadow[(y * pw + x) as usize] = sum / n;
            }
        }
    }
    for i in 0..(pw * ph) as usize {
        let (f, sh) = (cover[i], shadow[i] * SHADOW_ALPHA / 255);
        // The arrow (black, white within) over the black shadow.
        let a = f + sh * (255 - f) / 255;
        if a == 0 {
            continue;
        }
        let light = INK + white[i].min(f) * (255 - INK) / f.max(1);
        let v = (light * f / a).min(255);
        c.px[i] = (a << 24) | (v << 16) | (v << 8) | v;
    }
    c
}

impl Cursor {
    pub fn new(w: i32, h: i32, scale: i32) -> Cursor {
        // Movements from now on count: the first one is not taken for where
        // the device starts (a pointer that has not moved yet is at 0, 0).
        let p = input::pointer().unwrap_or_default();
        Cursor { x: w / 2, y: h / 2, buttons: 0, img: arrow(scale), drawn: None, raw: Some((p.x, p.y)), abs: None, wheel: Some(p.wheel), scrolled: 0, hidden: false }
    }

    /// The screen has another scale: the arrow is drawn for it and keeps
    /// its place on the screen.
    pub fn set_scale(&mut self, scale: i32) {
        let old = self.img.scale();
        if old == scale {
            return;
        }
        self.x = self.x * old / scale;
        self.y = self.y * old / scale;
        self.img = arrow(scale);
        self.drawn = None;
    }

    /// Reads the pointing device. Returns whether the position changed.
    pub fn poll(&mut self, w: i32, h: i32) -> bool {
        let Some(p) = input::pointer() else { return false };
        self.buttons = p.buttons;
        // The wheel counts up as it turns towards the user: scrolling down.
        self.scrolled = self.wheel.map_or(0, |w| p.wheel - w);
        self.wheel = Some(p.wheel);
        let (old_x, old_y) = (self.x, self.y);
        if p.absolute {
            // Tablets report screen pixels.
            let k = self.img.scale();
            self.x = p.x / k;
            self.y = p.y / k;
            self.abs = Some((self.x, self.y));
        } else {
            if let Some((rx, ry)) = self.raw {
                // Drivers report motion in screen directions (down is
                // positive), whatever the device counts.
                self.x += p.x - rx;
                self.y += p.y - ry;
            }
            self.raw = Some((p.x, p.y));
        }
        self.x = self.x.clamp(0, w - 1);
        self.y = self.y.clamp(0, h - 1);
        (self.x, self.y) != (old_x, old_y)
    }

    /// Reads the pointing device with the pointer locked: it stays where it
    /// is, and the movement (units) is returned.
    pub fn poll_still(&mut self) -> (i32, i32) {
        let Some(p) = input::pointer() else { return (0, 0) };
        self.buttons = p.buttons;
        self.scrolled = self.wheel.map_or(0, |w| p.wheel - w);
        self.wheel = Some(p.wheel);
        if p.absolute {
            let k = self.img.scale();
            let now = (p.x / k, p.y / k);
            let moved = self.abs.map_or((0, 0), |(ax, ay)| (now.0 - ax, now.1 - ay));
            self.abs = Some(now);
            moved
        } else {
            let moved = self.raw.map_or((0, 0), |(rx, ry)| (p.x - rx, p.y - ry));
            self.raw = Some((p.x, p.y));
            moved
        }
    }

    /// Where a click reported at device position (`x`, `y`) happened on
    /// the screen.
    pub fn click_at(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
        match input::pointer() {
            Some(p) if p.absolute => {
                let k = self.img.scale();
                ((x / k).clamp(0, w - 1), (y / k).clamp(0, h - 1))
            }
            _ => (self.x, self.y),
        }
    }

    /// Puts the screen under the pointer back as the back buffer has it.
    pub fn hide(&mut self, d: &Display) {
        if let Some(r) = self.drawn.take() {
            d.present(r);
        }
    }

    pub fn show(&mut self, d: &Display) {
        if self.hidden {
            return;
        }
        let r = self.rect().intersect(&d.scene.bounds());
        let k = d.scene.scale();
        if k != self.img.scale() {
            self.img = arrow(k);
        }
        let (ox, oy) = ((self.x - HOT) * k, (self.y - HOT) * k);
        for y in r.y * k..r.bottom() * k {
            for x in r.x * k..r.right() * k {
                let p = self.img.pixel(x - ox, y - oy);
                let a = p >> 24;
                if a != 0 {
                    d.put_screen(x, y, blend(d.scene.pixel(x, y), p, a));
                }
            }
        }
        crate::dev::display::flush(r.x * k, r.y * k, r.w * k, r.h * k);
        self.drawn = Some(r);
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.x - HOT, self.y - HOT, W, H)
    }
}
