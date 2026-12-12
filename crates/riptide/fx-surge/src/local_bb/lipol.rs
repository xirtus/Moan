// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/BlockInterpolators.h` (`lipol`, `lipol_sse`) and `dsp/Lag.h`
//! (`OnePoleLag` / `SurgeLag`). Copyright the Surge Synth Team; Vember Audio (pre-2018).
// TODO(dedupe): move to core::bb

use symp_riptide_core::consts::BLOCK_SIZE;

/// sst `lipol<float, BLOCK_SIZE, first_run_checks>` (Surge `lipol<float, first>`).
#[derive(Clone, Copy, Debug)]
pub struct Lipol<const FIRST: bool> {
    pub v: f32,
    pub new_v: f32,
    pub dv: f32,
    pub bs_inv: f32,
    pub first_run: bool,
}

impl<const FIRST: bool> Default for Lipol<FIRST> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const FIRST: bool> Lipol<FIRST> {
    pub const fn new() -> Self {
        Self {
            v: 0.0,
            new_v: 0.0,
            dv: 0.0,
            bs_inv: 1.0 / BLOCK_SIZE as f32,
            first_run: true,
        }
    }
    pub fn reset(&mut self) {
        if FIRST {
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
        if FIRST && self.first_run {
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
    #[inline]
    pub fn set_block_size(&mut self, bs: usize) {
        self.bs_inv = 1.0 / bs as f32;
    }
}

/// sst `lipol_sse<MAX_BS, FIRST>`; Surge `lipol_ps_blocksz` is `LipolPs<32, false>`.
/// The SSE line registers are stored as plain floats (`line[i]` = 4 consecutive samples).
#[derive(Clone, Copy, Debug)]
pub struct LipolPs<const MAX_BS: usize, const FIRST: bool> {
    line: [f32; MAX_BS],
    pub num_registers: usize,
    pub block_size: usize,
    pub block_size_inv: f32,
    pub register_size_inv: f32,
    pub target: f32,
    pub current: f32,
    pub first_run: bool,
}

/// Surge `lipol_ps_blocksz`.
pub type LipolPsBlock = LipolPs<BLOCK_SIZE, false>;

impl<const MAX_BS: usize, const FIRST: bool> Default for LipolPs<MAX_BS, FIRST> {
    fn default() -> Self {
        Self::new()
    }
}

const ZBQ: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

impl<const MAX_BS: usize, const FIRST: bool> LipolPs<MAX_BS, FIRST> {
    pub const fn new() -> Self {
        Self {
            line: [0.0; MAX_BS],
            num_registers: MAX_BS >> 2,
            block_size: MAX_BS,
            block_size_inv: 1.0 / MAX_BS as f32,
            register_size_inv: 1.0 / (MAX_BS >> 2) as f32,
            target: 0.0,
            current: 0.0,
            first_run: true,
        }
    }
    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
        if FIRST && self.first_run {
            self.first_run = false;
            self.current = f;
        }
        self.update_line();
    }
    pub fn set_target_smoothed(&mut self, f: f32) {
        let coef = 0.25f32;
        let coef_m1 = 1.0 - coef;
        self.current = self.target;
        let p1 = coef * f;
        let p2 = coef_m1 * self.target;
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
    pub fn set_blocksize(&mut self, bs: usize) {
        debug_assert!(bs.is_power_of_two() && bs <= MAX_BS && bs >= 4);
        self.block_size = bs;
        self.num_registers = bs >> 2;
        self.block_size_inv = 1.0 / bs as f32;
        self.register_size_inv = 1.0 / (bs >> 2) as f32;
    }
    fn update_line(&mut self) {
        let cs = self.current;
        let dy0 = (self.target - self.current) * self.register_size_inv;
        let mut dy = [dy0 * ZBQ[0], dy0 * ZBQ[1], dy0 * ZBQ[2], dy0 * ZBQ[3]];
        for i in 0..self.num_registers {
            for k in 0..4 {
                self.line[i * 4 + k] = cs + dy[k];
                dy[k] += dy0;
            }
        }
        self.current = self.target;
    }
    #[inline]
    fn n(&self) -> usize {
        self.num_registers << 2
    }
    /// The interpolation line (one value per sample).
    #[inline]
    pub fn line(&self) -> &[f32] {
        &self.line[..self.n()]
    }
    pub fn multiply_block(&self, d: &mut [f32]) {
        for i in 0..self.n() {
            d[i] *= self.line[i];
        }
    }
    pub fn multiply_block_to(&self, src: &[f32], dst: &mut [f32]) {
        for i in 0..self.n() {
            dst[i] = src[i] * self.line[i];
        }
    }
    pub fn multiply_2_blocks(&self, a: &mut [f32], b: &mut [f32]) {
        self.multiply_block(a);
        self.multiply_block(b);
    }
    pub fn multiply_2_blocks_to(&self, a: &[f32], b: &[f32], oa: &mut [f32], ob: &mut [f32]) {
        self.multiply_block_to(a, oa);
        self.multiply_block_to(b, ob);
    }
    pub fn mac_block_to(&self, src: &[f32], dst: &mut [f32]) {
        for i in 0..self.n() {
            dst[i] += src[i] * self.line[i];
        }
    }
    pub fn mac_2_blocks_to(&self, s1: &[f32], s2: &[f32], d1: &mut [f32], d2: &mut [f32]) {
        self.mac_block_to(s1, d1);
        self.mac_block_to(s2, d2);
    }
    /// out = a * (1 - t) + b * t
    pub fn fade_block_to(&self, a: &[f32], b: &[f32], out: &mut [f32]) {
        for i in 0..self.n() {
            out[i] = a[i] * (1.0 - self.line[i]) + b[i] * self.line[i];
        }
    }
    pub fn fade_blocks_inplace(&self, a_out: &mut [f32], b: &[f32]) {
        for i in 0..self.n() {
            a_out[i] = a_out[i] * (1.0 - self.line[i]) + b[i] * self.line[i];
        }
    }
    pub fn fade_2_blocks_inplace(&self, l: &mut [f32], wl: &[f32], r: &mut [f32], wr: &[f32]) {
        self.fade_blocks_inplace(l, wl);
        self.fade_blocks_inplace(r, wr);
    }
    pub fn store_block(&self, out: &mut [f32]) {
        out[..self.n()].copy_from_slice(&self.line[..self.n()]);
    }
}

/// sst `SurgeLag<T, first_run_checks>` (`OnePoleLag`).
#[derive(Clone, Copy, Debug)]
pub struct Lag<const FIRST: bool> {
    pub v: f32,
    pub target_v: f32,
    pub lp: f32,
    pub lpinv: f32,
    pub first_run: bool,
}

impl<const FIRST: bool> Default for Lag<FIRST> {
    fn default() -> Self {
        Self::new(0.004)
    }
}

impl<const FIRST: bool> Lag<FIRST> {
    pub const fn new(rate: f32) -> Self {
        Self {
            v: 0.0,
            target_v: 0.0,
            lp: rate,
            lpinv: 1.0 - rate,
            first_run: true,
        }
    }
    pub fn set_rate(&mut self, lp: f32) {
        self.lp = lp;
        self.lpinv = 1.0 - lp;
    }
    #[inline]
    pub fn new_value(&mut self, f: f32) {
        self.target_v = f;
        if FIRST && self.first_run {
            self.v = self.target_v;
            self.first_run = false;
        }
    }
    #[inline]
    pub fn start_value(&mut self, f: f32) {
        self.target_v = f;
        self.v = f;
        self.first_run = false;
    }
    #[inline]
    pub fn instantize(&mut self) {
        let t = self.target_v;
        self.start_value(t);
    }
    #[inline]
    pub fn process(&mut self) {
        self.v = self.v * self.lpinv + self.target_v * self.lp;
    }
}

/// Double-precision `SurgeLag<double>` (used by `BiquadFilter` coefficient smoothing).
#[derive(Clone, Copy, Debug)]
pub struct LagD {
    pub v: f64,
    pub target_v: f64,
    pub lp: f64,
    pub lpinv: f64,
    pub first_run: bool,
}

impl Default for LagD {
    fn default() -> Self {
        Self::new(0.004)
    }
}

impl LagD {
    pub const fn new(rate: f64) -> Self {
        Self {
            v: 0.0,
            target_v: 0.0,
            lp: rate,
            lpinv: 1.0 - rate,
            first_run: true,
        }
    }
    pub fn set_rate(&mut self, lp: f64) {
        self.lp = lp;
        self.lpinv = 1.0 - lp;
    }
    #[inline]
    pub fn new_value(&mut self, f: f64) {
        self.target_v = f;
        if self.first_run {
            self.v = self.target_v;
            self.first_run = false;
        }
    }
    #[inline]
    pub fn start_value(&mut self, f: f64) {
        self.target_v = f;
        self.v = f;
        self.first_run = false;
    }
    #[inline]
    pub fn instantize(&mut self) {
        let t = self.target_v;
        self.start_value(t);
    }
    #[inline]
    pub fn process(&mut self) {
        self.v = self.v * self.lpinv + self.target_v * self.lp;
    }
}
