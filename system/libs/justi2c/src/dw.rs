//! The Synopsys DesignWare I²C controller (`DW_apb_i2c`): the I²C buses
//! of Intel's chipsets (LPSS, from Haswell to Lunar Lake) and AMD's (ACPI
//! `AMDI0010`), where touchpads and touch screens sit.
//!
//! Driven by polling the FIFO levels and the raw interrupt status: the
//! controllers' interrupts are I/O APIC lines, and justOS's touchpad
//! driver polls anyway.

use crate::{Clock, Error};
use justdk::i2c::{I2cBus, I2cTiming};

pub const CON: usize = 0x00;
pub const TAR: usize = 0x04;
pub const DATA_CMD: usize = 0x10;
pub const SS_SCL_HCNT: usize = 0x14;
pub const SS_SCL_LCNT: usize = 0x18;
pub const FS_SCL_HCNT: usize = 0x1C;
pub const FS_SCL_LCNT: usize = 0x20;
pub const INTR_MASK: usize = 0x30;
pub const RAW_INTR_STAT: usize = 0x34;
pub const RX_TL: usize = 0x38;
pub const TX_TL: usize = 0x3C;
pub const CLR_INTR: usize = 0x40;
pub const CLR_TX_ABRT: usize = 0x54;
pub const CLR_STOP_DET: usize = 0x60;
pub const ENABLE: usize = 0x6C;
pub const STATUS: usize = 0x70;
pub const TXFLR: usize = 0x74;
pub const RXFLR: usize = 0x78;
pub const SDA_HOLD: usize = 0x7C;
pub const TX_ABRT_SOURCE: usize = 0x80;
pub const ENABLE_STATUS: usize = 0x9C;
pub const COMP_PARAM_1: usize = 0xF4;
pub const COMP_TYPE: usize = 0xFC;

/// `COMP_TYPE` of every DesignWare I²C controller ("DW" and 0x0140).
pub const DW_TYPE: u32 = 0x4457_0140;

const CON_MASTER: u32 = 1;
const CON_SPEED_STD: u32 = 1 << 1;
const CON_SPEED_FAST: u32 = 2 << 1;
const CON_10BIT_MASTER: u32 = 1 << 4;
const CON_RESTART_EN: u32 = 1 << 5;
const CON_SLAVE_DISABLE: u32 = 1 << 6;

const CMD_READ: u32 = 1 << 8;
const CMD_STOP: u32 = 1 << 9;
const CMD_RESTART: u32 = 1 << 10;

const INTR_TX_ABRT: u32 = 1 << 6;
const INTR_STOP_DET: u32 = 1 << 9;

const STATUS_ACTIVITY: u32 = 1;

/// `TX_ABRT_SOURCE` bits for an address nobody acknowledged.
const ABRT_ADDR_NOACK: u32 = 0b1111;

/// The controller's registers.
pub trait Regs {
    fn read(&self, offset: usize) -> u32;
    fn write(&self, offset: usize, value: u32);
}

/// Clock counts for one speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub high: u32,
    pub low: u32,
}

/// Counts of SCL high from the clock (kHz) and the times (ns), as the
/// controller's databook gives them.
fn high_count(clock_khz: u64, high_ns: u64, fall_ns: u64) -> u32 {
    let _ = fall_ns;
    ((clock_khz * high_ns + 500_000) / 1_000_000).saturating_sub(8).max(6) as u32
}

fn low_count(clock_khz: u64, low_ns: u64, fall_ns: u64) -> u32 {
    ((clock_khz * (low_ns + fall_ns) + 500_000) / 1_000_000).saturating_sub(1).max(8) as u32
}

/// The counts for standard mode (100 kHz) and fast mode (400 kHz) when
/// the firmware gives none.
pub fn default_counts(clock_khz: u32) -> (Counts, Counts) {
    let k = clock_khz as u64;
    let standard = Counts { high: high_count(k, 4000, 300), low: low_count(k, 4700, 300) };
    let fast = Counts { high: high_count(k, 600, 300), low: low_count(k, 1300, 300) };
    (standard, fast)
}

/// One DesignWare controller.
pub struct Dw<R: Regs, C: Clock> {
    pub regs: R,
    pub clock: C,
    tx_depth: u32,
    rx_depth: u32,
    con: u32,
    /// Whether transactions use fast mode.
    pub fast: bool,
    timeout_ms: u64,
}

impl<R: Regs, C: Clock> Dw<R, C> {
    /// Whether `regs` are a DesignWare I²C controller's.
    pub fn probe(regs: &R) -> bool {
        regs.read(COMP_TYPE) == DW_TYPE
    }

