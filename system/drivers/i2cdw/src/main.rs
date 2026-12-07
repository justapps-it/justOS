//! DesignWare I²C controllers: the buses of Intel's LPSS (PCI functions
//! from Skylake on, ACPI devices before) and of AMD's chipsets.
//!
//! The controller is driven by polling (`justi2c::dw`). The devices on the
//! bus come from the firmware through `i2c_bus`; each becomes a child
//! device (`i2c <id>`) whose driver talks to it through an
//! `I2cInterface`.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::c_void;
use justdrv::i2c::{I2cBus, I2cInterface, I2cSlave, I2C_TEN_BIT};
use justdrv::{DeviceInfo, IrqLock, Mmio, Mutex, Pci, Status, BUS_I2C, BUS_PCI, E_BUSY, E_IO, E_NODEV, E_TIMEOUT, OK, RES_MEMORY};
use justi2c::dw::{Dw, Regs};
use justi2c::{Clock, Error};

justdrv::driver! {
    name: "i2cdw",
    version: "1.0.0",
    probe: probe,
    remove: remove,
}

/// LPSS's private registers, after the controller's.
const LPSS_RESETS: usize = 0x204;
const LPSS_RESETS_OUT: u32 = 0x7; // function and DMA out of reset

struct Window(Mmio);

impl Regs for Window {
    fn read(&self, off: usize) -> u32 {
        self.0.read32(off)
    }
    fn write(&self, off: usize, v: u32) {
        self.0.write32(off, v)
    }
}

struct Time;

impl Clock for Time {
    fn now_ms(&self) -> u64 {
        justdrv::time_ms()
    }
    fn relax(&self) {
        justdrv::yield_now();
    }
    fn sleep_ms(&self, ms: u64) {
        justdrv::sleep_ms(ms);
    }
}

/// A controller: its registers until set up, then the bus.
struct Controller {
    device: u32,
    regs: Mmio,
    clock_khz: u32,
    dw: Mutex<Option<Dw<Window, Time>>>,
    children: IrqLock<Vec<u32>>,
}

static CONTROLLERS: IrqLock<Vec<(u32, usize)>> = IrqLock::new(Vec::new());

unsafe extern "C" fn transfer(ctx: *mut c_void, address: u16, flags: u16, write: *const u8, wlen: usize, read: *mut u8, rlen: usize) -> Status {
    // SAFETY: the Controller this driver gave as the interface's context;
    // never freed.
    let c = unsafe { &*(ctx as *const Controller) };
    // SAFETY: the caller passes buffers of the lengths given.
    let (w, r) = unsafe {
        (
            if wlen == 0 { &[][..] } else { core::slice::from_raw_parts(write, wlen) },
            if rlen == 0 { &mut [][..] } else { core::slice::from_raw_parts_mut(read, rlen) },
        )
    };
    let mut dw = c.dw.lock();
    let Some(dw) = dw.as_mut() else { return E_NODEV };
    match dw.transfer(address, flags & I2C_TEN_BIT != 0, w, r) {
        Ok(()) => OK,
        Err(Error::Timeout) => E_TIMEOUT,
        Err(_) => E_IO,
    }
}

/// The controller's input clock, for timings the firmware does not give.
fn clock_khz(dev: &DeviceInfo) -> u32 {
    if dev.bus != BUS_PCI {
        return match dev.name() {
            "AMDI0010" => 150_000,
            "AMD0010" => 133_000,
            _ => 100_000,
        };
    }
    match dev.device {
        // Broxton, Apollo Lake, Gemini Lake.
        0x5AAC..=0x5ABA | 0x1AAC..=0x1ABA | 0x31AC..=0x31BA => 133_000,
        // Skylake and Kaby Lake (Sunrise Point, Union Point).
        0x9D60..=0x9D65 | 0xA160..=0xA166 | 0xA2E0..=0xA2E3 => 120_000,
        // Cannon Lake and everything after.
        _ => 216_000,
    }
}

