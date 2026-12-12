// SPDX-License-Identifier: MIT
//! Plaits `AdditiveEngine`: 24 integer harmonics (OUT) and 8 organ drawbar harmonics (AUX).

use crate::lumen::plaits::osc::HarmonicOscillator;
use crate::lumen::plaits::resources::LUT_SINE;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters};
use crate::lumen::stmlib::*;

const NUM_HARMONICS: usize = 36;
const INTEGER_HARMONICS: [usize; 24] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
const ORGAN_HARMONICS: [usize; 8] = [0, 1, 2, 3, 5, 7, 9, 11];

pub struct AdditiveEngine {
    harmonic_oscillator: [HarmonicOscillator<12>; 3],
    amplitudes: [f32; NUM_HARMONICS],
}

impl Default for AdditiveEngine {
    fn default() -> Self {
        AdditiveEngine { harmonic_oscillator: Default::default(), amplitudes: [0.0; NUM_HARMONICS] }
    }
}

fn update_amplitudes(centroid: f32, slope: f32, bumps: f32, amplitudes: &mut [f32], indices: &[usize]) {
    let n = indices.len() as f32 - 1.0;
    let margin = (1.0 / slope - 1.0) / (1.0 + bumps);
    let center = centroid * (n + margin) - 0.5 * margin;
    let mut sum = 0.001f32;
    for (i, &j) in indices.iter().enumerate() {
        let order = (i as f32 - center).abs() * slope;
        let mut gain = 1.0 - order;
        gain += gain.abs();
        gain *= gain;
        let b = 0.25 + order * bumps;
        let bump_factor = 1.0 + interpolate_wrap(&LUT_SINE, b, 1024.0);
        gain *= bump_factor;
        gain *= gain;
        gain *= gain;
        one_pole(&mut amplitudes[j], gain, 0.001);
        sum += amplitudes[j];
    }
    sum = 1.0 / sum;
    for &j in indices {
        amplitudes[j] *= sum;
    }
}

impl Engine for AdditiveEngine {
    fn init(&mut self) {
        self.amplitudes = [0.0; NUM_HARMONICS];
        for h in self.harmonic_oscillator.iter_mut() {
            h.init();
        }
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let f0 = note_to_frequency(p.note);
        let centroid = p.timbre;
        let raw_bumps = p.harmonics;
        let raw_slope = (1.0 - 0.6 * raw_bumps) * p.morph;
        let slope = 0.01 + 1.99 * raw_slope * raw_slope * raw_slope;
        let bumps = 16.0 * raw_bumps * raw_bumps;
        update_amplitudes(centroid, slope, bumps, &mut self.amplitudes[..], &INTEGER_HARMONICS);
        self.harmonic_oscillator[0].render(1, f0, &self.amplitudes[0..12], out);
        self.harmonic_oscillator[1].render(13, f0, &self.amplitudes[12..24], out);
        update_amplitudes(centroid, slope, bumps, &mut self.amplitudes[24..], &ORGAN_HARMONICS);
        self.harmonic_oscillator[2].render(1, f0, &self.amplitudes[24..36], aux);
    }
}
