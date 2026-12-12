// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/BlockInterpolators.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later): `lipol`, `lipol_sse`, `SimpleLerp`.
//!
//! Also hosts [`BbFloat`], the small float abstraction used by the templated-on-`T` blocks
//! (`lipol<T>`, `OnePoleLag<T>`, ...) so they work for both `f32` and `f64`.
use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;
use core::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

/// The float types the C++ templates are instantiated with (`float`, `double`).
pub trait BbFloat:
    Copy
    + Default
    + PartialEq
    + PartialOrd
    + core::fmt::Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
    + AddAssign
    + SubAssign
    + MulAssign
{
    const ZERO: Self;
    const ONE: Self;
    fn from_f64(x: f64) -> Self;
    fn from_f32(x: f32) -> Self;
    fn to_f64(self) -> f64;
    fn to_f32(self) -> f32;
    fn bb_abs(self) -> Self;
    fn bb_exp(self) -> Self;
    fn bb_sqrt(self) -> Self;
}

impl BbFloat for f32 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
    #[inline]
    fn from_f64(x: f64) -> Self {
        x as f32
    }
    #[inline]
    fn from_f32(x: f32) -> Self {
        x
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self as f64
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
    #[inline]
    fn bb_abs(self) -> Self {
        FloatExt::abs(self)
    }
    #[inline]
    fn bb_exp(self) -> Self {
        FloatExt::exp(self)
    }
    #[inline]
    fn bb_sqrt(self) -> Self {
        FloatExt::sqrt(self)
    }
}

impl BbFloat for f64 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
    #[inline]
    fn from_f64(x: f64) -> Self {
        x
    }
    #[inline]
    fn from_f32(x: f32) -> Self {
        x as f64
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32
    }
    #[inline]
    fn bb_abs(self) -> Self {
        F64Ext::abs(self)
    }
    #[inline]
    fn bb_exp(self) -> Self {
        F64Ext::exp(self)
    }
    #[inline]
    fn bb_sqrt(self) -> Self {
        F64Ext::sqrt(self)
    }
}

/// `lipol<T, defaultBlockSize, first_run_checks>`: a per-sample linear ramp from the previous
/// value to the new one over one block.
#[derive(Clone, Copy, Debug)]
pub struct Lipol<T: BbFloat, const DEFAULT_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool> {
    pub v: T,
    pub new_v: T,
    pub dv: T,
    pub bs_inv: T,
    pub first_run: bool,
}

impl<T: BbFloat, const DEFAULT_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool> Default
    for Lipol<T, DEFAULT_BLOCK_SIZE, FIRST_RUN_CHECKS>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T: BbFloat, const DEFAULT_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool>
    Lipol<T, DEFAULT_BLOCK_SIZE, FIRST_RUN_CHECKS>
{
    #[inline]
    pub fn bs_inv_def() -> T {
        T::ONE / T::from_f64(DEFAULT_BLOCK_SIZE as f64)
    }
    pub fn new() -> Self {
        let mut r = Self {
            v: T::ZERO,
            new_v: T::ZERO,
            dv: T::ZERO,
            bs_inv: Self::bs_inv_def(),
            first_run: true,
        };
        r.reset();
        r
    }
    pub fn reset(&mut self) {
        if FIRST_RUN_CHECKS {
            self.first_run = true;
        }
        self.new_v = T::ZERO;
        self.v = T::ZERO;
        self.dv = T::ZERO;
    }
    #[inline]
    pub fn new_value(&mut self, f: T) {
        self.v = self.new_v;
        self.new_v = f;
        if FIRST_RUN_CHECKS && self.first_run {
            self.v = f;
            self.first_run = false;
        }
        self.dv = (self.new_v - self.v) * self.bs_inv;
    }
    #[inline]
    pub fn instantize(&mut self) {
        self.v = self.new_v;
        self.dv = T::ZERO;
    }
    #[inline]
    pub fn get_target_value(&self) -> T {
        self.new_v
    }
    #[inline]
    pub fn process(&mut self) {
        self.v += self.dv;
    }
    /// This is useful if you want to use, say, a runtime switchable oversampling and not have
    /// multiple block sizes.
    #[inline]
    pub fn process_partial(&mut self, f: f32) {
        self.v += self.dv * T::from_f32(f);
    }
    /// Some clients specify strictly in the template; others do not. Make it so the template is
    /// the default but not the requirement.
    #[inline]
    pub fn set_block_size(&mut self, bs_override: i32) {
        self.bs_inv = T::ONE / T::from_f64(bs_override as f64);
    }
}

/// `lipol_sse<maxBlockSize, first_run_checks>`: a block-long linear ramp stored as a line of
/// `F32x4` registers, with block multiply / MAC / fade / pan helpers.
/// `QUADS` must equal `MAX_BLOCK_SIZE >> 2` (stable Rust can't derive it).
#[derive(Clone, Copy, Debug)]
pub struct LipolSse<const MAX_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool, const QUADS: usize> {
    line: [F32x4; QUADS],
    zero_up_by_quarters: F32x4,
    pub num_registers: usize,
    pub block_size: usize,
    pub block_size_inv: f32,
    pub register_size_inv: f32,
    pub target: f32,
    pub current: f32,
    pub first_run: bool,
}

