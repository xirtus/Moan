// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `sst/filters/BiquadFilter.h` (Copyright 2019-2025 Paul Walker and the
//! Surge Synth Team / various authors; originally from Surge by Vember Audio), GPL-3.0-or-later.
//!
//! The C++ template `BiquadFilter<TuningAndDBProvider, BLOCK_SIZE, Adapter>` becomes
//! [`BiquadFilter<BLOCK_SIZE>`]; instead of holding a provider pointer, the few methods that
//! need one (`calc_omega`, `calc_omega_from_hz`, `coeff_peak_eq`) take a `&impl
//! BiquadSrProvider`. All coefficient math and state stay in `f64` exactly as upstream.

#[allow(unused_imports)]
use crate::util::*;
use core::f64::consts::PI as M_PI;

/// What the biquad needs from its host (upstream `DefaultTuningAndDBAdapter`).
pub trait BiquadSrProvider {
    /// Upstream `Adapter::sampleRateInv` (`storage->dsamplerate_inv`).
    fn samplerate_inv(&self) -> f64;
    /// Upstream `Adapter::noteToPitchIgnoringTuning`.
    fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32;
    /// Upstream `Adapter::dbToLinear`.
    fn db_to_linear(&self, db: f32) -> f32;
}

impl BiquadSrProvider for crate::storage::Storage {
    #[inline]
    fn samplerate_inv(&self) -> f64 {
        self.dsamplerate_inv
    }
    #[inline]
    fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32 {
        crate::storage::Storage::note_to_pitch_ignoring_tuning(self, n)
    }
    #[inline]
    fn db_to_linear(&self, db: f32) -> f32 {
        crate::storage::Storage::db_to_linear(self, db)
    }
}

const MIN_BW: f64 = 0.0001;
const D_LP: f64 = 0.004;
const D_LPINV: f64 = 1.0 - 0.004;

/// Upstream `BiquadFilter::vlag`: a one-pole coefficient smoother in double precision.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vlag {
    pub v: [f64; 2],
    pub target_v: [f64; 2],
}

impl Vlag {
    #[inline]
    pub fn init_x87(&mut self) {
        self.v = [0.0; 2];
        self.target_v = [0.0; 2];
    }
    #[inline]
    pub fn process(&mut self) {
        self.v[0] = self.v[0] * D_LPINV + self.target_v[0] * D_LP;
    }
    #[inline]
    pub fn new_value(&mut self, f: f64) {
        self.target_v[0] = f;
    }
    #[inline]
    pub fn instantize(&mut self) {
        self.v = self.target_v;
    }
    #[inline]
    pub fn start_value(&mut self, f: f64) {
        self.target_v[0] = f;
        self.v[0] = f;
    }
}

#[inline]
fn flush_denormal(d: &mut f64) {
    if d.abs() < 1E-30 {
        *d = 0.0;
    }
}

#[inline]
pub fn square(x: f64) -> f64 {
    x * x
}

/// Upstream `sst::filters::Biquad::BiquadFilter`.
#[derive(Clone, Debug)]
pub struct BiquadFilter<const BLOCK_SIZE: usize> {
    pub a1: Vlag,
    pub a2: Vlag,
    pub b0: Vlag,
    pub b1: Vlag,
    pub b2: Vlag,
    pub reg0: [f64; 2],
    pub reg1: [f64; 2],
    first_run: bool,
}

impl<const BLOCK_SIZE: usize> Default for BiquadFilter<BLOCK_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize> BiquadFilter<BLOCK_SIZE> {
    pub fn new() -> Self {
        Self {
            a1: Vlag::default(),
            a2: Vlag::default(),
            b0: Vlag::default(),
            b1: Vlag::default(),
            b2: Vlag::default(),
            reg0: [0.0; 2],
            reg1: [0.0; 2],
            first_run: true,
        }
    }

    // ---- coefficients -----------------------------------------------------------------------

