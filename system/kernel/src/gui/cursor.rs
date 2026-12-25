//! The mouse pointer: drawn straight on the framebuffer over the back
//! buffer, so moving it costs a few hundred pixels and no redraw.
//!
//! Its position is in units, like everything the interface draws; on a
//! screen with two pixels per unit the arrow is drawn with twice the detail.

use super::gfx::{blend, Canvas, Rect};
use super::Display;
use crate::dev::input;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};
use justshell::wm::Handle;

const W: i32 = 23;
const H: i32 = 23;
/// Where the tip is in the picture: the room round it is for the shadow.
const HOT: i32 = 2;

/// The resize pointers' picture: square, the pointer in its middle.
const RS: i32 = 56;

/// What the pointer looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Arrow,
    /// Over a window's side or corner: the edge itself (a long line on a
    /// side, the rounded corner on a corner). While dragging, `dir` is
    /// the way it goes (the sign across and down) and a triangle shows it.
    Resize { handle: Handle, dir: (i8, i8) },
    /// Over text, and over text written downwards.
    Text,
    TextDown,
    /// Over a link or a button.
    Hand,
    /// Over what can be dragged about, and while it is.
    Grab,
    Grabbing,
    Cross,
    Move,
    /// Not here.
    No,
    ZoomIn,
    ZoomOut,
    /// The program is busy: a ring that turns, at one of [`TURN`] places.
    Wait(u8),
    /// None: the program hides it (a film, a game).
    Hidden,
    /// A program's own [`Picture`], by its number.
    Own(u64),
}

/// The picture a program gives the pointer over its window.
pub struct Picture {
    id: u64,
    px: Canvas,
    /// How big it is shown, and where the pointer is in it (units).
    size: (i32, i32),
    hot: (i32, i32),
}

impl Picture {
    pub fn new(px: Canvas, size: (i32, i32), hot: (i32, i32)) -> Picture {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Picture { id: NEXT.fetch_add(1, Ordering::Relaxed), px, size, hot }
    }
}

/// What a program wants the pointer to look like over its window.
#[derive(Clone)]
pub enum Look {
    Shape(Shape),
    Picture(Arc<Picture>),
}

impl Look {
    /// The shape number `n` of Wayland's cursor-shape-v1; the arrow for one
    /// it has no picture for (help, a menu, something copied).
    pub fn numbered(n: u64) -> Look {
        let edge = |handle| Shape::Resize { handle, dir: (0, 0) };
        Look::Shape(match n {
            0 => Shape::Hidden,
            4 => Shape::Hand,
            6 => Shape::Wait(0),
            7 | 8 => Shape::Cross,
            9 => Shape::Text,
            10 => Shape::TextDown,
            13 | 32 | 36 => Shape::Move,
            14 | 15 => Shape::No,
            16 => Shape::Grab,
            17 => Shape::Grabbing,
            18 | 25 | 26 | 30 => edge(Handle::E),
            19 | 22 | 27 | 31 => edge(Handle::N),
            20 | 28 => edge(Handle::NE),
            21 => edge(Handle::NW),
            23 | 29 => edge(Handle::SE),
            24 => edge(Handle::SW),
            33 => Shape::ZoomIn,
            34 => Shape::ZoomOut,
            _ => Shape::Arrow,
        })
    }
}

