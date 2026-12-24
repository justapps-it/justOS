//! The AR9003 family, whose registers, descriptors and calibration data are
//! laid out anew. Of its cards only the AR9485 is written.

pub mod board;
pub mod calib;
pub mod eeprom;
pub mod hw;
pub mod mac;
pub mod regs;
pub mod tables;
pub mod templates;

#[cfg(test)]
mod tests;

/// Bytes of BAR 0 the driver reaches: the analog registers are above the
/// first 64 KiB.
pub const WINDOW: usize = 0x20000;

/// The AR9485 boards, as PCI subsystem ids, that do not stand PCIe stopping
/// its PLL (`ATH9K_PCI_NO_PLL_PWRSAVE` in Linux).
pub const NO_PLL_POWERSAVE: [(u16, u16); 17] = [
    (0x1a3b, 0x2c97),
    (0x1a3b, 0x2100),
    (0x1c56, 0x4001),
    (0x11ad, 0x6627),
    (0x11ad, 0x6628),
    (0x105b, 0xe04e),
    (0x105b, 0xe04f),
    (0x144f, 0x7197),
    (0x1b9a, 0x2000),
    (0x1b9a, 0x2001),
    (0x1a3b, 0x1186),
    (0x1a3b, 0x1f86),
    (0x1a3b, 0x1195),
    (0x1a3b, 0x1f95),
    (0x1b9a, 0x1c00),
    (0x1b9a, 0x1c01),
    (0x1043, 0x850d),
];
