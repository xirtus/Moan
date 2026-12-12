// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `fx-chow` module: the ChowDSP effects (Neuron, CHOW, Exciter, Tape, Spring
//! Reverb) ported from Surge XT `src/common/dsp/effects/chowdsp/`. Rust port of Surge XT code
//! (Copyright 2018-2026 the Surge Synth Team and various authors; 2004-2018 Claes Johanson /
//! Vember Audio), GPL-3.0-or-later. The ChowDSP effects were written by Jatin Chowdhury and are
//! distributed in Surge XT under GPL-3.0-or-later; see `NOTICE.md` for the JUCE (ISC) pieces.
//!
//! Crate API (see `crates/riptide/PORTING.md`): [`spawn`], [`init_ctrltypes`],
//! [`init_default_values`] and [`handle_streaming_mismatches`], all keyed by [`FxType`].
#![cfg_attr(not(feature = "std"), no_std)]
#![allow(
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop
)]
extern crate alloc;

pub mod local_bb;

pub mod exciter;
pub mod shared;
pub mod spring_reverb;
pub mod tape;

pub mod chow;
pub mod exciter_effect;
pub mod neuron;
pub mod spring_reverb_effect;
pub mod tape_effect;

pub use chow::ChowEffect;
pub use exciter_effect::ExciterEffect;
pub use neuron::NeuronEffect;
pub use spring_reverb_effect::SpringReverbEffect;
pub use tape_effect::TapeEffect;

use alloc::boxed::Box;
use symp_riptide_core::consts::{FxType, N_FX_PARAMS};
use symp_riptide_core::fx::{Effect, EffectStatics};
use symp_riptide_core::{Parameter, Storage};

/// The effect types this crate owns.
pub const OWNED_TYPES: [FxType; 5] = [
    FxType::Neuron,
    FxType::Chow,
    FxType::Exciter,
    FxType::Tape,
    FxType::SpringReverb,
];

/// Display name of an owned effect (Surge `get_effectname`).
pub fn effect_name(t: FxType) -> Option<&'static str> {
    match t {
        FxType::Neuron => Some("Neuron"),
        FxType::Chow => Some("CHOW"),
        FxType::Exciter => Some("Exciter"),
        FxType::Tape => Some("Tape"),
        FxType::SpringReverb => Some("Spring Reverb"),
        _ => None,
    }
}

/// Parameter group labels and their Surge layout y positions (`group_label` / `group_label_ypos`).
pub fn group_labels(t: FxType) -> Option<&'static [(&'static str, i32)]> {
    match t {
        FxType::Neuron => Some(&neuron::GROUP_LABELS),
        FxType::Chow => Some(&chow::GROUP_LABELS),
        FxType::Exciter => Some(&exciter_effect::GROUP_LABELS),
        FxType::Tape => Some(&tape_effect::GROUP_LABELS),
        FxType::SpringReverb => Some(&spring_reverb_effect::GROUP_LABELS),
        _ => None,
    }
}

/// Surge `spawn_effect` for the ChowDSP types. The caller must call `init()` before processing.
pub fn spawn(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>> {
    match t {
        FxType::Neuron => Some(Box::new(NeuronEffect::new(storage))),
        FxType::Chow => Some(Box::new(ChowEffect::new(storage))),
        FxType::Exciter => Some(Box::new(ExciterEffect::new(storage))),
        FxType::Tape => Some(Box::new(TapeEffect::new(storage))),
        FxType::SpringReverb => Some(Box::new(SpringReverbEffect::new(storage))),
        _ => None,
    }
}

/// Surge `Effect::init_ctrltypes` for an owned type; returns false for types this crate does
/// not own.
pub fn init_ctrltypes(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Neuron => NeuronEffect::init_ctrltypes(params),
        FxType::Chow => ChowEffect::init_ctrltypes(params),
        FxType::Exciter => ExciterEffect::init_ctrltypes(params),
        FxType::Tape => TapeEffect::init_ctrltypes(params),
        FxType::SpringReverb => SpringReverbEffect::init_ctrltypes(params),
        _ => return false,
    }
    true
}

/// Surge `Effect::init_default_values` for an owned type; returns false otherwise.
pub fn init_default_values(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    match t {
        FxType::Neuron => NeuronEffect::init_default_values(params),
        FxType::Chow => ChowEffect::init_default_values(params),
        FxType::Exciter => ExciterEffect::init_default_values(params),
        FxType::Tape => TapeEffect::init_default_values(params),
        FxType::SpringReverb => SpringReverbEffect::init_default_values(params),
        _ => return false,
    }
    true
}

/// Surge `Effect::handleStreamingMismatches`. None of the ChowDSP effects override it upstream
/// (their layouts have not changed since they were added), so this is a no-op that reports
/// ownership. Note for the patch loader: a Tape patch saved without a `deform_type` attribute
/// gets `type_1` (= 0 = RK2) from `SurgePatch::load_xml`, not the RK4 init default.
pub fn handle_streaming_mismatches(
    t: FxType,
    _params: &mut [Parameter; N_FX_PARAMS],
    _srev: i32,
    _crev: i32,
) -> bool {
    OWNED_TYPES.contains(&t)
}

macro_rules! statics {
    ($t:ty) => {
        impl EffectStatics for $t {
            fn init_ctrltypes(params: &mut [Parameter; N_FX_PARAMS]) {
                <$t>::init_ctrltypes(params)
            }
            fn init_default_values(params: &mut [Parameter; N_FX_PARAMS]) {
                <$t>::init_default_values(params)
            }
        }
    };
}
statics!(NeuronEffect);
statics!(ChowEffect);
statics!(ExciterEffect);
statics!(TapeEffect);
statics!(SpringReverbEffect);

#[cfg(test)]
mod tests;
