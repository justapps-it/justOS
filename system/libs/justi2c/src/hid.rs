//! HID over I²C, Microsoft's protocol for the touchpads, touch screens and
//! keyboards inside laptops (ACPI `PNP0C50`): the device has a descriptor
//! register, given by the firmware, which names its other registers.
//!
//! A device raises an interrupt line when it has a report; justOS reads
//! the input register on a timer instead, and leaves out what the device
//! returns when it had nothing to say (an empty report, or the last one
//! again — the drivers recognize it by its scan time).

use crate::{Clock, Error};
use alloc::vec;
use alloc::vec::Vec;

/// One device on the bus: transactions with its address.
pub trait Bus {
    /// Writes `write`, then reads `read` after a repeated start; either may
    /// be empty.
    fn transfer(&mut self, write: &[u8], read: &mut [u8]) -> Result<(), Error>;
}

const OP_RESET: u8 = 1;
const OP_GET_REPORT: u8 = 2;
const OP_SET_REPORT: u8 = 3;
const OP_SET_POWER: u8 = 8;

/// Report types of the protocol's commands.
pub const TYPE_INPUT: u8 = 1;
pub const TYPE_OUTPUT: u8 = 2;
pub const TYPE_FEATURE: u8 = 3;

/// The HID descriptor: the device's registers and sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Descriptor {
    pub version: u16,
    pub report_desc_len: u16,
    pub report_desc_reg: u16,
    pub input_reg: u16,
    pub max_input_len: u16,
    pub output_reg: u16,
    pub max_output_len: u16,
    pub command_reg: u16,
    pub data_reg: u16,
    pub vendor: u16,
    pub product: u16,
    pub revision: u16,
}

impl Descriptor {
    pub const LEN: usize = 30;

    pub fn parse(b: &[u8]) -> Result<Descriptor, Error> {
        if b.len() < Self::LEN {
            return Err(Error::Protocol);
        }
        let w = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        if w(0) as usize != Self::LEN || w(2) != 0x0100 {
            return Err(Error::Protocol);
        }
        let d = Descriptor {
            version: w(2),
            report_desc_len: w(4),
            report_desc_reg: w(6),
            input_reg: w(8),
            max_input_len: w(10),
            output_reg: w(12),
            max_output_len: w(14),
            command_reg: w(16),
            data_reg: w(18),
            vendor: w(20),
            product: w(22),
            revision: w(24),
        };
        if d.report_desc_len == 0 || d.max_input_len < 2 {
            return Err(Error::Protocol);
        }
        Ok(d)
    }
}

/// A device that speaks HID over I²C.
pub struct HidI2c<B: Bus> {
    pub bus: B,
    pub desc: Descriptor,
    /// The report descriptor.
    pub report_desc: Vec<u8>,
    input: Vec<u8>,
}

impl<B: Bus> HidI2c<B> {
    /// Reads the HID descriptor at `desc_reg`, wakes the device, resets it
    /// and reads its report descriptor.
    pub fn open(mut bus: B, desc_reg: u16, clock: &impl Clock) -> Result<Self, Error> {
        let mut raw = [0u8; Descriptor::LEN];
        bus.transfer(&desc_reg.to_le_bytes(), &mut raw)?;
        let desc = Descriptor::parse(&raw)?;
        let mut dev = HidI2c { bus, desc, report_desc: Vec::new(), input: vec![0; desc.max_input_len as usize] };
        // Some devices miss the first command after power-up.
        if dev.set_power(true).is_err() {
            clock.sleep_ms(1);
            dev.set_power(true)?;
        }
        dev.reset(clock)?;
        let mut rd = vec![0u8; desc.report_desc_len as usize];
        dev.bus.transfer(&desc.report_desc_reg.to_le_bytes(), &mut rd)?;
        dev.report_desc = rd;
        Ok(dev)
    }

    /// The bytes of a command to the command register: the register, the
    /// opcode with report type and id (id 15 and up in an extra byte).
    fn command(&self, op: u8, kind: u8, id: u8, low: Option<u8>) -> Vec<u8> {
        let mut c = Vec::with_capacity(8);
        c.extend_from_slice(&self.desc.command_reg.to_le_bytes());
        let low = low.unwrap_or(kind << 4 | id.min(15));
        c.push(low);
        c.push(op);
        if low & 0xF == 15 && low != 0 && op != OP_SET_POWER && op != OP_RESET {
            c.push(id);
        }
        c
    }

    pub fn set_power(&mut self, on: bool) -> Result<(), Error> {
        let c = self.command(OP_SET_POWER, 0, 0, Some(if on { 0 } else { 1 }));
        self.bus.transfer(&c, &mut [])
    }

    /// Resets the device: it answers with an empty input report, which is
    /// read here (and not waited for long when it never comes).
    pub fn reset(&mut self, clock: &impl Clock) -> Result<(), Error> {
        let c = self.command(OP_RESET, 0, 0, Some(0));
        self.bus.transfer(&c, &mut [])?;
        let end = clock.now_ms() + 300;
        clock.sleep_ms(5);
        let mut len = [0u8; 2];
        while clock.now_ms() < end {
            // The answer is two zero bytes of length.
            if self.bus.transfer(&[], &mut len).is_ok() && len == [0, 0] {
                return Ok(());
            }
            clock.sleep_ms(10);
        }
        Ok(())
    }

    /// SET_REPORT: `data` is the report without its id.
    pub fn set_report(&mut self, kind: u8, id: u8, data: &[u8]) -> Result<(), Error> {
        let mut c = self.command(OP_SET_REPORT, kind, id, None);
        c.extend_from_slice(&self.desc.data_reg.to_le_bytes());
        let with_id = id != 0;
        let len = 2 + with_id as usize + data.len();
        c.extend_from_slice(&(len as u16).to_le_bytes());
        if with_id {
            c.push(id);
        }
        c.extend_from_slice(data);
        self.bus.transfer(&c, &mut [])
    }

    /// GET_REPORT: the report without its length and id.
    pub fn get_report(&mut self, kind: u8, id: u8, len: usize) -> Result<Vec<u8>, Error> {
        let mut c = self.command(OP_GET_REPORT, kind, id, None);
        c.extend_from_slice(&self.desc.data_reg.to_le_bytes());
        let skip = 2 + (id != 0) as usize;
        let mut buf = vec![0u8; skip + len];
        self.bus.transfer(&c, &mut buf)?;
        let n = (u16::from_le_bytes([buf[0], buf[1]]) as usize).clamp(skip, buf.len());
        Ok(buf[skip..n].to_vec())
    }

    /// Reads the input register: a report (with its id, when the device
    /// uses ids), or `None` when there is none.
    pub fn read_input(&mut self) -> Result<Option<&[u8]>, Error> {
        let mut buf = core::mem::take(&mut self.input);
        let r = self.bus.transfer(&[], &mut buf);
        self.input = buf;
        r?;
        let n = u16::from_le_bytes([self.input[0], self.input[1]]) as usize;
        if n <= 2 || n == 0xFFFF {
            return Ok(None);
        }
        let n = n.min(self.input.len());
        Ok(Some(&self.input[2..n]))
    }
}
