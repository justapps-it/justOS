//! Folder entries: reading them into names, making them for new names.
//!
//! FAT keeps an 8.3 short name in every entry and a long name, if any, in
//! entries of 13 UTF-16 units each before it; exFAT keeps a set of entries
//! (file, stream, names of 15 units each) with a checksum.

use crate::{le16, le32, le64, put16, put32, put64, Found, Info, ATTR_DIR, ATTR_LABEL, ATTR_LFN, ENTRY};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use justfs::{civil_from_time, time_from_civil, Error, NodeId, Result};

/// Code page 437 (the short names of old FAT disks) from 0x80 on.
const CP437_HIGH: &str =
    "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

pub fn cp437(b: u8) -> char {
    if b < 0x80 {
        b as char
    } else {
        CP437_HIGH.chars().nth(b as usize - 0x80).unwrap_or('?')
    }
}

/// Characters a FAT or exFAT name cannot have.
fn forbidden(c: char) -> bool {
    c.is_control() || matches!(c, '"' | '*' | '/' | ':' | '<' | '>' | '?' | '\\' | '|')
}

/// Whether Windows can have `name` as a file name on FAT or exFAT.
pub fn valid_fat_name(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.chars().any(forbidden) || name.ends_with(' ') || name.ends_with('.') {
        return Err(Error::InvalidName);
    }
    if name.encode_utf16().count() > 255 {
        return Err(Error::NameTooLong);
    }
    Ok(())
}

/// Names compared as Windows does: without regard to case (through the
/// volume's upcase table on exFAT).
pub fn same_name(a: &str, b: &str, upcase: &[u16]) -> bool {
    if a.len() == b.len() && a.eq_ignore_ascii_case(b) {
        return true;
    }
    if upcase.is_empty() {
        return a.chars().flat_map(char::to_uppercase).eq(b.chars().flat_map(char::to_uppercase));
    }
    let up = |u: u16| upcase.get(u as usize).copied().unwrap_or(u);
    a.encode_utf16().map(up).eq(b.encode_utf16().map(up))
}

/// exFAT's upcase table as stored (runs of unchanged characters are a
/// 0xFFFF and their count) to one entry per UTF-16 unit.
pub fn expand_upcase(raw: &[u8]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::with_capacity(65536);
    let mut i = 0;
    while i + 1 < raw.len() && out.len() < 65536 {
        let v = le16(raw, i);
        i += 2;
        if v == 0xFFFF && i + 1 < raw.len() {
            let n = le16(raw, i) as usize;
            i += 2;
            for _ in 0..n {
                if out.len() >= 65536 {
                    break;
                }
                out.push(out.len() as u16);
            }
        } else {
            out.push(v);
        }
    }
    while out.len() < 65536 {
        out.push(out.len() as u16);
    }
    out
}

// ----------------------------------------------------------------------------
// Times

/// FAT date and time (local time, taken as UTC) to justOS time.
fn from_fat(date: u16, time: u16) -> u64 {
    if date == 0 {
        return 0;
    }
    let y = 1980 + (date >> 9) as i64;
    let mo = ((date >> 5) & 15).clamp(1, 12) as u32;
    let d = (date & 31).max(1) as u32;
    time_from_civil(y, mo, d, (time >> 11) as u32 % 24, ((time >> 5) & 63) as u32 % 60, ((time & 31) * 2) as u32 % 60)
}

/// justOS time to FAT (date, time); before 1980 is 1980.
fn to_fat(t: u64) -> (u16, u16) {
    let (y, mo, d, h, mi, s) = civil_from_time(t);
    if y < 1980 {
        return (0x21, 0);
    }
    let y = (y - 1980).min(127) as u16;
    ((y << 9) | ((mo as u16) << 5) | d as u16, ((h as u16) << 11) | ((mi as u16) << 5) | (s as u16 / 2))
}

/// An exFAT time stamp with its UTC offset byte to justOS time.
fn from_exfat(ts: u32, offset: u8) -> u64 {
    let t = from_fat((ts >> 16) as u16, ts as u16) as i64;
    if offset & 0x80 == 0 {
        return t as u64;
    }
    // Seven bits, signed, of 15 minutes.
    let q = ((offset << 1) as i8 >> 1) as i64;
    (t - q * 15 * 60).max(0) as u64
}

fn to_exfat(t: u64) -> u32 {
    let (d, tm) = to_fat(t);
    ((d as u32) << 16) | tm as u32
}

// ----------------------------------------------------------------------------
// FAT

fn short_checksum(name: &[u8; 11]) -> u8 {
    name.iter().fold(0u8, |sum, &b| ((sum & 1) << 7).wrapping_add(sum >> 1).wrapping_add(b))
}

