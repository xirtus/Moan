// SPDX-License-Identifier: GPL-3.0-or-later
//! Diode ladder lowpass: port of sst-filters `DiodeLadder.h`, an adaptation of Odin 2's
//! `DiodeFilter.cpp` (<https://github.com/TheWaveWarden/odin2,> GPL-3.0). sst-filters: Copyright
//! 2019-2025 the Surge Synth Team, GPL-3.0-or-later.
//!
//! Upstream computes the four `beta` reciprocals with `rcp_ps` (a ~12 bit estimate); this port
//! uses exact division.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::local_bb::*;
use crate::tuning::{TuningProvider, MIDI_0_FREQ};
use crate::unit::FilterUnitState;

fn clamped_frequency<P: TuningProvider + ?Sized>(pitch: f32, sample_rate: f32, p: &P) -> f32 {
    let freq = p.note_to_pitch_ignoring_tuning(pitch + 69.0) * MIDI_0_FREQ as f32;
    clampf(freq, 5.0, sample_rate * 0.3)
}

#[inline(always)]
fn get_fo(beta: f32, delta: f32, feedback: f32, z: f32) -> f32 {
    (feedback * delta + z) * beta
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn do_lpf(
    input: f32,
    alpha: f32,
    gamma: f32,
    epsilon: f32,
    ma0: f32,
    feedback: f32,
    feedback_output: f32,
    z: &mut f32,
) -> f32 {
    let i = (input * gamma + feedback) + epsilon * feedback_output;
    let v = (ma0 * i - *z) * alpha;
    let result = v + *z;
    *z = v + result;
    result
}

const DLF_ALPHA: usize = 0;
const DLF_GAMMA: usize = 1;
const DLF_G: usize = 2;
const DLF_G4: usize = 3;
const DLF_G3: usize = 4;
const DLF_G2: usize = 5;
const DLF_G1: usize = 6;
const DLF_KM: usize = 7;

const DLF_Z1: usize = 0;
const DLF_Z2: usize = 1;
const DLF_Z3: usize = 2;
const DLF_Z4: usize = 3;
const DLF_FEEDBACK3: usize = 4;
const DLF_FEEDBACK2: usize = 5;
const DLF_FEEDBACK1: usize = 6;

pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    reso: f32,
    sample_rate: f32,
    sample_rate_inv: f32,
    p: &P,
) {
    let wd = clamped_frequency(freq, sample_rate, p) * 2.0 * PI_F;
    let wa = (2.0f32 * sample_rate) * fasttan(wd * sample_rate_inv * 0.5);
    let g = wa * sample_rate_inv * 0.5;
    let g4 = 0.5 * g / (1.0 + g);
    let g3 = 0.5 * g / (1.0 + g - 0.5 * g * g4);
    let g2 = 0.5 * g / (1.0 + g - 0.5 * g * g3);
    let g1 = g / (1.0 + g - g * g2);
    let m_gamma = g4 * g3 * g2 * g1;
    let big_g = g / (1.0 + g);
    let k = reso * 16.0;
    // clamp to [0..16]
    let km = if k > 16.0 {
        16.0
    } else if k < 0.0 {
        0.0
    } else {
        k
    };

    let mut c = [0.0f32; N_CM_COEFFS];
    c[DLF_ALPHA] = big_g;
    c[DLF_GAMMA] = m_gamma;
    c[DLF_G] = g;
    c[DLF_G4] = g4;
    c[DLF_G3] = g3;
    c[DLF_G2] = g2;
    c[DLF_G1] = g1;
    c[DLF_KM] = km;
    cm.from_direct(&c);
}

/// `process<subtype>`: `SUB` is the `st_diode_*` subtype (0 = 6 dB .. 3 = 24 dB).
pub fn process<const SUB: i32>(f: &mut FilterUnitState, input: f32) -> f32 {
    for i in 0..N_CM_COEFFS {
        f.c[i] += f.dc[i];
    }
    let sg3 = f.c[DLF_G4];
    let sg2 = sg3 * f.c[DLF_G3];
    let sg1 = sg2 * f.c[DLF_G2];
    let g = f.c[DLF_G];
    let gp1 = g + 1.0;
    let hg = f.c[DLF_G] * 0.5;

    let beta1 = 1.0 / (gp1 - g * f.c[DLF_G2]);
    let beta2 = 1.0 / (gp1 - hg * f.c[DLF_G3]);
    let beta3 = 1.0 / (gp1 - hg * f.c[DLF_G4]);
    let beta4 = 1.0 / gp1;

    let gamma1 = f.c[DLF_G1] * f.c[DLF_G2] + 1.0;
    let gamma2 = f.c[DLF_G2] * f.c[DLF_G3] + 1.0;
    let gamma3 = f.c[DLF_G3] * f.c[DLF_G4] + 1.0;

    let feedback3 = get_fo(beta4, 0.0, 0.0, f.r[DLF_Z4]);
    let feedback2 = get_fo(beta3, hg, f.r[DLF_FEEDBACK3], f.r[DLF_Z3]);
    let feedback1 = get_fo(beta2, hg, f.r[DLF_FEEDBACK2], f.r[DLF_Z2]);

    let sigma = ((sg1 * get_fo(beta1, g, feedback1, f.r[DLF_Z1])
        + sg2 * get_fo(beta2, hg, feedback2, f.r[DLF_Z2]))
        + sg3 * get_fo(beta3, hg, feedback3, f.r[DLF_Z3]))
        + 1.0 * get_fo(beta4, 0.0, 0.0, f.r[DLF_Z4]);

    f.r[DLF_FEEDBACK3] = feedback3;
    f.r[DLF_FEEDBACK2] = feedback2;
    f.r[DLF_FEEDBACK1] = feedback1;

    // gain compensation
    let comp = (0.3f32 * f.c[DLF_KM] + 1.0) * input;
    let u = (comp - f.c[DLF_KM] * sigma) / (f.c[DLF_KM] * f.c[DLF_GAMMA] + 1.0);

    let alpha = f.c[DLF_ALPHA];
    let fo1 = get_fo(beta1, g, feedback1, f.r[DLF_Z1]);
    let result1 = do_lpf(
        u,
        alpha,
        gamma1,
        f.c[DLF_G2],
        1.0,
        feedback1,
        fo1,
        &mut f.r[DLF_Z1],
    );
    let fo2 = get_fo(beta2, hg, feedback2, f.r[DLF_Z2]);
    let result2 = do_lpf(
        result1,
        alpha,
        gamma2,
        f.c[DLF_G3],
        0.5,
        feedback2,
        fo2,
        &mut f.r[DLF_Z2],
    );
    let fo3 = get_fo(beta3, hg, feedback3, f.r[DLF_Z3]);
    let result3 = do_lpf(
        result2,
        alpha,
        gamma3,
        f.c[DLF_G4],
        0.5,
        feedback3,
        fo3,
        &mut f.r[DLF_Z3],
    );
    let fo4 = get_fo(beta4, 0.0, 0.0, f.r[DLF_Z4]);
    let result4 = do_lpf(result3, alpha, 1.0, 0.0, 0.5, 0.0, fo4, &mut f.r[DLF_Z4]);

    match SUB {
        0 => result1 * 0.125, // 6dB/oct
        1 => result2 * 0.3,   // 12dB/oct
        2 => result3 * 0.6,   // 18dB/oct
        _ => result4 * 1.2,   // 24dB/oct
    }
}
