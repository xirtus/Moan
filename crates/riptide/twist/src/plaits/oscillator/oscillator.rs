// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/oscillator.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! Single waveform oscillator. Can optionally do audio-rate linear FM, with through-zero
//! capabilities (negative frequencies).
use crate::plaits::stmlib::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscillatorShape {
    ImpulseTrain,
    Saw,
    Triangle,
    Slope,
    Square,
    SquareBright,
    SquareDark,
    SquareTriangle,
}

pub const K_MAX_FREQUENCY: f32 = 0.25;
pub const K_MIN_FREQUENCY: f32 = 0.000001;

#[derive(Clone, Copy, Default)]
pub struct Oscillator {
    phase: f32,
    next_sample: f32,
    lp_state: f32,
    hp_state: f32,
    high: bool,
    frequency: f32,
    pw: f32,
}

impl Oscillator {
    pub fn init(&mut self) {
        self.phase = 0.5;
        self.next_sample = 0.0;
        self.lp_state = 1.0;
        self.hp_state = 0.0;
        self.high = true;
        self.frequency = 0.001;
        self.pw = 0.5;
    }

    /// `Render<shape>(frequency, pw, out, size)` (no external FM).
    pub fn render(&mut self, shape: OscillatorShape, frequency: f32, pw: f32, out: &mut [f32]) {
        self.render_internal(shape, false, false, frequency, pw, None, out);
    }

    /// `Render<shape>(frequency, pw, fm, out, size)`: through-zero FM when `fm` is given.
    pub fn render_fm(
        &mut self,
        shape: OscillatorShape,
        frequency: f32,
        pw: f32,
        fm: Option<&[f32]>,
        out: &mut [f32],
    ) {
        match fm {
            None => self.render_internal(shape, false, false, frequency, pw, None, out),
            Some(_) => self.render_internal(shape, true, true, frequency, pw, fm, out),
        }
    }

    #[inline(always)]
    fn render_internal(
        &mut self,
        shape: OscillatorShape,
        has_external_fm: bool,
        through_zero_fm: bool,
        frequency: f32,
        pw: f32,
        external_fm: Option<&[f32]>,
        out: &mut [f32],
    ) {
        use OscillatorShape::*;
        let size = out.len();
        let mut frequency = frequency;
        let mut pw = pw;
        if !has_external_fm {
            if !through_zero_fm {
                frequency = constrain(frequency, K_MIN_FREQUENCY, K_MAX_FREQUENCY);
            } else {
                frequency = constrain(frequency, -K_MAX_FREQUENCY, K_MAX_FREQUENCY);
            }
            pw = constrain(pw, frequency.abs() * 2.0, 1.0 - 2.0 * frequency.abs());
        }

        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);

        let mut next_sample = self.next_sample;

        for (n, o) in out.iter_mut().enumerate() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let mut frequency = fm.next();
            if has_external_fm {
                frequency *= 1.0 + external_fm.map_or(0.0, |f| f[n]);
                if !through_zero_fm {
                    frequency = constrain(frequency, K_MIN_FREQUENCY, K_MAX_FREQUENCY);
                } else {
                    frequency = constrain(frequency, -K_MAX_FREQUENCY, K_MAX_FREQUENCY);
                }
            }
            let mut pw = if shape == SquareTriangle || shape == Triangle {
                0.5
            } else {
                pwm.next()
            };
            if has_external_fm {
                pw = constrain(pw, frequency.abs() * 2.0, 1.0 - 2.0 * frequency.abs());
            }
            self.phase += frequency;

