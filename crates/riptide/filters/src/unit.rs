// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-voice filter unit: port of sst-filters `QuadFilterUnit.h` / `QuadFilterUnit_Impl.h`
//! (Copyright 2019-2025 the Surge Synth Team; the SVF/IIR/ladder/comb/S&H kernels originated in
//! Surge by Claes Johanson / Vember Audio), GPL-3.0-or-later.
//!
//! Upstream runs four voices in one SIMD register (`QuadFilterUnitState` holds `__m128` lanes).
//! Here a [`FilterUnitState`] is one lane: every kernel performs the identical per-lane float
//! arithmetic, in the same order, on scalars.

use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::coeff::{FilterCoefficientMaker, MAX_FB_COMB, MAX_FB_COMB_EXTENDED, N_CM_COEFFS};
use crate::config::{st, FilterType, EXTENDED_COMB};
use crate::local_bb::*;
use crate::models;
use crate::tuning::TuningProvider;

/// `n_filter_registers`.
pub const N_FILTER_REGISTERS: usize = 16;

/// One voice lane of `QuadFilterUnitState`, plus that voice's comb delay line (Surge keeps the
/// delay lines next to the unit states in `QuadFilterChainState::DB`).
#[derive(Clone, Debug)]
pub struct FilterUnitState {
    /// Filter coefficients (advanced by `dc` inside the kernels).
    pub c: [f32; N_CM_COEFFS],
    /// Per-sample coefficient deltas.
    pub dc: [f32; N_CM_COEFFS],
    /// Filter registers.
    pub r: [f32; N_FILTER_REGISTERS],
    /// Voice active (upstream: lane mask). Inactive lanes skip comb I/O and OB-Xd atan damping.
    pub active: bool,
    /// Comb write position.
    pub wp: i32,
    /// Comb delay line: `MAX_FB_COMB + FIRIPOL_N` floats (or the extended size, or empty).
    /// A comb kernel whose delay does not fit reads silence and writes nothing.
    pub db: Vec<f32>,
    pub sample_rate: f32,
    pub sample_rate_inv: f32,
}

impl Default for FilterUnitState {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterUnitState {
    /// A state with the standard comb delay (`MAX_FB_COMB + FIRIPOL_N`), allocated here.
    pub fn new() -> Self {
        Self::with_delay_len(MAX_FB_COMB + FIRIPOL_N)
    }
    /// A state whose delay also fits the extended comb (`EXTENDED_COMB` subtypes).
    pub fn new_extended() -> Self {
        Self::with_delay_len(MAX_FB_COMB_EXTENDED + FIRIPOL_N)
    }
    /// A state with `n` floats of delay (0: comb types are silent).
    pub fn with_delay_len(n: usize) -> Self {
        FilterUnitState {
            c: [0.0; N_CM_COEFFS],
            dc: [0.0; N_CM_COEFFS],
            r: [0.0; N_FILTER_REGISTERS],
            active: true,
            wp: 0,
            db: vec![0.0; n],
            sample_rate: 48000.0,
            sample_rate_inv: 1.0 / 48000.0,
        }
    }

    /// Zero registers, coefficients, write position and delay line (Surge memsets `FBP.FU[u]`
    /// and `FBP.Delay[u]` on a type or subtype change). Does not allocate.
    pub fn clear(&mut self) {
        self.c = [0.0; N_CM_COEFFS];
        self.dc = [0.0; N_CM_COEFFS];
        self.r = [0.0; N_FILTER_REGISTERS];
        self.wp = 0;
        self.db.iter_mut().for_each(|v| *v = 0.0);
    }
}

/// `FilterUnitQFPtr` for one voice.
pub type FilterUnitFn = fn(&mut FilterUnitState, f32) -> f32;

// ------------------------------------------------------------------------------------------------
// state variable filters
// ------------------------------------------------------------------------------------------------

#[inline(always)]
fn svf_clip_update(f: &mut FilterUnitState, b: f32) {
    f.c[2] += f.dc[2];
    f.r[2] = max_ps(0.1, 1.0 - f.c[2] * (b * b));
}

/// `SVFLP12Aquad`.
pub fn svf_lp12a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0]; // F1
    f.c[1] += f.dc[1]; // Q1

    let l = f.r[1] + f.c[0] * f.r[0];
    let h = (input - l) - f.c[1] * f.r[0];
    let b = f.r[0] + f.c[0] * h;

    let l2 = l + f.c[0] * b;
    let h2 = (input - l2) - f.c[1] * b;
    let b2 = b + f.c[0] * h2;

    f.r[0] = b2 * f.r[2];
    f.r[1] = l2 * f.r[2];

    svf_clip_update(f, b);

    f.c[3] += f.dc[3]; // Gain
    l2 * f.c[3]
}

