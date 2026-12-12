// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `osc-b` module. Rust port of Surge XT code (Copyright 2018-2026 the Surge Synth
//! Team and various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later.
//!
//! Oscillators: [`SineOscillator`], [`Fm2Oscillator`], [`Fm3Oscillator`],
//! [`SampleAndHoldOscillator`], [`AliasOscillator`], [`StringOscillator`].
#![cfg_attr(not(feature = "std"), no_std)]
#![allow(
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop,
    clippy::new_without_default,
    clippy::should_implement_trait,
    clippy::manual_is_multiple_of,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::neg_multiply,
    clippy::manual_range_contains,
    clippy::misrefactored_assign_op
)]
extern crate alloc;

pub mod alias;
mod alias_tables;
pub mod fm2;
pub mod fm3;
pub mod local_bb;
pub mod sample_and_hold;
pub mod sine;
pub mod string;

#[cfg(test)]
mod tests;

pub use alias::AliasOscillator;
pub use alias_tables::{ALIAS_SINETABLE, SHAPED_SINETABLE};
pub use fm2::Fm2Oscillator;
pub use fm3::Fm3Oscillator;
pub use sample_and_hold::SampleAndHoldOscillator;
pub use sine::SineOscillator;
pub use string::StringOscillator;

use symp_riptide_core::consts::OscType;
use symp_riptide_core::osc::OscillatorStatics;
use symp_riptide_core::params::Parameter;

/// Surge `init_ctrltypes(scene, oscnum)` for the oscillator types this crate owns.
/// Returns false for types owned elsewhere.
pub fn init_ctrltypes(t: OscType, params: &mut [Parameter], scene: usize, osc: usize) -> bool {
    match t {
        OscType::Sine => SineOscillator::init_ctrltypes(params, scene, osc),
        OscType::Fm2 => Fm2Oscillator::init_ctrltypes(params, scene, osc),
        OscType::Fm3 => Fm3Oscillator::init_ctrltypes(params, scene, osc),
        OscType::ShNoise => SampleAndHoldOscillator::init_ctrltypes(params, scene, osc),
        OscType::Alias => AliasOscillator::init_ctrltypes(params, scene, osc),
        OscType::String => StringOscillator::init_ctrltypes(params, scene, osc),
        _ => return false,
    }
    true
}

/// Surge `init_default_values` for the oscillator types this crate owns.
pub fn init_default_values(t: OscType, params: &mut [Parameter]) -> bool {
    match t {
        OscType::Sine => SineOscillator::init_default_values(params),
        OscType::Fm2 => Fm2Oscillator::init_default_values(params),
        OscType::Fm3 => Fm3Oscillator::init_default_values(params),
        OscType::ShNoise => SampleAndHoldOscillator::init_default_values(params),
        OscType::Alias => AliasOscillator::init_default_values(params),
        OscType::String => StringOscillator::init_default_values(params),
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
        OscType::Sine => SineOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::Fm2 => Fm2Oscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::Fm3 => Fm3Oscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::ShNoise => {
            SampleAndHoldOscillator::handle_streaming_mismatches(params, srev, crev)
        }
        OscType::Alias => AliasOscillator::handle_streaming_mismatches(params, srev, crev),
        OscType::String => StringOscillator::handle_streaming_mismatches(params, srev, crev),
        _ => return false,
    }
    true
}

/// Surge `init_extra_config`: Alias writes its 16 additive partial amplitudes (1/n); the other
/// types use none. `None` for types owned elsewhere.
pub fn init_extra_config(t: OscType, extra: &mut [f32; 16]) -> Option<usize> {
    match t {
        OscType::Alias => Some(AliasOscillator::init_extra_config(extra)),
        OscType::Sine | OscType::Fm2 | OscType::Fm3 | OscType::ShNoise | OscType::String => Some(0),
        _ => None,
    }
}
