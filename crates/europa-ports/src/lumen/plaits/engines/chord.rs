// SPDX-License-Identifier: MIT
//! Plaits `ChordEngine`: 4-note chords with inversions, divide-down string machine voices
//! crossfading into wavetable voices.

use crate::lumen::plaits::osc::{StringSynthOscillator, WavetableOscillator};
use crate::lumen::plaits::resources::WAV_INTEGRATED_WAVES;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters};
use crate::lumen::stmlib::*;

const NUM_NOTES: usize = 4;
const NUM_VOICES: usize = 5;
const NUM_HARMONICS: usize = 3;
const NUM_CHORDS: usize = 11;

const CHORDS: [[f32; NUM_NOTES]; NUM_CHORDS] = [
    [0.00, 0.01, 11.99, 12.00],
    [0.00, 7.01, 7.00, 12.00],
    [0.00, 5.00, 7.00, 12.00],
    [0.00, 3.00, 7.00, 12.00],
    [0.00, 3.00, 7.00, 10.00],
    [0.00, 3.00, 10.00, 14.00],
    [0.00, 3.00, 10.00, 17.00],
    [0.00, 2.00, 9.00, 16.00],
    [0.00, 4.00, 11.00, 14.00],
    [0.00, 4.00, 7.00, 11.00],
    [0.00, 4.00, 7.00, 12.00],
];

/// Chord names, for the panel.
pub const CHORD_NAMES: [&str; NUM_CHORDS] = ["OCT", "5", "sus4", "m", "m7", "m9", "m11", "69", "M9", "M7", "M"];

const FADE_POINT: [f32; NUM_VOICES] = [0.55, 0.47, 0.49, 0.51, 0.53];
const REGISTRATION_TABLE_SIZE: usize = 8;
const REGISTRATIONS: [[f32; NUM_HARMONICS * 2]; REGISTRATION_TABLE_SIZE] = [
    [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.5, 0.0, 0.5, 0.0, 0.0, 0.0],
    [0.33, 0.0, 0.33, 0.0, 0.33, 0.0],
    [0.33, 0.0, 0.0, 0.33, 0.0, 0.33],
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.5],
    [0.0, 0.5, 0.0, 0.0, 0.0, 0.5],
    [0.0, 0.1, 0.1, 0.0, 0.2, 0.6],
];

const WAVES: [(usize, usize, usize); 15] = [
    (2, 6, 1),
    (2, 6, 6),
    (2, 6, 4),
    (0, 6, 0),
    (0, 6, 1),
    (0, 6, 2),
    (0, 6, 7),
    (2, 4, 7),
    (2, 4, 6),
    (2, 4, 5),
    (2, 4, 4),
    (2, 4, 3),
    (2, 4, 2),
    (2, 4, 1),
    (2, 4, 0),
];

fn wavetable() -> [&'static [i16]; 15] {
    core::array::from_fn(|i| {
        let (b, r, c) = WAVES[i];
        &WAV_INTEGRATED_WAVES[(b * 64 + r * 8 + c) * 260..]
    })
}

pub struct ChordEngine {
    divide_down_voice: [StringSynthOscillator; NUM_VOICES],
    wavetable_voice: [WavetableOscillator; NUM_VOICES],
    chord_index_quantizer: HysteresisQuantizer,
    morph_lp: f32,
    timbre_lp: f32,
    ratios: [f32; NUM_CHORDS * NUM_NOTES],
}

impl Default for ChordEngine {
    fn default() -> Self {
        ChordEngine {
            divide_down_voice: Default::default(),
            wavetable_voice: Default::default(),
            chord_index_quantizer: Default::default(),
            morph_lp: 0.0,
            timbre_lp: 0.0,
            ratios: [0.0; NUM_CHORDS * NUM_NOTES],
        }
    }
}

impl ChordEngine {
    fn compute_registration(mut registration: f32, amplitudes: &mut [f32]) {
        registration *= REGISTRATION_TABLE_SIZE as f32 - 1.001;
        let (ri, rf) = integral_fractional(registration);
        for i in 0..NUM_HARMONICS * 2 {
            let a = REGISTRATIONS[ri as usize][i];
            let b = REGISTRATIONS[ri as usize + 1][i];
            amplitudes[i] = a + (b - a) * rf;
        }
    }

