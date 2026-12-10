//! Two shapes of glass that come apart like drops of water: while they are
//! near, a neck joins them, thinner and thinner, until it snaps. The two
//! shapes are drawn as they are; this draws only the neck (and hides their
//! edges where it joins them).
//!
//! The union is a "smooth minimum" of the two shapes' distance fields: with
//! `k` units of give, two shapes less than about `k / 2` apart are joined.
//! All in whole numbers (sixteenths of a pixel): the kernel has no fast
//! floating point.

use super::{blend, isqrt, Canvas, Rect};

/// Sixteenths of a pixel.
const SUB: i32 = 16;

/// A rounded rectangle in sixteenths of a pixel: centre, half sizes, corner.
#[derive(Clone, Copy)]
struct Blob {
    cx: i32,
    cy: i32,
    hw: i32,
    hh: i32,
    r: i32,
}

impl Blob {
    /// How far (`x`, `y`) is from the edge: negative inside.
    #[inline]
    fn dist(&self, x: i32, y: i32) -> i32 {
        let qx = (x - self.cx).abs() - self.hw + self.r;
        let qy = (y - self.cy).abs() - self.hh + self.r;
        let (ox, oy) = (qx.max(0) as u32, qy.max(0) as u32);
        let out = if ox == 0 {
            oy as i32
        } else if oy == 0 {
            ox as i32
        } else {
            isqrt(ox.saturating_mul(ox).saturating_add(oy.saturating_mul(oy))) as i32
        };
        out + qx.max(qy).min(0) - self.r
    }
}

/// The smooth minimum of two distances with `k` of give.
#[inline]
fn smin(a: i32, b: i32, k: i32) -> i32 {
    let h = (k - (a - b).abs()).max(0) as i64;
    a.min(b) - (h * h / (4 * k as i64)) as i32
}

/// How far from `a`'s edge its rim (the line, and the squircle's corners
/// against these round ones) may lie inside `b`.
const RIM: i32 = 3 * SUB;

/// The glass at pixel (`x`, `y`) of a canvas of scale `s`: `src` with
/// `tint` over it, or `solid`; None off `src`.
#[inline]
fn glass_at(src: Option<&Canvas>, x: i32, y: i32, s: i32, tint: u32, solid: u32) -> Option<u32> {
    match src {
        Some(src) => {
            let (sx, sy) = (x * src.scale() / s, y * src.scale() / s);
            if sx < 0 || sy < 0 || sx >= src.pixel_width() || sy >= src.pixel_height() {
                return None;
            }
            Some(blend(src.pixel(sx, sy), tint, tint >> 24))
        }
        None => Some(solid),
    }
}

impl Canvas {
    fn blob(&self, r: Rect, rad: i32) -> Blob {
        let s = self.scale() * SUB;
        let rad = rad.min(r.w / 2).min(r.h / 2).max(0);
        Blob { cx: r.x * s + r.w * s / 2, cy: r.y * s + r.h * s / 2, hw: r.w * s / 2, hh: r.h * s / 2, r: rad * s }
    }

