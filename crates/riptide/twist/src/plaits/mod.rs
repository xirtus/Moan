// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust port of the **Mutable Instruments Plaits** DSP code as vendored by Surge XT in
//! `libs/eurorack/eurorack/plaits/dsp` (the 16-engine "bank 1" firmware, with Surge's local
//! changes: 48 kHz `a0`, no trigger delay, slider-friendly chord selection).
//!
//! Plaits is Copyright 2016-2018 Emilie Gillet (Mutable Instruments), MIT licence (see
//! NOTICE.md). Module layout mirrors the C++ tree: `plaits/dsp/foo/bar.h` -> `plaits::foo::bar`.
//! `plaits/dsp/dsp.h` and `plaits/dsp/engine/engine.h` (the engine base) live in this file.
#![allow(clippy::too_many_arguments, clippy::excessive_precision)]

pub mod drums;
pub mod engine;
pub mod envelope;
pub mod fx;
pub mod noise;
pub mod oscillator;
pub mod physical_modelling;
pub mod resources;
pub mod speech;
pub mod stmlib;
pub mod voice;

use stmlib::semitones_to_ratio;

// ---- plaits/dsp/dsp.h -------------------------------------------------------------------------

pub const K_SAMPLE_RATE: f32 = 48000.0;
/// In Surge, Plaits runs at a straight 48 kHz, so the firmware's 47872.34 Hz correction is gone.
pub const A0: f32 = (440.0 / 8.0) / K_SAMPLE_RATE;
pub const K_MAX_BLOCK_SIZE: usize = 24;
pub const K_BLOCK_SIZE: usize = 12;

// ---- plaits/dsp/engine/engine.h ---------------------------------------------------------------

#[inline]
pub fn note_to_frequency(midi_note: f32) -> f32 {
    let midi_note = stmlib::constrain(midi_note - 9.0, -128.0, 127.0);
    A0 * 0.25 * semitones_to_ratio(midi_note)
}

/// `TriggerState` as a bit set (the C++ code tests it with `&`).
pub const TRIGGER_LOW: u8 = 0;
pub const TRIGGER_RISING_EDGE: u8 = 1;
pub const TRIGGER_UNPATCHED: u8 = 2;
pub const TRIGGER_UNPATCHED_AUTOTRIGGED: u8 = 3;

#[derive(Clone, Copy, Default, Debug)]
pub struct EngineParameters {
    pub trigger: u8,
    pub note: f32,
    pub timbre: f32,
    pub morph: f32,
    pub harmonics: f32,
    pub accent: f32,
}

impl EngineParameters {
    #[inline]
    pub fn unpatched(&self) -> bool {
        self.trigger & TRIGGER_UNPATCHED != 0
    }
    #[inline]
    pub fn rising_edge(&self) -> bool {
        self.trigger & TRIGGER_RISING_EDGE != 0
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct PostProcessingSettings {
    /// A negative value indicates that a limiter must be used.
    pub out_gain: f32,
    pub aux_gain: f32,
    /// When true, the engine renders a signal that already has an envelope (eg: modal drum,
    /// 808 kick), so the voice bypasses the internal envelope/LPG. The speech engine changes it
    /// on a per-call basis.
    pub already_enveloped: bool,
}
