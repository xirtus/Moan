// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/physical_modelling/string_voice.{h,cc}` (Copyright 2016 Emilie Gillet,
//! MIT licence). Extended Karplus-Strong, with all the niceties from Rings.
use super::string::String;
use crate::plaits::noise::dust;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct StringVoice {
    excitation_filter: Svf,
    string: String,
    remaining_noise_samples: usize,
}

impl StringVoice {
    pub fn init(&mut self, allocator: &mut BufferAllocator, ram: RamPtr) {
        self.excitation_filter.init();
        self.string.init(allocator, ram);
        self.remaining_noise_samples = 0;
    }

    pub fn reset(&mut self, ram: RamPtr) {
        self.string.reset(ram);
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
        ram: RamPtr,
    ) {
        let size = out.len();
        let density = brightness * brightness;

        let brightness = brightness + 0.25 * accent * (1.0 - brightness);
        let damping = damping + 0.25 * accent * (1.0 - damping);

        // Synthesize excitation signal.
        if trigger || sustain {
            let range = 72.0f32;
            let f = 4.0 * f0;
            let cutoff = (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * range))
                .min(0.499);
            let q = if sustain { 1.0 } else { 0.5 };
            self.remaining_noise_samples = (1.0 / f0) as usize;
            self.excitation_filter
                .set_f_q(FrequencyApproximation::Dirty, cutoff, q);
        }

        let temp = &mut temp[..size];
        if sustain {
            let dust_f = 0.00005 + 0.99995 * density * density;
            for t in temp.iter_mut() {
                *t = dust(dust_f) * (8.0 - dust_f * 6.0) * accent;
            }
        } else if self.remaining_noise_samples != 0 {
            let noise_samples = self.remaining_noise_samples.min(size);
            self.remaining_noise_samples -= noise_samples;
            for t in temp[..noise_samples].iter_mut() {
                *t = 2.0 * random::get_float() - 1.0;
            }
            temp[noise_samples..].fill(0.0);
        } else {
            temp.fill(0.0);
        }

        self.excitation_filter
            .process_in_place(FilterMode::LowPass, temp);
        for i in 0..size {
            aux[i] += temp[i];
        }

        let non_linearity = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.35135
        } else {
            0.0
        };
        self.string
            .process(f0, non_linearity, brightness, damping, temp, out, ram);
    }
}
