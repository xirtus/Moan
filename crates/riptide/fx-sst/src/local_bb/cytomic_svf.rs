// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `CytomicSVF.h` (Andy Simper's trapezoidal SVF; Copyright 2019-2025 the
//! Surge Synth Team, GPL-3.0-or-later, and offered by its author under MIT terms as noted
//! upstream). Only the modes and entry points the effects in this crate use are ported, lane for
//! lane as the SSE code computes them.
//! TODO(dedupe): move to core::bb.
use super::fast_math::{fasttan, fasttan_sse};
use super::ops::F4;
use core::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfMode {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
    Peak,
    Allpass,
    Bell,
    LowShelf,
    HighShelf,
}

#[inline]
fn add(a: F4, b: F4) -> F4 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}
#[inline]
fn sub(a: F4, b: F4) -> F4 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}
#[inline]
fn mul(a: F4, b: F4) -> F4 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]]
}
#[inline]
fn div(a: F4, b: F4) -> F4 {
    [a[0] / b[0], a[1] / b[1], a[2] / b[2], a[3] / b[3]]
}
#[inline]
fn all(x: f32) -> F4 {
    [x; 4]
}
#[inline]
fn fclamp(x: f32, lo: f32, hi: f32) -> f32 {
    // std::clamp
    if x < lo {
        lo
    } else if hi < x {
        hi
    } else {
        x
    }
}

#[derive(Clone, Debug, Default)]
pub struct CytomicSvf {
    pub ic1eq: F4,
    pub ic2eq: F4,
    g: F4,
    k: F4,
    gk: F4,
    a1: F4,
    a2: F4,
    a3: F4,
    m0: F4,
    m1: F4,
    m2: F4,
    da1: F4,
    da2: F4,
    da3: F4,
    dm0: F4,
    dm1: F4,
    dm2: F4,
    first_block_done: bool,
}

impl CytomicSvf {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn init(&mut self) {
        self.ic1eq = [0.0; 4];
        self.ic2eq = [0.0; 4];
    }

    pub fn set_coeff(
        &mut self,
        mode: SvfMode,
        freq: f32,
        res: f32,
        sr_inv: f32,
        bell_shelf_amp: f32,
    ) {
        let conorm = fclamp(freq * sr_inv, 0.0, 0.499);
        let res = fclamp(res, 0.0, 0.98);
        let amp = bell_shelf_amp.max(0.001);
        self.g = all(fasttan((PI * conorm as f64) as f32));
        self.k = all((2.0 - 2.0 * res as f64) as f32);
        if mode == SvfMode::Bell {
            self.k = div(self.k, all(amp));
        }
        self.set_coeff_post_gk(mode, all(amp));
    }

    pub fn set_coeff_stereo(
        &mut self,
        mode: SvfMode,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
        amp_l: f32,
        amp_r: f32,
    ) {
        let co_l = (PI * fclamp(freq_l * sr_inv, 0.0, 0.499) as f64) as f32;
        let co_r = (PI * fclamp(freq_r * sr_inv, 0.0, 0.499) as f64) as f32;
        self.g = fasttan_sse([co_l, co_r, 0.0, 0.0]);
        let res = [fclamp(res_l, 0.0, 0.98), fclamp(res_r, 0.0, 0.98), 0.0, 0.0];
        // Upstream `_mm_set_ps(0, 0, max(ampL), max(ampR))` puts R in lane 0 (kept as is).
        let amp = [amp_r.max(0.001), amp_l.max(0.001), 0.0, 0.0];
        self.k = sub(all(2.0), mul(all(2.0), res));
        if mode == SvfMode::Bell {
            self.k = div(self.k, amp);
        }
        self.set_coeff_post_gk(mode, amp);
    }

    fn set_coeff_post_gk(&mut self, mode: SvfMode, amp: F4) {
        let one = all(1.0);
        let zero = all(0.0);
        self.gk = add(self.g, self.k);
        self.a1 = div(one, add(one, mul(self.g, self.gk)));
        self.a2 = mul(self.g, self.a1);
        self.a3 = mul(self.g, self.a2);
        let k = self.k;
        let (m0, m1, m2) = match mode {
            SvfMode::Lowpass => (zero, zero, one),
            SvfMode::Bandpass => (zero, one, zero),
            SvfMode::Highpass => (one, sub(zero, k), all(-1.0)),
            SvfMode::Notch => (one, sub(zero, k), zero),
            SvfMode::Peak => (one, sub(zero, k), all(-2.0)),
            SvfMode::Allpass => (one, mul(all(-2.0), k), zero),
            SvfMode::Bell => (one, mul(k, sub(mul(amp, amp), one)), zero),
            SvfMode::LowShelf => (one, mul(k, sub(amp, one)), sub(mul(amp, amp), one)),
            SvfMode::HighShelf => (
                mul(amp, amp),
                mul(mul(k, sub(one, amp)), amp),
                sub(one, mul(amp, amp)),
            ),
        };
        self.m0 = m0;
        self.m1 = m1;
        self.m2 = m2;
    }

