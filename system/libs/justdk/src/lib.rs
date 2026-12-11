//! justOS Development Kit: the contracts between the kernel and the code it runs.
//!
//! For drivers:
//!
//! * [`abi`] — the `#[repr(C)]` types a driver module and the kernel exchange.
//!   The kernel hands every module a [`abi::KernelApi`] table; the module
//!   answers with a [`abi::DriverInfo`]. Nothing else crosses the boundary, so
//!   a module built against ABI version N keeps working on any kernel that
//!   still accepts N.
//! * [`manifest`] — the text manifest of a driver: name, version and the
//!   hardware it drives. The kernel matches devices against manifests to
//!   install drivers automatically, without loading any code first.
//! * [`package`] — the `.jdp` driver package: header, manifest and module image.
//! * [`usb`] — what USB host controller drivers offer device drivers, and
//!   descriptor parsing.
//! * [`hid`] — HID report descriptors (keyboards, mice, tablets, touchpads).
//! * [`i2c`] — what I²C controller drivers offer the drivers of the
//!   touchpads and touch screens on their buses.
//!
//! For user programs:
//!
//! * [`syscall`] — system call numbers, error codes and key codes.
//! * [`wlbridge`] — how the Wayland compositor gives its windows to the
//!   desktop.
//!
//! The run-time support for driver modules (heap, panic handler, entry
//! point, hardware helpers) is the separate `justdrv` crate.
//!
//! The crate is `no_std` (with `alloc`) and has no dependencies, so the
//! kernel, the drivers and the host tools all share the same code.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod abi;
pub mod crc32;
pub mod hid;
pub mod i2c;
pub mod manifest;
pub mod package;
pub mod syscall;
pub mod wlbridge;
pub mod usb;
pub mod uvc;

pub use abi::*;
