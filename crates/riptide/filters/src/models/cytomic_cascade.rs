// SPDX-License-Identifier: GPL-3.0-or-later
//! Cascade SVF: two critically damped Cytomic trapezoidal SVF cores in series with one global
//! resonance loop. Port of sst-filters `detail/CytomicSVFCascadeDetails.h`,
//! `CytomicSVFCascadeQuadForm.h` and `CytomicSVFCascade.h`. Copyright 2019-2025 the Surge Synth
//! Team, GPL-3.0-or-later (upstream also offers `CytomicSVFCascade.h` under MIT terms in the
//! spirit of Andy Simper's SVF). See the upstream header for the derivation.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::config::FilterType;
use crate::local_bb::*;
use crate::tuning::TuningProvider;
use crate::unit::{FilterUnitFn, FilterUnitState};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `cytomic_cascade::Mode`.
pub mod mode {
    pub const LOWPASS: u8 = 0;
    pub const HIGHPASS: u8 = 1;
    pub const BANDPASS: u8 = 2;
    pub const NOTCH: u8 = 3;
    pub const PEAK: u8 = 4;
    pub const ALLPASS: u8 = 5;
}

/// Two critically damped cores, 1/(1+s)^4, hit -180 at s = j with loop gain 1/4.
const R_MAX: f32 = 4.0;
/// Resonance 0..1 maps to this fraction of self-oscillation.
const DRIVEN_RESONANCE_MAX: f64 = 1.25;
const LINEAR_RESONANCE_MAX: f64 = 0.99;

pub const CQ: usize = 0;
pub const CR: usize = 1;
pub const CINV: usize = 2;
pub const CGAIN: usize = 3;
pub const NCOEFF: usize = 4;

/// `detail::makeCoeffs<Driven>`: freq in Hz is the resonant peak; res is 0..1.
pub fn make_coeffs(driven: bool, freq: f64, res: f64, sr_inv: f64, out: &mut [f32]) {
    let g = (PI * clampd(freq * sr_inv, 5.0 * sr_inv, 0.49)).tan();
    let r = R_MAX as f64
        * if driven {
            clampd(res, 0.0, 1.0) * DRIVEN_RESONANCE_MAX
        } else {
            clampd(res, 0.0, LINEAR_RESONANCE_MAX)
        };
    let q = g / (1.0 + g);
    let q4 = q * q * q * q;
    out[CQ] = q as f32;
    out[CR] = r as f32;
    out[CINV] = (1.0 / (1.0 + r * q4)) as f32;
    out[CGAIN] = (1.0 + r) as f32;
}

/// `detail::advanceCoeffs`.
#[inline(always)]
pub fn advance_coeffs(c: &mut [f32], dc: &[f32]) {
    for i in 0..NCOEFF {
        c[i] += dc[i];
    }
}

