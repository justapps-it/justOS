//! The text of a PDF: the strings its pages show, in the order they are
//! drawn, read from its content streams (plain or FlateDecode).
//!
//! Fonts with a simple encoding (most documents written from a word
//! processor) give their text back as it reads. Strings in fonts with
//! two-byte codes and no ToUnicode map cannot be read without the font:
//! they are left out, not shown as garbage. Scanned pages have no text.

use alloc::string::String;
use alloc::vec::Vec;

use crate::zlib_up_to;

/// The most the streams of a document unpack to together, in bytes: the
/// text of thousands of pages.
const MAX_STREAMS: usize = 64 << 20;

/// The content of each stream in `pdf`, unpacked when it is FlateDecode;
/// streams with other filters (images, mostly) are skipped.
fn streams(pdf: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut left = MAX_STREAMS;
    let mut at = 0;
    while let Some(s) = find(pdf, b"stream", at) {
        // "endstream" contains "stream" too.
        if s >= 3 && &pdf[s - 3..s] == b"end" {
            at = s + 6;
            continue;
        }
        let mut body = s + 6;
        if pdf.get(body) == Some(&b'\r') {
            body += 1;
        }
        if pdf.get(body) == Some(&b'\n') {
            body += 1;
        }
        let Some(end) = find(pdf, b"endstream", body) else { break };
        // The stream's dictionary: from the last "<<" before it.
        let dict_from = rfind(&pdf[..s], b"obj").unwrap_or(s.saturating_sub(512));
        let dict = &pdf[dict_from..s];
        let mut raw = &pdf[body..end];
        while raw.last().is_some_and(|c| *c == b'\n' || *c == b'\r') {
            raw = &raw[..raw.len() - 1];
        }
        let images = find(dict, b"/Image", 0).is_some() || find(dict, b"/XObject", 0).is_some() && find(dict, b"/Form", 0).is_none();
        let flate = find(dict, b"/FlateDecode", 0).is_some();
        let other = find(dict, b"/Filter", 0).is_some() && !flate;
        if !images && !other {
            if flate {
                if let Some(d) = zlib_up_to(raw, left) {
                    left = left.saturating_sub(d.len());
                    out.push(d);
                }
            } else {
                out.push(raw.to_vec());
            }
        }
        at = end + 9;
    }
    out
}

fn find(h: &[u8], n: &[u8], from: usize) -> Option<usize> {
    if from >= h.len() || n.len() > h.len() {
        return None;
    }
    (from..=h.len() - n.len()).find(|&i| &h[i..i + n.len()] == n)
}

fn rfind(h: &[u8], n: &[u8]) -> Option<usize> {
    if n.len() > h.len() {
        return None;
    }
    (0..=h.len() - n.len()).rev().find(|&i| &h[i..i + n.len()] == n)
}

/// A literal string's bytes: `(` at `i`, with escapes and nested
/// brackets. Returns them and where it ends.
fn literal(d: &[u8], mut i: usize) -> (Vec<u8>, usize) {
    let mut out = Vec::new();
    let mut depth = 0;
    i += 1;
    while i < d.len() {
        let c = d[i];
        match c {
            b'\\' => {
                i += 1;
                let Some(&e) = d.get(i) else { break };
                match e {
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'b' | b'f' => {}
                    b'0'..=b'7' => {
                        let mut v = 0u32;
                        let mut k = 0;
                        while k < 3 && d.get(i).is_some_and(|c| (b'0'..=b'7').contains(c)) {
                            v = v * 8 + (d[i] - b'0') as u32;
                            i += 1;
                            k += 1;
                        }
                        out.push(v as u8);
                        continue;
                    }
                    b'\r' | b'\n' => {}
                    other => out.push(other),
                }
            }
            b'(' => {
                depth += 1;
                out.push(c);
            }
            b')' if depth == 0 => return (out, i + 1),
            b')' => {
                depth -= 1;
                out.push(c);
            }
            _ => out.push(c),
        }
        i += 1;
    }
    (out, i)
}

/// A hex string's bytes: `<` at `i`.
fn hex(d: &[u8], mut i: usize) -> (Vec<u8>, usize) {
    let mut digits = Vec::new();
    i += 1;
    while i < d.len() && d[i] != b'>' {
        if let Some(v) = (d[i] as char).to_digit(16) {
            digits.push(v as u8);
        }
        i += 1;
    }
    if digits.len() % 2 == 1 {
        digits.push(0);
    }
    (digits.chunks(2).map(|p| p[0] << 4 | p[1]).collect(), i + 1)
}

/// Bytes in a simple font's encoding as text: Latin-1 (WinAnsi agrees on
/// the letters), with the typographic quotes and dashes WinAnsi adds.
/// None when they look like two-byte codes.
fn decode(b: &[u8]) -> Option<String> {
    if b.len() >= 2 && b.iter().filter(|&&c| c == 0).count() * 3 >= b.len() {
        // UTF-16 with its byte order mark, or two-byte CIDs.
        if b.starts_with(&[0xFE, 0xFF]) {
            let u: Vec<u16> = b[2..].chunks(2).map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)])).collect();
            return Some(char::decode_utf16(u).map(|c| c.unwrap_or('\u{FFFD}')).collect());
        }
        return None;
    }
    let mut s = String::new();
    for &c in b {
        let ch = match c {
            0x91 | 0x92 => '\'',
            0x93 | 0x94 => '"',
            0x96 | 0x97 => '-',
            0x85 => '…',
            0x80 => '€',
            0x09 | 0x0A | 0x0D => ' ',
            c if c < 0x20 => continue,
            c => c as char,
        };
        s.push(ch);
    }
    Some(s)
}

