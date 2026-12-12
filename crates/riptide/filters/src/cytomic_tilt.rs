// SPDX-License-Identifier: GPL-3.0-or-later
//! Tilt EQ from a Cytomic low shelf into a high shelf: port of sst-filters `CytomicTilt.h`.
//! Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.
//!
//! All upstream lanes share coefficients, so this keeps scalar coefficients and two channels of
//! state.

use crate::local_bb::*;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug, Default)]
struct Co {
    a1: f32,
    a2: f32,
    a3: f32,
    m0_lo: f32,
    m1_lo: f32,
    m2_lo: f32,
    m0_hi: f32,
    m1_hi: f32,
    m2_hi: f32,
}

impl Co {
    fn sub_scaled(self, p: Co, s: f32) -> Co {
        Co {
            a1: (self.a1 - p.a1) * s,
            a2: (self.a2 - p.a2) * s,
            a3: (self.a3 - p.a3) * s,
            m0_lo: (self.m0_lo - p.m0_lo) * s,
            m1_lo: (self.m1_lo - p.m1_lo) * s,
            m2_lo: (self.m2_lo - p.m2_lo) * s,
            m0_hi: (self.m0_hi - p.m0_hi) * s,
            m1_hi: (self.m1_hi - p.m1_hi) * s,
            m2_hi: (self.m2_hi - p.m2_hi) * s,
        }
    }
    fn add(&mut self, d: &Co) {
        self.a1 += d.a1;
        self.a2 += d.a2;
        self.a3 += d.a3;
        self.m0_lo += d.m0_lo;
        self.m1_lo += d.m1_lo;
        self.m2_lo += d.m2_lo;
        self.m0_hi += d.m0_hi;
        self.m1_hi += d.m1_hi;
        self.m2_hi += d.m2_hi;
    }
}

/// `sst::filters::CytomicTilt` (stereo).
#[derive(Clone, Debug)]
pub struct CytomicTilt {
    ic1_lo: [f32; 2],
    ic2_lo: [f32; 2],
    ic1_hi: [f32; 2],
    ic2_hi: [f32; 2],
    pub g: f32,
    pub k: f32,
    co: Co,
    dco: Co,
    first_block: bool,
}

impl Default for CytomicTilt {
    fn default() -> Self {
        Self::new()
    }
}

impl CytomicTilt {
    pub fn new() -> Self {
        CytomicTilt {
            ic1_lo: [0.0; 2],
            ic2_lo: [0.0; 2],
            ic1_hi: [0.0; 2],
            ic2_hi: [0.0; 2],
            g: 0.0,
            k: 0.0,
            co: Co::default(),
            dco: Co::default(),
            first_block: true,
        }
    }

    pub fn init(&mut self) {
        self.ic1_lo = [0.0; 2];
        self.ic2_lo = [0.0; 2];
        self.ic1_hi = [0.0; 2];
        self.ic2_hi = [0.0; 2];
    }

    /// The Cytomic documents use 10^(dB/40); for `amp` pass `db_to_linear(dB * 0.5)`.
    pub fn set_coeff(&mut self, freq: f32, res: f32, sr_inv: f32, amp: f32) {
        let conorm = clampf(freq * sr_inv, 0.0, 0.499);
        let res = clampf(res, 0.0, 0.98);
        let g = fasttan((PI * conorm as f64) as f32);
        let k = (2.0 - 2.0 * res as f64) as f32;
        self.g = g;
        self.k = k;
        let gk = g + k;
        let a1 = 1.0 / (1.0 + g * gk);
        let a2 = g * a1;
        let a3 = g * a2;
        let inv_a = 1.0 / amp;
        let m0_hi = amp * amp;
        self.co = Co {
            a1,
            a2,
            a3,
            m0_lo: 1.0,
            m1_lo: k * (inv_a - 1.0),
            m2_lo: inv_a * inv_a - 1.0,
            m0_hi,
            m1_hi: (k * (1.0 - amp)) * amp,
            m2_hi: 1.0 - m0_hi,
        };
    }

    pub fn set_coeff_for_block(
        &mut self,
        block_size: usize,
        freq: f32,
        res: f32,
        sr_inv: f32,
        amp: f32,
    ) {
        let mut prior = self.co;
        self.set_coeff(freq, res, sr_inv, amp);
        if self.first_block {
            prior = self.co;
            self.first_block = false;
        }
        let obs = 1.0f32 / block_size as f32;
        self.dco = self.co.sub_scaled(prior, obs);
        self.co = prior;
    }

    pub fn retain_coeff_for_block(&mut self) {
        self.dco = Co::default();
    }

    #[inline]
    fn step_ch(&mut self, ch: usize, vin: f32) -> f32 {
        let c = &self.co;
        let v3 = vin - self.ic2_lo[ch];
        let v1 = c.a1 * self.ic1_lo[ch] + c.a2 * v3;
        let v2 = self.ic2_lo[ch] + (c.a2 * self.ic1_lo[ch] + c.a3 * v3);
        self.ic1_lo[ch] = 2.0 * v1 - self.ic1_lo[ch];
        self.ic2_lo[ch] = 2.0 * v2 - self.ic2_lo[ch];
        let lsv = c.m0_lo * vin + (c.m1_lo * v1 + c.m2_lo * v2);
        let nv3 = lsv - self.ic2_hi[ch];
        let nv1 = c.a1 * self.ic1_hi[ch] + c.a2 * nv3;
        let nv2 = self.ic2_hi[ch] + (c.a2 * self.ic1_hi[ch] + c.a3 * nv3);
        self.ic1_hi[ch] = 2.0 * nv1 - self.ic1_hi[ch];
        self.ic2_hi[ch] = 2.0 * nv2 - self.ic2_hi[ch];
        c.m0_hi * lsv + (c.m1_hi * nv1 + c.m2_hi * nv2)
    }

    /// `step(that, L, R)` (no coefficient advance).
    pub fn step(&mut self, l: &mut f32, r: &mut f32) {
        *l = self.step_ch(0, *l);
        *r = self.step_ch(1, *r);
    }

    pub fn process_block_step_stereo(&mut self, l: &mut f32, r: &mut f32) {
        self.step(l, r);
        let d = self.dco;
        self.co.add(&d);
    }

    /// Mono: upstream runs the right lane on 0.
    pub fn process_block_step(&mut self, l: &mut f32) {
        let mut tmp = 0.0f32;
        self.process_block_step_stereo(l, &mut tmp);
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        for k in 0..n {
            let (mut a, mut b) = (in_l[k], in_r[k]);
            self.process_block_step_stereo(&mut a, &mut b);
            out_l[k] = a;
            out_r[k] = b;
        }
    }

    pub fn process_block(&mut self, input: &[f32], out: &mut [f32]) {
        for (o, i) in out.iter_mut().zip(input) {
            *o = *i;
            self.process_block_step(o);
        }
    }
}
