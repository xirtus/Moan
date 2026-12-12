// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `fx-sst` module. Rust port of Surge XT code (Copyright 2018-2026 the Surge Synth
//! Team and various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later.
//!
//! The effects Surge XT takes from sst-effects (Copyright 2018-2026 the Surge Synth Team,
//! GPL-3.0-or-later), wired the way Surge wires them, plus Nimbus with a port of the Mutable
//! Instruments Clouds DSP it wraps (Copyright 2014 Emilie Gillet, MIT). See `NOTICE.md`.
#![cfg_attr(not(feature = "std"), no_std)]
#![allow(
    clippy::too_many_arguments,
    clippy::excessive_precision,
    clippy::needless_range_loop
)]
extern crate alloc;

pub mod clouds;
pub mod local_bb;

pub mod bonsai;
pub mod chorus;
pub mod delay;
pub mod flanger;
pub mod floaty_delay;
pub mod nimbus;
pub mod phaser;
pub mod reverb1;
pub mod reverb2;
pub mod rotary_speaker;
pub mod treemonster;

#[cfg(test)]
mod cpp_compare;
#[cfg(test)]
mod tests;

use alloc::boxed::Box;
use symp_riptide_core::consts::{FxType, N_FX_PARAMS};
use symp_riptide_core::fx::{Effect, EffectStatics};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

pub use bonsai::BonsaiEffect;
pub use chorus::ChorusEffect;
pub use delay::DelayEffect;
pub use flanger::FlangerEffect;
pub use floaty_delay::FloatyDelayEffect;
pub use nimbus::NimbusEffect;
pub use phaser::PhaserEffect;
pub use reverb1::Reverb1Effect;
pub use reverb2::Reverb2Effect;
pub use rotary_speaker::RotarySpeakerEffect;
pub use treemonster::TreemonsterEffect;

/// Every (FxType, effect struct) pair this crate owns.
macro_rules! owned_effects {
    ($m:ident, $($args:tt)*) => {
        $m!($($args)* ;
            FxType::Delay => DelayEffect,
            FxType::Reverb => Reverb1Effect,
            FxType::Reverb2 => Reverb2Effect,
            FxType::Phaser => PhaserEffect,
            FxType::Chorus4 => ChorusEffect,
            FxType::RotarySpeaker => RotarySpeakerEffect,
            FxType::Flanger => FlangerEffect,
            FxType::FloatyDelay => FloatyDelayEffect,
            FxType::Treemonster => TreemonsterEffect,
            FxType::Bonsai => BonsaiEffect,
            FxType::Nimbus => NimbusEffect,
        )
    };
}

macro_rules! spawn_match {
    ($t:expr, $s:expr ; $($ft:path => $ty:ident,)*) => {
        match $t {
            $($ft => Some(Box::new($ty::new($s)) as Box<dyn Effect>),)*
            _ => None,
        }
    };
}

macro_rules! statics_match {
    ($t:expr, $f:ident $args:tt ; $($ft:path => $ty:ident,)*) => {
        match $t {
            $($ft => { <$ty as EffectStatics>::$f $args; true })*
            _ => false,
        }
    };
}

/// Every FX type this crate owns.
pub const OWNED_TYPES: [FxType; 11] = [
    FxType::Delay,
    FxType::Reverb,
    FxType::Reverb2,
    FxType::Phaser,
    FxType::Chorus4,
    FxType::RotarySpeaker,
    FxType::Flanger,
    FxType::FloatyDelay,
    FxType::Treemonster,
    FxType::Bonsai,
    FxType::Nimbus,
];

/// Display name (Surge `fx_type_names`) of `t`, or `None` for types this crate does not own.
pub fn effect_name(t: FxType) -> Option<&'static str> {
    match t {
        FxType::Delay => Some("Delay"),
        FxType::Reverb => Some("Reverb 1"),
        FxType::Reverb2 => Some("Reverb 2"),
        FxType::Phaser => Some("Phaser"),
        FxType::Chorus4 => Some("Chorus"),
        FxType::RotarySpeaker => Some("Rotary Speaker"),
        FxType::Flanger => Some("Flanger"),
        FxType::FloatyDelay => Some("Floaty Delay"),
        FxType::Treemonster => Some("Treemonster"),
        FxType::Bonsai => Some("Bonsai"),
        FxType::Nimbus => Some("Nimbus"),
        _ => None,
    }
}

/// Parameter group labels and their Surge `group_label_ypos`, or `None` for types this crate
/// does not own.
pub fn group_labels(t: FxType) -> Option<&'static [(&'static str, i32)]> {
    match t {
        FxType::Delay => Some(&delay::GROUP_LABELS),
        FxType::Reverb => Some(&reverb1::GROUP_LABELS),
        FxType::Reverb2 => Some(&reverb2::GROUP_LABELS),
        FxType::Phaser => Some(&phaser::GROUP_LABELS),
        FxType::Chorus4 => Some(&chorus::GROUP_LABELS),
        FxType::RotarySpeaker => Some(&rotary_speaker::GROUP_LABELS),
        FxType::Flanger => Some(&flanger::GROUP_LABELS),
        FxType::FloatyDelay => Some(&floaty_delay::GROUP_LABELS),
        FxType::Treemonster => Some(&treemonster::GROUP_LABELS),
        FxType::Bonsai => Some(&bonsai::GROUP_LABELS),
        FxType::Nimbus => Some(&nimbus::GROUP_LABELS),
        _ => None,
    }
}

/// Create an effect of type `t`, or `None` for types this crate does not own.
pub fn spawn(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>> {
    owned_effects!(spawn_match, t, storage)
}

/// Surge `Effect::init_ctrltypes` for `t`. Returns false for types this crate does not own.
pub fn init_ctrltypes(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    owned_effects!(statics_match, t, init_ctrltypes(params))
}

/// Surge `Effect::init_default_values` for `t`. Returns false for types this crate does not own.
pub fn init_default_values(t: FxType, params: &mut [Parameter; N_FX_PARAMS]) -> bool {
    owned_effects!(statics_match, t, init_default_values(params))
}

/// Surge `Effect::handleStreamingMismatches` for `t`. Returns false for types this crate does
/// not own.
pub fn handle_streaming_mismatches(
    t: FxType,
    params: &mut [Parameter; N_FX_PARAMS],
    streaming_revision: i32,
    current_revision: i32,
) -> bool {
    owned_effects!(
        statics_match,
        t,
        handle_streaming_mismatches(params, streaming_revision, current_revision)
    )
}