/// The 8.3 name as text, lowered where the flags of byte 12 say.
fn short_text(e: &[u8]) -> String {
    let lower_base = e[12] & 0x08 != 0;
    let lower_ext = e[12] & 0x10 != 0;
    let mut raw = [0u8; 11];
    raw.copy_from_slice(&e[..11]);
    if raw[0] == 0x05 {
        raw[0] = 0xE5;
    }
    let piece = |b: &[u8], lower: bool| -> String {
        let s: String = b.iter().map(|&c| cp437(c)).collect();
        let s = String::from(s.trim_end_matches(' '));
        if lower {
            s.to_lowercase()
        } else {
            s
        }
    };
    let base = piece(&raw[..8], lower_base);
    let ext = piece(&raw[8..], lower_ext);
    if ext.is_empty() {
        base
    } else {
        alloc::format!("{base}.{ext}")
    }
}

pub fn parse_fat(data: &[u8], dir: NodeId) -> Vec<Found> {
    let mut out = Vec::new();
    // The long name being gathered: its pieces, first entry, checksum.
    let mut long: Vec<(u8, [u16; 13])> = Vec::new();
    let mut long_at = 0;
    let mut long_sum = 0;
    for (i, e) in data.chunks_exact(ENTRY).enumerate() {
        if e[0] == 0 {
            break;
        }
        if e[0] == 0xE5 {
            long.clear();
            continue;
        }
        if e[11] & 0x3F == ATTR_LFN {
            if e[0] & 0x40 != 0 {
                long.clear();
                long_at = i;
                long_sum = e[13];
            } else if long.is_empty() || e[13] != long_sum {
                long.clear();
                continue;
            }
            let mut units = [0u16; 13];
            for (k, &off) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() {
                units[k] = le16(e, off);
            }
            long.push((e[0] & 0x1F, units));
            continue;
        }
        if e[11] & ATTR_LABEL != 0 {
            long.clear();
            continue;
        }
        let mut short = [0u8; 11];
        short.copy_from_slice(&e[..11]);
        if &short == b".          " || &short == b"..         " {
            long.clear();
            continue;
        }
        // The long name counts if its pieces go n, n-1 ... 1 and belong here.
        let complete = !long.is_empty()
            && long_sum == short_checksum(&short)
            && long.iter().enumerate().all(|(k, (seq, _))| *seq as usize == long.len() - k);
        let (name, at, slots) = if complete {
            let mut units = Vec::new();
            for (_, piece) in long.iter().rev() {
                units.extend_from_slice(piece);
            }
            let end = units.iter().position(|&u| u == 0 || u == 0xFFFF).unwrap_or(units.len());
            (String::from_utf16_lossy(&units[..end]), long_at, long.len() + 1)
        } else {
            (short_text(e), i, 1)
        };
        long.clear();
        let attr = e[11];
        let first = ((le16(e, 20) as u32) << 16) | le16(e, 26) as u32;
        let size = if attr & ATTR_DIR != 0 { 0 } else { le32(e, 28) as u64 };
        out.push(Found {
            name,
            short,
            info: Info {
                parent: dir,
                at: (at * ENTRY) as u64,
                slots: slots as u32,
                first,
                contiguous: false,
                size,
                valid: size,
                attr,
                created: from_fat(le16(e, 16), le16(e, 14)),
                modified: from_fat(le16(e, 24), le16(e, 22)),
            },
        });
    }
    out
}

/// Characters a short name can have as they are.
fn short_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "$%'-_@~`!(){}^#&".contains(c)
}

/// The 8.3 name of `name` if it is one (no long name needed): the 11
/// bytes and the lowercase flags.
fn exact_short(name: &str) -> Option<([u8; 11], u8)> {
    let (base, ext) = match name.rsplit_once('.') {
        Some((b, e)) => (b, e),
        None => (name, ""),
    };
    if base.is_empty() || base.len() > 8 || ext.len() > 3 || !base.chars().all(short_char) || !ext.chars().all(short_char) {
        return None;
    }
    let case = |s: &str| -> Option<bool> {
        let upper = s.chars().any(|c| c.is_ascii_uppercase());
        let lower = s.chars().any(|c| c.is_ascii_lowercase());
        match (upper, lower) {
            (true, true) => None,
            (_, l) => Some(l),
        }
    };
    let lb = case(base)?;
    let le = case(ext)?;
    let mut out = [b' '; 11];
    for (i, c) in base.bytes().enumerate() {
        out[i] = c.to_ascii_uppercase();
    }
    for (i, c) in ext.bytes().enumerate() {
        out[8 + i] = c.to_ascii_uppercase();
    }
    if out[0] == 0xE5 {
        out[0] = 0x05;
    }
    Some((out, if lb { 0x08 } else { 0 } | if le { 0x10 } else { 0 }))
}

