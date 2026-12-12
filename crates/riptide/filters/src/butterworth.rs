// SPDX-License-Identifier: GPL-3.0-or-later
//! Even-order Butterworth lowpass/highpass as cascaded TPT SVF sections: port of sst-filters
//! `ButterworthLPHP.h`. Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

#[allow(unused_imports)]
use symp_riptide_core::util::*;
const MAX_STAGES: usize = 16;

/// `Butterworth<N, Type>`: `N` even, 2..=32; `HP` selects highpass.
#[derive(Clone, Debug)]
pub struct Butterworth<const N: usize, const HP: bool> {
    k_q: [f32; MAX_STAGES],
    a: [f32; MAX_STAGES],
    k_plus_g: [f32; MAX_STAGES],
    g: f32,
    z1: [f32; MAX_STAGES],
    z2: [f32; MAX_STAGES],
    z1l: [f32; MAX_STAGES],
    z2l: [f32; MAX_STAGES],
    z1r: [f32; MAX_STAGES],
    z2r: [f32; MAX_STAGES],
}

pub type ButterworthLP<const N: usize> = Butterworth<N, false>;
pub type ButterworthHP<const N: usize> = Butterworth<N, true>;

impl<const N: usize, const HP: bool> Default for Butterworth<N, HP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize, const HP: bool> Butterworth<N, HP> {
    const STAGES: usize = N / 2;

    pub fn new() -> Self {
        assert!(
            N >= 2 && N % 2 == 0 && N / 2 <= MAX_STAGES,
            "N must be an even integer in 2..=32"
        );
        let mut k_q = [0.0f32; MAX_STAGES];
        for (i, q) in k_q.iter_mut().enumerate().take(Self::STAGES) {
            let theta = core::f64::consts::PI * (2.0 * i as f64 + 1.0) / (2.0 * N as f64);
            *q = (2.0 * theta.cos()) as f32;
        }
        Butterworth {
            k_q,
            a: [0.0; MAX_STAGES],
            k_plus_g: [0.0; MAX_STAGES],
            g: 0.0,
            z1: [0.0; MAX_STAGES],
            z2: [0.0; MAX_STAGES],
            z1l: [0.0; MAX_STAGES],
            z2l: [0.0; MAX_STAGES],
            z1r: [0.0; MAX_STAGES],
            z2r: [0.0; MAX_STAGES],
        }
    }

    pub fn set_cutoff_and_sample_rate(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc_max = 0.49f32 * sample_rate;
        let mut c = cutoff_hz;
        if c > fc_max {
            c = fc_max;
        }
        if c < 1.0 {
            c = 1.0;
        }
        let g = (core::f32::consts::PI * c / sample_rate).tan();
        self.g = g;
        for i in 0..Self::STAGES {
            self.a[i] = 1.0 / (1.0 + g * (g + self.k_q[i]));
            self.k_plus_g[i] = self.k_q[i] + g;
        }
    }

    #[inline(always)]
    fn section(&self, i: usize, sig: f32, z1: &mut f32, z2: &mut f32) -> f32 {
        let g = self.g;
        let hp = (sig - self.k_plus_g[i] * *z1 - *z2) * self.a[i];
        let bp = g * hp + *z1;
        let lp = g * bp + *z2;
        *z1 = g * hp + bp;
        *z2 = g * bp + lp;
        if HP {
            hp
        } else {
            lp
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let mut sig = x;
        for i in 0..Self::STAGES {
            let (mut a, mut b) = (self.z1[i], self.z2[i]);
            sig = self.section(i, sig, &mut a, &mut b);
            self.z1[i] = a;
            self.z2[i] = b;
        }
        sig
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, l: &mut f32, r: &mut f32) {
        let (mut sl, mut sr) = (*l, *r);
        for i in 0..Self::STAGES {
            let (mut a, mut b) = (self.z1l[i], self.z2l[i]);
            sl = self.section(i, sl, &mut a, &mut b);
            self.z1l[i] = a;
            self.z2l[i] = b;
            let (mut a, mut b) = (self.z1r[i], self.z2r[i]);
            sr = self.section(i, sr, &mut a, &mut b);
            self.z1r[i] = a;
            self.z2r[i] = b;
        }
        *l = sl;
        *r = sr;
    }

    pub fn process_block(&mut self, data: &mut [f32]) {
        for v in data.iter_mut() {
            *v = self.process_sample(*v);
        }
    }

    pub fn process_block_to(&mut self, input: &[f32], out: &mut [f32]) {
        for (o, i) in out.iter_mut().zip(input) {
            *o = self.process_sample(*i);
        }
    }

    pub fn process_block_stereo(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            self.process_sample_stereo(a, b);
        }
    }

    pub fn reset(&mut self) {
        self.z1 = [0.0; MAX_STAGES];
        self.z2 = [0.0; MAX_STAGES];
        self.z1l = [0.0; MAX_STAGES];
        self.z2l = [0.0; MAX_STAGES];
        self.z1r = [0.0; MAX_STAGES];
        self.z2r = [0.0; MAX_STAGES];
    }
}
