// SPDX-License-Identifier: GPL-3.0-or-later
//! Befaco's copy of the ChowDSP oversampling helpers (`ChowDSP.hpp`, GPL-3.0-or-later,
//! (C) Jatin Chowdhury): 12th-order Butterworth anti-imaging/anti-aliasing biquad cascades
//! around 1x-16x oversampling. One lane of upstream's `float_4`.

use alloc::vec::Vec;

#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 3],
    z: [f32; 3],
}

impl Biquad {
    /// `TBiquadFilter::setParameters(LOWPASS, f, Q, 1)`.
    pub fn set_lowpass(&mut self, f: f32, q: f32) {
        let k = libm::tan(core::f64::consts::PI * f as f64) as f32;
        let norm = 1.0 / (1.0 + k / q + k * k);
        self.b[0] = k * k * norm;
        self.b[1] = 2.0 * self.b[0];
        self.b[2] = self.b[0];
        self.a[1] = 2.0 * (k * k - 1.0) * norm;
        self.a[2] = (1.0 - k / q + k * k) * norm;
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.z[1] + x * self.b[0];
        self.z[1] = self.z[2] + x * self.b[1] - y * self.a[1];
        self.z[2] = x * self.b[2] - y * self.a[2];
        y
    }
}

/// `AAFilter::calculateButterQs(order)`.
pub fn butter_qs(order: usize) -> Vec<f32> {
    let lim = order / 2;
    let mut qs = Vec::with_capacity(lim);
    for k in 1..=lim {
        let num = (2.0f32 * k as f32 + order as f32 - 1.0) as f64 * 3.14159;
        let b = -2.0f64 * libm::cos(num / (2.0f32 * order as f32) as f64);
        qs.push((1.0f64 / b) as f32);
    }
    qs.reverse();
    qs
}

/// `AAFilter<N>`: N cascaded low-pass biquads.
#[derive(Clone)]
pub struct AaFilter {
    filters: Vec<Biquad>,
}

impl AaFilter {
    pub fn new(n: usize) -> Self {
        AaFilter { filters: alloc::vec![Biquad::default(); n] }
    }
    pub fn reset(&mut self, sample_rate: f32, os_ratio: usize, qs: &[f32]) {
        let fc = 0.85 * (sample_rate / 2.0);
        for (i, f) in self.filters.iter_mut().enumerate() {
            f.set_lowpass(fc / (os_ratio as f32 * sample_rate), qs[i]);
        }
    }
    #[inline]
    pub fn process(&mut self, mut x: f32) -> f32 {
        for f in self.filters.iter_mut() {
            x = f.process(x);
        }
        x
    }
}

/// `Oversampling<ratio, filtN>`.
#[derive(Clone)]
pub struct Oversampling {
    ratio: usize,
    aa: AaFilter,
    ai: AaFilter,
    pub buf: [f32; 16],
}

impl Oversampling {
    pub fn new(ratio: usize, filt_n: usize) -> Self {
        Oversampling { ratio, aa: AaFilter::new(filt_n), ai: AaFilter::new(filt_n), buf: [0.0; 16] }
    }
    pub fn reset(&mut self, sample_rate: f32, qs: &[f32]) {
        self.aa.reset(sample_rate, self.ratio, qs);
        self.ai.reset(sample_rate, self.ratio, qs);
        self.buf[..self.ratio].fill(0.0);
    }
    #[inline]
    pub fn upsample(&mut self, x: f32) {
        self.buf[0] = self.ratio as f32 * x;
        self.buf[1..self.ratio].fill(0.0);
        for k in 0..self.ratio {
            self.buf[k] = self.ai.process(self.buf[k]);
        }
    }
    #[inline]
    pub fn downsample(&mut self) -> f32 {
        let mut y = 0.0;
        for k in 0..self.ratio {
            y = self.aa.process(self.buf[k]);
        }
        y
    }
}

/// `VariableOversampling<filtN>`: five independent oversamplers (1x..16x), one active.
#[derive(Clone)]
pub struct VariableOversampling {
    pub idx: usize,
    os: Vec<Oversampling>,
    qs: Vec<f32>,
}

impl VariableOversampling {
    pub fn new(filt_n: usize) -> Self {
        VariableOversampling { idx: 0, os: (0..5).map(|i| Oversampling::new(1 << i, filt_n)).collect(), qs: butter_qs(2 * filt_n) }
    }
    pub fn reset(&mut self, sample_rate: f32) {
        let qs = self.qs.clone();
        for o in self.os.iter_mut() {
            o.reset(sample_rate, &qs);
        }
    }
    #[inline]
    pub fn ratio(&self) -> usize {
        1 << self.idx
    }
    #[inline]
    pub fn active(&mut self) -> &mut Oversampling {
        &mut self.os[self.idx]
    }
}
