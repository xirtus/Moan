// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/formant_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Sinewave with aliasing-free phase reset. (Not used by the Surge engine set; kept
//! for completeness.)
#![allow(dead_code)]
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct FormantOscillator {
    carrier_phase: f32,
    formant_phase: f32,
    next_sample: f32,
    carrier_frequency: f32,
    formant_frequency: f32,
    phase_shift: f32,
}

#[inline(always)]
fn sine(phase: f32) -> f32 {
    interpolate_wrap(&LUT_SINE, phase, 1024.0)
}

impl FormantOscillator {
    pub fn init(&mut self) {
        self.carrier_phase = 0.0;
        self.formant_phase = 0.0;
        self.next_sample = 0.0;
        self.carrier_frequency = 0.0;
        self.formant_frequency = 0.01;
        self.phase_shift = 0.0;
    }

    pub fn render(
        &mut self,
        carrier_frequency: f32,
        formant_frequency: f32,
        phase_shift: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let carrier_frequency = if carrier_frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            carrier_frequency
        };
        let formant_frequency = if formant_frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            formant_frequency
        };

        let mut carrier_fm =
            ParameterInterpolator::new(self.carrier_frequency, carrier_frequency, size);
        let mut formant_fm =
            ParameterInterpolator::new(self.formant_frequency, formant_frequency, size);
        let mut pm = ParameterInterpolator::new(self.phase_shift, phase_shift, size);

        let mut next_sample = self.next_sample;

        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let carrier_frequency = carrier_fm.next();
            let formant_frequency = formant_fm.next();

            self.carrier_phase += carrier_frequency;

            if self.carrier_phase >= 1.0 {
                self.carrier_phase -= 1.0;
                let reset_time = self.carrier_phase / carrier_frequency;

                let formant_phase_at_reset =
                    self.formant_phase + (1.0 - reset_time) * formant_frequency;
                let before = sine(formant_phase_at_reset + pm.subsample(1.0 - reset_time));
                let after = sine(0.0 + pm.subsample(1.0));
                let discontinuity = after - before;
                this_sample += discontinuity * this_blep_sample(reset_time);
                next_sample += discontinuity * next_blep_sample(reset_time);
                self.formant_phase = reset_time * formant_frequency;
            } else {
                self.formant_phase += formant_frequency;
                if self.formant_phase >= 1.0 {
                    self.formant_phase -= 1.0;
                }
            }

            let phase_shift = pm.next();
            next_sample += sine(self.formant_phase + phase_shift);

            *o = this_sample;
        }
        self.next_sample = next_sample;
        self.carrier_frequency = carrier_fm.value;
        self.formant_frequency = formant_fm.value;
        self.phase_shift = pm.value;
    }
}
