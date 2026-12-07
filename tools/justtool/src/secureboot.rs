//! Secure Boot: the keys of justOS and the signatures the firmware checks.
//!
//! ```text
//! justtool sb-keygen <dir>                        the keys, if missing:
//!     secureboot.key  RSA 2048 (PEM, PKCS #1)     signs the EFI loader
//!     secureboot.cer  its certificate (DER)       what the user enrolls with MokManager
//!     kernel.key      Ed25519 (32 bytes in hex)   signs kernel and boot pack (slots, live CD)
//! justtool sign-efi <in.efi> <out.efi> --key <pem> --cert <cer>
//! justtool verify-efi <file.efi> --cert <cer>
//! ```
//!
//! The firmware, and shim, verify an EFI program by its Authenticode
//! signature: a PKCS #7 SignedData, appended to the PE file and named by its
//! security directory, whose content is the SHA-256 of the file without the
//! checksum, that directory and the signature itself. Everything here is
//! written from the specifications (PE/COFF, Authenticode, PKCS #7, X.509),
//! without openssl or sbsign; the big numbers come from `justtls`.

use justtls::bigint::{self, Limbs, Mont};
use justtls::hash::Alg;
use justtls::sha2::Sha256;
use justtls::x509::{self, Tlv};
use std::cmp::Ordering;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

// ----------------------------------------------------------------------------
// DER

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = body.len();
    if n < 0x80 {
        out.push(n as u8);
    } else {
        let bytes = n.to_be_bytes();
        let skip = bytes.iter().take_while(|&&b| b == 0).count();
        out.push(0x80 | (bytes.len() - skip) as u8);
        out.extend_from_slice(&bytes[skip..]);
    }
    out.extend_from_slice(body);
    out
}

fn cons(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    der(tag, &parts.concat())
}

fn seq(parts: &[&[u8]]) -> Vec<u8> {
    cons(0x30, parts)
}

fn set(parts: &[&[u8]]) -> Vec<u8> {
    cons(0x31, parts)
}

fn oid(dotted: &str) -> Vec<u8> {
    let arcs: Vec<u64> = dotted.split('.').map(|a| a.parse().unwrap()).collect();
    let mut body = vec![(arcs[0] * 40 + arcs[1]) as u8];
    for &a in &arcs[2..] {
        let mut chunk = vec![(a & 0x7F) as u8];
        let mut v = a >> 7;
        while v > 0 {
            chunk.push(0x80 | (v & 0x7F) as u8);
            v >>= 7;
        }
        chunk.reverse();
        body.extend(chunk);
    }
    der(0x06, &body)
}

/// A non-negative INTEGER from big-endian bytes.
fn uint(be: &[u8]) -> Vec<u8> {
    let be = x509::uint(be);
    let mut body = Vec::with_capacity(be.len() + 1);
    if be.first().is_some_and(|&b| b & 0x80 != 0) {
        body.push(0);
    }
    body.extend_from_slice(be);
    der(0x02, &body)
}

fn small(v: u8) -> Vec<u8> {
    der(0x02, &[v])
}

fn null() -> Vec<u8> {
    vec![0x05, 0x00]
}

fn bit_string(bytes: &[u8]) -> Vec<u8> {
    der(0x03, &[&[0u8][..], bytes].concat())
}

const OID_RSA: &str = "1.2.840.113549.1.1.1";
const OID_SHA256_RSA: &str = "1.2.840.113549.1.1.11";
const OID_SHA256: &str = "2.16.840.1.101.3.4.2.1";
const OID_SIGNED_DATA: &str = "1.2.840.113549.1.7.2";
const OID_CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
const OID_MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
const OID_SPC_INDIRECT_DATA: &str = "1.3.6.1.4.1.311.2.1.4";
const OID_SPC_PE_IMAGE_DATA: &str = "1.3.6.1.4.1.311.2.1.15";
const OID_SPC_SP_OPUS_INFO: &str = "1.3.6.1.4.1.311.2.1.12";
const OID_SPC_STATEMENT_TYPE: &str = "1.3.6.1.4.1.311.2.1.11";
const OID_SPC_INDIVIDUAL: &str = "1.3.6.1.4.1.311.2.1.21";

fn alg_id(o: &str) -> Vec<u8> {
    seq(&[&oid(o), &null()])
}

