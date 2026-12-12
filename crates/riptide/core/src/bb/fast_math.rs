// SPDX-License-Identifier: GPL-3.0-or-later
//! Fast approximations: port of sst-basic-blocks `dsp/FastMath.h`
//! (Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later). Many of these are
//! copied upstream from JUCE6 `juce_FastMathApproximations.h` (GPL-3).
//!
//! `*_sse` variants operate on four lanes (`[f32; 4]`) with identical per-lane arithmetic.
#[allow(unused_imports)]
use crate::util::*;
use core::f32::consts::PI;

/// Four float lanes, the scalar stand-in for `SIMD_M128`.
pub type F32x4 = [f32; 4];

#[inline]
fn map4(x: F32x4, f: impl Fn(f32) -> f32) -> F32x4 {
    [f(x[0]), f(x[1]), f(x[2]), f(x[3])]
}

/// JUCE6 Pade approximation of sin valid from -PI to PI with max error of 1e-5 and average
/// error of 5e-7.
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
pub fn fastsin_sse(x: F32x4) -> F32x4 {
    // same expression order as the SSE version: num = -1 * (x * (x2*(...) - c))
    map4(x, |x| {
        let x2 = x * x;
        let num = -1.0
            * (x * (x2 * (1640635920.0f32 + x2 * (x2 * 479249.0f32 - 52785432.0f32))
                - 11511339840.0f32));
        let den = 11511339840.0f32 + x2 * (277920720.0f32 + x2 * (3177720.0f32 + x2 * 18361.0f32));
        num / den
    })
}

/// JUCE6 Pade approximation of cos valid from -PI to PI with max error of 1e-5 and average
/// error of 5e-7.
#[inline]
pub fn fastcos(x: f32) -> f32 {
    let x2 = x * x;
    let numerator =
        -(-39251520.0f32 + x2 * (18471600.0f32 + x2 * (-1075032.0f32 + 14615.0f32 * x2)));
    let denominator = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
    numerator / denominator
}
#[inline]
pub fn fastcos_sse(x: F32x4) -> F32x4 {
    map4(x, |x| {
        let x2 = x * x;
        let num = 39251520.0f32 - x2 * (18471600.0f32 + x2 * (14615.0f32 * x2 - 1075032.0f32));
        let den = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
        num / den
    })
}

/// Push x into -PI, PI periodically.
#[inline]
pub fn clamp_to_pi_range(x: f32) -> f32 {
    let mpi = core::f64::consts::PI;
    if (x as f64) <= mpi && (x as f64) >= -mpi {
        return x;
    }
    let y: f32 = (x as f64 + mpi) as f32; // so now I am 0,2PI
    const OO2P: f32 = (1.0 / (2.0 * core::f64::consts::PI)) as f32;
    let mut p: f32 = (y as f64 - 2.0 * mpi * ((y * OO2P) as i32) as f64) as f32;
    if p < 0.0 {
        p = (p as f64 + 2.0 * mpi) as f32;
    }
    (p as f64 - mpi) as f32
}
#[inline]
pub fn clamp_to_pi_range_sse(x: F32x4) -> F32x4 {
    let m2pi = (2.0 * core::f64::consts::PI) as f32;
    let oo2p = (1.0 / (2.0 * core::f64::consts::PI)) as f32;
    map4(x, |x| {
        let y = x + PI;
        let yip = ((y * oo2p) as i32) as f32;
        let mut p = y - m2pi * yip;
        if p < 0.0 {
            p += m2pi;
        }
        p - PI
    })
}

/// Valid in range (-PI/2, PI/2).
#[inline]
pub fn fasttan(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (-135135.0 + x2 * (17325.0 + x2 * (-378.0 + x2)));
    let denominator = -135135.0 + x2 * (62370.0 + x2 * (-3150.0 + 28.0 * x2));
    numerator / denominator
}
#[inline]
pub fn fasttan_sse(x: F32x4) -> F32x4 {
    map4(x, fasttan)
}

/// Valid in range -5, 5.
#[inline]
pub fn fasttanh(x: f32) -> f32 {
    let x2 = x * x;
    let numerator = x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let denominator = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2));
    numerator / denominator
}
#[inline]
pub fn fasttanh_sse(x: F32x4) -> F32x4 {
    map4(x, fasttanh)
}
#[inline]
pub fn fasttanh_sse_clamped(x: F32x4) -> F32x4 {
    map4(x, |x| fasttanh(x.max(-5.0).min(5.0)))
}

/// Valid in range -6, 4.
#[inline]
pub fn fastexp(x: f32) -> f32 {
    let numerator = 1680.0 + x * (840.0 + x * (180.0 + x * (20.0 + x)));
    let denominator = 1680.0 + x * (-840.0 + x * (180.0 + x * (-20.0 + x)));
    numerator / denominator
}
#[inline]
pub fn fastexp_sse(x: F32x4) -> F32x4 {
    map4(x, fastexp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accuracy() {
        let mut x = -3.0f32;
        while x < 3.0 {
            assert!((fastsin(x) - x.sin()).abs() < 2e-4, "sin {x}");
            assert!((fastcos(x) - x.cos()).abs() < 2e-4, "cos {x}");
            assert!((fastsin_sse([x; 4])[0] - fastsin(x)).abs() < 1e-5);
            assert!((fastcos_sse([x; 4])[0] - fastcos(x)).abs() < 1e-5);
            assert!((fasttanh(x) - x.tanh()).abs() < 1e-3, "tanh {x}");
            x += 0.01;
        }
        assert!((clamp_to_pi_range(7.0) - (7.0 - 2.0 * PI)).abs() < 1e-5);
        assert!((clamp_to_pi_range_sse([-7.0; 4])[0] - (-7.0 + 2.0 * PI)).abs() < 1e-5);
    }
}