pub struct Cursor {
    pub x: i32,
    pub y: i32,
    pub buttons: u8,
    img: Canvas,
    /// The picture's size and where the pointer is in it (units).
    size: (i32, i32),
    hot: (i32, i32),
    shape: Shape,
    /// The program's picture, while it is one.
    own: Option<Arc<Picture>>,
    /// Resize pictures drawn already, at the scale of the first.
    pics: Vec<(Shape, Canvas)>,
    /// The shape changed since the screen last had the pointer drawn.
    changed: bool,
    /// Turning into the shape it has now, if it still is.
    morph: Option<Morph>,
    /// Fields worked out already, at the scale of the picture.
    fields: Vec<(Shape, Field)>,
    drawn: Option<Rect>,
    raw: Option<(i32, i32)>,
    /// A tablet's last position (units), for movements while locked.
    abs: Option<(i32, i32)>,
    wheel: Option<i32>,
    hwheel: Option<i32>,
    /// Wheel movement since the last poll (positive: towards the user).
    pub scrolled: i32,
    /// The horizontal wheel's notches since the last poll (right positive).
    pub hscrolled: i32,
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

/// Is (`x`, `y`) within `d` of the open line through `pts`?
fn near_line(pts: &[(i32, i32)], x: i32, y: i32, d: i64) -> bool {
    let (x, y) = (x as i64, y as i64);
    pts.windows(2).any(|s| {
        let (ax, ay) = (s[0].0 as i64, s[0].1 as i64);
        let (bx, by) = (s[1].0 as i64, s[1].1 as i64);
        let (dx, dy) = (bx - ax, by - ay);
        let len = dx * dx + dy * dy;
        let t = if len == 0 { 0 } else { (((x - ax) * dx + (y - ay) * dy) * 1024 / len).clamp(0, 1024) };
        let (px, py) = (ax + dx * t / 1024 - x, ay + dy * t / 1024 - y);
        px * px + py * py <= d * d
    })
}

/// The arrow at `scale` pixels per unit, anti-aliased with 4x4 samples per
/// pixel, over its shadow.
fn arrow(scale: i32) -> Canvas {
    let q = 4 * scale;
    let shape: Vec<(i32, i32)> = ARROW.iter().map(|&(x, y)| (x * q, y * q)).collect();
    let edge = EDGE * q as i64;
    render(W, H, scale, |px, py| inside(&shape, px, py), |px, py| near(&shape, px, py, edge))
}

/// The resize line's white, half its width, in tenths of a unit.
const LINE: i64 = 20;
/// How long a side's line is, half of it, in tenths of a unit.
const SIDE: i32 = 150;
/// The corner's radius (the window's own, 26 units), and how long its
/// straight legs go on.
const ROUND: i32 = 260;
const LEG: i32 = 40;

/// cos of 0, 5, ..., 90 degrees, in thousandths.
const COS: [i32; 19] = [1000, 996, 985, 966, 940, 906, 866, 819, 766, 707, 643, 574, 500, 423, 342, 259, 174, 87, 0];

/// The resize pointer's lines, in tenths of a unit round the pointer: the
/// edge (a side's straight line or the rounded corner) and the drag's
/// triangle, if it goes somewhere.
fn stroke(handle: Handle, dir: (i8, i8)) -> (Vec<(i32, i32)>, Option<[(i32, i32); 3]>) {
    use Handle::*;
    // Across (-1 left, 1 right) and down the way out of the window.
    let out: (i32, i32) = match handle {
        N => (0, -1),
        S => (0, 1),
        E => (1, 0),
        W => (-1, 0),
        NE => (1, -1),
        NW => (-1, -1),
        SE => (1, 1),
        SW => (-1, 1),
    };
    let mut line: Vec<(i32, i32)> = Vec::new();
    // Which way the triangle points: only across the edge on a side.
    let (dx, dy) = (dir.0 as i32, dir.1 as i32);
    let way = match out {
        (0, _) => (0, dy),
        (_, 0) => (dx, 0),
        _ => (dx, dy),
    };
    if out.0 == 0 {
        line.extend([(-SIDE, 0), (SIDE, 0)]);
    } else if out.1 == 0 {
        line.extend([(0, -SIDE), (0, SIDE)]);
    } else {
        // The top left corner, then turned: its curve's middle on the
        // pointer, its centre inwards.
        let c = ROUND * 707 / 1000;
        line.push((c - ROUND, c + LEG));
        for k in 0..COS.len() {
            line.push((c - ROUND * COS[k] / 1000, c - ROUND * COS[COS.len() - 1 - k] / 1000));
        }
        line.push((c + LEG, c - ROUND));
        for p in &mut line {
            *p = (-out.0 * p.0, -out.1 * p.1);
        }
    }
    // The triangle beside the line: from `BASE` out to `TIP`, `WIDE`
    // either side.
    const BASE: i32 = 85;
    const TIP: i32 = 170;
    const WIDE: i32 = 55;
    let tri = (way != (0, 0)).then(|| {
        // The way as a length of 1000.
        let n = if way.0 != 0 && way.1 != 0 { 707 } else { 1000 };
        let (ux, uy) = (way.0 * n, way.1 * n);
        let at = |d: i32, side: i32| ((ux * d - uy * side) / 1000, (uy * d + ux * side) / 1000);
        [at(BASE, -WIDE), at(TIP, 0), at(BASE, WIDE)]
    });
    (line, tri)
}

/// Places of the waiting ring, and how long it stays at each (ms).
const TURN: u8 = 12;
const TURN_MS: u64 = 70;

/// A stroke with round ends: from, to and half its width (tenths of a unit
/// round the pointer).
type Stroke = ((i32, i32), (i32, i32), i32);

/// What a shape that is not the arrow or a resize one is made of: strokes,
/// and thin lines cut out of them (between the fingers of a hand).
fn strokes(shape: Shape) -> (Vec<Stroke>, Vec<Stroke>) {
    let mut s: Vec<Stroke> = Vec::new();
    let mut cut: Vec<Stroke> = Vec::new();
    // `n` of the 12 pieces of a ring of radius `r`, from piece `from`.
    let ring = |s: &mut Vec<Stroke>, r: i32, half: i32, from: usize, n: usize| {
        let at = |k: usize| {
            let k = k % 24;
            let (c, d) = (COS[(k % 6) * 3], COS[18 - (k % 6) * 3]);
            let (x, y) = match k / 6 {
                0 => (c, d),
                1 => (-d, c),
                2 => (-c, -d),
                _ => (d, -c),
            };
            (x * r / 1000, y * r / 1000)
        };
        for k in from * 2..(from + n) * 2 {
            s.push((at(k), at(k + 1), half));
        }
    };
    match shape {
        Shape::Text | Shape::TextDown => {
            s.push(((0, -72), (0, 72), 11));
            for v in [-1, 1] {
                s.push(((-30, 84 * v), (0, 72 * v), 11));
                s.push(((30, 84 * v), (0, 72 * v), 11));
            }
            if shape == Shape::TextDown {
                for (a, b, _) in &mut s {
                    (*a, *b) = ((a.1, a.0), (b.1, b.0));
                }
            }
        }
        Shape::Hand => {
            s.push(((0, 14), (0, 100), 16)); // the finger that points
            s.push(((31, 68), (31, 110), 16));
            s.push(((61, 74), (61, 112), 15));
            s.push(((89, 84), (89, 116), 14));
            s.push(((-34, 92), (4, 134), 15)); // the thumb
            s.push(((18, 124), (70, 124), 34));
            s.push(((28, 142), (66, 142), 32));
            for (x, y) in [(16, 74), (46, 76), (76, 84)] {
                cut.push(((x, y), (x, 104), 5));
            }
        }
        Shape::Grab | Shape::Grabbing => {
            let up = if shape == Shape::Grab { 0 } else { 34 };
            for (x, y) in [(-46, -46), (-16, -62), (14, -58), (43, -40)] {
                s.push(((x, y + up), (x, 20), 15));
            }
            s.push(((-76 + up, 8 + up / 3), (-44, 44), 14)); // the thumb
            s.push(((-26, 30), (24, 30), 34));
            s.push(((-18, 48), (20, 48), 32));
            for (x, y) in [(-31, -38), (-1, -50), (29, -40)] {
                cut.push(((x, y + up), (x, 4), 5));
            }
        }
        Shape::Cross => {
            s.push(((-90, 0), (90, 0), 9));
            s.push(((0, -90), (0, 90), 9));
        }
        Shape::Move => {
            for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let tip = (x * 98, y * 98);
                s.push(((0, 0), tip, 10));
                for v in [-1, 1] {
                    s.push((tip, (x * 70 + y * 28 * v, y * 70 + x * 28 * v), 10));
                }
            }
        }
        Shape::No => {
            ring(&mut s, 72, 14, 0, 12);
            s.push(((-51, -51), (51, 51), 14));
        }
        Shape::ZoomIn | Shape::ZoomOut => {
            ring(&mut s, 60, 12, 0, 12);
            s.push(((54, 54), (96, 96), 16));
            s.push(((-26, 0), (26, 0), 8));
            if shape == Shape::ZoomIn {
                s.push(((0, -26), (0, 26), 8));
            }
        }
        Shape::Wait(at) => ring(&mut s, 66, 15, at as usize, 9),
        _ => {}
    }
    (s, cut)
}

