// SPDX-License-Identifier: MIT
//! Plaits oscillators (Copyright 2016 Emilie Gillet, MIT): polyBLEP `Oscillator`,
//! `VariableShapeOscillator`, `VariableSawOscillator`, `SineOscillator`, `FastSineOscillator`.

use super::resources::LUT_SINE;
use crate::lumen::stmlib::*;

pub const MAX_FREQUENCY: f32 = 0.25;
pub const MIN_FREQUENCY: f32 = 0.000001;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    ImpulseTrain,
    Saw,
    Triangle,
    Slope,
    Square,
    SquareBright,
    SquareDark,
    SquareTriangle,
}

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

    /// `Render<shape>(frequency, pw, fm, out, size)`: with `fm` = Some, through-zero external FM.
    pub fn render(&mut self, shape: Shape, frequency: f32, pw: f32, fm: Option<&[f32]>, out: &mut [f32]) {
        match fm {
            None => self.render_full(shape, false, false, frequency, pw, &[], out),
            Some(f) => self.render_full(shape, true, true, frequency, pw, f, out),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_full(&mut self, shape: Shape, has_external_fm: bool, through_zero_fm: bool, mut frequency: f32, mut pw: f32, external_fm: &[f32], out: &mut [f32]) {
        if !has_external_fm {
            frequency = if !through_zero_fm {
                constrain(frequency, MIN_FREQUENCY, MAX_FREQUENCY)
            } else {
                constrain(frequency, -MAX_FREQUENCY, MAX_FREQUENCY)
            };
            pw = constrain(pw, frequency.abs() * 2.0, 1.0 - 2.0 * frequency.abs());
        }
        let size = out.len();
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);
        let mut next_sample = self.next_sample;
        for i in 0..size {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let mut frequency = fm.next();
            if has_external_fm {
                frequency *= 1.0 + external_fm[i];
                frequency = if !through_zero_fm {
                    constrain(frequency, MIN_FREQUENCY, MAX_FREQUENCY)
                } else {
                    constrain(frequency, -MAX_FREQUENCY, MAX_FREQUENCY)
                };
            }
            let mut pw = if shape == Shape::SquareTriangle || shape == Shape::Triangle { 0.5 } else { pwm.next() };
            if has_external_fm {
                pw = constrain(pw, frequency.abs() * 2.0, 1.0 - 2.0 * frequency.abs());
            }
            self.phase += frequency;
            if shape <= Shape::Saw {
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
                if shape == Shape::Saw {
                    out[i] = 2.0 * this_sample - 1.0;
                } else {
                    self.lp_state += 0.25 * ((self.hp_state - this_sample) - self.lp_state);
                    out[i] = 4.0 * self.lp_state;
                    self.hp_state = this_sample;
                }
            } else if shape <= Shape::Slope {
                let (mut slope_up, mut slope_down) = (2.0f32, 2.0f32);
                if shape == Shape::Slope {
                    slope_up = 1.0 / pw;
                    slope_down = 1.0 / (1.0 - pw);
                }
                if self.high ^ (self.phase < pw) {
                    let t = (self.phase - pw) / frequency;
                    let mut d = (slope_up + slope_down) * frequency;
                    if through_zero_fm && frequency < 0.0 {
                        d = -d;
                    }
                    this_sample -= this_integrated_blep_sample(t) * d;
                    next_sample -= next_integrated_blep_sample(t) * d;
                    self.high = self.phase < pw;
                }
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    let t = self.phase / frequency;
                    let d = (slope_up + slope_down) * frequency;
                    this_sample += this_integrated_blep_sample(t) * d;
                    next_sample += next_integrated_blep_sample(t) * d;
                    self.high = true;
                } else if through_zero_fm && self.phase < 0.0 {
                    let t = self.phase / frequency;
                    self.phase += 1.0;
                    let d = (slope_up + slope_down) * frequency;
                    this_sample -= this_integrated_blep_sample(t) * d;
                    next_sample -= next_integrated_blep_sample(t) * d;
                    self.high = false;
                }
                next_sample += if self.high { self.phase * slope_up } else { 1.0 - (self.phase - pw) * slope_down };
                out[i] = 2.0 * this_sample - 1.0;
            } else {
                if self.high ^ (self.phase >= pw) {
                    let t = (self.phase - pw) / frequency;
                    let mut d = 1.0f32;
                    if through_zero_fm && frequency < 0.0 {
                        d = -d;
                    }
                    this_sample += this_blep_sample(t) * d;
                    next_sample += next_blep_sample(t) * d;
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
                match shape {
                    Shape::SquareTriangle => {
                        let c = frequency * 0.0625;
                        this_sample = 128.0 * (this_sample - 0.5);
                        self.lp_state += c * (this_sample - self.lp_state);
                        out[i] = self.lp_state;
                    }
                    Shape::SquareDark => {
                        let c = frequency * 2.0;
                        this_sample = 4.0 * (this_sample - 0.5);
                        self.lp_state += c * (this_sample - self.lp_state);
                        out[i] = self.lp_state;
                    }
                    Shape::SquareBright => {
                        let c = frequency * 2.0;
                        this_sample = 2.0 * this_sample - 1.0;
                        self.lp_state += c * (this_sample - self.lp_state);
                        out[i] = (this_sample - self.lp_state) * 0.5;
                    }
                    _ => {
                        this_sample = 2.0 * this_sample - 1.0;
                        out[i] = this_sample;
                    }
                }
            }
        }
        self.next_sample = next_sample;
        fm.done(&mut self.frequency);
        pwm.done(&mut self.pw);
    }
}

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
    pub fn init(&mut self, initphase: f32) {
        self.master_phase = initphase;
        self.slave_phase = 0.0;
        self.next_sample = 0.0;
        self.previous_pw = 0.5;
        self.high = false;
        self.master_frequency = 0.0;
        self.slave_frequency = 0.01;
        self.pw = 0.5;
        self.waveshape = 0.0;
    }

    #[inline]
    fn naive(phase: f32, pw: f32, slope_up: f32, slope_down: f32, triangle_amount: f32, square_amount: f32) -> f32 {
        let mut saw = phase;
        let square = if phase < pw { 0.0 } else { 1.0 };
        let triangle = if phase < pw { phase * slope_up } else { 1.0 - (phase - pw) * slope_down };
        saw += (square - saw) * square_amount;
        saw += (triangle - saw) * triangle_amount;
        saw
    }

    pub fn render(&mut self, enable_sync: bool, mut master_frequency: f32, mut frequency: f32, mut pw: f32, waveshape: f32, out: &mut [f32]) {
        if master_frequency >= MAX_FREQUENCY {
            master_frequency = MAX_FREQUENCY;
        }
        if frequency >= MAX_FREQUENCY {
            frequency = MAX_FREQUENCY;
        }
        if frequency >= 0.25 {
            pw = 0.5;
        } else {
            pw = constrain(pw, frequency * 2.0, 1.0 - 2.0 * frequency);
        }
        let size = out.len();
        let mut master_fm = ParameterInterpolator::new(self.master_frequency, master_frequency, size);
        let mut fm = ParameterInterpolator::new(self.slave_frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);
        let mut wsm = ParameterInterpolator::new(self.waveshape, waveshape, size);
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
            let waveshape = wsm.next();
            let square_amount = (waveshape - 0.5).max(0.0) * 2.0;
            let triangle_amount = (1.0 - waveshape * 2.0).max(0.0);
            let slope_up = 1.0 / pw;
            let slope_down = 1.0 / (1.0 - pw);
            if enable_sync {
                self.master_phase += master_frequency;
                if self.master_phase >= 1.0 {
                    self.master_phase -= 1.0;
                    reset_time = self.master_phase / master_frequency;
                    let mut at_reset = self.slave_phase + (1.0 - reset_time) * slave_frequency;
                    reset = true;
                    if at_reset >= 1.0 {
                        at_reset -= 1.0;
                        transition_during_reset = true;
                    }
                    if !self.high && at_reset >= pw {
                        transition_during_reset = true;
                    }
                    let value = Self::naive(at_reset, pw, slope_up, slope_down, triangle_amount, square_amount);
                    this_sample -= value * this_blep_sample(reset_time);
                    next_sample -= value * next_blep_sample(reset_time);
                }
            }
            self.slave_phase += slave_frequency;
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
            next_sample += Self::naive(self.slave_phase, pw, slope_up, slope_down, triangle_amount, square_amount);
            self.previous_pw = pw;
            *o = 2.0 * this_sample - 1.0;
        }
        self.next_sample = next_sample;
        master_fm.done(&mut self.master_frequency);
        fm.done(&mut self.slave_frequency);
        pwm.done(&mut self.pw);
        wsm.done(&mut self.waveshape);
    }
}

