// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/HilbertTransform.h` (Copyright 2023 Paul
//! Walker and the Surge Synth Team / various authors). Upstream marks this header as usable
//! under MIT or GPL-3.0; this port is GPL-3.0-or-later.
//!
//! Thanks (upstream) to Sean Costello for sharing this serial-biquad implementation with allpass
//! coefficients; the coefficients first appear in one of the Electronotes papers by Bernie
//! Hutchins.
//!
//! The hilbert transform takes a real valued signal and returns a complex valued signal which
//! allows you to create the "analytic signal" - namely the signal with only positive
//! frequencies. Take a real signal u(t) = cos(wt) and imagine it as a complex signal
//! U(t) = 0.5 (e^iwt + e^-iwt). The modified signal v(t) = H(u(t)) contains only the positive
//! frequency. Here it is realised as two chains of three 2nd-order allpasses (real and
//! imaginary branches) whose phase difference is ~90 degrees from about 25 Hz up.
//!
//! Complex results are returned as `(re, im)` tuples.

use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;
use core::f64::consts::PI as M_PI;

// phase difference network normalized pole frequencies
// first six numbers are for real, the rest for imaginary
const POLES: [f32; 12] = [
    0.3609, 2.7412, 11.1573, 44.7581, 179.6242, 798.4578, 1.2524, 5.5671, 22.3423, 89.6271,
    364.7914, 2770.1114,
];
const MIN_FREQ: f32 = 25.0; // minimum frequency of phase differencing network, in Hertz

/// bilinear z-transform for calculating coefficients for 1st order allpasses
fn compute_hilbert_coefs(sample_rate: f32) -> [f32; 12] {
    let mut c = [0.0f32; 12];
    for j in 0..12 {
        let x = (MIN_FREQ as f64 * M_PI * POLES[j] as f64) / sample_rate as f64;
        c[j] = ((1.0 - x) / (1.0 + x)) as f32;
    }
    c
}

/// Biquad (a1, a2, b0, b1, b2) for the j-th 2nd-order section of `branch` (0 real, 1 imag):
/// highest (in a branch) by lowest, next highest by next lowest, ...
fn section_coefs(hc: &[f32; 12], branch: usize, j: usize) -> (f32, f32, f32, f32, f32) {
    let o = branch * 6;
    let (p, q) = (hc[j + o], hc[5 - j + o]);
    let a1 = -(p + q);
    let a2 = p * q;
    let b0 = p * q;
    let b1 = -(p + q);
    let b2 = 1.0f32;
    (a1, a2, b0, b1, b2)
}

#[derive(Clone, Copy, Debug)]
pub struct HilbertBQ {
    pub a1: f32,
    pub a2: f32,
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub reg0: f32,
    pub reg1: f32,
}

impl Default for HilbertBQ {
    fn default() -> Self {
        Self {
            a1: 1.0,
            a2: 0.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            reg0: 0.0,
            reg1: 0.0,
        }
    }
}

impl HilbertBQ {
    #[inline]
    pub fn reset(&mut self) {
        self.reg0 = 0.0;
        self.reg1 = 0.0;
    }
    #[inline]
    pub fn set_coefs(&mut self, a1: f32, a2: f32, b0: f32, b1: f32, b2: f32) {
        self.a1 = a1;
        self.a2 = a2;
        self.b0 = b0;
        self.b1 = b1;
        self.b2 = b2;
    }
    /// Mixed float/double arithmetic exactly as upstream (`double op`, float state).
    #[inline]
    pub fn step(&mut self, input: f32) -> f32 {
        let op: f64 = (input * self.b0 + self.reg0) as f64;
        self.reg0 = ((input * self.b1) as f64 - self.a1 as f64 * op + self.reg1 as f64) as f32;
        self.reg1 = ((input * self.b2) as f64 - self.a2 as f64 * op) as f32;
        op as f32
    }
}

#[derive(Clone, Debug, Default)]
pub struct HilbertTransformMonoFloat {
    pub allpass: [[HilbertBQ; 3]; 2],
    pub sample_rate: f32,
    pub hilbert_coefs: [f32; 12],
}

impl HilbertTransformMonoFloat {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.set_hilbert_coefs();
    }

    pub fn set_hilbert_coefs(&mut self) {
        debug_assert!(self.sample_rate != 0.0);
        self.hilbert_coefs = compute_hilbert_coefs(self.sample_rate);
        for b in 0..2 {
            for j in 0..3 {
                self.allpass[b][j].reset(); // clears states
                let (a1, a2, b0, b1, b2) = section_coefs(&self.hilbert_coefs, b, j);
                self.allpass[b][j].set_coefs(a1, a2, b0, b1, b2);
            }
        }
    }

    /// Returns `(re, im)`.
    #[inline]
    pub fn step_pair(&mut self, input: f32) -> (f32, f32) {
        let mut im = input;
        let mut re = input;
        for i in 0..3 {
            re = self.allpass[0][i].step(re);
            im = self.allpass[1][i].step(im);
        }
        (re, im)
    }

    /// Same as [`Self::step_pair`] (upstream returns `std::complex<float>`).
    #[inline]
    pub fn step_complex(&mut self, input: f32) -> (f32, f32) {
        self.step_pair(input)
    }
}

/// 4-wide allpass with lane layout reL, imL, reR, imR.
#[derive(Clone, Copy, Debug)]
pub struct HilbertBQSse {
    pub a1: F32x4,
    pub a2: F32x4,
    pub b0: F32x4,
    pub b1: F32x4,
    pub b2: F32x4,
    pub reg0: F32x4,
    pub reg1: F32x4,
}