fn probe(dev: &DeviceInfo) -> Status {
    let bar = if dev.bus == BUS_PCI {
        // LPSS: Intel only (other 0C:80 functions are not I²C).
        if dev.vendor != 0x8086 {
            return E_NODEV;
        }
        dev.resources[0]
    } else {
        dev.resources[0]
    };
    if bar.kind != RES_MEMORY || bar.base == 0 {
        return E_NODEV;
    }
    if dev.bus == BUS_PCI {
        Pci(dev.id).enable(false, true, true);
    }
    let size = (bar.size as usize).clamp(0x100, 0x1000);
    let Some(regs) = Mmio::map(bar.base, size) else { return E_NODEV };
    if dev.bus == BUS_PCI && size >= 0x208 {
        regs.write32(LPSS_RESETS, 0);
        justdrv::sleep_ms(1);
        regs.write32(LPSS_RESETS, LPSS_RESETS_OUT);
    }
    if !Dw::<Window, Time>::probe(&Window(regs)) {
        // Some other LPSS function (SPI, UART).
        return E_NODEV;
    }
    let c: &'static Controller = Box::leak(Box::new(Controller {
        device: dev.id,
        regs,
        clock_khz: clock_khz(dev),
        dw: Mutex::new(None),
        children: IrqLock::new(Vec::new()),
    }));
    CONTROLLERS.lock().push((dev.id, c as *const Controller as usize));
    let mut bus = I2cBus::default();
    match justdrv::i2c_bus(dev.id, &mut bus, &mut []) {
        // The firmware's tables are still being read: wait for them.
        E_BUSY => {
            justdrv::spawn("i2cdw", later, c as *const Controller as *mut c_void);
        }
        n if n > 0 => start(c),
        _ => justdrv::debug!("no devices on this bus"),
    }
    OK
}

unsafe extern "C" fn later(ctx: *mut c_void) {
    // SAFETY: a leaked Controller.
    let c = unsafe { &*(ctx as *const Controller) };
    for _ in 0..600 {
        justdrv::sleep_ms(100);
        match justdrv::i2c_bus(c.device, &mut I2cBus::default(), &mut []) {
            E_BUSY => continue,
            n if n > 0 => return start(c),
            _ => return,
        }
    }
}

/// Sets the bus up and adds its devices.
fn start(c: &'static Controller) {
    let mut bus = I2cBus::default();
    let mut slaves = [I2cSlave::empty(); 16];
    let n = justdrv::i2c_bus(c.device, &mut bus, &mut slaves);
    if n <= 0 {
        return;
    }
    let slaves = &slaves[..(n as usize).min(16)];
    // The slowest device sets the pace.
    let speed = slaves.iter().map(|s| if s.speed_hz == 0 { 100_000 } else { s.speed_hz }).min().unwrap_or(100_000);
    let dw = match Dw::new(Window(c.regs), Time, c.clock_khz, &bus, speed) {
        Ok(d) => d,
        Err(e) => {
            justdrv::warn!("controller does not start: {e:?}");
            return;
        }
    };
    *c.dw.lock() = Some(dw);
    justdrv::info!("{} kHz, {} device(s)", if speed >= 400_000 { 400 } else { 100 }, slaves.len());
    for s in slaves {
        let iface: &'static I2cInterface =
            Box::leak(Box::new(I2cInterface { ctx: c as *const Controller as *mut c_void, transfer, slave: *s }));
        let mut info = DeviceInfo::empty();
        info.bus = BUS_I2C;
        info.set_name(s.id());
        info.location = s.address as u32;
        info.interface = iface as *const I2cInterface as u64;
        let what = alloc::format!("{} (I2C {:#04x})", s.hardware_id(), s.address);
        let id = justdrv::device_add(c.device, &info, &what, 0);
        if id > 0 {
            c.children.lock().push(id as u32);
        }
    }
}

fn remove(device: u32) {
    let Some(ptr) = CONTROLLERS.lock().iter().find(|(d, _)| *d == device).map(|(_, p)| *p) else { return };
    // SAFETY: a leaked Controller.
    let c = unsafe { &*(ptr as *const Controller) };
    let children = core::mem::take(&mut *c.children.lock());
    for id in children {
        justdrv::device_remove(id);
    }
    *c.dw.lock() = None;
    CONTROLLERS.lock().retain(|(d, _)| *d != device);
}
