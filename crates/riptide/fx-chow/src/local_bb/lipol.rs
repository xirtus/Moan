// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/BlockInterpolators.h` (`lipol_sse` as Surge's
//! `lipol_ps_blocksz` / `lipol_ps`, and scalar `lipol`) plus `dsp/MidSide.h`.
//! sst-basic-blocks: Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later.
// TODO(dedupe): move to core::bb
use symp_riptide_core::consts::BLOCK_SIZE;

const ZBQ: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

/// `lipol_sse<BLOCK_SIZE, false>` (Surge `lipol_ps_blocksz`). Also stands in for `lipol_ps`
/// after `set_blocksize(BLOCK_SIZE)`, which is the only way the chowdsp code uses it.
/// The SSE lanes are reproduced value-for-value: sample `4*i + j` of the line is
/// `current + (dy0 * zbq[j] + dy0 + ... + dy0)` with `i` accumulated adds, as in `updateLine`.
#[derive(Clone)]
pub struct LipolPs {
    line: [f32; BLOCK_SIZE],
    pub target: f32,
    pub current: f32,
}

impl Default for LipolPs {
    fn default() -> Self {
        Self::new()
    }
}

impl LipolPs {
    pub const fn new() -> Self {
        LipolPs {
            line: [0.0; BLOCK_SIZE],
            target: 0.0,
            current: 0.0,
        }
    }
    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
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
        self.set_target_instant(self.target);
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
        let register_size_inv = 1.0f32 / (BLOCK_SIZE >> 2) as f32;
        let dy0 = (self.target - self.current) * register_size_inv;
        let mut dy = [dy0 * ZBQ[0], dy0 * ZBQ[1], dy0 * ZBQ[2], dy0 * ZBQ[3]];
        for i in 0..(BLOCK_SIZE >> 2) {
            for j in 0..4 {
                self.line[(i << 2) + j] = cs + dy[j];
                dy[j] += dy0;
            }
        }
        self.current = self.target;
    }
    #[inline]
    pub fn multiply_block(&self, x: &mut [f32; BLOCK_SIZE]) {
        for i in 0..BLOCK_SIZE {
            x[i] *= self.line[i];
        }
    }
    #[inline]
    pub fn multiply_2_blocks(&self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        self.multiply_block(l);
        self.multiply_block(r);
    }
    /// `out = a * (1 - line) + b * line`, written into `a`.
    #[inline]
    pub fn fade_block_inplace(&self, a: &mut [f32; BLOCK_SIZE], b: &[f32; BLOCK_SIZE]) {
        for i in 0..BLOCK_SIZE {
            let sa = a[i] * (1.0 - self.line[i]);
            let sb = b[i] * self.line[i];
            a[i] = sa + sb;
        }
    }
    #[inline]
    pub fn fade_2_blocks_inplace(
        &self,
        a1: &mut [f32; BLOCK_SIZE],
        b1: &[f32; BLOCK_SIZE],
        a2: &mut [f32; BLOCK_SIZE],
        b2: &[f32; BLOCK_SIZE],
    ) {
        self.fade_block_inplace(a1, b1);
        self.fade_block_inplace(a2, b2);
    }
}

/// Scalar `lipol<float, BS, first_run_checks>`.
#[derive(Clone, Copy, Debug)]
pub struct Lipol<const FIRST_RUN_CHECKS: bool> {
    pub v: f32,
    pub new_v: f32,
    pub dv: f32,
    pub bs_inv: f32,
    pub first_run: bool,
}

impl<const FRC: bool> Lipol<FRC> {
    pub const fn new(block_size: usize) -> Self {
        Lipol {
            v: 0.0,
            new_v: 0.0,
            dv: 0.0,
            bs_inv: 1.0 / block_size as f32,
            first_run: true,
        }
    }
    pub fn reset(&mut self) {
        if FRC {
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
        if FRC && self.first_run {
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
    pub fn process(&mut self) {
        self.v += self.dv;
    }
}

/// Surge `Effect::applyStereoWidth` (sst `encodeMS` / `decodeMS` around `width.multiply_block`).
#[inline]
pub fn apply_stereo_width(l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE], width: &LipolPs) {
    let mut m = [0.0f32; BLOCK_SIZE];
    let mut s = [0.0f32; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        m[i] = 0.5 * (l[i] + r[i]);
        s[i] = 0.5 * (l[i] - r[i]);
    }
    width.multiply_block(&mut s);
    for i in 0..BLOCK_SIZE {
        l[i] = m[i] + s[i];
        r[i] = m[i] - s[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_reaches_target() {
        let mut l = LipolPs::new();
        l.set_target(1.0);
        let mut x = [1.0f32; BLOCK_SIZE];
        l.multiply_block(&mut x);
        assert!((x[BLOCK_SIZE - 1] - 1.0).abs() < 1e-6);
        assert!((x[0] - 1.0 / BLOCK_SIZE as f32).abs() < 1e-6);
    }
}
