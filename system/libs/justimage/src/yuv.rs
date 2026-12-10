//! Camera pictures: YUY2 (4:2:2, packed) and NV12 (4:2:0, a plane of Y
//! then one of interleaved U and V) into canvases, with the BT.601
//! coefficients webcams use, in integers.

use alloc::vec::Vec;
use justgfx::Canvas;

/// One pixel from Y, U and V (studio range).
fn rgb(y: u8, u: u8, v: u8) -> u32 {
    let c = 298 * (y as i32 - 16);
    let (d, e) = (u as i32 - 128, v as i32 - 128);
    let clamp = |x: i32| ((x + 128) >> 8).clamp(0, 255) as u32;
    0xFF00_0000 | clamp(c + 409 * e) << 16 | clamp(c - 100 * d - 208 * e) << 8 | clamp(c + 516 * d)
}

/// A YUY2 picture of `w` x `h` (Y0 U Y1 V for every two pixels).
pub fn yuy2(data: &[u8], w: usize, h: usize) -> Option<Canvas> {
    if w == 0 || h == 0 || w % 2 != 0 || w * h > crate::MAX_PIXELS || data.len() < w * h * 2 {
        return None;
    }
    let mut px = Vec::with_capacity(w * h);
    for q in data[..w * h * 2].as_chunks::<4>().0 {
        px.push(rgb(q[0], q[1], q[3]));
        px.push(rgb(q[2], q[1], q[3]));
    }
    Some(Canvas::from_pixels(w as i32, h as i32, px))
}

/// An NV12 picture of `w` x `h`.
pub fn nv12(data: &[u8], w: usize, h: usize) -> Option<Canvas> {
    if w == 0 || h == 0 || w % 2 != 0 || h % 2 != 0 || w * h > crate::MAX_PIXELS || data.len() < w * h * 3 / 2 {
        return None;
    }
    let (luma, chroma) = data.split_at(w * h);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &chroma[(y / 2) * w..];
        for x in 0..w {
            px.push(rgb(luma[y * w + x], row[x & !1], row[x | 1]));
        }
    }
    Some(Canvas::from_pixels(w as i32, h as i32, px))
}
