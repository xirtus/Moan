//! Native Rust ports of Mutable Instruments engines for SYMP and PMS.
//!
//! First engine: **Elements**, the modal voice. A bow, a blow (breath noise into a reed/tube
//! waveguide) and a strike exciter feed a bank of up to 64 band-pass modes whose spacing goes
//! from inharmonic (plates, bells) through harmonic (strings) to stretched (bars), with 8
//! banded waveguides for sustained bowing. The pickup position is a comb filter applied in the
//! frequency domain, and a slow LFO moves a second pickup for stereo.
//!
//! The port follows Emilie Gillet's `elements/dsp` and `stmlib/dsp` (MIT, see THIRD_PARTY.md),
//! with these changes:
//! - any sample rate (the hardware ran at 32 kHz; lookup tables are computed from their
//!   generator formulas at the host rate instead of stored),
//! - deterministic, per-voice random state instead of a global generator,
//! - the strike and blow sample players, which read recorded sample ROMs, are replaced by the
//!   mallet exciter and by granular playback of a generated noise table.
//!
//! `no_std` and allocation-free: every buffer is a fixed array inside the voice.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod elements;
pub mod engine;
pub mod stmlib;

pub use elements::{Patch, Voice};
pub use engine::{
    ElementsPreset, SympElementsEngine, ELEMENTS_PARAMS, ELEMENTS_PRESETS, ELEMENTS_VOICES,
};
