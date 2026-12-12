// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `src/common/dsp/utilities/SSEComplex.h` (Copyright 2018-2024 the Surge
//! Synth Team / various authors; 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later.
//!
//! A little 4-lane complex type with limited capabilities (std::complex cannot be specialised
//! for SSE). Lanes are `[f32; 4]`; scalar complex values are `(re, im)` tuples.

use crate::bb::fast_math::{clamp_to_pi_range_sse, fastcos_sse, fastsin_sse, F32x4};
#[allow(unused_imports)]
use crate::util::*;
use core::ops::{Add, AddAssign, Mul};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SSEComplex {
    pub r: F32x4,
    pub i: F32x4,
}

impl SSEComplex {
    #[inline]
    pub const fn new(r: F32x4, i: F32x4) -> Self {
        Self { r, i }
    }

    #[inline]
    pub fn real(&self) -> F32x4 {
        self.r
    }
    #[inline]
    pub fn imag(&self) -> F32x4 {
        self.i
    }

    /// Upstream `atIndex`: lane `i` as `(re, im)`.
    #[inline]
    pub fn at_index(&self, i: usize) -> (f32, f32) {
        (self.r[i], self.i[i])
    }

    /// e^(i angle) per lane with the fast cos/sin approximations.
    #[inline]
    pub fn fast_exp(angle: F32x4) -> Self {
        let angle = clamp_to_pi_range_sse(angle);
        Self {
            r: fastcos_sse(angle),
            i: fastsin_sse(angle),
        }
    }

    /// Apply a scalar complex function per lane.
    #[inline]
    pub fn map<F: FnMut((f32, f32)) -> (f32, f32)>(&self, mut f: F) -> Self {
        let mut out = Self::default();
        for k in 0..4 {
            let (a, b) = f((self.r[k], self.i[k]));
            out.r[k] = a;
            out.i[k] = b;
        }
        out
    }

    /// Apply a complex -> float function per lane.
    #[inline]
    pub fn map_float<F: FnMut((f32, f32)) -> f32>(&self, mut f: F) -> F32x4 {
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            out[k] = f((self.r[k], self.i[k]));
        }
        out
    }
}

impl AddAssign for SSEComplex {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        for k in 0..4 {
            self.r[k] += o.r[k];
            self.i[k] += o.i[k];
        }
    }
}

impl Add for SSEComplex {
    type Output = Self;
    #[inline]
    fn add(self, b: Self) -> Self {
        let mut o = self;
        o += b;
        o
    }
}

/// Re(a * b) = a.r * b.r - a.i * b.i
#[inline]
pub fn sse_complex_mul_real(a: &SSEComplex, b: &SSEComplex) -> F32x4 {
    let mut o = [0.0f32; 4];
    for k in 0..4 {
        o[k] = a.r[k] * b.r[k] - a.i[k] * b.i[k];
    }
    o
}

/// Im(a * b) = a.r * b.i + a.i * b.r
#[inline]
pub fn sse_complex_mul_imag(a: &SSEComplex, b: &SSEComplex) -> F32x4 {
    let mut o = [0.0f32; 4];
    for k in 0..4 {
        o[k] = a.r[k] * b.i[k] + a.i[k] * b.r[k];
    }
    o
}

impl Mul for SSEComplex {
    type Output = Self;
    #[inline]
    fn mul(self, b: Self) -> Self {
        Self {
            r: sse_complex_mul_real(&self, &b),
            i: sse_complex_mul_imag(&self, &b),
        }
    }
}

impl Mul<f32> for SSEComplex {
    type Output = Self;
    #[inline]
    fn mul(self, b: f32) -> Self {
        let mut o = self;
        for k in 0..4 {
            o.r[k] *= b;
            o.i[k] *= b;
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        let a = SSEComplex::new([1.0, 2.0, 0.0, -1.0], [0.0, 1.0, 1.0, 2.0]);
        let b = SSEComplex::new([0.5, -1.0, 1.0, 3.0], [2.0, 1.0, 1.0, 0.0]);
        let p = a * b;
        for k in 0..4 {
            let (ar, ai) = a.at_index(k);
            let (br, bi) = b.at_index(k);
            assert_eq!(p.at_index(k), (ar * br - ai * bi, ar * bi + ai * br));
        }
        let s = a + b;
        assert_eq!(s.real(), [1.5, 1.0, 1.0, 2.0]);
        assert_eq!((a * 2.0).imag(), [0.0, 2.0, 2.0, 4.0]);
        let m = a.map_float(|(r, i)| r * r + i * i);
        assert_eq!(m, [1.0, 5.0, 1.0, 5.0]);
        let c = a.map(|(r, i)| (i, r));
        assert_eq!(c.real(), a.imag());
    }

    #[test]
    fn fast_exp_on_unit_circle() {
        for k in 0..100 {
            let x = -10.0 + k as f32 * 0.2;
            let e = SSEComplex::fast_exp([x, x + 0.05, x + 0.1, x + 0.15]);
            for l in 0..4 {
                let (r, i) = e.at_index(l);
                let ang = x + 0.05 * l as f32;
                assert!(
                    (r - ang.cos()).abs() < 2e-3 && (i - ang.sin()).abs() < 2e-3,
                    "{ang} {r} {i}"
                );
            }
        }
    }
}