/// `SVFHP12Aquad`.
pub fn svf_hp12a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];

    let l = f.r[1] + f.c[0] * f.r[0];
    let h = (input - l) - f.c[1] * f.r[0];
    let b = f.r[0] + f.c[0] * h;

    let l2 = l + f.c[0] * b;
    let h2 = (input - l2) - f.c[1] * b;
    let b2 = b + f.c[0] * h2;

    f.r[0] = b2 * f.r[2];
    f.r[1] = l2 * f.r[2];

    svf_clip_update(f, b);

    f.c[3] += f.dc[3];
    h2 * f.c[3]
}

/// `SVFBP12Aquad`.
pub fn svf_bp12a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];

    let l = f.r[1] + f.c[0] * f.r[0];
    let h = (input - l) - f.c[1] * f.r[0];
    let b = f.r[0] + f.c[0] * h;

    let l2 = l + f.c[0] * b;
    let h2 = (input - l2) - f.c[1] * b;
    let b2 = b + f.c[0] * h2;

    f.r[0] = b2 * f.r[2];
    f.r[1] = l2 * f.r[2];

    svf_clip_update(f, b);

    f.c[3] += f.dc[3];
    b2 * f.c[3]
}

/// Two SVF iterations on registers (rb, rl) driven by `input`; returns (L, H, B) of the
/// second iteration after writing back the registers scaled by R[2].
#[inline(always)]
fn svf_stage(f: &mut FilterUnitState, input: f32, rb: usize, rl: usize) -> (f32, f32, f32) {
    let mut l = f.r[rl] + f.c[0] * f.r[rb];
    let mut h = (input - l) - f.c[1] * f.r[rb];
    let mut b = f.r[rb] + f.c[0] * h;

    l += f.c[0] * b;
    h = (input - l) - f.c[1] * b;
    b += f.c[0] * h;

    f.r[rb] = b * f.r[2];
    f.r[rl] = l * f.r[2];
    (l, h, b)
}

/// `SVFLP24Aquad`.
pub fn svf_lp24a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    let (l, _, _) = svf_stage(f, input, 0, 1);
    let (l, _, b) = svf_stage(f, l, 3, 4);
    svf_clip_update(f, b);
    f.c[3] += f.dc[3];
    l * f.c[3]
}

/// `SVFHP24Aquad`.
pub fn svf_hp24a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    let (_, h, _) = svf_stage(f, input, 0, 1);
    let (_, h, b) = svf_stage(f, h, 3, 4);
    svf_clip_update(f, b);
    f.c[3] += f.dc[3];
    h * f.c[3]
}

/// `SVFBP24Aquad`.
pub fn svf_bp24a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    let (_, _, b) = svf_stage(f, input, 0, 1);
    let (_, _, b) = svf_stage(f, b, 3, 4);
    svf_clip_update(f, b);
    f.c[3] += f.dc[3];
    b * f.c[3]
}

// ------------------------------------------------------------------------------------------------
// IIR biquads (normalized lattice, coupled form)
// ------------------------------------------------------------------------------------------------

/// `IIR12Aquad` (normalized lattice, no clipping; not used by the dispatcher upstream either).
pub fn iir12a(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[1] += f.dc[1]; // K2
    f.c[3] += f.dc[3]; // Q2
    let f2 = f.c[3] * input - f.c[1] * f.r[1];
    let g2 = f.c[1] * input + f.c[3] * f.r[1];

    f.c[0] += f.dc[0]; // K1
    f.c[2] += f.dc[2]; // Q1
    let f1 = f.c[2] * f2 - f.c[0] * f.r[0];
    let g1 = f.c[0] * f2 + f.c[2] * f.r[0];

    f.c[4] += f.dc[4];
    f.c[5] += f.dc[5];
    f.c[6] += f.dc[6];
    let y = (f.c[6] * g2 + f.c[5] * g1) + f.c[4] * f1;

    f.r[0] = f1;
    f.r[1] = g1;
    y
}