    /// The neck between two shapes of glass, `a` and `b` (rectangles with
    /// corners of `ra` and `rb`, in units), with `k` units of give: `src`
    /// (the blurred wallpaper) with `tint` over it, or `solid` where there
    /// is no wallpaper to show (over a window); its edge in `line`;
    /// everything at `opacity`.
    #[allow(clippy::too_many_arguments)]
    pub fn goo(&mut self, src: Option<&Canvas>, a: Rect, ra: i32, b: Rect, rb: i32, k: i32, tint: u32, solid: u32, line: u32, opacity: u32) {
        if k <= 0 || opacity == 0 {
            return;
        }
        let (ba, bb) = (self.blob(a, ra), self.blob(b, rb));
        let s = self.scale();
        let ks = k * s * SUB;
        // Only where both are within the give.
        let near = a.grow(k).intersect(&b.grow(k));
        if near.is_empty() {
            return;
        }
        let area = Rect::new(near.x * s, near.y * s, near.w * s, near.h * s).intersect(&self.pixel_clip());
        let band = SUB + SUB / 2;
        for y in area.y..area.bottom() {
            let py = y * SUB + SUB / 2;
            for x in area.x..area.right() {
                let pxx = x * SUB + SUB / 2;
                let (d1, d2) = (ba.dist(pxx, py), bb.dist(pxx, py));
                let lo = d1.min(d2);
                // Deep inside either shape: what it holds stays; but where
                // `a`'s rim (drawn over `b`) crosses `b`, glass hides it, the
                // two being one.
                if lo < -band {
                    if d2 < -band && d1.abs() <= RIM {
                        if let Some(glass) = glass_at(src, x, y, s, tint, solid) {
                            let a8 = if src.is_some() { 255 } else { solid >> 24 };
                            self.blend_pixel(x, y, ((a8 * opacity / 255) << 24) | (glass & 0xFF_FFFF));
                        }
                    }
                    continue;
                }
                let d = smin(d1, d2, ks);
                // The neck adds nothing here.
                if lo - d < SUB / 2 {
                    continue;
                }
                if d >= SUB / 2 {
                    continue;
                }
                // How much of the pixel the neck covers (0..16).
                let cov = (SUB / 2 - d).clamp(0, SUB) as u32;
                let Some(glass) = glass_at(src, x, y, s, tint, solid) else { continue };
                let a8 = if src.is_some() { 255 } else { solid >> 24 };
                self.blend_pixel(x, y, (((a8 * cov / 16 * opacity / 255) << 24) | (glass & 0xFF_FFFF)) as u32);
                // Its edge: the outermost pixel and a half.
                if d > -band {
                    let la = (line >> 24) * opacity / 255;
                    let edge = (band - (d + SUB / 2 - SUB).abs()).clamp(0, SUB) as u32;
                    let e = la * edge.min(cov) / 16;
                    if e > 0 {
                        self.blend_pixel(x, y, (e << 24) | (line & 0xFF_FFFF));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        let b = Blob { cx: 0, cy: 0, hw: 160, hh: 80, r: 32 };
        assert_eq!(b.dist(0, 0), -80);
        assert_eq!(b.dist(0, 96), 16);
        assert_eq!(b.dist(200, 0), 40);
        // Past a round corner: along the diagonal from its centre.
        let d = b.dist(128 + 30, 48 + 40);
        assert_eq!(d, 50 - 32);
    }

    #[test]
    fn a_neck_only_when_near() {
        assert_eq!(smin(100, 200, 50), 100);
        assert!(smin(30, 30, 160) < 0);
        assert!(smin(90, 90, 160) > 0);
    }

    #[test]
    fn the_neck_is_drawn_between_two_close_shapes_and_not_far_ones() {
        let mut c = Canvas::new(100, 60, 0xFF00_0000);
        let top = Rect::new(30, 4, 40, 20);
        let bottom = Rect::new(10, 30, 80, 26);
        c.goo(None, top, 10, bottom, 13, 16, 0, 0xFFFF_FFFF, 0, 255);
        // In the gap between them, in the middle: the neck.
        assert_eq!(c.pixel(50, 27) & 0xFF, 0xFF);
        // Far to the side, in the gap: nothing.
        assert_eq!(c.pixel(5, 27) & 0xFF, 0);
        let mut c = Canvas::new(100, 80, 0xFF00_0000);
        let far = Rect::new(30, 60, 40, 18);
        c.goo(None, top, 10, far, 9, 16, 0, 0xFFFF_FFFF, 0, 255);
        assert_eq!(c.pixel(50, 42) & 0xFF, 0);
    }

    #[test]
    fn the_rim_of_the_first_shape_inside_the_second_goes() {
        // `a`'s edge, drawn over `b` where they overlap: glass covers it.
        let mut c = Canvas::new(100, 50, 0xFF00_0000);
        let (a, b) = (Rect::new(10, 10, 40, 30), Rect::new(40, 10, 40, 30));
        for y in 10..40 {
            c.blend_pixel(49, y, 0xFFFF_0000);
        }
        c.blend_pixel(30, 25, 0xFFFF_0000);
        c.goo(None, a, 10, b, 10, 16, 0, 0xFFFF_FFFF, 0, 255);
        assert_eq!(c.pixel(49, 25), 0xFFFF_FFFF);
        // Inside `a` alone, what it holds stays.
        assert_eq!(c.pixel(30, 25), 0xFFFF_0000);
    }
}
