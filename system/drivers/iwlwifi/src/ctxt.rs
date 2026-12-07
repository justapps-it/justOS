//! The context information: what the card's boot ROM reads to find the
//! firmware sections, the receive ring and the command queue. The 22000
//! chips read one structure (`gen2`); the AX210 ones read a small one that
//! points at the "peripheral scratch" (`prph_scratch`, which also carries
//! the PNVM) and at the "peripheral info" page (`gen3`).

use alloc::vec;
use alloc::vec::Vec;

/// Sizes of the structures.
pub const GEN2_LEN: usize = 1792;
pub const PRPH_SCRATCH_LEN: usize = 1660;
pub const GEN3_LEN: usize = 104;
/// The PNVM fields of the peripheral scratch.
pub const PRPH_SCRATCH_PNVM_BASE: usize = 16;
pub const PRPH_SCRATCH_PNVM_SIZE: usize = 24;
/// Where the transmit-ring tail and completion-ring tail index arrays
/// live in the peripheral info page.
pub const PRPH_INFO_TR_TAIL: u64 = 2048;
pub const PRPH_INFO_CR_TAIL: u64 = 3072;

/// The DMA addresses of the firmware's sections, as `Ucode::split` lists
/// them.
#[derive(Default)]
pub struct Dram {
    pub lmac: Vec<u64>,
    pub umac: Vec<u64>,
    pub paging: Vec<u64>,
}

/// The rings the boot ROM is told about.
pub struct Rings {
    /// Free receive buffer descriptors.
    pub rx_free: u64,
    /// Used (completed) receive descriptors.
    pub rx_used: u64,
    /// The receive status the card writes (closed index).
    pub rx_status: u64,
    /// Receive descriptors: a power of two, 8 to 4096.
    pub rx_count: u32,
    /// The command queue's TFDs.
    pub cmd_queue: u64,
    /// Its entries: a power of two, at least 16.
    pub cmd_count: u32,
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}
fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// The DRAM map: 64 UMAC, 64 LMAC, 64 paging addresses.
fn dram(b: &mut [u8], at: usize, d: &Dram) {
    for (i, &a) in d.umac.iter().enumerate().take(64) {
        put64(b, at + i * 8, a);
    }
    for (i, &a) in d.lmac.iter().enumerate().take(64) {
        put64(b, at + 512 + i * 8, a);
    }
    for (i, &a) in d.paging.iter().enumerate().take(64) {
        put64(b, at + 1024 + i * 8, a);
    }
}

fn log2(n: u32) -> u32 {
    31 - n.leading_zeros()
}

/// The 22000 context information (`iwl_context_info`), for receive
/// buffers of 4 KiB.
pub fn gen2(hw_rev: u32, r: &Rings, d: &Dram) -> Vec<u8> {
    let mut b = vec![0u8; GEN2_LEN];
    put16(&mut b, 0, hw_rev as u16);
    put16(&mut b, 2, 0);
    put16(&mut b, 4, (GEN2_LEN / 4) as u16);
    // Long TFD format, the receive ring's size, 4 KiB buffers.
    let flags = 1 << 8 | (log2(r.rx_count) & 0xF) << 4 | 4 << 9;
    put32(&mut b, 8, flags);
    put64(&mut b, 24, r.rx_free);
    put64(&mut b, 32, r.rx_used);
    put64(&mut b, 40, r.rx_status);
    put64(&mut b, 48, r.cmd_queue);
    b[56] = (log2(r.cmd_count) - 3) as u8;
    dram(&mut b, 192, d);
    b
}

/// The AX210 peripheral scratch (`iwl_prph_scratch`): 4 KiB receive
/// buffers, 256-byte TFDs. The PNVM is filled in after ALIVE.
pub fn prph_scratch(hw_rev: u32, rx_free: u64, d: &Dram) -> Vec<u8> {
    let mut b = vec![0u8; PRPH_SCRATCH_LEN];
    put16(&mut b, 0, hw_rev as u16);
    put16(&mut b, 4, (PRPH_SCRATCH_LEN / 4) as u16);
    // RB_SIZE_4K, MTR_MODE, MTR_FORMAT 256 B.
    put32(&mut b, 8, 1 << 16 | 1 << 17 | 3 << 18);
    put64(&mut b, 48, rx_free);
    dram(&mut b, 124, d);
    b
}

/// The AX210 context information (`iwl_context_info_gen3`).
pub fn gen3(r: &Rings, prph_info: u64, prph_scratch: u64) -> Vec<u8> {
    let mut b = vec![0u8; GEN3_LEN];
    put64(&mut b, 8, prph_info);
    put64(&mut b, 16, r.rx_status);
    put64(&mut b, 24, prph_info + PRPH_INFO_TR_TAIL);
    put64(&mut b, 32, prph_info + PRPH_INFO_CR_TAIL);
    put64(&mut b, 52, r.cmd_queue);
    put64(&mut b, 60, r.rx_used);
    put16(&mut b, 68, (log2(r.cmd_count) - 3) as u16);
    put16(&mut b, 70, log2(r.rx_count) as u16);
    put64(&mut b, 88, prph_scratch);
    put32(&mut b, 96, PRPH_SCRATCH_LEN as u32);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rings() -> Rings {
        Rings { rx_free: 0x1000, rx_used: 0x2000, rx_status: 0x3000, rx_count: 512, cmd_queue: 0x4000, cmd_count: 256 }
    }

    #[test]
    fn gen2_layout() {
        let d = Dram { lmac: vec![0xA0], umac: vec![0xB0, 0xB8], paging: vec![0xC0] };
        let b = gen2(0x341, &rings(), &d);
        assert_eq!(u16::from_le_bytes([b[0], b[1]]), 0x341);
        assert_eq!(u16::from_le_bytes([b[4], b[5]]), 448);
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 0x100 | 9 << 4 | 4 << 9);
        assert_eq!(u64::from_le_bytes(b[48..56].try_into().unwrap()), 0x4000);
        assert_eq!(b[56], 5);
        assert_eq!(u64::from_le_bytes(b[192..200].try_into().unwrap()), 0xB0);
        assert_eq!(u64::from_le_bytes(b[200..208].try_into().unwrap()), 0xB8);
        assert_eq!(u64::from_le_bytes(b[704..712].try_into().unwrap()), 0xA0);
        assert_eq!(u64::from_le_bytes(b[1216..1224].try_into().unwrap()), 0xC0);
    }

    #[test]
    fn gen3_layout() {
        let s = prph_scratch(0x370, 0x1000, &Dram { lmac: vec![1], umac: vec![2], paging: vec![] });
        assert_eq!(u32::from_le_bytes(s[8..12].try_into().unwrap()), 0xF0000);
        assert_eq!(u64::from_le_bytes(s[124..132].try_into().unwrap()), 2);
        assert_eq!(u64::from_le_bytes(s[636..644].try_into().unwrap()), 1);
        let g = gen3(&rings(), 0x10000, 0x20000);
        assert_eq!(u64::from_le_bytes(g[24..32].try_into().unwrap()), 0x10800);
        assert_eq!(u64::from_le_bytes(g[60..68].try_into().unwrap()), 0x2000);
        assert_eq!(u16::from_le_bytes([g[68], g[69]]), 5);
        assert_eq!(u16::from_le_bytes([g[70], g[71]]), 9);
        assert_eq!(u32::from_le_bytes(g[96..100].try_into().unwrap()), 1660);
    }
}
