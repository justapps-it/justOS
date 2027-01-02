//! Pictures: PNG, JPEG (baseline and progressive), GIF, WebP and SVG into
//! canvases.
//! The desktop draws the icons of Linux programs (PNG files named by their
//! .desktop files) with them. Cameras send YUV pictures ([`yuv`]) and
//! Motion JPEG (JPEG frames without Huffman tables, which [`decode`] fills
//! in).

#![no_std]

extern crate alloc;

mod bmp;
mod gif;
mod ico;
mod jpeg;
mod jpeg_enc;
mod png;
pub mod svg;
mod webp;
pub mod yuv;

pub use jpeg_enc::encode as encode_jpeg;
pub use png::encode as encode_png;

use justgfx::Canvas;

pub mod edit;

/// The largest picture we decode, in pixels (larger ones would take too
/// much memory for what a window shows).
pub const MAX_PIXELS: usize = 24 << 20;

/// Decodes a picture by its signature.
pub fn decode(data: &[u8]) -> Option<Canvas> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        png::decode(data)
    } else if data.starts_with(&[0xFF, 0xD8]) {
        jpeg::decode(data)
    } else if data.starts_with(b"GIF8") {
        gif::decode(data)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        webp::decode(data)
    } else if data.starts_with(b"BM") {
        bmp::decode(data)
    } else if ico::sniff(data) {
        ico::decode(data)
    } else if svg::sniff(data) {
        svg::decode(data)
    } else {
        None
    }
}

