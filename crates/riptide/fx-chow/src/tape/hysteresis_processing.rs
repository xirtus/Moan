// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/HysteresisProcessing.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin
//! Chowdhury). Hysteresis processing for a model of an analog tape machine; see
//! <https://ccrma.stanford.edu/~jatin/420/tape/TapeModel_DAFx.pdf>.
//!
//! Upstream's SIMD build processes both channels in one `__m128d`; here one instance runs per
//! channel with the same per-lane arithmetic (RK4 keeps the SIMD summation order).
use super::hysteresis_ops::{self as ops, HysteresisState};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Hysteresis ODE solvers (`SolverType`); stored in the drive parameter's `deform_type`.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolverType {
    Rk2 = 0,
    Rk4 = 1,
    Nr4 = 2,
    Nr8 = 3,
}
pub const NUM_SOLVERS: i32 = 4;

impl SolverType {
    /// `static_cast<SolverType>(int)`; out-of-range values yield `None` (upstream then hits the
    /// `default:` case and leaves the signal unprocessed).
    pub fn from_i32(i: i32) -> Option<SolverType> {
        match i {
            0 => Some(SolverType::Rk2),
            1 => Some(SolverType::Rk4),
            2 => Some(SolverType::Nr4),
            3 => Some(SolverType::Nr8),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HysteresisProcessing {
    fs: f64,
    t: f64,
    talpha: f64,
    upper_lim: f64,
    m_n1: f64,
    h_n1: f64,
    h_d_n1: f64,
    hp_state: HysteresisState,
}

impl Default for HysteresisProcessing {
    fn default() -> Self {
        let fs = 48000.0;
        let t = 1.0 / fs;
        HysteresisProcessing {
            fs,
            t,
            talpha: t / 1.9,
            upper_lim: 20.0,
            m_n1: 0.0,
            h_n1: 0.0,
            h_d_n1: 0.0,
            hp_state: HysteresisState::default(),
        }
    }
}

impl HysteresisProcessing {
    pub fn reset(&mut self) {
        self.m_n1 = 0.0;
        self.h_n1 = 0.0;
        self.h_d_n1 = 0.0;
        self.hp_state.coth = 0.0;
        self.hp_state.near_zero = false;
    }

    pub fn set_sample_rate(&mut self, new_sr: f64) {
        self.fs = new_sr;
        self.t = 1.0 / self.fs;
        self.talpha = self.t / 1.9;
    }

    pub fn cook(&mut self, drive: f32, width: f32, sat: f32, v1: bool) {
        let hp = &mut self.hp_state;
        hp.m_s = 0.5 + 1.5 * (1.0 - sat as f64);
        hp.a = hp.m_s / (0.01 + 6.0 * drive as f64);
        hp.c = (1.0f64 - width as f64).sqrt() - 0.01;
        hp.k = 0.47875;
        self.upper_lim = 20.0;
        if v1 {
            hp.k = 27.0e3;
            hp.c = 1.7e-1;
            hp.m_s *= 50000.0;
            hp.a = hp.m_s / (0.01 + 40.0 * drive as f64);
            self.upper_lim = 100000.0;
        }
        hp.nc = 1.0 - hp.c;
        hp.m_s_oa = hp.m_s / hp.a;
        hp.m_s_oa_talpha = ops::ALPHA * hp.m_s_oa;
        hp.m_s_oa_tc = hp.c * hp.m_s_oa;
        hp.m_s_oa_tc_talpha = ops::ALPHA * hp.m_s_oa_tc;
        hp.m_s_oa_sq_tc_talpha = hp.m_s_oa_tc_talpha / hp.a;
        hp.m_s_oa_sq_tc_talpha_sq = ops::ALPHA * hp.m_s_oa_sq_tc_talpha;
    }

    /// Process a single sample.
    #[inline]
    pub fn process(&mut self, solver: SolverType, h: f64) -> f64 {
        let mut h_d = ops::deriv(h, self.h_n1, self.h_d_n1, self.t);
        let mut m = match solver {
            SolverType::Rk2 => self.rk2_solver(h, h_d),
            SolverType::Rk4 => self.rk4_solver(h, h_d),
            SolverType::Nr4 => self.nr_solver(4, h, h_d),
            SolverType::Nr8 => self.nr_solver(8, h, h_d),
        };
        // check for instability
        let ill_condition = m.is_nan() || m > self.upper_lim;
        if ill_condition {
            m = 0.0;
            h_d = 0.0;
        }
        self.m_n1 = m;
        self.h_n1 = h;
        self.h_d_n1 = h_d;
        m
    }

    // runge-kutta solvers
    #[inline]
    fn rk2_solver(&mut self, h: f64, h_d: f64) -> f64 {
        let t = self.t;
        let k1 = ops::hysteresis_func(self.m_n1, self.h_n1, self.h_d_n1, &mut self.hp_state) * t;
        let k2 = ops::hysteresis_func(
            self.m_n1 + k1 * 0.5,
            (h + self.h_n1) * 0.5,
            (h_d + self.h_d_n1) * 0.5,
            &mut self.hp_state,
        ) * t;
        self.m_n1 + k2
    }

    #[inline]
    fn rk4_solver(&mut self, h: f64, h_d: f64) -> f64 {
        let t = self.t;
        let h_1_2 = (h + self.h_n1) * 0.5;
        let h_d_1_2 = (h_d + self.h_d_n1) * 0.5;
        let k1 = ops::hysteresis_func(self.m_n1, self.h_n1, self.h_d_n1, &mut self.hp_state) * t;
        let k2 = ops::hysteresis_func(self.m_n1 + k1 * 0.5, h_1_2, h_d_1_2, &mut self.hp_state) * t;
        let k3 = ops::hysteresis_func(self.m_n1 + k2 * 0.5, h_1_2, h_d_1_2, &mut self.hp_state) * t;
        let k4 = ops::hysteresis_func(self.m_n1 + k3, h, h_d, &mut self.hp_state) * t;
        let one_sixth = 1.0 / 6.0;
        let one_third = 1.0 / 3.0;
        // SIMD order: A(M_n1, A(k1/6, A(k2/3, A(k3/3, k4/6))))
        self.m_n1 + (k1 * one_sixth + (k2 * one_third + (k3 * one_third + k4 * one_sixth)))
    }

    // newton-raphson solver
    #[inline]
    fn nr_solver(&mut self, n_iterations: usize, h: f64, h_d: f64) -> f64 {
        let mut m = self.m_n1;
        let last_dmdt = ops::hysteresis_func(self.m_n1, self.h_n1, self.h_d_n1, &mut self.hp_state);
        for _ in 0..n_iterations {
            let dmdt = ops::hysteresis_func(m, h, h_d, &mut self.hp_state);
            let dmdt_prime = ops::hysteresis_func_prime(h_d, dmdt, &self.hp_state);
            let num = (m - self.m_n1) - self.talpha * (dmdt + last_dmdt);
            let den = 1.0 - self.talpha * dmdt_prime;
            let delta_nr = num / den;
            m -= delta_nr;
        }
        m
    }
}
