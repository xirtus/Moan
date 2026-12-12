// SPDX-License-Identifier: GPL-3.0-or-later
//! # SYMP Riptide core
//!
//! Shared foundation of SYMP Riptide, a native pure-Rust synthesizer derived from **Surge XT**
//! and the Surge Synth Team's sst libraries. Surge XT is Copyright 2018-2026 the Surge Synth
//! Team and various authors, and 2004-2018 Claes Johanson / Vember Audio; it is licensed
//! GPL-3.0-or-later, and so is this port. See `crates/riptide/NOTICE.md`.
//!
//! Every DSP module crate (`symp-riptide-osc-*`, `-filters`, `-fx-*`, `-airwindows`) depends on
//! this crate only, and plugs in through the traits in [`osc`] and [`fx`].

#![cfg_attr(not(feature = "std"), no_std)]
#![allow(clippy::too_many_arguments, clippy::excessive_precision, clippy::needless_range_loop)]

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod util;
pub mod consts;
pub mod bb;
pub mod ctrltypes;
pub mod params;
pub mod storage;
pub mod wavetable;
pub mod ws_tables;
pub mod osc;
pub mod fx;
pub mod patchdata;
pub mod patch_xml;

pub use consts::*;
pub use ctrltypes::Ct;
pub use params::{FxParams, OscParams, PData, Parameter, ValType};
pub use storage::Storage;
