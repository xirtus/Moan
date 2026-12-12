// SPDX-License-Identifier: GPL-3.0-or-later
//! Lagged-coefficient double precision biquad: port of sst-filters `BiquadFilter.h`
//! (Copyright 2019-2025 the Surge Synth Team; originally Surge's `BiquadFilter` by Claes
//! Johanson / Vember Audio), GPL-3.0-or-later. Orfanidis EQ after S. J. Orfanidis, "Digital
//! Parametric Equalizer Design with Prescribed Nyquist-Frequency Gain".
//!
//! `BLOCK_SIZE` is a template parameter upstream; here the block functions process the slices
//! they are given.

use crate::local_bb::*;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::Storage;

/// `DefaultTuningAndDBAdapter`: what the biquad asks of its host.
pub trait BiquadProvider {
    fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32;
    fn db_to_linear(&self, db: f32) -> f32;
    /// `dsamplerate_inv` (the base, not oversampled, rate).
    fn sample_rate_inv(&self) -> f64;
}

impl BiquadProvider for Storage {
    fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32 {
        Storage::note_to_pitch_ignoring_tuning(self, n)
    }
    fn db_to_linear(&self, db: f32) -> f32 {
        Storage::db_to_linear(self, db)
    }
    fn sample_rate_inv(&self) -> f64 {
        self.dsamplerate_inv
    }
}

const MIN_BW: f64 = 0.0001;
const D_LP: f64 = 0.004;
const D_LPINV: f64 = 1.0 - 0.004;

/// `vlag`: one-pole coefficient lag.
#[derive(Clone, Copy, Debug, Default)]
struct VLag {
    v: f64,
    target: f64,
}
impl VLag {
    #[inline(always)]
    fn process(&mut self) {
        self.v = self.v * D_LPINV + self.target * D_LP;
    }
    #[inline(always)]
    fn new_value(&mut self, f: f64) {
        self.target = f;
    }
    #[inline(always)]
    fn instantize(&mut self) {
        self.v = self.target;
    }
    #[inline(always)]
    fn start_value(&mut self, f: f64) {
        self.target = f;
        self.v = f;
    }
}

#[inline(always)]
fn flush_denormal(d: &mut f64) {
    if dabs(*d) < 1e-30 {
        *d = 0.0;
    }
}

#[inline(always)]
fn square(x: f64) -> f64 {
    x * x
}

