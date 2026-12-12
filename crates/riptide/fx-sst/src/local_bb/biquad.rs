// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-filters `BiquadFilter.h` (Copyright 2019-2025 the Surge Synth Team; originally
//! Surge, 2004-2018 Claes Johanson / Vember Audio), GPL-3.0-or-later, with the Surge storage
//! adapter (`note_to_pitch_ignoring_tuning`, `db_to_linear`, `dsamplerate_inv`).
//! The storage is passed to the methods that need it instead of being held as a pointer.
//! TODO(dedupe): move to core::bb.
use core::f64::consts::PI;
use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const MIN_BW: f64 = 0.0001;
const D_LP: f64 = 0.004;
const D_LPINV: f64 = 1.0 - 0.004;

#[derive(Clone, Copy, Debug, Default)]
struct Vlag {
    v: f64,
    target_v: f64,
}
impl Vlag {
    #[inline]
    fn init_x87(&mut self) {
        self.v = 0.0;
        self.target_v = 0.0;
    }
    #[inline]
    fn process(&mut self) {
        self.v = self.v * D_LPINV + self.target_v * D_LP;
    }
    #[inline]
    fn new_value(&mut self, f: f64) {
        self.target_v = f;
    }
    #[inline]
    fn instantize(&mut self) {
        self.v = self.target_v;
    }
    #[inline]
    fn start_value(&mut self, f: f64) {
        self.target_v = f;
        self.v = f;
    }
}

#[inline]
fn flush_denormal(d: &mut f64) {
    if d.abs() < 1e-30 {
        *d = 0.0;
    }
}
#[inline]
pub fn square(x: f64) -> f64 {
    x * x
}
#[inline]
fn sinh(x: f64) -> f64 {
    (x.exp() - (-x).exp()) * 0.5
}

#[derive(Clone, Debug)]
pub struct BiquadFilter {
    a1: Vlag,
    a2: Vlag,
    b0: Vlag,
    b1: Vlag,
    b2: Vlag,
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

    pub fn calc_omega(s: &Storage, scfreq: f64) -> f64 {
        (2.0 * 3.14159265358979323846)
            * 440.0
            * s.note_to_pitch_ignoring_tuning((12.0 * scfreq) as f32) as f64
            * s.dsamplerate_inv
    }
    pub fn calc_omega_from_hz(s: &Storage, hz: f64) -> f64 {
        (2.0 * 3.14159265358979323846) * hz * s.dsamplerate_inv
    }

