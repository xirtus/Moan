// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of the parts of sst-filters `FilterCoefficientMaker{.h,_Impl.h}` and
//! `QuadFilterUnit_Impl.h` (`IIR12CFCquad`, `COMBquad_SSE2`) that the resonator and
//! combulator effects use. Copyright the Surge Synth Team; Vember Audio (pre-2018).
//!
//! The quad filter units run one SIMD lane per voice; lanes are independent, so each lane is
//! evaluated here as a scalar with the coefficient maker's `C`/`dC` arrays acting as the
//! lane's coefficient registers (upstream copies them in with `updateState` and back out
//! after the block).
// TODO(dedupe): move to the filters crate once its API lands

use symp_riptide_core::consts::{FIRIPOL_N, FIROFFSET};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use super::misc::softclip;
use super::waveshapers::cvtps;

pub const N_CM_COEFFS: usize = 8;
pub const N_FILTER_REGISTERS: usize = 16;
const SMOOTH: f32 = 0.2;

pub const MAX_FB_COMB: usize = 4096;
pub const MAX_FB_COMB_EXTENDED: usize = 2048 * 64;

/// sst `FilterSubType` values used here.
pub const ST_DRIVEN: i32 = 1;
pub const ST_CLEAN: i32 = 2;
pub const ST_MEDIUM: i32 = 3;

/// The filter configurations the effects request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoeffKind {
    /// `fut_lp12`, `st_Driven`
    Lp12Driven,
    /// `fut_hp12`, `st_Driven`
    Hp12Driven,
    /// `fut_bp12`, `st_bp12_LegacyDriven` (BP12 then BP24 coefficients, both Driven)
    Bp12LegacyDriven,
    /// `fut_comb_pos`, subtype `st_comb_pos_100 | EXTENDED_COMB`
    CombPos100Extended,
    /// `fut_none`
    None,
}

#[inline]
fn db_to_linear_f(x: f32) -> f32 {
    10.0f32.powf(0.05 * x)
}

#[inline]
fn clipscale(freq: f32, subtype: i32) -> f32 {
    match subtype {
        ST_DRIVEN => (1.0 / 64.0) * db_to_linear_f(freq * 0.55),
        ST_CLEAN => 1.0 / 1024.0,
        _ => 0.0,
    }
}

#[inline]
fn bound_freq(f: f32) -> f32 {
    f.clamp(-55.0, 75.0)
}

fn map2pole_resonance(mut reso: f64, freq: f64, subtype: i32) -> f64 {
    match subtype {
        ST_MEDIUM => {
            reso *= 0.0f64.max(1.0 - 0.0f64.max((freq - 58.0) * 0.05));
            0.99 - 1.0 * (1.0 - (1.0 - reso) * (1.0 - reso)).clamp(0.0, 1.0)
        }
        ST_DRIVEN => {
            reso *= 0.0f64.max(1.0 - 0.0f64.max((freq - 58.0) * 0.05));
            1.0 - 1.05 * (1.0 - (1.0 - reso) * (1.0 - reso)).clamp(0.001, 1.0)
        }
        _ => 2.5 - 2.45 * (1.0 - (1.0 - reso) * (1.0 - reso)).clamp(0.0, 1.0),
    }
}

fn map4pole_resonance(mut reso: f64, freq: f64, subtype: i32) -> f64 {
    match subtype {
        ST_MEDIUM => {
            reso *= 0.0f64.max(1.0 - 0.0f64.max((freq - 58.0) * 0.05));
            0.99 - 0.9949 * reso.clamp(0.0, 1.0)
        }
        ST_DRIVEN => {
            reso *= 0.0f64.max(1.0 - 0.0f64.max((freq - 58.0) * 0.05));
            1.0 - 1.05 * reso.clamp(0.001, 1.0)
        }
        _ => 2.5 - 2.3 * reso.clamp(0.0, 1.0),
    }
}