fn children(t: &[u8]) -> Result<Vec<Tlv<'_>>> {
    x509::children(t).ok_or_else(|| String::from("malformed DER"))
}

fn one(b: &[u8]) -> Result<Tlv<'_>> {
    x509::tlv(b).map(|(t, _)| t).ok_or_else(|| String::from("malformed DER"))
}

// ----------------------------------------------------------------------------
// PEM

fn base64_decode(s: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut n) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err("not base64".into()),
        };
        acc = (acc << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    Ok(out)
}

fn base64_encode(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { T[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// The DER inside a PEM block with this label, or the bytes as they are
/// when they are not PEM.
fn unpem(bytes: &[u8], labels: &[&str]) -> Result<Vec<u8>> {
    let Ok(text) = std::str::from_utf8(bytes) else { return Ok(bytes.to_vec()) };
    for label in labels {
        let begin = format!("-----BEGIN {label}-----");
        if let Some(start) = text.find(&begin) {
            let rest = &text[start + begin.len()..];
            let end = rest.find("-----END").ok_or("PEM without an end")?;
            return base64_decode(&rest[..end]);
        }
    }
    if text.contains("-----BEGIN") {
        return Err(format!("expected a PEM block of {}", labels.join(" or ")));
    }
    Ok(bytes.to_vec())
}

fn pem(label: &str, der: &[u8]) -> String {
    let b = base64_encode(der);
    let lines: Vec<&str> = b.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect();
    format!("-----BEGIN {label}-----\n{}\n-----END {label}-----\n", lines.join("\n"))
}

// ----------------------------------------------------------------------------
// RSA

fn random(n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("/dev/urandom");
    b
}

fn trim(mut a: Limbs) -> Limbs {
    while a.len() > 1 && *a.last().unwrap() == 0 {
        a.pop();
    }
    a
}

fn mul(a: &[u64], b: &[u64]) -> Limbs {
    let mut out = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut c: u128 = 0;
        for (j, &y) in b.iter().enumerate() {
            let s = out[i + j] as u128 + x as u128 * y as u128 + c;
            out[i + j] = s as u64;
            c = s >> 64;
        }
        out[i + b.len()] = c as u64;
    }
    trim(out)
}

fn mul_small(a: &[u64], k: u64) -> Limbs {
    mul(a, &[k])
}

fn add_small(a: &[u64], k: u64) -> Limbs {
    trim(bigint::add(a, &[k]))
}

fn sub_small(a: &[u64], k: u64) -> Limbs {
    trim(bigint::sub(a, &[k]))
}

/// (a / d, a mod d) for a small d.
fn divmod_small(a: &[u64], d: u64) -> (Limbs, u64) {
    let mut q = vec![0u64; a.len()];
    let mut r: u128 = 0;
    for i in (0..a.len()).rev() {
        let cur = (r << 64) | a[i] as u128;
        q[i] = (cur / d as u128) as u64;
        r = cur % d as u128;
    }
    (trim(q), r as u64)
}

/// x^-1 mod m for small coprime numbers.
fn inv_small(x: u64, m: u64) -> Option<u64> {
    let (mut a, mut b, mut u, mut v) = (x as i128, m as i128, 1i128, 0i128);
    while b != 0 {
        let t = a / b;
        (a, b) = (b, a - t * b);
        (u, v) = (v, u - t * v);
    }
    (a == 1).then(|| u.rem_euclid(m as i128) as u64)
}

/// e^-1 mod m for a small e: d = (1 + k·m) / e with k·m ≡ -1 (mod e).
fn inv_of_small(e: u64, m: &[u64]) -> Option<Limbs> {
    let (_, r) = divmod_small(m, e);
    let k = (e - inv_small(r, e)?) % e;
    let (d, rem) = divmod_small(&add_small(&mul_small(m, k), 1), e);
    (rem == 0).then_some(d)
}

const SMALL_PRIMES: [u64; 54] = [
    3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127, 131, 137,
    139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193, 197, 199, 211, 223, 227, 229, 233, 239, 241, 251, 257,
];

/// Miller-Rabin with random bases, after trial division.
fn probably_prime(p: &[u64], rounds: usize) -> bool {
    if SMALL_PRIMES.iter().any(|&s| divmod_small(p, s).1 == 0) {
        return false;
    }
    let m = Mont::new(p);
    let p1 = sub_small(p, 1);
    let s = (0..).find(|&i| (p1[i / 64] >> (i % 64)) & 1 == 1).unwrap();
    let mut d = p1.clone();
    for _ in 0..s {
        d = trim(shr1(&d));
    }
    let bytes = bigint::bits(p).div_ceil(8);
    'round: for _ in 0..rounds {
        let mut a = bigint::from_be(&random(bytes - 1));
        if bigint::bits(&a) < 2 {
            a = vec![2];
        }
        let mut x = m.pow(&a, &d);
        if trim(x.clone()) == [1] || bigint::cmp(&trim(x.clone()), &p1) == Ordering::Equal {
            continue;
        }
        for _ in 1..s {
            x = m.from(&m.mul(&m.to(&x), &m.to(&x)));
            if bigint::cmp(&trim(x.clone()), &p1) == Ordering::Equal {
                continue 'round;
            }
        }
        return false;
    }
    true
}

fn shr1(a: &[u64]) -> Limbs {
    let mut out = a.to_vec();
    for i in 0..out.len() {
        out[i] = (out[i] >> 1) | out.get(i + 1).map_or(0, |&n| n << 63);
    }
    out
}

/// A prime of `bits` bits (the top two set, so p·q has twice as many),
/// with p - 1 prime to e.
fn prime(bits: usize, e: u64) -> Limbs {
    loop {
        let mut b = random(bits / 8);
        b[0] |= 0xC0;
        *b.last_mut().unwrap() |= 1;
        let p = bigint::from_be(&b);
        if divmod_small(&p, e).1 != 1 && probably_prime(&p, 24) {
            return p;
        }
    }
}

/// An RSA private key: the numbers PKCS #1 lists, big-endian.
pub struct RsaKey {
    pub n: Vec<u8>,
    pub e: Vec<u8>,
    d: Vec<u8>,
    rest: Option<[Vec<u8>; 5]>,
}

impl RsaKey {
    pub fn generate(bits: usize) -> RsaKey {
        const E: u64 = 65537;
        let (p, q) = loop {
            let (p, q) = (prime(bits / 2, E), prime(bits / 2, E));
            match bigint::cmp(&p, &q) {
                Ordering::Greater => break (p, q),
                Ordering::Less => break (q, p),
                Ordering::Equal => continue,
            }
        };
        let n = mul(&p, &q);
        let (p1, q1) = (sub_small(&p, 1), sub_small(&q, 1));
        let d = inv_of_small(E, &mul(&p1, &q1)).expect("e is prime to (p-1)(q-1)");
        let dp = inv_of_small(E, &p1).unwrap();
        let dq = inv_of_small(E, &q1).unwrap();
        // q < p < 2q: q mod p is q itself.
        let mp = Mont::new(&p);
        let qinv = mp.from(&mp.inv(&mp.to(&q)));
        let be = |a: &[u64]| bigint::to_be(a, bigint::bits(a).div_ceil(8));
        RsaKey { n: be(&n), e: be(&[E]), d: be(&d), rest: Some([be(&p), be(&q), be(&dp), be(&dq), be(&qinv)]) }
    }

    /// PKCS #1 RSAPrivateKey, as openssl writes it too.
    pub fn to_pem(&self) -> String {
        let rest = self.rest.as_ref().expect("a generated key");
        let ints: Vec<Vec<u8>> = [&self.n, &self.e, &self.d].into_iter().chain(rest.iter()).map(|v| uint(v)).collect();
        let mut parts: Vec<&[u8]> = vec![&[0x02, 0x01, 0x00]];
        parts.extend(ints.iter().map(Vec::as_slice));
        pem("RSA PRIVATE KEY", &seq(&parts))
    }

    /// PKCS #1 or PKCS #8 (unencrypted), PEM or DER.
    pub fn parse(bytes: &[u8]) -> Result<RsaKey> {
        let der = unpem(bytes, &["RSA PRIVATE KEY", "PRIVATE KEY"])?;
        let top = children(one(&der)?.body)?;
        let pkcs1 = if top.len() >= 3 && top[1].tag == 0x30 && top[2].tag == 0x04 {
            // PKCS #8: version, algorithm, the PKCS #1 key in an OCTET STRING.
            if children(top[1].body)?.first().map(|t| t.raw) != Some(&oid(OID_RSA)[..]) {
                return Err("not an RSA key".into());
            }
            top[2].body.to_vec()
        } else {
            der.clone()
        };
        let f = children(one(&pkcs1)?.body)?;
        if f.len() < 4 || f.iter().take(4).any(|t| t.tag != 0x02) {
            return Err("not an RSA private key".into());
        }
        let v = |i: usize| x509::uint(f[i].body).to_vec();
        Ok(RsaKey { n: v(1), e: v(2), d: v(3), rest: None })
    }

    /// The RSAPublicKey in a SubjectPublicKeyInfo.
    fn spki(&self) -> Vec<u8> {
        seq(&[&alg_id(OID_RSA), &bit_string(&seq(&[&uint(&self.n), &uint(&self.e)]))])
    }

    /// PKCS #1 v1.5 with SHA-256.
    pub fn sign(&self, msg: &[u8]) -> Vec<u8> {
        let k = self.n.len();
        let digest_info = seq(&[&alg_id(OID_SHA256), &der(0x04, &Sha256::digest(msg))]);
        let mut em = vec![0xFFu8; k];
        em[0] = 0;
        em[1] = 1;
        em[k - digest_info.len() - 1] = 0;
        em[k - digest_info.len()..].copy_from_slice(&digest_info);
        let n = bigint::from_be(&self.n);
        let s = Mont::new(&n).pow(&bigint::from_be(&em), &bigint::from_be(&self.d));
        bigint::to_be(&s, k)
    }
}

// ----------------------------------------------------------------------------
// The certificate

fn name(cn: &str) -> Vec<u8> {
    let rdn = |o: &str, v: &str| set(&[&seq(&[&oid(o), &der(0x0C, v.as_bytes())])]);
    seq(&[&rdn("2.5.4.10", "justOS"), &rdn("2.5.4.3", cn)])
}

/// "YYMMDDHHMMSSZ" for a time in seconds since 1970.
fn utc_time(secs: u64) -> Vec<u8> {
    let days = (secs / 86400) as i64;
    // Civil from days (Howard Hinnant's algorithm).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let s = secs % 86400;
    der(0x17, format!("{:02}{m:02}{d:02}{:02}{:02}{:02}Z", y % 100, s / 3600, s / 60 % 60, s % 60).as_bytes())
}

/// A self-signed X.509 v3 certificate for code signing.
pub fn certificate(key: &RsaKey, cn: &str, now: u64) -> Vec<u8> {
    let ext = |o: &str, critical: bool, value: &[u8]| {
        if critical {
            seq(&[&oid(o), &[0x01, 0x01, 0xFF], &der(0x04, value)])
        } else {
            seq(&[&oid(o), &der(0x04, value)])
        }
    };
    let mut serial = random(16);
    serial[0] &= 0x7F;
    serial[0] |= 0x40;
    let key_id = &Sha256::digest(&seq(&[&uint(&key.n), &uint(&key.e)]))[..20];
    let extensions = seq(&[
        &ext("2.5.29.19", true, &seq(&[])),                           // basic constraints: not a CA
        &ext("2.5.29.15", true, &der(0x03, &[0x07, 0x80])),           // key usage: digital signature
        &ext("2.5.29.37", false, &seq(&[&oid("1.3.6.1.5.5.7.3.3")])), // extended key usage: code signing
        &ext("2.5.29.14", false, &der(0x04, key_id)),                 // subject key identifier
    ]);
    let tbs = seq(&[
        &cons(0xA0, &[&small(2)]),
        &uint(&serial),
        &alg_id(OID_SHA256_RSA),
        &name(cn),
        &seq(&[&utc_time(now - 86400), &der(0x18, b"99991231235959Z")]),
        &name(cn),
        &key.spki(),
        &cons(0xA3, &[&extensions]),
    ]);
    seq(&[&tbs, &alg_id(OID_SHA256_RSA), &bit_string(&key.sign(&tbs))])
}

/// A certificate, PEM or DER, as DER.
pub fn read_cert(bytes: &[u8]) -> Result<Vec<u8>> {
    let der = unpem(bytes, &["CERTIFICATE"])?;
    x509::parse(&der).ok_or("not an X.509 certificate")?;
    Ok(der)
}

/// The issuer and serial number of a certificate (for the SignerInfo), and
/// its RSA public key.
fn cert_parts(cert: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)> {
    let tbs = children(one(cert)?.body)?;
    let f = children(tbs[0].body)?;
    let off = usize::from(f[0].tag == 0xA0);
    let (serial, issuer) = (f[off].raw.to_vec(), f[off + 2].raw.to_vec());
    let spki = f[off + 5].raw;
    let Some(x509::PublicKey::Rsa { n, e }) = x509::parse_spki(spki) else { return Err("the certificate has no RSA key".into()) };
    Ok((issuer, serial, n, e))
}

// ----------------------------------------------------------------------------
// Authenticode

struct Pe {
    checksum: usize,
    security_dir: usize,
    headers: usize,
    /// Raw data of each section: (offset, size), in file order.
    sections: Vec<(usize, usize)>,
    /// The certificate table already there (offset, size), if any.
    certs: Option<(usize, usize)>,
}

fn le16(b: &[u8], at: usize) -> Result<usize> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(|| String::from("truncated PE file"))
}

