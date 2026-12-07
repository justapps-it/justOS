//! Transmit: the transfer descriptors (TFDs) of the queues, the header of a
//! host command, the TX command that goes in front of an 802.11 frame, the
//! byte-count table the scheduler reads, and the rates.

/// A TFD: the number of buffers, then up to 25 buffers of {length u16,
/// address u64}, padded to 256 bytes.
pub const TFD_LEN: usize = 256;
pub const TFD_MAX_TBS: usize = 25;
/// The part of a command the card reads from the first buffer.
pub const FIRST_TB: usize = 20;
/// TX command flags.
pub const FLAG_CMD_RATE: u32 = 1 << 0;
pub const FLAG_ENCRYPT_DIS: u32 = 1 << 1;
pub const FLAG_HIGH_PRI: u32 = 1 << 2;
/// The TX command's length without the 802.11 header.
pub const fn tx_cmd_len(ax210: bool) -> usize {
    if ax210 { 28 } else { 20 }
}

/// Writes a TFD with the buffers `tbs` (address, length) into `tfd`.
pub fn tfd(tfd: &mut [u8], tbs: &[(u64, u16)]) {
    tfd[..TFD_LEN].fill(0);
    let n = tbs.len().min(TFD_MAX_TBS);
    tfd[0..2].copy_from_slice(&(n as u16).to_le_bytes());
    for (i, &(addr, len)) in tbs.iter().take(n).enumerate() {
        let at = 2 + i * 10;
        tfd[at..at + 2].copy_from_slice(&len.to_le_bytes());
        tfd[at + 2..at + 10].copy_from_slice(&addr.to_le_bytes());
    }
}

/// The wide command header (8 bytes): command, group, sequence (queue 0,
/// index), payload length, version.
pub fn cmd_header(group: u8, cmd: u8, index: u16, len: usize, version: u8) -> [u8; 8] {
    let seq = index & 0xFF;
    let l = (len as u16).to_le_bytes();
    let s = seq.to_le_bytes();
    [cmd, group, s[0], s[1], l[0], l[1], 0, version]
}

/// The short header of a TX command: command 0x1C, the queue and index as
/// the sequence.
pub fn tx_header(queue: u16, index: u16) -> [u8; 4] {
    let s = ((queue & 0x1F) << 8 | (index & 0xFF)).to_le_bytes();
    [0x1C, 0, s[0], s[1]]
}

/// Length of an 802.11 header (data, QoS data, management; 4-address
/// frames and HT control included).
pub fn hdr_len(frame: &[u8]) -> usize {
    if frame.len() < 2 {
        return 0;
    }
    let fc = u16::from_le_bytes([frame[0], frame[1]]);
    let ftype = (fc >> 2) & 3;
    let subtype = (fc >> 4) & 0xF;
    if ftype == 1 {
        // Control frames: only ACK/CTS are short; none are sent here.
        return 16;
    }
    let mut len = 24;
    if ftype == 2 {
        if fc & 0x0300 == 0x0300 {
            len += 6;
        }
        if subtype & 0x8 != 0 {
            len += 2;
            if fc & 0x8000 != 0 {
                len += 4;
            }
        }
    } else if fc & 0x8000 != 0 {
        len += 4;
    }
    len
}

/// The TX command (without its 4-byte header) for a frame whose 802.11
/// header is `hdr`, padded to 4 bytes as the card expects. The payload
/// follows in its own buffer.
pub fn tx_cmd(ax210: bool, frame_len: usize, hdr: &[u8], rate: u32, flags: u32) -> alloc::vec::Vec<u8> {
    let h = hdr.len();
    let mut offload = ((h / 2) as u32) << 8;
    if !h.is_multiple_of(4) {
        offload |= 1 << 13;
    }
    let base = tx_cmd_len(ax210);
    let mut b = alloc::vec![0u8; base + h.next_multiple_of(4)];
    b[0..2].copy_from_slice(&(frame_len as u16).to_le_bytes());
    if ax210 {
        b[2..4].copy_from_slice(&(flags as u16).to_le_bytes());
        b[4..8].copy_from_slice(&offload.to_le_bytes());
    } else {
        b[2..4].copy_from_slice(&(offload as u16).to_le_bytes());
        b[4..8].copy_from_slice(&flags.to_le_bytes());
    }
    b[16..20].copy_from_slice(&rate.to_le_bytes());
    b[base..base + h].copy_from_slice(hdr);
    b
}