const NOTCH_DEPTH: f32 = 0.2;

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

    pub fn render(&mut self, mut frequency: f32, mut pw: f32, waveshape: f32, out: &mut [f32]) {
        if frequency >= MAX_FREQUENCY {
            frequency = MAX_FREQUENCY;
        }
        if frequency >= 0.25 {
            pw = 0.5;
        } else {
            pw = constrain(pw, frequency * 2.0, 1.0 - 2.0 * frequency);
        }
        let size = out.len();
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pwm = ParameterInterpolator::new(self.pw, pw, size);
        let mut wsm = ParameterInterpolator::new(self.waveshape, waveshape, size);
        let mut next_sample = self.next_sample;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let frequency = fm.next();
            let pw = pwm.next();
            let waveshape = wsm.next();
            let triangle_amount = waveshape;
            let notch_amount = 1.0 - waveshape;
            let slope_up = 1.0 / pw;
            let slope_down = 1.0 / (1.0 - pw);
            self.phase += frequency;
            if !self.high && self.phase >= pw {
                let triangle_step = (slope_up + slope_down) * frequency * triangle_amount;
                let notch = (NOTCH_DEPTH + 1.0 - pw) * notch_amount;
                let t = (self.phase - pw) / (self.previous_pw - pw + frequency);
                this_sample += notch * this_blep_sample(t);
                next_sample += notch * next_blep_sample(t);
                this_sample -= triangle_step * this_integrated_blep_sample(t);
                next_sample -= triangle_step * next_integrated_blep_sample(t);
                self.high = true;
            } else if self.phase >= 1.0 {
                self.phase -= 1.0;
                let triangle_step = (slope_up + slope_down) * frequency * triangle_amount;
                let notch = (NOTCH_DEPTH + 1.0) * notch_amount;
                let t = self.phase / frequency;
                this_sample -= notch * this_blep_sample(t);
                next_sample -= notch * next_blep_sample(t);
                this_sample += triangle_step * this_integrated_blep_sample(t);
                next_sample += triangle_step * next_integrated_blep_sample(t);
                self.high = false;
            }
            let phase = self.phase;
            let notch_saw = if phase < pw { phase } else { 1.0 + NOTCH_DEPTH };
            let triangle = if phase < pw { phase * slope_up } else { 1.0 - (phase - pw) * slope_down };
            next_sample += notch_saw * notch_amount + triangle * triangle_amount;
            self.previous_pw = pw;
            *o = (2.0 * this_sample - 1.0) / (1.0 + NOTCH_DEPTH);
        }
        self.next_sample = next_sample;
        fm.done(&mut self.frequency);
        pwm.done(&mut self.pw);
        wsm.done(&mut self.waveshape);
    }
}

