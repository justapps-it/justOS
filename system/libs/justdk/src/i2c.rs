//! I²C: what the driver of an I²C controller learns from the kernel and
//! offers the drivers of the devices on its bus.
//!
//! The devices on a laptop's I²C buses (touchpads, touch screens, some
//! keyboards and sensors) are listed in the firmware's ACPI tables, not
//! found by the bus. The controller's driver asks the kernel for them with
//! `KernelApi::i2c_bus` and adds each to the kernel as a [`crate::BUS_I2C`]
//! device, named by what it is ([`I2cSlave::id`], `PNP0C50` for HID over
//! I²C). Its `DeviceInfo::interface` points at an [`I2cInterface`].

use crate::abi::Status;
use core::ffi::c_void;

/// The firmware's timing of one bus speed for a DesignWare controller
/// (its ACPI `SSCN`, `FMCN`, `FPCN`, `HSCN`): counts of the controller's
/// clock for SCL high and low, and the SDA hold time. All 0 when the
/// firmware does not say.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct I2cTiming {
    pub high: u16,
    pub low: u16,
    pub hold: u16,
    pub _pad: u16,
}

impl I2cTiming {
    pub fn is_set(&self) -> bool {
        self.high != 0 && self.low != 0
    }
}

/// What the firmware says about a controller.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct I2cBus {
    /// Standard (100 kHz), fast (400 kHz), fast plus (1 MHz), high speed.
    pub standard: I2cTiming,
    pub fast: I2cTiming,
    pub fast_plus: I2cTiming,
    pub high: I2cTiming,
}

/// `I2cSlave::flags`: 10-bit address.
pub const I2C_TEN_BIT: u16 = 1;
/// `I2cSlave::flags`: the device signals with an interrupt line of the
/// interrupt controller (`irq`).
pub const I2C_IRQ: u16 = 2;
/// `I2cSlave::flags`: the device signals on a pin of a GPIO controller
/// (`irq` is the pin). justOS does not route those yet: the device's
/// driver polls.
pub const I2C_GPIO_IRQ: u16 = 4;
/// `I2cSlave::flags`: the interrupt is level-triggered and active low.
pub const I2C_IRQ_LOW: u16 = 8;

/// `I2cSlave::hid_descriptor` when the device does not speak HID.
pub const NO_HID_DESCRIPTOR: u16 = 0xFFFF;

/// A device on an I²C bus, as the firmware describes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct I2cSlave {
    pub address: u16,
    pub flags: u16,
    /// The fastest clock the device takes, in Hz.
    pub speed_hz: u32,
    pub irq: u32,
    /// HID over I²C: the register that holds the HID descriptor (from the
    /// device's `_DSM`), or [`NO_HID_DESCRIPTOR`].
    pub hid_descriptor: u16,
    pub _pad: u16,
    /// What drivers match: "PNP0C50" for HID over I²C, the `_HID`
    /// otherwise. NUL-padded.
    pub id: [u8; 16],
    /// The device's own `_HID` ("ELAN0662", "SYNA2B5D"), NUL-padded.
    pub hardware_id: [u8; 16],
}

fn text(b: &[u8]) -> &str {
    let len = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..len]).unwrap_or("")
}

fn fill(dst: &mut [u8; 16], s: &str) {
    *dst = [0; 16];
    let n = s.len().min(15);
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);
}

impl I2cSlave {
    pub const fn empty() -> I2cSlave {
        I2cSlave { address: 0, flags: 0, speed_hz: 0, irq: 0, hid_descriptor: NO_HID_DESCRIPTOR, _pad: 0, id: [0; 16], hardware_id: [0; 16] }
    }

    pub fn id(&self) -> &str {
        text(&self.id)
    }

    pub fn hardware_id(&self) -> &str {
        text(&self.hardware_id)
    }

    pub fn set_id(&mut self, id: &str) {
        fill(&mut self.id, id);
    }

    pub fn set_hardware_id(&mut self, id: &str) {
        fill(&mut self.hardware_id, id);
    }
}

/// The id drivers of HID over I²C devices match.
pub const HID_OVER_I2C: &str = "PNP0C50";

/// One transaction with the device at `address`: writes `wlen` bytes from
/// `write`, then (with a repeated start) reads `rlen` bytes into `read`.
/// Either part may be empty. Returns `OK`, `E_IO` when the device did not
/// answer (no acknowledge) or `E_TIMEOUT`.
pub type I2cTransfer =
    unsafe extern "C" fn(ctx: *mut c_void, address: u16, flags: u16, write: *const u8, wlen: usize, read: *mut u8, rlen: usize) -> Status;

/// What a controller's driver offers the driver of a device on its bus.
#[repr(C)]
pub struct I2cInterface {
    pub ctx: *mut c_void,
    pub transfer: I2cTransfer,
    /// The device.
    pub slave: I2cSlave,
}

impl I2cInterface {
    /// A transaction with this interface's device (see [`I2cTransfer`]).
    pub fn transfer(&self, write: &[u8], read: &mut [u8]) -> Status {
        // SAFETY: the controller's own function and context, with valid
        // buffers of the lengths given.
        unsafe {
            (self.transfer)(self.ctx, self.slave.address, self.slave.flags, write.as_ptr(), write.len(), read.as_mut_ptr(), read.len())
        }
    }
}