/// A short name for a long one, as Windows makes them ("LONGNA~1.TXT"),
/// not among `taken`.
pub fn short_name_for(name: &str, taken: &[[u8; 11]]) -> [u8; 11] {
    let clean = |s: &str| -> Vec<u8> {
        s.chars()
            .filter(|&c| c != ' ' && c != '.')
            .map(|c| {
                let u = c.to_ascii_uppercase();
                if short_char(u) {
                    u as u8
                } else {
                    b'_'
                }
            })
            .collect()
    };
    let trimmed = name.trim_start_matches('.');
    let (base, ext) = match trimmed.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (clean(b), clean(e)),
        _ => (clean(trimmed), Vec::new()),
    };
    let base = if base.is_empty() { b"_".to_vec() } else { base };
    for n in 1..1_000_000u32 {
        let tail = alloc::format!("~{n}");
        let keep = base.len().min(8 - tail.len());
        let mut out = [b' '; 11];
        out[..keep].copy_from_slice(&base[..keep]);
        out[keep..keep + tail.len()].copy_from_slice(tail.as_bytes());
        for (i, &c) in ext.iter().take(3).enumerate() {
            out[8 + i] = c;
        }
        if !taken.contains(&out) {
            return out;
        }
    }
    [b'_'; 11]
}

/// The entries for a new name on FAT: long-name entries if needed, then
/// the short entry with the node's clusters, size and times.
pub fn fat_set(name: &str, info: &Info, taken: &[[u8; 11]]) -> Result<Vec<u8>> {
    valid_fat_name(name)?;
    let (short, flags, long) = match exact_short(name) {
        Some((s, f)) if !taken.contains(&s) => (s, f, false),
        _ => (short_name_for(name, taken), 0, true),
    };
    let mut set = Vec::new();
    if long {
        let units: Vec<u16> = name.encode_utf16().collect();
        let count = units.len().div_ceil(13);
        let sum = short_checksum(&short);
        for seq in (1..=count).rev() {
            let mut e = [0u8; ENTRY];
            e[0] = seq as u8 | if seq == count { 0x40 } else { 0 };
            e[11] = ATTR_LFN;
            e[13] = sum;
            for (k, &off) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() {
                let i = (seq - 1) * 13 + k;
                let u = match i.cmp(&units.len()) {
                    core::cmp::Ordering::Less => units[i],
                    core::cmp::Ordering::Equal => 0,
                    core::cmp::Ordering::Greater => 0xFFFF,
                };
                put16(&mut e, off, u);
            }
            set.extend_from_slice(&e);
        }
    }
    let mut e = [0u8; ENTRY];
    e[..11].copy_from_slice(&short);
    e[12] = flags;
    let (cd, ct) = to_fat(info.created);
    put16(&mut e, 14, ct);
    put16(&mut e, 16, cd);
    fat_update(&mut e, info);
    set.extend_from_slice(&e);
    Ok(set)
}

/// Writes a node's attributes, first cluster, size and time into its short
/// entry.
pub fn fat_update(e: &mut [u8], info: &Info) {
    e[11] = info.attr;
    put16(e, 20, (info.first >> 16) as u16);
    put16(e, 26, info.first as u16);
    put32(e, 28, if info.attr & ATTR_DIR != 0 { 0 } else { info.size as u32 });
    let (d, t) = to_fat(info.modified);
    put16(e, 22, t);
    put16(e, 24, d);
    put16(e, 18, d);
}

/// "." and ".." at the start of a new FAT folder's first cluster.
pub fn dot_entries(buf: &mut [u8], own: u32, parent: u32, now: u64) {
    let (d, t) = to_fat(now);
    for (i, (name, c)) in [(&b".          "[..], own), (&b"..         "[..], parent)].into_iter().enumerate() {
        let e = &mut buf[i * ENTRY..(i + 1) * ENTRY];
        e[..11].copy_from_slice(name);
        e[11] = ATTR_DIR;
        put16(e, 14, t);
        put16(e, 16, d);
        put16(e, 18, d);
        put16(e, 20, (c >> 16) as u16);
        put16(e, 22, t);
        put16(e, 24, d);
        put16(e, 26, c as u16);
    }
}

// ----------------------------------------------------------------------------
// exFAT

