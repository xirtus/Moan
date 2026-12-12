// SPDX-License-Identifier: GPL-3.0-or-later
//! Cytomic (Andy Simper) trapezoidal SVF in the filter-unit form ("Fast SVF"): port of
//! sst-filters `CytomicSVFQuadForm.h`. Copyright 2019-2025 the Surge Synth Team,
//! GPL-3.0-or-later. Algorithm: Andrew Simper, "Linear Trap Integrated SVF" (Cytomic technical
//! papers).

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::config::st;
use crate::local_bb::*;
use crate::tuning::TuningProvider;
use crate::unit::FilterUnitState;

pub const A1: usize = 0;
pub const A2: usize = 1;
pub const A3: usize = 2;
pub const M0: usize = 3;
pub const M1: usize = 4;
pub const M2: usize = 5;

const IC1EQ: usize = 0;
const IC2EQ: usize = 1;

#[allow(clippy::too_many_arguments)]
pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    res: f32,
    subtype: i32,
    _sample_rate: f32,
    sample_rate_inv: f32,
    p: &P,
    bell_shelf_amp: f32,
) {
    let mut lc = [0.0f32; N_CM_COEFFS];
    let ufr = 440.0f32 * p.note_to_pitch_ignoring_tuning(freq);
    let conorm = clampf(ufr * sample_rate_inv, 0.0, 0.499); // stable until nyquist
    let res = clampf(res, 0.0, 0.99);
    let g = fasttan((PI * conorm as f64) as f32);
    let mut k = 2.0f64 - 2.0 * res as f64;
    let mut amp = bell_shelf_amp;
    if subtype == st::cytomic_bell {
        amp = if amp < 0.001 { 0.001 } else { amp };
        k /= amp as f64;
    }
    let gk = g as f64 + k;
    lc[A1] = (1.0 / (1.0 + g as f64 * gk)) as f32;
    lc[A2] = g * lc[A1];
    lc[A3] = g * lc[A2];

    match subtype {
        st::cytomic_lp => {
            // the lowpass kernel hardcodes m0 = m1 = 0, m2 = 1
        }
        st::cytomic_bp => {
            lc[M0] = 0.0;
            lc[M1] = 1.0;
            lc[M2] = 0.0;
        }
        st::cytomic_hp => {
            lc[M0] = 1.0;
            lc[M1] = (-k) as f32;
            lc[M2] = -1.0;
        }
        st::cytomic_notch => {
            lc[M0] = 1.0;
            lc[M1] = (-k) as f32;
            lc[M2] = 0.0;
        }
        st::cytomic_peak => {
            lc[M0] = 1.0;
            lc[M1] = (-k) as f32;
            lc[M2] = -2.0;
        }
        st::cytomic_allpass => {
            lc[M0] = 1.0;
            lc[M1] = (-2.0 * k) as f32;
            lc[M2] = 0.0;
        }
        st::cytomic_bell => {
            lc[M0] = 1.0;
            lc[M1] = (k * (amp * amp - 1.0) as f64) as f32;
            lc[M2] = 0.0;
        }
        st::cytomic_lowshelf => {
            lc[M0] = 1.0;
            lc[M1] = (k * (amp - 1.0) as f64) as f32;
            lc[M2] = amp * amp - 1.0;
        }
        st::cytomic_highshelf => {
            lc[M0] = amp * amp;
            lc[M1] = ((amp as f64 * k) * (1.0 - amp) as f64) as f32;
            lc[M2] = 1.0 - amp * amp;
        }
        _ => {}
    }
    cm.from_direct(&lc);
}

/// `CytomicQuad<lowPassOpt>`.
pub fn cytomic_quad<const LOW_PASS_OPT: bool>(f: &mut FilterUnitState, vin: f32) -> f32 {
    let last = if LOW_PASS_OPT { A3 } else { M2 };
    for i in 0..=last {
        f.c[i] += f.dc[i];
    }
    let v3 = vin - f.r[IC2EQ];
    let v1 = f.c[A1] * f.r[IC1EQ] + f.c[A2] * v3;
    let v2 = f.r[IC2EQ] + (f.c[A2] * f.r[IC1EQ] + f.c[A3] * v3);
    f.r[IC1EQ] = 2.0 * v1 - f.r[IC1EQ];
    f.r[IC2EQ] = 2.0 * v2 - f.r[IC2EQ];
    if LOW_PASS_OPT {
        v2
    } else {
        f.c[M0] * vin + (f.c[M1] * v1 + f.c[M2] * v2)
    }
}
