//! Stages 15 and 17: the baseband and the radio. The baseband's registers
//! sit at 0x10000 in the card's window; the radio's are reached through
//! the baseband, directly (addresses with bit 16) or over its serial
//! interface (SWSI). The tables come from the firmware file's elements
//! ([`rtw8852b_fw::phytbl`]); channel switching writes the few registers
//! rtw89 changes for a 20 MHz channel.
//!
//! Registers and sequences from the Linux rtw89 driver (phy.c, phy.h,
//! reg.h, rtw8852b_common.c, rtw8852b_rfk.c), Copyright(c) 2019-2022
//! Realtek Corporation, used under BSD-3-Clause; written again in Rust,
//! no code copied.

use crate::{bit, Chip, Fail};
use alloc::vec::Vec;
use rtw8852b_fw::phytbl::{self, BbOp};

/// The baseband's base in the window (cr_base of 802.11ax chips).
const BB: usize = 0x10000;
/// Direct radio register windows of path A and B (rf_base_addr).
const RF_BASE: [usize; 2] = [0xE000, 0xF000];
const RF_ADSEL: u32 = 1 << 16;
pub const RFREG_MASK: u32 = 0xFFFFF;

// SWSI (rtw89 R_SWSI_*_V1).
const SWSI_DATA: usize = 0x0370;
const SWSI_BIT_MASK: usize = 0x0374;
const SWSI_READ_ADDR: usize = 0x0378;
const SWSI_STATUS: usize = 0x174C;
const SWSI_W_BUSY: u32 = bit(24);
const SWSI_R_BUSY: u32 = bit(25);
const SWSI_RDONE: u32 = bit(26);

// Radio registers used by the channel switch.
const RR_CFGCH: u32 = 0x18;
const RR_CFGCH_V1: u32 = 0x10018;
const RR_LDO: u32 = 0xB1;
const RR_LPF: u32 = 0xB7;
const RR_LCKST: u32 = 0xCF;
const RR_LUTWA: u32 = 0x33;
const RR_LUTWD0: u32 = 0x3F;
const RR_LUTWE2: u32 = 0xEE;

fn shift(mask: u32) -> u32 {
    mask.trailing_zeros()
}

/// Microsecond pauses: the kernel's clock counts milliseconds, so short
/// pauses spin on the bus (a register read takes about a microsecond).
fn udelay(chip: &Chip, us: u32) {
    if us >= 1000 {
        justdrv::sleep_ms(us.div_ceil(1000) as u64);
    } else {
        for _ in 0..us.max(1) {
            let _ = chip.r32(0);
        }
    }
}

impl Chip {
    pub(crate) fn bb_r(&self, a: usize) -> u32 {
        self.r32(BB + a)
    }
    pub(crate) fn bb_w(&self, a: usize, v: u32) {
        self.w32(BB + a, v)
    }
    pub(crate) fn bb_mask(&self, a: usize, mask: u32, v: u32) {
        self.mask32(BB + a, mask, v)
    }
    fn bb_set(&self, a: usize, b: u32) {
        self.set32(BB + a, b)
    }

    fn swsi_wait(&self, busy: u32) -> bool {
        // 30 us in rtw89; a few hundred reads here.
        for _ in 0..300 {
            if self.bb_r(SWSI_STATUS) & busy == 0 {
                return true;
            }
        }
        false
    }

    /// rtw89_phy_read_rf_v1. u32::MAX when the serial interface is stuck.
    pub(crate) fn rf_r(&self, path: usize, addr: u32, mask: u32) -> u32 {
        if addr & RF_ADSEL != 0 {
            let a = RF_BASE[path] + ((addr as usize & 0xFF) << 2);
            return (self.bb_r(a) & mask) >> shift(mask);
        }
        if !self.swsi_wait(SWSI_W_BUSY | SWSI_R_BUSY) {
            return u32::MAX;
        }
        self.bb_mask(SWSI_READ_ADDR, 0x7FF, (path as u32) << 8 | (addr & 0xFF));
        udelay(self, 2);
        let mut done = false;
        for _ in 0..300 {
            if self.bb_r(SWSI_STATUS) & SWSI_RDONE != 0 {
                done = true;
                break;
            }
        }
        if !done {
            return u32::MAX;
        }
        (self.bb_r(SWSI_STATUS) & RFREG_MASK & mask) >> shift(mask)
    }