    fn ramp_from_prior(&mut self, prior: [F4; 6], block_size: usize) {
        let mut prior = prior;
        if !self.first_block_done {
            prior = [self.a1, self.a2, self.a3, self.m0, self.m1, self.m2];
            self.first_block_done = true;
        }
        let obs = all(1.0 / block_size as f32);
        self.da1 = mul(sub(self.a1, prior[0]), obs);
        self.a1 = prior[0];
        self.da2 = mul(sub(self.a2, prior[1]), obs);
        self.a2 = prior[1];
        self.da3 = mul(sub(self.a3, prior[2]), obs);
        self.a3 = prior[2];
        self.dm0 = mul(sub(self.m0, prior[3]), obs);
        self.m0 = prior[3];
        self.dm1 = mul(sub(self.m1, prior[4]), obs);
        self.m1 = prior[4];
        self.dm2 = mul(sub(self.m2, prior[5]), obs);
        self.m2 = prior[5];
    }

    pub fn set_coeff_for_block(
        &mut self,
        block_size: usize,
        mode: SvfMode,
        freq: f32,
        res: f32,
        sr_inv: f32,
        amp: f32,
    ) {
        let prior = [self.a1, self.a2, self.a3, self.m0, self.m1, self.m2];
        self.set_coeff(mode, freq, res, sr_inv, amp);
        self.ramp_from_prior(prior, block_size);
    }

    pub fn set_coeff_for_block_stereo(
        &mut self,
        block_size: usize,
        mode: SvfMode,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
        amp_l: f32,
        amp_r: f32,
    ) {
        let prior = [self.a1, self.a2, self.a3, self.m0, self.m1, self.m2];
        self.set_coeff_stereo(mode, freq_l, freq_r, res_l, res_r, sr_inv, amp_l, amp_r);
        self.ramp_from_prior(prior, block_size);
    }

    pub fn retain_coeff_for_block(&mut self) {
        self.da1 = [0.0; 4];
        self.da2 = [0.0; 4];
        self.da3 = [0.0; 4];
        self.dm0 = [0.0; 4];
        self.dm1 = [0.0; 4];
        self.dm2 = [0.0; 4];
    }

    #[inline]
    pub fn step_sse(&mut self, vin: F4) -> F4 {
        let v3 = sub(vin, self.ic2eq);
        let v1 = add(mul(self.a1, self.ic1eq), mul(self.a2, v3));
        let v2 = add(self.ic2eq, add(mul(self.a2, self.ic1eq), mul(self.a3, v3)));
        self.ic1eq = sub(mul(all(2.0), v1), self.ic1eq);
        self.ic2eq = sub(mul(all(2.0), v2), self.ic2eq);
        add(mul(self.m0, vin), add(mul(self.m1, v1), mul(self.m2, v2)))
    }

    #[inline]
    fn advance(&mut self) {
        self.a1 = add(self.a1, self.da1);
        self.a2 = add(self.a2, self.da2);
        self.a3 = add(self.a3, self.da3);
        self.m1 = add(self.m1, self.dm1);
        self.m2 = add(self.m2, self.dm2);
        self.m0 = add(self.m0, self.dm0);
    }

    #[inline]
    pub fn process_block_step_stereo(&mut self, l: &mut f32, r: &mut f32) {
        let o = self.step_sse([*l, *r, 0.0, 0.0]);
        *l = o[0];
        *r = o[1];
        self.advance();
    }
    #[inline]
    pub fn process_block_step(&mut self, x: &mut f32) {
        let o = self.step_sse([*x, 0.0, 0.0, 0.0]);
        *x = o[0];
        self.advance();
    }

    pub fn process_block_stereo(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let (mut a, mut b) = (l[i], r[i]);
            self.process_block_step_stereo(&mut a, &mut b);
            l[i] = a;
            r[i] = b;
        }
    }
}