/// `detail::step<M, Driven, Compensated>` for one lane. `ic1`/`ic2` are the two cores' states.
#[inline(always)]
pub fn step<const M: u8, const DRIVEN: bool, const COMP: bool>(
    c: &[f32],
    ic1: &mut [f32; 2],
    ic2: &mut [f32; 2],
    x: f32,
) -> f32 {
    use mode::*;
    let mut x = x;
    let q = c[CQ];
    let p = 1.0 - q;
    let a1 = p * p;
    let a2 = p * q;
    let a3 = q * q;
    let b = 1.0 - a3;
    let r = c[CR];

    // driven compensates ahead of the tanh so the gain cannot lift self-oscillation
    if COMP && DRIVEN {
        x *= c[CGAIN];
    }

    let sa = a2 * ic1[0] + b * ic2[0];
    let sb = a2 * ic1[1] + b * ic2[1];
    let st = a3 * sa + sb;
    let mut u = (x - r * st) * c[CINV];

    if DRIVEN {
        // solve u + r tanh(a3^2 u + St) = x by newton, seeded with the linear solution
        let gt = a3 * a3;
        let rgt = r * gt;
        for _ in 0..2 {
            let th = fasttanh_clamped(gt * u + st);
            let f = (u + r * th) - x;
            let fp = 1.0 + rgt * (1.0 - th * th);
            u -= f / fp;
        }
    }

    let v1a = a1 * ic1[0] + a2 * (u - ic2[0]);
    let v2a = a3 * u + sa;
    let v1b = a1 * ic1[1] + a2 * (v2a - ic2[1]);
    let v2b = a3 * v2a + sb;

    ic1[0] = (v1a + v1a) - ic1[0];
    ic2[0] = (v2a + v2a) - ic2[0];
    ic1[1] = (v1b + v1b) - ic1[1];
    ic2[1] = (v2b + v2b) - ic2[1];

    let mut out;
    if M == LOWPASS {
        out = v2b;
    } else {
        let hp2 = (v2a - (v1b + v1b)) - v2b;
        if M == HIGHPASS {
            out = ((u - 4.0 * v1a) - v2b) + (hp2 + hp2);
        } else if M == BANDPASS {
            out = 4.0 * hp2;
        } else if M == ALLPASS {
            out = (x - 8.0 * v1a) + 16.0 * hp2;
        } else {
            let mut cc = R_MAX - r;
            if DRIVEN {
                cc = max_ps(cc, 0.0);
            }
            let z = 0.5 * hp2 + 0.25 * v1a;
            out = x - cc * z;
            if M == PEAK {
                let g2 = c[CGAIN] + c[CGAIN];
                out -= g2 * v2b;
            }
        }
    }
    if COMP && !DRIVEN {
        out *= c[CGAIN];
    }
    out
}

/// `detail::rebuildCoeffsFromFreq` for one lane.
#[inline(always)]
pub fn rebuild_coeffs_from_freq(c: &mut [f32], freq: f32, sr_inv: f32) {
    let fnn = min_ps(max_ps(freq * sr_inv, 5.0 * sr_inv), 0.49);
    let g = fasttan(fnn * PI_F);
    let q = g / (1.0 + g);
    let q2 = q * q;
    c[CQ] = q;
    c[CINV] = 1.0 / (1.0 + c[CR] * (q2 * q2));
}

// ------------------------------------------------------------------------------------------------
// filter-unit form (CytomicSVFCascadeQuadForm.h). Subtypes are driven + 2 * compensated;
// compensation is lowpass only.
// ------------------------------------------------------------------------------------------------

pub fn make_coefficients_quadform<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    res: f32,
    subtype: i32,
    sample_rate_inv: f32,
    p: &P,
) {
    let mut lc = [0.0f32; N_CM_COEFFS];
    let hz = 440.0f32 * p.note_to_pitch_ignoring_tuning(freq);
    make_coeffs(
        subtype & 1 != 0,
        hz as f64,
        res as f64,
        sample_rate_inv as f64,
        &mut lc,
    );
    cm.from_direct(&lc);
}

/// `cytomic_cascade_quadform::process<M, Driven, Compensated>`: core states in R[0..2], R[2..4].
pub fn process<const M: u8, const DRIVEN: bool, const COMP: bool>(
    f: &mut FilterUnitState,
    input: f32,
) -> f32 {
    let (c, dc) = (&mut f.c, &f.dc);
    advance_coeffs(c, dc);
    let mut ic1 = [f.r[0], f.r[1]];
    let mut ic2 = [f.r[2], f.r[3]];
    let out = step::<M, DRIVEN, COMP>(&f.c, &mut ic1, &mut ic2, input);
    f.r[0] = ic1[0];
    f.r[1] = ic1[1];
    f.r[2] = ic2[0];
    f.r[3] = ic2[1];
    out
}

