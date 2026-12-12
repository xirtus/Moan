// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/variable_saw_oscillator.h` (Copyright 2016 Emilie Gillet,
//! MIT licence). Saw with variable slope or notch.
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::stmlib::*;

pub const K_VARIABLE_SAW_NOTCH_DEPTH: f32 = 0.2;

#[derive(Clone, Copy, Default)]
pub struct VariableSawOscillator {
    phase: f32,
    next_sample: f32,
    previous_pw: f32,
    high: bool,
    frequency: f32,
    pw: f32,
    waveshape: f32,
}

impl VariableSawOscillator {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.next_sample = 0.0;
        self.previous_pw = 0.5;
        self.high = false;
        self.frequency = 0.01;
        self.pw = 0.5;
        self.waveshape = 0.0;
    }

    pub fn render(&mut self, frequency: f32, pw: f32, waveshape: f32, out: &mut [f32]) {
        let size = out.len();
        let frequency = if frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            frequency
        };
        let pw = if frequency >= 0.25 {
            0.5
        } else {
            constrain(pw, frequency * 2.0, 1.0 - 2.0 * frequency)
        };

        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);
        let mut waveshape_modulation = ParameterInterpolator::new(self.waveshape, waveshape, size);

        let mut next_sample = self.next_sample;

        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let frequency = fm.next();
            let pw = pwm.next();
            let waveshape = waveshape_modulation.next();
            let triangle_amount = waveshape;
            let notch_amount = 1.0 - waveshape;
            let slope_up = 1.0 / pw;
            let slope_down = 1.0 / (1.0 - pw);

            self.phase += frequency;

            if !self.high && self.phase >= pw {
                let triangle_step = (slope_up + slope_down) * frequency * triangle_amount;
                let notch = (K_VARIABLE_SAW_NOTCH_DEPTH + 1.0 - pw) * notch_amount;
                let t = (self.phase - pw) / (self.previous_pw - pw + frequency);
                this_sample += notch * this_blep_sample(t);
                next_sample += notch * next_blep_sample(t);
                this_sample -= triangle_step * this_integrated_blep_sample(t);
                next_sample -= triangle_step * next_integrated_blep_sample(t);
                self.high = true;
            } else if self.phase >= 1.0 {
                self.phase -= 1.0;
                let triangle_step = (slope_up + slope_down) * frequency * triangle_amount;
                let notch = (K_VARIABLE_SAW_NOTCH_DEPTH + 1.0) * notch_amount;
                let t = self.phase / frequency;
                this_sample -= notch * this_blep_sample(t);
                next_sample -= notch * next_blep_sample(t);
                this_sample += triangle_step * this_integrated_blep_sample(t);
                next_sample += triangle_step * next_integrated_blep_sample(t);
                self.high = false;
            }

            next_sample += Self::compute_naive_sample(
                self.phase,
                pw,
                slope_up,
                slope_down,
                triangle_amount,
                notch_amount,
            );
            self.previous_pw = pw;

            *o = (2.0 * this_sample - 1.0) / (1.0 + K_VARIABLE_SAW_NOTCH_DEPTH);
        }

        self.next_sample = next_sample;
        self.frequency = fm.value;
        self.pw = pwm.value;
        self.waveshape = waveshape_modulation.value;
    }

    #[inline(always)]
    fn compute_naive_sample(
        phase: f32,
        pw: f32,
        slope_up: f32,
        slope_down: f32,
        triangle_amount: f32,
        notch_amount: f32,
    ) -> f32 {
        let notch_saw = if phase < pw {
            phase
        } else {
            1.0 + K_VARIABLE_SAW_NOTCH_DEPTH
        };
        let triangle = if phase < pw {
            phase * slope_up
        } else {
            1.0 - (phase - pw) * slope_down
        };
        notch_saw * notch_amount + triangle * triangle_amount
    }
}
