// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of shared Surge / sst primitives that `core::bb` does not have yet.
//! TODO(dedupe): move to core::bb once the shared versions land there.
//!
//! - [`lipol`]: sst-basic-blocks `BlockInterpolators.h` (`lipol_sse`, `lipol`) and `MidSide.h`
//! - [`biquad`]: sst-filters `BiquadFilter.h` (subset)
//! - [`halfrate`]: sst-filters `HalfRateFilter.h`
//! - [`fx_mod_control`]: sst-basic-blocks `modulators/FXModControl.h` (Surge `ModControl`)
//! - [`fasttanh`]: sst-basic-blocks `dsp/FastMath.h`
//!
//! sst-basic-blocks / sst-filters: Copyright 2019-2026 Paul Walker and the Surge Synth Team,
//! GPL-3.0-or-later.
pub mod biquad;
pub mod fx_mod_control;
pub mod halfrate;
pub mod lipol;

/// sst `fasttanh` (Padé approximant, no clamping).
#[inline]
pub fn fasttanh(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let denominator = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2));
    numerator / denominator
}

/// sst `fasttan` (Padé approximant).
#[inline]
pub fn fasttan(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (-135135.0 + x2 * (17325.0 + x2 * (-378.0 + x2)));
    let denominator = -135135.0 + x2 * (62370.0 + x2 * (-3150.0 + 28.0 * x2));
    numerator / denominator
}

/// Surge `clamp01`.
#[inline]
pub fn clamp01(x: f32) -> f32 {
    if x > 1.0 {
        1.0
    } else if x < 0.0 {
        0.0
    } else {
        x
    }
}

/// Surge `clamp1bp` (clamp to [-1, 1]).
#[inline]
pub fn clamp1bp(x: f32) -> f32 {
    if x > 1.0 {
        1.0
    } else if x < -1.0 {
        -1.0
    } else {
        x
    }
}
