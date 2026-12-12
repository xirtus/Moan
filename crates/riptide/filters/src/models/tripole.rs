// SPDX-License-Identifier: GPL-3.0-or-later
//! Tri-pole filter, an emulation of Ian Fritz's "Threeler" VCF: port of sst-filters
//! `TriPoleFilter.h`. Copyright 2019-2025 the Surge Synth Team (Jatin Chowdhury),
//! GPL-3.0-or-later.
//!
//! Upstream's `thr_sigmoid` uses `rsqrt_ps` (a ~12 bit estimate); this port uses the exact
//! reciprocal square root. Upstream leaves `C[7]` uninitialised; it is 0 here (unused).

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::config::FilterType;
use crate::local_bb::*;
use crate::models::cutoff_warp::clamped_frequency;
use crate::tuning::TuningProvider;
use crate::unit::FilterUnitState;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const RES_GAIN: f32 = 1.5;
const IN_GAIN: f32 = 4.0;
const OUT_GAIN: f32 = 1.0 / IN_GAIN;
const N_ITER_GLOBAL: usize = 3;
const N_ITER_STAGE: usize = 1;

const OTA1BP: f32 = 0.88;
const OTA1BN: f32 = 1.0;
const OTA2BP: f32 = 0.9;
const OTA2BN: f32 = 0.97;
const OTA3BP: f32 = 0.95;
const OTA3BN: f32 = 1.025;

const IABC: f32 = 8.0; // milliAmps
const RLOAD: f32 = 220.0; // kOhms

#[inline(always)]
fn neg(a: f32) -> f32 {
    0.0 - a
}

/// Inverse square root sigmoid.
#[inline(always)]
fn thr_sigmoid(x: f32, beta: f32) -> f32 {
    let vtmp2 = x * x + beta;
    (1.0 / vtmp2.sqrt()) * x
}

#[inline(always)]
fn sech2_with_tanh(t: f32) -> f32 {
    1.0 - t * t
}

mod lpf {
    use super::*;
    #[inline(always)]
    pub fn get_derivative(tanh_y: f32, b: f32) -> f32 {
        neg(b) * sech2_with_tanh(tanh_y) - 1.0
    }
    #[inline(always)]
    pub fn get_x_derivative(tanh_x: f32, b: f32) -> f32 {
        b * sech2_with_tanh(tanh_x)
    }
    #[inline(always)]
    pub fn process(tanh_x: f32, z: f32, b: f32, a: f32, beta: f32) -> f32 {
        let mut estimate = a * (b * tanh_x + z);
        for _ in 0..N_ITER_STAGE {
            let tanh_y = thr_sigmoid(estimate, beta);
            let residue = (b * (tanh_x - tanh_y) + z) - estimate;
            estimate -= residue / get_derivative(tanh_y, b);
        }
        estimate
    }
}

mod hpf {
    use super::*;
    #[inline(always)]
    pub fn get_derivative(tanh_y: f32, b: f32) -> f32 {
        neg(b) * sech2_with_tanh(tanh_y) + -1.0
    }
    #[inline(always)]
    pub fn process(x: f32, x1: f32, z: f32, b: f32, a: f32, beta: f32) -> f32 {
        let xmx1pz = (x - x1) + z;
        let mut estimate = a * xmx1pz;
        for _ in 0..N_ITER_STAGE {
            let tanh_y = thr_sigmoid(estimate, beta);
            let residue = (neg(b) * tanh_y + xmx1pz) - estimate;
            estimate -= residue / get_derivative(tanh_y, b);
        }
        estimate
    }
}

mod lpf_fb {
    use super::*;
    #[inline(always)]
    pub fn process(tanh_x: f32, z: f32, fb: f32, fb1: f32, b: f32, a: f32, bx: f32) -> f32 {
        let zmfbpfb1 = (z - fb) + fb1;
        let mut estimate = a * (bx + zmfbpfb1);
        for _ in 0..N_ITER_STAGE {
            let tanh_y = thr_sigmoid(estimate, OTA1BN);
            let residue = (b * (tanh_x - tanh_y) + zmfbpfb1) - estimate;
            estimate -= residue / lpf::get_derivative(tanh_y, b);
        }
        estimate
    }
}