#[inline]
fn resoscale(reso: f32, subtype: i32) -> f32 {
    match subtype {
        ST_MEDIUM => 1.0 - 0.75 * reso * reso,
        ST_DRIVEN => 1.0 - 0.5 * reso * reso,
        ST_CLEAN => 1.0 - 0.25 * reso * reso,
        _ => 1.0,
    }
}

/// sst `FilterCoefficientMaker<SurgeStorage>` (12-TET: the tuning remap is the identity).
#[derive(Clone, Debug)]
pub struct FilterCoefficientMaker {
    pub c: [f32; N_CM_COEFFS],
    pub dc: [f32; N_CM_COEFFS],
    pub tc: [f32; N_CM_COEFFS],
    first_run: bool,
    pub sample_rate: f32,
    pub sample_rate_inv: f32,
    block_size_inv: f32,
}

impl Default for FilterCoefficientMaker {
    fn default() -> Self {
        Self {
            c: [0.0; N_CM_COEFFS],
            dc: [0.0; N_CM_COEFFS],
            tc: [0.0; N_CM_COEFFS],
            first_run: true,
            sample_rate: 48000.0,
            sample_rate_inv: 1.0 / 48000.0,
            block_size_inv: 1.0 / 32.0,
        }
    }
}

impl FilterCoefficientMaker {
    pub fn set_sample_rate_and_block_size(&mut self, sr: f32, bs: usize) {
        self.sample_rate = sr;
        self.sample_rate_inv = 1.0 / sr;
        self.block_size_inv = 1.0 / bs as f32;
    }

    pub fn reset(&mut self) {
        self.first_run = true;
        self.c = [0.0; N_CM_COEFFS];
        self.dc = [0.0; N_CM_COEFFS];
        self.tc = [0.0; N_CM_COEFFS];
    }

    pub fn from_direct(&mut self, n: &[f32; N_CM_COEFFS]) {
        if self.first_run {
            self.dc = [0.0; N_CM_COEFFS];
            self.c = *n;
            self.tc = *n;
            self.first_run = false;
        } else {
            for i in 0..N_CM_COEFFS {
                self.tc[i] = (1.0 - SMOOTH) * self.tc[i] + SMOOTH * n[i];
                self.dc[i] = (self.tc[i] - self.c[i]) * self.block_size_inv;
            }
        }
    }

    /// `MakeCoeffs(freq, reso, type, subtype, storage, tuningAdjusted)`. `correctly_tune_comb`
    /// is the patch flag `correctlyTuneCombFilter`.
    pub fn make_coeffs(
        &mut self,
        freq: f32,
        reso: f32,
        kind: CoeffKind,
        s: &Storage,
        correctly_tune_comb: bool,
    ) {
        match kind {
            CoeffKind::Lp12Driven => self.coeff_lp12(s, freq, reso, ST_DRIVEN),
            CoeffKind::Hp12Driven => self.coeff_hp12(s, freq, reso, ST_DRIVEN),
            CoeffKind::Bp12LegacyDriven => {
                // This used to be missing a break and fell through to BP24 (kept upstream)
                self.coeff_bp12(s, freq, reso, ST_DRIVEN);
                self.coeff_bp24(s, freq, reso, ST_DRIVEN);
            }
            CoeffKind::CombPos100Extended => {
                self.coeff_comb_extended(s, freq, reso, 1, correctly_tune_comb)
            }
            CoeffKind::None => {}
        }
    }

    fn to_coupled_form(&mut self, a0inv: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64, g: f64) {
        let b0 = b0 * a0inv;
        let b1 = b1 * a0inv;
        let b2 = b2 * a0inv;
        let a1 = a1 * a0inv;
        let a2 = a2 * a0inv;
        let mut sq = a1 * a1 - 4.0 * a2;
        let ar = 0.5 * -a1;
        sq = 0.0f64.min(sq);
        let mut ai = 0.5 * (-sq).sqrt();
        ai = ai.max(8.0 * 1.192092896e-07f32 as f64);
        let bb1 = b1 - a1 * b0;
        let bb2 = b2 - a2 * b0;
        let d = b0;
        let c1 = bb1;
        let c2 = (bb1 * ar + bb2) / ai;
        let n = [
            ar as f32, ai as f32, 1.0, 0.0, c1 as f32, c2 as f32, d as f32, g as f32,
        ];
        self.from_direct(&n);
    }