#[derive(Clone, Copy, Default)]
pub struct SineOscillator {
    phase: f32,
    frequency: f32,
    amplitude: f32,
}

impl SineOscillator {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
        self.amplitude = 0.0;
    }
    #[inline]
    pub fn next(&mut self, mut frequency: f32) -> f32 {
        if frequency >= 0.5 {
            frequency = 0.5;
        }
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        interpolate(&LUT_SINE, self.phase, 1024.0)
    }
    #[inline]
    pub fn next_sin_cos(&mut self, mut frequency: f32, amplitude: f32) -> (f32, f32) {
        if frequency >= 0.5 {
            frequency = 0.5;
        }
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        (amplitude * interpolate(&LUT_SINE, self.phase, 1024.0), amplitude * interpolate(&LUT_SINE[256..], self.phase, 1024.0))
    }
    /// `Render(frequency, amplitude, out, size)` (additive).
    pub fn render_add(&mut self, frequency: f32, amplitude: f32, out: &mut [f32]) {
        self.render_internal(true, frequency, amplitude, out);
    }
    pub fn render(&mut self, frequency: f32, out: &mut [f32]) {
        self.render_internal(false, frequency, 1.0, out);
    }
    fn render_internal(&mut self, additive: bool, mut frequency: f32, amplitude: f32, out: &mut [f32]) {
        if frequency >= 0.5 {
            frequency = 0.5;
        }
        let size = out.len();
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut am = ParameterInterpolator::new(self.amplitude, amplitude, size);
        for o in out.iter_mut() {
            self.phase += fm.next();
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let s = interpolate(&LUT_SINE, self.phase, 1024.0);
            if additive {
                *o += am.next() * s;
            } else {
                *o = s;
            }
        }
        fm.done(&mut self.frequency);
        am.done(&mut self.amplitude);
    }
}

