// SPDX-License-Identifier: GPL-3.0-or-later
//! Vintage ladder filters (Runge-Kutta Moog model, Huovilainen 2004 and 2010): port of
//! sst-filters `VintageLadders.h`. Copyright 2019-2025 the Surge Synth Team (Paul Walker),
//! GPL-3.0-or-later. The RK model derives from code Copyright (c) 2015 Miller Puckette
//! (BSD-3-Clause, see NOTICE.md); the Huovilainen model from Victor Lazzarini's Csound 5
//! implementation.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::local_bb::*;
use crate::tuning::{TuningProvider, MIDI_0_FREQ};
use crate::unit::FilterUnitState;

pub(crate) mod common {
    use super::*;
    /// `VintageLadder::Common::clampedFrequency`.
    pub fn clamped_frequency<P: TuningProvider + ?Sized>(
        pitch: f32,
        sample_rate: f32,
        p: &P,
    ) -> f32 {
        let freq = p.note_to_pitch_ignoring_tuning(pitch + 69.0) * MIDI_0_FREQ as f32;
        clampf(freq, 5.0, sample_rate * 0.3)
    }
}

/// Runge-Kutta integration of the Moog ladder differential equations.
pub mod rk {
    use super::*;

    const RKM_CUTOFF: usize = 0;
    const RKM_RESO: usize = 1;
    const RKM_GCOMP: usize = 2;
    const N_RKCOEFF: usize = 3;

    const EXTRA_OVERSAMPLE: usize = 4;
    const EXTRA_OVERSAMPLE_INV: f32 = 0.25;
    const SATURATION: f32 = 3.0;
    const SATURATION_INVERSE: f32 = 0.333333333333;
    const GAIN_COMPENSATION: f32 = 0.666;

    pub fn make_coefficients<P: TuningProvider + ?Sized>(
        cm: &mut FilterCoefficientMaker,
        freq: f32,
        reso: f32,
        sample_rate: f32,
        apply_gain_compensation: bool,
        p: &P,
    ) {
        let mut lc = [0.0f32; N_CM_COEFFS];
        let pitch = common::clamped_frequency(freq, sample_rate, p);
        lc[RKM_CUTOFF] = pitch * 2.0 * PI_F;
        // code says 0-10 is value but above 4 or so it's just out of tune self-oscillation
        lc[RKM_RESO] = clampf(reso, 0.0, 1.0) * 4.5;
        lc[RKM_GCOMP] = if apply_gain_compensation {
            GAIN_COMPENSATION
        } else {
            0.0
        };
        cm.from_direct(&lc);
    }

    #[inline(always)]
    fn clip(value: f32, sat: f32, sat_inv: f32) -> f32 {
        let onethird = 1.0f32 / 3.0f32;
        let vtsi = value * sat_inv;
        let v2 = min_ps(1.0, max_ps(-1.0, vtsi));
        let v23 = v2 * (v2 * v2);
        let vkern = v2 - onethird * v23;
        sat * vkern
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn calculate_derivatives(
        input: f32,
        dstate: &mut [f32; 4],
        state: &[f32; 4],
        cutoff: f32,
        resonance: f32,
        sat: f32,
        sat_inv: f32,
        gcomp: f32,
    ) {
        let satstate0 = clip(state[0], sat, sat_inv);
        let satstate1 = clip(state[1], sat, sat_inv);
        let satstate2 = clip(state[2], sat, sat_inv);
        let startstate = clip(input - resonance * (state[3] - gcomp * input), sat, sat_inv);
        dstate[0] = cutoff * (startstate - satstate0);
        dstate[1] = cutoff * (satstate0 - satstate1);
        dstate[2] = cutoff * (satstate1 - satstate2);
        dstate[3] = cutoff * (satstate2 - clip(state[3], sat, sat_inv));
    }

    pub fn process(f: &mut FilterUnitState, input: f32) -> f32 {
        let mut input = input;
        let mut d1 = [0.0f32; 4];
        let mut d2 = [0.0f32; 4];
        let mut d3 = [0.0f32; 4];
        let mut d4 = [0.0f32; 4];
        let mut tmp = [0.0f32; 4];
        let step = f.sample_rate_inv * EXTRA_OVERSAMPLE_INV;
        let half = 0.5f32 * f.sample_rate_inv * EXTRA_OVERSAMPLE_INV;
        let oneoversix = 1.0f32 / 6.0f32;
        let (sat, sat_inv) = (SATURATION, SATURATION_INVERSE);
        let mut out_os = [0.0f32; EXTRA_OVERSAMPLE];

        for o in out_os.iter_mut() {
            for j in 0..N_RKCOEFF {
                f.c[j] += EXTRA_OVERSAMPLE_INV * f.dc[j];
            }
            let cutoff = f.c[RKM_CUTOFF];
            let resonance = f.c[RKM_RESO];
            let gcomp = f.c[RKM_GCOMP];
            let mut state = [f.r[0], f.r[1], f.r[2], f.r[3]];

            calculate_derivatives(
                input, &mut d1, &state, cutoff, resonance, sat, sat_inv, gcomp,
            );
            for i in 0..4 {
                tmp[i] = state[i] + half * d1[i];
            }
            calculate_derivatives(input, &mut d2, &tmp, cutoff, resonance, sat, sat_inv, gcomp);
            for i in 0..4 {
                tmp[i] = state[i] + half * d2[i];
            }
            calculate_derivatives(input, &mut d3, &tmp, cutoff, resonance, sat, sat_inv, gcomp);
            for i in 0..4 {
                tmp[i] = state[i] + half * d3[i];
            }
            calculate_derivatives(input, &mut d4, &tmp, cutoff, resonance, sat, sat_inv, gcomp);
            for i in 0..4 {
                state[i] += oneoversix * (step * (d1[i] + (2.0 * d2[i] + (2.0 * d3[i] + d4[i]))));
            }
            f.r[..4].copy_from_slice(&state);
            *o = state[3];
            input = 0.0;
        }

        // Lanczos factors sinc(x) sinc(x / 2), backwards, for -1.5, -1, 0.5 and 0
        let wf = [-0.0636844f32, 0.0, 0.57315917, 1.0];
        let mut ov = 0.0f32;
        for k in 0..EXTRA_OVERSAMPLE {
            ov += out_os[k] * wf[k];
        }
        1.5 * ov
    }
}

/// Huovilainen's improved Moog ladder (2004).
pub mod huov {
    use super::*;