    fn omega(&self, s: &Storage, freq: f32) -> (f32, f32) {
        // provider->note_to_omega_ignoring_tuning (table built at the OS rate)
        s.note_to_omega_ignoring_tuning(freq)
    }

    fn coeff_lp12(&mut self, s: &Storage, freq: f32, reso: f32, subtype: i32) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(s, freq);
        let (sinu, cosi) = (sinu as f64, cosi as f64);
        let mut alpha = sinu * map2pole_resonance(reso as f64, freq as f64, subtype);
        if subtype != ST_CLEAN {
            alpha = alpha.min((1.0 - cosi * cosi).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let (a0inv, a1, a2) = (1.0 / a0, -2.0 * cosi, 1.0 - alpha);
        let (b0, b1, b2) = ((1.0 - cosi) * 0.5, 1.0 - cosi, (1.0 - cosi) * 0.5);
        let g = gain as f64;
        self.to_coupled_form(
            a0inv,
            a1,
            a2,
            b0 * g,
            b1 * g,
            b2 * g,
            clipscale(freq, subtype) as f64,
        );
    }

    fn coeff_hp12(&mut self, s: &Storage, freq: f32, reso: f32, subtype: i32) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(s, freq);
        let (sinu, cosi) = (sinu as f64, cosi as f64);
        let q2inv = map2pole_resonance(reso as f64, freq as f64, subtype);
        let mut alpha = sinu * q2inv;
        if subtype != 0 {
            alpha = alpha.min((1.0 - cosi * cosi).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let (a0inv, a1, a2) = (1.0 / a0, -2.0 * cosi, 1.0 - alpha);
        let (b0, b1, b2) = ((1.0 + cosi) * 0.5, -(1.0 + cosi), (1.0 + cosi) * 0.5);
        let g = gain as f64;
        self.to_coupled_form(
            a0inv,
            a1,
            a2,
            b0 * g,
            b1 * g,
            b2 * g,
            clipscale(freq, subtype) as f64,
        );
    }

    fn coeff_bp(&mut self, s: &Storage, freq: f32, reso: f32, subtype: i32, four_pole: bool) {
        let mut gain = resoscale(reso, subtype);
        if subtype == ST_DRIVEN {
            gain *= 2.0;
        }
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(s, freq);
        let (sinu, cosi) = (sinu as f64, cosi as f64);
        let q2inv = if four_pole {
            map4pole_resonance(reso as f64, freq as f64, subtype)
        } else {
            map2pole_resonance(reso as f64, freq as f64, subtype)
        };
        let q = 0.5 / q2inv;
        let mut alpha = sinu * q2inv;
        if subtype != 0 {
            alpha = alpha.min((1.0 - cosi * cosi).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let (a0inv, a1, a2) = (1.0 / a0, -2.0 * cosi, 1.0 - alpha);
        let (b0, b1, b2) = (q * alpha, 0.0, -q * alpha);
        let g = gain as f64;
        self.to_coupled_form(
            a0inv,
            a1,
            a2,
            b0 * g,
            b1 * g,
            b2 * g,
            clipscale(freq, subtype) as f64,
        );
    }

    fn coeff_bp12(&mut self, s: &Storage, freq: f32, reso: f32, subtype: i32) {
        self.coeff_bp(s, freq, reso, subtype, false);
    }
    fn coeff_bp24(&mut self, s: &Storage, freq: f32, reso: f32, subtype: i32) {
        self.coeff_bp(s, freq, reso, subtype, true);
    }

    /// `Coeff_COMB` with `EXTENDED_COMB` set (the combulator's only use).
    fn coeff_comb_extended(
        &mut self,
        s: &Storage,
        freq: f32,
        reso: f32,
        subtype: i32,
        correctly_tune: bool,
    ) {
        let comb_length = MAX_FB_COMB_EXTENDED;
        let mut dtime = (1.0f32 / 440.0) * s.note_to_pitch_inv_ignoring_tuning(freq);
        dtime *= self.sample_rate;
        // See comment in SurgeStorage and upstream issue #3248
        if !correctly_tune {
            dtime -= FIROFFSET as f32;
        }
        dtime = dtime.clamp(FIRIPOL_N as f32, comb_length as f32 - FIRIPOL_N as f32);
        // extended use is not from the filter bank so allow greater feedback range
        let reso = reso.clamp(-2.0, 2.0);
        let mut c = [0.0f32; N_CM_COEFFS];
        c[0] = dtime;
        c[1] = reso;
        c[2] = if subtype & 1 != 0 { 0.0 } else { 0.5 }; // combmix
        c[3] = 1.0 - c[2];
        self.from_direct(&c);
    }

    /// `IIR12CFCquad` on one lane: state-space with clip gain (2nd order). `r` holds R[0..3].
    #[inline]
    pub fn iir12cfc(&mut self, r: &mut [f32; N_FILTER_REGISTERS], input: f32) -> f32 {
        let c = &mut self.c;
        let dc = &self.dc;
        c[0] += dc[0]; // ar
        c[1] += dc[1]; // ai
        c[2] += dc[2]; // b1
        c[4] += dc[4]; // c1
        c[5] += dc[5]; // c2
        c[6] += dc[6]; // d
                       // y(i) = c1.*s(1) + c2.*s(2) + d.*x(i);
                       // s1 = ar.*s(1) - ai.*s(2) + x(i);
                       // s2 = ai.*s(1) + ar.*s(2);
        let y = (c[4] * r[0] + c[6] * input) + c[5] * r[1];
        let s1 = input * c[2] + (c[0] * r[0] - c[1] * r[1]);
        let s2 = c[1] * r[0] + c[0] * r[1];
        r[0] = s1 * r[2];
        r[1] = s2 * r[2];
        c[7] += dc[7]; // clipgain
        r[2] = 0.1f32.max(1.0 - c[7] * (y * y));
        y
    }

    /// `COMBquad_SSE2<SIZE, false>` on one lane. `db` has `SIZE + FIRIPOL_N` entries.
    #[inline]
    pub fn comb<const SIZE: usize>(
        &mut self,
        s: &Storage,
        db: &mut [f32],
        wp: &mut usize,
        input: f32,
    ) -> f32 {
        self.c[0] += self.dc[0];
        self.c[1] += self.dc[1];
        let e = cvtps(self.c[0] * 256.0);
        let dt = ((e as u32) >> 8) as i64;
        let se = (0xff - (e & 0xff)) as usize;
        let rp = ((*wp as i64 - dt - FIROFFSET as i64) & (SIZE as i64 - 1)) as usize;
        // SINC interpolation (12 samples)
        let st = &s.sinc.sinctable[se * (FIRIPOL_N << 1)..];
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            o[k] = db[rp + k] * st[k];
        }
        for k in 0..4 {
            o[k] += db[rp + 4 + k] * st[4 + k];
        }
        for k in 0..4 {
            o[k] += db[rp + 8 + k] * st[8 + k];
        }
        let db_read = (o[0] + o[2]) + (o[1] + o[3]);
        let d = softclip(input + db_read * self.c[1]);
        // Write to delay buffer (with "anti-wrapping")
        db[*wp] = d;
        if *wp < FIRIPOL_N {
            db[*wp + SIZE] = d;
        }
        *wp = (*wp + 1) & (SIZE - 1);
        self.c[3] * db_read + self.c[2] * input
    }
}