    pub fn coeff_lp(&mut self, omega: f64, q: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 - cosi) * 0.5;
            let b1 = 1.0 - cosi;
            let b2 = (1.0 - cosi) * 0.5;
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, b0, b1, b2);
        }
    }

    pub fn coeff_lp2b(&mut self, omega: f64, q: f64) {
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let w_sq = omega * omega;
            let den = (w_sq * w_sq) + (PI * PI * PI * PI) + w_sq * (PI * PI) * (1.0 / q - 2.0);
            let g1 = (((w_sq * w_sq) / den).sqrt() * 0.5).min(1.0);
            let cosi = omega.cos();
            let sinu = omega.sin();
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
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 + cosi) * 0.5;
            let b1 = -(1.0 + cosi);
            let b2 = (1.0 + cosi) * 0.5;
            self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, b0, b1, b2);
        }
    }

    pub fn coeff_bp(&mut self, omega: f64, q: f64) {
        let cosi = omega.cos();
        let sinu = omega.sin();
        let alpha = sinu / (2.0 * q);
        self.set_coef(1.0 + alpha, -2.0 * cosi, 1.0 - alpha, alpha, 0.0, -alpha);
    }

    pub fn coeff_apf(&mut self, omega: f64, q: f64) {
        if omega < 0.0 || omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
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

    pub fn coeff_peak_eq(&mut self, s: &Storage, omega: f64, bw: f64, gain: f64) {
        let g = s.db_to_linear(gain as f32) as f64;
        let gb = s.db_to_linear((gain * 0.5) as f32) as f64;
        self.coeff_orfanidis_eq(omega, bw, g, gb, 1.0);
    }

    pub fn coeff_orfanidis_eq(&mut self, omega: f64, bw: f64, g: f64, gb: f64, g0: f64) {
        let mut g = g;
        let mut w0 = omega;
        let bw = bw.max(MIN_BW);
        let dww = 2.0 * w0 * sinh((2.0f64.ln() / 2.0) * bw);
        if (g - g0).abs() > 0.00001 {
            let f = (g * g - gb * gb).abs();
            let mut g00 = (g * g - g0 * g0).abs();
            let mut f00 = (gb * gb - g0 * g0).abs();
            let num =
                g0 * g0 * square(w0 * w0 - (PI * PI)) + g * g * f00 * (PI * PI) * dww * dww / f;
            let den = square(w0 * w0 - PI * PI) + f00 * PI * PI * dww * dww / f;
            let g1 = (num / den).sqrt();
            if omega > PI {
                g = g1 * 0.9999;
                w0 = PI - 0.00001;
                g00 = (g * g - g0 * g0).abs();
                f00 = (gb * gb - g0 * g0).abs();
            }
            let g01 = (g * g - g0 * g1).abs();
            let g11 = (g * g - g1 * g1).abs();
            let f01 = (gb * gb - g0 * g1).abs();
            let f11 = (gb * gb - g1 * g1).abs();
            let w2 = (g11 / g00).sqrt() * square((w0 / 2.0).tan());
            // C++ uses powf here (float precision)
            let w_lower = w0 * (2.0f32.powf((-0.5 * bw) as f32) as f64);
            let w_upper = 2.0
                * ((f00 / f11).sqrt() * (g11 / g00).sqrt() * square((w0 / 2.0).tan())
                    / (w_lower / 2.0).tan())
                .atan();
            let dw = (w_upper - w_lower).abs();
            let dw_big = (1.0 + (f00 / f11).sqrt() * w2) * (dw / 2.0).tan();
            let c = f11 * dw_big * dw_big - 2.0 * w2 * (f01 - (f00 * f11).sqrt());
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

    pub fn coeff_instantize(&mut self) {
        self.a1.instantize();
        self.a2.instantize();
        self.b0.instantize();
        self.b1.instantize();
        self.b2.instantize();
    }

    fn set_coef(&mut self, a0: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64) {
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

    #[inline]
    fn lag(&mut self) {
        self.a1.process();
        self.a2.process();
        self.b0.process();
        self.b1.process();
        self.b2.process();
    }
    #[inline]
    fn tick(&mut self, ch: usize, input: f64) -> f64 {
        let op = input * self.b0.v + self.reg0[ch];
        self.reg0[ch] = input * self.b1.v - self.a1.v * op + self.reg1[ch];
        self.reg1[ch] = input * self.b2.v - self.a2.v * op;
        op
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.lag();
        self.tick(0, input as f64) as f32
    }

    /// Stereo `process_sample(L, R, lOut, rOut)` (with lag).
    #[inline]
    pub fn process_sample_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.lag();
        let lo = self.tick(0, l as f64) as f32;
        let ro = self.tick(1, r as f64) as f32;
        (lo, ro)
    }

    /// `process_sample_nolag(L, R)` in place.
    #[inline]
    pub fn process_sample_nolag(&mut self, l: &mut f32, r: &mut f32) {
        *l = self.tick(0, *l as f64) as f32;
        *r = self.tick(1, *r as f64) as f32;
    }

    pub fn process_block_mono(&mut self, data: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
            data[k] = self.tick(0, data[k] as f64) as f32;
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    pub fn process_block_to_mono(&mut self, data: &[f32], out: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
            out[k] = self.tick(0, data[k] as f64) as f32;
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
    }

    pub fn process_block(&mut self, l: &mut [f32], r: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
            l[k] = self.tick(0, l[k] as f64) as f32;
            r[k] = self.tick(1, r[k] as f64) as f32;
        }
        self.flush_both();
    }

    pub fn process_block_to(&mut self, l: &[f32], r: &[f32], dl: &mut [f32], dr: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
            dl[k] = self.tick(0, l[k] as f64) as f32;
            dr[k] = self.tick(1, r[k] as f64) as f32;
        }
        self.flush_both();
    }

    pub fn process_block_slowlag(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.lag();
        for k in 0..BLOCK_SIZE {
            l[k] = self.tick(0, l[k] as f64) as f32;
            r[k] = self.tick(1, r[k] as f64) as f32;
        }
        self.flush_both();
    }

    fn flush_both(&mut self) {
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
        flush_denormal(&mut self.reg0[1]);
        flush_denormal(&mut self.reg1[1]);
    }
}