#[derive(Clone, Copy, Default)]
pub struct FastSineOscillator {
    x: f32,
    y: f32,
    epsilon: f32,
    amplitude: f32,
}

impl FastSineOscillator {
    pub fn init(&mut self) {
        self.x = 1.0;
        self.y = 0.0;
        self.epsilon = 0.0;
        self.amplitude = 0.0;
    }
    #[inline]
    pub fn fast_2_sin(f: f32) -> f32 {
        let f_pi = f * core::f32::consts::PI;
        f_pi * (2.0 - (2.0 * 0.96 / 6.0) * f_pi * f_pi)
    }
    pub fn render(&mut self, frequency: f32, out: &mut [f32]) {
        self.render_internal(false, frequency, 1.0, out);
    }
    pub fn render_add(&mut self, frequency: f32, amplitude: f32, out: &mut [f32]) {
        self.render_internal(true, frequency, amplitude, out);
    }
    fn render_internal(&mut self, additive: bool, mut frequency: f32, mut amplitude: f32, out: &mut [f32]) {
        if frequency >= 0.25 {
            frequency = 0.25;
            amplitude = 0.0;
        } else {
            amplitude *= 1.0 - frequency * 4.0;
        }
        let size = out.len();
        let mut epsilon = ParameterInterpolator::new(self.epsilon, Self::fast_2_sin(frequency), size);
        let mut am = ParameterInterpolator::new(self.amplitude, amplitude, size);
        let mut x = self.x;
        let mut y = self.y;
        let norm = x * x + y * y;
        if norm <= 0.5 || norm >= 2.0 {
            let scale = fast_rsqrt_carmack(norm);
            x *= scale;
            y *= scale;
        }
        for o in out.iter_mut() {
            let e = epsilon.next();
            x += e * y;
            y -= e * x;
            if additive {
                *o += am.next() * x;
            } else {
                *o = x;
            }
        }
        self.x = x;
        self.y = y;
        epsilon.done(&mut self.epsilon);
        am.done(&mut self.amplitude);
    }
}

#[inline]
fn sine_wrap(phase: f32) -> f32 {
    interpolate_wrap(&LUT_SINE, phase, 1024.0)
}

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

