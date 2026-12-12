// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `osc-a` module. Rust port of Surge XT code (Copyright 2018-2026 the Surge Synth
//! Team and various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later.
//!
//! Oscillators: [`ClassicOscillator`], [`ModernOscillator`], [`WavetableOscillator`],
//! [`WindowOscillator`], [`AudioInputOscillator`].
#![cfg_attr(not(feature = "std"), no_std)]
#![allow(
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop
)]
extern crate alloc;

pub mod audio_input;
mod blit;
pub mod classic;
pub mod local_bb;
pub mod modern;
pub mod wavetable;
pub mod window;

#[cfg(test)]
mod tests;

pub use audio_input::AudioInputOscillator;
pub use classic::ClassicOscillator;
pub use modern::ModernOscillator;
pub use wavetable::WavetableOscillator;
pub use window::WindowOscillator;

use symp_riptide_core::consts::OscType;
use symp_riptide_core::osc::OscillatorStatics;
use symp_riptide_core::params::Parameter;

/// Surge `init_ctrltypes(scene, oscnum)` for the oscillator types this crate owns.
/// Returns false for types owned elsewhere.
pub fn init_ctrltypes(t: OscType, params: &mut [Parameter], scene: usize, osc: usize) -> bool {
    match t {
        OscType::Classic => ClassicOscillator::init_ctrltypes(params, scene, osc),
        OscType::Modern => ModernOscillator::init_ctrltypes(params, scene, osc),
        OscType::Wavetable => WavetableOscillator::init_ctrltypes(params, scene, osc),
        OscType::Window => WindowOscillator::init_ctrltypes(params, scene, osc),
        OscType::AudioInput => AudioInputOscillator::init_ctrltypes(params, scene, osc),
        _ => return false,
    }
    true
}

/// Surge `init_default_values` for the oscillator types this crate owns.
pub fn init_default_values(t: OscType, params: &mut [Parameter]) -> bool {
    match t {
        OscType::Classic => ClassicOscillator::init_default_values(params),
        OscType::Modern => ModernOscillator::init_default_values(params),
        OscType::Wavetable => WavetableOscillator::init_default_values(params),
        OscType::Window => WindowOscillator::init_default_values(params),
        OscType::AudioInput => AudioInputOscillator::init_default_values(params),
        _ => return false,
    }
    true
}

/// Surge `handleStreamingMismatches(streamingRevision, currentSynthStreamingRevision)`.
pub fn handle_streaming_mismatches(
    t: OscType,
    params: &mut [Parameter],
    srev: i32,
    crev: i32,
) -> bool {
    match t {
        OscType::Classic => ClassicOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::Modern => ModernOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::Wavetable => WavetableOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::Window => WindowOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::AudioInput => {
            AudioInputOscillator::handle_streaming_mismatches(params, srev, crev)
        }
        _ => return false,
    }
    true
}

/// Surge `init_extra_config` (all five types use none: `extraConfig.nData = 0`).
pub fn init_extra_config(t: OscType, extra: &mut [f32; 16]) -> Option<usize> {
    match t {
        OscType::Classic
        | OscType::Modern
        | OscType::Wavetable
        | OscType::Window
        | OscType::AudioInput => {
            let _ = extra;
            Some(0)
        }
        _ => None,
    }
}
