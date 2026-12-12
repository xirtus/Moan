// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/physical_modelling/modal_voice.{h,cc}` (Copyright 2016 Emilie Gillet,
//! MIT licence). Simple modal synthesis voice with a mallet exciter:
//! click -> LPF -> resonator.
//!
//! The click is replaced by continuous white noise when the trigger input of the module is
//! not patched.
use super::resonator::{Resonator, ResonatorSvf, K_MAX_NUM_MODES};
use crate::plaits::noise::dust;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct ModalVoice {
    excitation_filter: ResonatorSvf<1>,
    resonator: Resonator,
}

impl ModalVoice {
    pub fn init(&mut self) {
        self.excitation_filter.init();
        self.resonator.init(0.015, K_MAX_NUM_MODES);
    }

    pub fn render(
        &mut self,
        sustain: bool,
        trigger: bool,
        accent: f32,
        f0: f32,
        structure: f32,
        brightness: f32,
        damping: f32,
        temp: &mut [f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let size = out.len();
        let temp = &mut temp[..size];
        let density = brightness * brightness;

        let brightness = brightness + 0.25 * accent * (1.0 - brightness);
        let damping = damping + 0.25 * accent * (1.0 - damping);

        let range = if sustain { 36.0 } else { 60.0 };
        let f = if sustain { 4.0 * f0 } else { 2.0 * f0 };
        let cutoff =
            (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * range)).min(0.499);
        let q = if sustain { 0.7 } else { 1.5 };

        // Synthesize excitation signal.
        if sustain {
            let dust_f = 0.00005 + 0.99995 * density * density;
            for t in temp.iter_mut() {
                *t = dust(dust_f) * (4.0 - dust_f * 3.0) * accent;
            }
        } else {
            temp.fill(0.0);
            if trigger {
                let attenuation = 1.0 - damping * 0.5;
                let amplitude = (0.12 + 0.08 * accent) * attenuation;
                temp[0] = amplitude * semitones_to_ratio(cutoff * cutoff * 24.0) / cutoff;
            }
        }
        let one = 1.0f32;
        let input: [f32; crate::plaits::K_MAX_BLOCK_SIZE] = {
            let mut b = [0.0f32; crate::plaits::K_MAX_BLOCK_SIZE];
            b[..size].copy_from_slice(temp);
            b
        };
        self.excitation_filter.process(
            FilterMode::LowPass,
            false,
            &[cutoff],
            &[q],
            &[one],
            &input[..size],
            temp,
        );
        for i in 0..size {
            aux[i] += temp[i];
        }

        self.resonator
            .process(f0, structure, brightness, damping, temp, out);
    }
}
