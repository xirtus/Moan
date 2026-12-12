// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of the parts of sst-filters `BiquadFilter.h` (Surge's `BiquadFilter`) that the chowdsp
//! effects use: HP and peak-EQ (Orfanidis) coefficients, the 0.004 one-pole coefficient lag,
//! stereo block and per-sample processing. sst-filters: Copyright 2019-2026 the Surge Synth Team,
//! GPL-3.0-or-later.
// TODO(dedupe): move to core::bb (or use the filters crate's biquad once it is shared)
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::{consts::BLOCK_SIZE, Storage};

const MIN_BW: f64 = 0.0001;
const D_LP: f64 = 0.004;
const D_LPINV: f64 = 1.0 - 0.004;
const PI: f64 = core::f64::consts::PI;

#[derive(Clone, Copy, Default, Debug)]
struct VLag {
    v: [f64; 2],
    target_v: [f64; 2],
}
impl VLag {
    fn init_x87(&mut self) {
        *self = VLag::default();
    }
    #[inline]
    fn process(&mut self) {
        self.v[0] = self.v[0] * D_LPINV + self.target_v[0] * D_LP;
    }
    #[inline]
    fn new_value(&mut self, f: f64) {
        self.target_v[0] = f;
    }
    #[inline]
    fn instantize(&mut self) {
        self.v = self.target_v;
    }
    #[inline]
    fn start_value(&mut self, f: f64) {
        self.target_v[0] = f;
        self.v[0] = f;
    }
}

#[inline]
fn flush_denormal(d: &mut f64) {
    if d.abs() < 1e-30 {
        *d = 0.0;
    }
}

#[inline]
fn square(x: f64) -> f64 {
    x * x
}

#[cfg(feature = "std")]
#[inline]
fn sinh(x: f64) -> f64 {
    x.sinh()
}
#[cfg(not(feature = "std"))]
#[inline]
fn sinh(x: f64) -> f64 {
    0.5 * (x.exp() - (-x).exp())
}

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

    /// `calc_omega_from_Hz` (uses `storage->dsamplerate_inv`).
    pub fn calc_omega_from_hz(storage: &Storage, hz: f64) -> f64 {
        (2.0 * 3.14159265358979323846) * hz * storage.dsamplerate_inv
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
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }

    pub fn coeff_peak_eq(&mut self, storage: &Storage, omega: f64, bw: f64, gain: f64) {
        let g = storage.db_to_linear(gain as f32) as f64;
        let gb = storage.db_to_linear((gain * 0.5) as f32) as f64;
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
            // powf(2, -0.5 * BW): float arguments, float result
            let w_lower = w0 * (2.0f32).powf((-0.5 * bw) as f32) as f64;
            let w_upper = 2.0
                * ((f00 / f11).sqrt() * (g11 / g00).sqrt() * square((w0 / 2.0).tan())
                    / (w_lower / 2.0).tan())
                .atan();
            let dw = (w_upper - w_lower).abs();
            let dw2 = (1.0 + (f00 / f11).sqrt() * w2) * (dw / 2.0).tan();

            let c = f11 * dw2 * dw2 - 2.0 * w2 * (f01 - (f00 * f11).sqrt());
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

    /// Stereo `process_sample(L, R, lOut, rOut)`.
    #[inline]
    pub fn process_sample_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.lag();
        let input = l as f64;
        let op = input * self.b0.v[0] + self.reg0[0];
        self.reg0[0] = input * self.b1.v[0] - self.a1.v[0] * op + self.reg1[0];
        self.reg1[0] = input * self.b2.v[0] - self.a2.v[0] * op;
        let lo = op as f32;

        let input = r as f64;
        let op = input * self.b0.v[0] + self.reg0[1];
        self.reg0[1] = input * self.b1.v[0] - self.a1.v[0] * op + self.reg1[1];
        self.reg1[1] = input * self.b2.v[0] - self.a2.v[0] * op;
        (lo, op as f32)
    }

    /// Stereo `process_block(dataL, dataR)`.
    pub fn process_block_stereo(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
            let input = l[k] as f64;
            let op = input * self.b0.v[0] + self.reg0[0];
            self.reg0[0] = input * self.b1.v[0] - self.a1.v[0] * op + self.reg1[0];
            self.reg1[0] = input * self.b2.v[0] - self.a2.v[0] * op;
            l[k] = op as f32;

            let input = r[k] as f64;
            let op = input * self.b0.v[0] + self.reg0[1];
            self.reg0[1] = input * self.b1.v[0] - self.a1.v[0] * op + self.reg1[1];
            self.reg1[1] = input * self.b2.v[0] - self.a2.v[0] * op;
            r[k] = op as f32;
        }
        flush_denormal(&mut self.reg0[0]);
        flush_denormal(&mut self.reg1[0]);
        flush_denormal(&mut self.reg0[1]);
        flush_denormal(&mut self.reg1[1]);
    }
}
