// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge `src/common/dsp/utilities/DSPUtils.h` (Copyright 2004-2018 Claes Johanson /
//! Vember Audio, 2018-2026 the Surge Synth Team, GPL-3.0-or-later).
use crate::bb::block_interpolators;
use crate::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use crate::util::*;

#[inline]
pub fn within_range(lo: i32, value: i32, hi: i32) -> bool {
    (value >= lo) && (value <= hi)
}

/// `lipol<T, first = true> = sst::basic_blocks::dsp::lipol<T, BLOCK_SIZE, first>`
pub type Lipol<T, const FIRST: bool = true> = block_interpolators::Lipol<T, BLOCK_SIZE, FIRST>;

#[inline]
fn std_clamp(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if hi < x {
        hi
    } else {
        x
    }
}

/// Use custom format (x^3) to represent gain internally, but save as decibel in XML-data
#[inline]
pub fn amp_to_linear(x: f32) -> f32 {
    let x = if 0.0 < x { x } else { 0.0 }; // std::max(0.f, x)
    x * x * x
}

#[inline]
pub fn linear_to_amp(x: f32) -> f32 {
    std_clamp(x, 0.0000000001, 1.0).powf(1.0 / 3.0)
}

#[inline]
pub fn amp_to_db(x: f32) -> f32 {
    std_clamp(18.0 * x.log2(), -192.0, 96.0)
}

#[inline]
pub fn db_to_amp(x: f32) -> f32 {
    std_clamp(2.0f32.powf(x / 18.0), 0.0, 2.0)
}

#[inline]
pub fn db_to_amp_unbound(x: f32) -> f32 {
    let p = 2.0f32.powf(x / 18.0);
    if p < 0.0 {
        0.0
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversions() {
        assert!(within_range(0, 3, 3) && !within_range(0, 4, 3));
        assert_eq!(amp_to_linear(-1.0), 0.0);
        assert!((amp_to_linear(linear_to_amp(0.3)) - 0.3).abs() < 1e-5);
        assert!((db_to_amp(amp_to_db(0.7)) - 0.7).abs() < 1e-4);
        assert!((db_to_amp(0.0) - 1.0).abs() < 1e-6);
        assert!(db_to_amp_unbound(36.0) > 3.9);
        let mut l = Lipol::<f32>::new();
        l.new_value(2.0);
        assert_eq!(l.v, 2.0);
    }
}