impl GrainletOscillator {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    fn carrier(mut phase: f32, mut shape: f32) -> f32 {
        shape *= 3.0;
        let (si, sf) = integral_fractional(shape);
        let mut t = 1.0 - sf;
        if si == 0 {
            phase *= 1.0 + t * t * t * 15.0;
            if phase >= 1.0 {
                phase = 1.0;
            }
            phase += 0.75;
        } else if si == 1 {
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
        (sine_wrap(phase) + 1.0) * 0.25
    }
    #[inline]
    fn grainlet(carrier_phase: f32, formant_phase: f32, shape: f32, bleed: f32) -> f32 {
        let carrier = Self::carrier(carrier_phase, shape);
        let formant = sine_wrap(formant_phase);
        carrier * (formant + bleed) / (1.0 + bleed)
    }
    pub fn render(&mut self, mut carrier_frequency: f32, mut formant_frequency: f32, carrier_shape: f32, carrier_bleed: f32, out: &mut [f32]) {
        if carrier_frequency >= MAX_FREQUENCY * 0.5 {
            carrier_frequency = MAX_FREQUENCY * 0.5;
        }
        if formant_frequency >= MAX_FREQUENCY {
            formant_frequency = MAX_FREQUENCY;
        }
        let size = out.len();
        let mut cfm = ParameterInterpolator::new(self.carrier_frequency, carrier_frequency, size);
        let mut ffm = ParameterInterpolator::new(self.formant_frequency, formant_frequency, size);
        let mut csm = ParameterInterpolator::new(self.carrier_shape, carrier_shape, size);
        let mut cbm = ParameterInterpolator::new(self.carrier_bleed, carrier_bleed, size);
        let mut next_sample = self.next_sample;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let f0 = cfm.next();
            let f1 = ffm.next();
            self.carrier_phase += f0;
            if self.carrier_phase >= 1.0 {
                self.carrier_phase -= 1.0;
                let reset_time = self.carrier_phase / f0;
                let before = Self::grainlet(1.0, self.formant_phase + (1.0 - reset_time) * f1, csm.subsample(1.0 - reset_time), cbm.subsample(1.0 - reset_time));
                let after = Self::grainlet(0.0, 0.0, csm.subsample(1.0), cbm.subsample(1.0));
                let d = after - before;
                this_sample += d * this_blep_sample(reset_time);
                next_sample += d * next_blep_sample(reset_time);
                self.formant_phase = reset_time * f1;
            } else {
                self.formant_phase += f1;
                if self.formant_phase >= 1.0 {
                    self.formant_phase -= 1.0;
                }
            }
            let s = csm.next();
            let b = cbm.next();
            next_sample += Self::grainlet(self.carrier_phase, self.formant_phase, s, b);
            *o = this_sample;
        }
        self.next_sample = next_sample;
        cfm.done(&mut self.carrier_frequency);
        ffm.done(&mut self.formant_frequency);
        csm.done(&mut self.carrier_shape);
        cbm.done(&mut self.carrier_bleed);
    }
}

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