impl<const MAX_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool, const QUADS: usize> Default
    for LipolSse<MAX_BLOCK_SIZE, FIRST_RUN_CHECKS, QUADS>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_BLOCK_SIZE: usize, const FIRST_RUN_CHECKS: bool, const QUADS: usize>
    LipolSse<MAX_BLOCK_SIZE, FIRST_RUN_CHECKS, QUADS>
{
    pub const MAX_REGISTERS: usize = MAX_BLOCK_SIZE >> 2;

    pub fn new() -> Self {
        assert!(MAX_BLOCK_SIZE & (MAX_BLOCK_SIZE.wrapping_sub(1)) == 0);
        assert!(QUADS == MAX_BLOCK_SIZE >> 2);
        Self {
            line: [[0.0; 4]; QUADS],
            zero_up_by_quarters: [0.25, 0.5, 0.75, 1.0],
            num_registers: MAX_BLOCK_SIZE >> 2,
            block_size: MAX_BLOCK_SIZE,
            block_size_inv: 1.0 / MAX_BLOCK_SIZE as f32,
            register_size_inv: 1.0 / (MAX_BLOCK_SIZE >> 2) as f32,
            target: 0.0,
            current: 0.0,
            first_run: true,
        }
    }

    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
        if FIRST_RUN_CHECKS && self.first_run {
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

    #[inline]
    pub fn instantize(&mut self) {
        let t = self.target;
        self.set_target_instant(t);
    }
    pub fn set_target_instantize(&mut self, f: f32) {
        self.set_target_instant(f);
    }
    pub fn set_target_instant(&mut self, f: f32) {
        self.target = f;
        self.current = f;
        self.update_line();
    }
    pub fn get_target(&self) -> f32 {
        self.target
    }

    /// Read access to the ramp registers.
    pub fn line(&self) -> &[F32x4] {
        &self.line[..self.num_registers]
    }

    /// Out = in * linearly-interpolated-target.
    pub fn multiply_block_to(&self, input: &[f32], out: &mut [f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                out[(i << 2) + k] = input[(i << 2) + k] * self.line[i][k];
            }
        }
    }

    pub fn multiply_block(&self, input: &mut [f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                input[(i << 2) + k] *= self.line[i][k];
            }
        }
    }

    pub fn multiply_2_blocks(&self, in1: &mut [f32], in2: &mut [f32]) {
        self.multiply_block(in1);
        self.multiply_block(in2);
    }

    pub fn multiply_2_blocks_to(
        &self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        self.multiply_block_to(in_l, out_l);
        self.multiply_block_to(in_r, out_r);
    }

    /// MAC means "multiply-accumulate": dst += src * line.
    pub fn mac_block_to(&self, src: &[f32], dst: &mut [f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                let j = (i << 2) + k;
                dst[j] = src[j] * self.line[i][k] + dst[j];
            }
        }
    }
    pub fn mac_2_blocks_to(&self, src1: &[f32], src2: &[f32], dst1: &mut [f32], dst2: &mut [f32]) {
        self.mac_block_to(src1, dst1);
        self.mac_block_to(src2, dst2);
    }

    /// out = a * (1-t) + b * t
    pub fn fade_blocks(&self, in_a: &[f32], in_b: &[f32], out: &mut [f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                let j = (i << 2) + k;
                let l = self.line[i][k];
                let sa = in_a[j] * (1.0 - l);
                let sb = in_b[j] * l;
                out[j] = sa + sb;
            }
        }
    }
    pub fn fade_block_to(&self, src1: &[f32], src2: &[f32], dst: &mut [f32]) {
        self.fade_blocks(src1, src2, dst);
    }
    pub fn fade_2_blocks_to(
        &self,
        src11: &[f32],
        src12: &[f32],
        src21: &[f32],
        src22: &[f32],
        dst1: &mut [f32],
        dst2: &mut [f32],
    ) {
        self.fade_block_to(src11, src12, dst1);
        self.fade_block_to(src21, src22, dst2);
    }

    pub fn fade_blocks_inplace(&self, in_a_out: &mut [f32], in_b: &[f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                let j = (i << 2) + k;
                let l = self.line[i][k];
                let sa = in_a_out[j] * (1.0 - l);
                let sb = in_b[j] * l;
                in_a_out[j] = sa + sb;
            }
        }
    }
    pub fn fade_2_blocks_inplace(
        &self,
        src11out: &mut [f32],
        src12: &[f32],
        src21out: &mut [f32],
        src22: &[f32],
    ) {
        self.fade_blocks_inplace(src11out, src12);
        self.fade_blocks_inplace(src21out, src22);
    }

    pub fn store_block(&self, out: &mut [f32]) {
        for i in 0..self.num_registers {
            out[(i << 2)..(i << 2) + 4].copy_from_slice(&self.line[i]);
        }
    }

    /// trixpan blocks:
    /// a = max(line, 0); b = min(line, 0);
    /// tl = (1-a) * L - b * R; tR = a * L + (1+b) * R
    pub fn trixpan_blocks(&self, l: &[f32], r: &[f32], d_l: &mut [f32], d_r: &mut [f32]) {
        for i in 0..self.num_registers {
            for k in 0..4 {
                let j = (i << 2) + k;
                let ln = self.line[i][k];
                // _mm_max_ps(zero, line) / _mm_min_ps(zero, line): second operand on NaN
                let a = if 0.0 > ln { 0.0 } else { ln };
                let b = if 0.0 < ln { 0.0 } else { ln };
                let lv = l[j];
                let rv = r[j];
                let tl = (1.0 - a) * lv - b * rv;
                let tr = a * lv + (1.0 + b) * rv;
                d_l[j] = tl;
                d_r[j] = tr;
            }
        }
    }

    pub fn set_blocksize(&mut self, bs: usize) {
        debug_assert!(bs & (bs.wrapping_sub(1)) == 0);
        debug_assert!(bs <= MAX_BLOCK_SIZE);
        debug_assert!(bs >= 4);
        self.block_size = bs;
        self.num_registers = bs >> 2;
        self.block_size_inv = 1.0 / self.block_size as f32;
        self.register_size_inv = 1.0 / (self.block_size >> 2) as f32;
    }

    fn update_line(&mut self) {
        let cs = self.current;
        let dy0 = (self.target - self.current) * self.register_size_inv;
        let mut dy = [
            dy0 * self.zero_up_by_quarters[0],
            dy0 * self.zero_up_by_quarters[1],
            dy0 * self.zero_up_by_quarters[2],
            dy0 * self.zero_up_by_quarters[3],
        ];
        for i in 0..self.num_registers {
            for k in 0..4 {
                self.line[i][k] = cs + dy[k];
                dy[k] += dy0;
            }
        }
        self.current = self.target;
    }
}