    fn compute_chord_inversion(&self, chord_index: usize, mut inversion: f32, ratios: &mut [f32; NUM_VOICES], amplitudes: &mut [f32; NUM_VOICES]) -> i32 {
        let base_ratio = &self.ratios[chord_index * NUM_NOTES..];
        inversion *= (NUM_NOTES * 5) as f32;
        let (ii, inf) = integral_fractional(inversion);
        let num_rotations = ii / NUM_NOTES as i32;
        let rotated_note = ii % NUM_NOTES as i32;
        const BASE_GAIN: f32 = 0.25;
        let mut mask = 0;
        let nv = NUM_VOICES as i32;
        for i in 0..NUM_NOTES as i32 {
            let transposition = 0.25 * (1i32 << ((NUM_NOTES as i32 - 1 + ii - i) / NUM_NOTES as i32)) as f32;
            let target_voice = ((i - num_rotations + nv) % nv) as usize;
            let previous_voice = ((target_voice as i32 - 1 + nv) % nv) as usize;
            if i == rotated_note {
                ratios[target_voice] = base_ratio[i as usize] * transposition;
                ratios[previous_voice] = ratios[target_voice] * 2.0;
                amplitudes[previous_voice] = BASE_GAIN * inf;
                amplitudes[target_voice] = BASE_GAIN * (1.0 - inf);
            } else if i < rotated_note {
                ratios[previous_voice] = base_ratio[i as usize] * transposition;
                amplitudes[previous_voice] = BASE_GAIN;
            } else {
                ratios[target_voice] = base_ratio[i as usize] * transposition;
                amplitudes[target_voice] = BASE_GAIN;
            }
            if i == 0 {
                if i >= rotated_note {
                    mask |= 1 << target_voice;
                }
                if i <= rotated_note {
                    mask |= 1 << previous_voice;
                }
            }
        }
        mask
    }
}

impl Engine for ChordEngine {
    fn init(&mut self) {
        for i in 0..NUM_VOICES {
            self.divide_down_voice[i].init();
            self.wavetable_voice[i].init();
        }
        self.chord_index_quantizer.init();
        self.morph_lp = 0.0;
        self.timbre_lp = 0.0;
    }
    fn reset(&mut self) {
        for i in 0..NUM_CHORDS {
            for j in 0..NUM_NOTES {
                self.ratios[i * NUM_NOTES + j] = semitones_to_ratio(CHORDS[i][j]);
            }
        }
    }
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        one_pole(&mut self.morph_lp, p.morph, 0.1);
        one_pole(&mut self.timbre_lp, p.timbre, 0.1);
        let chord_index = self.chord_index_quantizer.process(0, p.harmonics * 1.02, NUM_CHORDS as i32, 0.25) as usize;
        let mut harmonics = [0.0f32; NUM_HARMONICS * 2 + 2];
        let mut note_amplitudes = [0.0f32; NUM_VOICES];
        let registration = (1.0 - self.morph_lp * 2.15).max(0.0);
        Self::compute_registration(registration, &mut harmonics);
        harmonics[NUM_HARMONICS * 2] = 0.0;
        let mut ratios = [0.0f32; NUM_VOICES];
        let aux_note_mask = self.compute_chord_inversion(chord_index, self.timbre_lp, &mut ratios, &mut note_amplitudes);
        out.fill(0.0);
        aux.fill(0.0);
        let f0 = note_to_frequency(p.note) * 0.998;
        let waveform = ((self.morph_lp - 0.535) * 2.15).max(0.0);
        let wt = wavetable();
        for note in 0..NUM_VOICES {
            let wavetable_amount = constrain(50.0 * (self.morph_lp - FADE_POINT[note]), 0.0, 1.0);
            let mut divide_down_amount = 1.0 - wavetable_amount;
            let destination: &mut [f32] = if (1 << note) & aux_note_mask != 0 { aux } else { out };
            let note_f0 = f0 * ratios[note];
            let divide_down_gain = constrain(4.0 - note_f0 * 32.0, 0.0, 1.0);
            divide_down_amount *= divide_down_gain;
            if wavetable_amount != 0.0 {
                self.wavetable_voice[note].render(256, 15, true, note_f0 * 1.004, note_amplitudes[note] * wavetable_amount, waveform, &wt, destination);
            }
            if divide_down_amount != 0.0 {
                self.divide_down_voice[note].render(note_f0, &harmonics, note_amplitudes[note] * divide_down_amount, destination);
            }
        }
        for i in 0..out.len() {
            out[i] += aux[i];
            aux[i] *= 3.0;
        }
    }
}