/// `BiquadFilter`. Holds two channels of state (`reg[ch]`).
#[derive(Clone, Debug)]
pub struct BiquadFilter {
    a1: VLag,
    a2: VLag,
    b0: VLag,
    b1: VLag,
    b2: VLag,
    reg0: [f64; 2],
    reg1: [f64; 2],
    first_run: bool,
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl BiquadFilter {
    pub fn new() -> Self {
        BiquadFilter {
            a1: VLag::default(),
            a2: VLag::default(),
            b0: VLag::default(),
            b1: VLag::default(),
            b2: VLag::default(),
            reg0: [0.0; 2],
            reg1: [0.0; 2],
            first_run: true,
        }
    }

    /// Clear state and coefficients (the next coefficient call snaps).
    pub fn suspend(&mut self) {
        *self = Self::new();
    }

    #[inline(always)]
    fn lag(&mut self) {
        self.a1.process();
        self.a2.process();
        self.b0.process();
        self.b1.process();
        self.b2.process();
    }

    #[inline(always)]
    fn tick(&mut self, ch: usize, input: f64) -> f64 {
        let op = input * self.b0.v + self.reg0[ch];
        self.reg0[ch] = input * self.b1.v - self.a1.v * op + self.reg1[ch];
        self.reg1[ch] = input * self.b2.v - self.a2.v * op;
        op
    }

    fn set_coef(&mut self, a0: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64) {
        let a0inv = 1.0 / a0;
        let (b0, b1, b2, a1, a2) = (b0 * a0inv, b1 * a0inv, b2 * a0inv, a1 * a0inv, a2 * a0inv);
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

    pub fn coeff_lp(&mut self, omega: f64, q: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let (cosi, sinu) = (omega.cos(), omega.sin());
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 - cosi) * 0.5;
            let b1 = 1.0 - cosi;
            let b2 = (1.0 - cosi) * 0.5;
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, b0, b1, b2);
        }
    }

    /// Like `coeff_lp` with a small boost at high frequencies.
    pub fn coeff_lp2b(&mut self, omega: f64, q: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let w_sq = omega * omega;
            let den = (w_sq * w_sq) + (PI * PI * PI * PI) + w_sq * (PI * PI) * (1.0 / q - 2.0);
            let g1 = {
                let v = ((w_sq * w_sq) / den).sqrt() * 0.5;
                if v < 1.0 {
                    v
                } else {
                    1.0
                }
            };
            let (cosi, sinu) = (omega.cos(), omega.sin());
            let alpha = sinu / (2.0 * q);
            let a = 2.0 * g1.sqrt() * (2.0 - g1).sqrt();
            let b0 = (1.0 - cosi + g1 * (1.0 + cosi) + a * sinu) * 0.5;
            let b1 = 1.0 - cosi - g1 * (1.0 + cosi);
            let b2 = (1.0 - cosi + g1 * (1.0 + cosi) - a * sinu) * 0.5;
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, b0, b1, b2);
        }
    }

    pub fn coeff_hp(&mut self, omega: f64, q: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        } else {
            let (cosi, sinu) = (omega.cos(), omega.sin());
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 + cosi) * 0.5;
            let b1 = -(1.0 + cosi);
            let b2 = (1.0 + cosi) * 0.5;
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, b0, b1, b2);
        }
    }

    pub fn coeff_bp(&mut self, omega: f64, q: f64) {
        let (cosi, sinu) = (omega.cos(), omega.sin());
        let alpha = sinu / (2.0 * q);
        self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, alpha, 0.0, -alpha);
    }

    pub fn coeff_bp2a(&mut self, omega: f64, bw: f64) {
        let (cosi, sinu) = (omega.cos(), omega.sin());
        let q = 1.0 / (0.02 + 30.0 * bw * bw);
        let alpha = sinu / (2.0 * q);
        self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, alpha, 0.0, -alpha);
    }

    pub fn coeff_pka(&mut self, omega: f64, qq: f64) {
        let (cosi, sinu) = (omega.cos(), omega.sin());
        let reso = clampd(qq, 0.0, 1.0);
        let q = 0.1 + 10.0 * reso * reso;
        let alpha = sinu / (2.0 * q);
        self.set_coef(
            1.0 + alpha,
            -2.0 * cosi,
            1.0 - alpha,
            q * alpha,
            0.0,
            -q * alpha,
        );
    }

    pub fn coeff_notch(&mut self, omega: f64, qq: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let (cosi, sinu) = (omega.cos(), omega.sin());
            let reso = clampd(qq, 0.0, 1.0);
            let q = 1.0 / (0.02 + 30.0 * reso * reso);
            let alpha = sinu / (2.0 * q);
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, 1.0, -2.0 * cosi, 1.0);
        }
    }

    pub fn coeff_lp_with_bw(&mut self, omega: f64, bw: f64) {
        self.coeff_lp(omega, 1.0 / bw);
    }

    pub fn coeff_hp_with_bw(&mut self, omega: f64, bw: f64) {
        self.coeff_hp(omega, 1.0 / bw);
    }

    /// Upstream ignores `morph` (it computes the LP/HP weights then sets a bandpass).
    pub fn coeff_lphp_morph(&mut self, omega: f64, q: f64, _morph: f64) {
        let (cosi, sinu) = (omega.cos(), omega.sin());
        let alpha = sinu / (2.0 * q);
        self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, alpha, 0.0, -alpha);
    }

    pub fn coeff_apf(&mut self, omega: f64, q: f64) {
        if omega < 0.0 || omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let (cosi, sinu) = (omega.cos(), omega.sin());
            let alpha = sinu / (2.0 * q);
            self.set_coef(
                1.0 + alpha,
                -2.0 * cosi,
                1.0 - alpha,
                1.0 - alpha,
                -2.0 * cosi,
                1.0 + alpha,
            );
        }
    }

    /// Peaking EQ: `gain` in dB, `bw` in octaves.
    pub fn coeff_peak_eq<P: BiquadProvider + ?Sized>(
        &mut self,
        p: &P,
        omega: f64,
        bw: f64,
        gain: f64,
    ) {
        let g = p.db_to_linear(gain as f32) as f64;
        let gb = p.db_to_linear((gain * 0.5) as f32) as f64;
        self.coeff_orfanidis_eq(omega, bw, g, gb, 1.0);
    }

    pub fn coeff_orfanidis_eq(&mut self, omega: f64, bw: f64, g: f64, gb: f64, g0: f64) {
        let mut w0 = omega;
        let bw = if MIN_BW < bw { bw } else { MIN_BW };
        let sx = (2.0f64.ln() / 2.0) * bw;
        let dww = 2.0 * w0 * ((sx.exp() - (-sx).exp()) * 0.5); // sinh
        let mut g = g;
        if dabs(g - g0) > 0.00001 {
            let f = dabs(g * g - gb * gb);
            let mut g00 = dabs(g * g - g0 * g0);
            let mut f00 = dabs(gb * gb - g0 * g0);
            let num =
                g0 * g0 * square(w0 * w0 - (PI * PI)) + g * g * f00 * (PI * PI) * dww * dww / f;
            let den = square(w0 * w0 - PI * PI) + f00 * PI * PI * dww * dww / f;
            let g1 = (num / den).sqrt();
            if omega > PI {
                g = g1 * 0.9999;
                w0 = PI - 0.00001;
                g00 = dabs(g * g - g0 * g0);
                f00 = dabs(gb * gb - g0 * g0);
            }
            let g01 = dabs(g * g - g0 * g1);
            let g11 = dabs(g * g - g1 * g1);
            let f01 = dabs(gb * gb - g0 * g1);
            let f11 = dabs(gb * gb - g1 * g1);
            let w2 = (g11 / g00).sqrt() * square((w0 / 2.0).tan());
            // upstream uses powf(2, -0.5 * BW) here
            let w_lower = w0 * 2.0f32.powf((-0.5 * bw) as f32) as f64;
            let w_upper = 2.0
                * ((f00 / f11).sqrt() * (g11 / g00).sqrt() * square((w0 / 2.0).tan())
                    / (w_lower / 2.0).tan())
                .atan();
            let dw = dabs(w_upper - w_lower);
            let big_dw = (1.0 + (f00 / f11).sqrt() * w2) * (dw / 2.0).tan();
            let c = f11 * big_dw * big_dw - 2.0 * w2 * (f01 - (f00 * f11).sqrt());
            let d = 2.0 * w2 * (g01 - (g00 * g11).sqrt());
            let a = ((c + d) / f).sqrt();
            let b = ((g * g * c + gb * gb * d) / f).sqrt();
            self.set_coef(
                1.0 + w2 + a,
                -2.0 * (1.0 - w2),
                1.0 + w2 - a,
                g1 + g0 * w2 + b,
                -2.0 * (g1 - g0 * w2),
                g1 - b + g0 * w2,
            );
        } else {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    pub fn coeff_same_as_last_time(&mut self) {}

    pub fn coeff_instantize(&mut self) {
        self.a1.instantize();
        self.a2.instantize();
        self.b0.instantize();
        self.b1.instantize();
        self.b2.instantize();
    }

    /// `calc_omega`: `scfreq` in octaves relative to 440 Hz.
    pub fn calc_omega<P: BiquadProvider + ?Sized>(p: &P, scfreq: f64) -> f64 {
        (2.0 * 3.14159265358979323846)
            * 440.0
            * p.note_to_pitch_ignoring_tuning((12.0f32 * scfreq as f32) as f32) as f64
            * p.sample_rate_inv()
    }

    pub fn calc_omega_from_hz<P: BiquadProvider + ?Sized>(p: &P, hz: f64) -> f64 {
        (2.0 * 3.14159265358979323846) * hz * p.sample_rate_inv()
    }

    pub fn calc_v1_q(reso: f64) -> f64 {
        1.0 / (1.02 - clampd(reso, 0.0, 1.0))
    }

    /// `process_sample` (mono, lagged coefficients).
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.lag();
        self.tick(0, input as f64) as f32
    }

    /// `process_sample(L, R, lOut, rOut)`.
    #[inline]
    pub fn process_sample_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.lag();
        let lo = self.tick(0, l as f64) as f32;
        let ro = self.tick(1, r as f64) as f32;
        (lo, ro)
    }

    /// `process_sample_nolag(L, R)`.
    #[inline]
    pub fn process_sample_nolag(&mut self, l: &mut f32, r: &mut f32) {
        *l = self.tick(0, *l as f64) as f32;
        *r = self.tick(1, *r as f64) as f32;
    }

    /// `process_sample_nolag_noinput`.
    #[inline]
    pub fn process_sample_nolag_noinput(&mut self) -> (f32, f32) {
        let mut out = [0.0f32; 2];
        for (ch, o) in out.iter_mut().enumerate() {
            let op = self.reg0[ch];
            self.reg0[ch] = -self.a1.v * op + self.reg1[ch];
            self.reg1[ch] = -self.a2.v * op;
            *o = op as f32;
        }
        (out[0], out[1])
    }

    /// `process_block(float *data)`.
    pub fn process_block(&mut self, data: &mut [f32]) {
        for v in data.iter_mut() {
            self.lag();
            *v = self.tick(0, *v as f64) as f32;
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    /// `process_block(double *data)`.
    pub fn process_block_f64(&mut self, data: &mut [f64]) {
        for v in data.iter_mut() {
            self.lag();
            *v = self.tick(0, *v);
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    /// `process_block_to(src, dst)`.
    pub fn process_block_to(&mut self, src: &[f32], dst: &mut [f32]) {
        for (d, s) in dst.iter_mut().zip(src) {
            self.lag();
            *d = self.tick(0, *s as f64) as f32;
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    fn flush_all(&mut self) {
        for ch in 0..2 {
            flush_denormal(&mut self.reg0[ch]);
            flush_denormal(&mut self.reg1[ch]);
        }
    }

    /// `process_block(dataL, dataR)`.
    pub fn process_block_stereo(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            self.lag();
            *a = self.tick(0, *a as f64) as f32;
            *b = self.tick(1, *b as f64) as f32;
        }
        self.flush_all();
    }

    /// `process_block_to(L, R, dstL, dstR)`.
    pub fn process_block_to_stereo(
        &mut self,
        l: &[f32],
        r: &[f32],
        dl: &mut [f32],
        dr: &mut [f32],
    ) {
        let n = l.len().min(r.len()).min(dl.len()).min(dr.len());
        for k in 0..n {
            self.lag();
            dl[k] = self.tick(0, l[k] as f64) as f32;
            dr[k] = self.tick(1, r[k] as f64) as f32;
        }
        self.flush_all();
    }

    /// `process_block_slowlag`: the coefficient lag advances once per block.
    pub fn process_block_slowlag(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.lag();
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            *a = self.tick(0, *a as f64) as f32;
            *b = self.tick(1, *b as f64) as f32;
        }
        self.flush_all();
    }

    /// `plot_magnitude(f)`, `f` normalised to the sample rate (upstream uses 3.1415 for pi).
    pub fn plot_magnitude(&self, f: f32) -> f32 {
        let w = -2.0 * 3.1415 * f as f64;
        let (zr, zi) = (w.cos(), w.sin());
        let (z2r, z2i) = (zr * zr - zi * zi, 2.0 * zr * zi);
        let nr = self.b0.v + self.b1.v * zr + self.b2.v * z2r;
        let ni = self.b1.v * zi + self.b2.v * z2i;
        let dr = 1.0 + self.a1.v * zr + self.a2.v * z2r;
        let di = self.a1.v * zi + self.a2.v * z2i;
        ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt() as f32
    }
}