/// The byte-count table entry for a frame of `len` bytes sent with
/// `num_tbs` buffers.
pub fn byte_count(ax210: bool, len: usize, num_tbs: usize) -> u16 {
    let chunks = (2 + num_tbs * 10).div_ceil(64) as u16 - 1;
    if ax210 { (len as u16 & 0x3FFF) | chunks << 14 } else { (len.div_ceil(4) as u16 & 0xFFF) | chunks << 12 }
}

/// Legacy rates: `rate_n_flags` (version 2, which TX command versions 9
/// and later speak) for CCK index 0-3 (1, 2, 5.5, 11 Mb/s) or OFDM index
/// 0-7 (6 to 54 Mb/s), on the antennas `ant` (bit 0 = A, bit 1 = B).
pub fn rate_cck(index: u32, ant: u8) -> u32 {
    (index & 3) | ((ant as u32) & 3) << 14
}
pub fn rate_ofdm(index: u32, ant: u8) -> u32 {
    (index & 7) | 1 << 8 | ((ant as u32) & 3) << 14
}

/// The first antenna of a mask (the one fixed-rate frames use).
pub fn first_antenna(mask: u8) -> u8 {
    if mask & 1 != 0 { 1 } else if mask & 2 != 0 { 2 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_lengths() {
        let mut qos = [0u8; 26];
        qos[0] = 0x88;
        assert_eq!(hdr_len(&qos), 26);
        assert_eq!(hdr_len(&[0x08, 0x00]), 24);
        assert_eq!(hdr_len(&[0x08, 0x03]), 30);
        assert_eq!(hdr_len(&[0x40, 0x00]), 24);
        assert_eq!(hdr_len(&[0xB0, 0x00]), 24);
    }

    #[test]
    fn tx_commands() {
        let hdr = [0x88u8; 26];
        let c = tx_cmd(false, 100, &hdr, 0x4104, FLAG_CMD_RATE | FLAG_ENCRYPT_DIS);
        assert_eq!(c.len(), 20 + 28);
        assert_eq!(u16::from_le_bytes([c[0], c[1]]), 100);
        assert_eq!(u16::from_le_bytes([c[2], c[3]]), 13 << 8 | 1 << 13);
        assert_eq!(u32::from_le_bytes(c[4..8].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(c[16..20].try_into().unwrap()), 0x4104);
        let c = tx_cmd(true, 100, &hdr[..24], 0, FLAG_ENCRYPT_DIS);
        assert_eq!(c.len(), 28 + 24);
        assert_eq!(u16::from_le_bytes([c[2], c[3]]), 2);
        assert_eq!(u32::from_le_bytes(c[4..8].try_into().unwrap()), 12 << 8);
    }

    #[test]
    fn tfds_and_counts() {
        let mut t = [0xFFu8; 256];
        tfd(&mut t, &[(0x1000, 20), (0x2000_0000_1234, 40)]);
        assert_eq!(u16::from_le_bytes([t[0], t[1]]), 2);
        assert_eq!(u16::from_le_bytes([t[12], t[13]]), 40);
        assert_eq!(u64::from_le_bytes(t[14..22].try_into().unwrap()), 0x2000_0000_1234);
        assert_eq!(t[22], 0);
        assert_eq!(byte_count(false, 101, 3), 26);
        assert_eq!(byte_count(true, 101, 3), 101);
        assert_eq!(byte_count(true, 101, 7), 101 | 1 << 14);
        assert_eq!(cmd_header(3, 8, 0x105, 52, 2), [8, 3, 5, 0, 52, 0, 0, 2]);
        assert_eq!(tx_header(4, 300), [0x1C, 0, 44, 4]);
        assert_eq!(rate_ofdm(4, 1), 0x4104);
    }
}
