// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `fx-surge` module. Rust port of Surge XT effects (Copyright 2018-2026 the
//! Surge Synth Team and various authors; 2004-2018 Claes Johanson / Vember Audio),
//! GPL-3.0-or-later. See `NOTICE.md`.
//!
//! Exports the fx-crate API from `PORTING.md`: [`spawn`] plus [`init_ctrltypes`],
//! [`init_default_values`] and [`handle_streaming_mismatches`] keyed by [`FxType`].
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

pub mod local_bb;

pub mod audio_input;
pub mod bbd_ensemble;
pub mod combulator;
pub mod conditioner;
pub mod convolution;
pub mod distortion;
pub mod frequency_shifter;
pub mod graphic_eq11band;
pub mod ir_loader;
pub mod ms_tool;
pub mod parametric_eq3band;
pub mod resonator;
pub mod ring_modulator;
pub mod vocoder;
pub mod wave_shaper;

#[cfg(test)]
mod tests;

use alloc::boxed::Box;
use symp_riptide_core::consts::{FxType, N_FX_PARAMS};
use symp_riptide_core::fx::{Effect, EffectStatics};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

pub use audio_input::AudioInputEffect;
pub use bbd_ensemble::BbdEnsembleEffect;
pub use combulator::CombulatorEffect;
pub use conditioner::ConditionerEffect;
pub use convolution::ConvolutionEffect;
pub use distortion::DistortionEffect;
pub use frequency_shifter::FrequencyShifterEffect;
pub use graphic_eq11band::GraphicEQ11BandEffect;
pub use ir_loader::{parse_wav, IrData, IrError};
pub use ms_tool::MSToolEffect;
pub use parametric_eq3band::ParametricEQ3BandEffect;
pub use resonator::ResonatorEffect;
pub use ring_modulator::RingModulatorEffect;
pub use vocoder::VocoderEffect;
pub use wave_shaper::WaveShaperEffect;

macro_rules! dispatch {
    ($t:expr, $f:ident, $($arg:expr),*) => {
        match $t {
            FxType::Distortion => { <DistortionEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Eq => { <ParametricEQ3BandEffect as EffectStatics>::$f($($arg),*); true }
            FxType::FreqShift => { <FrequencyShifterEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Conditioner => { <ConditionerEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Geq11 => { <GraphicEQ11BandEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Waveshaper => { <WaveShaperEffect as EffectStatics>::$f($($arg),*); true }
            FxType::MsTool => { <MSToolEffect as EffectStatics>::$f($($arg),*); true }
            FxType::AudioInput => { <AudioInputEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Convolution => { <ConvolutionEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Ensemble => { <BbdEnsembleEffect as EffectStatics>::$f($($arg),*); true }
            FxType::RingMod => { <RingModulatorEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Vocoder => { <VocoderEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Combulator => { <CombulatorEffect as EffectStatics>::$f($($arg),*); true }
            FxType::Resonator => { <ResonatorEffect as EffectStatics>::$f($($arg),*); true }
            _ => false,
        }
    };
}

/// Create the effect for `t`, or `None` if this crate does not own `t`.
pub fn spawn(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>> {
    Some(match t {
        FxType::Distortion => Box::new(DistortionEffect::new(storage)),
        FxType::Eq => Box::new(ParametricEQ3BandEffect::new(storage)),
        FxType::FreqShift => Box::new(FrequencyShifterEffect::new(storage)),
        FxType::Conditioner => Box::new(ConditionerEffect::new(storage)),
        FxType::Geq11 => Box::new(GraphicEQ11BandEffect::new(storage)),
        FxType::Waveshaper => Box::new(WaveShaperEffect::new(storage)),
        FxType::MsTool => Box::new(MSToolEffect::new(storage)),
        FxType::AudioInput => Box::new(AudioInputEffect::new(storage)),
        FxType::Convolution => Box::new(ConvolutionEffect::new(storage)),
        FxType::Ensemble => Box::new(BbdEnsembleEffect::new(storage)),
        FxType::RingMod => Box::new(RingModulatorEffect::new(storage)),
        FxType::Vocoder => Box::new(VocoderEffect::new(storage)),
        FxType::Combulator => Box::new(CombulatorEffect::new(storage)),
        FxType::Resonator => Box::new(ResonatorEffect::new(storage)),
        _ => return None,
    })
}

/// Surge `Effect::init_ctrltypes` for `t`. Returns false for types not owned by this crate.
pub fn init_ctrltypes(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    dispatch!(t, init_ctrltypes, params)
}

/// Surge `Effect::init_default_values` for `t`.
pub fn init_default_values(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    dispatch!(t, init_default_values, params)
}

/// Surge `Effect::handleStreamingMismatches` for `t`.
pub fn handle_streaming_mismatches(
    t: FxType,
    params: &mut [Parameter; N_FX_PARAMS],
    srev: i32,
    crev: i32,
) -> bool {
    dispatch!(t, handle_streaming_mismatches, params, srev, crev)
}

/// Spawn a convolution effect with an impulse response already set (the engine-side
/// equivalent of a slot whose `user_data` holds an IR). Changing the IR of a running instance
/// needs [`ConvolutionEffect::set_ir`], i.e. access to the concrete type.
pub fn spawn_convolution(storage: &Storage, ir: Option<IrData>) -> Box<dyn Effect> {
    let mut e = ConvolutionEffect::new(storage);
    e.set_ir(ir);
    Box::new(e)
}
