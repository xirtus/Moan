// SPDX-License-Identifier: GPL-3.0-or-later
//! Scalar Rust versions of the SSE math functions VCV Rack uses for `float_4`
//! (`include/simd/sse_mathfun.h`: modified from Julien Pommier's ssemath, zlib licence,
//! (C) 2007 Julien Pommier, after the Cephes library). Ported modules that call
//! `simd::exp/log/pow/sin/cos` on SIMD lanes use these so they match the originals bit for bit.
//! Every step is a separate f32 operation in the same order as the SSE code (no fused ops).

const MIN_NORM: f32 = f32::from_bits(0x0080_0000);

#[inline]
fn max_ps(a: f32, b: f32) -> f32 {
    // _mm_max_ps: a > b ? a : b (NaN -> b)
    if a > b { a } else { b }
}
#[inline]
fn min_ps(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
#[inline]
fn cvtt(x: f32) -> i32 {
    // _mm_cvttps_epi32: out of range / NaN -> 0x80000000
    if x.is_nan() || x >= 2147483648.0 || x < -2147483648.0 { i32::MIN } else { x as i32 }
}

/// `sse_mathfun_log_ps`
pub fn log(x: f32) -> f32 {
    let invalid = !(x > 0.0); // _mm_cmple_ps(x, 0): false for NaN
    let invalid = invalid && !x.is_nan();
    let mut x = max_ps(x, MIN_NORM);
    let emm0 = ((x.to_bits() >> 23) as i32).wrapping_sub(0x7f);
    x = f32::from_bits((x.to_bits() & !0x7f80_0000) | 0.5f32.to_bits());
    let mut e = emm0 as f32;
    e += 1.0;
    let mask = x < 0.707106781186547524_f32;
    let tmp = if mask { x } else { 0.0 };
    x -= 1.0;
    if mask {
        e -= 1.0;
    }
    x += tmp;
    let z = x * x;
    let mut y = 7.0376836292E-2_f32;
    for c in [
        -1.1514610310E-1_f32,
        1.1676998740E-1,
        -1.2420140846E-1,
        1.4249322787E-1,
        -1.6668057665E-1,
        2.0000714765E-1,
        -2.4999993993E-1,
        3.3333331174E-1,
    ] {
        y *= x;
        y += c;
    }
    y *= x;
    y *= z;
    y += e * -2.12194440e-4_f32;
    y -= z * 0.5;
    let tmp = e * 0.693359375_f32;
    x += y;
    x += tmp;
    if invalid { f32::from_bits(x.to_bits() | 0xffff_ffff) } else { x }
}

/// `sse_mathfun_exp_ps`
pub fn exp(x: f32) -> f32 {
    let mut x = min_ps(x, 88.3762626647949_f32);
    x = max_ps(x, -88.3762626647949_f32);
    let mut fx = x * 1.44269504088896341_f32;
    fx += 0.5;
    let tmp = cvtt(fx) as f32;
    fx = if tmp > fx { tmp - 1.0 } else { tmp - 0.0 };
    let tmp = fx * 0.693359375_f32;
    let z = fx * -2.12194440e-4_f32;
    x -= tmp;
    x -= z;
    let z = x * x;
    let mut y = 1.9875691500E-4_f32;
    for c in [1.3981999507E-3_f32, 8.3334519073E-3, 4.1665795894E-2, 1.6666665459E-1, 5.0000001201E-1] {
        y *= x;
        y += c;
    }
    y *= z;
    y += x;
    y += 1.0;
    let n = cvtt(fx).wrapping_add(0x7f) << 23;
    y * f32::from_bits(n as u32)
}

/// Rack `simd::pow(float_4 a, float_4 b)` = exp(b * log(a)).
#[inline]
pub fn pow(a: f32, b: f32) -> f32 {
    exp(b * log(a))
}

/// Rack `simd::pow(float a, float_4 b)` = exp(b * std::log(a)).
#[inline]
pub fn pow_scalar_base(a: f32, b: f32) -> f32 {
    exp(b * libm::log(a as f64) as f32)
}

const DP1: f32 = -0.785_156_25;
const DP2: f32 = -2.4187564849853515625e-4;
const DP3: f32 = -3.77489497744594108e-8;
const FOPI: f32 = 1.27323954473516;

#[inline]
fn sincos_core(x: f32, j: i32) -> (f32, f32) {
    // returns (poly1 = cos-like, poly2 = sin-like) after range reduction
    let y = j as f32;
    let mut x = x;
    let a = y * DP1;
    let b = y * DP2;
    let c = y * DP3;
    x += a;
    x += b;
    x += c;
    let z = x * x;
    let mut y1 = 2.443315711809948E-005_f32;
    y1 *= z;
    y1 += -1.388731625493765E-003;
    y1 *= z;
    y1 += 4.166664568298827E-002;
    y1 *= z;
    y1 *= z;
    y1 -= z * 0.5;
    y1 += 1.0;
    let mut y2 = -1.9515295891E-4_f32;
    y2 *= z;
    y2 += 8.3321608736E-3;
    y2 *= z;
    y2 += -1.6666654611E-1;
    y2 *= z;
    y2 *= x;
    y2 += x;
    (y1, y2)
}

/// `sse_mathfun_sin_ps`
pub fn sin(x: f32) -> f32 {
    let sign = x.to_bits() & 0x8000_0000;
    let x = f32::from_bits(x.to_bits() & 0x7fff_ffff);
    let j = (cvtt(x * FOPI).wrapping_add(1)) & !1;
    let swap = ((j & 4) as u32) << 29;
    let use2 = (j & 2) == 0;
    let (y1, y2) = sincos_core(x, j);
    let r = if use2 { y2 + 0.0 } else { y1 + 0.0 };
    // the SSE code adds the masked halves: (andnot y1) + (and y2) = selected + 0
    f32::from_bits(r.to_bits() ^ sign ^ swap)
}

/// `sse_mathfun_cos_ps`
pub fn cos(x: f32) -> f32 {
    let x = f32::from_bits(x.to_bits() & 0x7fff_ffff);
    let j = (cvtt(x * FOPI).wrapping_add(1)) & !1;
    let j2 = j.wrapping_sub(2);
    let sign = ((!j2 & 4) as u32) << 29;
    let use2 = (j2 & 2) == 0;
    let (y1, y2) = sincos_core(x, j);
    let r = if use2 { y2 + 0.0 } else { y1 + 0.0 };
    f32::from_bits(r.to_bits() ^ sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_to_libm() {
        for i in 1..2000 {
            let x = i as f32 * 0.0137 - 5.0;
            assert!((exp(x) - libm::expf(x)).abs() <= 2e-6 * libm::expf(x));
            assert!((sin(x) - libm::sinf(x)).abs() < 2e-6);
            assert!((cos(x) - libm::cosf(x)).abs() < 2e-6);
            let p = i as f32 * 0.05;
            assert!((log(p) - libm::logf(p)).abs() < 2e-6 * (1.0 + libm::logf(p).abs()));
        }
        assert!(log(-1.0).is_nan());
    }
}
