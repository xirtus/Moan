// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `CytomicTilt.h` (Andrew Simper's SVF tilt shelves) and sst-basic-blocks
//! `fasttan`. Copyright the Surge Synth Team.
// TODO(dedupe): move to the filters crate

#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[inline]
pub fn fasttan(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (-135135.0 + x2 * (17325.0 + x2 * (-378.0 + x2)));
    let denominator = -135135.0 + x2 * (62370.0 + x2 * (-3150.0 + 28.0 * x2));
    numerator / denominator
}

#[derive(Clone, Copy, Default)]
struct Co {
    a1: f32,
    a2: f32,
    a3: f32,
    m0lo: f32,
    m1lo: f32,
    m2lo: f32,
    m0hi: f32,
    m1hi: f32,
    m2hi: f32,
}

/// Stereo `CytomicTilt` (lanes 0 and 1 of the SSE version).
pub struct CytomicTilt {
    ic1lo: [f32; 2],
    ic2lo: [f32; 2],
    ic1hi: [f32; 2],
    ic2hi: [f32; 2],
    c: Co,
    d: Co,
    first_block: bool,
}

impl Default for CytomicTilt {
    fn default() -> Self {
        Self {
            ic1lo: [0.0; 2],
            ic2lo: [0.0; 2],
            ic1hi: [0.0; 2],
            ic2hi: [0.0; 2],
            c: Co::default(),
            d: Co::default(),
            first_block: true,
        }
    }
}

impl CytomicTilt {
    /// `amp` is `db_to_linear(dB * 0.5)`.
    pub fn set_coeff(&mut self, freq: f32, res: f32, sr_inv: f32, amp: f32) {
        let conorm = (freq * sr_inv).clamp(0.0, 0.499);
        let res = res.clamp(0.0, 0.98);
        let g = fasttan((core::f64::consts::PI * conorm as f64) as f32);
        let k = (2.0 - 2.0 * res as f64) as f32;
        let gk = g + k;
        let a1 = 1.0 / (1.0 + g * gk);
        let a2 = g * a1;
        let a3 = g * a2;
        let a = amp;
        let inv_a = 1.0 / a;
        let m0hi = a * a;
        self.c = Co {
            a1,
            a2,
            a3,
            m0lo: 1.0,
            m1lo: k * (inv_a - 1.0),
            m2lo: inv_a * inv_a - 1.0,
            m0hi,
            m1hi: (k * (1.0 - a)) * a,
            m2hi: 1.0 - m0hi,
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
        let mut prior = self.c;
        self.set_coeff(freq, res, sr_inv, amp);
        if self.first_block {
            prior = self.c;
            self.first_block = false;
        }
        let obs = 1.0 / block_size as f32;
        let n = self.c;
        self.d = Co {
            a1: (n.a1 - prior.a1) * obs,
            a2: (n.a2 - prior.a2) * obs,
            a3: (n.a3 - prior.a3) * obs,
            m0lo: (n.m0lo - prior.m0lo) * obs,
            m1lo: (n.m1lo - prior.m1lo) * obs,
            m2lo: (n.m2lo - prior.m2lo) * obs,
            m0hi: (n.m0hi - prior.m0hi) * obs,
            m1hi: (n.m1hi - prior.m1hi) * obs,
            m2hi: (n.m2hi - prior.m2hi) * obs,
        };
        self.c = prior;
    }

    #[inline]
    fn step(&mut self, ch: usize, vin: f32) -> f32 {
        let c = &self.c;
        let v3 = vin - self.ic2lo[ch];
        let v1 = c.a1 * self.ic1lo[ch] + c.a2 * v3;
        let v2 = self.ic2lo[ch] + (c.a2 * self.ic1lo[ch] + c.a3 * v3);
        self.ic1lo[ch] = 2.0 * v1 - self.ic1lo[ch];
        self.ic2lo[ch] = 2.0 * v2 - self.ic2lo[ch];
        let lsv = c.m0lo * vin + (c.m1lo * v1 + c.m2lo * v2);
        let nv3 = lsv - self.ic2hi[ch];
        let nv1 = c.a1 * self.ic1hi[ch] + c.a2 * nv3;
        let nv2 = self.ic2hi[ch] + (c.a2 * self.ic1hi[ch] + c.a3 * nv3);
        self.ic1hi[ch] = 2.0 * nv1 - self.ic1hi[ch];
        self.ic2hi[ch] = 2.0 * nv2 - self.ic2hi[ch];
        c.m0hi * lsv + (c.m1hi * nv1 + c.m2hi * nv2)
    }

    pub fn process_block(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            l[i] = self.step(0, l[i]);
            r[i] = self.step(1, r[i]);
            let d = self.d;
            let c = &mut self.c;
            c.a1 += d.a1;
            c.a2 += d.a2;
            c.a3 += d.a3;
            c.m0lo += d.m0lo;
            c.m1lo += d.m1lo;
            c.m2lo += d.m2lo;
            c.m0hi += d.m0hi;
            c.m1hi += d.m1hi;
            c.m2hi += d.m2hi;
        }
    }

    pub fn init(&mut self) {
        self.ic1lo = [0.0; 2];
        self.ic2lo = [0.0; 2];
        self.ic1hi = [0.0; 2];
        self.ic2hi = [0.0; 2];
    }
}
