// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `twist` module. Rust port of Surge XT code (Copyright 2018-2026 the Surge Synth
//! Team and various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later,
//! including a port of the Mutable Instruments Plaits DSP code (Copyright 2016-2018 Emilie
//! Gillet, MIT licence; see NOTICE.md).
//!
//! Oscillator: [`TwistOscillator`] (Surge `ot_twist`), a 16-engine macro oscillator.
#![cfg_attr(not(feature = "std"), no_std)]
// Line-by-line port: keep the upstream arithmetic forms (manual clamps differ from `clamp` on
// NaN; `x *= x * k` is intended) and the upstream names.
#![allow(
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop,
    clippy::manual_clamp,
    clippy::misrefactored_assign_op,
    clippy::module_inception,
    clippy::should_implement_trait,
    clippy::manual_is_multiple_of
)]

mod local_bb;
pub mod plaits;
pub mod twist;

#[cfg(test)]
mod tests;

pub use twist::{
    apply_revision_27_pitch_fix, dynamic_bipolar, dynamic_label, engine_name, format_alt_value,
    lpg_decay_deactivated, DynamicLabel, TwistOscillator,
};

/// Build the resampler's shared kernel tables now (they are otherwise built on first use, on
/// whichever thread creates the first oscillator). Allocation-free; safe to call repeatedly.
pub use local_bb::lanczos::init_tables as init_resampler_tables;

use symp_riptide_core::consts::OscType;
use symp_riptide_core::osc::OscillatorStatics;
use symp_riptide_core::params::Parameter;

/// Surge `init_ctrltypes(scene, oscnum)` for the oscillator types this crate owns
/// ([`OscType::Twist`]). Returns false for types owned elsewhere.
pub fn init_ctrltypes(t: OscType, params: &mut [Parameter], scene: usize, osc: usize) -> bool {
    match t {
        OscType::Twist => TwistOscillator::init_ctrltypes(params, scene, osc),
        _ => return false,
    }
    true
}

/// Surge `init_default_values` for the oscillator types this crate owns.
pub fn init_default_values(t: OscType, params: &mut [Parameter]) -> bool {
    match t {
        OscType::Twist => TwistOscillator::init_default_values(params),
        _ => return false,
    }
    true
}

/// Surge `handleStreamingMismatches(streamingRevision, currentSynthStreamingRevision)`.
/// TwistOscillator has no override upstream, so this does nothing for Twist (the revision-27
/// pitch fix is patch-level: see [`apply_revision_27_pitch_fix`]).
pub fn handle_streaming_mismatches(
    t: OscType,
    params: &mut [Parameter],
    srev: i32,
    crev: i32,
) -> bool {
    match t {
        OscType::Twist => TwistOscillator::handle_streaming_mismatches(params, srev, crev),
        _ => return false,
    }
    true
}

/// Surge `init_extra_config` (Twist uses none).
pub fn init_extra_config(t: OscType, extra: &mut [f32; 16]) -> Option<usize> {
    match t {
        OscType::Twist => {
            let _ = extra;
            Some(0)
        }
        _ => None,
    }
}