/// `IIR12Bquad` (normalized lattice with clip gain).
pub fn iir12b(f: &mut FilterUnitState, input: f32) -> f32 {
    let f2 = f.c[3] * input - f.c[1] * f.r[1]; // Q2*in - K2*R1
    f.c[1] += f.dc[1];
    f.c[3] += f.dc[3];
    let g2 = f.c[1] * input + f.c[3] * f.r[1]; // K2*in + Q2*R1

    let f1 = f.c[2] * f2 - f.c[0] * f.r[0]; // Q1*f2 - K1*R0
    f.c[0] += f.dc[0];
    f.c[2] += f.dc[2];
    let g1 = f.c[0] * f2 + f.c[2] * f.r[0]; // K1*f2 + Q1*R0

    f.c[4] += f.dc[4];
    f.c[5] += f.dc[5];
    f.c[6] += f.dc[6];
    let y = (f.c[6] * g2 + f.c[5] * g1) + f.c[4] * f1;

    f.r[0] = f1 * f.r[2];
    f.r[1] = g1 * f.r[2];

    f.c[7] += f.dc[7]; // Clipgain
    f.r[2] = max_ps(0.1, 1.0 - f.c[7] * (y * y));
    y
}

/// `IIR12WDFquad`.
pub fn iir12_wdf(f: &mut FilterUnitState, input: f32) -> f32 {
    for i in 0..7 {
        f.c[i] += f.dc[i];
    }
    let y = (f.c[4] * f.r[0] + f.c[6] * input) + f.c[5] * f.r[1];
    let t = input + (f.c[2] * f.r[0] + f.c[3] * f.r[1]);

    let s1 = t * f.c[0] + f.r[0];
    let s2 = 0.0 - (t * f.c[1] + f.r[1]);

    f.r[0] = s1 * f.r[2];
    f.r[1] = s2 * f.r[2];

    f.c[7] += f.dc[7];
    f.r[2] = max_ps(0.1, 1.0 - f.c[7] * (y * y));
    y
}

#[inline(always)]
fn cf_advance(f: &mut FilterUnitState) {
    f.c[0] += f.dc[0]; // ar
    f.c[1] += f.dc[1]; // ai
    f.c[2] += f.dc[2]; // b1
    f.c[4] += f.dc[4]; // c1
    f.c[5] += f.dc[5]; // c2
    f.c[6] += f.dc[6]; // d
}

/// `IIR12CFCquad`: state-space with clip gain (2nd order, limit within register).
pub fn iir12_cfc(f: &mut FilterUnitState, input: f32) -> f32 {
    cf_advance(f);
    // y(i) = c1.*s(1) + c2.*s(2) + d.*x(i);
    // s1 = ar.*s(1) - ai.*s(2) + x(i);
    // s2 = ai.*s(1) + ar.*s(2);
    let y = (f.c[4] * f.r[0] + f.c[6] * input) + f.c[5] * f.r[1];
    let s1 = input * f.c[2] + (f.c[0] * f.r[0] - f.c[1] * f.r[1]);
    let s2 = f.c[1] * f.r[0] + f.c[0] * f.r[1];

    f.r[0] = s1 * f.r[2];
    f.r[1] = s2 * f.r[2];

    f.c[7] += f.dc[7];
    f.r[2] = max_ps(0.1, 1.0 - f.c[7] * (y * y));
    y
}

/// The `rsqrt_ps` limiter of the CFL kernels. Upstream uses the ~12 bit hardware estimate;
/// this uses the exact reciprocal square root.
#[inline(always)]
fn cfl_limiter(f: &mut FilterUnitState, y: f32) {
    let m = 1.0 / max_ps(1.0, 2.0 * fabs(y)).sqrt();
    f.r[2] = f.r[2] * 0.999 + m * 0.001;
}

/// `IIR12CFLquad`: state-space with softer limiter.
pub fn iir12_cfl(f: &mut FilterUnitState, input: f32) -> f32 {
    cf_advance(f);
    let y = (f.c[4] * f.r[0] + f.c[6] * input) + f.c[5] * f.r[1];
    let ar = f.c[0] * f.r[2];
    let ai = f.c[1] * f.r[2];
    let s1 = input * f.c[2] + (ar * f.r[0] - ai * f.r[1]);
    let s2 = ai * f.r[0] + ar * f.r[1];
    f.r[0] = s1;
    f.r[1] = s2;
    cfl_limiter(f, y);
    y
}

/// `IIR24CFCquad`.
pub fn iir24_cfc(f: &mut FilterUnitState, input: f32) -> f32 {
    cf_advance(f);
    let y = (f.c[4] * f.r[0] + f.c[6] * input) + f.c[5] * f.r[1];
    let s1 = input * f.c[2] + (f.c[0] * f.r[0] - f.c[1] * f.r[1]);
    let s2 = f.c[1] * f.r[0] + f.c[0] * f.r[1];
    f.r[0] = s1 * f.r[2];
    f.r[1] = s2 * f.r[2];

    let y2 = (f.c[4] * f.r[3] + f.c[6] * y) + f.c[5] * f.r[4];
    let s3 = y * f.c[2] + (f.c[0] * f.r[3] - f.c[1] * f.r[4]);
    let s4 = f.c[1] * f.r[3] + f.c[0] * f.r[4];
    f.r[3] = s3 * f.r[2];
    f.r[4] = s4 * f.r[2];

    f.c[7] += f.dc[7];
    f.r[2] = max_ps(0.1, 1.0 - f.c[7] * (y2 * y2));
    y2
}

