// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows, sinc and Bessel helpers: port of sst-basic-blocks `dsp/SpecialFunctions.h`
//! (Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later).
#[allow(unused_imports)]
use crate::util::*;
use core::f64::consts::PI;

pub use super::sinc::{sinc, sincf};

/// `blackman(int i, int n)` / `blackman(double i, int n)` (identical formula).
#[inline]
pub fn blackman(i: f64, n: i32) -> f64 {
    let n = n as f64;
    0.42 - 0.5 * (2.0 * PI * i / (n - 1.0)).cos() + 0.08 * (4.0 * PI * i / (n - 1.0)).cos()
}
#[inline]
pub fn symmetric_blackman(i: f64, n: i32) -> f64 {
    let i = i - (n / 2) as f64;
    let n = n as f64;
    0.42 - 0.5 * (2.0 * PI * i / n).cos() + 0.08 * (4.0 * PI * i / n).cos()
}
#[inline]
pub fn blackman_harris(i: f64, n: i32) -> f64 {
    let n = n as f64;
    0.35875 - 0.48829 * (2.0 * PI * i / (n - 1.0)).cos()
        + 0.14128 * (4.0 * PI * i / (n - 1.0)).cos()
        - 0.01168 * (6.0 * PI * i / (n - 1.0)).cos()
}
/// Note: upstream uses `(n - 1)` in the second cosine term only; kept verbatim.
#[inline]
pub fn symmetric_blackman_harris(i: f64, n: i32) -> f64 {
    let i = i - (n / 2) as f64;
    let nf = n as f64;
    0.35875 - 0.48829 * (2.0 * PI * i / nf).cos() + 0.14128 * (4.0 * PI * i / (nf - 1.0)).cos()
        - 0.01168 * (6.0 * PI * i / nf).cos()
}
#[inline]
pub fn hanning(i: i32, n: i32) -> f64 {
    if i >= n {
        return 0.0;
    }
    0.5 * (1.0 - (2.0 * PI * i as f64 / (n - 1) as f64).cos())
}
#[inline]
pub fn hamming(i: i32, n: i32) -> f64 {
    if i >= n {
        return 0.0;
    }
    0.54 - 0.46 * (2.0 * PI * i as f64 / (n - 1) as f64).cos()
}

/// Modified Bessel function of the first kind, order 0 (polynomial approximation).
#[allow(non_snake_case)]
pub fn bessi0(x: f64) -> f64 {
    let (p1, p2, p3, p4, p5, p6, p7) = (
        1.0,
        3.5156229,
        3.0899424,
        1.2067429,
        0.2659732,
        0.360768e-1,
        0.45813e-2,
    );
    let (q1, q2, q3, q4, q5, q6, q7, q8, q9) = (
        0.39894228,
        0.1328592e-1,
        0.225319e-2,
        -0.157565e-2,
        0.916281e-2,
        -0.2057706e-1,
        0.2635537e-1,
        -0.1647633e-1,
        0.392377e-2,
    );
    if x.abs() < 3.75 {
        let y = (x / 3.75) * (x / 3.75);
        p1 + y * (p2 + y * (p3 + y * (p4 + y * (p5 + y * (p6 + y * p7)))))
    } else {
        let ax = x.abs();
        let y = 3.75 / ax;
        let bx = ax.exp() / ax.sqrt();
        let ax = q1
            + y * (q2 + y * (q3 + y * (q4 + y * (q5 + y * (q6 + y * (q7 + y * (q8 + y * q9)))))));
        ax * bx
    }
}

pub fn symmetric_kaiser(x: f64, nint: u16, alpha: f64) -> f64 {
    let n = nint as f64;
    let x = (x + n * 0.5).clamp(0.0, n);
    let a = 2.0 * x / n - 1.0;
    bessi0(PI * alpha * (1.0 - a * a).sqrt()) / bessi0(PI * alpha)
}