/// A resize pointer's picture, the pointer in its middle.
fn resize(handle: Handle, dir: (i8, i8), scale: i32) -> Canvas {
    let (line, tri) = stroke(handle, dir);
    let q = 4 * scale;
    let mid = RS * 5;
    let to = |&(x, y): &(i32, i32)| ((x + mid) * q, (y + mid) * q);
    let line: Vec<(i32, i32)> = line.iter().map(to).collect();
    let tri: Option<Vec<(i32, i32)>> = tri.map(|t| t.iter().map(to).collect());
    let (core, edge) = (LINE * q as i64, (LINE + EDGE) * q as i64);
    render(
        RS,
        RS,
        scale,
        |px, py| near_line(&line, px, py, core) || tri.as_ref().is_some_and(|t| inside(t, px, py)),
        |px, py| near_line(&line, px, py, edge) || tri.as_ref().is_some_and(|t| near(t, px, py, EDGE * q as i64)),
    )
}

/// A `w` by `h` picture at `scale` pixels per unit, anti-aliased with 4x4
/// samples per pixel, over its shadow: white where `white` holds, black
/// where only `edge` does (both asked in tenths of a quarter pixel).
fn render(w: i32, h: i32, scale: i32, white_at: impl Fn(i32, i32) -> bool, edge_at: impl Fn(i32, i32) -> bool) -> Canvas {
    let c = Canvas::new_at(w, h, 0, scale);
    let (pw, ph) = (c.pixel_width(), c.pixel_height());
    // How much of each pixel the shape with its edge covers, and its white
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
                    let i = white_at(px, py);
                    n += i as u32;
                    e += (i || edge_at(px, py)) as u32;
                }
            }
            cover[(y * pw + x) as usize] = e * 255 / 16;
            white[(y * pw + x) as usize] = n * 255 / 16;
        }
    }
    compose(c, &cover, &white)
}