fn for_mode<const M: u8>(subtype: i32) -> Option<FilterUnitFn> {
    match subtype {
        0 => Some(process::<M, false, false>),
        1 => Some(process::<M, true, false>),
        2 if M == mode::LOWPASS => Some(process::<M, false, true>),
        3 if M == mode::LOWPASS => Some(process::<M, true, true>),
        _ => None,
    }
}

/// `processForSubtype<Mode>(subtype)` selected by filter type.
pub fn process_for_subtype(ty: FilterType, subtype: i32) -> Option<FilterUnitFn> {
    use mode::*;
    match ty {
        FilterType::CytomicCascadeLp => for_mode::<LOWPASS>(subtype),
        FilterType::CytomicCascadeHp => for_mode::<HIGHPASS>(subtype),
        FilterType::CytomicCascadeBp => for_mode::<BANDPASS>(subtype),
        FilterType::CytomicCascadeN => for_mode::<NOTCH>(subtype),
        FilterType::CytomicCascadePk => for_mode::<PEAK>(subtype),
        FilterType::CytomicCascadeAp => for_mode::<ALLPASS>(subtype),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------------
// standalone CytomicSVFCascade (mono or stereo)
// ------------------------------------------------------------------------------------------------

/// `sst::filters::CytomicSVFCascade<M, Driven, Compensated>` for up to two channels
/// (upstream lanes 0 and 1; lanes 2 and 3 are always zero there and are dropped here).
#[derive(Clone, Debug)]
pub struct CytomicSVFCascade<const M: u8, const DRIVEN: bool = false, const COMP: bool = false> {
    ic1: [[f32; 2]; 2],
    ic2: [[f32; 2]; 2],
    /// `c[ch][coeff]`.
    pub c: [[f32; NCOEFF]; 2],
    pub dc: [[f32; NCOEFF]; 2],
    sr_inv: f32,
    first_block: bool,
}

impl<const M: u8, const DRIVEN: bool, const COMP: bool> Default
    for CytomicSVFCascade<M, DRIVEN, COMP>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const M: u8, const DRIVEN: bool, const COMP: bool> CytomicSVFCascade<M, DRIVEN, COMP> {
    pub fn new() -> Self {
        CytomicSVFCascade {
            ic1: [[0.0; 2]; 2],
            ic2: [[0.0; 2]; 2],
            c: [[0.0; NCOEFF]; 2],
            dc: [[0.0; NCOEFF]; 2],
            sr_inv: 1.0 / 48000.0,
            first_block: true,
        }
    }

    /// Clear the integrator state.
    pub fn init(&mut self) {
        self.ic1 = [[0.0; 2]; 2];
        self.ic2 = [[0.0; 2]; 2];
    }

    pub fn set_coeff(&mut self, freq: f32, res: f32, sr_inv: f32) {
        self.sr_inv = sr_inv;
        let mut c = [0.0f32; NCOEFF];
        make_coeffs(DRIVEN, freq as f64, res as f64, sr_inv as f64, &mut c);
        self.c = [c, c];
    }

    pub fn set_coeff_stereo(
        &mut self,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
    ) {
        self.sr_inv = sr_inv;
        make_coeffs(
            DRIVEN,
            freq_l as f64,
            res_l as f64,
            sr_inv as f64,
            &mut self.c[0],
        );
        make_coeffs(
            DRIVEN,
            freq_r as f64,
            res_r as f64,
            sr_inv as f64,
            &mut self.c[1],
        );
    }

    pub fn set_coeff_for_block(&mut self, block_size: usize, freq: f32, res: f32, sr_inv: f32) {
        let prior = self.c;
        self.set_coeff(freq, res, sr_inv);
        self.ramp_from(block_size, prior);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_coeff_for_block_stereo(
        &mut self,
        block_size: usize,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
    ) {
        let prior = self.c;
        self.set_coeff_stereo(freq_l, freq_r, res_l, res_r, sr_inv);
        self.ramp_from(block_size, prior);
    }

    pub fn retain_coeff_for_block(&mut self) {
        self.dc = [[0.0; NCOEFF]; 2];
    }

    fn ramp_from(&mut self, block_size: usize, prior: [[f32; NCOEFF]; 2]) {
        let mut prior = prior;
        if self.first_block {
            prior = self.c;
            self.first_block = false;
        }
        let obs = 1.0f32 / block_size as f32;
        for ch in 0..2 {
            for i in 0..NCOEFF {
                self.dc[ch][i] = (self.c[ch][i] - prior[ch][i]) * obs;
                self.c[ch][i] = prior[ch][i];
            }
        }
    }

    #[inline]
    fn step_ch(&mut self, ch: usize, x: f32) -> f32 {
        let r = step::<M, DRIVEN, COMP>(&self.c[ch], &mut self.ic1[ch], &mut self.ic2[ch], x);
        let (c, dc) = (&mut self.c[ch], &self.dc[ch]);
        advance_coeffs(c, dc);
        r
    }

    /// `processBlockStep(float &L)` (channel 0 only; channel 1 coefficients stay put).
    pub fn process_block_step(&mut self, l: &mut f32) {
        *l = self.step_ch(0, *l);
        // upstream advances all lanes; keep channel 1 in step
        let (c, dc) = (&mut self.c[1], &self.dc[1]);
        advance_coeffs(c, dc);
    }

    /// `processBlockStep(float &L, float &R)`.
    pub fn process_block_step_stereo(&mut self, l: &mut f32, r: &mut f32) {
        *l = self.step_ch(0, *l);
        *r = self.step_ch(1, *r);
    }

    pub fn process_block(&mut self, input: &[f32], out: &mut [f32]) {
        for (o, i) in out.iter_mut().zip(input) {
            *o = *i;
            self.process_block_step(o);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        for k in 0..out_l.len().min(out_r.len()).min(in_l.len()).min(in_r.len()) {
            out_l[k] = in_l[k];
            out_r[k] = in_r[k];
            let (mut a, mut b) = (out_l[k], out_r[k]);
            self.process_block_step_stereo(&mut a, &mut b);
            out_l[k] = a;
            out_r[k] = b;
        }
    }

    #[inline]
    fn step_fm_ch(&mut self, ch: usize, x: f32, freq: f32) -> f32 {
        rebuild_coeffs_from_freq(&mut self.c[ch], freq, self.sr_inv);
        let r = step::<M, DRIVEN, COMP>(&self.c[ch], &mut self.ic1[ch], &mut self.ic2[ch], x);
        self.c[ch][CR] += self.dc[ch][CR];
        self.c[ch][CGAIN] += self.dc[ch][CGAIN];
        r
    }

    /// Audio-rate cutoff (`processBlockFM`, mono): `freq` is the per-sample cutoff in Hz.
    pub fn process_block_fm(&mut self, input: &[f32], freq: &[f32], out: &mut [f32]) {
        for k in 0..out.len().min(input.len()).min(freq.len()) {
            out[k] = self.step_fm_ch(0, input[k], freq[k]);
            // lane 1 runs with input 0 and freq 0 upstream; mirror its coefficient evolution
            let mut c1 = self.c[1];
            rebuild_coeffs_from_freq(&mut c1, 0.0, self.sr_inv);
            c1[CR] += self.dc[1][CR];
            c1[CGAIN] += self.dc[1][CGAIN];
            self.c[1] = c1;
        }
    }

    /// Audio-rate cutoff (`processBlockFM`, stereo).
    #[allow(clippy::too_many_arguments)]
    pub fn process_block_fm_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        freq_l: &[f32],
        freq_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let n = out_l
            .len()
            .min(out_r.len())
            .min(in_l.len())
            .min(in_r.len())
            .min(freq_l.len())
            .min(freq_r.len());
        for k in 0..n {
            out_l[k] = self.step_fm_ch(0, in_l[k], freq_l[k]);
            out_r[k] = self.step_fm_ch(1, in_r[k], freq_r[k]);
        }
    }
}
