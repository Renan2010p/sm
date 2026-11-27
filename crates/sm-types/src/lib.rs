//! Base types of the port. `no_std`, no allocation, no `unsafe`.
//!
//! Replaces the C port's `#define x (*(uint16*)(g_ram+0x...))` macros with
//! typed descriptors ([`Var`], [`ArrVar`]) that only access memory through
//! [`Memory`], with *wrap* semantics identical to the hardware (no UB, no
//! out-of-bounds reads).
#![no_std]

pub mod lorom;
pub mod math;
pub mod ram;
pub mod vars;

pub use lorom::Addr24;
pub use ram::{ArrVar, Memory, RamValue, Region, Var};