impl ZOscillator {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    #[inline]
    fn z(c: f32, d: f32, f: f32, mut shape: f32, mode: f32) -> f32 {
        let mut ramp_down = 0.5 * (1.0 + sine_wrap(0.5 * d + 0.25));
        let offset;
        let phase_shift;
        if mode < 0.333 {
            offset = 1.0;
            phase_shift = 0.25 + mode * 1.50;
        } else if mode < 0.666 {
            phase_shift = 0.7495 - (mode - 0.33) * 0.75;
            offset = -sine_wrap(phase_shift);
        } else {
            phase_shift = 0.7495 - (mode - 0.33) * 0.75;
            offset = 0.001;
        }
        let discontinuity = sine_wrap(f + phase_shift);
        let contour;
        if shape < 0.5 {
            shape *= 2.0;
            if c >= 0.5 {
                ramp_down *= shape;
            }
            contour = 1.0 + (sine_wrap(c + 0.25) - 1.0) * shape;
        } else {
            contour = sine_wrap(c + shape * 0.5);
        }
        (ramp_down * (offset + discontinuity) - offset) * contour
    }
    pub fn render(&mut self, mut carrier_frequency: f32, mut formant_frequency: f32, carrier_shape: f32, mode: f32, out: &mut [f32]) {
        if carrier_frequency >= MAX_FREQUENCY * 0.5 {
            carrier_frequency = MAX_FREQUENCY * 0.5;
        }
        if formant_frequency >= MAX_FREQUENCY {
            formant_frequency = MAX_FREQUENCY;
        }
        let size = out.len();
        let mut cfm = ParameterInterpolator::new(self.carrier_frequency, carrier_frequency, size);
        let mut ffm = ParameterInterpolator::new(self.formant_frequency, formant_frequency, size);
        let mut csm = ParameterInterpolator::new(self.carrier_shape, carrier_shape, size);
        let mut mm = ParameterInterpolator::new(self.mode, mode, size);
        let mut next_sample = self.next_sample;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let f0 = cfm.next();
            let f1 = ffm.next();
            self.discontinuity_phase += 2.0 * f0;
            self.carrier_phase += f0;
            if self.discontinuity_phase >= 1.0 {
                self.discontinuity_phase -= 1.0;
                let reset_time = self.discontinuity_phase / (2.0 * f0);
                let cpb = if self.carrier_phase >= 1.0 { 1.0 } else { 0.5 };
                let cpa = if self.carrier_phase >= 1.0 { 0.0 } else { 0.5 };
                let before = Self::z(cpb, 1.0, self.formant_phase + (1.0 - reset_time) * f1, csm.subsample(1.0 - reset_time), mm.subsample(1.0 - reset_time));
                let after = Self::z(cpa, 0.0, 0.0, csm.subsample(1.0), mm.subsample(1.0));
                let d = after - before;
                this_sample += d * this_blep_sample(reset_time);
                next_sample += d * next_blep_sample(reset_time);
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
            let s = csm.next();
            let m = mm.next();
            next_sample += Self::z(self.carrier_phase, self.discontinuity_phase, self.formant_phase, s, m);
            *o = this_sample;
        }
        self.next_sample = next_sample;
        cfm.done(&mut self.carrier_frequency);
        ffm.done(&mut self.formant_frequency);
        csm.done(&mut self.carrier_shape);
        mm.done(&mut self.mode);
    }
}

/// `HarmonicOscillator<12>`: Chebyshev-recurrence additive bank.
#[derive(Clone, Copy)]
pub struct HarmonicOscillator<const N: usize> {
    phase: f32,
    frequency: f32,
    amplitude: [f32; N],
}

impl<const N: usize> Default for HarmonicOscillator<N> {
    fn default() -> Self {
        HarmonicOscillator { phase: 0.0, frequency: 0.0, amplitude: [0.0; N] }
    }
}

