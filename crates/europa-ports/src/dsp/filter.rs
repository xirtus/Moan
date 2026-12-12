// SPDX-License-Identifier: GPL-3.0-or-later
//! Rack `dsp/filter.hpp` plus the one-pole filters from Fundamental (GPL-3.0-or-later, (c) VCV).

use core::f32::consts::PI;

/// Rack `RCFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct RcFilter {
    pub c: f32,
    x: f32,
    y: f32,
}

impl RcFilter {
    pub fn reset(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
    }
    pub fn set_cutoff(&mut self, r: f32) {
        self.c = 2.0 / r;
    }
    /// `f` = cutoff / sample rate.
    pub fn set_cutoff_freq(&mut self, f: f32) {
        // upstream: setCutoff(2.f * M_PI * f), evaluated in double
        self.set_cutoff((2.0 * core::f64::consts::PI * f as f64) as f32);
    }
    #[inline]
    pub fn process(&mut self, x: f32) {
        let y = (x + self.x - self.y * (1.0 - self.c)) / (1.0 + self.c);
        self.x = x;
        self.y = y;
    }
    pub fn lowpass(&self) -> f32 {
        self.y
    }
    pub fn highpass(&self) -> f32 {
        self.x - self.y
    }
}

/// Rack `ExponentialFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExponentialFilter {
    pub out: f32,
    pub lambda: f32,
}

impl ExponentialFilter {
    pub fn reset(&mut self) {
        self.out = 0.0;
    }
    pub fn set_tau(&mut self, tau: f32) {
        self.lambda = 1.0 / tau;
    }
    #[inline]
    pub fn process(&mut self, dt: f32, x: f32) -> f32 {
        let y = self.out + (x - self.out) * self.lambda * dt;
        self.out = if self.out == y { x } else { y };
        self.out
    }
}

/// Rack `PeakFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PeakFilter {
    pub out: f32,
    pub lambda: f32,
}

impl PeakFilter {
    pub fn set_tau(&mut self, tau: f32) {
        self.lambda = 1.0 / tau;
    }
    #[inline]
    pub fn process(&mut self, dt: f32, x: f32) -> f32 {
        let y = self.out + (x - self.out) * self.lambda * dt;
        self.out = y.max(x);
        self.out
    }
}

/// Rack `SlewLimiter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlewLimiter {
    pub out: f32,
    pub rise: f32,
    pub fall: f32,
}

impl SlewLimiter {
    pub fn reset(&mut self) {
        self.out = 0.0;
    }
    pub fn set_rise_fall(&mut self, rise: f32, fall: f32) {
        self.rise = rise;
        self.fall = fall;
    }
    #[inline]
    pub fn process(&mut self, dt: f32, x: f32) -> f32 {
        self.out = crate::dsp::clamp(x, self.out - self.fall * dt, self.out + self.rise * dt);
        self.out
    }
}

/// Rack `ExponentialSlewLimiter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExponentialSlewLimiter {
    pub out: f32,
    pub rise_lambda: f32,
    pub fall_lambda: f32,
}

