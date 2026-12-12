// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/grainlet_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). A phase-distorted single cycle sine * another continuously running sine, the
//! whole thing synced to a main oscillator.
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct GrainletOscillator {
    carrier_phase: f32,
    formant_phase: f32,
    next_sample: f32,
    carrier_frequency: f32,
    formant_frequency: f32,
    carrier_shape: f32,
    carrier_bleed: f32,
}

#[inline(always)]
fn sine(phase: f32) -> f32 {
    interpolate_wrap(&LUT_SINE, phase, 1024.0)
}

#[inline(always)]
fn carrier(phase: f32, shape: f32) -> f32 {
    let mut phase = phase;
    let (shape_integral, shape_fractional) = integral_fractional(shape * 3.0);
    let mut t = 1.0 - shape_fractional;

    if shape_integral == 0 {
        phase *= 1.0 + t * t * t * 15.0;
        if phase >= 1.0 {
            phase = 1.0;
        }
        phase += 0.75;
    } else if shape_integral == 1 {
        let breakpoint = 0.001 + 0.499 * t * t * t;
        if phase < breakpoint {
            phase *= 0.5 / breakpoint;
        } else {
            phase = 0.5 + (phase - breakpoint) * 0.5 / (1.0 - breakpoint);
        }
        phase += 0.75;
    } else {
        t = 1.0 - t;
        phase = 0.25 + phase * (0.5 + t * t * t * 14.5);
        if phase >= 0.75 {
            phase = 0.75;
        }
    }
    (sine(phase) + 1.0) * 0.25
}

#[inline(always)]
fn grainlet(carrier_phase: f32, formant_phase: f32, shape: f32, bleed: f32) -> f32 {
    let c = carrier(carrier_phase, shape);
    let formant = sine(formant_phase);
    c * (formant + bleed) / (1.0 + bleed)
}

impl GrainletOscillator {
    pub fn init(&mut self) {
        self.carrier_phase = 0.0;
        self.formant_phase = 0.0;
        self.next_sample = 0.0;
        self.carrier_frequency = 0.0;
        self.formant_frequency = 0.0;
        self.carrier_shape = 0.0;
        self.carrier_bleed = 0.0;
    }

    pub fn render(
        &mut self,
        carrier_frequency: f32,
        formant_frequency: f32,
        carrier_shape: f32,
        carrier_bleed: f32,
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
        let mut carrier_bleed_modulation =
            ParameterInterpolator::new(self.carrier_bleed, carrier_bleed, size);

        let mut next_sample = self.next_sample;

        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let f0 = carrier_frequency_modulation.next();
            let f1 = formant_frequency_modulation.next();

            self.carrier_phase += f0;
            let reset = self.carrier_phase >= 1.0;

            if reset {
                self.carrier_phase -= 1.0;
                let reset_time = self.carrier_phase / f0;
                let before = grainlet(
                    1.0,
                    self.formant_phase + (1.0 - reset_time) * f1,
                    carrier_shape_modulation.subsample(1.0 - reset_time),
                    carrier_bleed_modulation.subsample(1.0 - reset_time),
                );
                let after = grainlet(
                    0.0,
                    0.0,
                    carrier_shape_modulation.subsample(1.0),
                    carrier_bleed_modulation.subsample(1.0),
                );
                let discontinuity = after - before;
                this_sample += discontinuity * this_blep_sample(reset_time);
                next_sample += discontinuity * next_blep_sample(reset_time);
                self.formant_phase = reset_time * f1;
            } else {
                self.formant_phase += f1;
                if self.formant_phase >= 1.0 {
                    self.formant_phase -= 1.0;
                }
            }

            next_sample += grainlet(
                self.carrier_phase,
                self.formant_phase,
                carrier_shape_modulation.next(),
                carrier_bleed_modulation.next(),
            );
            *o = this_sample;
        }

        self.next_sample = next_sample;
        self.carrier_frequency = carrier_frequency_modulation.value;
        self.formant_frequency = formant_frequency_modulation.value;
        self.carrier_shape = carrier_shape_modulation.value;
        self.carrier_bleed = carrier_bleed_modulation.value;
    }
}