fn le32(b: &[u8], at: usize) -> Result<usize> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize).ok_or_else(|| String::from("truncated PE file"))
}

fn parse_pe(b: &[u8]) -> Result<Pe> {
    if b.get(..2) != Some(b"MZ") {
        return Err("not a PE file (no MZ)".into());
    }
    let pe = le32(b, 0x3C)?;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("not a PE file".into());
    }
    let coff = pe + 4;
    let nsections = le16(b, coff + 2)?;
    let opt_size = le16(b, coff + 16)?;
    let opt = coff + 20;
    let dirs = match le16(b, opt)? {
        0x20B => opt + 112,
        0x10B => opt + 96,
        m => return Err(format!("unknown optional header {m:#x}")),
    };
    if le32(b, dirs - 4)? < 5 {
        return Err("the PE file has no security directory".into());
    }
    let security_dir = dirs + 4 * 8;
    let headers = le32(b, opt + 60)?;
    let table = opt + opt_size;
    let mut sections = Vec::new();
    for i in 0..nsections {
        let s = table + i * 40;
        let (size, at) = (le32(b, s + 16)?, le32(b, s + 20)?);
        if size > 0 {
            if at + size > b.len() {
                return Err("a section reaches past the end of the file".into());
            }
            sections.push((at, size));
        }
    }
    sections.sort();
    let (at, size) = (le32(b, security_dir)?, le32(b, security_dir + 4)?);
    let certs = (size > 0).then_some((at, size));
    if let Some((at, size)) = certs {
        if at + size != b.len() {
            return Err("the certificate table is not at the end of the file".into());
        }
    }
    Ok(Pe { checksum: opt + 64, security_dir, headers, sections, certs })
}