    pub fn coeff_lp(&mut self, omega: f64, q: f64) {
        if omega > M_PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 - cosi) * 0.5;
            let b1 = 1.0 - cosi;
            let b2 = (1.0 - cosi) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    /// Compared to coeff_LP, this version adds a small boost at high frequencies
    pub fn coeff_lp2b(&mut self, omega: f64, q: f64) {
        if omega > M_PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let w_sq = omega * omega;
            let den = (w_sq * w_sq)
                + (M_PI * M_PI * M_PI * M_PI)
                + w_sq * (M_PI * M_PI) * (1.0 / q - 2.0);
            let g1 = 1.0f64.min(((w_sq * w_sq) / den).sqrt() * 0.5);

            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let a = 2.0 * g1.sqrt() * (2.0 - g1).sqrt();
            let b0 = (1.0 - cosi + g1 * (1.0 + cosi) + a * sinu) * 0.5;
            let b1 = 1.0 - cosi - g1 * (1.0 + cosi);
            let b2 = (1.0 - cosi + g1 * (1.0 + cosi) - a * sinu) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    pub fn coeff_hp(&mut self, omega: f64, q: f64) {
        if omega > M_PI {
            self.set_coef(1.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 + cosi) * 0.5;
            let b1 = -(1.0 + cosi);
            let b2 = (1.0 + cosi) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    pub fn coeff_bp(&mut self, omega: f64, q: f64) {
        let cosi = omega.cos();
        let sinu = omega.sin();
        let alpha = sinu / (2.0 * q);
        let b0 = alpha;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosi;
        let a2 = 1.0 - alpha;
        self.set_coef(a0, a1, a2, b0, 0.0, b2);
    }

    pub fn coeff_bp2a(&mut self, omega: f64, bw: f64) {
        let cosi = omega.cos();
        let sinu = omega.sin();
        let q = 1.0 / (0.02 + 30.0 * bw * bw);
        let alpha = sinu / (2.0 * q);
        let b0 = alpha;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosi;
        let a2 = 1.0 - alpha;
        self.set_coef(a0, a1, a2, b0, 0.0, b2);
    }

    pub fn coeff_pka(&mut self, omega: f64, qq: f64) {
        let cosi = omega.cos();
        let sinu = omega.sin();
        let reso = qq.clamp(0.0, 1.0);
        let q = 0.1 + 10.0 * reso * reso;
        let alpha = sinu / (2.0 * q);
        let b0 = q * alpha;
        let b2 = -q * alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosi;
        let a2 = 1.0 - alpha;
        self.set_coef(a0, a1, a2, b0, 0.0, b2);
    }

    pub fn coeff_notch(&mut self, omega: f64, qq: f64) {
        if omega > M_PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let reso = qq.clamp(0.0, 1.0);
            let q = 1.0 / (0.02 + 30.0 * reso * reso);
            let alpha = sinu / (2.0 * q);
            let b0 = 1.0;
            let b1 = -2.0 * cosi;
            let b2 = 1.0;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    pub fn coeff_lp_with_bw(&mut self, omega: f64, bw: f64) {
        self.coeff_lp(omega, 1.0 / bw);
    }

    pub fn coeff_hp_with_bw(&mut self, omega: f64, bw: f64) {
        self.coeff_hp(omega, 1.0 / bw);
    }

    /// Upstream computes LP/HP morph weights but (as in Surge) ends up with a band-pass.
    pub fn coeff_lphp_morph(&mut self, omega: f64, q: f64, morph: f64) {
        let mut hp = morph.clamp(0.0, 1.0);
        let mut lp = 1.0 - hp; // , BP = LP * HP;
        hp *= hp;
        lp *= lp;
        let _ = (hp, lp);

        let cosi = omega.cos();
        let sinu = omega.sin();
        let alpha = sinu / (2.0 * q);
        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosi;
        let a2 = 1.0 - alpha;
        self.set_coef(a0, a1, a2, b0, b1, b2);
    }

    pub fn coeff_apf(&mut self, omega: f64, q: f64) {
        if omega < 0.0 || omega > M_PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = 1.0 - alpha;
            let b1 = -2.0 * cosi;
            let b2 = 1.0 + alpha;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    /// Upstream `coeff_peakEQ`: gain in dB, converted through the provider's `db_to_linear`.
    pub fn coeff_peak_eq<P: BiquadSrProvider + ?Sized>(
        &mut self,
        p: &P,
        omega: f64,
        bw: f64,
        gain: f64,
    ) {
        self.coeff_orfanidis_eq(
            omega,
            bw,
            p.db_to_linear(gain as f32) as f64,
            p.db_to_linear((gain * 0.5) as f32) as f64,
            1.0,
        );
    }

    /// Upstream `coeff_orfanidisEQ`.
    pub fn coeff_orfanidis_eq(&mut self, omega: f64, bw: f64, g: f64, gb: f64, g0: f64) {
        // For the curious http://eceweb1.rutgers.edu/~orfanidi/ece521/hpeq.pdf appears to be the
        // source of this
        let mut g = g;
        let mut w0 = omega; // min(M_PI-0.000001,omega);
        let bw = MIN_BW.max(bw);
        // sinh = (e^x - e^-x)/2
        let sh_x = (2.0f64.ln() / 2.0) * bw;
        let dww = 2.0 * w0 * ((sh_x.exp() - (-sh_x).exp()) * 0.5);

        if (g - g0).abs() > 0.00001 {
            let f = (g * g - gb * gb).abs();
            let mut g00 = (g * g - g0 * g0).abs();
            let mut f00 = (gb * gb - g0 * g0).abs();
            let num = g0 * g0 * square(w0 * w0 - (M_PI * M_PI))
                + g * g * f00 * (M_PI * M_PI) * dww * dww / f;
            let den = square(w0 * w0 - M_PI * M_PI) + f00 * M_PI * M_PI * dww * dww / f;
            let g1 = (num / den).sqrt();

            if omega > M_PI {
                g = g1 * 0.9999;
                w0 = M_PI - 0.00001;
                g00 = (g * g - g0 * g0).abs();
                f00 = (gb * gb - g0 * g0).abs();
            }

            let g01 = (g * g - g0 * g1).abs();
            let g11 = (g * g - g1 * g1).abs();
            let f01 = (gb * gb - g0 * g1).abs();
            let f11 = (gb * gb - g1 * g1).abs(); // goes crazy (?)
            let w2 = (g11 / g00).sqrt() * square((w0 / 2.0).tan());
            // upstream uses single-precision powf here
            let w_lower = w0 * 2.0f32.powf((-0.5 * bw) as f32) as f64;
            let w_upper = 2.0
                * ((f00 / f11).sqrt() * (g11 / g00).sqrt() * square((w0 / 2.0).tan())
                    / (w_lower / 2.0).tan())
                .atan();
            let dw = (w_upper - w_lower).abs();
            let dbw = (1.0 + (f00 / f11).sqrt() * w2) * (dw / 2.0).tan();

            let c = f11 * dbw * dbw - 2.0 * w2 * (f01 - (f00 * f11).sqrt());
            let d = 2.0 * w2 * (g01 - (g00 * g11).sqrt());
            let a = ((c + d) / f).sqrt();
            let b = ((g * g * c + gb * gb * d) / f).sqrt();
            let a0 = 1.0 + w2 + a;
            let a1 = -2.0 * (1.0 - w2);
            let a2 = 1.0 + w2 - a;
            let b0 = g1 + g0 * w2 + b;
            let b1 = -2.0 * (g1 - g0 * w2);
            let b2 = g1 - b + g0 * w2;

            self.set_coef(a0, a1, a2, b0, b1, b2);
        } else {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    pub fn coeff_same_as_last_time(&mut self) {
        // If you want to change interpolation then set dv = 0 here
    }

    pub fn coeff_instantize(&mut self) {
        self.a1.instantize();
        self.a2.instantize();
        self.b0.instantize();
        self.b1.instantize();
        self.b2.instantize();
    }

    pub fn set_coef(&mut self, a0: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64) {
        let a0inv = 1.0 / a0;

        let b0 = b0 * a0inv;
        let b1 = b1 * a0inv;
        let b2 = b2 * a0inv;
        let a1 = a1 * a0inv;
        let a2 = a2 * a0inv;
        if self.first_run {
            self.a1.start_value(a1);
            self.a2.start_value(a2);
            self.b0.start_value(b0);
            self.b1.start_value(b1);
            self.b2.start_value(b2);
            self.first_run = false;
        }
        self.a1.new_value(a1);
        self.a2.new_value(a2);
        self.b0.new_value(b0);
        self.b1.new_value(b1);
        self.b2.new_value(b2);
    }

    // ---- helpers ----------------------------------------------------------------------------

    #[inline]
    fn process_lags(&mut self) {
        self.a1.process();
        self.a2.process();
        self.b0.process();
        self.b1.process();
        self.b2.process();
    }

    /// One step of the transposed direct form II on channel `c`.
    #[inline(always)]
    fn tick(&mut self, c: usize, input: f64) -> f64 {
        let op = input * self.b0.v[0] + self.reg0[c];
        self.reg0[c] = input * self.b1.v[0] - self.a1.v[0] * op + self.reg1[c];
        self.reg1[c] = input * self.b2.v[0] - self.a2.v[0] * op;
        op
    }

    #[inline]
    fn flush_mono(&mut self) {
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    #[inline]
    fn flush_stereo(&mut self) {
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
        flush_denormal(&mut self.reg0[1]);
        flush_denormal(&mut self.reg1[1]);
    }

    // ---- processing -------------------------------------------------------------------------

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_lags();
        self.tick(0, input as f64) as f32
    }

    /// Upstream `process_sample(L, R, lOut, rOut)`.
    #[inline]
    pub fn process_sample_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.process_lags();
        let lo = self.tick(0, l as f64) as f32;
        let ro = self.tick(1, r as f64) as f32;
        (lo, ro)
    }

    /// Upstream `process_sample_nolag(float &L, float &R)` (in place).
    #[inline]
    pub fn process_sample_nolag(&mut self, l: &mut f32, r: &mut f32) {
        *l = self.tick(0, *l as f64) as f32;
        *r = self.tick(1, *r as f64) as f32;
    }

    /// Upstream `process_sample_nolag(L, R, Lout, Rout)`.
    #[inline]
    pub fn process_sample_nolag_to(&mut self, l: f32, r: f32) -> (f32, f32) {
        let lo = self.tick(0, l as f64) as f32;
        let ro = self.tick(1, r as f64) as f32;
        (lo, ro)
    }

    /// Upstream `process_sample_nolag_noinput`.
    #[inline]
    pub fn process_sample_nolag_noinput(&mut self) -> (f32, f32) {
        let lo = self.tick(0, 0.0) as f32;
        let ro = self.tick(1, 0.0) as f32;
        (lo, ro)
    }

    /// Mono in place, `BLOCK_SIZE` samples.
    pub fn process_block(&mut self, data: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.process_lags();
            data[k] = self.tick(0, data[k] as f64) as f32;
        }
        self.flush_mono();
    }

    /// Mono, `data` -> `dataout`.
    pub fn process_block_to(&mut self, data: &[f32], dataout: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.process_lags();
            dataout[k] = self.tick(0, data[k] as f64) as f32;
        }
        self.flush_mono();
    }

    /// Coefficients lag once per block rather than per sample (upstream `process_block_slowlag`).
    pub fn process_block_slowlag(&mut self, data_l: &mut [f32], data_r: &mut [f32]) {
        self.process_lags();
        for k in 0..BLOCK_SIZE {
            data_l[k] = self.tick(0, data_l[k] as f64) as f32;
            data_r[k] = self.tick(1, data_r[k] as f64) as f32;
        }
        self.flush_stereo();
    }

    /// Stereo in place (upstream `process_block(float *dataL, float *dataR)`).
    pub fn process_block_stereo(&mut self, data_l: &mut [f32], data_r: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.process_lags();
            data_l[k] = self.tick(0, data_l[k] as f64) as f32;
            data_r[k] = self.tick(1, data_r[k] as f64) as f32;
        }
        self.flush_stereo();
    }

    /// Stereo, `data_*` -> `dst_*`.
    pub fn process_block_to_stereo(
        &mut self,
        data_l: &[f32],
        data_r: &[f32],
        dst_l: &mut [f32],
        dst_r: &mut [f32],
    ) {
        for k in 0..BLOCK_SIZE {
            self.process_lags();
            dst_l[k] = self.tick(0, data_l[k] as f64) as f32;
            dst_r[k] = self.tick(1, data_r[k] as f64) as f32;
        }
        self.flush_stereo();
    }

    /// Mono double-precision block in place (upstream `process_block(double *data)`).
    pub fn process_block_f64(&mut self, data: &mut [f64]) {
        for k in 0..BLOCK_SIZE {
            self.process_lags();
            data[k] = self.tick(0, data[k]);
        }
        self.flush_mono();
    }

    // ---- misc -------------------------------------------------------------------------------

    pub fn calc_omega<P: BiquadSrProvider + ?Sized>(&self, p: &P, scfreq: f64) -> f64 {
        (2.0 * 3.14159265358979323846)
            * 440.0
            * p.note_to_pitch_ignoring_tuning((12.0 * scfreq) as f32) as f64
            * p.samplerate_inv()
    }

    pub fn calc_omega_from_hz<P: BiquadSrProvider + ?Sized>(&self, p: &P, hz: f64) -> f64 {
        (2.0 * 3.14159265358979323846) * hz * p.samplerate_inv()
    }

    pub fn calc_v1_q(&self, reso: f64) -> f64 {
        1.0 / (1.02 - reso.clamp(0.0, 1.0))
    }

    pub fn set_block_size(&mut self, _bs: i32) {}

    pub fn suspend(&mut self) {
        self.reg0 = [0.0; 2];
        self.reg1 = [0.0; 2];
        self.first_run = true;
        self.a1.init_x87();
        self.a2.init_x87();
        self.b0.init_x87();
        self.b1.init_x87();
        self.b2.init_x87();
    }

    /// Magnitude response at normalised frequency `f` (cycles/sample) using the current
    /// (lagged) coefficients. Upstream uses 3.1415 for pi here; kept.
    pub fn plot_magnitude(&self, f: f32) -> f32 {
        // z = exp(-2 * 3.1415 * f * i)
        let ph = -2.0 * 3.1415 * f as f64;
        let z = (ph.cos(), ph.sin());
        let cmul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let z2 = cmul(z, z);
        let (b0, b1, b2) = (self.b0.v[0], self.b1.v[0], self.b2.v[0]);
        let (a1, a2) = (self.a1.v[0], self.a2.v[0]);
        let num = (b0 + b1 * z.0 + b2 * z2.0, b1 * z.1 + b2 * z2.1);
        let den = (1.0 + a1 * z.0 + a2 * z2.0, a1 * z.1 + a2 * z2.1);
        let r = ((num.0 * num.0 + num.1 * num.1) / (den.0 * den.0 + den.1 * den.1)).sqrt();
        r as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Storage;
    use std::vec::Vec;

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    #[test]
    fn lp_hp_magnitudes() {
        let s = Storage::new(48000.0);
        let mut f = BiquadFilter::<32>::new();
        let w = f.calc_omega_from_hz(&*s, 1000.0);
        f.coeff_lp(w, core::f64::consts::FRAC_1_SQRT_2);
        f.coeff_instantize();
        assert!((db(f.plot_magnitude(1e-6))).abs() < 0.01);
        assert!(f.plot_magnitude(0.5) < 1e-4);
        // plot_magnitude uses pi=3.1415, so evaluate at the exact cutoff fraction
        let m = db(f.plot_magnitude(1000.0 / 48000.0));
        assert!((m + 3.01).abs() < 0.05, "{m}");

        f.coeff_hp(w, core::f64::consts::FRAC_1_SQRT_2);
        f.coeff_instantize();
        assert!(f.plot_magnitude(1e-6) < 1e-4);
        assert!((db(f.plot_magnitude(0.4999))).abs() < 0.01);
        let m = db(f.plot_magnitude(1000.0 / 48000.0));
        assert!((m + 3.01).abs() < 0.05, "{m}");
    }

    #[test]
    fn processed_sine_gain_and_finite() {
        let s = Storage::new(48000.0);
        for sr in [44100.0f32, 48000.0, 96000.0] {
            let mut s2 = Storage::new(sr);
            s2.set_samplerate(sr);
            let mut f = BiquadFilter::<32>::new();
            let w = f.calc_omega_from_hz(&*s2, 2000.0);
            f.coeff_lp(w, core::f64::consts::FRAC_1_SQRT_2);
            let mut peak = 0.0f32;
            let mut ph = 0.0f64;
            for blk in 0..400 {
                let mut buf = [0.0f32; 32];
                for x in buf.iter_mut() {
                    *x = (ph * 2.0 * core::f64::consts::PI).sin() as f32;
                    ph += 2000.0 / sr as f64;
                }
                f.process_block(&mut buf);
                for x in buf {
                    assert!(x.is_finite());
                    if blk > 200 {
                        peak = peak.max(x.abs());
                    }
                }
            }
            assert!((db(peak) + 3.01).abs() < 0.1, "{sr} {}", db(peak));
        }
        let _ = s;
    }

    #[test]
    fn all_coeffs_finite() {
        let s = Storage::new(48000.0);
        let mut f = BiquadFilter::<32>::new();
        let ws: Vec<f64> = (0..50).map(|i| 0.001 + i as f64 * 0.07).collect();
        for &w in &ws {
            f.coeff_lp(w, 0.7);
            f.coeff_lp2b(w, 0.7);
            f.coeff_hp(w, 0.7);
            f.coeff_bp(w, 0.7);
            f.coeff_bp2a(w, 0.5);
            f.coeff_pka(w, 0.5);
            f.coeff_notch(w, 0.5);
            f.coeff_peak_eq(&*s, w, 1.0, 12.0);
            f.coeff_peak_eq(&*s, w, 0.3, -12.0);
            f.coeff_lphp_morph(w, 0.7, 0.5);
            f.coeff_apf(w, 0.7);
            for c in [f.a1, f.a2, f.b0, f.b1, f.b2] {
                assert!(c.target_v[0].is_finite(), "w={w}");
            }
        }
        let mut buf = [0.5f32; 32];
        f.process_block(&mut buf);
        assert!(buf.iter().all(|x| x.is_finite()));
        assert!(f.calc_omega(&*s, 0.0) > 0.0);
    }

    #[test]
    fn peak_eq_gain() {
        let s = Storage::new(48000.0);
        let mut f = BiquadFilter::<32>::new();
        let w = f.calc_omega_from_hz(&*s, 1000.0);
        f.coeff_peak_eq(&*s, w, 1.0, 12.0);
        f.coeff_instantize();
        // plot_magnitude uses pi ~ 3.1415, so evaluate at w/(2*3.1415)
        let m = db(f.plot_magnitude((w / (2.0 * 3.1415)) as f32));
        assert!((m - 12.0).abs() < 0.2, "{m}");
    }
}

/// Numerical comparison against the upstream C++ (compiled from the header-only sst libs with
/// `-ffp-contract=off`). Run with
/// `RIPTIDE_BB_REF=/path/to/cpp.txt cargo test -p symp-riptide-core --lib cpp_reference -- --ignored --nocapture`.
#[cfg(test)]
mod cpp_ref_tests {
    use super::*;
    use crate::bb::dpw_saw_pulse_oscillator::*;
    use crate::bb::elliptic_blep_oscillators::*;
    use crate::bb::hilbert_transform::*;
    use crate::bb::lanczos_resampler::*;
    use crate::bb::quadrature_oscillators::*;
    use crate::bb::sinc::SurgeSincTables;
    use crate::bb::sse_sinc_delay_line::*;
    use std::collections::BTreeMap;
    use std::string::String;
    use std::vec::Vec;

    struct Prov;
    impl BiquadSrProvider for Prov {
        fn samplerate_inv(&self) -> f64 {
            1.0 / 48000.0
        }
        fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32 {
            2f32.powf(n / 12.0)
        }
        fn db_to_linear(&self, d: f32) -> f32 {
            10f32.powf(0.05 * d)
        }
    }

    fn sig(n: i32) -> f32 {
        0.6 * (n as f32 * 0.0371).sin()
            + 0.3 * (n as f32 * 0.731).sin()
            + 0.1 * ((n * 7919 % 113) as f32 / 56.5 - 1.0)
    }

    #[test]
    #[ignore]
    fn cpp_reference() {
        let path = match std::env::var("RIPTIDE_BB_REF") {
            Ok(p) => p,
            Err(_) => return,
        };
        let txt = std::fs::read_to_string(path).unwrap();
        let mut cpp: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for l in txt.lines() {
            let mut it = l.split(' ');
            let k = it.next().unwrap();
            let v: f64 = it.next().unwrap().parse().unwrap();
            cpp.entry(k.into()).or_default().push(v);
        }
        let mut rs: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut put = |k: &str, v: f64| rs.entry(k.into()).or_default().push(v);
        let p = Prov;
        // biquad
        {
            let mut f = BiquadFilter::<32>::new();
            let mut n = 0;
            for blk in 0..64 {
                let w = 0.02 + 0.04 * blk as f64;
                match blk % 11 {
                    0 => f.coeff_lp(w, 0.707),
                    1 => f.coeff_lp2b(w, 1.3),
                    2 => f.coeff_hp(w, 0.9),
                    3 => f.coeff_bp(w, 2.0),
                    4 => f.coeff_bp2a(w, 0.4),
                    5 => f.coeff_pka(w, 0.6),
                    6 => f.coeff_notch(w, 0.3),
                    7 => f.coeff_peak_eq(&p, w, 1.2, 9.0),
                    8 => f.coeff_lphp_morph(w, 0.8, 0.3),
                    9 => f.coeff_apf(w, 0.6),
                    _ => f.coeff_orfanidis_eq(w + 2.0, 0.7, 2.0, 1.4, 1.0),
                }
                let mut buf = [0.0f32; 32];
                for x in buf.iter_mut() {
                    *x = sig(n);
                    n += 1;
                }
                f.process_block(&mut buf);
                for x in buf {
                    put("biquad", x as f64);
                }
                put("bqmag", f.plot_magnitude(0.01 * (blk % 50) as f32) as f64);
            }
            put("bqomega", f.calc_omega(&p, 0.5));
        }
        // hilbert
        {
            let mut h = HilbertTransformMonoFloat::new();
            h.set_sample_rate(48000.0);
            let mut hs = HilbertTransformStereoSSE::new();
            hs.set_sample_rate(44100.0);
            for n in 0..4000 {
                let (r, i) = h.step_pair(sig(n));
                put("hil", r as f64);
                put("hil", i as f64);
                let ((a, b), (c, d)) = hs.step_to_pair(sig(n), sig(n + 17));
                for x in [a, b, c, d] {
                    put("hils", x as f64);
                }
            }
        }
        // quadrature
        {
            let mut q = QuadratureOscillator::<f32, 32>::new();
            let mut s = SurgeQuadrOsc::<f32>::new();
            s.set_phase(0.3);
            for b in 0..100 {
                let w = 0.01f32 + 0.002 * b as f32;
                q.set_rate_for_block(w);
                s.set_rate(w);
                for _ in 0..32 {
                    q.block_step();
                    s.process();
                    for x in [q.u, q.v, s.r, s.i] {
                        put("quad", x as f64);
                    }
                }
            }
        }
        // lanczos
        {
            let mut r = LanczosResampler::<32>::new(44100.0, 48000.0);
            let mut ni = 0;
            for _ in 0..100 {
                let need = r.inputs_required_to_generate_outputs(32);
                for _ in 0..need {
                    r.push(sig(ni), sig(ni + 5));
                    ni += 1;
                }
                let mut l = [0.0f32; 32];
                let mut rr = [0.0f32; 32];
                r.populate_next_block_size(&mut l, &mut rr);
                for i in 0..32 {
                    put("lanc", l[i] as f64);
                    put("lanc", rr[i] as f64);
                }
                r.renormalize_phases();
            }
        }
        // sinc delay
        {
            let st = SurgeSincTables::new_boxed();
            let mut d = SSESincDelayLine::<4096>::new();
            for n in 0..3000 {
                d.write(sig(n));
                let dl = 10.0f32 + 200.0 * (0.5 + 0.5 * (n as f32 * 0.001).sin());
                put("sincd", d.read(&st.sinctable, dl) as f64);
                put("sincd", d.read_linear(dl) as f64);
                put("sincd", d.read_cubic(dl) as f64);
            }
        }
        // elliptic blep
        {
            let mut saw = EBSaw::<LagSmoothingStrategy>::new();
            saw.set_sample_rate(48000.0);
            saw.set_frequency(440.0);
            saw.set_sync_ratio(1.0);
            let mut tri = EBTri::<LagSmoothingStrategy>::new();
            tri.set_sample_rate(48000.0);
            tri.set_frequency(1234.0);
            tri.set_sync_ratio(1.7);
            let mut ts = EBTriToSaw::<LagSmoothingStrategy>::new();
            ts.set_sample_rate(48000.0);
            ts.set_frequency(300.0);
            ts.set_width(0.8);
            let mut pu = EBPulse::<LagSmoothingStrategy>::new();
            pu.set_sample_rate(48000.0);
            pu.set_frequency(777.0);
            pu.set_width(0.3);
            let mut si = EBApproxSin::<LagSmoothingStrategy>::new();
            si.set_sample_rate(48000.0);
            si.set_frequency(2000.0);
            si.set_sync_ratio(2.3);
            let mut ss = EBApproxSemiSin::<LagSmoothingStrategy>::new();
            ss.set_sample_rate(48000.0);
            ss.set_frequency(3000.0);
            for n in 0..6000 {
                if n == 3000 {
                    saw.set_frequency(5000.0);
                    saw.set_sync_ratio(2.5);
                    ts.set_width(0.2);
                    pu.set_width(0.7);
                }
                for x in [
                    saw.step(),
                    tri.step(),
                    ts.step(),
                    pu.step(),
                    si.step(),
                    ss.step(),
                ] {
                    put("eb", x as f64);
                }
            }
        }
        // dpw
        {
            let mut dsaw = DPWSawOscillator::<LagSmoothingStrategy>::new();
            dsaw.retrigger();
            dsaw.set_frequency(440.0, 1.0 / 48000.0);
            let mut dpul = DPWPulseOscillator::<LagSmoothingStrategy>::new();
            dpul.retrigger();
            dpul.set_frequency(1000.0, 1.0 / 48000.0);
            dpul.set_pulse_width(0.3);
            for n in 0..4000 {
                if n == 2000 {
                    dsaw.set_frequency(3000.0, 1.0 / 48000.0);
                    dpul.set_pulse_width(0.8);
                }
                put("dpw", dsaw.step() as f32 as f64);
                put("dpw", dpul.step() as f32 as f64);
            }
        }
        for (k, cv) in &cpp {
            let rv = &rs[k];
            assert_eq!(cv.len(), rv.len(), "{k}");
            let mut maxe = 0.0f64;
            let mut maxi = 0;
            for i in 0..cv.len() {
                let e = (cv[i] - rv[i]).abs();
                if e > maxe {
                    maxe = e;
                    maxi = i;
                }
            }
            std::println!("{k:8} n={:6} max abs err {maxe:.3e} (at {maxi})", cv.len());
            if k == "eb" {
                let names = ["saw", "tri", "trisaw", "pulse", "sin", "semisin"];
                for (j, nm) in names.iter().enumerate() {
                    let (e, at) = (j..cv.len())
                        .step_by(6)
                        .map(|i| ((cv[i] - rv[i]).abs(), i / 6))
                        .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
                    let first = (j..cv.len())
                        .step_by(6)
                        .find(|&i| (cv[i] - rv[i]).abs() > 1e-8)
                        .map(|i| i / 6);
                    std::println!(
                        "  eb/{nm:8} max abs err {e:.3e} (sample {at}, first > 1e-8 at {first:?})"
                    );
                    if let Some(f) = first {
                        let i = f * 6 + j;
                        std::println!(
                            "     cpp {:?} rs {:?}",
                            &cv[i - 6..=i].iter().step_by(6).collect::<Vec<_>>(),
                            &rv[i - 6..=i].iter().step_by(6).collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
    }
}
