// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/variable_shape_oscillator.h` (Copyright 2016 Emilie Gillet,
//! MIT licence). Continuously variable waveform: triangle > saw > square. Both square and
//! triangle have variable slope / pulse-width. Additionally, the phase resets can be locked
//! to a master frequency.
use super::oscillator::K_MAX_FREQUENCY;
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, Default)]
pub struct VariableShapeOscillator {
    master_phase: f32,
    slave_phase: f32,
    next_sample: f32,
    previous_pw: f32,
    high: bool,
    master_frequency: f32,
    slave_frequency: f32,
    pw: f32,
    waveshape: f32,
}

impl VariableShapeOscillator {
    pub fn init(&mut self) {
        self.master_phase = 0.0;
        self.slave_phase = 0.0;
        self.next_sample = 0.0;
        self.previous_pw = 0.5;
        self.high = false;
        self.master_frequency = 0.0;
        self.slave_frequency = 0.01;
        self.pw = 0.5;
        self.waveshape = 0.0;
    }

    /// `Render<enable_sync>(master_frequency, frequency, pw, waveshape, out, size)`.
    pub fn render(
        &mut self,
        enable_sync: bool,
        master_frequency: f32,
        frequency: f32,
        pw: f32,
        waveshape: f32,
        out: &mut [f32],
    ) {
        let size = out.len();
        let master_frequency = if master_frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            master_frequency
        };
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

        let mut master_fm =
            ParameterInterpolator::new(self.master_frequency, master_frequency, size);
        let mut fm = ParameterInterpolator::new(self.slave_frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);
        let mut waveshape_modulation = ParameterInterpolator::new(self.waveshape, waveshape, size);

        let mut next_sample = self.next_sample;

        for o in out.iter_mut() {
            let mut reset = false;
            let mut transition_during_reset = false;
            let mut reset_time = 0.0f32;

            let mut this_sample = next_sample;
            next_sample = 0.0;

            let master_frequency = master_fm.next();
            let slave_frequency = fm.next();
            let pw = pwm.next();
            let waveshape = waveshape_modulation.next();
            let square_amount = (waveshape - 0.5).max(0.0) * 2.0;
            let triangle_amount = (1.0 - waveshape * 2.0).max(0.0);
            let slope_up = 1.0 / pw;
            let slope_down = 1.0 / (1.0 - pw);

            if enable_sync {
                self.master_phase += master_frequency;
                if self.master_phase >= 1.0 {
                    self.master_phase -= 1.0;
                    reset_time = self.master_phase / master_frequency;

                    let mut slave_phase_at_reset =
                        self.slave_phase + (1.0 - reset_time) * slave_frequency;
                    reset = true;
                    if slave_phase_at_reset >= 1.0 {
                        slave_phase_at_reset -= 1.0;
                        transition_during_reset = true;
                    }
                    if !self.high && slave_phase_at_reset >= pw {
                        transition_during_reset = true;
                    }
                    let value = Self::compute_naive_sample(
                        slave_phase_at_reset,
                        pw,
                        slope_up,
                        slope_down,
                        triangle_amount,
                        square_amount,
                    );
                    this_sample -= value * this_blep_sample(reset_time);
                    next_sample -= value * next_blep_sample(reset_time);
                }
            }

            self.slave_phase += slave_frequency;
            // As in C++: the loop always leaves through one of its `break`s.
            #[allow(clippy::while_immutable_condition)]
            while transition_during_reset || !reset {
                if !self.high {
                    if self.slave_phase < pw {
                        break;
                    }
                    let t = (self.slave_phase - pw) / (self.previous_pw - pw + slave_frequency);
                    let mut triangle_step = (slope_up + slope_down) * slave_frequency;
                    triangle_step *= triangle_amount;

                    this_sample += square_amount * this_blep_sample(t);
                    next_sample += square_amount * next_blep_sample(t);
                    this_sample -= triangle_step * this_integrated_blep_sample(t);
                    next_sample -= triangle_step * next_integrated_blep_sample(t);
                    self.high = true;
                }

                if self.high {
                    if self.slave_phase < 1.0 {
                        break;
                    }
                    self.slave_phase -= 1.0;
                    let t = self.slave_phase / slave_frequency;
                    let mut triangle_step = (slope_up + slope_down) * slave_frequency;
                    triangle_step *= triangle_amount;

                    this_sample -= (1.0 - triangle_amount) * this_blep_sample(t);
                    next_sample -= (1.0 - triangle_amount) * next_blep_sample(t);
                    this_sample += triangle_step * this_integrated_blep_sample(t);
                    next_sample += triangle_step * next_integrated_blep_sample(t);
                    self.high = false;
                }
            }

            if enable_sync && reset {
                self.slave_phase = reset_time * slave_frequency;
                self.high = false;
            }

            next_sample += Self::compute_naive_sample(
                self.slave_phase,
                pw,
                slope_up,
                slope_down,
                triangle_amount,
                square_amount,
            );
            self.previous_pw = pw;

            *o = 2.0 * this_sample - 1.0;
        }

        self.next_sample = next_sample;
        self.master_frequency = master_fm.value;
        self.slave_frequency = fm.value;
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
        square_amount: f32,
    ) -> f32 {
        let mut saw = phase;
        let square = if phase < pw { 0.0 } else { 1.0 };
        let triangle = if phase < pw {
            phase * slope_up
        } else {
            1.0 - (phase - pw) * slope_down
        };
        saw += (square - saw) * square_amount;
        saw += (triangle - saw) * triangle_amount;
        saw
    }
}