/// The Authenticode SHA-256 of a PE file.
pub fn pe_digest(b: &[u8]) -> Result<[u8; 32]> {
    let pe = parse_pe(b)?;
    let mut h = Sha256::new();
    h.update(&b[..pe.checksum]);
    h.update(&b[pe.checksum + 4..pe.security_dir]);
    h.update(&b[pe.security_dir + 8..pe.headers]);
    let mut done = pe.headers;
    for &(at, size) in &pe.sections {
        h.update(&b[at..at + size]);
        done = done.max(at + size);
    }
    let end = pe.certs.map_or(b.len(), |(at, _)| at);
    if end > done {
        h.update(&b[done..end]);
    }
    Ok(h.finish())
}

/// SpcIndirectDataContent: "a PE image, with this hash".
fn indirect_data(digest: &[u8]) -> Vec<u8> {
    // SpcPeImageData: no flags, file = SpcLink.file = "<<<Obsolete>>>".
    let obsolete: Vec<u8> = "<<<Obsolete>>>".encode_utf16().flat_map(u16::to_be_bytes).collect();
    let image_data = seq(&[&bit_string(&[]), &cons(0xA0, &[&cons(0xA2, &[&der(0x80, &obsolete)])])]);
    seq(&[&seq(&[&oid(OID_SPC_PE_IMAGE_DATA), &image_data]), &seq(&[&alg_id(OID_SHA256), &der(0x04, digest)])])
}

