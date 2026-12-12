// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/Lag.h` (`OnePoleLag` / `SurgeLag`). Copyright 2019-2026 Paul
//! Walker and the Surge Synth Team (originally Surge, Vember Audio), GPL-3.0-or-later.
//! TODO(dedupe): move to core::bb.

/// Abstraction over f32 / f64 for the lag.
pub trait LagFloat:
    Copy + core::ops::Mul<Output = Self> + core::ops::Add<Output = Self> + core::ops::Sub<Output = Self>
{
    fn from_f64(x: f64) -> Self;
    fn one() -> Self;
    fn zero() -> Self;
}
impl LagFloat for f32 {
    fn from_f64(x: f64) -> Self {
        x as f32
    }
    fn one() -> Self {
        1.0
    }
    fn zero() -> Self {
        0.0
    }
}
impl LagFloat for f64 {
    fn from_f64(x: f64) -> Self {
        x
    }
    fn one() -> Self {
        1.0
    }
    fn zero() -> Self {
        0.0
    }
}

/// `SurgeLag<T, first_run_checks>`: one-pole smoother `v = v * (1 - lp) + target * lp`.
#[derive(Clone, Copy, Debug)]
pub struct SurgeLag<T: LagFloat, const FIRST_RUN_CHECKS: bool = true> {
    pub v: T,
    pub target_v: T,
    pub first_run: bool,
    lp: T,
    lpinv: T,
}

impl<T: LagFloat, const F: bool> Default for SurgeLag<T, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: LagFloat, const F: bool> SurgeLag<T, F> {
    pub fn new() -> Self {
        Self::with_rate(T::from_f64(0.004))
    }
    pub fn with_rate(lp: T) -> Self {
        SurgeLag {
            v: T::zero(),
            target_v: T::zero(),
            first_run: true,
            lp,
            lpinv: T::one() - lp,
        }
    }
    pub fn set_rate(&mut self, lp: T) {
        self.lp = lp;
        self.lpinv = T::one() - lp;
    }
    #[inline]
    pub fn set_target(&mut self, f: T) {
        self.target_v = f;
        if F && self.first_run {
            self.v = self.target_v;
            self.first_run = false;
        }
    }
    #[inline]
    pub fn new_value(&mut self, f: T) {
        self.set_target(f);
    }
    #[inline]
    pub fn snap_to(&mut self, f: T) {
        self.target_v = f;
        self.v = f;
        self.first_run = false;
    }
    #[inline]
    pub fn start_value(&mut self, f: T) {
        self.snap_to(f);
    }
    #[inline]
    pub fn instantize(&mut self) {
        let t = self.target_v;
        self.snap_to(t);
    }
    #[inline]
    pub fn process(&mut self) {
        self.v = self.v * self.lpinv + self.target_v * self.lp;
    }
    #[inline]
    pub fn get_target_value(&self) -> T {
        self.target_v
    }
}
