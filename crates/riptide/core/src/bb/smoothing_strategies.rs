// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/SmoothingStrategies.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later).
use crate::bb::block_interpolators::Lipol;
use crate::bb::lag::SurgeLag;

/// A smoothing strategy: static functions over an associated smoothed-value type.
pub trait SmoothingStrategy {
    type SmoothValue: Default + Copy;
    fn set_target(v: &mut Self::SmoothValue, t: f32);
    fn set_value_instant(v: &mut Self::SmoothValue, t: f32);
    fn get_value(v: &Self::SmoothValue) -> f64;
    fn process(v: &mut Self::SmoothValue);
    fn reset_first_run(v: &mut Self::SmoothValue);
}

pub struct LagSmoothingStrategy;
impl SmoothingStrategy for LagSmoothingStrategy {
    type SmoothValue = SurgeLag<f64, true>;
    #[inline]
    fn set_target(v: &mut Self::SmoothValue, t: f32) {
        v.new_value(t as f64);
    }
    #[inline]
    fn set_value_instant(v: &mut Self::SmoothValue, t: f32) {
        v.new_value(t as f64);
        v.instantize();
    }
    #[inline]
    fn get_value(v: &Self::SmoothValue) -> f64 {
        v.v
    }
    #[inline]
    fn process(v: &mut Self::SmoothValue) {
        v.process();
    }
    #[inline]
    fn reset_first_run(v: &mut Self::SmoothValue) {
        v.first_run = true;
    }
}

pub struct BlockInterpSmoothingStrategy<const BLOCK_SIZE: usize>;
impl<const BLOCK_SIZE: usize> SmoothingStrategy for BlockInterpSmoothingStrategy<BLOCK_SIZE> {
    type SmoothValue = Lipol<f64, BLOCK_SIZE, true>;
    #[inline]
    fn set_target(v: &mut Self::SmoothValue, t: f32) {
        v.new_value(t as f64);
    }
    #[inline]
    fn set_value_instant(v: &mut Self::SmoothValue, t: f32) {
        v.new_value(t as f64);
        v.instantize();
    }
    #[inline]
    fn get_value(v: &Self::SmoothValue) -> f64 {
        v.v
    }
    #[inline]
    fn process(v: &mut Self::SmoothValue) {
        v.process();
    }
    #[inline]
    fn reset_first_run(v: &mut Self::SmoothValue) {
        v.first_run = true;
    }
}

pub struct NoSmoothingStrategy;
impl SmoothingStrategy for NoSmoothingStrategy {
    type SmoothValue = f64;
    #[inline]
    fn set_target(v: &mut f64, t: f32) {
        *v = t as f64;
    }
    #[inline]
    fn set_value_instant(v: &mut f64, t: f32) {
        *v = t as f64;
    }
    #[inline]
    fn get_value(v: &f64) -> f64 {
        *v
    }
    #[inline]
    fn process(_v: &mut f64) {}
    #[inline]
    fn reset_first_run(_v: &mut f64) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run<S: SmoothingStrategy>() -> f64 {
        let mut v = S::SmoothValue::default();
        S::set_value_instant(&mut v, 0.0);
        S::set_target(&mut v, 1.0);
        for _ in 0..4000 {
            S::process(&mut v);
        }
        S::get_value(&v)
    }
    #[test]
    fn strategies_converge() {
        assert!((run::<LagSmoothingStrategy>() - 1.0).abs() < 1e-6);
        // lipol overshoots past its target if processed longer than a block; one block exactly:
        let mut v = <BlockInterpSmoothingStrategy<16> as SmoothingStrategy>::SmoothValue::default();
        BlockInterpSmoothingStrategy::<16>::set_value_instant(&mut v, 0.0);
        BlockInterpSmoothingStrategy::<16>::set_target(&mut v, 1.0);
        for _ in 0..16 {
            BlockInterpSmoothingStrategy::<16>::process(&mut v);
        }
        assert!((BlockInterpSmoothingStrategy::<16>::get_value(&v) - 1.0).abs() < 1e-12);
        assert_eq!(run::<NoSmoothingStrategy>(), 1.0);
    }
}