/// `IIR24CFLquad`.
pub fn iir24_cfl(f: &mut FilterUnitState, input: f32) -> f32 {
    cf_advance(f);
    let ar = f.c[0] * f.r[2];
    let ai = f.c[1] * f.r[2];

    let y = (f.c[4] * f.r[0] + f.c[6] * input) + f.c[5] * f.r[1];
    let s1 = input * f.c[2] + (ar * f.r[0] - ai * f.r[1]);
    let s2 = ai * f.r[0] + ar * f.r[1];
    f.r[0] = s1;
    f.r[1] = s2;

    let y2 = (f.c[4] * f.r[3] + f.c[6] * y) + f.c[5] * f.r[4];
    let s3 = y * f.c[2] + (ar * f.r[3] - ai * f.r[4]);
    let s4 = ai * f.r[3] + ar * f.r[4];
    f.r[3] = s3;
    f.r[4] = s4;

    cfl_limiter(f, y2);
    y2
}

/// `IIR24Bquad`.
pub fn iir24b(f: &mut FilterUnitState, input: f32) -> f32 {
    for i in [1usize, 3, 0, 2, 4, 5, 6] {
        f.c[i] += f.dc[i];
    }

    let mut f2 = f.c[3] * input - f.c[1] * f.r[1];
    let mut g2 = f.c[1] * input + f.c[3] * f.r[1];
    let mut f1 = f.c[2] * f2 - f.c[0] * f.r[0];
    let mut g1 = f.c[0] * f2 + f.c[2] * f.r[0];
    f.r[0] = f1 * f.r[4];
    f.r[1] = g1 * f.r[4];
    let y1 = (f.c[6] * g2 + f.c[5] * g1) + f.c[4] * f1;

    f2 = f.c[3] * y1 - f.c[1] * f.r[3];
    g2 = f.c[1] * y1 + f.c[3] * f.r[3];
    f1 = f.c[2] * f2 - f.c[0] * f.r[2];
    g1 = f.c[0] * f2 + f.c[2] * f.r[2];
    f.r[2] = f1 * f.r[4];
    f.r[3] = g1 * f.r[4];
    let y2 = (f.c[6] * g2 + f.c[5] * g1) + f.c[4] * f1;

    f.c[7] += f.dc[7];
    f.r[4] = max_ps(0.1, 1.0 - f.c[7] * (y2 * y2));
    y2
}

// ------------------------------------------------------------------------------------------------
// legacy ladder, S&H, comb
// ------------------------------------------------------------------------------------------------

#[inline(always)]
fn lpmoog_core(f: &mut FilterUnitState, input: f32) {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    f.c[2] += f.dc[2];

    f.r[0] = softclip8(f.r[0] + f.c[1] * ((input * f.c[0] - f.c[2] * (f.r[3] + f.r[4])) - f.r[0]));
    f.r[1] += f.c[1] * (f.r[0] - f.r[1]);
    f.r[2] += f.c[1] * (f.r[1] - f.r[2]);
    f.r[4] = f.r[3];
    f.r[3] += f.c[1] * (f.r[2] - f.r[3]);
}

/// `LPMOOGquad<st_lpmoog_6dB>`.
pub fn lpmoog_6db(f: &mut FilterUnitState, x: f32) -> f32 {
    lpmoog_core(f, x);
    f.r[0]
}
/// `LPMOOGquad<st_lpmoog_12dB>`.
pub fn lpmoog_12db(f: &mut FilterUnitState, x: f32) -> f32 {
    lpmoog_core(f, x);
    f.r[1]
}
/// `LPMOOGquad<st_lpmoog_18dB>`.
pub fn lpmoog_18db(f: &mut FilterUnitState, x: f32) -> f32 {
    lpmoog_core(f, x);
    f.r[2]
}
/// `LPMOOGquad<st_lpmoog_24dB>`.
pub fn lpmoog_24db(f: &mut FilterUnitState, x: f32) -> f32 {
    lpmoog_core(f, x);
    f.r[3]
}

/// `SNHquad`.
pub fn snh(f: &mut FilterUnitState, input: f32) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    f.r[0] += f.c[0];
    if f.r[0] > 0.0 {
        f.r[1] = softclip(input - f.c[1] * f.r[1]);
        f.r[0] += -1.0;
    }
    f.r[1]
}

