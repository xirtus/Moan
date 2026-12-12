// SPDX-License-Identifier: GPL-3.0-or-later
//! EuropaRack module library.
//!
//! Faithful pure-Rust ports of open-source modules written for the Rack plugin format, renamed
//! into EuropaRack families. Each port keeps its upstream copyright and licence in the source
//! header and in [`registry::ModuleInfo::origin`].
//!
//! - [`rack`]: the per-sample module contract (ports with up to 16 poly channels, params, lights)
//!   with the same semantics as Rack's engine, so ported code can stay close to upstream.
//! - [`dsp`]: ports of Rack's `dsp` helpers (triggers, filters, minBLEP, ...).
//! - [`engine`]: patch engine with Cardinal or Rack 2 frame timing.
//! - [`host`]: host terminal modules (audio, macros, transport, notes).
//! - [`registry`]: every ported module with our name, family and upstream origin.

#![cfg_attr(not(feature = "std"), no_std)]
#![allow(clippy::needless_range_loop, clippy::excessive_precision, clippy::approx_constant)]
extern crate alloc;

pub mod atelier;
pub mod augur;
pub mod bogaudio;
pub mod breeze;
pub mod cipher;
pub mod core;
pub mod dsp;
pub mod engine;
pub mod griddle;
pub mod halo;
pub mod hive;
pub mod host;
pub mod host_midi;
pub mod host_map;
pub mod kiln;
pub mod lattice;
pub mod lumen;
pub mod mosaic;
pub mod mycel;
pub mod nimbus;
pub mod pasture;
pub mod prism;
pub mod quarry;
pub mod relic;
pub mod sierra;
pub mod rack;
pub mod strata;
pub mod summit;
pub mod tempo;
pub mod console;
pub mod tide;
pub mod registry;
pub mod vale;
pub mod valley;

#[cfg(feature = "import")]
pub mod import;
