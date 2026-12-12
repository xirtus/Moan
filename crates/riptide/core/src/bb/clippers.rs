// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/Clippers.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later).
use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;

/// `_mm_min_ps(a, b)`: returns `b` when either operand is unordered.
#[inline]
fn mm_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}
/// `_mm_max_ps(a, b)`: returns `b` when either operand is unordered.
#[inline]
fn mm_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// y = x - (4/27)*x^3,  x in [-1.5 .. 1.5], +/-1 otherwise
#[inline]
pub fn softclip(input: f32) -> f32 {
    let a = -4.0f32 / 27.0f32;
    let x = mm_max(mm_min(input, 1.5), -1.5);
    let xx = x * x;
    let mut t = x * a;
    t *= xx;
    t + x
}
#[inline]
pub fn softclip_ps(input: F32x4) -> F32x4 {
    input.map(softclip)
}

/// y = x - (4/27/8^3)*x^3,  x in [-12 .. 12], +/-12 otherwise
#[inline]
pub fn softclip8(input: f32) -> f32 {
    // This constant is - 4/27 / 8^3 so it "scales" the coefficient but if you look at the plot
    // I don't think that's quite right - it doesn't have the right smoothness. But this is only
    // used in one spot - in LPMOOGquad - so we will just leave it for now
    let a = -0.00028935185185f32;
    let x = mm_max(mm_min(input, 12.0), -12.0);
    let xx = x * x;
    let mut t = x * a;
    t *= xx;
    t + x
}
#[inline]
pub fn softclip8_ps(input: F32x4) -> F32x4 {
    input.map(softclip8)
}

#[inline]
pub fn tanh7(v: f32) -> f32 {
    let mut x = mm_max(v, -1.139);
    x = mm_min(x, 1.139);
    let a = -1.0f32 / 3.0f32;
    let b = 2.0f32 / 15.0f32;
    let c = -17.0f32 / 315.0f32;
    let xx = x * x;
    let mut y = 1.0 + a * xx;
    let mut x4 = xx * xx;
    y += b * x4;
    x4 *= xx;
    y += c * x4;
    y * x
}
#[inline]
pub fn tanh7_ps(v: F32x4) -> F32x4 {
    v.map(tanh7)
}

pub fn softclip_block<const BLOCK_SIZE: usize>(x: &mut [f32]) {
    for s in x[..BLOCK_SIZE].iter_mut() {
        *s = softclip(*s);
    }
}

pub fn tanh7_block<const BLOCK_SIZE: usize>(x: &mut [f32]) {
    for s in x[..BLOCK_SIZE].iter_mut() {
        *s = tanh7(*s);
    }
}

/// Clips to +/- limit. Since min_ps and max_ps return their second operand when either is
/// unordered, a non-finite input lands on the limit rather than passing through.
pub fn hardclip_block<const BLOCK_SIZE: usize>(x: &mut [f32], limit: f32) {
    debug_assert!(BLOCK_SIZE & (BLOCK_SIZE - 1) == 0 && BLOCK_SIZE >= 4);
    for s in x[..BLOCK_SIZE].iter_mut() {
        *s = mm_max(mm_min(*s, limit), -limit);
    }
}

pub fn hardclip_block8<const BLOCK_SIZE: usize>(x: &mut [f32]) {
    hardclip_block::<BLOCK_SIZE>(x, 8.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clippers_bounded() {
        assert!((softclip(1.5) - 1.0).abs() < 1e-6);
        assert!((softclip(100.0) - 1.0).abs() < 1e-6);
        assert!((softclip8(12.0) - 12.0 * (1.0 - 4.0 / 27.0 * 144.0 / 512.0)).abs() < 1e-3);
        assert!((tanh7(0.5) - 0.5f32.tanh()).abs() < 1e-3);
        assert!(tanh7(10.0) < 1.0);
        let mut b = [f32::NAN, 3.0, -3.0, 0.5];
        hardclip_block::<4>(&mut b, 1.0);
        // min_ps(NaN, limit) -> limit, so NaN lands on +limit
        assert_eq!(b, [1.0, 1.0, -1.0, 0.5]);
    }
}
