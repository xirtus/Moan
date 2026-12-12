// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `tables/ExpTimeProvider.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later).
use crate::bb::two_to_the_x_provider::TwoToTheXProvider;
#[allow(unused_imports)]
use crate::util::*;
use alloc::boxed::Box;
use core::marker::PhantomData;

/// Constants for an [`ExpTimeProvider`] (the `ExpTimeConstants` concept): A, B, C, D.
pub trait ExpTimeConstants {
    const A: f64;
    const B: f64;
    const C: f64;
    const D: f64;
}

pub const LUT_SIZE: usize = 1024;

/// ExpTimeProvider provides a lookup table for converting a 0..1 parameter into a time value
/// using the exponential mapping:
///
///   timeInSeconds = (exp(A + p * (B - A)) + C) / D
///
/// The LUT stores log2(1/timeInSeconds) so that combined with a TwoToTheXProvider it can
/// efficiently produce rate values for envelope/glide calculations.
#[derive(Clone, Debug)]
pub struct ExpTimeProvider<C: ExpTimeConstants> {
    pub lut: [f32; LUT_SIZE],
    pub is_init: bool,
    _c: PhantomData<C>,
}

impl<C: ExpTimeConstants> Default for ExpTimeProvider<C> {
    fn default() -> Self {
        Self {
            lut: [0.0; LUT_SIZE],
            is_init: false,
            _c: PhantomData,
        }
    }
}

impl<C: ExpTimeConstants> ExpTimeProvider<C> {
    pub const A: f64 = C::A;
    pub const B: f64 = C::B;
    pub const C: f64 = C::C;
    pub const D: f64 = C::D;
    pub const LUT_SIZE: usize = LUT_SIZE;

    /// Constructs and runs [`init`](Self::init).
    pub fn new() -> Self {
        let mut r = Self::default();
        r.init();
        r
    }
    pub fn new_boxed() -> Box<Self> {
        let mut r = Box::<Self>::default();
        r.init();
        r
    }

    pub fn init(&mut self) {
        if self.is_init {
            return;
        }
        for i in 0..LUT_SIZE {
            let x = 1.0 * i as f64 / (LUT_SIZE - 1) as f64;
            let t = Self::time_in_seconds_from_param(x);
            let inv_time = 1.0 / t;
            self.lut[i] = F64Ext::log2(inv_time) as f32;
        }
        self.is_init = true;
    }

    pub fn time_in_seconds_from_param(p: f64) -> f64 {
        (F64Ext::exp(C::A + p * (C::B - C::A)) + C::C) / C::D
    }

    /// Given a parameter value x in 0..1, return the rate (1/timeInSeconds) using the LUT and a
    /// TwoToTheXProvider for the final pow2.
    pub fn lookup_rate(&self, x: f32, two_to_x: &TwoToTheXProvider) -> f32 {
        let xd = x as f64;
        let cl = if xd < 0.0 {
            0.0
        } else if 0.9999999999 < xd {
            0.9999999999
        } else {
            xd
        };
        let xp = cl * (LUT_SIZE - 1) as f64;
        let xpi = xp as i32;
        let xpf = xp - xpi as f64;
        let i = xpi as usize;
        let interp = (1.0 - xpf) * self.lut[i] as f64 + xpf * self.lut[i + 1] as f64;
        two_to_x.two_to_the(interp as f32)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TwentyFiveSecondExpConstants;
impl ExpTimeConstants for TwentyFiveSecondExpConstants {
    const A: f64 = 0.6931471824646;
    const B: f64 = 10.1267113685608;
    const C: f64 = -2.0;
    const D: f64 = 1000.0;
}

pub type TwentyFiveSecondExpTable = ExpTimeProvider<TwentyFiveSecondExpConstants>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates() {
        let t = TwentyFiveSecondExpTable::new();
        let tx = TwoToTheXProvider::new();
        // p = 0 -> (e^ln2 - 2)/1000 = ~0 seconds; p = 1 -> ~25 s
        let t1 = TwentyFiveSecondExpTable::time_in_seconds_from_param(1.0);
        assert!((t1 - 25.0).abs() < 0.01, "{t1}");
        for &p in &[0.1f32, 0.3, 0.5, 0.8, 1.0] {
            let r = t.lookup_rate(p, &tx) as f64;
            let expect = 1.0 / TwentyFiveSecondExpTable::time_in_seconds_from_param(p as f64);
            assert!(((r - expect) / expect).abs() < 1e-2, "{p} {r} {expect}");
        }
        assert!(t.lut.iter().all(|v| v.is_finite()));
    }
}
