// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Freyja — a faithful, pure-Rust port of the Odin 2 synthesizer engine.
//!
//! Odin 2 is Copyright (C) 2020-2021 TheWaveWarden and licensed GPL-3.0-or-later
//! (https://github.com/TheWaveWarden/odin2). This port follows its DSP code closely so that
//! Odin's factory patches sound the same, with these changes:
//! - wavetables are rebuilt at the host sample rate from Fourier coefficients (extracted from
//!   Odin's 44.1 kHz table data) instead of being shipped as 35 MB of floats,
//! - random numbers come from a per-instance deterministic generator,
//! - no pointers between modules: modulation values are passed in explicitly.
//!
//! Audio-thread code never allocates. Building a [`tables::WtBank`] allocates and should be
//! done off the audio thread.

#![cfg_attr(not(feature = "std"), no_std)]
// Odin's literal constants (e.g. 0.693147) and index-heavy loops are kept to mirror its code.
#![allow(clippy::approx_constant, clippy::needless_range_loop, clippy::neg_multiply)]
extern crate alloc;

pub mod arp;
pub mod filters;
pub mod fx;
pub mod math;
pub mod modmatrix;
pub mod modsrc;
pub mod osc;
pub mod params;
pub mod patch;
pub mod presets;
#[cfg(feature = "symp")]
mod rack_controls;
#[cfg(feature = "symp")]
pub mod symp;
pub mod synth;
pub mod tables;
pub mod voice;
pub mod wt_maps;

pub use synth::{Freyja, MidiEvent};
#[cfg(feature = "symp")]
pub use symp::SympFreyjaEngine;
