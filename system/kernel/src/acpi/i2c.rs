//! I²C buses the firmware describes: which controllers there are and what
//! sits on them (touchpads, touch screens), found in the AML namespace.
//!
//! A device on an I²C bus is an ACPI device whose `_CRS` has an
//! `I2cSerialBus` descriptor naming its controller. The controllers are
//! PCI functions (Intel LPSS, matched by `_ADR`) or ACPI devices with a
//! memory range (`INT33C2`, `80860F41`, `AMDI0010`, ...), which become
//! platform devices here. The controller's driver asks for its devices
//! with `KernelApi::i2c_bus`.

use crate::sync::IrqLock;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use justaml::resource::{self, Resource};
use justaml::{Interpreter, NodeId, Value};
use justdk::i2c::{I2cBus, I2cSlave, I2cTiming, HID_OVER_I2C, I2C_GPIO_IRQ, I2C_IRQ, I2C_IRQ_LOW, I2C_TEN_BIT, NO_HID_DESCRIPTOR};
use justdk::{DeviceInfo, Resource as DevResource, BUS_PCI, BUS_PLATFORM, RES_MEMORY};

/// ACPI ids of I²C controllers that are not PCI functions.
pub const CONTROLLER_IDS: [&str; 8] = ["INT33C2", "INT33C3", "INT3432", "INT3433", "80860F41", "808622C1", "AMDI0010", "AMD0010"];

/// The `_DSM` of HID over I²C, which gives the HID descriptor's register.
const HID_DSM: [u8; 16] = [0xF7, 0xF6, 0xDF, 0x3C, 0x67, 0x42, 0x55, 0x45, 0xAD, 0x05, 0xB3, 0x0A, 0x3D, 0x89, 0x38, 0xDE];

struct Controller {
    path: String,
    /// PCI function (device << 3 | function on bus 0), from `_ADR`.
    pci: Option<u32>,
    /// ACPI id and registers, when it is a platform device.
    platform: Option<(String, u64, u64)>,
    bus: I2cBus,
    slaves: Vec<I2cSlave>,
}

static CONTROLLERS: IrqLock<Vec<Controller>> = IrqLock::new(Vec::new());
static DONE: AtomicBool = AtomicBool::new(false);

fn integer(v: &Value) -> Option<u64> {
    match v {
        Value::Integer(i) => Some(*i),
        Value::Buffer(b) if !b.is_empty() => Some(b.iter().take(8).rev().fold(0, |a, &x| a << 8 | x as u64)),
        _ => None,
    }
}