/// The text one content stream draws.
fn content_text(d: &[u8], out: &mut String) {
    // The operands since the last operator: the strings and numbers.
    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut nums: Vec<f32> = Vec::new();
    let mut in_array = false;
    let mut i = 0;
    let newline = |out: &mut String| {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
    };
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('\n') {
            out.push(' ');
        }
    };
    while i < d.len() {
        let c = d[i];
        match c {
            b'%' => {
                while i < d.len() && d[i] != b'\n' && d[i] != b'\r' {
                    i += 1;
                }
            }
            b'(' => {
                let (s, n) = literal(d, i);
                strings.push(s);
                i = n;
                continue;
            }
            b'<' if d.get(i + 1) == Some(&b'<') => {
                // A dictionary (inline image or marked content): skipped.
                let mut depth = 0;
                while i + 1 < d.len() {
                    if d[i] == b'<' && d[i + 1] == b'<' {
                        depth += 1;
                        i += 2;
                    } else if d[i] == b'>' && d[i + 1] == b'>' {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            b'<' => {
                let (s, n) = hex(d, i);
                strings.push(s);
                i = n;
                continue;
            }
            b'[' => in_array = true,
            b']' => in_array = false,
            b'-' | b'+' | b'.' | b'0'..=b'9' => {
                let st = i;
                while i < d.len() && matches!(d[i], b'-' | b'+' | b'.' | b'0'..=b'9') {
                    i += 1;
                }
                let v = core::str::from_utf8(&d[st..i]).ok().and_then(|t| t.parse::<f32>().ok()).unwrap_or(0.0);
                if in_array {
                    // A big gap between the pieces of a TJ is a space.
                    if v < -200.0 {
                        strings.push(Vec::from(&b" "[..]));
                    }
                } else {
                    nums.push(v);
                }
                continue;
            }
            c if c.is_ascii_alphabetic() || c == b'\'' || c == b'"' || c == b'*' => {
                let st = i;
                while i < d.len() && (d[i].is_ascii_alphabetic() || matches!(d[i], b'\'' | b'"' | b'*')) {
                    i += 1;
                }
                let op = &d[st..i];
                match op {
                    b"BI" => {
                        // An inline image: up to its EI.
                        if let Some(e) = find(d, b"EI", i) {
                            i = e + 2;
                        }
                    }
                    b"Tj" | b"TJ" | b"'" | b"\"" => {
                        if op == b"'" || op == b"\"" {
                            newline(out);
                        }
                        for s in strings.drain(..) {
                            if let Some(t) = decode(&s) {
                                out.push_str(&t);
                            }
                        }
                    }
                    b"T*" => newline(out),
                    b"Td" | b"TD" => {
                        let ty = nums.last().copied().unwrap_or(0.0);
                        let tx = nums.get(nums.len().wrapping_sub(2)).copied().unwrap_or(0.0);
                        if ty.abs() > 0.5 {
                            newline(out);
                        } else if tx.abs() > 0.5 {
                            space(out);
                        }
                    }
                    b"Tm" => space(out),
                    b"ET" => newline(out),
                    _ => {}
                }
                strings.clear();
                nums.clear();
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// The text of `pdf`, its lines in the order they are drawn; None if it is
/// not a PDF or shows no text that can be read.
pub fn pdf_text(pdf: &[u8]) -> Option<String> {
    if !pdf.starts_with(b"%PDF") {
        return None;
    }
    let mut out = String::new();
    for s in streams(pdf) {
        // Only content streams: they draw text between BT and ET.
        if find(&s, b"BT", 0).is_some() && find(&s, b"ET", 0).is_some() {
            content_text(&s, &mut out);
        }
    }
    let lines: Vec<&str> = out.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let text = lines.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write::deflate_raw;

    fn pdf_with(content: &[u8], flate: bool) -> Vec<u8> {
        let mut out = Vec::from(&b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n4 0 obj\n"[..]);
        let body = if flate {
            // zlib: the header, the raw stream, the Adler-32 (not checked).
            let mut z = alloc::vec![0x78, 0x9C];
            z.extend(deflate_raw(content));
            z.extend([0, 0, 0, 0]);
            z
        } else {
            content.to_vec()
        };
        let dict = if flate { alloc::format!("<< /Length {} /Filter /FlateDecode >>", body.len()) } else { alloc::format!("<< /Length {} >>", body.len()) };
        out.extend(dict.as_bytes());
        out.extend(b"\nstream\n");
        out.extend(&body);
        out.extend(b"\nendstream\nendobj\n%%EOF\n");
        out
    }

    #[test]
    fn reads_simple_text() {
        let c = b"BT /F1 12 Tf 72 720 Td (Ciao mondo) Tj 0 -14 Td [(Seconda) -300 (riga)] TJ ET";
        assert_eq!(pdf_text(&pdf_with(c, false)).as_deref(), Some("Ciao mondo\nSeconda riga"));
        assert_eq!(pdf_text(&pdf_with(c, true)).as_deref(), Some("Ciao mondo\nSeconda riga"));
    }

    #[test]
    fn escapes_and_hex() {
        let c = b"BT (a\\(b\\) \\101) Tj T* <4369616F> Tj ET";
        assert_eq!(pdf_text(&pdf_with(c, false)).as_deref(), Some("a(b) A\nCiao"));
    }

    #[test]
    fn no_text() {
        assert_eq!(pdf_text(b"not a pdf"), None);
        assert_eq!(pdf_text(&pdf_with(b"0 0 m 10 10 l S", false)), None);
    }
}