    /// rtw89_phy_write_rf_v1. False when the serial interface is stuck.
    pub(crate) fn rf_w(&self, path: usize, addr: u32, mask: u32, data: u32) -> bool {
        if addr & RF_ADSEL != 0 {
            let a = RF_BASE[path] + ((addr as usize & 0xFF) << 2);
            self.bb_mask(a, mask, data);
            udelay(self, 1);
            return true;
        }
        if !self.swsi_wait(SWSI_W_BUSY) {
            return false;
        }
        let mask_en = mask != RFREG_MASK;
        if mask_en {
            self.bb_mask(SWSI_BIT_MASK, RFREG_MASK, mask);
        }
        let v = ((data << shift(mask)) & RFREG_MASK) | (addr & 0xFF) << 20 | (path as u32 & 0x7) << 28 | (mask_en as u32) << 31;
        self.bb_w(SWSI_DATA, v);
        true
    }

    /// A baseband table: delays, skips and writes (rtw89_phy_config_bb_reg).
    fn bb_table(&self, regs: &[(u32, u32)]) -> usize {
        let mut n = 0;
        for &(a, d) in regs {
            match phytbl::bb_op(a, d) {
                BbOp::Delay(us) => udelay(self, us),
                BbOp::Skip => {}
                BbOp::Write(a, d) => {
                    self.bb_w(a as usize, d);
                    n += 1;
                }
            }
        }
        n
    }

    /// __rtw8852bx_bb_reset_all.
    pub(crate) fn bb_reset_all(&self) {
        self.bb_mask(0x1200, 0x7 << 28, 7);
        self.bb_mask(0x3200, 0x7 << 28, 7);
        udelay(self, 1);
        self.bb_mask(0x0704, bit(1), 1);
        self.bb_mask(0x0704, bit(1), 0);
        self.bb_mask(0x1200, 0x7 << 28, 0);
        self.bb_mask(0x3200, 0x7 << 28, 0);
        self.bb_mask(0x0704, bit(1), 1);
    }

    /// rtw89_phy_preinit_rf_nctl_ax: the IQK/DPK block's clock and reset,
    /// then wait until the NCTL block answers.
    fn nctl_preinit(&self) -> Result<(), Fail> {
        self.bb_set(0x0C60, 0x3);
        self.bb_set(0x0C6C, 0x1);
        self.bb_set(0x58AC, 0x0800_0000);
        self.bb_set(0x78AC, 0x0800_0000);
        self.bb_set(0x0C60, 0x2);
        self.bb_w(0x8000, 0x8);
        let start = justdrv::time_ms();
        loop {
            self.bb_w(0x8080, 0x4);
            udelay(self, 1);
            let v = self.bb_r(0x8080);
            if v == 0x4 {
                return Ok(());
            }
            if justdrv::time_ms() - start > 2 {
                return Err(Fail("the NCTL block to answer", v));
            }
        }
    }
}

/// What stage 15 loaded, for the log.
pub(crate) struct PhyInit {
    pub bb: usize,
    pub rf: [usize; 2],
    pub rf_h2c: [Vec<(u32, u32)>; 2],
    pub nctl: usize,
    pub rf_stuck: usize,
}