fn crs<H: justaml::Handler>(aml: &mut Interpreter<H>, node: NodeId) -> Vec<Resource> {
    match aml.evaluate_child(node, "_CRS", &[]) {
        Ok(Some(v)) => v.as_buffer().map(resource::parse).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A timing package (`SSCN`: high count, low count, hold).
fn timing<H: justaml::Handler>(aml: &mut Interpreter<H>, node: NodeId, name: &str) -> I2cTiming {
    let Ok(Some(Value::Package(p))) = aml.evaluate_child(node, name, &[]) else { return I2cTiming::default() };
    let at = |i: usize| p.get(i).and_then(integer).unwrap_or(0) as u16;
    I2cTiming { high: at(0), low: at(1), hold: at(2), _pad: 0 }
}

/// Finds the I²C devices and their controllers. Runs on the AML task once
/// the namespace is ready.
pub fn discover<H: justaml::Handler>(aml: &mut Interpreter<H>) {
    let mut controllers: Vec<Controller> = Vec::new();
    for node in aml.find_devices(&[HID_OVER_I2C, "ACPI0C50"]) {
        if aml.status(node) & 1 == 0 {
            continue;
        }
        let res = crs(aml, node);
        let Some((address, speed_hz, ten_bit, path)) = res.iter().find_map(|r| match r {
            Resource::I2c { address, speed_hz, ten_bit, controller } => Some((*address, *speed_hz, *ten_bit, controller.clone())),
            _ => None,
        }) else {
            continue;
        };
        let mut slave = I2cSlave::empty();
        slave.address = address;
        slave.speed_hz = speed_hz;
        if ten_bit {
            slave.flags |= I2C_TEN_BIT;
        }
        for r in &res {
            match r {
                Resource::Irq { irqs, active_low, .. } if !irqs.is_empty() && slave.flags & (I2C_IRQ | I2C_GPIO_IRQ) == 0 => {
                    slave.irq = irqs[0];
                    slave.flags |= I2C_IRQ | if *active_low { I2C_IRQ_LOW } else { 0 };
                }
                Resource::GpioInt { pins, active_low, .. } if !pins.is_empty() && slave.flags & (I2C_IRQ | I2C_GPIO_IRQ) == 0 => {
                    slave.irq = pins[0] as u32;
                    slave.flags |= I2C_GPIO_IRQ | if *active_low { I2C_IRQ_LOW } else { 0 };
                }
                _ => {}
            }
        }
        // The device is switched on before its driver talks to it.
        if aml.child(node, "_PS0").is_some() {
            let _ = aml.evaluate_child(node, "_PS0", &[]);
        }
        let args = [Value::Buffer(HID_DSM.to_vec()), Value::Integer(1), Value::Integer(1), Value::Package(Vec::new())];
        slave.hid_descriptor = match aml.evaluate_child(node, "_DSM", &args) {
            Ok(Some(v)) => integer(&v).filter(|&r| r <= 0xFFFF).map(|r| r as u16).unwrap_or(NO_HID_DESCRIPTOR),
            _ => NO_HID_DESCRIPTOR,
        };
        let ids = aml.ids(node);
        slave.set_id(HID_OVER_I2C);
        slave.set_hardware_id(ids.first().map(String::as_str).unwrap_or(HID_OVER_I2C));
        crate::info!(
            "i2c",
            "{} ({}) at {:#x} on {path}, {} kHz, HID descriptor {:#x}{}",
            aml.path(node),
            slave.hardware_id(),
            address,
            speed_hz / 1000,
            slave.hid_descriptor,
            if slave.flags & I2C_GPIO_IRQ != 0 { ", GPIO interrupt" } else { "" }
        );
        let at = match controllers.iter().position(|c| c.path == path) {
            Some(i) => i,
            None => {
                let Some(cnode) = aml.find(&path) else {
                    crate::warn!("i2c", "{path}: no such controller");
                    continue;
                };
                controllers.push(controller(aml, cnode, path.clone()));
                controllers.len() - 1
            }
        };
        controllers[at].slaves.push(slave);
    }
    let mut platform = Vec::new();
    for (i, c) in controllers.iter().enumerate() {
        if let Some((hid, base, len)) = &c.platform {
            let mut info = DeviceInfo::empty();
            info.bus = BUS_PLATFORM;
            info.set_name(hid);
            info.location = i as u32 + 1;
            info.resources[0] = DevResource { kind: RES_MEMORY, flags: 0, base: *base, size: *len };
            platform.push(info);
        }
    }
    *CONTROLLERS.lock() = controllers;
    DONE.store(true, Ordering::Release);
    let mut fresh = false;
    for info in platform {
        fresh |= crate::dev::add(info, None).1;
    }
    if fresh {
        crate::driver::device_added();
    }
}

fn controller<H: justaml::Handler>(aml: &mut Interpreter<H>, node: NodeId, path: String) -> Controller {
    let ids = aml.ids(node);
    let platform = ids.iter().find(|i| CONTROLLER_IDS.contains(&i.as_str())).and_then(|hid| {
        let mem = crs(aml, node).into_iter().find_map(|r| match r {
            Resource::Memory { base, len, .. } if len > 0 => Some((base, len)),
            _ => None,
        })?;
        Some((hid.clone(), mem.0, mem.1))
    });
    let pci = if platform.is_none() {
        match aml.evaluate_child(node, "_ADR", &[]) {
            Ok(Some(v)) => integer(&v).map(|a| ((a >> 16) as u32 & 0x1F) << 3 | (a as u32 & 7)),
            _ => None,
        }
    } else {
        None
    };
    if aml.child(node, "_PS0").is_some() {
        let _ = aml.evaluate_child(node, "_PS0", &[]);
    }
    let bus = I2cBus {
        standard: timing(aml, node, "SSCN"),
        fast: timing(aml, node, "FMCN"),
        fast_plus: timing(aml, node, "FPCN"),
        high: timing(aml, node, "HSCN"),
    };
    Controller { path, pci, platform, bus, slaves: Vec::new() }
}

/// The bus a controller's driver drives: its timings and devices. `None`
/// while the firmware has not been read yet.
pub fn bus_of(info: &DeviceInfo) -> Option<Option<(I2cBus, Vec<I2cSlave>)>> {
    if !DONE.load(Ordering::Acquire) {
        return None;
    }
    let list = CONTROLLERS.lock();
    let c = match info.bus {
        // Controllers of LPSS are on the root bus.
        BUS_PCI if info.location >> 8 == 0 => list.iter().find(|c| c.pci == Some(info.location & 0xFF)),
        BUS_PLATFORM => list.get((info.location as usize).wrapping_sub(1)).filter(|c| c.platform.as_ref().is_some_and(|p| p.0 == info.name())),
        _ => None,
    };
    Some(c.map(|c| (c.bus, c.slaves.clone())))
}

/// What `i2c` lists in the shell: controllers and their devices.
pub fn summary() -> Vec<String> {
    let mut out = Vec::new();
    for c in CONTROLLERS.lock().iter() {
        let kind = match (&c.platform, c.pci) {
            (Some((hid, base, _)), _) => alloc::format!("{hid} at {base:#x}"),
            (None, Some(l)) => alloc::format!("pci 00:{:02x}.{}", l >> 3, l & 7),
            _ => String::from("?"),
        };
        out.push(alloc::format!("{} ({kind})", c.path));
        for s in &c.slaves {
            out.push(alloc::format!("  {:#04x} {} {} kHz", s.address, s.hardware_id(), s.speed_hz / 1000));
        }
    }
    out
}