    const H_CUTOFF: usize = 0;
    const H_RES: usize = 1;
    const H_FC: usize = 2;
    const H_GCOMP: usize = 3;
    const N_HCOEFFS: usize = 4;

    const H_STAGE: usize = 0;
    const H_STAGE_TANH: usize = 4;
    const H_DELAY: usize = 7;

    const GAIN_COMPENSATION: f32 = 0.5;

    #[allow(clippy::too_many_arguments)]
    pub fn make_coefficients<P: TuningProvider + ?Sized>(
        cm: &mut FilterCoefficientMaker,
        freq: f32,
        reso: f32,
        sample_rate: f32,
        sample_rate_inv: f32,
        apply_gain_compensation: bool,
        p: &P,
    ) {
        let mut lc = [0.0f32; N_CM_COEFFS];
        let cutoff = common::clamped_frequency(freq, sample_rate, p);
        lc[H_CUTOFF] = cutoff;
        let m = cutoff - sample_rate * 0.33333;
        let co = (if m < 0.0 { 0.0 } else { m }) * 0.1 * sample_rate_inv;
        let gctrim = if apply_gain_compensation {
            0.05f32
        } else {
            0.0
        };
        let reso = clampf(clampf(reso, 0.0, 0.9925), 0.0, 0.994 - co - gctrim);
        lc[H_RES] = reso;
        lc[H_FC] = cutoff * sample_rate_inv;
        lc[H_GCOMP] = if apply_gain_compensation {
            GAIN_COMPENSATION
        } else {
            0.0
        };
        cm.from_direct(&lc);
    }

