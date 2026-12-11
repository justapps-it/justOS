//! Writing archives: DEFLATE (RFC 1951) with fixed Huffman codes and an
//! LZ77 search over a hash chain, and zip files made of it.
//!
//! The fixed codes cost a little against dynamic ones but need no tables
//! in the stream: text and source code still shrink to about a third.
//! A file that does not shrink is stored as it is.

use alloc::vec::Vec;

use crate::crc32;

/// The window LZ77 looks back into, and the lengths it can copy.
const WINDOW: usize = 32 * 1024;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
/// How many earlier places with the same three bytes are tried.
const CHAIN: usize = 64;
const HASH_BITS: u32 = 15;

struct BitOut {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitOut {
    fn new() -> Self {
        Self { out: Vec::new(), acc: 0, n: 0 }
    }

    /// `n` bits of `v`, low bit first (as DEFLATE packs its fields).
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// A Huffman code, which DEFLATE writes high bit first.
    fn code(&mut self, code: u32, len: u32) {
        let mut r = 0;
        for i in 0..len {
            r |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.bits(r, len);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

/// The fixed literal/length code of symbol `s` (RFC 1951 3.2.6).
fn fixed_lit(s: u32) -> (u32, u32) {
    match s {
        0..=143 => (0x30 + s, 8),
        144..=255 => (0x190 + s - 144, 9),
        256..=279 => (s - 256, 7),
        _ => (0xC0 + s - 280, 8),
    }
}

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] =
    [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn put_match(w: &mut BitOut, len: usize, dist: usize) {
    let li = LEN_BASE.iter().rposition(|&b| b as usize <= len).unwrap_or(0);
    let (c, n) = fixed_lit(257 + li as u32);
    w.code(c, n);
    w.bits((len - LEN_BASE[li] as usize) as u32, LEN_EXTRA[li] as u32);
    let di = DIST_BASE.iter().rposition(|&b| b as usize <= dist).unwrap_or(0);
    w.code(di as u32, 5);
    w.bits((dist - DIST_BASE[di] as usize) as u32, DIST_EXTRA[di] as u32);
}

fn hash(d: &[u8], i: usize) -> usize {
    let v = (d[i] as u32) << 16 | (d[i + 1] as u32) << 8 | d[i + 2] as u32;
    (v.wrapping_mul(0x9E37_79B1) >> (32 - HASH_BITS)) as usize
}

/// `data` as one raw DEFLATE stream (no zlib or gzip wrapper).
pub fn deflate_raw(data: &[u8]) -> Vec<u8> {
    let mut w = BitOut::new();
    // One final block with the fixed codes.
    w.bits(1, 1);
    w.bits(1, 2);
    let mut head = alloc::vec![usize::MAX; 1 << HASH_BITS];
    let mut prev = alloc::vec![usize::MAX; WINDOW];
    let insert = |head: &mut [usize], prev: &mut [usize], i: usize| {
        if i + MIN_MATCH <= data.len() {
            let h = hash(data, i);
            prev[i % WINDOW] = head[h];
            head[h] = i;
        }
    };
    let mut i = 0;
    while i < data.len() {
        let mut best = (0, 0);
        if i + MIN_MATCH <= data.len() {
            let mut cand = head[hash(data, i)];
            let limit = (data.len() - i).min(MAX_MATCH);
            let mut tries = 0;
            while cand != usize::MAX && i - cand <= WINDOW && tries < CHAIN {
                let n = data[cand..].iter().zip(&data[i..i + limit]).take_while(|(a, b)| a == b).count();
                if n > best.0 {
                    best = (n, i - cand);
                    if n == limit {
                        break;
                    }
                }
                let next = prev[cand % WINDOW];
                if next == usize::MAX || next >= cand {
                    break;
                }
                cand = next;
                tries += 1;
            }
        }
        if best.0 >= MIN_MATCH {
            put_match(&mut w, best.0, best.1);
            for j in i..i + best.0 {
                insert(&mut head, &mut prev, j);
            }
            i += best.0;
        } else {
            let (c, n) = fixed_lit(data[i] as u32);
            w.code(c, n);
            insert(&mut head, &mut prev, i);
            i += 1;
        }
    }
    let (c, n) = fixed_lit(256);
    w.code(c, n);
    w.finish()
}

/// A file to put in a zip archive: its name inside it (folders with '/'),
/// its bytes, its Unix permission bits (0 for the default).
pub struct NewEntry<'a> {
    pub name: &'a str,
    pub data: &'a [u8],
    pub mode: u32,
}

/// A zip archive of `entries`: each deflated, or stored where that does
/// not make it smaller. Names ending in '/' are folders.
pub fn zip(entries: &[NewEntry<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for e in entries {
        let dir = e.name.ends_with('/');
        let crc = if dir { 0 } else { crc32(e.data) };
        let packed = if dir || e.data.is_empty() { Vec::new() } else { deflate_raw(e.data) };
        let (method, body): (u16, &[u8]) = if !dir && !e.data.is_empty() && packed.len() < e.data.len() { (8, &packed) } else { (0, if dir { &[] } else { e.data }) };
        let size = if dir { 0 } else { e.data.len() as u32 };
        let offset = out.len() as u32;
        // UTF-8 names (bit 11), a DOS time of 1 January 1980.
        let (flags, time, date) = (0x0800u16, 0u16, 0x0021u16);
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20);
        le16(&mut out, flags);
        le16(&mut out, method);
        le16(&mut out, time);
        le16(&mut out, date);
        le32(&mut out, crc);
        le32(&mut out, body.len() as u32);
        le32(&mut out, size);
        le16(&mut out, e.name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(e.name.as_bytes());
        out.extend_from_slice(body);
        let mode = if e.mode != 0 {
            e.mode
        } else if dir {
            0o755
        } else {
            0o644
        };
        let kind = if dir { 0o040000 } else { 0o100000 };
        le32(&mut central, 0x0201_4b50);
        // Made by Unix (3), zip 2.0.
        le16(&mut central, 0x0314);
        le16(&mut central, 20);
        le16(&mut central, flags);
        le16(&mut central, method);
        le16(&mut central, time);
        le16(&mut central, date);
        le32(&mut central, crc);
        le32(&mut central, body.len() as u32);
        le32(&mut central, size);
        le16(&mut central, e.name.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, (kind | mode) << 16 | if dir { 0x10 } else { 0 });
        le32(&mut central, offset);
        central.extend_from_slice(e.name.as_bytes());
    }
    let cd_at = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, entries.len() as u16);
    le16(&mut out, entries.len() as u16);
    le32(&mut out, cd_len);
    le32(&mut out, cd_at);
    le16(&mut out, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inflate_raw, unzip};
    use alloc::vec;

    fn round(data: &[u8]) {
        let packed = deflate_raw(data);
        let (back, used) = inflate_raw(&packed).expect("inflates");
        assert_eq!(back, data);
        assert_eq!(used, packed.len());
    }

    #[test]
    fn deflate_round_trips() {
        round(b"");
        round(b"a");
        round(b"abcabcabcabcabcabcabcabcabcabc");
        let text = b"Il gatto dorme sul divano. Il gatto dorme sul tappeto. ".repeat(200);
        round(&text);
        assert!(deflate_raw(&text).len() < text.len() / 10);
        let mut noise = vec![0u8; 70_000];
        let mut x = 12345u32;
        for b in noise.iter_mut() {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *b = (x >> 16) as u8;
        }
        round(&noise);
        // Long runs: lengths up to 258, distance 1.
        round(&vec![7u8; 100_000]);
    }

    #[test]
    fn zip_reads_back() {
        let text = b"riga di testo\n".repeat(100);
        let bin = [0u8, 1, 2, 3, 250, 251];
        let z = zip(&[
            NewEntry { name: "cartella/", data: &[], mode: 0 },
            NewEntry { name: "cartella/nota.txt", data: &text, mode: 0 },
            NewEntry { name: "dati.bin", data: &bin, mode: 0o600 },
        ]);
        let e = unzip(&z).expect("unzips");
        assert_eq!(e.len(), 3);
        assert!(e[0].dir && e[0].name == "cartella/");
        assert_eq!(e[1].name, "cartella/nota.txt");
        assert_eq!(e[1].data, text);
        assert_eq!(e[2].data, bin);
        assert_eq!(e[2].mode, 0o600);
        assert!(z.len() < text.len());
    }
}
