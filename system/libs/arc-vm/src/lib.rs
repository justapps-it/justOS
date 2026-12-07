//! # arc-vm
//!
//! The ArcScript runtime: a compact stack-based bytecode interpreter with
//! reference-counted values and a reactive declarative UI layer.
//!
//! ```no_run
//! use arcc_core::{compile_source, CompileOptions};
//! use arc_vm::Vm;
//!
//! let out = compile_source("demo.as", "print(\"hi\")\n", CompileOptions::DEBUG).unwrap();
//! let mut vm = Vm::new(out.program).unwrap();
//! vm.run_main().unwrap();
//! ```
//!
//! Without the default `std` feature the runtime needs only `core` and
//! `alloc`: the embedder supplies console ([`Host`]) and operating system
//! ([`System`]) and draws the views itself. justOS runs programs this way.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

/// What every module uses from `alloc` (and, without `std`, the float
/// functions), which `std` would bring in.
pub(crate) mod prelude {
    #[cfg(not(feature = "std"))]
    pub use crate::float::{F32Ext, F64Ext};
    pub use alloc::borrow::ToOwned;
    pub use alloc::boxed::Box;
    pub use alloc::format;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec;
    pub use alloc::vec::Vec;
}

mod builtins;
#[cfg_attr(feature = "std", allow(dead_code))]
pub mod float;
#[cfg(feature = "gui")]
pub mod gui;
#[cfg(feature = "std")]
pub mod launcher;
mod stdlib;
pub mod system;
pub mod theme;
pub mod ui;
pub mod value;
pub mod vm;

pub use system::System;
pub use ui::{ActionId, UiEvent, UiNode, UiValue};
pub use value::Value;
#[cfg(feature = "std")]
pub use vm::StdoutHost;
pub use vm::{Host, Limits, RuntimeError, Vm};
