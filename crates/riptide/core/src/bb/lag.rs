// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/Lag.h` (Copyright 2019-2026 Paul Walker and the Surge Synth
//! Team, GPL-3.0-or-later): `OnePoleLag`, `SurgeLag`, `LinearLag`, `UIComponentLagHandler`.
pub use crate::bb::block_interpolators::BbFloat;
#[allow(unused_imports)]
use crate::util::*;

/// SurgeLag is a one simple pole LPF smoother.
///
/// `T` is the underlying data type; `FIRST_RUN_CHECKS` checks for initialization, otherwise the
/// client sets up with an instant value at the outset.
#[derive(Clone, Copy, Debug)]
pub struct OnePoleLag<T: BbFloat, const FIRST_RUN_CHECKS: bool> {
    pub v: T,
    pub target_v: T,
    pub first_run: bool,
    lp: T,
    lpinv: T,
}

impl<T: BbFloat, const FIRST_RUN_CHECKS: bool> Default for OnePoleLag<T, FIRST_RUN_CHECKS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: BbFloat, const FIRST_RUN_CHECKS: bool> OnePoleLag<T, FIRST_RUN_CHECKS> {
    pub fn new() -> Self {
        Self::with_rate(T::from_f64(0.004))
    }
    pub fn with_rate(rate: T) -> Self {
        let mut r = Self {
            v: T::ZERO,
            target_v: T::ZERO,
            first_run: true,
            lp: T::ZERO,
            lpinv: T::ZERO,
        };
        r.set_rate(rate);
        r
    }
    pub fn set_rate(&mut self, lp: T) {
        self.lp = lp;
        self.lpinv = T::ONE - lp;
    }
    pub fn set_rate_in_milliseconds(
        &mut self,
        mili_seconds: f64,
        sample_rate: f64,
        block_size_inv: f64,
    ) {
        // note `0.001f` is a float literal upstream
        let r = 1.0
            - F64Ext::exp(
                -2.0 * core::f64::consts::PI
                    / (mili_seconds * (0.001f32 as f64) * sample_rate * block_size_inv),
            );
        self.set_rate(T::from_f64(r));
    }
    #[inline]
    pub fn set_target(&mut self, f: T) {
        self.target_v = f;
        if FIRST_RUN_CHECKS && self.first_run {
            self.v = self.target_v;
            self.first_run = false;
        }
    }
    #[inline]
    pub fn snap_to(&mut self, f: T) {
        self.target_v = f;
        self.v = f;
        self.first_run = false;
    }
    #[inline]
    pub fn snap_to_target(&mut self) {
        let t = self.target_v;
        self.snap_to(t);
    }
    #[inline]
    pub fn get_target_value(&self) -> T {
        self.target_v
    }
    #[inline]
    pub fn get_value(&self) -> T {
        self.v
    }
    #[inline]
    pub fn process(&mut self) {
        self.v = self.v * self.lpinv + self.target_v * self.lp;
    }
    pub fn lp(&self) -> T {
        self.lp
    }
}

/// `SurgeLag<T, first_run_checks = true>`: OnePoleLag with the legacy Surge method names.
#[derive(Clone, Copy, Debug, Default)]
pub struct SurgeLag<T: BbFloat, const FIRST_RUN_CHECKS: bool = true>(
    pub OnePoleLag<T, FIRST_RUN_CHECKS>,
);

