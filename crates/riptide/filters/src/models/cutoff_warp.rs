// SPDX-License-Identifier: GPL-3.0-or-later
//! Cutoff warp filters (nonlinear-feedback biquads): port of sst-filters `CutoffWarp.h`, an
//! adaptation of Jatin Chowdhury's NLFeedback filter
//! (<https://ccrma.stanford.edu/~jatin/ComplexNonlinearities/NLFeedback.html>) with RBJ cookbook
//! coefficients. sst-filters: Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::config::FilterType;
use crate::local_bb::*;
use crate::tuning::{TuningProvider, MIDI_0_FREQ};
use crate::unit::FilterUnitState;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub(crate) fn clamped_frequency<P: TuningProvider + ?Sized>(
    pitch: f32,
    sample_rate: f32,
    p: &P,
) -> f32 {
    let freq = p.note_to_pitch_ignoring_tuning(pitch + 69.0) * MIDI_0_FREQ as f32;
    clampf(freq, 5.0, sample_rate * 0.3)
}

/// Saturator selectors (`Saturator` enum; the removed sine falls back to tanh).
pub const TANH: u8 = 0;
pub const SOFTCLIP: u8 = 1;
pub const OJD: u8 = 2;

/// `ojd_waveshaper_ps` without the drive multiply.
#[inline]
pub fn ojd_waveshaper(x: f32) -> f32 {
    let pm17 = -1.7f32;
    let p11 = 1.1f32;
    let pm03 = -0.3f32;
    let p09 = 0.9f32;
    let den_low = 1.0f32 / (4.0 * (1.0 - 0.3f32));
    let den_high = 1.0f32 / (4.0 * (1.0 - 0.9f32));

    let mask_neg = x <= pm17;
    let mask_pos = x >= p11;
    let mask_low = !mask_neg && x < pm03;
    let mask_high = !mask_pos && x > p09;
    let mask_mid = x >= pm03 && x <= p09;

    let xlow = x - pm03;
    let v_low = (xlow + den_low * (xlow * xlow)) + pm03;
    let xhi = x - p09;
    let v_hi = (xhi - den_high * (xhi * xhi)) + p09;

    let sel = |m: bool, v: f32| if m { v } else { 0.0 };
    ((sel(mask_neg, -1.0) + sel(mask_low, v_low)) + (sel(mask_high, v_hi) + sel(mask_pos, 1.0)))
        + sel(mask_mid, x)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn do_nl_filter(
    input: f32,
    a1: f32,
    a2: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    makeup: f32,
    sat: u8,
    z1: &mut f32,
    z2: &mut f32,
) -> f32 {
    let out = *z1 + b0 * input;
    let nf = match sat {
        SOFTCLIP => softclip(out),
        OJD => ojd_waveshaper(out),
        _ => fasttanh_clamped(out),
    };
    *z1 = *z2 + (b1 * input - a1 * nf);
    *z2 = b2 * input - a2 * nf;
    out * makeup
}

const NLF_A1: usize = 0;
const NLF_A2: usize = 1;
const NLF_B0: usize = 2;
const NLF_B1: usize = 3;
const NLF_B2: usize = 4;
const NLF_MAKEUP: usize = 5;
const N_NLF_COEFF: usize = 6;

pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    reso: f32,
    ty: FilterType,
    subtype: i32,
    sample_rate: f32,
    p: &P,
) {
    let mut c = [0.0f32; N_CM_COEFFS];
    let reso = clampf(reso, 0.0, 1.0);
    let q = (reso * reso * reso) * 18.0 + 0.1;
    let normalised_freq = 2.0 * clamped_frequency(freq, sample_rate, p) / sample_rate;
    let wc = PI_F * normalised_freq;
    let wsin = fastsin(wc);
    let wcos = fastcos(wc);
    let alpha = wsin / (2.0 * q);
    let a0r = 1.0 / (1.0 + alpha);

    c[NLF_A1] = -2.0 * wcos * a0r;
    c[NLF_A2] = (1.0 - alpha) * a0r;
    c[NLF_MAKEUP] = 1.0;

    // tweaked by hand/ear after an RMS measuring program (upstream comment)
    const LP_NORM_TABLE: [f32; 12] = [
        1.53273, 1.33407, 1.08197, 0.958219, 1.27374, 0.932342, 0.761765, 0.665462, 0.776856,
        0.597575, 0.496207, 0.471714,
    ];
    let norm = |s: i32| LP_NORM_TABLE[s.clamp(0, 11) as usize];

    // extra resonance makeup term for OJD subtypes
    let exp_min = if ty == FilterType::CutoffWarpLp {
        0.1f32
    } else {
        0.35
    };
    let res_makeup = if subtype < 8 {
        1.0f32
    } else {
        1.0 / (if reso < exp_min { exp_min } else { reso }).powf(0.5)
    };

    match ty {
        FilterType::CutoffWarpLp => {
            c[NLF_B1] = (1.0 - wcos) * a0r;
            c[NLF_B0] = c[NLF_B1] * 0.5;
            c[NLF_B2] = c[NLF_B0];
            let m = if normalised_freq < 0.001 {
                0.001f32
            } else {
                normalised_freq
            };
            c[NLF_MAKEUP] = res_makeup * norm(subtype) / m.powf(0.1);
        }
        FilterType::CutoffWarpHp => {
            c[NLF_B1] = -(1.0 + wcos) * a0r;
            c[NLF_B0] = c[NLF_B1] * -0.5;
            c[NLF_B2] = c[NLF_B0];
            let x = 1.0 - normalised_freq;
            let m = if x < 0.001 { 0.001f32 } else { x };
            c[NLF_MAKEUP] = res_makeup * norm(subtype) / m.powf(0.1);
        }
        FilterType::CutoffWarpN => {
            c[NLF_B0] = a0r;
            c[NLF_B1] = -2.0 * wcos * a0r;
            c[NLF_B2] = c[NLF_B0];
        }
        FilterType::CutoffWarpBp => {
            c[NLF_B0] = wsin * 0.5 * a0r;
            c[NLF_B1] = 0.0;
            c[NLF_B2] = -c[NLF_B0];
        }
        _ => {
            // allpass
            c[NLF_B0] = c[NLF_A2];
            c[NLF_B1] = c[NLF_A1];
            c[NLF_B2] = 1.0; // (1+a) / (1+a) = 1 (from normalising by a0)
        }
    }
    cm.from_direct(&c);
}

/// `process<subtype>` with `STAGES = (subtype & 3) + 1` and `SAT = (subtype >> 2) & 3`.
pub fn process<const STAGES: usize, const SAT: u8>(f: &mut FilterUnitState, input: f32) -> f32 {
    let mut input = input;
    for stage in 0..STAGES {
        let (a, b) = f.r.split_at_mut(stage * 2 + 1);
        input = do_nl_filter(
            input,
            f.c[NLF_A1],
            f.c[NLF_A2],
            f.c[NLF_B0],
            f.c[NLF_B1],
            f.c[NLF_B2],
            f.c[NLF_MAKEUP],
            SAT,
            &mut a[stage * 2],
            &mut b[0],
        );
    }
    for i in 0..N_NLF_COEFF {
        f.c[i] += f.dc[i];
    }
    input
}
