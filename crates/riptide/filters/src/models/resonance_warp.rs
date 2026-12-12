// SPDX-License-Identifier: GPL-3.0-or-later
//! Resonance warp filters (nonlinear-state biquads): port of sst-filters `ResonanceWarp.h`, an
//! adaptation of Jatin Chowdhury's NLBiquad
//! (<https://ccrma.stanford.edu/~jatin/ComplexNonlinearities/NLBiquad.html>) with RBJ cookbook
//! coefficients. sst-filters: Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::config::FilterType;
use crate::local_bb::*;
use crate::models::cutoff_warp::clamped_frequency;
use crate::tuning::TuningProvider;
use crate::unit::FilterUnitState;

pub const TANH: u8 = 0;
pub const SOFTCLIP: u8 = 1;

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn do_nl_filter(
    input: f32,
    a1: f32,
    a2: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    sat: u8,
    z1: &mut f32,
    z2: &mut f32,
) -> f32 {
    let out = *z1 + b0 * input;
    *z1 = *z2 + (b1 * input - a1 * out);
    *z2 = b2 * input - a2 * out;
    if sat == TANH {
        *z1 = fasttanh_clamped(*z1);
        *z2 = fasttanh_clamped(*z2);
    } else {
        *z1 = softclip(*z1);
        *z2 = softclip(*z2);
    }
    out
}

const NLS_A1: usize = 0;
const NLS_A2: usize = 1;
const NLS_B0: usize = 2;
const NLS_B1: usize = 3;
const NLS_B2: usize = 4;
const N_NLS_COEFF: usize = 5;

pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    reso: f32,
    ty: FilterType,
    sample_rate: f32,
    p: &P,
) {
    let mut c = [0.0f32; N_CM_COEFFS];
    let reso = clampf(reso, 0.0, 1.0);
    let q = (reso * reso * reso) * 18.0 + 0.1;
    let wc = 2.0f32 * PI_F * clamped_frequency(freq, sample_rate, p) / sample_rate;
    let wsin = fastsin(wc);
    let wcos = fastcos(wc);
    let alpha = wsin / (2.0 * q);
    let a0r = 1.0 / (1.0 + alpha);

    c[NLS_A1] = -2.0 * wcos * a0r;
    c[NLS_A2] = (1.0 - alpha) * a0r;

    match ty {
        FilterType::ResonanceWarpLp => {
            c[NLS_B1] = (1.0 - wcos) * a0r;
            c[NLS_B0] = c[NLS_B1] * 0.5;
            c[NLS_B2] = c[NLS_B0];
        }
        FilterType::ResonanceWarpHp => {
            c[NLS_B1] = -(1.0 + wcos) * a0r;
            c[NLS_B0] = c[NLS_B1] * -0.5;
            c[NLS_B2] = c[NLS_B0];
        }
        FilterType::ResonanceWarpN => {
            c[NLS_B0] = a0r;
            c[NLS_B1] = -2.0 * wcos * a0r;
            c[NLS_B2] = c[NLS_B0];
        }
        FilterType::ResonanceWarpBp => {
            c[NLS_B0] = wsin * 0.5 * a0r;
            c[NLS_B1] = 0.0;
            c[NLS_B2] = -c[NLS_B0];
        }
        _ => {
            c[NLS_B0] = c[NLS_A2];
            c[NLS_B1] = c[NLS_A1];
            c[NLS_B2] = 1.0;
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
            f.c[NLS_A1],
            f.c[NLS_A2],
            f.c[NLS_B0],
            f.c[NLS_B1],
            f.c[NLS_B2],
            SAT,
            &mut a[stage * 2],
            &mut b[0],
        );
    }
    for i in 0..N_NLS_COEFF {
        f.c[i] += f.dc[i];
    }
    input
}
