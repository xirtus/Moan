// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/z_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Sinewave multiplied by and sync'ed to a carrier.
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct ZOscillator {
    carrier_phase: f32,
    discontinuity_phase: f32,
    formant_phase: f32,
    next_sample: f32,
    carrier_frequency: f32,
    formant_frequency: f32,
    carrier_shape: f32,
    mode: f32,
}

#[inline(always)]
fn sine(phase: f32) -> f32 {
    interpolate_wrap(&LUT_SINE, phase, 1024.0)
}

#[inline(always)]
fn z(c: f32, d: f32, f: f32, shape: f32, mode: f32) -> f32 {
    let mut ramp_down = 0.5 * (1.0 + sine(0.5 * d + 0.25));

    let offset;
    let phase_shift;
    if mode < 0.333 {
        offset = 1.0;
        phase_shift = 0.25 + mode * 1.50;
    } else if mode < 0.666 {
        phase_shift = 0.7495 - (mode - 0.33) * 0.75;
        offset = -sine(phase_shift);
    } else {
        phase_shift = 0.7495 - (mode - 0.33) * 0.75;
        offset = 0.001;
    }

    let discontinuity = sine(f + phase_shift);
    let contour = if shape < 0.5 {
        let shape = shape * 2.0;
        if c >= 0.5 {
            ramp_down *= shape;
        }
        1.0 + (sine(c + 0.25) - 1.0) * shape
    } else {
        sine(c + shape * 0.5)
    };
    (ramp_down * (offset + discontinuity) - offset) * contour
}

impl ZOscillator {
    pub fn init(&mut self) {
        *self = ZOscillator::default();
    }

    pub fn render(
        &mut self,
        carrier_frequency: f32,
        formant_frequency: f32,
        carrier_shape: f32,
        mode: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let carrier_frequency = if carrier_frequency >= K_MAX_FREQUENCY * 0.5 {
            K_MAX_FREQUENCY * 0.5
        } else {
            carrier_frequency
        };
        let formant_frequency = if formant_frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            formant_frequency
        };

        let mut carrier_frequency_modulation =
            ParameterInterpolator::new(self.carrier_frequency, carrier_frequency, size);
        let mut formant_frequency_modulation =
            ParameterInterpolator::new(self.formant_frequency, formant_frequency, size);
        let mut carrier_shape_modulation =
            ParameterInterpolator::new(self.carrier_shape, carrier_shape, size);
        let mut mode_modulation = ParameterInterpolator::new(self.mode, mode, size);

        let mut next_sample = self.next_sample;

        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let f0 = carrier_frequency_modulation.next();
            let f1 = formant_frequency_modulation.next();

            self.discontinuity_phase += 2.0 * f0;
            self.carrier_phase += f0;
            let reset = self.discontinuity_phase >= 1.0;

            if reset {
                self.discontinuity_phase -= 1.0;
                let reset_time = self.discontinuity_phase / (2.0 * f0);

                let carrier_phase_before = if self.carrier_phase >= 1.0 { 1.0 } else { 0.5 };
                let carrier_phase_after = if self.carrier_phase >= 1.0 { 0.0 } else { 0.5 };
                let before = z(
                    carrier_phase_before,
                    1.0,
                    self.formant_phase + (1.0 - reset_time) * f1,
                    carrier_shape_modulation.subsample(1.0 - reset_time),
                    mode_modulation.subsample(1.0 - reset_time),
                );
                let after = z(
                    carrier_phase_after,
                    0.0,
                    0.0,
                    carrier_shape_modulation.subsample(1.0),
                    mode_modulation.subsample(1.0),
                );
                let discontinuity = after - before;
                this_sample += discontinuity * this_blep_sample(reset_time);
                next_sample += discontinuity * next_blep_sample(reset_time);
                self.formant_phase = reset_time * f1;

                if self.carrier_phase > 1.0 {
                    self.carrier_phase = self.discontinuity_phase * 0.5;
                }
            } else {
                self.formant_phase += f1;
                if self.formant_phase >= 1.0 {
                    self.formant_phase -= 1.0;
                }
            }

            if self.carrier_phase >= 1.0 {
                self.carrier_phase -= 1.0;
            }

            next_sample += z(
                self.carrier_phase,
                self.discontinuity_phase,
                self.formant_phase,
                carrier_shape_modulation.next(),
                mode_modulation.next(),
            );
            *o = this_sample;
        }

        self.next_sample = next_sample;
        self.carrier_frequency = carrier_frequency_modulation.value;
        self.formant_frequency = formant_frequency_modulation.value;
        self.carrier_shape = carrier_shape_modulation.value;
        self.mode = mode_modulation.value;
    }
}