pub fn parse_exfat(data: &[u8], dir: NodeId) -> Vec<Found> {
    let mut out = Vec::new();
    let count = data.len() / ENTRY;
    let entry = |i: usize| &data[i * ENTRY..(i + 1) * ENTRY];
    let mut i = 0;
    while i < count {
        let e = entry(i);
        if e[0] == 0 {
            break;
        }
        if e[0] != 0x85 {
            i += 1;
            continue;
        }
        let secondary = e[1] as usize;
        if secondary < 2 || i + secondary >= count || entry(i + 1)[0] != 0xC0 {
            i += 1;
            continue;
        }
        let s = entry(i + 1);
        let len = s[3] as usize;
        let mut units = Vec::with_capacity(len);
        for k in 2..=secondary {
            let n = entry(i + k);
            if n[0] != 0xC1 {
                break;
            }
            for j in 0..15 {
                if units.len() < len {
                    units.push(le16(n, 2 + j * 2));
                }
            }
        }
        let size = le64(s, 24);
        out.push(Found {
            name: String::from_utf16_lossy(&units),
            short: [0; 11],
            info: Info {
                parent: dir,
                at: (i * ENTRY) as u64,
                slots: secondary as u32 + 1,
                first: le32(s, 20),
                contiguous: s[1] & 2 != 0,
                size,
                valid: le64(s, 8).min(size),
                attr: le16(e, 4) as u8,
                created: from_exfat(le32(e, 8), e[22]),
                modified: from_exfat(le32(e, 12), e[23]),
            },
        });
        i += secondary + 1;
    }
    out
}

fn name_hash(units: &[u16], upcase: &[u16]) -> u16 {
    let mut h: u16 = 0;
    for &u in units {
        let u = upcase.get(u as usize).copied().unwrap_or(u);
        for b in u.to_le_bytes() {
            h = (h << 15 | h >> 1).wrapping_add(b as u16);
        }
    }
    h
}

fn set_checksum(set: &[u8]) -> u16 {
    let mut h: u16 = 0;
    for (i, &b) in set.iter().enumerate() {
        if i == 2 || i == 3 {
            continue;
        }
        h = (h << 15 | h >> 1).wrapping_add(b as u16);
    }
    h
}

/// The entry set for a new name on exFAT.
pub fn exfat_set(name: &str, info: &Info, upcase: &[u16]) -> Result<Vec<u8>> {
    valid_fat_name(name)?;
    let units: Vec<u16> = name.encode_utf16().collect();
    let names = units.len().div_ceil(15);
    let mut set = vec![0u8; (2 + names) * ENTRY];
    set[0] = 0x85;
    set[1] = (1 + names) as u8;
    put32(&mut set, 8, to_exfat(info.created));
    set[22] = 0x80;
    {
        let s = &mut set[ENTRY..2 * ENTRY];
        s[0] = 0xC0;
        s[3] = units.len() as u8;
        put16(s, 4, name_hash(&units, upcase));
    }
    for (k, piece) in units.chunks(15).enumerate() {
        let n = &mut set[(2 + k) * ENTRY..(3 + k) * ENTRY];
        n[0] = 0xC1;
        for (j, &u) in piece.iter().enumerate() {
            put16(n, 2 + j * 2, u);
        }
    }
    exfat_update(&mut set, info);
    Ok(set)
}

/// Writes a node's attributes, time, clusters and sizes into its set and
/// makes the checksum right again.
pub fn exfat_update(set: &mut [u8], info: &Info) {
    put16(set, 4, info.attr as u16);
    let ts = to_exfat(info.modified);
    put32(set, 12, ts);
    put32(set, 16, ts);
    set[21] = 0;
    set[23] = 0x80;
    set[24] = 0x80;
    {
        let s = &mut set[ENTRY..2 * ENTRY];
        s[1] = 1 | if info.contiguous && info.first != 0 { 2 } else { 0 };
        put64(s, 8, info.valid);
        put32(s, 20, info.first);
        put64(s, 24, info.size);
    }
    let sum = set_checksum(set);
    put16(set, 2, sum);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names() {
        assert_eq!(exact_short("README.TXT"), Some((*b"README  TXT", 0)));
        assert_eq!(exact_short("readme.txt"), Some((*b"README  TXT", 0x18)));
        assert_eq!(exact_short("Readme.txt"), None);
        assert_eq!(exact_short("a.b.c"), None);
        assert_eq!(&short_name_for("Lettera alla nonna.docx", &[]), b"LETTER~1DOC");
        let taken = [*b"LETTER~1DOC"];
        assert_eq!(&short_name_for("Lettera alla zia.docx", &taken), b"LETTER~2DOC");
        assert_eq!(&short_name_for(".bashrc", &[]), b"BASHRC~1   ");
        assert_eq!(&short_name_for("perché.txt", &[]), b"PERCH_~1TXT");
    }

    #[test]
    fn times() {
        let t = time_from_civil(2026, 12, 7, 10, 30, 42);
        let (d, tm) = to_fat(t);
        assert_eq!(from_fat(d, tm), t);
        // 15 minutes × 4 east of UTC: an hour later than UTC.
        assert_eq!(from_exfat(to_exfat(t), 0x80 | 4), t - 3600);
    }

    #[test]
    fn names_compare() {
        assert!(same_name("Perché.TXT", "PERCHÉ.txt", &[]));
        assert!(!same_name("a", "b", &[]));
        assert!(valid_fat_name("a:b").is_err());
        assert!(valid_fat_name("ok name.txt").is_ok());
    }
}
