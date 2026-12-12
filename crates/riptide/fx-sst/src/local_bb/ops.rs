// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `mechanics/simd-ops.h`, `mechanics/block-ops.h`, `dsp/Clippers.h`
//! and `dsp/MidSide.h`, plus the SSE semantics helpers they rely on. Copyright 2019-2026 Paul
//! Walker and the Surge Synth Team (originally Surge, Vember Audio), GPL-3.0-or-later.
//! TODO(dedupe): move to core::bb.
use symp_riptide_core::consts::BLOCK_SIZE;

pub type F4 = [f32; 4];

/// `_mm_min_ps(a, b)`: returns `b` when either operand is NaN.
#[inline]
pub fn sse_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}
/// `_mm_max_ps(a, b)`: returns `b` when either operand is NaN.
#[inline]
pub fn sse_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// `sum_ps_to_ss`: `(x0 + x2) + (x1 + x3)`.
#[inline]
pub fn sum_ps_to_ss(x: F4) -> f32 {
    (x[0] + x[2]) + (x[1] + x[3])
}
/// `hsum_ps`: `(x0 + x1) + (x2 + x3)`.
#[inline]
pub fn hsum_ps(x: F4) -> f32 {
    (x[0] + x[1]) + (x[2] + x[3])
}

/// `_mm_cvtps_epi32` / `_mm_cvt_ss2si` with the default rounding mode: round half to even.
/// Out-of-range and NaN inputs give `i32::MIN` (the x86 "integer indefinite" value).
#[inline]
pub fn cvt_round(x: f32) -> i32 {
    if !(x > -2147483648.0 && x < 2147483648.0) {
        return i32::MIN;
    }
    let t = x as i32; // truncate toward zero
    let frac = x - t as f32;
    if frac > 0.5 || (frac == 0.5 && (t & 1) != 0) {
        t + 1
    } else if frac < -0.5 || (frac == -0.5 && (t & 1) != 0) {
        t - 1
    } else {
        t
    }
}

/// C++ `(int)x` truncation with x86 overflow behaviour (`cvttss2si` gives `i32::MIN`).
#[inline]
pub fn cvt_trunc(x: f32) -> i32 {
    if !(x > -2147483648.0 && x < 2147483648.0) {
        return i32::MIN;
    }
    x as i32
}
/// `(int)x` for a double.
#[inline]
pub fn cvt_trunc_f64(x: f64) -> i32 {
    if !(x > -2147483649.0 && x < 2147483648.0) {
        return i32::MIN;
    }
    x as i32
}

pub type Block = [f32; BLOCK_SIZE];

#[inline]
pub fn clear_block(x: &mut [f32]) {
    x.iter_mut().for_each(|v| *v = 0.0);
}
#[inline]
pub fn accumulate_from_to(src: &[f32], dst: &mut [f32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += *s;
    }
}
#[inline]
pub fn copy_from_to(src: &[f32], dst: &mut [f32]) {
    dst[..src.len()].copy_from_slice(src);
}
#[inline]
pub fn add_block(a: &[f32], b: &[f32], out: &mut [f32]) {
    for i in 0..out.len() {
        out[i] = a[i] + b[i];
    }
}
#[inline]
pub fn mul_block_scalar(src: &[f32], s: f32, dst: &mut [f32]) {
    for i in 0..dst.len() {
        dst[i] = src[i] * s;
    }
}
#[inline]
pub fn scale_by(s: f32, x: &mut [f32]) {
    x.iter_mut().for_each(|v| *v *= s);
}

/// `softclip_ps`: y = x - 4/27 x^3 on [-1.5, 1.5].
#[inline]
pub fn softclip(x: f32) -> f32 {
    let x = sse_max(sse_min(x, 1.5), -1.5);
    let xx = x * x;
    let t = x * (-4.0 / 27.0);
    let t = t * xx;
    t + x
}
/// `tanh7_ps`.
#[inline]
pub fn tanh7(v: f32) -> f32 {
    let x = sse_max(v, -1.139);
    let x = sse_min(x, 1.139);
    let a = -1.0f32 / 3.0;
    let b = 2.0f32 / 15.0;
    let c = -17.0f32 / 315.0;
    let xx = x * x;
    let mut y = 1.0 + a * xx;
    let mut x4 = xx * xx;
    y += b * x4;
    x4 *= xx;
    y += c * x4;
    y * x
}
pub fn softclip_block(x: &mut [f32]) {
    x.iter_mut().for_each(|v| *v = softclip(*v));
}
pub fn tanh7_block(x: &mut [f32]) {
    x.iter_mut().for_each(|v| *v = tanh7(*v));
}
/// `hardclip_block`: non-finite input lands on the limit (SSE min/max semantics).
pub fn hardclip_block(x: &mut [f32], limit: f32) {
    x.iter_mut()
        .for_each(|v| *v = sse_max(sse_min(*v, limit), -limit));
}