impl Default for HilbertBQSse {
    fn default() -> Self {
        Self {
            a1: [1.0, 0.0, 0.0, 0.0],
            a2: [0.0; 4],
            b0: [1.0, 0.0, 0.0, 0.0],
            b1: [0.0; 4],
            b2: [0.0; 4],
            reg0: [0.0; 4],
            reg1: [0.0; 4],
        }
    }
}

impl HilbertBQSse {
    #[inline]
    pub fn reset(&mut self) {
        self.reg0 = [0.0; 4];
        self.reg1 = [0.0; 4];
    }
    #[inline]
    pub fn set_coefs(&mut self, idx: usize, a1: f32, a2: f32, b0: f32, b1: f32, b2: f32) {
        self.a1[idx] = a1;
        self.a2[idx] = a2;
        self.b0[idx] = b0;
        self.b1[idx] = b1;
        self.b2[idx] = b2;
    }
    #[inline]
    pub fn step(&mut self, input: F32x4) -> F32x4 {
        let mut op = [0.0f32; 4];
        for k in 0..4 {
            op[k] = input[k] * self.b0[k] + self.reg0[k];
            self.reg0[k] = (input[k] * self.b1[k] - self.a1[k] * op[k]) + self.reg1[k];
            self.reg1[k] = input[k] * self.b2[k] - self.a2[k] * op[k];
        }
        op
    }
}

/// Same as [`HilbertTransformMonoFloat`] but stereo, 4 lanes `reL, imL, reR, imR`, all float.
#[derive(Clone, Debug, Default)]
pub struct HilbertTransformStereoSSE {
    pub allpass_sse: [HilbertBQSse; 3],
    pub sample_rate: f32,
    pub hilbert_coefs: [f32; 12],
}

impl HilbertTransformStereoSSE {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.set_hilbert_coefs();
    }

    pub fn set_hilbert_coefs(&mut self) {
        debug_assert!(self.sample_rate != 0.0);
        self.hilbert_coefs = compute_hilbert_coefs(self.sample_rate);
        for j in 0..3 {
            self.allpass_sse[j].reset();
        }
        for j in 0..3 {
            let (a1, a2, b0, b1, b2) = section_coefs(&self.hilbert_coefs, 0, j);
            // Real is 0, 2
            self.allpass_sse[j].set_coefs(0, a1, a2, b0, b1, b2);
            self.allpass_sse[j].set_coefs(2, a1, a2, b0, b1, b2);
        }
        for j in 0..3 {
            let (a1, a2, b0, b1, b2) = section_coefs(&self.hilbert_coefs, 1, j);
            self.allpass_sse[j].set_coefs(1, a1, a2, b0, b1, b2);
            self.allpass_sse[j].set_coefs(3, a1, a2, b0, b1, b2);
        }
    }

    /// Returns reL, imL, reR, imR.
    #[inline]
    pub fn step_stereo(&mut self, l: f32, r: f32) -> F32x4 {
        let mut v = [l, l, r, r];
        for i in 0..3 {
            v = self.allpass_sse[i].step(v);
        }
        v
    }

    /// Returns `((reL, imL), (reR, imR))`.
    #[inline]
    pub fn step_to_complex(&mut self, l: f32, r: f32) -> ((f32, f32), (f32, f32)) {
        let v = self.step_stereo(l, r);
        ((v[0], v[1]), (v[2], v[3]))
    }

    /// Returns `((reL, imL), (reR, imR))`.
    #[inline]
    pub fn step_to_pair(&mut self, l: f32, r: f32) -> ((f32, f32), (f32, f32)) {
        self.step_to_complex(l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_quadrature(f: f64, sr: f32) {
        let mut h = HilbertTransformMonoFloat::new();
        h.set_sample_rate(sr);
        let mut hs = HilbertTransformStereoSSE::new();
        hs.set_sample_rate(sr);
        let w = 2.0 * core::f64::consts::PI * f / sr as f64;
        let n = (sr as usize) * 2;
        let (mut sxx, mut syy, mut sxy) = (0.0f64, 0.0f64, 0.0f64);
        let mut cross = 0.0f64;
        for i in 0..n {
            let x = (w * i as f64).sin() as f32;
            let (re, im) = h.step_pair(x);
            let ((rl, il), (rr, ir)) = hs.step_to_pair(x, -x);
            assert!(re.is_finite() && im.is_finite());
            assert!((rl - re).abs() < 1e-3 && (il - im).abs() < 1e-3);
            assert!((rr + re).abs() < 1e-3 && (ir + im).abs() < 1e-3);
            if i > n / 2 {
                sxx += (re * re) as f64;
                syy += (im * im) as f64;
                sxy += (re * im) as f64;
                // re(t) * im(t+1) - im(t) * re(t+1) style: use analytic envelope
                cross += ((re * re + im * im) as f64 - 1.0).abs();
            }
        }
        // equal amplitude and ~uncorrelated => ~90 degrees apart
        let corr = sxy / (sxx * syy).sqrt();
        let phase_deg = corr.acos().to_degrees();
        assert!((phase_deg - 90.0).abs() < 1.0, "f={f} phase {phase_deg}");
        assert!((sxx / syy - 1.0).abs() < 0.01);
        // analytic envelope ~1
        let mean_env_err = cross / (n / 2) as f64;
        assert!(mean_env_err < 0.02, "env err {mean_env_err}");
    }

    #[test]
    fn quadrature_on_sines() {
        for &f in &[100.0, 440.0, 1000.0, 5000.0, 12000.0] {
            check_quadrature(f, 48000.0);
        }
        check_quadrature(1000.0, 44100.0);
        check_quadrature(1000.0, 96000.0);
    }
}
