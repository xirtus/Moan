// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/HysteresisOps.h` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury, from
//! CHOW Tape Model, <https://github.com/jatinchowdhury18/AnalogTapeModel>).
//!
//! Surge builds these with `CHOWTAPE_HYSTERESIS_USE_SIMD = 1` on every platform except ARM64EC,
//! so this port follows the SIMD (`__m128d`) code path lane by lane: the Padé `tanhSIMD`
//! (clamped to +-5.7), and the SIMD expressions' evaluation order.
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const ALPHA: f64 = 1.6e-3;

#[derive(Clone, Copy, Debug)]
pub struct HysteresisState {
    // parameter values
    pub m_s: f64,
    pub a: f64,
    pub k: f64,
    pub c: f64,
    // save calculations
    pub nc: f64,
    pub m_s_oa: f64,
    pub m_s_oa_talpha: f64,
    pub m_s_oa_tc: f64,
    pub m_s_oa_tc_talpha: f64,
    pub m_s_oa_sq_tc_talpha: f64,
    pub m_s_oa_sq_tc_talpha_sq: f64,
    // temp vars
    pub q: f64,
    pub m_diff: f64,
    pub l_prime: f64,
    pub kap1: f64,
    pub f1_denom: f64,
    pub f1: f64,
    pub f2: f64,
    pub f3: f64,
    pub coth: f64,
    pub near_zero: bool,
}

impl Default for HysteresisState {
    fn default() -> Self {
        let m_s = 1.0;
        let a = m_s / 4.0;
        let c = 1.7e-1;
        HysteresisState {
            m_s,
            a,
            k: 0.47875,
            c,
            nc: 1.0 - c,
            m_s_oa: m_s / a,
            m_s_oa_talpha: ALPHA * m_s / a,
            m_s_oa_tc: c * m_s / a,
            m_s_oa_tc_talpha: ALPHA * c * m_s / a,
            m_s_oa_sq_tc_talpha: ALPHA * c * m_s / (a * a),
            m_s_oa_sq_tc_talpha_sq: ALPHA * ALPHA * c * m_s / (a * a),
            q: 0.0,
            m_diff: 0.0,
            l_prime: 0.0,
            kap1: 0.0,
            f1_denom: 0.0,
            f1: 0.0,
            f2: 0.0,
            f3: 0.0,
            coth: 0.0,
            near_zero: false,
        }
    }
}

pub const ONE_THIRD: f64 = 1.0 / 3.0;
pub const NEG_TWO_OVER_15: f64 = -2.0 / 15.0;

#[inline]
fn signum(v: f64) -> f64 {
    let positive = if 0.0 < v { 1.0 } else { 0.0 };
    let negative = if v < 0.0 { 1.0 } else { 0.0 };
    positive - negative
}

/// `tanhSIMD`: double-precision Padé continued fraction, input clamped to +-5.7.
#[inline]
pub fn tanh_pade(x: f64) -> f64 {
    // min_pd(5.7, max_pd(-5.7, x)) with SSE semantics (a NaN in x passes through)
    let xc0 = if -5.7 > x { -5.7 } else { x };
    let xc = if 5.7 < xc0 { 5.7 } else { xc0 };
    let x2 = xc * xc;
    let numerator = xc * (2027025.0 + x2 * (270270.0 + x2 * (6930.0 + 36.0 * x2)));
    let denominator = 2027025.0 + x2 * (945945.0 + x2 * (51975.0 + x2 * (630.0 + x2)));
    numerator / denominator
}

/// Langevin function.
#[inline]
pub fn langevin(x: f64, coth: f64, near_zero: bool) -> f64 {
    if !near_zero {
        coth - 1.0 / x
    } else {
        x / 3.0
    }
}

/// Derivative of the Langevin function.
#[inline]
pub fn langevin_d(x: f64, coth: f64, near_zero: bool) -> f64 {
    if !near_zero {
        (1.0 / (x * x) - coth * coth) + 1.0
    } else {
        ONE_THIRD
    }
}

/// Second derivative of the Langevin function.
#[inline]
pub fn langevin_d2(x: f64, coth: f64, near_zero: bool) -> f64 {
    if !near_zero {
        let x3 = 2.0 / (x * (x * x));
        let coth3 = 2.0 * (coth * (coth * coth - 1.0));
        coth3 - x3
    } else {
        x * NEG_TWO_OVER_15
    }
}

/// Derivative by alpha transform.
#[inline]
pub fn deriv(x_n: f64, x_n1: f64, x_d_n1: f64, t: f64) -> f64 {
    const D_ALPHA: f64 = 0.75;
    ((1.0 + D_ALPHA) / t) * (x_n - x_n1) - D_ALPHA * x_d_n1
}

/// Hysteresis function dM/dt.
#[inline]
pub fn hysteresis_func(m: f64, h: f64, h_d: f64, hp: &mut HysteresisState) -> f64 {
    hp.q = (h + m * ALPHA) * (1.0 / hp.a);
    hp.coth = 1.0 / tanh_pade(hp.q);
    hp.near_zero = hp.q < 0.001 && hp.q > -0.001;
    hp.m_diff = langevin(hp.q, hp.coth, hp.near_zero) * hp.m_s - m;
    let delta = (if h_d >= 0.0 { 1.0 } else { 0.0 }) - (if h_d < 0.0 { 1.0 } else { 0.0 });
    let delta_m = signum(delta) == signum(hp.m_diff);
    hp.kap1 = if delta_m { hp.nc } else { 0.0 };
    hp.l_prime = langevin_d(hp.q, hp.coth, hp.near_zero);
    hp.f1_denom = (hp.nc * delta) * hp.k - ALPHA * hp.m_diff;
    hp.f1 = (hp.kap1 * hp.m_diff) / hp.f1_denom;
    hp.f2 = hp.l_prime * hp.m_s_oa_tc;
    hp.f3 = 1.0 - hp.l_prime * hp.m_s_oa_tc_talpha;
    (h_d * (hp.f1 + hp.f2)) / hp.f3
}

/// Derivative of the hysteresis function w.r.t. M (uses values cached by [`hysteresis_func`]).
#[inline]
pub fn hysteresis_func_prime(h_d: f64, dmdt: f64, hp: &HysteresisState) -> f64 {
    let l_prime2 = langevin_d2(hp.q, hp.coth, hp.near_zero);
    let m_diff2 = hp.l_prime * hp.m_s_oa_talpha - 1.0;
    let f1_p = hp.kap1
        * (m_diff2 / hp.f1_denom + (hp.m_diff * (ALPHA * m_diff2)) / (hp.f1_denom * hp.f1_denom));
    let f2_p = l_prime2 * hp.m_s_oa_sq_tc_talpha;
    let f3_p = l_prime2 * (-hp.m_s_oa_sq_tc_talpha_sq);
    (h_d * (f1_p + f2_p) - dmdt * f3_p) / hp.f3
}
