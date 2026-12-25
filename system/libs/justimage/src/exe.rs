//! The icon a Windows program carries in its file: the largest picture of
//! its first icon group, as Windows shows it. The file is read a piece at a
//! time, for programs are often hundreds of megabytes.

use alloc::vec::Vec;
use justgfx::Canvas;

/// The kinds of resources an icon is made of.
const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
/// Bounds on what a file may make us read: sections, entries of a
/// directory, bytes of a picture.
const MAX_SECTIONS: usize = 96;
const MAX_ENTRIES: usize = 4096;
const MAX_PICTURE: usize = 4 << 20;

fn u16_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as u32)
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// The program's resources: where its sections are in the file, and the
/// address of the root directory.
struct Resources<'a> {
    read: &'a dyn Fn(u64, usize) -> Vec<u8>,
    /// Address, size and place in the file of each section.
    sections: Vec<(u32, u32, u32)>,
    root: u32,
}

impl Resources<'_> {
    /// `len` bytes at address `rva` (fewer where its section ends).
    fn at(&self, rva: u32, len: usize) -> Option<Vec<u8>> {
        let &(addr, size, file) = self.sections.iter().find(|s| rva >= s.0 && rva - s.0 < s.1)?;
        let off = rva - addr;
        Some((self.read)(file as u64 + off as u64, len.min((size - off) as usize)))
    }

    /// The entries of the directory at `off` from the root: their number
    /// (the high bit: a name), and where they lead.
    fn entries(&self, off: u32) -> Option<Vec<(u32, u32)>> {
        let at = self.root.checked_add(off)?;
        let head = self.at(at, 16)?;
        let n = (u16_at(&head, 12)? + u16_at(&head, 14)?) as usize;
        let list = self.at(at.checked_add(16)?, n.min(MAX_ENTRIES) * 8)?;
        list.as_chunks::<8>().0.iter().map(|e| Some((u32_at(e, 0)?, u32_at(e, 4)?))).collect()
    }

    /// The directory an entry of `off` leads to: the one with number `id`,
    /// or the first.
    fn inside(&self, off: u32, id: Option<u32>) -> Option<u32> {
        let to = self.entries(off)?.into_iter().find(|e| id.is_none_or(|id| e.0 == id))?.1;
        (to >> 31 == 1).then_some(to & 0x7fff_ffff)
    }

    /// The bytes of a resource, whose languages are at `off`: the first.
    fn data(&self, off: u32) -> Option<Vec<u8>> {
        let to = self.entries(off)?.first()?.1;
        if to >> 31 == 1 {
            return None;
        }
        let entry = self.at(self.root.checked_add(to)?, 16)?;
        let len = u32_at(&entry, 4)? as usize;
        (len <= MAX_PICTURE).then(|| self.at(u32_at(&entry, 0)?, len)).flatten()
    }
}

/// The icon of the Windows program whose bytes `read(offset, length)` gives
/// (fewer at the end of the file). None if it has none, or is no program.
pub fn exe_icon(read: &dyn Fn(u64, usize) -> Vec<u8>) -> Option<Canvas> {
    let dos = read(0, 64);
    if !dos.starts_with(b"MZ") {
        return None;
    }
    let pe = u32_at(&dos, 60)? as u64;
    let head = read(pe, 24);
    if !head.starts_with(b"PE\0\0") {
        return None;
    }
    let (count, optional) = (u16_at(&head, 6)? as usize, u16_at(&head, 20)? as usize);
    let opt = read(pe + 24, optional);
    // The third data directory, further on in a 64-bit program.
    let dirs = match u16_at(&opt, 0)? {
        0x10b => 96,
        0x20b => 112,
        _ => return None,
    };
    let root = u32_at(&opt, dirs + 16)?;
    let table = read(pe + 24 + optional as u64, count.min(MAX_SECTIONS) * 40);
    let sections = table.as_chunks::<40>().0.iter().map(|s| Some((u32_at(s, 12)?, u32_at(s, 16)?, u32_at(s, 20)?))).collect::<Option<_>>()?;
    if root == 0 {
        return None;
    }
    let r = Resources { read, sections, root };

    let group = r.data(r.inside(r.inside(0, Some(RT_GROUP_ICON))?, None)?)?;
    let icons = r.inside(0, Some(RT_ICON))?;
    let mut sizes: Vec<(u32, u32, u32)> = group
        .get(6..)?
        .as_chunks::<14>()
        .0
        .iter()
        .take(u16_at(&group, 4)? as usize)
        // A width of 0 is 256.
        .filter_map(|e| Some(((e[0] as u32).wrapping_sub(1) & 0xff, u16_at(e, 6)?, u16_at(e, 12)?)))
        .collect();
    // The largest first, and of its size the one with the most colours; the
    // next if it does not decode.
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.iter().find_map(|&(_, _, id)| picture(&r.data(r.inside(icons, Some(id))?)?))
}