    /// Sets the controller up as the bus's master: fast mode (400 kHz)
    /// when every device takes it (`speed_hz`), standard mode otherwise.
    /// The firmware's timings in `bus` win over those computed from the
    /// controller's clock (`clock_khz`).
    pub fn new(regs: R, clock: C, clock_khz: u32, bus: &I2cBus, speed_hz: u32) -> Result<Self, Error> {
        if !Self::probe(&regs) {
            return Err(Error::Protocol);
        }
        let param = regs.read(COMP_PARAM_1);
        let (tx_depth, rx_depth) = if param == 0 || param == 0xFFFF_FFFF {
            (8, 8)
        } else {
            ((param >> 16 & 0xFF) + 1, (param >> 8 & 0xFF) + 1)
        };
        let mut dw = Dw { regs, clock, tx_depth, rx_depth, con: 0, fast: speed_hz >= 400_000, timeout_ms: 100 };
        dw.disable()?;
        let (std_default, fast_default) = default_counts(clock_khz);
        let pick = |t: &I2cTiming, d: Counts| if t.is_set() { (Counts { high: t.high as u32, low: t.low as u32 }, t.hold) } else { (d, 0) };
        let (std, std_hold) = pick(&bus.standard, std_default);
        let (fast, fast_hold) = pick(&bus.fast, fast_default);
        dw.regs.write(SS_SCL_HCNT, std.high);
        dw.regs.write(SS_SCL_LCNT, std.low);
        dw.regs.write(FS_SCL_HCNT, fast.high);
        dw.regs.write(FS_SCL_LCNT, fast.low);
        let hold = if dw.fast { fast_hold } else { std_hold };
        if hold != 0 {
            dw.regs.write(SDA_HOLD, hold as u32);
        } else if dw.regs.read(SDA_HOLD) & 0xFFFF == 0 {
            // 300 ns, what the databook asks for at least.
            dw.regs.write(SDA_HOLD, (clock_khz as u64 * 300 / 1_000_000) as u32 + 1);
        }
        dw.con = CON_MASTER | CON_SLAVE_DISABLE | CON_RESTART_EN | if dw.fast { CON_SPEED_FAST } else { CON_SPEED_STD };
        dw.regs.write(CON, dw.con);
        dw.regs.write(TX_TL, 0);
        dw.regs.write(RX_TL, 0);
        // Polled: no interrupts.
        dw.regs.write(INTR_MASK, 0);
        Ok(dw)
    }

    fn disable(&mut self) -> Result<(), Error> {
        self.regs.write(ENABLE, 0);
        let end = self.clock.now_ms() + 25;
        while self.regs.read(ENABLE_STATUS) & 1 != 0 {
            if self.clock.now_ms() > end {
                return Err(Error::Timeout);
            }
            self.clock.relax();
        }
        Ok(())
    }

    /// One transaction: writes `write`, then reads `read` after a repeated
    /// start; either may be empty (not both).
    pub fn transfer(&mut self, address: u16, ten_bit: bool, write: &[u8], read: &mut [u8]) -> Result<(), Error> {
        if write.is_empty() && read.is_empty() {
            return Ok(());
        }
        self.disable()?;
        self.regs.write(TAR, address as u32 & 0x3FF | if ten_bit { 1 << 12 } else { 0 });
        self.regs.write(CON, self.con | if ten_bit { CON_10BIT_MASTER } else { 0 });
        self.regs.read(CLR_INTR);
        self.regs.write(ENABLE, 1);
        let result = self.run(write, read);
        if result.is_err() {
            // What is left in the FIFOs goes with the controller.
            let _ = self.disable();
        }
        result
    }

    fn run(&mut self, write: &[u8], read: &mut [u8]) -> Result<(), Error> {
        let total = write.len() + read.len();
        let (mut sent, mut got) = (0usize, 0usize);
        let mut last_progress = self.clock.now_ms();
        loop {
            let raw = self.regs.read(RAW_INTR_STAT);
            if raw & INTR_TX_ABRT != 0 {
                let source = self.regs.read(TX_ABRT_SOURCE);
                self.regs.read(CLR_TX_ABRT);
                return Err(if source & ABRT_ADDR_NOACK != 0 { Error::NoAck } else { Error::Aborted(source) });
            }
            let mut progress = false;
            // Bytes that arrived.
            let mut waiting = self.regs.read(RXFLR) as usize;
            while waiting > 0 && got < read.len() {
                read[got] = self.regs.read(DATA_CMD) as u8;
                got += 1;
                waiting -= 1;
                progress = true;
            }
            // Commands, as far as the FIFOs take them: reads only as many
            // as the receive FIFO can hold.
            let mut room = self.tx_depth.saturating_sub(self.regs.read(TXFLR)) as usize;
            while room > 0 && sent < total {
                let in_flight = sent.saturating_sub(write.len()).saturating_sub(got);
                if sent >= write.len() && in_flight >= self.rx_depth as usize {
                    break;
                }
                let mut cmd = if sent < write.len() {
                    write[sent] as u32
                } else {
                    let first_read = sent == write.len() && !write.is_empty();
                    CMD_READ | if first_read { CMD_RESTART } else { 0 }
                };
                if sent + 1 == total {
                    cmd |= CMD_STOP;
                }
                self.regs.write(DATA_CMD, cmd);
                sent += 1;
                room -= 1;
                progress = true;
            }
            if sent == total && got == read.len() && raw & INTR_STOP_DET != 0 {
                self.regs.read(CLR_STOP_DET);
                break;
            }
            let now = self.clock.now_ms();
            if progress {
                last_progress = now;
            } else if now - last_progress > self.timeout_ms {
                return Err(Error::Timeout);
            } else {
                self.clock.relax();
            }
        }
        // The bus is free again once the controller is idle.
        let end = self.clock.now_ms() + 10;
        while self.regs.read(STATUS) & STATUS_ACTIVITY != 0 && self.clock.now_ms() < end {
            self.clock.relax();
        }
        Ok(())
    }
}
