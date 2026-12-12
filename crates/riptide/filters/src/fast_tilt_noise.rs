// SPDX-License-Identifier: GPL-3.0-or-later
//! Tilted-noise filter: 11 Cytomic shelves run as a pipelined bank. Port of sst-filters
//! `FastTiltNoiseFilter.h`. Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.
//!
//! The filter is 11 samples latent by design (the input is noise); `init` pre-rolls 11 samples.
//! Lane layout is upstream's: three 4-lane queues, the second queue's lanes 0 and 1 use the
//! high-shelf (positive gain) mix and lanes 2 and 3 the low-shelf (negative gain) mix, and the
//! output is lane 2 of the third queue.

use crate::local_bb::*;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// What the filter asks of its host.
pub trait TiltNoiseHost {
    fn db_to_linear(&self, db: f32) -> f32;
    fn sample_rate_inv(&self) -> f64;
}

impl TiltNoiseHost for symp_riptide_core::Storage {
    fn db_to_linear(&self, db: f32) -> f32 {
        symp_riptide_core::Storage::db_to_linear(self, db)
    }
    fn sample_rate_inv(&self) -> f64 {
        self.dsamplerate_inv
    }
}

const K: F4 = F4::splat(1.86);
const ONE: F4 = F4::splat(1.0);
const TWO: F4 = F4::splat(2.0);

/// Lanes 0, 1 from `a`, lanes 2, 3 from `b` (upstream `and(mask, a) + andnot(mask, b)`).
#[inline(always)]
fn blend(a: F4, b: F4) -> F4 {
    F4([a[0] + 0.0, a[1] + 0.0, 0.0 + b[2], 0.0 + b[3]])
}

#[derive(Clone, Copy, Debug, Default)]
struct Bank {
    g: [F4; 3],
    a1: [F4; 3],
    a2: [F4; 3],
    a3: [F4; 3],
}

#[derive(Clone, Debug, Default)]
pub struct FastTiltNoiseFilter {
    q: [F4; 3],
    ic1: [F4; 3],
    ic2: [F4; 3],
    bank: Bank,
    m0: [F4; 3],
    m1: [F4; 3],
    m2: [F4; 3],
    d0: [F4; 3],
    d1: [F4; 3],
    d2: [F4; 3],
    first_block: bool,
}

impl FastTiltNoiseFilter {
    pub fn new() -> Self {
        FastTiltNoiseFilter {
            first_block: true,
            ..Default::default()
        }
    }

    /// Set up the 11 shelves (10 Hz * 2^(i+1)) and pre-roll with 11 `startup_noise` samples.
    pub fn init<H: TiltNoiseHost + ?Sized>(
        &mut self,
        host: &H,
        startup_noise: &[f32; 11],
        initial_gain: f32,
    ) {
        let mut g = [0.0f32; 11];
        for (i, gi) in g.iter_mut().enumerate() {
            let freq = 2.0f64.powi(i as i32 + 1) * 10.0f32 as f64;
            *gi = fasttan((PI * freq * host.sample_rate_inv()) as f32);
        }
        let gs = [
            F4::set_ps(g[3], g[2], g[1], g[0]),
            F4::set_ps(g[7], g[6], g[5], g[4]),
            F4::set_ps(0.0, g[10], g[9], g[8]),
        ];
        for i in 0..3 {
            let gk = gs[i] + K;
            self.bank.g[i] = gs[i];
            self.bank.a1[i] = ONE / (ONE + gs[i] * gk);
            self.bank.a2[i] = gs[i] * self.bank.a1[i];
            self.bank.a3[i] = gs[i] * self.bank.a2[i];
        }
        self.set_coeff(host, initial_gain);
        for v in startup_noise.iter() {
            let mut x = *v;
            self.step(&mut x);
        }
    }

    /// Slope gain in dB (six low shelves get the inverted gain).
    pub fn set_coeff<H: TiltNoiseHost + ?Sized>(&mut self, host: &H, gain: f32) {
        let neg_gain = host.db_to_linear(-gain);
        let pos_gain = host.db_to_linear(gain);
        let first_a = F4::splat(neg_gain);
        let third_a = F4::splat(pos_gain);
        let first_m0 = ONE;
        let third_m0 = third_a * third_a;
        let first_m1 = K * (first_a - ONE);
        let third_m1 = (K * (ONE - third_a)) * third_a;
        let first_m2 = first_a * first_a - ONE;
        let third_m2 = ONE - third_a * third_a;
        self.m0 = [first_m0, blend(third_m0, first_m0), third_m0];
        self.m1 = [first_m1, blend(third_m1, first_m1), third_m1];
        self.m2 = [first_m2, blend(third_m2, first_m2), third_m2];
    }

    /// `step`: push one sample in, get the (11-sample latent) output back in place.
    #[inline]
    pub fn step(&mut self, vin: &mut f32) {
        let old_first = self.q[0];
        let old_second = self.q[1];
        self.q[0] = F4([*vin, old_first[0], old_first[1], old_first[2]]);
        self.q[1] = F4([old_first[3], old_second[0], old_second[1], old_second[2]]);
        let t = self.q[2];
        self.q[2] = F4([old_second[3], t[0], t[1], t[2]]);

        for i in 0..3 {
            let v3 = self.q[i] - self.ic2[i];
            let v1 = self.bank.a1[i] * self.ic1[i] + self.bank.a2[i] * v3;
            let v2 = self.ic2[i] + (self.bank.a2[i] * self.ic1[i] + self.bank.a3[i] * v3);
            self.ic1[i] = TWO * v1 - self.ic1[i];
            self.ic2[i] = TWO * v2 - self.ic2[i];
            self.q[i] = self.m0[i] * self.q[i] + (self.m1[i] * v1 + self.m2[i] * v2);
        }
        *vin = self.q[2][2];
    }

    pub fn set_coeff_for_block<H: TiltNoiseHost + ?Sized>(
        &mut self,
        host: &H,
        block_size: usize,
        gain: f32,
    ) {
        let (mut p0, mut p1, mut p2) = (self.m0, self.m1, self.m2);
        self.set_coeff(host, gain);
        if self.first_block {
            p0 = self.m0;
            p1 = self.m1;
            p2 = self.m2;
            self.first_block = false;
        }
        let obs = F4::splat(1.0f32 / block_size as f32);
        for i in 0..3 {
            self.d0[i] = (self.m0[i] - p0[i]) * obs;
            self.d1[i] = (self.m1[i] - p1[i]) * obs;
            self.d2[i] = (self.m2[i] - p2[i]) * obs;
        }
        self.m0 = p0;
        self.m1 = p1;
        self.m2 = p2;
    }

    pub fn process_block_step(&mut self, input: &mut f32) {
        self.step(input);
        for i in 0..3 {
            self.m0[i] = self.m0[i] + self.d0[i];
        }
        for i in 0..3 {
            self.m1[i] = self.m1[i] + self.d1[i];
        }
        for i in 0..3 {
            self.m2[i] = self.m2[i] + self.d2[i];
        }
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        for (o, i) in output.iter_mut().zip(input) {
            *o = *i;
            self.process_block_step(o);
        }
    }
}