mod hpf_fb {
    use super::*;
    #[inline(always)]
    pub fn get_fb_derivative(tanh_fb: f32, b: f32) -> f32 {
        b * sech2_with_tanh(tanh_fb)
    }
    #[inline(always)]
    pub fn process(xmx1pz: f32, tanh_fb: f32, b: f32, a: f32) -> f32 {
        let mut estimate = a * (b * tanh_fb + xmx1pz);
        for _ in 0..N_ITER_STAGE {
            let tanh_y = thr_sigmoid(estimate, OTA1BN);
            let residue = (b * (tanh_fb - tanh_y) + xmx1pz) - estimate;
            estimate -= residue / hpf::get_derivative(tanh_y, b);
        }
        estimate
    }
}

mod res_ws {
    use super::*;
    const ALPHA: f32 = 1.0168177;
    const BETA: f32 = 9.03240196;
    const C: f32 = 0.222161;
    const BIAS: f32 = 8.2;
    const MAX_VAL: f32 = 7.5;
    const MULT: f32 = 10.0;
    const ONE: f32 = 0.99;
    const ONE_OVER_MULT: f32 = ONE / MULT;

    #[inline(always)]
    fn beta_exp() -> f32 {
        BETA * ALPHA.ln()
    }

    #[inline(always)]
    fn sign(x: f32) -> f32 {
        if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        }
    }

    #[inline(always)]
    pub fn res_func(x: f32) -> f32 {
        let x = MULT * x;
        let lt = fabs(x) < MAX_VAL;
        if lt {
            x * ONE_OVER_MULT
        } else {
            let y = neg(fastexp(beta_exp() * neg(fabs(x + C)))) + BIAS;
            sign(x) * (y * ONE_OVER_MULT)
        }
    }

    #[inline(always)]
    pub fn res_deriv(x: f32) -> f32 {
        let x = MULT * x;
        let lt = fabs(x) < MAX_VAL;
        if lt {
            ONE
        } else {
            let be = beta_exp();
            fastexp(be * neg(fabs(x + C))) + be / MULT
        }
    }
}

const THR_B0: usize = 0;
const THR_A0: usize = 1;
const THR_B1: usize = 2;
const THR_A1: usize = 3;
const THR_B2: usize = 4;
const THR_A2: usize = 5;
const THR_K: usize = 6;
const N_THR_COEFF: usize = 7;

const THR_Z0: usize = 0;
const THR_X0: usize = 1;
const THR_Z1: usize = 2;
const THR_X1: usize = 3;
const THR_Z2: usize = 4;
const THR_X2: usize = 5;
const THR_FB: usize = 6;
const THR_FB1: usize = 7;

pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    reso: f32,
    _ty: FilterType,
    sample_rate: f32,
    p: &P,
) {
    let mut c = [0.0f32; N_CM_COEFFS];
    let cap_val = 220e-12f32;
    let t = 1.0f32 / sample_rate;
    let wc = 2.0f32 * PI_F * clamped_frequency(freq, sample_rate, p) / sample_rate;
    let g = (cap_val / t) * (wc.exp() - 1.0);

    c[THR_B0] = 0.998f32 * t * g / cap_val;
    c[THR_A0] = 1.0 / (1.0 + c[THR_B0]);
    c[THR_B1] = 1.0012f32 * t * g / cap_val;
    c[THR_A1] = 1.0 / (1.0 + c[THR_B1]);
    c[THR_B2] = t * g / cap_val;
    c[THR_A2] = 1.0 / (1.0 + c[THR_B2]);

    let reso = clampf(reso, 0.0, 1.0);
    let res_factor_db = (IABC * RLOAD).log10();
    c[THR_K] = -(10.0f32.powf(res_factor_db * reso) + 1.0);
    cm.from_direct(&c);
}