/// Stage 15: the baseband, radio A/B and NCTL tables of the board
/// (rfe, cv) out of the firmware file, in rtw89's order
/// (rtw89_phy_init_bb_reg, rtw89_phy_init_rf_reg, rtw89_phy_init_rf_nctl).
/// The gain table, the calibrations (DACK, RX DCK, IQK, DPK, TSSI) and the
/// transmit power tables are left out.
pub(crate) fn init(chip: &Chip, file: &[u8], rfe: u8, cv: u8) -> Result<PhyInit, &'static str> {
    let mut bb = None;
    let mut rf: [Option<Vec<(u32, u32)>>; 2] = [None, None];
    let mut nctl = None;
    for e in rtw8852b_fw::elements(file) {
        let Some(t) = phytbl::table(file, e.offset, e.size) else { continue };
        if t.aid != 0 {
            continue;
        }
        let slot = match e.id {
            phytbl::ELM_BB_REG => &mut bb,
            phytbl::ELM_RADIO_A | phytbl::ELM_RADIO_B if (t.path as usize) < 2 => &mut rf[t.path as usize],
            phytbl::ELM_RF_NCTL => &mut nctl,
            _ => continue,
        };
        if slot.is_none() {
            *slot = Some(phytbl::select(&t.regs, rfe, cv)?);
        }
    }
    let bb = bb.ok_or("no baseband table in the firmware file")?;
    let nctl = nctl.ok_or("no NCTL table in the firmware file")?;
    let [Some(rf_a), Some(rf_b)] = rf else { return Err("no radio table in the firmware file") };

    let mut out = PhyInit { bb: chip.bb_table(&bb), rf: [0; 2], rf_h2c: [Vec::new(), Vec::new()], nctl: 0, rf_stuck: 0 };
    chip.bb_reset_all();
    for (path, t) in [rf_a, rf_b].iter().enumerate() {
        for &(a, d) in t {
            if !chip.rf_w(path, a, RFREG_MASK, d) {
                out.rf_stuck += 1;
            }
            out.rf[path] += 1;
            if a >= 0x100 {
                out.rf_h2c[path].push((a, d));
            }
        }
    }
    if let Err(Fail(w, v)) = chip.nctl_preinit() {
        justdrv::warn!("stage 15: {w} timed out ({v:#010x}); the NCTL table is written anyway");
    }
    out.nctl = chip.bb_table(&nctl);
    // __rtw8852bx_bb_sethw: no sounding without an NDP.
    chip.bb_mask(0x0D7C, bit(1), 0);
    chip.bb_mask(0x2D7C, bit(1), 0);
    Ok(out)
}

impl Chip {
    /// __rtw8852bx_set_channel_bb for a 20 MHz channel on PHY 0 (the gain
    /// error and offset corrections from the efuse are left out).
    fn set_channel_bb(&self, ch: u8) {
        let is_2g = ch <= 14;
        if is_2g {
            let i = (ch.max(1) - 1) as usize;
            self.bb_mask(0x23B0, 0x7FFFF, phytbl::SCO_BARKER[i]);
            self.bb_mask(0x23B4, 0x7FFFF, phytbl::SCO_CCK[i]);
        }
        // ctrl_ch: band select of both paths, the SCO compensation, the
        // CCK transmit filter.
        self.bb_mask(0x4738, bit(17), is_2g as u32);
        self.bb_mask(0x4AA4, bit(17), is_2g as u32);
        self.bb_mask(0x49C0, 0x7F, phytbl::sco_mapping(ch));
        let fir: [u32; 8] = if ch == 14 {
            [0x3b13ff, 0x1c42de, 0xfdb0ad, 0xf60f6e, 0xfd8f92, 0x2d011, 0x1c02c, 0xfff00a]
        } else {
            [0x3d23ff, 0x29b354, 0xfc1c8, 0xfdb053, 0xf86f9a, 0xfaef92, 0xfe5fcc, 0xffdff5]
        };
        for (i, v) in fir.iter().enumerate() {
            self.bb_mask(0x2300 + i * 4, 0xFF_FFFF, *v);
        }
        // ctrl_bw, 20 MHz: no sub-band, primary channel 0, RF mode 3, the
        // ADC at 20 MHz on both paths.
        let rx_path = self.bb_r(0x49C4) & 0xF;
        self.bb_mask(0x49C0, 0x3 << 30, 0);
        self.bb_mask(0x49C4, 0x3 << 12, 0);
        self.bb_mask(0x49C4, 0xF << 8, 0);
        self.bb_mask(0x12AC, 0xFFF << 12, 0x333);
        self.bb_mask(0x32AC, 0xFFF << 12, 0x333);
        for (adc, wbadc) in [(0xC0EC, 0xC0E4), (0xC1EC, 0xC1E4)] {
            self.bb_mask(adc, 0x6000, 0);
            self.bb_mask(wbadc, 0x30, 2);
        }
        if rx_path == 1 {
            self.bb_mask(0x32AC, 0xFFF << 12, 0x111);
        } else if rx_path == 2 {
            self.bb_mask(0x12AC, 0xFFF << 12, 0x111);
        }
        // ctrl_cck_en.
        self.bb_mask(0x0700, bit(5), is_2g as u32);
        self.bb_mask(0x2344, bit(31), !is_2g as u32);
        if !is_2g {
            // No Bluetooth sharing at 5 GHz (8852B).
            for r in [0x4738, 0x4AA4] {
                self.bb_mask(r, bit(19), 0);
                self.bb_mask(r, bit(22), 0);
            }
            self.bb_mask(0x49C4, bit(14), 0);
            self.bb_mask(0x49C0, 0xF << 22, 0);
            self.bb_mask(0x4420, bit(31), 0);
            self.bb_mask(0x0C6C, bit(21), 0);
        }
        self.bb_mask(0x0734, 0xFF << 16, phytbl::chan_idx(ch));
        // 5m_mask off at 20 MHz.
        self.bb_mask(0x46F8, bit(12), 0);
        self.bb_mask(0x47B8, bit(12), 0);
        self.bb_mask(0x4440, bit(31), 0);
        self.bb_reset_all();
    }