impl<T: BbFloat, const FIRST_RUN_CHECKS: bool> core::ops::Deref for SurgeLag<T, FIRST_RUN_CHECKS> {
    type Target = OnePoleLag<T, FIRST_RUN_CHECKS>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T: BbFloat, const FIRST_RUN_CHECKS: bool> core::ops::DerefMut
    for SurgeLag<T, FIRST_RUN_CHECKS>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<T: BbFloat, const FIRST_RUN_CHECKS: bool> SurgeLag<T, FIRST_RUN_CHECKS> {
    pub fn new() -> Self {
        Self(OnePoleLag::new())
    }
    pub fn with_rate(lp: T) -> Self {
        Self(OnePoleLag::with_rate(lp))
    }
    /// Legacy names
    #[inline]
    pub fn new_value(&mut self, f: T) {
        self.0.set_target(f);
    }
    #[inline]
    pub fn start_value(&mut self, f: T) {
        self.0.snap_to(f);
    }
    #[inline]
    pub fn instantize(&mut self) {
        self.0.snap_to_target();
    }
}

/// `LinearLag<T, first_run>`: reaches the target linearly in a fixed number of process calls.
#[derive(Clone, Copy, Debug)]
pub struct LinearLag<T: BbFloat, const FIRST_RUN: bool> {
    pub v: T,
    pub target_v: T,
    d_target: T,
    process_calls_inv: T,
    process_calls: i32,
    remaining: i32,
    active: bool,
    first_time: bool,
}

impl<T: BbFloat, const FIRST_RUN: bool> Default for LinearLag<T, FIRST_RUN> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: BbFloat, const FIRST_RUN: bool> LinearLag<T, FIRST_RUN> {
    pub fn new() -> Self {
        Self {
            v: T::ZERO,
            target_v: T::ZERO,
            d_target: T::ZERO,
            process_calls_inv: T::ONE,
            process_calls: 1,
            remaining: 0,
            active: false,
            first_time: true,
        }
    }
    pub fn set_rate_in_milliseconds(
        &mut self,
        mili_seconds: f64,
        sample_rate: f64,
        block_size_inv: f64,
    ) {
        self.process_calls =
            1.max(F64Ext::round(0.001 * mili_seconds * sample_rate * block_size_inv) as i32);
        self.process_calls_inv = T::from_f64(1.0 / self.process_calls as f64);
    }
    #[inline]
    pub fn set_target(&mut self, f: T) {
        if self.target_v != f {
            self.target_v = f;
            self.d_target = (self.target_v - self.v) * self.process_calls_inv;
            self.remaining = self.process_calls;
            self.active = true;
        }
        if FIRST_RUN && self.first_time {
            self.snap_to_target();
            self.first_time = false;
        }
    }
    #[inline]
    pub fn snap_to(&mut self, f: T) {
        self.target_v = f;
        self.v = f;
        self.d_target = T::ZERO;
        self.remaining = 0;
        self.active = false;
        self.first_time = false;
    }
    #[inline]
    pub fn snap_to_target(&mut self) {
        let t = self.target_v;
        self.snap_to(t);
    }
    #[inline]
    pub fn get_target_value(&self) -> T {
        self.target_v
    }
    #[inline]
    pub fn get_value(&self) -> T {
        self.v
    }
    #[inline]
    pub fn process(&mut self) {
        if self.active {
            self.remaining -= 1;
            if self.remaining <= 0 {
                self.v = self.target_v;
                self.active = false;
                self.d_target = T::ZERO;
            } else {
                // measure back from target so float error doesn't accumulate
                self.v = self.target_v - self.d_target * T::from_f64(self.remaining as f64);
            }
        }
    }
    pub fn is_active(&self) -> bool {
        self.active
    }
}

/// Destination for a [`UIComponentLagHandlerBase`] ("DestinationHandler" upstream: implements
/// `updateDestination(float)` in whatever way it wants).
pub trait LagDestination {
    fn update_destination(&mut self, val: f32);
}

/// Base for lag handler assignment styles (the CRTP base upstream). The destination is passed
/// into [`process`](Self::process) / [`instantly_snap`](Self::instantly_snap) instead of being
/// reached by a static cast.
#[derive(Clone, Copy, Debug)]
pub struct UIComponentLagHandlerBase {
    pub target_value: f32,
    pub value: f32,
    pub d_target: f32,
    pub d_target_scale: f32,
    pub blocks: i32,
    pub remaining: i32,
    pub active: bool,
}

impl Default for UIComponentLagHandlerBase {
    fn default() -> Self {
        Self {
            target_value: 0.0,
            value: 0.0,
            d_target: 0.0,
            d_target_scale: 0.05,
            blocks: 20,
            remaining: 0,
            active: false,
        }
    }
}

impl UIComponentLagHandlerBase {
    pub fn set_rate(&mut self, rate_in_hz: f32, block_size: u16, sample_rate: f32) {
        self.blocks = 1.max(FloatExt::round(sample_rate / rate_in_hz / block_size as f32) as i32);
        self.d_target_scale = 1.0 / self.blocks as f32;
    }
    pub fn set_target(&mut self, t: f32) {
        self.target_value = t;
        self.d_target = (self.target_value - self.value) * self.d_target_scale;
        self.remaining = self.blocks;
        self.active = true;
    }
    pub fn process<D: LagDestination + ?Sized>(&mut self, dest: &mut D) {
        if !self.active {
            return;
        }
        self.remaining -= 1;
        if self.remaining <= 0 {
            self.value = self.target_value;
            self.active = false;
        } else {
            // measure back from target so float error doesn't accumulate
            self.value = self.target_value - self.d_target * self.remaining as f32;
        }
        dest.update_destination(self.value);
    }
    pub fn instantly_snap<D: LagDestination + ?Sized>(&mut self, dest: &mut D) {
        if !self.active {
            return;
        }
        dest.update_destination(self.target_value);
        self.active = false;
    }
}

/// Linearly lag a float value onto a destination. Takes a pointer to the destination and the
/// target. Handles restatements properly etc. Intended use case is for a per-block processor
/// while bound to a UI element. If target is reached, does nothing other than a single branch.
///
/// Like upstream this holds a raw pointer to the destination; the caller guarantees it stays
/// valid while bound (hence the `unsafe` methods).
#[derive(Debug)]
pub struct UIComponentLagHandler {
    pub base: UIComponentLagHandlerBase,
    pub destination: *mut f32,
}

impl Default for UIComponentLagHandler {
    fn default() -> Self {
        Self {
            base: UIComponentLagHandlerBase::default(),
            destination: core::ptr::null_mut(),
        }
    }
}

struct PtrDest(*mut f32);
impl LagDestination for PtrDest {
    fn update_destination(&mut self, val: f32) {
        if !self.0.is_null() {
            // SAFETY: guaranteed by the caller of the unsafe methods below.
            unsafe { *self.0 = val };
        }
    }
}

impl UIComponentLagHandler {
    pub fn set_rate(&mut self, rate_in_hz: f32, block_size: u16, sample_rate: f32) {
        self.base.set_rate(rate_in_hz, block_size, sample_rate);
    }
    /// # Safety
    /// `d` must be valid for reads and writes for as long as it is bound.
    pub unsafe fn set_new_destination(&mut self, d: *mut f32, to_target: f32) {
        if self.base.active && d == self.destination {
            // restating an active target
            self.base.set_target(to_target);
        } else {
            if self.base.active {
                // We are still lagging the prior. Rare case. Just speed it up.
                *self.destination = self.base.target_value;
            }
            self.base.value = *d;
            self.destination = d;
            self.base.set_target(to_target);
        }
    }
    /// # Safety
    /// The bound destination must still be valid.
    pub unsafe fn process(&mut self) {
        let mut p = PtrDest(self.destination);
        self.base.process(&mut p);
    }
    /// # Safety
    /// The bound destination must still be valid.
    pub unsafe fn instantly_snap(&mut self) {
        let mut p = PtrDest(self.destination);
        self.base.instantly_snap(&mut p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pole_converges() {
        let mut l = SurgeLag::<f32>::new();
        l.new_value(1.0);
        assert_eq!(l.v, 1.0);
        l.new_value(0.0);
        for _ in 0..5000 {
            l.process();
        }
        assert!(l.v.abs() < 1e-6 && !l.v.is_nan());
        let mut d = OnePoleLag::<f64, false>::new();
        d.set_rate_in_milliseconds(10.0, 48000.0, 1.0 / 32.0);
        d.set_target(1.0);
        for _ in 0..1000 {
            d.process();
        }
        assert!((d.v - 1.0).abs() < 1e-6);
    }

    #[test]
    fn linear_lag_reaches() {
        let mut l = LinearLag::<f32, false>::new();
        l.set_rate_in_milliseconds(10.0, 48000.0, 1.0 / 32.0);
        l.set_target(1.0);
        let mut n = 0;
        while l.is_active() {
            l.process();
            n += 1;
        }
        assert_eq!(n, 15);
        assert_eq!(l.v, 1.0);
    }

    #[test]
    fn ui_lag() {
        let mut dest = 0.0f32;
        let mut h = UIComponentLagHandler::default();
        h.set_rate(100.0, 32, 48000.0);
        unsafe {
            h.set_new_destination(&mut dest, 1.0);
            for _ in 0..100 {
                h.process();
            }
        }
        assert_eq!(dest, 1.0);
    }
}
