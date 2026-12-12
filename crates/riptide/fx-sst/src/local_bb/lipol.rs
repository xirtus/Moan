// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/BlockInterpolators.h` (`lipol`, `lipol_sse`). Copyright
//! 2019-2026 Paul Walker and the Surge Synth Team (originally Surge, Vember Audio), GPL-3.0-or-later.
//! TODO(dedupe): move to core::bb.
use super::ops::{sse_max, sse_min, F4};

/// `lipol<float, 32, first_run_checks>`: a scalar per-sample linear interpolator.
#[derive(Clone, Copy, Debug)]
pub struct Lipol<const FIRST_RUN_CHECKS: bool> {
    pub v: f32,
    pub new_v: f32,
    pub dv: f32,
    pub bs_inv: f32,
    pub first_run: bool,
}

impl<const F: bool> Default for Lipol<F> {
    fn default() -> Self {
        Self::new(32)
    }
}

impl<const F: bool> Lipol<F> {
    pub fn new(default_block_size: usize) -> Self {
        Lipol {
            v: 0.0,
            new_v: 0.0,
            dv: 0.0,
            bs_inv: 1.0 / default_block_size as f32,
            first_run: true,
        }
    }
    pub fn reset(&mut self) {
        if F {
            self.first_run = true;
        }
        self.new_v = 0.0;
        self.v = 0.0;
        self.dv = 0.0;
    }
    #[inline]
    pub fn new_value(&mut self, f: f32) {
        self.v = self.new_v;
        self.new_v = f;
        if F && self.first_run {
            self.v = f;
            self.first_run = false;
        }
        self.dv = (self.new_v - self.v) * self.bs_inv;
    }
    #[inline]
    pub fn instantize(&mut self) {
        self.v = self.new_v;
        self.dv = 0.0;
    }
    #[inline]
    pub fn get_target_value(&self) -> f32 {
        self.new_v
    }
    #[inline]
    pub fn process(&mut self) {
        self.v += self.dv;
    }
    pub fn set_block_size(&mut self, bs: usize) {
        self.bs_inv = 1.0 / bs as f32;
    }
}

/// `lipol_sse<32, first_run_checks>`: a block-wide linear ramp stored as SIMD quads.
#[derive(Clone, Debug)]
pub struct LipolSse<const MAX_BS: usize, const FIRST_RUN_CHECKS: bool> {
    line: [F4; 16],
    num_registers: usize,
    block_size: usize,
    register_size_inv: f32,
    pub target: f32,
    pub current: f32,
    pub first_run: bool,
}

const ZBQ: F4 = [0.25, 0.5, 0.75, 1.0];

impl<const MAX_BS: usize, const F: bool> Default for LipolSse<MAX_BS, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_BS: usize, const F: bool> LipolSse<MAX_BS, F> {
    pub fn new() -> Self {
        assert!(MAX_BS <= 64 && MAX_BS.is_power_of_two());
        LipolSse {
            line: [[0.0; 4]; 16],
            num_registers: MAX_BS >> 2,
            block_size: MAX_BS,
            register_size_inv: 1.0 / (MAX_BS >> 2) as f32,
            target: 0.0,
            current: 0.0,
            first_run: true,
        }
    }
    pub fn set_blocksize(&mut self, bs: usize) {
        debug_assert!(bs.is_power_of_two() && bs <= MAX_BS && bs >= 4);
        self.block_size = bs;
        self.num_registers = bs >> 2;
        self.register_size_inv = 1.0 / (bs >> 2) as f32;
    }
    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
        if F && self.first_run {
            self.first_run = false;
            self.current = f;
        }
        self.update_line();
    }
    pub fn set_target_smoothed(&mut self, f: f32) {
        const COEF: f32 = 0.25;
        const COEF_M1: f32 = 1.0 - COEF;
        self.current = self.target;
        let p1 = COEF * f;
        let p2 = COEF_M1 * self.target;
        self.target = p1 + p2;
        self.update_line();
    }
    pub fn instantize(&mut self) {
        let t = self.target;
        self.set_target_instant(t);
    }
    pub fn set_target_instant(&mut self, f: f32) {
        self.target = f;
        self.current = f;
        self.update_line();
    }
    pub fn get_target(&self) -> f32 {
        self.target
    }
    fn update_line(&mut self) {
        let cs = self.current;
        let dy0 = (self.target - self.current) * self.register_size_inv;
        let mut dy = [dy0 * ZBQ[0], dy0 * ZBQ[1], dy0 * ZBQ[2], dy0 * ZBQ[3]];
        for i in 0..self.num_registers {
            self.line[i] = [cs + dy[0], cs + dy[1], cs + dy[2], cs + dy[3]];
            for d in dy.iter_mut() {
                *d += dy0;
            }
        }
        self.current = self.target;
    }
    #[inline]
    fn l(&self, i: usize) -> f32 {
        self.line[i >> 2][i & 3]
    }
    pub fn multiply_block(&self, x: &mut [f32]) {
        for i in 0..self.block_size {
            x[i] *= self.l(i);
        }
    }
    pub fn multiply_block_to(&self, x: &[f32], out: &mut [f32]) {
        for i in 0..self.block_size {
            out[i] = x[i] * self.l(i);
        }
    }
    pub fn multiply_2_blocks(&self, a: &mut [f32], b: &mut [f32]) {
        self.multiply_block(a);
        self.multiply_block(b);
    }
    pub fn mac_block_to(&self, src: &[f32], dst: &mut [f32]) {
        for i in 0..self.block_size {
            dst[i] = src[i] * self.l(i) + dst[i];
        }
    }
    pub fn mac_2_blocks_to(&self, s1: &[f32], s2: &[f32], d1: &mut [f32], d2: &mut [f32]) {
        self.mac_block_to(s1, d1);
        self.mac_block_to(s2, d2);
    }
    /// out = a * (1 - t) + b * t
    pub fn fade_blocks(&self, a: &[f32], b: &[f32], out: &mut [f32]) {
        for i in 0..self.block_size {
            let t = self.l(i);
            out[i] = a[i] * (1.0 - t) + b[i] * t;
        }
    }
    pub fn fade_blocks_inplace(&self, a_out: &mut [f32], b: &[f32]) {
        for i in 0..self.block_size {
            let t = self.l(i);
            a_out[i] = a_out[i] * (1.0 - t) + b[i] * t;
        }
    }
    pub fn fade_2_blocks_inplace(&self, a1: &mut [f32], b1: &[f32], a2: &mut [f32], b2: &[f32]) {
        self.fade_blocks_inplace(a1, b1);
        self.fade_blocks_inplace(a2, b2);
    }
    pub fn store_block(&self, out: &mut [f32]) {
        for i in 0..self.block_size {
            out[i] = self.l(i);
        }
    }
    /// trixpan: a = max(line, 0), b = min(line, 0); tL = (1-a)L - bR; tR = aL + (1+b)R.
    pub fn trixpan_blocks(&self, l: &[f32], r: &[f32], d_l: &mut [f32], d_r: &mut [f32]) {
        for i in 0..self.block_size {
            let t = self.l(i);
            let a = sse_max(0.0, t);
            let b = sse_min(0.0, t);
            let (lv, rv) = (l[i], r[i]);
            d_l[i] = (1.0 - a) * lv - b * rv;
            d_r[i] = a * lv + (1.0 + b) * rv;
        }
    }
}
