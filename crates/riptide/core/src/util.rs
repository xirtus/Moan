// SPDX-License-Identifier: GPL-3.0-or-later
//! Small shared helpers. `use crate::util::*;` brings the no_std float extension traits in.
#[allow(unused_imports)]
pub use symp_dsp::no_std_math::{F64Ext, FloatExt};

/// Compile-time log2 (used by generated tables). Accurate to f64 for positive finite x.
pub const fn const_log2(x: f64) -> f64 {
    // range-reduce to [1,2) then series for ln
    let mut e = 0i32;
    let mut m = x;
    while m >= 2.0 { m /= 2.0; e += 1; }
    while m < 1.0 { m *= 2.0; e -= 1; }
    // ln(m) via atanh series: ln(m) = 2 * atanh((m-1)/(m+1))
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = 0.0;
    let mut k = 1;
    while k < 60 { sum += term / k as f64; term *= y2; k += 2; }
    e as f64 + 2.0 * sum / core::f64::consts::LN_2
}

#[inline] pub fn limit_range(x: f32, lo: f32, hi: f32) -> f32 { if x < lo { lo } else if x > hi { hi } else { x } }
#[inline] pub fn limit_range_i(x: i32, lo: i32, hi: i32) -> i32 { x.clamp(lo, hi) }
#[inline] pub fn limit01(x: f32) -> f32 { limit_range(x, 0.0, 1.0) }
#[inline] pub fn limitpm1(x: f32) -> f32 { limit_range(x, -1.0, 1.0) }
/// Surge `amp_to_linear`: x*x*x (amplitude params are cube-law).
#[inline] pub fn amp_to_linear(x: f32) -> f32 { let x = x.max(0.0); x * x * x }
#[inline] pub fn linear_to_amp(x: f32) -> f32 { limit_range(x, 0.0000000001, 1.0).powf(1.0 / 3.0) }
#[inline] pub fn amp_to_db(x: f32) -> f32 { limit_range(18.0 * x.log2(), -192.0, 96.0) }
#[inline] pub fn db_to_amp(x: f32) -> f32 { limit_range((x / 18.0).exp2(), 0.0, 2.0) }
#[inline] pub fn db_to_linear(x: f32) -> f32 { libm_pow10(0.05 * x) }
#[inline] pub fn libm_pow10(x: f32) -> f32 { (x * core::f32::consts::LN_10).exp() }
/// Surge's 2x-oversampled-voice samplerate helpers live in [`crate::storage::Storage`].
#[inline] pub fn flush_denormal(x: f32) -> f32 { if x.abs() < 1e-30 { 0.0 } else { x } }
