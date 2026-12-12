// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/FastMath.h` (Pade approximations; Copyright 2019-2026 Paul
//! Walker and the Surge Synth Team, GPL-3.0-or-later) and `dsp/Interpolators.h::cubic_ipol`.
//! TODO(dedupe): move to core::bb.
use super::ops::F4;
use core::f64::consts::PI;

#[inline]
pub fn fastsin(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = -x
        * (-11511339840.0f32 + x2 * (1640635920.0f32 + x2 * (-52785432.0f32 + x2 * 479249.0f32)));
    let denominator =
        11511339840.0f32 + x2 * (277920720.0f32 + x2 * (3177720.0f32 + x2 * 18361.0f32));
    numerator / denominator
}

#[inline]
pub fn fastcos(x: f32) -> f32 {
    let x2 = x * x;
    let numerator =
        -(-39251520.0f32 + x2 * (18471600.0f32 + x2 * (-1075032.0f32 + 14615.0f32 * x2)));
    let denominator = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
    numerator / denominator
}

/// `clampToPiRange` (mixed float / double arithmetic as in the C++).
#[inline]
pub fn clamp_to_pi_range(x: f32) -> f32 {
    if (x as f64) <= PI && (x as f64) >= -PI {
        return x;
    }
    let y = (x as f64 + PI) as f32;
    let oo2p = (1.0 / (2.0 * PI)) as f32;
    let mut p = (y as f64 - 2.0 * PI * ((y * oo2p) as i32) as f64) as f32;
    if p < 0.0 {
        p = (p as f64 + 2.0 * PI) as f32;
    }
    (p as f64 - PI) as f32
}

/// Valid in (-PI/2, PI/2).
#[inline]
pub fn fasttan(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (-135135.0 + x2 * (17325.0 + x2 * (-378.0 + x2)));
    let denominator = -135135.0 + x2 * (62370.0 + x2 * (-3150.0 + 28.0 * x2));
    numerator / denominator
}
#[inline]
pub fn fasttan_sse(x: F4) -> F4 {
    [fasttan(x[0]), fasttan(x[1]), fasttan(x[2]), fasttan(x[3])]
}

/// Valid in -5..5.
#[inline]
pub fn fasttanh(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let denominator = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2));
    numerator / denominator
}

#[inline]
pub fn cubic_ipol(y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    let mu2 = mu * mu;
    let a0 = y3 - y2 - y0 + y1;
    let a1 = y0 - y1 - a0;
    let a2 = y2 - y0;
    let a3 = y1;
    a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
}
