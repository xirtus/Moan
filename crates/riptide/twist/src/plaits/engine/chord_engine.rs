// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/chord_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Four-note chords, played by wavetable or divide-down organ/string machine
//! voices. Surge builds the 11-chord table (no `JON_CHORDS`) and selects the chord with a
//! plain `floor(harmonics * 11)` instead of the hysteresis quantizer.
use super::Engine;
use crate::plaits::oscillator::string_synth_oscillator::StringSynthOscillator;
use crate::plaits::oscillator::wavetable_oscillator::WavetableOscillator;
use crate::plaits::resources::WAV_INTEGRATED_WAVES;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters};

pub const K_CHORD_NUM_NOTES: usize = 4;
pub const K_CHORD_NUM_VOICES: usize = 5;
pub const K_CHORD_NUM_HARMONICS: usize = 3;
pub const K_CHORD_NUM_CHORDS: usize = 11;

const CHORDS: [[f32; K_CHORD_NUM_NOTES]; K_CHORD_NUM_CHORDS] = [
    [0.00, 0.01, 11.99, 12.00], // OCT
    [0.00, 7.01, 7.00, 12.00],  // 5
    [0.00, 5.00, 7.00, 12.00],  // sus4
    [0.00, 3.00, 7.00, 12.00],  // m
    [0.00, 3.00, 7.00, 10.00],  // m7
    [0.00, 3.00, 10.00, 14.00], // m9
    [0.00, 3.00, 10.00, 17.00], // m11
    [0.00, 2.00, 9.00, 16.00],  // 69
    [0.00, 4.00, 11.00, 14.00], // M9
    [0.00, 4.00, 7.00, 11.00],  // M7
    [0.00, 4.00, 7.00, 12.00],  // M
];

const FADE_POINT: [f32; K_CHORD_NUM_VOICES] = [0.55, 0.47, 0.49, 0.51, 0.53];

const K_REGISTRATION_TABLE_SIZE: usize = 8;
const REGISTRATIONS: [[f32; K_CHORD_NUM_HARMONICS * 2]; K_REGISTRATION_TABLE_SIZE] = [
    [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],    // Square
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],    // Saw
    [0.5, 0.0, 0.5, 0.0, 0.0, 0.0],    // Saw + saw
    [0.33, 0.0, 0.33, 0.0, 0.33, 0.0], // Full saw
    [0.33, 0.0, 0.0, 0.33, 0.0, 0.33], // Full saw + square hybrid
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.5],    // Saw + high square harmo
    [0.0, 0.5, 0.0, 0.0, 0.0, 0.5],    // Square + high square harmo
    [0.0, 0.1, 0.1, 0.0, 0.2, 0.6],    // Saw+square + high harmo
];

/// `WAVE(bank, row, column)` offsets into `wav_integrated_waves`.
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
    let mut t: [&'static [i16]; 15] = [&[]; 15];
    for (slot, &(bank, row, column)) in t.iter_mut().zip(WAVES.iter()) {
        let start = (bank * 64 + row * 8 + column) * 260;
        *slot = &WAV_INTEGRATED_WAVES[start..start + 260];
    }
    t
}

#[derive(Clone, Copy, Default)]
pub struct ChordEngine {
    divide_down_voice: [StringSynthOscillator; K_CHORD_NUM_VOICES],
    wavetable_voice: [WavetableOscillator<256, 15>; K_CHORD_NUM_VOICES],
    chord_index_quantizer: HysteresisQuantizer,
    morph_lp: f32,
    timbre_lp: f32,
    /// Offset of `ratios_` (11 x 4 floats) in shared RAM.
    ratios: usize,
}

impl ChordEngine {
    fn compute_registration(registration: f32, amplitudes: &mut [f32]) {
        let registration = registration * (K_REGISTRATION_TABLE_SIZE as f32 - 1.001);
        let (ri, rf) = integral_fractional(registration);
        let ri = ri as usize;
        for i in 0..K_CHORD_NUM_HARMONICS * 2 {
            let a = REGISTRATIONS[ri][i];
            let b = REGISTRATIONS[ri + 1][i];
            amplitudes[i] = a + (b - a) * rf;
        }
    }