/// The PKCS #7 SignedData of an Authenticode signature.
fn signed_data(digest: &[u8], key: &RsaKey, cert: &[u8]) -> Result<Vec<u8>> {
    let (issuer, serial, n, _) = cert_parts(cert)?;
    if x509::uint(&n) != x509::uint(&key.n) {
        return Err("the key does not belong to the certificate".into());
    }
    let content = indirect_data(digest);
    // PKCS #7 digests the content's value, without its tag and length.
    let content_digest = Sha256::digest(one(&content)?.body);
    let mut attrs = vec![
        seq(&[&oid(OID_CONTENT_TYPE), &set(&[&oid(OID_SPC_INDIRECT_DATA)])]),
        seq(&[&oid(OID_SPC_SP_OPUS_INFO), &set(&[&seq(&[])])]),
        seq(&[&oid(OID_SPC_STATEMENT_TYPE), &set(&[&seq(&[&oid(OID_SPC_INDIVIDUAL)])])]),
        seq(&[&oid(OID_MESSAGE_DIGEST), &set(&[&der(0x04, &content_digest)])]),
    ];
    // DER sorts the members of a SET OF by their encoding.
    attrs.sort();
    let attr_refs: Vec<&[u8]> = attrs.iter().map(Vec::as_slice).collect();
    // The signature covers the attributes as a SET; they travel as [0].
    let signature = key.sign(&set(&attr_refs));
    let signer = seq(&[
        &small(1),
        &seq(&[&issuer, &serial]),
        &alg_id(OID_SHA256),
        &cons(0xA0, &attr_refs),
        &alg_id(OID_RSA),
        &der(0x04, &signature),
    ]);
    let signed = seq(&[
        &small(1),
        &set(&[&alg_id(OID_SHA256)]),
        &seq(&[&oid(OID_SPC_INDIRECT_DATA), &cons(0xA0, &[&content])]),
        &cons(0xA0, &[cert]),
        &set(&[&signer]),
    ]);
    Ok(seq(&[&oid(OID_SIGNED_DATA), &cons(0xA0, &[&signed])]))
}