/// A picture of an icon: a PNG file, or a bitmap without its file header,
/// with a mask of one bit a pixel under it.
fn picture(d: &[u8]) -> Option<Canvas> {
    if let Some(c) = d.starts_with(b"\x89PNG").then(|| crate::size(d)).flatten() {
        return (c.0 <= 1024 && c.1 <= 1024).then(|| crate::decode(d)).flatten();
    }
    let head = u32_at(d, 0)? as usize;
    let (w, h, bits) = (u32_at(d, 4)? as usize, u32_at(d, 8)? as usize / 2, u16_at(d, 14)? as usize);
    // Not compressed, and its rows from the last to the first.
    if head < 40 || w == 0 || h == 0 || w > 1024 || h > 1024 || u32_at(d, 16)? != 0 || !matches!(bits, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    let colours = match (bits, u32_at(d, 32)? as usize) {
        (24 | 32, n) => n.min(256),
        (_, 0) => 1 << bits,
        (_, n) => n.min(1 << bits),
    };
    let palette = d.get(head..head + colours * 4)?;
    let pixels = &d[head + colours * 4..];
    let row = |bits: usize| (w * bits).div_ceil(32) * 4;
    let mask = pixels.get(row(bits) * h..).unwrap_or(&[]);
    let mut c = Canvas::new_layer(w as i32, h as i32);
    for y in 0..h {
        let line = pixels.get(row(bits) * y..)?.get(..row(bits))?;
        let hidden = mask.get(row(1) * y..).and_then(|m| m.get(..row(1)));
        for x in 0..w {
            let colour = match bits {
                32 => u32_at(line, x * 4)?,
                24 => line[x * 3] as u32 | (line[x * 3 + 1] as u32) << 8 | (line[x * 3 + 2] as u32) << 16,
                _ => {
                    let i = (line[x * bits / 8] as usize >> (8 - bits - x * bits % 8)) & ((1 << bits) - 1);
                    u32_at(palette, i * 4).unwrap_or(0) & 0xff_ffff
                }
            };
            let shown = hidden.is_none_or(|m| m[x / 8] >> (7 - x % 8) & 1 == 0);
            c.px[(h - 1 - y) * w + x] = match bits {
                32 => colour,
                _ if shown => colour | 0xff00_0000,
                _ => 0,
            };
        }
    }
    // Old ones of 32 bits left the fourth byte empty: the mask says it all.
    if bits == 32 && c.px.iter().all(|p| p >> 24 == 0) {
        for y in 0..h {
            for x in 0..w {
                let shown = mask.get(row(1) * y + x / 8).is_none_or(|m| m >> (7 - x % 8) & 1 == 0);
                if shown {
                    c.px[(h - 1 - y) * w + x] |= 0xff00_0000;
                }
            }
        }
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// A program with one section, its resources: a group of two icons, of
    /// 2x2 pixels in 32 bits and of 2x2 in 4 bits, and their pictures.
    fn program() -> Vec<u8> {
        let mut f = vec![0u8; 0x200];
        f[..2].copy_from_slice(b"MZ");
        f[60] = 0x40;
        f[0x40..0x44].copy_from_slice(b"PE\0\0");
        f[0x46] = 1;
        f[0x54] = 240;
        f[0x58..0x5a].copy_from_slice(&[0x0b, 0x02]);
        f[0x58 + 112 + 16..][..4].copy_from_slice(&0x1000u32.to_le_bytes());
        let s = 0x58 + 240;
        for (o, v) in [(12, 0x1000u32), (16, 0x400), (20, 0x200)] {
            f[s + o..s + o + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut r = vec![0u8; 0x400];
        let dir = |r: &mut Vec<u8>, at: usize, list: &[(u32, u32)]| {
            r[at + 14] = list.len() as u8;
            for (i, (id, to)) in list.iter().enumerate() {
                r[at + 16 + i * 8..][..4].copy_from_slice(&id.to_le_bytes());
                r[at + 20 + i * 8..][..4].copy_from_slice(&to.to_le_bytes());
            }
        };
        const D: u32 = 1 << 31;
        dir(&mut r, 0, &[(RT_ICON, D | 0x40), (RT_GROUP_ICON, D | 0x60)]);
        dir(&mut r, 0x40, &[(1, D | 0x80), (2, D | 0xa0)]);
        dir(&mut r, 0x60, &[(9, D | 0xc0)]);
        for (at, data, off, len) in [(0x80, 0xe0u32, 0x200u32, 64u32), (0xa0, 0xf0, 0x280, 120), (0xc0, 0x100, 0x180, 34)] {
            dir(&mut r, at, &[(1033, data)]);
            r[data as usize..][..4].copy_from_slice(&(0x1000 + off).to_le_bytes());
            r[data as usize + 4..][..4].copy_from_slice(&len.to_le_bytes());
        }
        r[0x180..0x180 + 34].copy_from_slice(&[
            0, 0, 1, 0, 2, 0, // two pictures
            2, 2, 0, 0, 1, 0, 32, 0, 64, 0, 0, 0, 1, 0, //
            2, 2, 16, 0, 1, 0, 4, 0, 120, 0, 0, 0, 2, 0,
        ]);
        for (at, bits) in [(0x200, 32u8), (0x280, 4)] {
            r[at] = 40;
            (r[at + 4], r[at + 8], r[at + 12], r[at + 14]) = (2, 4, 1, bits);
        }
        // The last row first: blue and green; red half seen through, none.
        r[0x228..0x238].copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 0, 0, 0, 0]);
        // Colour 1 is red; the first row has it, but its second pixel is hidden.
        r[0x280 + 40 + 6] = 255;
        r[0x280 + 40 + 64 + 4] = 0x11;
        r[0x280 + 40 + 64 + 8 + 4] = 0x40;
        f.extend(r);
        f
    }

    fn read(f: &[u8]) -> impl Fn(u64, usize) -> Vec<u8> + '_ {
        |at, len| f.iter().skip(at as usize).take(len).copied().collect()
    }

    #[test]
    fn the_icon_with_the_most_colours() {
        let f = program();
        let c = exe_icon(&read(&f)).expect("an icon");
        assert_eq!((c.w, c.h), (2, 2));
        assert_eq!(c.px, [0x80ff_0000, 0, 0xff00_00ff, 0xff00_ff00]);
    }

    #[test]
    fn one_with_a_palette_and_a_mask() {
        let mut f = program();
        // The first picture is broken: the second is taken.
        f[0x200 + 0x200] = 0;
        let c = exe_icon(&read(&f)).expect("an icon");
        assert_eq!(c.px, [0xffff_0000, 0, 0xff00_0000, 0xff00_0000]);
    }

    #[test]
    fn broken_programs() {
        let f = program();
        for n in 0..f.len() {
            let _ = exe_icon(&read(&f[..n]));
            // Any byte changed: nothing to see, but no panic.
            let mut g = f.clone();
            g[n] ^= 0xff;
            let _ = exe_icon(&read(&g));
        }
    }
}