    fn compute_chord_inversion(
        base_ratio: &[f32],
        inversion: f32,
        ratios: &mut [f32; K_CHORD_NUM_VOICES],
        amplitudes: &mut [f32; K_CHORD_NUM_VOICES],
    ) -> i32 {
        let inversion = inversion * (K_CHORD_NUM_NOTES * 5) as f32;
        let (inversion_integral, inversion_fractional) = integral_fractional(inversion);

        let n = K_CHORD_NUM_NOTES as i32;
        let v = K_CHORD_NUM_VOICES as i32;
        let num_rotations = inversion_integral / n;
        let rotated_note = inversion_integral % n;

        const K_BASE_GAIN: f32 = 0.25;

        let mut mask = 0i32;

        for i in 0..n {
            let transposition = 0.25 * (1i32 << ((n - 1 + inversion_integral - i) / n)) as f32;
            let target_voice = ((i - num_rotations + v) % v) as usize;
            let previous_voice = ((target_voice as i32 - 1 + v) % v) as usize;

            if i == rotated_note {
                ratios[target_voice] = base_ratio[i as usize] * transposition;
                ratios[previous_voice] = ratios[target_voice] * 2.0;
                amplitudes[previous_voice] = K_BASE_GAIN * inversion_fractional;
                amplitudes[target_voice] = K_BASE_GAIN * (1.0 - inversion_fractional);
            } else if i < rotated_note {
                ratios[previous_voice] = base_ratio[i as usize] * transposition;
                amplitudes[previous_voice] = K_BASE_GAIN;
            } else {
                ratios[target_voice] = base_ratio[i as usize] * transposition;
                amplitudes[target_voice] = K_BASE_GAIN;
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
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        for i in 0..K_CHORD_NUM_VOICES {
            self.divide_down_voice[i].init();
            self.wavetable_voice[i].init();
        }
        self.chord_index_quantizer.init();
        self.morph_lp = 0.0;
        self.timbre_lp = 0.0;
        self.ratios = allocator.allocate_f32(K_CHORD_NUM_CHORDS * K_CHORD_NUM_NOTES);
    }

    fn reset(&mut self, ram: RamPtr) {
        // SAFETY: engine-owned region.
        let ratios = unsafe { ram.f32s(self.ratios, K_CHORD_NUM_CHORDS * K_CHORD_NUM_NOTES) };
        for i in 0..K_CHORD_NUM_CHORDS {
            for j in 0..K_CHORD_NUM_NOTES {
                ratios[i * K_CHORD_NUM_NOTES + j] = semitones_to_ratio(CHORDS[i][j]);
            }
        }
    }

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        ram: RamPtr,
    ) {
        let size = out.len();
        one_pole(&mut self.morph_lp, p.morph, 0.1);
        one_pole(&mut self.timbre_lp, p.timbre, 0.1);

        let chord_index = (K_CHORD_NUM_CHORDS as f32 - 1.0)
            .min(0.0f32.max(p.harmonics * K_CHORD_NUM_CHORDS as f32))
            .floor() as usize;

        let mut harmonics = [0.0f32; K_CHORD_NUM_HARMONICS * 2 + 2];
        let mut note_amplitudes = [0.0f32; K_CHORD_NUM_VOICES];
        let registration = (1.0 - self.morph_lp * 2.15).max(0.0);

        Self::compute_registration(registration, &mut harmonics);
        harmonics[K_CHORD_NUM_HARMONICS * 2] = 0.0;

        let mut ratios = [0.0f32; K_CHORD_NUM_VOICES];
        // SAFETY: engine-owned region.
        let all_ratios = unsafe { ram.f32s(self.ratios, K_CHORD_NUM_CHORDS * K_CHORD_NUM_NOTES) };
        let base_ratio =
            &all_ratios[chord_index * K_CHORD_NUM_NOTES..(chord_index + 1) * K_CHORD_NUM_NOTES];
        let aux_note_mask = Self::compute_chord_inversion(
            base_ratio,
            self.timbre_lp,
            &mut ratios,
            &mut note_amplitudes,
        );

        out.fill(0.0);
        aux.fill(0.0);

        let f0 = note_to_frequency(p.note) * 0.998;
        let waveform = ((self.morph_lp - 0.535) * 2.15).max(0.0);
        let table = wavetable();

        for note in 0..K_CHORD_NUM_VOICES {
            let wavetable_amount = constrain(50.0 * (self.morph_lp - FADE_POINT[note]), 0.0, 1.0);
            let mut divide_down_amount = 1.0 - wavetable_amount;
            let destination: &mut [f32] = if (1 << note) & aux_note_mask != 0 {
                &mut aux[..size]
            } else {
                &mut out[..size]
            };

            let note_f0 = f0 * ratios[note];
            let divide_down_gain = constrain(4.0 - note_f0 * 32.0, 0.0, 1.0);
            divide_down_amount *= divide_down_gain;

            if wavetable_amount != 0.0 {
                self.wavetable_voice[note].render(
                    note_f0 * 1.004,
                    note_amplitudes[note] * wavetable_amount,
                    waveform,
                    &table,
                    destination,
                );
            }

            if divide_down_amount != 0.0 {
                self.divide_down_voice[note].render(
                    note_f0,
                    &harmonics,
                    note_amplitudes[note] * divide_down_amount,
                    destination,
                );
            }
        }

        for i in 0..size {
            out[i] += aux[i];
            aux[i] *= 3.0;
        }
    }
}