impl ExponentialSlewLimiter {
    pub fn set_rise_fall_tau(&mut self, rise: f32, fall: f32) {
        self.rise_lambda = 1.0 / rise;
        self.fall_lambda = 1.0 / fall;
    }
    #[inline]
    pub fn process(&mut self, dt: f32, x: f32) -> f32 {
        let l = if x > self.out { self.rise_lambda } else { self.fall_lambda };
        let y = self.out + (x - self.out) * l * dt;
        self.out = if self.out == y { x } else { y };
        self.out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiquadType {
    Lowpass1Pole,
    Highpass1Pole,
    Lowpass,
    Highpass,
    LowShelf,
    HighShelf,
    Bandpass,
    Peak,
    Notch,
}

/// Rack `BiquadFilter` (direct form I, `IIRFilter<3, 3>`).
#[derive(Clone, Copy, Debug)]
pub struct BiquadFilter {
    pub b: [f32; 3],
    pub a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Default for BiquadFilter {
    fn default() -> Self {
        let mut f = BiquadFilter { b: [0.0; 3], a: [0.0; 2], x: [0.0; 2], y: [0.0; 2] };
        f.set_parameters(BiquadType::Lowpass, 0.0, 0.0, 1.0);
        f
    }
}

impl BiquadFilter {
    pub fn reset(&mut self) {
        self.x = [0.0; 2];
        self.y = [0.0; 2];
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let out = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x[1] = self.x[0];
        self.x[0] = x;
        self.y[1] = self.y[0];
        self.y[0] = out;
        out
    }
    /// `f` = cutoff / sample rate (< 0.5), `q` quality, `v` gain.
    pub fn set_parameters(&mut self, t: BiquadType, f: f32, q: f32, v: f32) {
        let k = libm::tanf(PI * f);
        let s2 = core::f32::consts::SQRT_2;
        let (b, a) = (&mut self.b, &mut self.a);
        match t {
            BiquadType::Lowpass1Pole => {
                a[0] = -libm::expf(-2.0 * PI * f);
                a[1] = 0.0;
                b[0] = 1.0 + a[0];
                b[1] = 0.0;
                b[2] = 0.0;
            }
            BiquadType::Highpass1Pole => {
                a[0] = libm::expf(-2.0 * PI * (0.5 - f));
                a[1] = 0.0;
                b[0] = 1.0 - a[0];
                b[1] = 0.0;
                b[2] = 0.0;
            }
            BiquadType::Lowpass => {
                let n = 1.0 / (1.0 + k / q + k * k);
                b[0] = k * k * n;
                b[1] = 2.0 * b[0];
                b[2] = b[0];
                a[0] = 2.0 * (k * k - 1.0) * n;
                a[1] = (1.0 - k / q + k * k) * n;
            }
            BiquadType::Highpass => {
                let n = 1.0 / (1.0 + k / q + k * k);
                b[0] = n;
                b[1] = -2.0 * b[0];
                b[2] = b[0];
                a[0] = 2.0 * (k * k - 1.0) * n;
                a[1] = (1.0 - k / q + k * k) * n;
            }
            BiquadType::LowShelf => {
                let sv = libm::sqrtf(v);
                if v >= 1.0 {
                    let n = 1.0 / (1.0 + s2 * k + k * k);
                    b[0] = (1.0 + s2 * sv * k + v * k * k) * n;
                    b[1] = 2.0 * (v * k * k - 1.0) * n;
                    b[2] = (1.0 - s2 * sv * k + v * k * k) * n;
                    a[0] = 2.0 * (k * k - 1.0) * n;
                    a[1] = (1.0 - s2 * k + k * k) * n;
                } else {
                    let n = 1.0 / (1.0 + s2 / sv * k + k * k / v);
                    b[0] = (1.0 + s2 * k + k * k) * n;
                    b[1] = 2.0 * (k * k - 1.0) * n;
                    b[2] = (1.0 - s2 * k + k * k) * n;
                    a[0] = 2.0 * (k * k / v - 1.0) * n;
                    a[1] = (1.0 - s2 / sv * k + k * k / v) * n;
                }
            }
            BiquadType::HighShelf => {
                let sv = libm::sqrtf(v);
                if v >= 1.0 {
                    let n = 1.0 / (1.0 + s2 * k + k * k);
                    b[0] = (v + s2 * sv * k + k * k) * n;
                    b[1] = 2.0 * (k * k - v) * n;
                    b[2] = (v - s2 * sv * k + k * k) * n;
                    a[0] = 2.0 * (k * k - 1.0) * n;
                    a[1] = (1.0 - s2 * k + k * k) * n;
                } else {
                    let n = 1.0 / (1.0 / v + s2 / sv * k + k * k);
                    b[0] = (1.0 + s2 * k + k * k) * n;
                    b[1] = 2.0 * (k * k - 1.0) * n;
                    b[2] = (1.0 - s2 * k + k * k) * n;
                    a[0] = 2.0 * (k * k - 1.0 / v) * n;
                    a[1] = (1.0 / v - s2 / sv * k + k * k) * n;
                }
            }
            BiquadType::Bandpass => {
                let n = 1.0 / (1.0 + k / q + k * k);
                b[0] = k / q * n;
                b[1] = 0.0;
                b[2] = -b[0];
                a[0] = 2.0 * (k * k - 1.0) * n;
                a[1] = (1.0 - k / q + k * k) * n;
            }
            BiquadType::Peak => {
                if v >= 1.0 {
                    let n = 1.0 / (1.0 + k / q + k * k);
                    b[0] = (1.0 + k / q * v + k * k) * n;
                    b[1] = 2.0 * (k * k - 1.0) * n;
                    b[2] = (1.0 - k / q * v + k * k) * n;
                    a[0] = b[1];
                    a[1] = (1.0 - k / q + k * k) * n;
                } else {
                    let n = 1.0 / (1.0 + k / q / v + k * k);
                    b[0] = (1.0 + k / q + k * k) * n;
                    b[1] = 2.0 * (k * k - 1.0) * n;
                    b[2] = (1.0 - k / q + k * k) * n;
                    a[0] = b[1];
                    a[1] = (1.0 - k / q / v + k * k) * n;
                }
            }
            BiquadType::Notch => {
                let n = 1.0 / (1.0 + k / q + k * k);
                b[0] = (1.0 + k * k) * n;
                b[1] = 2.0 * (k * k - 1.0) * n;
                b[2] = b[0];
                a[0] = b[1];
                a[1] = (1.0 - k / q + k * k) * n;
            }
        }
    }
}

/// Fundamental's `OnePoleLowpass` (exponential moving average).
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePoleLowpass {
    pub alpha: f32,
}

impl OnePoleLowpass {
    pub fn set_cutoff_matched_z(&mut self, f: f32) {
        self.alpha = 1.0 - libm::expf(-2.0 * PI * f);
    }
    pub fn set_cutoff_bilinear(&mut self, f: f32) {
        let w = libm::tanf(PI * f);
        self.alpha = w / (1.0 + w);
    }
    pub fn set_cutoff_approx(&mut self, f: f32) {
        let w = 2.0 * PI * f;
        self.alpha = w / (1.0 + w);
    }
    #[inline]
    pub fn lowpass(&self, state: &mut f32, x: f32) -> f32 {
        *state += self.alpha * (x - *state);
        *state
    }
    /// Fundamental's `OnePoleHighpass::process` (same coefficient).
    #[inline]
    pub fn highpass(&self, state: &mut f32, x: f32) -> f32 {
        x - self.lowpass(state, x)
    }
}

/// Rack `IIRFilter<B_ORDER, A_ORDER>` (direct form I; `a` omits a0 = 1).
#[derive(Clone, Copy, Debug)]
pub struct IirFilter<const B: usize, const A: usize> {
    pub b: [f32; B],
    /// a1, a2, ... (length A - 1; a0 slot unused)
    pub a: [f32; A],
    x: [f32; B],
    y: [f32; A],
}

impl<const B: usize, const A: usize> Default for IirFilter<B, A> {
    fn default() -> Self {
        IirFilter { b: [0.0; B], a: [0.0; A], x: [0.0; B], y: [0.0; A] }
    }
}

impl<const B: usize, const A: usize> IirFilter<B, A> {
    pub fn reset(&mut self) {
        self.x = [0.0; B];
        self.y = [0.0; A];
    }
    /// `a` holds a1.. (A - 1 values).
    pub fn set_coefficients(&mut self, b: &[f32], a: &[f32]) {
        self.b[..B].copy_from_slice(&b[..B]);
        self.a[..A - 1].copy_from_slice(&a[..A - 1]);
    }
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let mut out = 0.0;
        if B > 0 {
            out = self.b[0] * input;
        }
        for i in 1..B {
            out += self.b[i] * self.x[i - 1];
        }
        for i in 1..A {
            out -= self.a[i - 1] * self.y[i - 1];
        }
        for i in (2..B).rev() {
            self.x[i - 1] = self.x[i - 2];
        }
        if B > 1 {
            self.x[0] = input;
        }
        for i in (2..A).rev() {
            self.y[i - 1] = self.y[i - 2];
        }
        if A > 1 {
            self.y[0] = out;
        }
        out
    }
}
