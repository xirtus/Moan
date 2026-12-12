// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/vosim_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Two sinewaves multiplied by and sync'ed to a carrier. (Commented out of the
//! grain engine upstream; kept for completeness.)
#![allow(dead_code)]
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct VosimOscillator {
    carrier_phase: f32,
    formant_1_phase: f32,
    formant_2_phase: f32,
    carrier_frequency: f32,
    formant_1_frequency: f32,
    formant_2_frequency: f32,
    carrier_shape: f32,
}

#[inline(always)]
fn sine(phase: f32) -> f32 {
    interpolate_wrap(&LUT_SINE, phase, 1024.0)
}

impl VosimOscillator {
    pub fn init(&mut self) {
        *self = VosimOscillator::default();
    }

    pub fn render(
        &mut self,
        carrier_frequency: f32,
        formant_frequency_1: f32,
        formant_frequency_2: f32,
        carrier_shape: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let carrier_frequency = carrier_frequency.min(K_MAX_FREQUENCY);
        let formant_frequency_1 = formant_frequency_1.min(K_MAX_FREQUENCY);
        let formant_frequency_2 = formant_frequency_2.min(K_MAX_FREQUENCY);

        let mut f0_modulation =
            ParameterInterpolator::new(self.carrier_frequency, carrier_frequency, size);
        let mut f1_modulation =
            ParameterInterpolator::new(self.formant_1_frequency, formant_frequency_1, size);
        let mut f2_modulation =
            ParameterInterpolator::new(self.formant_2_frequency, formant_frequency_2, size);
        let mut carrier_shape_modulation =
            ParameterInterpolator::new(self.carrier_shape, carrier_shape, size);

        for o in out.iter_mut() {
            let f0 = f0_modulation.next();
            let f1 = f1_modulation.next();
            let f2 = f2_modulation.next();

            // (sic) the C++ advances the carrier with the un-interpolated frequency.
            self.carrier_phase += carrier_frequency;
            if self.carrier_phase >= 1.0 {
                self.carrier_phase -= 1.0;
                let reset_time = self.carrier_phase / f0;
                self.formant_1_phase = reset_time * f1;
                self.formant_2_phase = reset_time * f2;
            } else {
                self.formant_1_phase += f1;
                if self.formant_1_phase >= 1.0 {
                    self.formant_1_phase -= 1.0;
                }
                self.formant_2_phase += f2;
                if self.formant_2_phase >= 1.0 {
                    self.formant_2_phase -= 1.0;
                }
            }

            let carrier = sine(self.carrier_phase * 0.5 + 0.25) + 1.0;
            let reset_phase = 0.75 - 0.25 * carrier_shape_modulation.next();
            let reset_amplitude = sine(reset_phase);
            let formant_0 = sine(self.formant_1_phase + reset_phase) - reset_amplitude;
            let formant_1 = sine(self.formant_2_phase + reset_phase) - reset_amplitude;
            *o = carrier * (formant_0 + formant_1) * 0.25 + reset_amplitude;
        }
        self.carrier_frequency = f0_modulation.value;
        self.formant_1_frequency = f1_modulation.value;
        self.formant_2_frequency = f2_modulation.value;
        self.carrier_shape = carrier_shape_modulation.value;
    }
}