/// Signs a PE file: an Authenticode signature in a certificate table at the
/// end, which the security directory points at. A file already signed gets
/// its old signature replaced.
pub fn sign_pe(input: &[u8], key: &RsaKey, cert: &[u8]) -> Result<Vec<u8>> {
    let pe = parse_pe(input)?;
    let mut b = input[..pe.certs.map_or(input.len(), |(at, _)| at)].to_vec();
    b[pe.security_dir..pe.security_dir + 8].fill(0);
    // The table starts on 8 bytes; the padding is part of the file hashed.
    b.resize(b.len().next_multiple_of(8), 0);
    let digest = pe_digest(&b)?;
    let pkcs7 = signed_data(&digest, key, cert)?;
    let len = (8 + pkcs7.len()).next_multiple_of(8);
    let at = b.len();
    b.extend_from_slice(&(len as u32).to_le_bytes());
    b.extend_from_slice(&0x0200u16.to_le_bytes()); // WIN_CERT_REVISION_2_0
    b.extend_from_slice(&0x0002u16.to_le_bytes()); // WIN_CERT_TYPE_PKCS_SIGNED_DATA
    b.extend_from_slice(&pkcs7);
    b.resize(at + len, 0);
    b[pe.security_dir..pe.security_dir + 4].copy_from_slice(&(at as u32).to_le_bytes());
    b[pe.security_dir + 4..pe.security_dir + 8].copy_from_slice(&(len as u32).to_le_bytes());
    set_checksum(&mut b, pe.checksum);
    Ok(b)
}

/// The PE checksum: the 16-bit one's-complement sum of the file (with the
/// checksum field as zero) plus the file's length.
fn set_checksum(b: &mut [u8], at: usize) {
    b[at..at + 4].fill(0);
    let mut sum: u64 = 0;
    for c in b.chunks(2) {
        sum += u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]) as u64;
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let sum = ((sum & 0xFFFF) + (sum >> 16)) as u32 + b.len() as u32;
    b[at..at + 4].copy_from_slice(&sum.to_le_bytes());
}