impl<const N: usize> HarmonicOscillator<N> {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.frequency = 0.0;
        self.amplitude = [0.0; N];
    }
    pub fn render(&mut self, first_harmonic_index: i32, mut frequency: f32, amplitudes: &[f32], out: &mut [f32]) {
        if frequency >= 0.5 {
            frequency = 0.5;
        }
        let size = out.len();
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut am: [ParameterInterpolator; N] = core::array::from_fn(|i| {
            let mut f = frequency * (first_harmonic_index + i as i32) as f32;
            if f >= 0.5 {
                f = 0.5;
            }
            ParameterInterpolator::new(self.amplitude[i], amplitudes[i] * (1.0 - f * 2.0), size)
        });
        for o in out.iter_mut() {
            self.phase += fm.next();
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let two_x = 2.0 * interpolate(&LUT_SINE, self.phase, 1024.0);
            let (mut previous, mut current);
            if first_harmonic_index == 1 {
                previous = 1.0;
                current = two_x * 0.5;
            } else {
                let k = first_harmonic_index as f32;
                previous = interpolate_wrap(&LUT_SINE, self.phase * (k - 1.0) + 0.25, 1024.0);
                current = interpolate_wrap(&LUT_SINE, self.phase * k, 1024.0);
            }
            let mut sum = 0.0f32;
            for a in am.iter_mut() {
                sum += a.next() * current;
                let temp = current;
                current = two_x * current - previous;
                previous = temp;
            }
            if first_harmonic_index == 1 {
                *o = sum;
            } else {
                *o += sum;
            }
        }
        fm.done(&mut self.frequency);
        for (i, a) in am.into_iter().enumerate() {
            a.done(&mut self.amplitude[i]);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Differentiator {
    lp: f32,
    previous: f32,
}

impl Differentiator {
    pub fn init(&mut self) {
        self.previous = 0.0;
        self.lp = 0.0;
    }
    #[inline]
    pub fn process(&mut self, coefficient: f32, s: f32) -> f32 {
        one_pole(&mut self.lp, s - self.previous, coefficient);
        self.previous = s;
        self.lp
    }
}

#[inline]
pub fn interpolate_wave(table: &[i16], i: i32, f: f32) -> f32 {
    let a = table[i as usize] as f32;
    let b = table[i as usize + 1] as f32;
    a + (b - a) * f
}

#[inline]
pub fn interpolate_wave_hermite(table: &[i16], i: i32, f: f32) -> f32 {
    let i = i as usize;
    let xm1 = table[i] as f32;
    let x0 = table[i + 1] as f32;
    let x1 = table[i + 2] as f32;
    let x2 = table[i + 3] as f32;
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b_neg = w + a;
    (((a * f) - b_neg) * f + c) * f + x0
}

/// `WavetableOscillator<wavetable_size, num_waves, approximate_scale>`.
#[derive(Clone, Copy, Default)]
pub struct WavetableOscillator {
    phase: f32,
    frequency: f32,
    amplitude: f32,
    waveform: f32,
    lp: f32,
    differentiator: Differentiator,
}

impl WavetableOscillator {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    /// `wavetable[k]` = the k-th wave (each at least `wavetable_size + 1` samples).
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, wavetable_size: usize, num_waves: usize, approximate_scale: bool, mut frequency: f32, mut amplitude: f32, waveform: f32, wavetable: &[&[i16]], out: &mut [f32]) {
        if frequency >= MAX_FREQUENCY {
            frequency = MAX_FREQUENCY;
        }
        amplitude *= 1.0 - 2.0 * frequency;
        if approximate_scale {
            amplitude *= 1.0 / (frequency * 131072.0) * (0.95 - frequency);
        }
        let size = out.len();
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut am = ParameterInterpolator::new(self.amplitude, amplitude, size);
        let mut wm = ParameterInterpolator::new(self.waveform, waveform * (num_waves as f32 - 1.0001), size);
        let mut lp = self.lp;
        let mut phase = self.phase;
        for o in out.iter_mut() {
            let f0 = fm.next();
            let cutoff = (wavetable_size as f32 * f0).min(1.0);
            let scale = if approximate_scale { 1.0 } else { 1.0 / (f0 * 131072.0) * (0.95 - f0) };
            phase += f0;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            let (wi, wf) = integral_fractional(wm.next());
            let (pi, pf) = integral_fractional(phase * wavetable_size as f32);
            let x0 = interpolate_wave(wavetable[wi as usize], pi, pf);
            let x1 = interpolate_wave(wavetable[wi as usize + 1], pi, pf);
            let s = self.differentiator.process(cutoff, x0 + (x1 - x0) * wf);
            one_pole(&mut lp, s * scale, cutoff * 0.5);
            *o += am.next() * lp;
        }
        self.lp = lp;
        self.phase = phase;
        fm.done(&mut self.frequency);
        am.done(&mut self.amplitude);
        wm.done(&mut self.waveform);
    }
}

/// `StringSynthOscillator`: divide-down organ/string machine voice (4 octaves of saws).
#[derive(Clone, Copy, Default)]
pub struct StringSynthOscillator {
    phase: f32,
    next_sample: f32,
    segment: i32,
    frequency: f32,
    saw_8_gain: f32,
    saw_4_gain: f32,
    saw_2_gain: f32,
    saw_1_gain: f32,
}

impl StringSynthOscillator {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.next_sample = 0.0;
        self.segment = 0;
        self.frequency = 0.001;
        self.saw_8_gain = 0.0;
        self.saw_4_gain = 0.0;
        self.saw_2_gain = 0.0;
        self.saw_1_gain = 0.0;
    }
    pub fn render(&mut self, mut frequency: f32, unshifted_registration: &[f32], gain: f32, out: &mut [f32]) {
        frequency *= 8.0;
        let mut shift = 0usize;
        while frequency > 0.5 {
            shift += 2;
            frequency *= 0.5;
        }
        if shift >= 8 {
            return;
        }
        let mut registration = [0.0f32; 7];
        registration[shift..7].copy_from_slice(&unshifted_registration[..7 - shift]);
        let size = out.len();
        let r = &registration;
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut g8 = ParameterInterpolator::new(self.saw_8_gain, (r[0] + 2.0 * r[1]) * gain, size);
        let mut g4 = ParameterInterpolator::new(self.saw_4_gain, (r[2] - r[1] + 2.0 * r[3]) * gain, size);
        let mut g2 = ParameterInterpolator::new(self.saw_2_gain, (r[4] - r[3] + 2.0 * r[5]) * gain, size);
        let mut g1 = ParameterInterpolator::new(self.saw_1_gain, (r[6] - r[5]) * gain, size);
        let mut phase = self.phase;
        let mut next_sample = self.next_sample;
        let mut segment = self.segment;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let frequency = fm.next();
            let saw_8_gain = g8.next();
            let saw_4_gain = g4.next();
            let saw_2_gain = g2.next();
            let saw_1_gain = g1.next();
            phase += frequency;
            let mut next_segment = phase as i32;
            if next_segment != segment {
                let mut discontinuity = 0.0f32;
                if next_segment == 8 {
                    phase -= 8.0;
                    next_segment -= 8;
                    discontinuity -= saw_8_gain;
                }
                if (next_segment & 3) == 0 {
                    discontinuity -= saw_4_gain;
                }
                if (next_segment & 1) == 0 {
                    discontinuity -= saw_2_gain;
                }
                discontinuity -= saw_1_gain;
                if discontinuity != 0.0 {
                    let fraction = phase - next_segment as f32;
                    let t = fraction / frequency;
                    this_sample += this_blep_sample(t) * discontinuity;
                    next_sample += next_blep_sample(t) * discontinuity;
                }
            }
            segment = next_segment;
            next_sample += (phase - 4.0) * saw_8_gain * 0.125;
            next_sample += (phase - (segment & 4) as f32 - 2.0) * saw_4_gain * 0.25;
            next_sample += (phase - (segment & 6) as f32 - 1.0) * saw_2_gain * 0.5;
            next_sample += (phase - (segment & 7) as f32 - 0.5) * saw_1_gain;
            *o += 2.0 * this_sample;
        }
        self.next_sample = next_sample;
        self.phase = phase;
        self.segment = segment;
        fm.done(&mut self.frequency);
        g8.done(&mut self.saw_8_gain);
        g4.done(&mut self.saw_4_gain);
        g2.done(&mut self.saw_2_gain);
        g1.done(&mut self.saw_1_gain);
    }
}
