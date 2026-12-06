//! The bodies of the firmware commands the driver sends after the
//! download (the H2C header comes from [`crate::desc::H2cSeq`]), and the
//! header of what the firmware sends back (C2H).
//!
//! Layouts from the Linux rtw89 driver (fw.c, fw.h, cam.c, cam.h, phy.c),
//! Copyright(c) 2019-2022 Realtek Corporation, used under BSD-3-Clause;
//! written again in Rust, no code copied.

use crate::desc::{field, get, CAT_MAC, CAT_OUTSRC};
use alloc::vec::Vec;

/// One command: category, class, function, whether the firmware should
/// say it is done, and the body.
pub struct Cmd {
    pub cat: u32,
    pub class: u32,
    pub func: u32,
    pub dack: bool,
    pub body: Vec<u8>,
}

fn words(w: &[u32]) -> Vec<u8> {
    let mut v = Vec::with_capacity(w.len() * 4);
    for x in w {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

// Classes and functions (fw.h).
pub const CL_MAC_ADDR_CAM_UPDATE: u32 = 6;
pub const FUNC_MAC_ADDR_CAM_UPD: u32 = 0;
pub const CL_MAC_FR_EXCHG: u32 = 5;
pub const FUNC_MAC_CCTLINFO_UD: u32 = 2;
pub const CL_MAC_MEDIA_RPT: u32 = 8;
pub const FUNC_MAC_JOININFO: u32 = 0;
pub const FUNC_MAC_FWROLE_MAINTAIN: u32 = 4;
pub const CL_OUTSRC_RF_REG_A: u32 = 8;
pub const CL_OUTSRC_RF_REG_B: u32 = 9;

/// Entries of a radio table the firmware gets a copy of, per command
/// (RTW89_H2C_RF_PAGE_SIZE), and at most this many commands per path.
pub const RF_PAGE_SIZE: usize = 500;
pub const RF_PAGE_NUM: usize = 3;

/// The radio table entries the firmware keeps (rtw89_phy_config_rf_reg_v1:
/// every register from 0x100 up), as rtw89_phy_rf_reg_h2c sends them:
/// one word per entry, the address in bits 27:20 and the value in 19:0,
/// at most [`RF_PAGE_SIZE`] per command.
pub fn rf_reg_pages(path: u32, regs: &[(u32, u32)]) -> Vec<Cmd> {
    let class = if path == 0 { CL_OUTSRC_RF_REG_A } else { CL_OUTSRC_RF_REG_B };
    regs.chunks(RF_PAGE_SIZE)
        .take(RF_PAGE_NUM)
        .enumerate()
        .map(|(page, c)| {
            let w: Vec<u32> = c.iter().map(|&(a, d)| (a << 20) | (d & 0xFFFFF)).collect();
            Cmd { cat: CAT_OUTSRC, class, func: page as u32, dack: false, body: words(&w) }
        })
        .collect()
}

/// The station role of a port (rtw89_fw_h2c_role_maintain, RTW89_ROLE_CREATE
/// of a client, wifi role STATION).
pub fn role_maintain(mac_id: u8, port: u8) -> Cmd {
    const SELF_ROLE_CLIENT: u32 = 0;
    const UPD_MODE_CREATE: u32 = 0;
    const WIFI_ROLE_STATION: u32 = 1;
    let w0 = field(mac_id as u32, 7, 0)
        | field(SELF_ROLE_CLIENT, 9, 8)
        | field(UPD_MODE_CREATE, 12, 10)
        | field(WIFI_ROLE_STATION, 16, 13)
        | field(0, 18, 17)
        | field(port as u32, 21, 19);
    Cmd { cat: CAT_MAC, class: CL_MAC_MEDIA_RPT, func: FUNC_MAC_FWROLE_MAINTAIN, dack: true, body: words(&[w0]) }
}

/// Net types (RTW89_NET_TYPE_*).
pub const NET_TYPE_NO_LINK: u32 = 0;
pub const NET_TYPE_INFRA: u32 = 2;

/// Joined or left (rtw89_fw_h2c_join_info): `connected` false is the
/// "dis_conn" the driver sends right after creating the role.
pub fn join_info(mac_id: u8, port: u8, connected: bool) -> Cmd {
    const WIFI_ROLE_STATION: u32 = 1;
    let net = if connected { NET_TYPE_INFRA } else { NET_TYPE_NO_LINK };
    let w0 = field(mac_id as u32, 7, 0)
        | (!connected as u32) << 8
        | field(port as u32, 23, 21)
        | field(net, 25, 24)
        | field(WIFI_ROLE_STATION, 29, 26);
    Cmd { cat: CAT_MAC, class: CL_MAC_MEDIA_RPT, func: FUNC_MAC_JOININFO, dack: true, body: words(&[w0]) }
}

/// The hash the address CAM keeps of an address (rtw89_cam_addr_hash,
/// mask start 0): every byte XORed.
pub fn addr_hash(a: &[u8; 6]) -> u8 {
    a.iter().fold(0, |h, b| h ^ b)
}

/// The address CAM entry of the station (rtw89_cam_fill_addr_cam_info and
/// rtw89_cam_fill_bssid_cam_info, version 0 as on the 8852B): entry 0,
/// `own` is the card's address, `bssid` the access point's (zero before a
/// link). The entry makes the MAC answer frames sent to `own` (ACKs).
pub fn addr_cam(own: &[u8; 6], bssid: &[u8; 6], linked: bool, mac_id: u8, port: u8) -> Cmd {
    const ADDR_CAM_ENT_SIZE: u32 = 0x40;
    const BSSID_CAM_ENT_SIZE: u32 = 0x08;
    let net = if linked { NET_TYPE_INFRA } else { NET_TYPE_NO_LINK };
    let tma = bssid;
    let mut w = [0u32; 15];
    w[1] = field(0, 7, 0) | field(0, 15, 8) | field(ADDR_CAM_ENT_SIZE, 23, 16);
    w[2] = 1 | field(net, 2, 1) | field(addr_hash(own) as u32, 23, 16) | field(addr_hash(tma) as u32, 31, 24);
    w[3] = field(0, 5, 0);
    w[4] = u32::from_le_bytes([own[0], own[1], own[2], own[3]]);
    w[5] = u32::from_le_bytes([own[4], own[5], tma[0], tma[1]]);
    w[6] = u32::from_le_bytes([tma[2], tma[3], tma[4], tma[5]]);
    w[8] = field(mac_id as u32, 7, 0) | field(port as u32, 10, 8) | field(port as u32, 13, 11);
    w[12] = field(0, 7, 0) | field(0, 15, 8) | field(BSSID_CAM_ENT_SIZE, 23, 16);
    w[13] = linked as u32 | field(0x3F, 7, 2) | field(bssid[0] as u32, 23, 16) | field(bssid[1] as u32, 31, 24);
    w[14] = u32::from_le_bytes([bssid[2], bssid[3], bssid[4], bssid[5]]);
    Cmd { cat: CAT_MAC, class: CL_MAC_ADDR_CAM_UPDATE, func: FUNC_MAC_ADDR_CAM_UPD, dack: true, body: words(&w) }
}

/// The default CMAC control table of a MAC id (rtw89_fw_h2c_default_cmac_tbl,
/// two transmit paths as the 8852B has): eight data words, each followed
/// eight words later by the mask of the fields set.
pub fn default_cmac_tbl(mac_id: u8) -> Cmd {
    let mut w = [0u32; 17];
    w[0] = field(mac_id as u32, 6, 0) | 1 << 7;
    // w1: MGQ_RPT_EN off.
    w[9] |= 1 << 21;
    // w5: TXPWR_MODE 0.
    w[13] |= field(0x7, 11, 9);
    // w6: both paths on, path A -> 0, path B -> 1, no antenna select.
    w[6] = field(3, 19, 16) | field(0, 21, 20) | field(1, 23, 22);
    w[14] |= field(0xF, 19, 16) | field(0xFF, 27, 20) | field(0xF, 31, 28);
    // w7: Doppler and power tolerance 0.
    w[15] |= field(0x3, 19, 18) | field(0xF, 27, 24);
    Cmd { cat: CAT_MAC, class: CL_MAC_FR_EXCHG, func: FUNC_MAC_CCTLINFO_UD, dack: true, body: words(&w) }
}

/// What the firmware sent (the C2H header, 8 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct C2h {
    pub cat: u32,
    pub class: u32,
    pub func: u32,
    pub len: usize,
}

pub const C2H_HDR_LEN: usize = 8;
/// The firmware's acknowledgements (class FW_INFO of category MAC, the
/// "done ack" function 1 and "receive ack" function 0).
pub const C2H_CL_FW_INFO: u32 = 0;
pub const C2H_FUNC_REC_ACK: u32 = 0;
pub const C2H_FUNC_DONE_ACK: u32 = 1;

pub fn c2h(p: &[u8]) -> Option<C2h> {
    if p.len() < C2H_HDR_LEN {
        return None;
    }
    let w0 = u32::from_le_bytes(p[0..4].try_into().ok()?);
    let w1 = u32::from_le_bytes(p[4..8].try_into().ok()?);
    Some(C2h { cat: get(w0, 1, 0), class: get(w0, 7, 2), func: get(w0, 15, 8), len: get(w1, 13, 0) as usize })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(c: &Cmd, i: usize) -> u32 {
        u32::from_le_bytes(c.body[i * 4..i * 4 + 4].try_into().unwrap())
    }

    #[test]
    fn rf_pages() {
        let regs: Vec<(u32, u32)> = (0..1100).map(|i| (0x100 + (i % 0xFF), i)).collect();
        let p = rf_reg_pages(1, &regs);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].body.len(), 2000);
        assert_eq!(p[2].body.len(), 400);
        assert_eq!((p[1].class, p[1].func, p[1].cat), (CL_OUTSRC_RF_REG_B, 1, CAT_OUTSRC));
        assert_eq!(w(&p[0], 0), 0x100 << 20);
        assert_eq!(w(&p[0], 1), (0x101 << 20) | 1);
    }

    #[test]
    fn roles() {
        let r = role_maintain(0, 0);
        assert_eq!(r.body.len(), 4);
        assert_eq!(w(&r, 0), 1 << 13);
        let j = join_info(0, 0, false);
        assert_eq!(w(&j, 0), 1 << 8 | 1 << 26);
        let j = join_info(3, 0, true);
        assert_eq!(w(&j, 0), 3 | 2 << 24 | 1 << 26);
    }

    #[test]
    fn cam() {
        let own = [0x00, 0xE0, 0x4C, 0x12, 0x34, 0x56];
        let ap = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
        let c = addr_cam(&own, &ap, true, 0, 0);
        assert_eq!(c.body.len(), 60);
        assert_eq!(w(&c, 1), 0x40 << 16);
        assert_eq!(w(&c, 2) & 7, 1 | 2 << 1);
        assert_eq!((w(&c, 2) >> 16) as u8, addr_hash(&own));
        assert_eq!(w(&c, 4), 0x124C_E000);
        assert_eq!(w(&c, 5), 0xBBAA_5634);
        assert_eq!(w(&c, 6), 0xFFEE_DDCC);
        assert_eq!(w(&c, 13), 1 | 0x3F << 2 | 0xAA << 16 | 0xBB << 24);
        assert_eq!(addr_hash(&[1, 2, 4, 8, 16, 32]), 63);
    }

    #[test]
    fn cmac() {
        let c = default_cmac_tbl(0);
        assert_eq!(c.body.len(), 68);
        assert_eq!(w(&c, 0), 1 << 7);
        assert_eq!(w(&c, 6), 3 << 16 | 1 << 22);
        assert_eq!(w(&c, 14), 0xFFFF_0000);
    }

    #[test]
    fn c2h_header() {
        let mut p = [0u8; 12];
        p[0..4].copy_from_slice(&(1u32 | 5 << 2 | 7 << 8).to_le_bytes());
        p[4..8].copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(c2h(&p), Some(C2h { cat: 1, class: 5, func: 7, len: 12 }));
        assert_eq!(c2h(&p[..4]), None);
    }
}