/// The size of a picture without decoding it, when its header says.
pub fn size(data: &[u8]) -> Option<(u32, u32)> {
    if data.starts_with(b"\x89PNG") && data.len() >= 24 {
        let be = |o: usize| u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
        return Some((be(16), be(20)));
    }
    if data.starts_with(b"GIF8") && data.len() >= 10 {
        return Some((u16::from_le_bytes([data[6], data[7]]) as u32, u16::from_le_bytes([data[8], data[9]]) as u32));
    }
    if data.starts_with(&[0xFF, 0xD8]) {
        return jpeg::size(data);
    }
    if data.starts_with(b"BM") {
        return bmp::size(data);
    }
    if ico::sniff(data) {
        return ico::size(data);
    }
    None
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::vec::Vec;

    /// A picture with flat areas, edges and a gradient survives encoding:
    /// the decoder reads it back at its size, close to the original.
    #[test]
    fn jpeg_round_trip() {
        let (w, h) = (37usize, 21usize);
        let mut px = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let p = if x < 12 {
                    0x00FF_5A1F
                } else if y < 8 {
                    0x0010_1010
                } else {
                    ((x * 6) as u32) << 16 | ((y * 12) as u32) << 8 | 0x80
                };
                px.push(p);
            }
        }
        let file = encode_jpeg(&px, w, h, w, 85);
        assert_eq!(&file[..2], &[0xFF, 0xD8]);
        assert_eq!(size(&file), Some((w as u32, h as u32)));
        let c = decode(&file).expect("decodes");
        assert_eq!((c.w as usize, c.h as usize), (w, h));
        let mut worst = 0i32;
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                if x == 11 || x == 12 || y == 7 || y == 8 {
                    continue; // the edges ring a little
                }
                let (a, b) = (px[y * w + x], c.px[y * c.w as usize + x]);
                for s in [16, 8, 0] {
                    let d = ((a >> s) & 0xFF) as i32 - ((b >> s) & 0xFF) as i32;
                    worst = worst.max(d.abs());
                }
            }
        }
        assert!(worst < 40, "worst channel error {worst}");
    }

    /// Motion JPEG: a frame without its Huffman tables (DHT) decodes with
    /// the standard ones, as webcams expect.
    #[test]
    fn mjpeg_without_tables() {
        let (w, h) = (24usize, 16usize);
        let px: Vec<u32> = (0..w * h).map(|i| ((i * 7) as u32 & 0xFF) << 16 | ((i * 3) as u32 & 0xFF) << 8 | 0x40).collect();
        let file = encode_jpeg(&px, w, h, w, 80);
        // Takes every DHT segment out.
        let mut stripped = Vec::from(&file[..2]);
        let mut i = 2;
        while i + 4 <= file.len() && file[i] == 0xFF && file[i + 1] != 0xDA {
            let len = u16::from_be_bytes([file[i + 2], file[i + 3]]) as usize;
            if file[i + 1] != 0xC4 {
                stripped.extend_from_slice(&file[i..i + 2 + len]);
            }
            i += 2 + len;
        }
        stripped.extend_from_slice(&file[i..]);
        assert!(stripped.len() < file.len());
        let a = decode(&file).expect("with tables");
        let b = decode(&stripped).expect("without tables");
        assert_eq!(a.px, b.px);
    }

    #[test]
    fn yuv_pictures() {
        // White, black; then red-ish and blue-ish pairs.
        let yuy2 = [235, 128, 16, 128, 81, 90, 81, 240];
        let c = yuv::yuy2(&yuy2, 4, 1).expect("yuy2");
        assert_eq!(c.px[0], 0xFFFF_FFFF);
        assert_eq!(c.px[1], 0xFF00_0000);
        let r = c.px[2];
        assert!((r >> 16) & 0xFF > 240 && (r >> 8) & 0xFF < 20 && r & 0xFF < 20, "{r:08X}");
        assert_eq!(c.px[2], c.px[3]);
        assert!(yuv::yuy2(&yuy2, 4, 2).is_none(), "too short");
        // NV12 of 2x2: all grey.
        let nv12 = [126, 126, 126, 126, 128, 128];
        let c = yuv::nv12(&nv12, 2, 2).expect("nv12");
        assert!(c.px.iter().all(|&p| p == c.px[0] && (p >> 8) & 0xFF == p & 0xFF));
    }

    fn png(ihdr: &[u8], more: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, body) in core::iter::once(&(b"IHDR", ihdr)).chain(more) {
            out.extend((body.len() as u32).to_be_bytes());
            out.extend(*kind);
            out.extend(*body);
            out.extend([0; 4]);
        }
        out
    }

    #[test]
    fn damaged_pngs_are_refused() {
        // A header cut short, a palette that is not whole, a depth that
        // does not exist.
        assert!(decode(&png(&[0, 0, 0, 1], &[])).is_none());
        let line = justzip::deflate_zlib(&[0, 0]);
        assert!(decode(&png(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0], &[(b"PLTE", &[1, 2, 3, 4]), (b"IDAT", &line)])).is_some());
        assert!(decode(&png(&[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0], &[(b"IDAT", &line)])).is_none());
        // A pixel that unpacks to megabytes.
        let bomb = justzip::deflate_zlib(&alloc::vec![0; 4 << 20]);
        assert!(decode(&png(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0], &[(b"IDAT", &bomb)])).is_none());
    }

    #[test]
    fn damaged_jpegs_do_not_stop_the_system() {
        let good = encode_jpeg(&[0xFF80_4020; 64], 8, 8, 8, 80);
        assert!(decode(&good).is_some());
        for cut in 0..good.len() {
            let _ = decode(&good[..cut]);
        }
        // Every byte of it, damaged.
        for i in 2..good.len() {
            for v in [0, 1, 0x7F, 0xFF, good[i] ^ 0x11] {
                let mut d = good.clone();
                d[i] = v;
                let _ = decode(&d);
            }
        }
        // Segments with nothing in them.
        for m in [0xC0, 0xDA, 0xDD, 0xDB, 0xC4] {
            let _ = decode(&[0xFF, 0xD8, 0xFF, m, 0, 2, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn a_gif_code_from_the_future_ends_the_picture() {
        // 8 x 8, codes of 3 bits: clear, 0, then 7 when the next is 6, and
        // on until 7 is made from itself.
        let mut d = b"GIF89a\x40\0\x40\0\x80\0\0\0\0\0\xFF\xFF\xFF\x2C\0\0\0\0\x40\0\x40\0\0\x02".to_vec();
        let codes = [4u32, 0, 7, 0, 7, 7, 7, 7];
        let bits = codes.iter().enumerate().fold(0u32, |a, (i, c)| a | c << (3 * i));
        d.push(64);
        d.extend(&bits.to_le_bytes()[..3]);
        d.extend([0xFF; 61]);
        d.extend([0, 0x3B]);
        assert!(decode(&d).is_some());
        // A frame of 65535 x 65535 in a picture of 64 x 64.
        d[24..28].fill(0xFF);
        assert!(decode(&d).is_none());
    }
}
