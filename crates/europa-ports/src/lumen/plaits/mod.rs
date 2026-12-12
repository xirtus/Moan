// SPDX-License-Identifier: MIT
//! Plaits macro-oscillator DSP (Copyright 2016-2021 Emilie Gillet, MIT), original 16-engine
//! firmware as bundled in Audible Instruments.

pub mod resources;
pub mod osc;
pub mod voice;
pub mod engines;
pub mod fx;
pub mod noise;
pub mod physical;
pub mod speech;

use crate::lumen::stmlib::{constrain, semitones_to_ratio};

pub const SAMPLE_RATE: f32 = 48000.0;
pub const CORRECTED_SAMPLE_RATE: f32 = 47872.34;
pub const A0: f32 = (440.0 / 8.0) / CORRECTED_SAMPLE_RATE;
pub const MAX_BLOCK_SIZE: usize = 24;
pub const BLOCK_SIZE: usize = 12;

#[inline]
pub fn note_to_frequency(mut midi_note: f32) -> f32 {
    midi_note -= 9.0;
    midi_note = constrain(midi_note, -128.0, 127.0);
    A0 * 0.25 * semitones_to_ratio(midi_note)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TriggerState {
    Low = 0,
    RisingEdge = 1,
    Unpatched = 2,
    UnpatchedAutotrigged = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct EngineParameters {
    pub trigger: TriggerState,
    pub note: f32,
    pub timbre: f32,
    pub morph: f32,
    pub harmonics: f32,
    pub accent: f32,
}

#[derive(Clone, Copy, Default)]
pub struct PostProcessingSettings {
    pub out_gain: f32,
    pub aux_gain: f32,
    pub already_enveloped: bool,
}

pub trait Engine: Send {
    fn init(&mut self);
    fn reset(&mut self);
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], already_enveloped: &mut bool);
    /// Speech engine only.
    fn set_prosody_amount(&mut self, _amount: f32) {}
    /// Speech engine only.
    fn set_speed(&mut self, _speed: f32) {}
}

/// Placeholder for an engine not ported yet: silence.
#[derive(Default)]
pub struct SilentEngine;

impl Engine for SilentEngine {
    fn init(&mut self) {}
    fn reset(&mut self) {}
    fn render(&mut self, _p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        out.fill(0.0);
        aux.fill(0.0);
    }
}