/// `COMBquad_SSE2<COMB_SIZE, morph>`.
#[inline(always)]
fn comb_core<const COMB_SIZE: usize, const MORPH: bool>(
    f: &mut FilterUnitState,
    input: f32,
) -> f32 {
    f.c[0] += f.dc[0];
    f.c[1] += f.dc[1];
    if MORPH {
        f.c[2] += f.dc[2];
        f.c[3] += f.dc[3];
    }

    let a = f.c[0] * 256.0;
    let e = cvtps_epi32(a);
    let dti = ((e as u32) >> 8) as i32;
    let mut sei = 0xff - (e & 0xff);
    let mut dbread = 0.0f32;
    let io = f.active && f.db.len() >= COMB_SIZE + FIRIPOL_N;

    if io {
        let db = &f.db;
        let rp = (f.wp.wrapping_sub(dti).wrapping_sub(FIROFFSET) & (COMB_SIZE as i32 - 1)) as usize;
        // SINC interpolation (12 samples)
        sei *= (FIRIPOL_N << 1) as i32;
        let st = &global_sinc_table().sinctable;
        let se = sei as usize;
        let mut o = [0.0f32; 4];
        for j in 0..4 {
            o[j] = db[rp + j] * st[se + j];
        }
        for j in 0..4 {
            o[j] += db[rp + 4 + j] * st[se + 4 + j];
        }
        for j in 0..4 {
            o[j] += db[rp + 8 + j] * st[se + 8 + j];
        }
        // sum_ps_to_ss: (o0 + o2) + (o1 + o3)
        dbread = (o[0] + o[2]) + (o[1] + o[3]);
    }

    let d = softclip(input + dbread * f.c[1]);

    if io {
        let db = &mut f.db;
        // Write to delaybuffer (with "anti-wrapping")
        let wp = f.wp as usize;
        db[wp] = d;
        if f.wp < FIRIPOL_N as i32 {
            db[wp + COMB_SIZE] = d;
        }
        f.wp = (f.wp + 1) & (COMB_SIZE as i32 - 1);
    }
    f.c[3] * dbread + f.c[2] * input
}

pub fn comb_std(f: &mut FilterUnitState, x: f32) -> f32 {
    comb_core::<MAX_FB_COMB, false>(f, x)
}
pub fn comb_std_morph(f: &mut FilterUnitState, x: f32) -> f32 {
    comb_core::<MAX_FB_COMB, true>(f, x)
}
pub fn comb_ext(f: &mut FilterUnitState, x: f32) -> f32 {
    comb_core::<MAX_FB_COMB_EXTENDED, false>(f, x)
}
pub fn comb_ext_morph(f: &mut FilterUnitState, x: f32) -> f32 {
    comb_core::<MAX_FB_COMB_EXTENDED, true>(f, x)
}

// ------------------------------------------------------------------------------------------------
// dispatch
// ------------------------------------------------------------------------------------------------

// `ScaleQFPtr<scaleTimes1000, F>` instances. Upstream writes two of the scales with a leading
// zero (`0700`, `0400`), which C++ reads as octal: 448 and 256. Kept as upstream behaves.
fn rk_scaled(f: &mut FilterUnitState, x: f32) -> f32 {
    models::vintage_ladders::rk::process(f, x) * (1994.0f32 / 1000.0f32)
}
fn k35_lp_scaled(f: &mut FilterUnitState, x: f32) -> f32 {
    models::k35::process_lp(f, x) * (448.0f32 / 1000.0f32)
}
fn cutoffwarp_ojd3_scaled(f: &mut FilterUnitState, x: f32) -> f32 {
    models::cutoff_warp::process::<3, { models::cutoff_warp::OJD }>(f, x) * (256.0f32 / 1000.0f32)
}
fn resonancewarp_tanh4_scaled(f: &mut FilterUnitState, x: f32) -> f32 {
    models::resonance_warp::process::<4, { models::resonance_warp::TANH }>(f, x)
        * (1584.0f32 / 1000.0f32)
}

/// `GetQFPtrFilterUnit(type, subtype)`: the kernel for a type/subtype, `None` for Off or an
/// invalid subtype.
pub fn get_filter_unit(ty: FilterType, subtype: i32) -> Option<FilterUnitFn> {
    get_compensated_filter_unit(ty, subtype, false)
}