            if shape <= Saw {
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    let t = self.phase / frequency;
                    this_sample -= this_blep_sample(t);
                    next_sample -= next_blep_sample(t);
                } else if through_zero_fm && self.phase < 0.0 {
                    let t = self.phase / frequency;
                    self.phase += 1.0;
                    this_sample += this_blep_sample(t);
                    next_sample += next_blep_sample(t);
                }
                next_sample += self.phase;
                if shape == Saw {
                    *o = 2.0 * this_sample - 1.0;
                } else {
                    self.lp_state += 0.25 * ((self.hp_state - this_sample) - self.lp_state);
                    *o = 4.0 * self.lp_state;
                    self.hp_state = this_sample;
                }
            } else if shape <= Slope {
                let mut slope_up = 2.0f32;
                let mut slope_down = 2.0f32;
                if shape == Slope {
                    slope_up = 1.0 / pw;
                    slope_down = 1.0 / (1.0 - pw);
                }
                if self.high ^ (self.phase < pw) {
                    let t = (self.phase - pw) / frequency;
                    let mut discontinuity = (slope_up + slope_down) * frequency;
                    if through_zero_fm && frequency < 0.0 {
                        discontinuity = -discontinuity;
                    }
                    this_sample -= this_integrated_blep_sample(t) * discontinuity;
                    next_sample -= next_integrated_blep_sample(t) * discontinuity;
                    self.high = self.phase < pw;
                }
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    let t = self.phase / frequency;
                    let discontinuity = (slope_up + slope_down) * frequency;
                    this_sample += this_integrated_blep_sample(t) * discontinuity;
                    next_sample += next_integrated_blep_sample(t) * discontinuity;
                    self.high = true;
                } else if through_zero_fm && self.phase < 0.0 {
                    let t = self.phase / frequency;
                    self.phase += 1.0;
                    let discontinuity = (slope_up + slope_down) * frequency;
                    this_sample -= this_integrated_blep_sample(t) * discontinuity;
                    next_sample -= next_integrated_blep_sample(t) * discontinuity;
                    self.high = false;
                }
                next_sample += if self.high {
                    self.phase * slope_up
                } else {
                    1.0 - (self.phase - pw) * slope_down
                };
                *o = 2.0 * this_sample - 1.0;
            } else {
                if self.high ^ (self.phase >= pw) {
                    let t = (self.phase - pw) / frequency;
                    let mut discontinuity = 1.0f32;
                    if through_zero_fm && frequency < 0.0 {
                        discontinuity = -discontinuity;
                    }
                    this_sample += this_blep_sample(t) * discontinuity;
                    next_sample += next_blep_sample(t) * discontinuity;
                    self.high = self.phase >= pw;
                }
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    let t = self.phase / frequency;
                    this_sample -= this_blep_sample(t);
                    next_sample -= next_blep_sample(t);
                    self.high = false;
                } else if through_zero_fm && self.phase < 0.0 {
                    let t = self.phase / frequency;
                    self.phase += 1.0;
                    this_sample += this_blep_sample(t);
                    next_sample += next_blep_sample(t);
                    self.high = true;
                }
                next_sample += if self.phase < pw { 0.0 } else { 1.0 };

                if shape == SquareTriangle {
                    let integrator_coefficient = frequency * 0.0625;
                    this_sample = 128.0 * (this_sample - 0.5);
                    self.lp_state += integrator_coefficient * (this_sample - self.lp_state);
                    *o = self.lp_state;
                } else if shape == SquareDark {
                    let integrator_coefficient = frequency * 2.0;
                    this_sample = 4.0 * (this_sample - 0.5);
                    self.lp_state += integrator_coefficient * (this_sample - self.lp_state);
                    *o = self.lp_state;
                } else if shape == SquareBright {
                    let integrator_coefficient = frequency * 2.0;
                    this_sample = 2.0 * this_sample - 1.0;
                    self.lp_state += integrator_coefficient * (this_sample - self.lp_state);
                    *o = (this_sample - self.lp_state) * 0.5;
                } else {
                    this_sample = 2.0 * this_sample - 1.0;
                    *o = this_sample;
                }
            }
        }
        self.next_sample = next_sample;
        self.frequency = fm.value;
        self.pw = pwm.value;
    }
}