    /// rtw8852b_set_channel_rf for a 20 MHz channel: RF 0x18 of both paths
    /// (path A through the LDO-held lock sequence), the lock state, the
    /// receive baseband filter. Returns false if path A's synthesizer did
    /// not report lock in time.
    fn set_channel_rf(&self, ch: u8) -> bool {
        let mut locked = true;
        for (path, dav) in [(0, true), (1, true), (0, false), (1, false)] {
            let reg = if dav { RR_CFGCH } else { RR_CFGCH_V1 };
            let old = self.rf_r(path, reg, RFREG_MASK);
            if old == u32::MAX {
                continue;
            }
            let v = phytbl::rf18(old, ch);
            if path == 0 && dav {
                let bak = self.rf_r(0, RR_LDO, RFREG_MASK);
                self.rf_w(0, RR_LDO, 0x7 << 6, 1);
                self.rf_w(0, RR_CFGCH, RFREG_MASK, v);
                let start = justdrv::time_ms();
                while self.rf_r(0, RR_LPF, bit(8)) != 0 {
                    if justdrv::time_ms() - start > 2 {
                        locked = false;
                        break;
                    }
                }
                self.rf_w(0, RR_LDO, RFREG_MASK, bak);
            } else {
                self.rf_w(path, reg, RFREG_MASK, v);
            }
            self.rf_w(path, RR_LCKST, bit(0), 0);
            self.rf_w(path, RR_LCKST, bit(0), 1);
        }
        for path in 0..2 {
            self.rf_w(path, RR_LUTWE2, bit(2), 1);
            self.rf_w(path, RR_LUTWA, 0x1F, 0x12);
            self.rf_w(path, RR_LUTWD0, 0x3F, 0x1B);
            self.rf_w(path, RR_LUTWE2, bit(2), 0);
        }
        locked
    }

    /// Stage 17 and every later tune: the MAC, the baseband and the radio
    /// for channel `ch`, with the scheduler's transmissions held meanwhile
    /// (rtw8852b_set_channel inside set_channel_help). Returns the radio's
    /// RF 0x18 of path A afterwards and whether its synthesizer locked.
    pub(crate) fn set_channel(&self, ch: u8) -> (u32, bool) {
        const CTN_TXEN: usize = 0xC348;
        let txen = self.r.read16(CTN_TXEN);
        self.r.write16(CTN_TXEN, 0);
        self.set_channel_mac(ch);
        self.set_channel_bb(ch);
        let locked = self.set_channel_rf(ch);
        self.r.write16(CTN_TXEN, txen);
        (self.rf_r(0, RR_CFGCH, RFREG_MASK), locked)
    }
}