/// Checks a signed PE file the way the firmware does: the hash in the
/// signature is the file's, the attributes carry the hash of the content,
/// and the certificate's key signed the attributes.
pub fn verify_pe(b: &[u8], cert: &[u8]) -> Result<()> {
    let pe = parse_pe(b)?;
    let (at, size) = pe.certs.ok_or("the file is not signed")?;
    let pkcs7 = b.get(at + 8..at + size).ok_or("damaged certificate table")?;
    let content_info = children(one(pkcs7)?.body)?;
    let signed = children(one(content_info.get(1).ok_or("no SignedData")?.body)?.body)?;
    let content = children(signed.get(2).ok_or("no content")?.body)?;
    let indirect = one(content.get(1).ok_or("no content")?.body)?;
    let parts = children(indirect.body)?;
    let digest_info = children(parts.get(1).ok_or("no digest")?.body)?;
    if digest_info.get(1).map(|t| t.body) != Some(&pe_digest(b)?[..]) {
        return Err("the file was changed after it was signed".into());
    }
    let signer_infos = signed.last().ok_or("no signer")?;
    let signer = children(one(signer_infos.body)?.body)?;
    let attrs = signer.iter().find(|t| t.tag == 0xA0).ok_or("no signed attributes")?;
    let expected = der(0x04, &Sha256::digest(indirect.body));
    if !children(attrs.body)?.iter().any(|a| a.raw.windows(expected.len()).any(|w| w == expected.as_slice())) {
        return Err("the signed attributes do not match the content".into());
    }
    let sig = signer.last().ok_or("no signature")?.body;
    let (_, _, n, e) = cert_parts(cert)?;
    let as_set = der(0x31, attrs.body);
    if !justtls::rsa::verify_pkcs1(&n, &e, Alg::Sha256, &as_set, sig) {
        return Err("the signature is not by this certificate".into());
    }
    Ok(())
}

// ----------------------------------------------------------------------------
// Commands