/// `GetCompensatedQFPtrFilterUnit<Compensated>(type, subtype)`. The compensated variants scale a
/// few models (vintage ladder type 1, K35 LP moderate, cutoff warp OJD 3, res warp tanh 4).
pub fn get_compensated_filter_unit(
    ty: FilterType,
    subtype: i32,
    compensated: bool,
) -> Option<FilterUnitFn> {
    use models::*;
    use FilterType::*;
    let f: FilterUnitFn = match ty {
        // upstream lp12 has no `break` and falls into the lp24 switch for unknown subtypes
        Lp12 if subtype == st::Standard => svf_lp12a,
        Lp12 if subtype == st::Driven => iir12_cfc,
        Lp12 if subtype == st::Clean => iir12b,
        Lp12 | Lp24 => match subtype {
            st::Standard => svf_lp24a,
            st::Driven => iir24_cfc,
            st::Clean => iir24b,
            _ => return Option::None,
        },
        Hp12 => match subtype {
            st::Standard => svf_hp12a,
            st::Driven => iir12_cfc,
            st::Clean => iir12b,
            _ => return Option::None,
        },
        Hp24 => match subtype {
            st::Standard => svf_hp24a,
            st::Driven => iir24_cfc,
            st::Clean => iir24b,
            _ => return Option::None,
        },
        Bp12 => match subtype {
            st::Standard => svf_bp12a,
            st::Driven | st::bp12_LegacyDriven => iir12_cfc,
            st::Clean | st::bp12_LegacyClean => iir12b,
            _ => return Option::None,
        },
        Bp24 => match subtype {
            st::Standard => svf_bp24a,
            st::Driven => iir24_cfc,
            st::Clean => iir24b,
            _ => return Option::None,
        },
        Notch12 => iir12b,
        Notch24 => iir24b,
        Apf => iir12b,
        LpMoog => match subtype {
            st::lpmoog_6dB => lpmoog_6db,
            st::lpmoog_12dB => lpmoog_12db,
            st::lpmoog_18dB => lpmoog_18db,
            st::lpmoog_24dB => lpmoog_24db,
            _ => return Option::None,
        },
        SNH => snh,
        CombPos | CombNeg => {
            let cont = subtype == st::comb_continuous_neg
                || subtype == st::comb_continuous_pos
                || subtype == st::comb_continuous_posneg;
            match (subtype & EXTENDED_COMB != 0, cont) {
                (true, true) => comb_ext_morph,
                (true, false) => comb_ext,
                (false, true) => comb_std_morph,
                (false, false) => comb_std,
            }
        }
        VintageLadder => match subtype {
            st::vintage_type1 | st::vintage_type1_compensated => {
                if compensated {
                    rk_scaled
                } else {
                    vintage_ladders::rk::process
                }
            }
            st::vintage_type2 | st::vintage_type2_compensated => vintage_ladders::huov::process,
            st::vintage_type3 | st::vintage_type3_compensated => vintage_ladders::huov2010::process,
            _ => return Option::None,
        },
        // All the differences are in subtype wrangling in the coefficient maker
        ObxdTwoPoleLp | ObxdTwoPoleHp | ObxdTwoPoleBp | ObxdTwoPoleN => obxd::process_2_pole,
        ObxdFourPole => {
            use obxd::mode::*;
            match subtype {
                st::obxd4pole_6dB => obxd::process_4_pole::<LP6>,
                st::obxd4pole_12dB => obxd::process_4_pole::<LP12>,
                st::obxd4pole_18dB => obxd::process_4_pole::<LP18>,
                st::obxd4pole_24dB => obxd::process_4_pole::<LP24>,
                st::obxd4pole_broken24dB => obxd::process_4_pole::<LP24_BROKEN>,
                st::obxd4pole_morph => obxd::process_4_pole::<MORPH>,
                _ => return Option::None,
            }
        }
        ObxdXpander => {
            use obxd::mode::*;
            match subtype {
                st::obxdxpander_lp1 => obxd::process_4_pole::<LP6>,
                st::obxdxpander_lp2 => obxd::process_4_pole::<LP12>,
                st::obxdxpander_lp3 => obxd::process_4_pole::<LP18>,
                st::obxdxpander_lp4 => obxd::process_4_pole::<LP24>,
                st::obxdxpander_hp1 => obxd::process_4_pole::<XPANDER_HP1>,
                st::obxdxpander_hp2 => obxd::process_4_pole::<XPANDER_HP2>,
                st::obxdxpander_hp3 => obxd::process_4_pole::<XPANDER_HP3>,
                st::obxdxpander_bp4 => obxd::process_4_pole::<XPANDER_BP4>,
                st::obxdxpander_bp2 => obxd::process_4_pole::<XPANDER_BP2>,
                st::obxdxpander_n2 => obxd::process_4_pole::<XPANDER_N2>,
                st::obxdxpander_ph3 => obxd::process_4_pole::<XPANDER_PH3>,
                st::obxdxpander_hp2lp1 => obxd::process_4_pole::<XPANDER_HP2LP1>,
                st::obxdxpander_hp3lp1 => obxd::process_4_pole::<XPANDER_HP3LP1>,
                st::obxdxpander_n2lp1 => obxd::process_4_pole::<XPANDER_N2LP1>,
                st::obxdxpander_ph3lp1 => obxd::process_4_pole::<XPANDER_PH3LP1>,
                _ => return Option::None,
            }
        }
        K35Lp => {
            if compensated && subtype == 2 {
                k35_lp_scaled
            } else {
                k35::process_lp
            }
        }
        K35Hp => k35::process_hp,
        Diode => match subtype {
            st::diode_6dB => diode_ladder::process::<0>,
            st::diode_12dB => diode_ladder::process::<1>,
            st::diode_18dB => diode_ladder::process::<2>,
            st::diode_24dB => diode_ladder::process::<3>,
            _ => return Option::None,
        },
        CutoffWarpLp | CutoffWarpHp | CutoffWarpN | CutoffWarpBp | CutoffWarpAp => {
            use cutoff_warp::{process, OJD, SOFTCLIP, TANH};
            match subtype {
                st::cutoffwarp_tanh1 => process::<1, TANH>,
                st::cutoffwarp_tanh2 => process::<2, TANH>,
                st::cutoffwarp_tanh3 => process::<3, TANH>,
                st::cutoffwarp_tanh4 => process::<4, TANH>,
                st::cutoffwarp_softclip1 => process::<1, SOFTCLIP>,
                st::cutoffwarp_softclip2 => process::<2, SOFTCLIP>,
                st::cutoffwarp_softclip3 => process::<3, SOFTCLIP>,
                st::cutoffwarp_softclip4 => process::<4, SOFTCLIP>,
                st::cutoffwarp_ojd1 => process::<1, OJD>,
                st::cutoffwarp_ojd2 => process::<2, OJD>,
                st::cutoffwarp_ojd3 => {
                    if compensated {
                        cutoffwarp_ojd3_scaled
                    } else {
                        process::<3, OJD>
                    }
                }
                st::cutoffwarp_ojd4 => process::<4, OJD>,
                _ => return Option::None,
            }
        }
        ResonanceWarpLp | ResonanceWarpHp | ResonanceWarpN | ResonanceWarpBp | ResonanceWarpAp => {
            use resonance_warp::{process, SOFTCLIP, TANH};
            match subtype {
                st::resonancewarp_tanh1 => process::<1, TANH>,
                st::resonancewarp_tanh2 => process::<2, TANH>,
                st::resonancewarp_tanh3 => process::<3, TANH>,
                st::resonancewarp_tanh4 => {
                    if compensated {
                        resonancewarp_tanh4_scaled
                    } else {
                        process::<4, TANH>
                    }
                }
                st::resonancewarp_softclip1 => process::<1, SOFTCLIP>,
                st::resonancewarp_softclip2 => process::<2, SOFTCLIP>,
                st::resonancewarp_softclip3 => process::<3, SOFTCLIP>,
                st::resonancewarp_softclip4 => process::<4, SOFTCLIP>,
                _ => return Option::None,
            }
        }
        TriPole => match subtype {
            0 => tripole::process::<0>,
            1 => tripole::process::<1>,
            2 => tripole::process::<2>,
            3 => tripole::process::<3>,
            4 => tripole::process::<4>,
            5 => tripole::process::<5>,
            6 => tripole::process::<6>,
            7 => tripole::process::<7>,
            8 => tripole::process::<8>,
            9 => tripole::process::<9>,
            10 => tripole::process::<10>,
            11 => tripole::process::<11>,
            _ => return Option::None,
        },
        CytomicSvf => {
            if subtype == st::cytomic_lp {
                cytomic_quadform::cytomic_quad::<true>
            } else {
                cytomic_quadform::cytomic_quad::<false>
            }
        }
        CytomicCascadeLp | CytomicCascadeHp | CytomicCascadeBp | CytomicCascadeN
        | CytomicCascadePk | CytomicCascadeAp => {
            return cytomic_cascade::process_for_subtype(ty, subtype)
        }
        None => return Option::None,
    };
    Some(f)
}