    pub fn process(f: &mut FilterUnitState, inp: f32) -> f32 {
        let dfac = 0.5f32;
        let thermal = 1.0f32 / 70.0f32;
        let oneoverthermal = 70.0f32;
        let neg2pi = -2.0f32 * PI_F;
        let mut out_os = [0.0f32; 2];

        for o in out_os.iter_mut() {
            let fc = f.c[H_FC];
            let res = f.c[H_RES];
            let fr = fc * 0.5;
            let fc2 = fc * fc;
            let fc3 = fc * fc2;
            let fcr = 1.8730f32 * fc3 + (0.4995f32 * fc2 + (-0.6490f32 * fc + 0.9988f32));
            let acr = -3.9364f32 * fc2 + (1.8409f32 * fc + 0.9968f32);
            let tune = (1.0 - fastexp(neg2pi * (fr * fcr))) * oneoverthermal;
            let resquad = 4.0 * (res * acr);

            for k in 0..N_HCOEFFS {
                f.c[k] += dfac * f.dc[k];
            }

            let mut input = inp - resquad * (f.r[H_DELAY + 5] - f.c[H_GCOMP] * inp);
            f.r[H_STAGE] =
                f.r[H_DELAY] + tune * (fasttanh_clamped(input * thermal) - f.r[H_STAGE_TANH]);
            f.r[H_DELAY] = f.r[H_STAGE];
            for k in 1..4 {
                input = f.r[H_STAGE + k - 1];
                f.r[H_STAGE_TANH + k - 1] = fasttanh_clamped(input * thermal);
                let sub = if k != 3 {
                    f.r[H_STAGE_TANH + k]
                } else {
                    fasttanh_clamped(f.r[H_DELAY + k] * thermal)
                };
                f.r[H_STAGE + k] = f.r[H_DELAY + k] + tune * (f.r[H_STAGE_TANH + k - 1] - sub);
                f.r[H_DELAY + k] = f.r[H_STAGE + k];
            }
            // 0.5 sample delay for phase compensation
            f.r[H_DELAY + 5] = 0.5 * (f.r[H_STAGE + 3] + f.r[H_DELAY + 4]);
            f.r[H_DELAY + 4] = f.r[H_STAGE + 3];
            *o = f.r[H_DELAY + 5];
        }
        out_os[1]
    }
}

/// Huovilainen's 2010 ladder (one-pole stages with a zero).
pub mod huov2010 {
    use super::*;

    const H_GRES: usize = 1;
    const H_GONEPOLE: usize = 2;
    const H_GCOMP: usize = 3;
    const N_HCOEFFS: usize = 4;

    const H_ONEPOLE_IN: usize = 0;
    const H_ONEPOLE_OUT: usize = 4;
    const H_DELAY_LINE: usize = 9;

    #[allow(clippy::too_many_arguments)]
    pub fn make_coefficients<P: TuningProvider + ?Sized>(
        cm: &mut FilterCoefficientMaker,
        freq: f32,
        reso: f32,
        sample_rate: f32,
        sample_rate_inv: f32,
        apply_gain_compensation: bool,
        p: &P,
    ) {
        let mut lc = [0.0f32; N_CM_COEFFS];
        let cutoff = common::clamped_frequency(freq, sample_rate, p);
        let omega = 2.0 * PI * cutoff as f64 * sample_rate_inv as f64;
        let ureso = clampf(reso, 0.0, 1.0) as f64;
        lc[H_GRES] =
            (4.5 * ureso * (1.0029 + omega * (0.0526 + omega * (-0.0926 + 0.0218 * omega)))) as f32;
        lc[H_GONEPOLE] =
            (omega * (0.9892 + omega * (-0.4342 + omega * (0.1381 - 0.0202 * omega)))) as f32;
        lc[H_GCOMP] = if apply_gain_compensation { -0.5 } else { 0.0 };
        cm.from_direct(&lc);
    }

    #[inline(always)]
    fn nonlin(x: f32) -> f32 {
        let th = (1.0f64 / 70.0f64) as f32;
        let ith = 70.0f32;
        ith * fasttanh_clamped(x * th)
    }

    #[inline(always)]
    fn one_pole(idx: usize, f: &mut FilterUnitState, input: f32) -> f32 {
        let zdf = (0.3f64 / 1.3f64) as f32;
        let idf = (1.0f64 / 1.3f64) as f32;
        let zd = f.r[H_ONEPOLE_IN + idx];
        f.r[H_ONEPOLE_IN + idx] = input;
        let n1 = zd * zdf + input * idf;
        let od = f.r[H_ONEPOLE_OUT + idx];
        let n2 = n1 - od;
        let n3 = f.c[H_GONEPOLE] * n2 + od;
        f.r[H_ONEPOLE_OUT + idx] = n3;
        n3
    }

    pub fn process(f: &mut FilterUnitState, input: f32) -> f32 {
        let in_drive = 4.0f32;
        let out_drive = (0.5f64 / 4.0f64) as f32;
        let zm1 = f.r[H_DELAY_LINE];
        let gaincomp = zm1 + f.c[H_GCOMP] * (in_drive * input);
        let fb = f.c[H_GRES] * gaincomp;
        let n1 = nonlin(in_drive * input - fb);
        let s1 = one_pole(0, f, n1);
        let s2 = one_pole(1, f, s1);
        let s3 = one_pole(2, f, s2);
        let s4 = one_pole(3, f, s3);
        f.r[H_DELAY_LINE] = s4;
        for k in 0..N_HCOEFFS {
            f.c[k] += f.dc[k];
        }
        out_drive * s4
    }
}