fn read(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn write(path: &Path, data: &[u8]) -> Result<()> {
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn cmd_keygen(args: &[String]) -> Result<()> {
    let [dir] = args else { return Err("usage: justtool sb-keygen <dir>".into()) };
    let dir = Path::new(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (key_path, cert_path, kernel_path) = (dir.join("secureboot.key"), dir.join("secureboot.cer"), dir.join("kernel.key"));
    if !key_path.exists() {
        let key = RsaKey::generate(2048);
        write(&key_path, key.to_pem().as_bytes())?;
        println!("{}: new RSA 2048 key", key_path.display());
        let _ = std::fs::remove_file(&cert_path);
    }
    if !cert_path.exists() {
        let key = RsaKey::parse(&read(&key_path.to_string_lossy())?)?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        write(&cert_path, &certificate(&key, "justOS Secure Boot", now))?;
        println!("{}: its certificate, to enroll with MokManager", cert_path.display());
    }
    if !kernel_path.exists() {
        let seed: String = random(32).iter().map(|b| format!("{b:02x}")).collect();
        write(&kernel_path, seed.as_bytes())?;
        println!("{}: new Ed25519 key for the kernel", kernel_path.display());
    }
    #[cfg(unix)]
    for p in [&key_path, &kernel_path] {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn key_and_cert(args: &[String], usage: &str) -> Result<(Vec<String>, Option<RsaKey>, Vec<u8>)> {
    let (mut pos, mut key, mut cert) = (Vec::new(), None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--key" => key = Some(RsaKey::parse(&read(it.next().ok_or(usage)?)?)?),
            "--cert" => cert = Some(read_cert(&read(it.next().ok_or(usage)?)?)?),
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            p => pos.push(p.to_string()),
        }
    }
    Ok((pos, key, cert.ok_or(usage)?))
}

pub fn cmd_sign(args: &[String]) -> Result<()> {
    let usage = "usage: justtool sign-efi <in.efi> <out.efi> --key <pem> --cert <cer>";
    let (pos, key, cert) = key_and_cert(args, usage)?;
    let ([input, output], Some(key)) = (pos.as_slice(), key) else { return Err(usage.into()) };
    let signed = sign_pe(&read(input)?, &key, &cert)?;
    verify_pe(&signed, &cert)?;
    write(Path::new(output), &signed)?;
    println!("{output}: signed ({} bytes)", signed.len());
    Ok(())
}

pub fn cmd_verify(args: &[String]) -> Result<()> {
    let usage = "usage: justtool verify-efi <file.efi> --cert <cer>";
    let (pos, _, cert) = key_and_cert(args, usage)?;
    let [file] = pos.as_slice() else { return Err(usage.into()) };
    verify_pe(&read(file)?, &cert)?;
    println!("{file}: signed by the certificate");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest PE32+ file worth signing: headers and one section.
    fn tiny_pe() -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        b[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        b[coff..coff + 2].copy_from_slice(&0x8664u16.to_le_bytes());
        b[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
        b[coff + 16..coff + 18].copy_from_slice(&240u16.to_le_bytes());
        let opt = coff + 20;
        b[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes());
        b[opt + 60..opt + 64].copy_from_slice(&0x200u32.to_le_bytes());
        b[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        let s = opt + 240;
        b[s..s + 5].copy_from_slice(b".text");
        b[s + 16..s + 20].copy_from_slice(&0x200u32.to_le_bytes());
        b[s + 20..s + 24].copy_from_slice(&0x200u32.to_le_bytes());
        for (i, x) in b[0x200..].iter_mut().enumerate() {
            *x = i as u8;
        }
        b
    }

    #[test]
    fn primes_and_inverses() {
        assert!(probably_prime(&[1_000_000_007], 20));
        assert!(!probably_prime(&[1_000_000_007 * 3], 20));
        // 2^127 - 1, a Mersenne prime, and 2^128 + 1, which is not.
        assert!(probably_prime(&[u64::MAX, (1 << 63) - 1], 20));
        assert!(!probably_prime(&[1, 1], 20));
        let m = [0x1234_5678_9ABC_DEF1, 0x42];
        let d = inv_of_small(65537, &m).unwrap();
        // d·e ≡ 1 (mod m): d·e - 1 is a multiple of m (k·m with k < e).
        let back = sub_small(&mul_small(&d, 65537), 1);
        let (mut acc, mut k) = (vec![0u64], 0u64);
        while bigint::cmp(&acc, &back) == Ordering::Less {
            acc = trim(bigint::add(&acc, &m));
            k += 1;
        }
        assert_eq!(bigint::cmp(&acc, &back), Ordering::Equal, "after {k} steps");
    }

    #[test]
    fn key_certificate_and_signature() {
        let key = RsaKey::generate(1024);
        let reread = RsaKey::parse(key.to_pem().as_bytes()).unwrap();
        assert_eq!(reread.n, key.n);
        let sig = reread.sign(b"ciao");
        assert!(justtls::rsa::verify_pkcs1(&key.n, &key.e, Alg::Sha256, b"ciao", &sig));

        let cert = certificate(&key, "justOS Secure Boot", 1_780_000_000);
        let parsed = x509::parse(&cert).unwrap();
        assert_eq!(parsed.subject, parsed.issuer);
        let pk = x509::parse_spki(parsed.spki).unwrap();
        assert!(x509::verify(&pk, parsed.sig_alg.unwrap(), parsed.tbs, parsed.sig));

        let pe = tiny_pe();
        let signed = sign_pe(&pe, &key, &cert).unwrap();
        verify_pe(&signed, &cert).unwrap();
        // Signing again replaces the signature.
        let twice = sign_pe(&signed, &key, &cert).unwrap();
        verify_pe(&twice, &cert).unwrap();
        assert_eq!(twice.len(), signed.len());
        // One byte changed in the code: no longer valid.
        let mut bad = signed.clone();
        bad[0x300] ^= 1;
        assert!(verify_pe(&bad, &cert).is_err());
        // The checksum is not part of the hash.
        let mut cs = signed.clone();
        cs[0x84 + 20 + 64] ^= 1;
        verify_pe(&cs, &cert).unwrap();
        // Another key's certificate.
        let other = certificate(&RsaKey::generate(1024), "other", 1_780_000_000);
        assert!(verify_pe(&signed, &other).is_err());
    }

    #[test]
    fn base64_round_trip() {
        for len in 0..10 {
            let data: Vec<u8> = (0..len as u8).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(base64_decode(&base64_encode(&data)).unwrap(), data);
        }
    }
}