pub fn encode_ms(l: &[f32], r: &[f32], m: &mut [f32], s: &mut [f32]) {
    for i in 0..m.len() {
        m[i] = 0.5 * (l[i] + r[i]);
        s[i] = 0.5 * (l[i] - r[i]);
    }
}
pub fn decode_ms(m: &[f32], s: &[f32], l: &mut [f32], r: &mut [f32]) {
    for i in 0..m.len() {
        l[i] = m[i] + s[i];
        r[i] = m[i] - s[i];
    }
}

/// Surge `Effect::applyStereoWidth` / sst `EffectTemplateBase::applyWidth` (decibel-narrow
/// width): encode M/S, scale S by the interpolated width, decode.
pub fn apply_stereo_width<const F: bool>(
    l: &mut Block,
    r: &mut Block,
    width: &super::lipol::LipolSse<BLOCK_SIZE, F>,
) {
    let mut m = [0.0f32; BLOCK_SIZE];
    let mut s = [0.0f32; BLOCK_SIZE];
    encode_ms(l, r, &mut m, &mut s);
    width.multiply_block(&mut s);
    decode_ms(&m, &s, l, r);
}

/// Surge `limit_range` with C++ `std::clamp`-like comparisons (NaN passes through).
#[inline]
pub fn clampf(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if hi < x {
        hi
    } else {
        x
    }
}
#[inline]
pub fn clampd(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if hi < x {
        hi
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_half_even() {
        assert_eq!(cvt_round(0.5), 0);
        assert_eq!(cvt_round(1.5), 2);
        assert_eq!(cvt_round(2.5), 2);
        assert_eq!(cvt_round(-0.5), 0);
        assert_eq!(cvt_round(-1.5), -2);
        assert_eq!(cvt_round(-2.4), -2);
        assert_eq!(cvt_round(2.6), 3);
        assert_eq!(cvt_round(f32::NAN), i32::MIN);
    }
}

/// Software `FRECPE` (Armv8 `FPRecipEstimate`, single precision, round-to-nearest, no FZ).
pub fn frecpe(x: f32) -> f32 {
    let bits = x.to_bits();
    let sign = bits & 0x8000_0000;
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return f32::from_bits(sign | 0x7f80_0000);
    }
    if x.is_infinite() {
        return f32::from_bits(sign);
    }
    if x.abs() < f32::from_bits(0x0020_0000) {
        // below 2^-128: the estimate overflows (round to nearest gives infinity)
        return f32::from_bits(sign | 0x7f80_0000);
    }
    let mut exp = ((bits >> 23) & 0xff) as i32;
    let mut frac = bits & 0x007f_ffff;
    if exp == 0 {
        if frac & (1 << 22) == 0 {
            exp = -1;
            frac = (frac << 2) & 0x007f_ffff;
        } else {
            frac = (frac << 1) & 0x007f_ffff;
        }
    }
    let scaled = 256 + (frac >> 15);
    let mut result_exp = 253 - exp;
    let a = scaled * 2 + 1;
    let b = (1u32 << 19) / a;
    let est = (b + 1) >> 1;
    let mut rfrac = (est & 0xff) << 15;
    if result_exp == 0 {
        rfrac = (1 << 22) | (rfrac >> 1);
    } else if result_exp == -1 {
        rfrac = (1 << 21) | (rfrac >> 2);
        result_exp = 0;
    }
    f32::from_bits(sign | ((result_exp as u32 & 0xff) << 23) | rfrac)
}

/// `FRECPS`: `2 - a*b` with a single rounding (fused).
#[inline]
pub fn frecps(a: f32, b: f32) -> f32 {
    // a*b is exact in f64 (48 significant bits) and so is 2 - a*b near 1; one rounding to f32.
    (2.0 - a as f64 * b as f64) as f32
}

/// `_mm_rcp_ps` as simde implements it on Arm NEON with its default
/// `SIMDE_ACCURACY_PREFERENCE` of 1: `FRECPE` refined by one Newton step. That is what Surge does
/// on Apple silicon and Linux/Windows Arm builds; x86 builds use the native SSE `rcpps`, whose
/// 12-bit estimate is implementation-specific, so upstream output differs slightly per CPU.
#[inline]
pub fn rcp_ps(x: f32) -> f32 {
    let r = frecpe(x);
    r * frecps(r, x)
}