/// SimpleLerp: a stateless, block-size-templated linear ramp. Unlike lipol / lipol_sse it holds
/// no per-instance line: you pass the two endpoints on each call. `end` is the value the final
/// sample lands on (end-of-block convention): feed the previous block's value as `start` and
/// this block's as `end` to ramp a per-block parameter with no zipper. blockSize need not be a
/// power of two.
pub struct SimpleLerp<const BLOCK_SIZE: usize>;

impl<const BLOCK_SIZE: usize> SimpleLerp<BLOCK_SIZE> {
    /// dst[s] = start + (end - start) * (s + 1) / blockSize, s in [0, blockSize)
    #[inline]
    pub fn fill(start: f32, end: f32, dst: &mut [f32]) {
        let dv = (end - start) / BLOCK_SIZE as f32;
        for s in 0..BLOCK_SIZE {
            dst[s] = start + dv * (s + 1) as f32;
        }
    }
    /// dst[s] += ramp(s) * src[s]
    #[inline]
    pub fn multiply_accumulate(start: f32, end: f32, src: &[f32], dst: &mut [f32]) {
        let dv = (end - start) / BLOCK_SIZE as f32;
        for s in 0..BLOCK_SIZE {
            dst[s] += (start + dv * (s + 1) as f32) * src[s];
        }
    }
    /// dst[s] = ramp(s) * src[s]
    #[inline]
    pub fn multiply(start: f32, end: f32, src: &[f32], dst: &mut [f32]) {
        let dv = (end - start) / BLOCK_SIZE as f32;
        for s in 0..BLOCK_SIZE {
            dst[s] = (start + dv * (s + 1) as f32) * src[s];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lipol_ramps() {
        let mut l = Lipol::<f32, 32, true>::new();
        l.new_value(1.0);
        assert_eq!(l.v, 1.0); // first run snaps
        l.new_value(2.0);
        for _ in 0..32 {
            l.process();
        }
        assert!((l.v - 2.0).abs() < 1e-5);
        let mut d = Lipol::<f64, 16, false>::new();
        d.new_value(1.0);
        assert_eq!(d.v, 0.0);
        for _ in 0..16 {
            d.process();
        }
        assert!((d.v - 1.0).abs() < 1e-12);
    }

    #[test]
    fn lipol_sse_line() {
        let mut l = LipolSse::<32, true, 8>::new();
        l.set_target(0.0);
        l.set_target(1.0);
        let mut out = [0.0f32; 32];
        l.store_block(&mut out);
        assert!((out[31] - 1.0).abs() < 1e-6);
        assert!((out[0] - 1.0 / 32.0).abs() < 1e-6);
        for w in out.windows(2) {
            assert!(w[1] > w[0]);
        }
        let ones = [1.0f32; 32];
        let mut o2 = [0.0f32; 32];
        l.multiply_block_to(&ones, &mut o2);
        assert_eq!(out, o2);
        let zeros = [0.0f32; 32];
        let mut f = [0.0f32; 32];
        l.fade_blocks(&zeros, &ones, &mut f);
        assert_eq!(f, out);
    }

    #[test]
    fn simple_lerp() {
        let mut d = [0.0f32; 8];
        SimpleLerp::<8>::fill(0.0, 1.0, &mut d);
        assert_eq!(d[7], 1.0);
        assert_eq!(d[0], 0.125);
    }
}
