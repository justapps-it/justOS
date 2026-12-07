//! Lucide's icons, the icons of just UI, from the symbols atlas
//! (`sys:/system/gui/symbols.bin`, made by `tools/assets/gen_symbols.py`):
//! the same glyphs at 20 and 40 pixels, in the format of the font atlas,
//! gzipped. An icon is drawn at any size: the face nearest above the size
//! asked is shrunk by area averaging (or grown smoothly past 40 pixels), so
//! it stays sharp on screens with two pixels per unit.
//!
//! Icons are named as in Lucide (`house`, `folder-open`, `settings`); the
//! table of names comes from justScript (`arcc-core/src/ui/icons.rs`), so a
//! program's `icon: "house"` and the system's own icons are the same glyph.

use alloc::vec;
use alloc::vec::Vec;
use justgfx::Canvas;

#[path = "../../arcc-core/src/ui/icons.rs"]
mod table;

/// The atlas' code point of a Lucide icon name (aliases of renamed icons
/// included).
pub fn icon(name: &str) -> Option<char> {
    let t = table::ICONS;
    t.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| t[i].1)
}

#[derive(Clone, Copy)]
struct Glyph {
    code: u32,
    w: i32,
    h: i32,
    /// Left edge from the pen and top edge from the baseline (negative up).
    x: i32,
    y: i32,
    data: usize,
}

struct Face {
    size: i32,
    glyphs: Vec<Glyph>,
}

/// A parsed symbols atlas.
pub struct Symbols {
    bytes: Vec<u8>,
    faces: Vec<Face>,
    data: usize,
}

impl Symbols {
    /// Reads the gzipped atlas; `None` if it is not one.
    pub fn parse(gz: &[u8]) -> Option<Symbols> {
        let bytes = if gz.starts_with(&[0x1F, 0x8B]) { justzip::gunzip(gz)? } else { gz.to_vec() };
        Self::parse_raw(bytes)
    }

    fn parse_raw(bytes: Vec<u8>) -> Option<Symbols> {
        let u16_at = |o: usize| bytes.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if bytes.get(..4)? != b"JFNT" {
            return None;
        }
        let count = u16_at(6)? as usize;
        let mut at = 8;
        let mut faces = Vec::with_capacity(count);
        for _ in 0..count {
            let size = u16_at(at)? as i32;
            let n = u16_at(at + 6)? as usize;
            at += 8;
            let mut glyphs = Vec::with_capacity(n);
            for _ in 0..n {
                let b = bytes.get(at..at + 14)?;
                glyphs.push(Glyph {
                    code: u32_at(at)?,
                    w: b[4] as i32,
                    h: b[5] as i32,
                    x: b[6] as i8 as i32,
                    y: b[7] as i8 as i32 - b[9] as i32,
                    data: u32_at(at + 10)? as usize,
                });
                at += 14;
            }
            glyphs.sort_by_key(|g| g.code);
            faces.push(Face { size, glyphs });
        }
        if faces.is_empty() {
            return None;
        }
        faces.sort_by_key(|f| f.size);
        Some(Symbols { bytes, faces, data: at })
    }

    /// Is there a glyph for `c`?
    pub fn has(&self, c: char) -> bool {
        self.faces[0].glyphs.binary_search_by_key(&(c as u32), |g| g.code).is_ok()
    }

    /// The coverage of icon `c` in a square of `px` pixels, one byte per
    /// pixel; `None` without such an icon.
    pub fn mask(&self, c: char, px: i32) -> Option<Vec<u8>> {
        if px <= 0 {
            return None;
        }
        // The smallest face at least as large, else the largest.
        let face = self.faces.iter().find(|f| f.size >= px).unwrap_or(&self.faces[self.faces.len() - 1]);
        let i = face.glyphs.binary_search_by_key(&(c as u32), |g| g.code).ok()?;
        let g = face.glyphs[i];
        let s = face.size;
        let start = self.data + g.data;
        let src = self.bytes.get(start..start + (g.w * g.h) as usize)?;
        // The glyph in its em square (s × s): the baseline is its bottom.
        let (gx, gy) = (g.x, s + g.y);
        let at = |x: i32, y: i32| -> u32 {
            let (u, v) = (x - gx, y - gy);
            if u < 0 || v < 0 || u >= g.w || v >= g.h {
                0
            } else {
                src[(v * g.w + u) as usize] as u32
            }
        };
        let n = px as usize;
        let mut out = vec![0u8; n * n];
        if px == s {
            for y in 0..px {
                for x in 0..px {
                    out[(y * px + x) as usize] = at(x, y) as u8;
                }
            }
        } else if px < s {
            // Area averaging, in 1/256 of a source pixel.
            for ty in 0..px {
                let (y0, y1) = (ty * s * 256 / px, (ty + 1) * s * 256 / px);
                if y1 <= gy * 256 || y0 >= (gy + g.h) * 256 {
                    continue;
                }
                for tx in 0..px {
                    let (x0, x1) = (tx * s * 256 / px, (tx + 1) * s * 256 / px);
                    if x1 <= gx * 256 || x0 >= (gx + g.w) * 256 {
                        continue;
                    }
                    let mut sum = 0u32;
                    let mut sy = y0 >> 8;
                    while sy * 256 < y1 {
                        let wy = ((sy + 1) * 256).min(y1) - (sy * 256).max(y0);
                        let mut sx = x0 >> 8;
                        while sx * 256 < x1 {
                            let wx = ((sx + 1) * 256).min(x1) - (sx * 256).max(x0);
                            sum += at(sx, sy) * (wx * wy) as u32;
                            sx += 1;
                        }
                        sy += 1;
                    }
                    let area = ((x1 - x0) * (y1 - y0)) as u32;
                    out[(ty * px + tx) as usize] = (sum / area.max(1)).min(255) as u8;
                }
            }
        } else {
            // Bilinear, from pixel centres.
            for ty in 0..px {
                let fy = ((ty * 2 + 1) * s * 128 / px - 128).max(0);
                let (y0, wy) = (fy >> 8, (fy & 255) as u32);
                for tx in 0..px {
                    let fx = ((tx * 2 + 1) * s * 128 / px - 128).max(0);
                    let (x0, wx) = (fx >> 8, (fx & 255) as u32);
                    let top = at(x0, y0) * (256 - wx) + at(x0 + 1, y0) * wx;
                    let bottom = at(x0, y0 + 1) * (256 - wx) + at(x0 + 1, y0 + 1) * wx;
                    out[(ty * px + tx) as usize] = ((top * (256 - wy) + bottom * wy) >> 16).min(255) as u8;
                }
            }
        }
        Some(out)
    }

    /// Draws icon `c`, `size` units square, its top-left corner at (`x`,
    /// `y`) units, in `color`.
    pub fn draw(&self, canvas: &mut Canvas, c: char, size: i32, x: i32, y: i32, color: u32) {
        let k = canvas.scale();
        let px = size * k;
        if let Some(mask) = self.mask(c, px) {
            canvas.draw_mask_px(&mask, px, px, x * k, y * k, color);
        }
    }

    /// [`draw`](Self::draw) by name.
    pub fn draw_named(&self, canvas: &mut Canvas, name: &str, size: i32, x: i32, y: i32, color: u32) {
        if let Some(c) = icon(name) {
            self.draw(canvas, c, size, x, y, color);
        }
    }
}