// ------------------------------------------------------------------------------------------------
// FilterUnit: a convenience owner for one filter slot of one voice
// ------------------------------------------------------------------------------------------------

/// One filter slot of one voice: a coefficient maker plus one or two channel states (stereo
/// filter configurations run the same coefficients on two states, like Surge's `FU[u]` and
/// `FU[u + 2]`). Optional: the engine may drive [`FilterCoefficientMaker`],
/// [`FilterUnitState`] and [`get_filter_unit`] directly instead.
pub struct FilterUnit {
    pub cm: FilterCoefficientMaker,
    pub state: [FilterUnitState; 2],
    ty: FilterType,
    subtype: i32,
    compensated: bool,
    func: Option<FilterUnitFn>,
}

impl FilterUnit {
    /// A unit for the synth's filter bank (comb delay of `MAX_FB_COMB`). Allocates here only.
    pub fn new(sample_rate: f32, block_size: i32) -> Self {
        Self::from_states(
            sample_rate,
            block_size,
            FilterUnitState::new(),
            FilterUnitState::new(),
        )
    }

    /// A unit whose delay lines also fit the extended comb (`EXTENDED_COMB` subtypes).
    pub fn new_extended(sample_rate: f32, block_size: i32) -> Self {
        Self::from_states(
            sample_rate,
            block_size,
            FilterUnitState::new_extended(),
            FilterUnitState::new_extended(),
        )
    }