/// The picture `c` from how much of each pixel the shape with its edge
/// covers and how much its white (0 to 255), over its shadow.
fn compose(mut c: Canvas, cover: &[u32], white: &[u32]) -> Canvas {
    let (pw, ph, scale) = (c.pixel_width(), c.pixel_height(), c.scale());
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
        // The shape (black, white within) over the black shadow.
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

/// How long the pointer takes to turn from one shape into another (ms).
const MORPH_MS: u64 = 160;

/// A shape as a field of distances, to turn one shape into another: at
/// each pixel of a picture as big as a resize pointer's, with the pointer
/// in its middle, how far its middle is from the shape's white (in
/// hundredths of a unit, below 0 inside).
#[derive(Clone)]
struct Field {
    d: Vec<i32>,
    /// Pixels across (and down).
    n: i32,
    /// The shape's middle, from the pointer (hundredths of a unit): what
    /// moves onto the other's while it turns.
    mid: (i32, i32),
}

/// The square of the distance from (`x`, `y`) to the segment `a`-`b`.
fn seg_d2(x: i64, y: i64, a: (i32, i32), b: (i32, i32)) -> i64 {
    let (ax, ay, bx, by) = (a.0 as i64, a.1 as i64, b.0 as i64, b.1 as i64);
    let (dx, dy) = (bx - ax, by - ay);
    let len = dx * dx + dy * dy;
    let t = if len == 0 { 0 } else { (((x - ax) * dx + (y - ay) * dy) * 4096 / len).clamp(0, 4096) };
    let (px, py) = (ax + dx * t / 4096 - x, ay + dy * t / 4096 - y);
    px * px + py * py
}

fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// How far (`x`, `y`) is from the polygon's outline, below 0 inside.
fn poly_dist(poly: &[(i32, i32)], x: i64, y: i64) -> i64 {
    let mut j = poly.len() - 1;
    let mut best = i64::MAX;
    for i in 0..poly.len() {
        best = best.min(seg_d2(x, y, poly[j], poly[i]));
        j = i;
    }
    let d = isqrt(best);
    if inside(poly, x as i32, y as i32) { -d } else { d }
}

/// The field of `shape` at `scale` pixels per unit.
fn field(shape: Shape, scale: i32) -> Field {
    let n = RS * scale;
    if !matches!(shape, Shape::Arrow | Shape::Resize { .. }) {
        let (white, cut) = strokes(shape);
        let near = |of: &[Stroke], x: i64, y: i64| {
            of.iter().map(|&(a, b, r)| isqrt(seg_d2(x, y, (a.0 * 10, a.1 * 10), (b.0 * 10, b.1 * 10))) - r as i64 * 10).min()
        };
        let mut d = Vec::with_capacity((n * n) as usize);
        for py in 0..n {
            for px in 0..n {
                let x = ((2 * px + 1) * 50 / scale - RS * 50) as i64;
                let y = ((2 * py + 1) * 50 / scale - RS * 50) as i64;
                let mut v = near(&white, x, y).unwrap_or(100_000);
                if let Some(c) = near(&cut, x, y) {
                    v = v.max(-c);
                }
                d.push(v.clamp(-100_000, 100_000) as i32);
            }
        }
        let mid = if shape == Shape::Hand { (250, 800) } else { (0, 0) };
        return Field { d, n, mid };
    }
    let hund = |pts: &[(i32, i32)]| -> Vec<(i32, i32)> { pts.iter().map(|&(x, y)| (x * 10, y * 10)).collect() };
    // The arrow's tip on the pointer; a resize pointer is round it already.
    let (poly, line, tri, mid) = match shape {
        Shape::Arrow => {
            let tip = HOT * 10;
            let pts: Vec<(i32, i32)> = ARROW.iter().map(|&(x, y)| ((x - tip) * 10, (y - tip) * 10)).collect();
            (pts, Vec::new(), None, (600, 600))
        }
        Shape::Resize { handle, dir } => {
            let (line, tri) = stroke(handle, dir);
            (Vec::new(), hund(&line), tri.map(|t| hund(&t)), (0, 0))
        }
        _ => unreachable!("made of strokes, above"),
    };
    let mut d = alloc::vec![0i32; (n * n) as usize];
    for py in 0..n {
        for px in 0..n {
            // The pixel's middle from the pointer, in hundredths.
            let x = ((2 * px + 1) * 50 / scale - RS * 50) as i64;
            let y = ((2 * py + 1) * 50 / scale - RS * 50) as i64;
            let v = if !poly.is_empty() {
                poly_dist(&poly, x, y)
            } else {
                let near = line.windows(2).map(|s| seg_d2(x, y, s[0], s[1])).min().unwrap_or(i64::MAX);
                let mut v = isqrt(near) - LINE * 10;
                if let Some(t) = &tri {
                    v = v.min(poly_dist(t, x, y));
                }
                v
            };
            d[(py * n + px) as usize] = v.clamp(-100_000, 100_000) as i32;
        }
    }
    Field { d, n, mid }
}

/// `a` turned `t` thousandths of the way into `b`: the distances mixed,
/// each moved so that its middle goes from `a`'s to `b`'s.
fn mix(a: &Field, b: &Field, t: i32, scale: i32) -> Field {
    let n = a.n;
    let mid = (a.mid.0 + (b.mid.0 - a.mid.0) * t / 1000, a.mid.1 + (b.mid.1 - a.mid.1) * t / 1000);
    // How far each is moved, in pixels.
    let px = |h: i32| (h * scale + if h >= 0 { 50 } else { -50 }) / 100;
    let (ax, ay) = (px(mid.0 - a.mid.0), px(mid.1 - a.mid.1));
    let (bx, by) = (px(mid.0 - b.mid.0), px(mid.1 - b.mid.1));
    let at = |f: &Field, x: i32, y: i32| f.d[(y.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize] as i64;
    let mut d = alloc::vec![0i32; (n * n) as usize];
    for y in 0..n {
        for x in 0..n {
            let va = at(a, x - ax, y - ay);
            let vb = at(b, x - bx, y - by);
            d[(y * n + x) as usize] = ((va * (1000 - t) as i64 + vb * t as i64) / 1000) as i32;
        }
    }
    Field { d, n, mid }
}

/// The picture of a field: white inside, the black edge round it,
/// anti-aliased over a pixel.
fn paint(f: &Field, scale: i32) -> Canvas {
    let c = Canvas::new_at(RS, RS, 0, scale);
    // A pixel in hundredths of a unit.
    let pix = (100 / scale) as i64;
    let cov = |v: i64| (128 - v * 255 / pix).clamp(0, 255) as u32;
    let edge = EDGE * 10;
    let cover: Vec<u32> = f.d.iter().map(|&v| cov(v as i64 - edge)).collect();
    let white: Vec<u32> = f.d.iter().map(|&v| cov(v as i64)).collect();
    compose(c, &cover, &white)
}

/// Eases out: fast at first, slowing to the end. `t` and the result in
/// thousandths.
fn ease(t: i32) -> i32 {
    let u = (1000 - t.clamp(0, 1000)) as i64;
    (1000 - u * u * u / 1_000_000) as i32
}

/// The pointer turning from one shape into another.
struct Morph {
    from: Field,
    to: Field,
    /// When it began (uptime, ms).
    start: u64,
}

impl Cursor {
    pub fn new(w: i32, h: i32, scale: i32) -> Cursor {
        // Movements from now on count: the first one is not taken for where
        // the device starts (a pointer that has not moved yet is at 0, 0).
        let p = input::pointer().unwrap_or_default();
        Cursor { x: w / 2, y: h / 2, buttons: 0, img: arrow(scale), size: (W, H), hot: (HOT, HOT), shape: Shape::Arrow, own: None, pics: Vec::new(), changed: false, morph: None, fields: Vec::new(), drawn: None, raw: Some((p.x, p.y)), abs: None, wheel: Some(p.wheel), hwheel: Some(p.hwheel), scrolled: 0, hscrolled: 0, hidden: false }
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
        self.pics.clear();
        self.fields.clear();
        self.morph = None;
        self.img = self.picture(self.shape, scale);
        self.drawn = None;
    }

    /// The picture for `shape`, at `scale`: one taken from those kept, or
    /// drawn.
    fn picture(&mut self, shape: Shape, scale: i32) -> Canvas {
        self.pics.retain(|(_, c)| c.scale() == scale);
        if let Some(i) = self.pics.iter().position(|(s, _)| *s == shape) {
            return self.pics.swap_remove(i).1;
        }
        match shape {
            Shape::Arrow => arrow(scale),
            Shape::Resize { handle, dir } => resize(handle, dir, scale),
            Shape::Hidden => Canvas::new_at(1, 1, 0, scale),
            Shape::Own(_) => match &self.own {
                Some(p) => p.px.scaled_at(p.size.0, p.size.1, scale),
                None => arrow(scale),
            },
            _ => paint(&self.field(shape, scale), scale),
        }
    }

    /// Changes the pointer to what a program wants over its window.
    pub fn set_look(&mut self, look: Look) {
        match look {
            Look::Shape(s) => self.set_shape(s),
            Look::Picture(p) => {
                let shape = Shape::Own(p.id);
                if shape != self.shape {
                    self.own = Some(p);
                    self.set_shape(shape);
                }
            }
        }
    }

    /// Changes what the pointer looks like; drawn at the next move or
    /// [`take_changed`](Self::take_changed).
    pub fn set_shape(&mut self, shape: Shape) {
        if shape == self.shape || matches!((shape, self.shape), (Shape::Wait(_), Shape::Wait(_))) {
            return;
        }
        let scale = self.img.scale();
        // Nothing turns into a program's picture, or into none.
        let drawn = |s| !matches!(s, Shape::Own(_) | Shape::Hidden);
        if drawn(shape) && drawn(self.shape) {
            self.turn(shape, scale);
        } else {
            self.morph = None;
        }
        let img = self.picture(shape, scale);
        self.wear(shape, img);
        if !matches!(shape, Shape::Own(_)) {
            self.own = None;
        }
        self.changed = true;
    }

    /// Starts to turn into `shape`.
    fn turn(&mut self, shape: Shape, scale: i32) {
        // It turns into the new shape from what it looks like now, even
        // halfway through turning into another.
        let from = match self.morph.take() {
            Some(m) => mix(&m.from, &m.to, Self::progress(m.start), scale),
            None => self.field(self.shape, scale),
        };
        let to = self.field(shape, scale);
        self.morph = Some(Morph { from, to, start: crate::time::uptime_ms() });
    }

    /// `img` is the pointer's picture now, `shape`'s.
    fn wear(&mut self, shape: Shape, img: Canvas) {
        let old = core::mem::replace(&mut self.img, img);
        // The old one is kept for next time.
        if !matches!(self.shape, Shape::Own(_) | Shape::Hidden) {
            self.pics.push((self.shape, old));
        }
        self.shape = shape;
        (self.size, self.hot) = match shape {
            Shape::Arrow => ((W, H), (HOT, HOT)),
            Shape::Hidden => ((0, 0), (0, 0)),
            Shape::Own(_) => self.own.as_ref().map_or(((W, H), (HOT, HOT)), |p| (p.size, p.hot)),
            _ => ((RS, RS), (RS / 2, RS / 2)),
        };
    }

    /// The field of `shape`, kept for next time.
    fn field(&mut self, shape: Shape, scale: i32) -> Field {
        if let Some((_, f)) = self.fields.iter().find(|(s, f)| *s == shape && f.n == RS * scale) {
            return f.clone();
        }
        let f = field(shape, scale);
        self.fields.retain(|(_, g)| g.n == RS * scale);
        self.fields.push((shape, f.clone()));
        f
    }

    /// How far a turn that began at `start` is, eased (thousandths).
    fn progress(start: u64) -> i32 {
        let el = crate::time::uptime_ms().saturating_sub(start);
        ease((el.min(MORPH_MS) * 1000 / MORPH_MS) as i32)
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// Whether the shape changed since last asked, or is still turning:
    /// the pointer is to be drawn again.
    pub fn take_changed(&mut self) -> bool {
        if let Shape::Wait(at) = self.shape {
            let now = (crate::time::uptime_ms() / TURN_MS % TURN as u64) as u8;
            if at != now && self.morph.is_none() {
                let img = self.picture(Shape::Wait(now), self.img.scale());
                self.wear(Shape::Wait(now), img);
                self.changed = true;
            }
        }
        core::mem::take(&mut self.changed) || self.morph.is_some()
    }

    /// Reads the pointing device. Returns whether the position changed.
    pub fn poll(&mut self, w: i32, h: i32) -> bool {
        let Some(p) = input::pointer() else { return false };
        self.buttons = p.buttons;
        // The wheel counts up as it turns towards the user: scrolling down.
        self.scrolled = self.wheel.map_or(0, |w| p.wheel - w);
        self.wheel = Some(p.wheel);
        self.hscrolled = self.hwheel.map_or(0, |w| p.hwheel - w);
        self.hwheel = Some(p.hwheel);
        let (old_x, old_y) = (self.x, self.y);
        if p.absolute {
            // Tablets report screen pixels.
            self.x = super::pixels_to_units(p.x);
            self.y = super::pixels_to_units(p.y);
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
        self.hscrolled = self.hwheel.map_or(0, |w| p.hwheel - w);
        self.hwheel = Some(p.hwheel);
        if p.absolute {
            let now = (super::pixels_to_units(p.x), super::pixels_to_units(p.y));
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
                (super::pixels_to_units(x).clamp(0, w - 1), super::pixels_to_units(y).clamp(0, h - 1))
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
        // Where it was drawn before goes back to the picture first: the
        // pointer is moved over a finished frame, never taken away while
        // the frame is being drawn (a slow frame, as when resizing a big
        // window, made it vanish).
        if let Some(old) = self.drawn.take() {
            d.present(old);
        }
        let k = d.scene.scale();
        if k != self.img.scale() {
            self.img = self.picture(self.shape, k);
            self.morph = None;
        }
        // Halfway through turning: that moment's picture.
        let turning = match &self.morph {
            Some(m) if Self::progress(m.start) < 1000 => Some(paint(&mix(&m.from, &m.to, Self::progress(m.start), k), k)),
            _ => None,
        };
        if turning.is_none() {
            self.morph = None;
        }
        let r = self.rect().intersect(&d.scene.bounds());
        let pic = turning.as_ref().unwrap_or(&self.img);
        let hot = if turning.is_some() { (RS / 2, RS / 2) } else { self.hot };
        if d.zoom != k * 1000 {
            // An in-between size: the arrow shrunk like the scene, over the
            // screen's pixels.
            let s = d.screen_rect(r);
            let z = d.zoom as i64;
            let at = |v: i32| (v as i64 * z / 1000) as i32;
            let (ox, oy) = (at(self.x - hot.0), at(self.y - hot.1));
            let size = |v: i32| ((v as i64 * z + 999) / 1000) as i32;
            let small = pic.scaled_at(size(pic.w).max(1), size(pic.h).max(1), 1);
            let mut line = Vec::with_capacity(s.w as usize);
            for y in s.y..s.bottom() {
                d.shrunk_row(y, s.x, s.right(), &mut line);
                for (i, px) in line.iter_mut().enumerate() {
                    let (sx, sy) = (s.x + i as i32 - ox, y - oy);
                    if sx < 0 || sy < 0 || sx >= small.pixel_width() || sy >= small.pixel_height() {
                        continue;
                    }
                    let p = small.pixel(sx, sy);
                    let a = p >> 24;
                    if a != 0 {
                        *px = blend(*px, p, a);
                    }
                }
                d.write_row(s.x, y, &line);
            }
            crate::dev::display::flush(s.x, s.y, s.w, s.h);
            self.drawn = Some(r);
            return;
        }
        let (ox, oy) = ((self.x - hot.0) * k, (self.y - hot.1) * k);
        for y in r.y * k..r.bottom() * k {
            for x in r.x * k..r.right() * k {
                let p = pic.pixel(x - ox, y - oy);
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
        if self.morph.is_some() {
            return Rect::new(self.x - RS / 2, self.y - RS / 2, RS, RS);
        }
        Rect::new(self.x - self.hot.0, self.y - self.hot.1, self.size.0, self.size.1)
    }
}