/// `process<subtype>`: mode = `SUB & 3`, output stage = `(SUB >> 2) & 3`.
pub fn process<const SUB: i32>(f: &mut FilterUnitState, input: f32) -> f32 {
    let input = IN_GAIN * input;
    let mode = SUB & 3;
    let out_stage = (SUB >> 2) & 3;

    let z0 = f.r[THR_Z0];
    let x0 = f.r[THR_X0];
    let mut estimate0 = z0;
    let b0 = f.c[THR_B0];
    let a0 = f.c[THR_A0];

    let z1 = f.r[THR_Z1];
    let x1 = f.r[THR_X1];
    let mut estimate1 = z1;
    let b1 = f.c[THR_B1];
    let a1 = f.c[THR_A1];

    let z2 = f.r[THR_Z2];
    let x2 = f.r[THR_X2];
    let mut res_out = x2;
    let mut estimate2 = z2;
    let b2 = f.c[THR_B2];
    let a2 = f.c[THR_A2];

    let k = f.c[THR_K];

    let mut tanh_x0 = 0.0f32;
    let mut bx = 0.0f32;
    let mut hpf_in = 0.0f32;
    let (mut f0_deriv, mut f1_deriv, mut f2_deriv) = (0.0f32, 0.0f32, 0.0f32);

    if mode < 2 {
        tanh_x0 = thr_sigmoid(input, OTA1BP);
        bx = b0 * tanh_x0;
    } else {
        hpf_in = (input - x0) + z0;
    }

    let mut estimate = f.r[THR_FB];
    for _ in 0..N_ITER_GLOBAL {
        if mode < 2 {
            estimate0 = lpf_fb::process(tanh_x0, z0, estimate, f.r[THR_FB1], b0, a0, bx);
            f0_deriv = 2.0;
        } else {
            let tanh_fb = thr_sigmoid(estimate, OTA1BP);
            estimate0 = hpf_fb::process(hpf_in, tanh_fb, b0, a0);
            f0_deriv = hpf_fb::get_fb_derivative(tanh_fb, b0);
        }

        if mode == 0 || mode == 2 {
            let tanh_x1 = thr_sigmoid(estimate0, OTA2BP);
            estimate1 = lpf::process(tanh_x1, z1, b1, a1, OTA2BN);
            f1_deriv = lpf::get_x_derivative(tanh_x1, b1);
        } else {
            estimate1 = hpf::process(estimate0, x1, z1, b1, a1, OTA2BN);
            f1_deriv = 2.0;
        }

        let k_times_f1_out = k * estimate1;
        res_out = (1.0f32 / RES_GAIN) * res_ws::res_func(RES_GAIN * k_times_f1_out);
        let res_deriv = res_ws::res_deriv(k_times_f1_out);

        if mode < 2 {
            let tanh_x2 = thr_sigmoid(res_out, OTA3BP);
            estimate2 = lpf::process(tanh_x2, z2, b2, a2, OTA3BN);
            f2_deriv = lpf::get_x_derivative(tanh_x2, b2);
        } else {
            estimate2 = hpf::process(res_out, x2, z2, b2, a2, OTA3BN);
            f2_deriv = 2.0;
        }

        let num = estimate - estimate2;
        let den = 1.0 - k * (res_deriv * (f0_deriv * (f1_deriv * f2_deriv)));
        estimate -= num / den;
    }
    let _ = (estimate2, f0_deriv, f1_deriv, f2_deriv);

    f.r[THR_Z0] = estimate0;
    f.r[THR_X0] = input;
    f.r[THR_Z1] = estimate1;
    f.r[THR_X1] = estimate0;
    f.r[THR_Z2] = estimate2;
    f.r[THR_X2] = res_out;
    f.r[THR_FB1] = f.r[THR_FB];
    f.r[THR_FB] = estimate;

    for i in 0..N_THR_COEFF {
        f.c[i] += f.dc[i];
    }

    match out_stage {
        0 => OUT_GAIN * estimate0,
        1 => OUT_GAIN * estimate1,
        _ => OUT_GAIN * estimate,
    }
}
