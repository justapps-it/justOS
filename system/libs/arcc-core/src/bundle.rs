//! Self-contained executables: the compiled program (see [`crate::package`])
//! attached to a runtime stub.
//!
//! ```text
//! [ stub executable (PE / ELF / Mach-O) ][ payload ][ trailer, 24 bytes ]
//!
//! trailer: payload length (u64 LE) | payload CRC-32 (u32 LE) | version (u32 LE) | "ARCBNDL\0"
//! ```
//!
//! Appended data (the PE "overlay") is ignored by OS loaders, so the stub runs
//! unmodified and locates its payload by reading the end of its own file.

use crate::crc32::crc32;
#[allow(unused_imports)]
use crate::prelude::*;

pub const TRAILER_MAGIC: [u8; 8] = *b"ARCBNDL\0";
pub const TRAILER_LEN: u64 = 24;
pub const BUNDLE_VERSION: u32 = 1;

/// In a macOS `.app` the program sits in `Contents/Resources/` under this
/// name, as payload plus trailer, so the executable keeps a valid signature.
pub const APP_PROGRAM_FILE: &str = "program.bin";

/// Build `stub ++ payload ++ trailer`.
pub fn append_payload(stub: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(stub.len() + payload.len() + TRAILER_LEN as usize);
    out.extend_from_slice(stub);
    out.extend_from_slice(payload);
    out.extend_from_slice(&encode_trailer(payload));
    out
}

pub fn encode_trailer(payload: &[u8]) -> [u8; TRAILER_LEN as usize] {
    let mut t = [0u8; TRAILER_LEN as usize];
    t[..8].copy_from_slice(&(payload.len() as u64).to_le_bytes());
    t[8..12].copy_from_slice(&crc32(payload).to_le_bytes());
    t[12..16].copy_from_slice(&BUNDLE_VERSION.to_le_bytes());
    t[16..].copy_from_slice(&TRAILER_MAGIC);
    t
}

/// Parsed trailer: where the payload lives relative to the end of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trailer {
    pub payload_len: u64,
    pub crc: u32,
}

/// Decode the last 24 bytes of an executable. `None` if no bundle is present.
pub fn decode_trailer(tail: &[u8]) -> Option<Trailer> {
    if tail.len() != TRAILER_LEN as usize || tail[16..] != TRAILER_MAGIC {
        return None;
    }
    let version = u32::from_le_bytes(tail[12..16].try_into().unwrap());
    if version != BUNDLE_VERSION {
        return None;
    }
    Some(Trailer {
        payload_len: u64::from_le_bytes(tail[..8].try_into().unwrap()),
        crc: u32::from_le_bytes(tail[8..12].try_into().unwrap()),
    })
}

/// Locate and checksum the payload inside a complete in-memory executable.
pub fn extract_payload(exe: &[u8]) -> Result<Option<&[u8]>, String> {
    let Some(tail_start) = exe.len().checked_sub(TRAILER_LEN as usize) else { return Ok(None) };
    let Some(trailer) = decode_trailer(&exe[tail_start..]) else { return Ok(None) };
    let start = (tail_start as u64).checked_sub(trailer.payload_len).ok_or("bundle trailer points before start of file")? as usize;
    let payload = &exe[start..tail_start];
    if crc32(payload) != trailer.crc {
        return Err("embedded payload checksum mismatch (file damaged?)".into());
    }
    Ok(Some(payload))
}

/// File offset of the Authenticode certificate table of a PE image, given its
/// first few KiB. Code signing appends this table *after* our trailer, so the
/// runtime must look for the trailer right before it.
pub fn pe_certificate_offset(header: &[u8]) -> Option<u64> {
    let u16_at = |o: usize| header.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| header.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if header.get(..2)? != b"MZ" {
        return None;
    }
    let pe = u32_at(0x3C)? as usize;
    if header.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let optional = pe + 24;
    let data_dirs = match u16_at(optional)? {
        0x10b => optional + 96,
        0x20b => optional + 112,
        _ => return None,
    };
    // Data directory #4 = IMAGE_DIRECTORY_ENTRY_SECURITY (offset is a file offset).
    let (offset, size) = (u32_at(data_dirs + 4 * 8)?, u32_at(data_dirs + 4 * 8 + 4)?);
    (offset != 0 && size != 0).then_some(offset as u64)
}

/// Candidate end offsets for the trailer: the end of file, or — for signed
/// executables — the start of the certificate table minus up to 7 bytes of
/// alignment padding inserted by the signing tool.
pub fn trailer_end_candidates(file_len: u64, cert_offset: Option<u64>) -> Vec<u64> {
    match cert_offset.filter(|&o| o <= file_len) {
        Some(end) => (0..8).filter_map(|pad| end.checked_sub(pad)).collect(),
        None => vec![file_len],
    }
}

pub fn verify_payload(payload: &[u8], trailer: &Trailer) -> bool {
    crc32(payload) == trailer.crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let stub = b"MZ fake stub".to_vec();
        let bundled = append_payload(&stub, b"ARC\0payload");
        assert_eq!(extract_payload(&bundled).unwrap(), Some(&b"ARC\0payload"[..]));
        assert_eq!(extract_payload(&stub).unwrap(), None);
        let mut broken = bundled.clone();
        broken[stub.len()] ^= 1;
        assert!(extract_payload(&broken).is_err());
    }

    #[test]
    fn finds_certificate_table() {
        let mut img = vec![0u8; 512];
        img[..2].copy_from_slice(b"MZ");
        img[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        img[0x80..0x84].copy_from_slice(b"PE\0\0");
        img[0x98..0x9A].copy_from_slice(&0x20bu16.to_le_bytes());
        assert_eq!(pe_certificate_offset(&img), None);
        let dir = 0x98 + 112 + 32;
        img[dir..dir + 4].copy_from_slice(&4096u32.to_le_bytes());
        img[dir + 4..dir + 8].copy_from_slice(&256u32.to_le_bytes());
        assert_eq!(pe_certificate_offset(&img), Some(4096));
        assert_eq!(trailer_end_candidates(5000, Some(4096))[..2], [4096, 4095]);
        assert_eq!(trailer_end_candidates(5000, None), vec![5000]);
    }
}