    fn from_states(
        sample_rate: f32,
        block_size: i32,
        a: FilterUnitState,
        b: FilterUnitState,
    ) -> Self {
        let mut s = FilterUnit {
            cm: FilterCoefficientMaker::new(),
            state: [a, b],
            ty: FilterType::None,
            subtype: 0,
            compensated: false,
            func: Option::None,
        };
        s.set_sample_rate(sample_rate, block_size);
        s
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32, block_size: i32) {
        self.cm
            .set_sample_rate_and_block_size(sample_rate, block_size);
        for st in self.state.iter_mut() {
            st.sample_rate = sample_rate;
            st.sample_rate_inv = 1.0 / sample_rate;
        }
    }

    /// Select the model. On a change of type or subtype the registers, delay lines and
    /// coefficient maker are reset, as Surge does when a voice sees a new filter type.
    pub fn set_type(&mut self, ty: FilterType, subtype: i32) {
        self.set_type_compensated(ty, subtype, false);
    }

    pub fn set_type_compensated(&mut self, ty: FilterType, subtype: i32, compensated: bool) {
        if ty != self.ty || subtype != self.subtype || compensated != self.compensated {
            self.ty = ty;
            self.subtype = subtype;
            self.compensated = compensated;
            self.func = get_compensated_filter_unit(ty, subtype, compensated);
            self.reset();
        }
    }

    #[inline]
    pub fn filter_type(&self) -> FilterType {
        self.ty
    }
    #[inline]
    pub fn subtype(&self) -> i32 {
        self.subtype
    }
    /// True when the current type has a kernel.
    #[inline]
    pub fn is_active(&self) -> bool {
        self.func.is_some()
    }

    /// Zero registers, delay lines and coefficients; the next block snaps its coefficients.
    pub fn reset(&mut self) {
        for st in self.state.iter_mut() {
            st.clear();
        }
        self.cm.reset();
    }

    /// Start a block: `MakeCoeffs` then `updateState` for both channel states.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_block<P: TuningProvider + ?Sized>(
        &mut self,
        provider: &P,
        cutoff: f32,
        resonance: f32,
        tuning_adjusted: bool,
        extra: f32,
        extra2: f32,
        extra3: f32,
    ) {
        if self.func.is_none() {
            return;
        }
        self.cm.make_coeffs(
            cutoff,
            resonance,
            self.ty,
            self.subtype,
            provider,
            tuning_adjusted,
            extra,
            extra2,
            extra3,
        );
        for st in self.state.iter_mut() {
            self.cm.update_state(st);
        }
    }

    /// Process one sample on channel `ch` (0 or 1); passes the input through when off.
    #[inline]
    pub fn process(&mut self, ch: usize, x: f32) -> f32 {
        match self.func {
            Some(f) => f(&mut self.state[ch], x),
            Option::None => x,
        }
    }

    /// Process a buffer in place on channel `ch`.
    pub fn process_block(&mut self, ch: usize, data: &mut [f32]) {
        if let Some(f) = self.func {
            let st = &mut self.state[ch];
            for v in data.iter_mut() {
                *v = f(st, *v);
            }
        }
    }

    /// End a block: read the ramped coefficients back from channel 0 (`GetQFB`).
    pub fn end_block(&mut self) {
        if self.func.is_some() {
            self.cm.update_coefficients(&self.state[0]);
        }
    }

    /// The kernel currently selected.
    pub fn kernel(&self) -> Option<FilterUnitFn> {
        self.func
    }
}
