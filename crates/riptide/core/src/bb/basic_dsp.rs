// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge `src/common/dsp/vembertech/basic_dsp.h` and the scalar-meaningful parts of
//! `vembertech/portable_intrinsics.h` (Copyright 2004-2018 Claes Johanson / Vember Audio,
//! 2018-2026 the Surge Synth Team, GPL-3.0-or-later).
use crate::bb::fast_math::F32x4;
#[allow(unused_imports)]
use crate::util::*;

/// `std::clamp(x, low, high)`.
#[inline]
pub fn limit_range<T: PartialOrd + Copy>(x: T, low: T, high: T) -> T {
    debug_assert!(low <= high);
    if x < low {
        low
    } else if high < x {
        high
    } else {
        x
    }
}

pub trait ZeroOne: PartialOrd + Copy {
    const ZERO: Self;
    const ONE: Self;
    const MINUS_ONE: Self;
}
impl ZeroOne for f32 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
    const MINUS_ONE: Self = -1.0;
}
impl ZeroOne for f64 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
    const MINUS_ONE: Self = -1.0;
}
impl ZeroOne for i32 {
    const ZERO: Self = 0;
    const ONE: Self = 1;
    const MINUS_ONE: Self = -1;
}

#[inline]
pub fn limit01<T: ZeroOne>(x: T) -> T {
    limit_range(x, T::ZERO, T::ONE)
}
#[inline]
pub fn clamp01<T: ZeroOne>(x: T) -> T {
    limit_range(x, T::ZERO, T::ONE)
}
#[inline]
pub fn limitpm1<T: ZeroOne>(x: T) -> T {
    limit_range(x, T::MINUS_ONE, T::ONE)
}
#[inline]
pub fn clamp1bp<T: ZeroOne>(x: T) -> T {
    limit_range(x, T::MINUS_ONE, T::ONE)
}

pub fn float2i15_block(f: &[f32], s: &mut [i16], n: usize) {
    for i in 0..n {
        s[i] = limit_range((f[i] * 16384.0) as i32, -16384, 16383) as i16;
    }
}

pub fn i152float_block(s: &[i16], f: &mut [f32], n: usize) {
    let scale = 1.0f32 / 16384.0;
    for i in 0..n {
        f[i] = s[i] as f32 * scale;
    }
}

pub fn i162float_block(s: &[i16], f: &mut [f32], n: usize) {
    let scale = 1.0f32 / (16384.0 * 2.0);
    for i in 0..n {
        f[i] = s[i] as f32 * scale;
    }
}

pub fn i16toi15_block(s: &[i16], o: &mut [i16], n: usize) {
    for i in 0..n {
        o[i] = s[i] >> 1;
    }
}

// These pan laws are bad so don't port them (upstream comment; kept for patch compatibility).

/// valid range -2 .. 2 (> +- 1 is inverted phase)
#[inline]
pub fn megapan_l(mut pos: f32) -> f32 {
    if pos > 2.0 {
        pos = 2.0;
    }
    if pos < -2.0 {
        pos = -2.0;
    }
    1.0 - 0.75 * pos - 0.25 * pos * pos
}

#[inline]
pub fn megapan_r(mut pos: f32) -> f32 {
    if pos > 2.0 {
        pos = 2.0;
    }
    if pos < -2.0 {
        pos = -2.0;
    }
    1.0 + 0.75 * pos - 0.25 * pos * pos
}

// ---- portable_intrinsics.h (vFloat = F32x4) ----

pub type VFloat = F32x4;
pub const V_ZERO: VFloat = [0.0; 4];

#[inline]
fn zip(a: VFloat, b: VFloat, f: impl Fn(f32, f32) -> f32) -> VFloat {
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])]
}
#[inline]
pub fn v_add(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| x + y)
}
#[inline]
pub fn v_sub(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| x - y)
}
#[inline]
pub fn v_mul(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| x * y)
}
/// a * b + c
#[inline]
pub fn v_madd(a: VFloat, b: VFloat, c: VFloat) -> VFloat {
    v_add(v_mul(a, b), c)
}
/// c - a * b
#[inline]
pub fn v_nmsub(a: VFloat, b: VFloat, c: VFloat) -> VFloat {
    v_sub(c, v_mul(a, b))
}
#[inline]
pub fn v_neg(a: VFloat) -> VFloat {
    v_sub(V_ZERO, a)
}
/// Bitwise and of the lanes' bit patterns (`_mm_and_ps`).
#[inline]
pub fn v_and(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| f32::from_bits(x.to_bits() & y.to_bits()))
}
/// Bitwise or of the lanes' bit patterns (`_mm_or_ps`).
#[inline]
pub fn v_or(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| f32::from_bits(x.to_bits() | y.to_bits()))
}
/// `_mm_cmpge_ps`: all-ones lane mask where a >= b.
#[inline]
pub fn v_cmp_ge(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| {
        f32::from_bits(if x >= y { 0xffff_ffff } else { 0 })
    })
}
/// `_mm_max_ps`: second operand when unordered.
#[inline]
pub fn v_max(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| if x > y { x } else { y })
}
/// `_mm_min_ps`: second operand when unordered.
#[inline]
pub fn v_min(a: VFloat, b: VFloat) -> VFloat {
    zip(a, b, |x, y| if x < y { x } else { y })
}
#[inline]
pub fn v_load1(f: f32) -> VFloat {
    [f; 4]
}
/// Upstream is `rcp_ps(rsqrt_ps(v))`, a ~12-bit hardware approximation; the scalar port uses
/// the exact square root (the approximation error is not reproducible portably).
#[inline]
pub fn v_sqrt_fast(v: VFloat) -> VFloat {
    v.map(|x| x.sqrt())
}
/// Horizontal sum in the SSE order: (x0 + x2) + (x1 + x3).
#[inline]
pub fn v_sum(x: VFloat) -> f32 {
    let a0 = x[0] + x[2];
    let a1 = x[1] + x[3];
    a0 + a1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basics() {
        assert_eq!(limit01(1.5f32), 1.0);
        assert_eq!(limitpm1(-3i32), -1);
        assert_eq!(megapan_l(0.0), 1.0);
        assert_eq!(megapan_r(1.0), 1.5);
        let f = [0.5f32, -2.0, 1.0];
        let mut s = [0i16; 3];
        float2i15_block(&f, &mut s, 3);
        assert_eq!(s, [8192, -16384, 16383]);
        let mut g = [0.0f32; 3];
        i152float_block(&s, &mut g, 3);
        assert_eq!(g[0], 0.5);
        assert_eq!(v_sum([1.0, 2.0, 3.0, 4.0]), 10.0);
        assert_eq!(v_nmsub([2.0; 4], [3.0; 4], [10.0; 4]), [4.0; 4]);
        let m = v_cmp_ge([1.0, 0.0, 2.0, -1.0], [0.0; 4]);
        assert_eq!(v_and(m, [5.0; 4]), [5.0, 5.0, 5.0, 0.0]);
    }
}
