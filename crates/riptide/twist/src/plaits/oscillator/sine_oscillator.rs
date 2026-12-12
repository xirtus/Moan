// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/oscillator/sine_oscillator.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Simple sine oscillator (wavetable) + fast sine oscillator (magic circle).
//!
//! The fast implementation might glitch a bit under heavy modulations of the frequency.
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;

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
    pub fn next(&mut self, frequency: f32) -> f32 {
        let frequency = if frequency >= 0.5 { 0.5 } else { frequency };
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        interpolate(&LUT_SINE, self.phase, 1024.0)
    }

    /// `Next(frequency, amplitude, &sin, &cos)`.
    #[inline]
    pub fn next_sin_cos(&mut self, frequency: f32, amplitude: f32) -> (f32, f32) {
        let frequency = if frequency >= 0.5 { 0.5 } else { frequency };
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        (
            amplitude * interpolate(&LUT_SINE, self.phase, 1024.0),
            amplitude * interpolate(&LUT_SINE[256..], self.phase, 1024.0),
        )
    }

    /// `Render(frequency, amplitude, out, size)`: additive.
    pub fn render_add(&mut self, frequency: f32, amplitude: f32, out: &mut [f32]) {
        self.render_internal(true, frequency, amplitude, out);
    }

    pub fn render(&mut self, frequency: f32, out: &mut [f32]) {
        self.render_internal(false, frequency, 1.0, out);
    }

    #[inline(always)]
    fn render_internal(&mut self, additive: bool, frequency: f32, amplitude: f32, out: &mut [f32]) {
        let frequency = if frequency >= 0.5 { 0.5 } else { frequency };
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
        self.frequency = fm.value;
        self.amplitude = am.value;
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
        // In theory, epsilon = 2 sin(pi f)
        // Here, to avoid the call to sinf, we use a 3rd order polynomial
        // approximation, which looks like a Taylor expansion, but with a
        // correction term to give a good trade-off between average error
        // (1.13 cents) and maximum error (7.33 cents) when generating sinewaves
        // in the 16 Hz to 16kHz range (with sr = 48kHz).
        let f_pi = f * core::f32::consts::PI;
        f_pi * (2.0 - (2.0 * 0.96 / 6.0) * f_pi * f_pi)
    }

    pub fn render(&mut self, frequency: f32, out: &mut [f32]) {
        self.render_internal(false, frequency, 1.0, out);
    }

    pub fn render_add(&mut self, frequency: f32, amplitude: f32, out: &mut [f32]) {
        self.render_internal(true, frequency, amplitude, out);
    }

    #[inline(always)]
    fn render_internal(&mut self, additive: bool, frequency: f32, amplitude: f32, out: &mut [f32]) {
        let (frequency, amplitude) = if frequency >= 0.25 {
            (0.25, 0.0)
        } else {
            (frequency, amplitude * (1.0 - frequency * 4.0))
        };
        let size = out.len();
        let mut epsilon =
            ParameterInterpolator::new(self.epsilon, Self::fast_2_sin(frequency), size);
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
        self.epsilon = epsilon.value;
        self.amplitude = am.value;
    }
}
