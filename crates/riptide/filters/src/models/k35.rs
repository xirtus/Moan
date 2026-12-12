// SPDX-License-Identifier: GPL-3.0-or-later
//! Korg 35 lowpass and highpass: port of sst-filters `K35Filter.h`, an adaptation of Odin 2's
//! `Korg35Filter.cpp` (<https://github.com/TheWaveWarden/odin2,> GPL-3.0). sst-filters: Copyright
//! 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::local_bb::*;
use crate::tuning::{TuningProvider, MIDI_0_FREQ};
use crate::unit::FilterUnitState;

fn clamped_frequency<P: TuningProvider + ?Sized>(pitch: f32, sample_rate: f32, p: &P) -> f32 {
    let freq = p.note_to_pitch_ignoring_tuning(pitch + 69.0) * MIDI_0_FREQ as f32;
    clampf(freq, 5.0, sample_rate * 0.3)
}

#[inline(always)]
fn do_lpf(g: f32, input: f32, z: &mut f32) -> f32 {
    let v = (input - *z) * g;
    let result = v + *z;
    *z = v + result;
    result
}

#[inline(always)]
fn do_hpf(g: f32, input: f32, z: &mut f32) -> f32 {
    input - do_lpf(g, input, z)
}

const K35_G: usize = 0;
const K35_LB: usize = 1;
const K35_HB: usize = 2;
const K35_K: usize = 3;
const K35_ALPHA: usize = 4;
const K35_SATURATION: usize = 5;
const K35_SATURATION_BLEND: usize = 6;
const K35_SATURATION_BLEND_INV: usize = 7;

const K35_LZ: usize = 0;
const K35_HZ: usize = 1;
const K35_2Z: usize = 2;

#[allow(clippy::too_many_arguments)]
pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    freq: f32,
    reso: f32,
    is_lowpass: bool,
    saturation: f32,
    sample_rate: f32,
    sample_rate_inv: f32,
    p: &P,
) {
    let mut c = [0.0f32; N_CM_COEFFS];
    let wd = clamped_frequency(freq, sample_rate, p) * 2.0 * PI_F;
    let wa = (2.0f32 * sample_rate) * fasttan(wd * sample_rate_inv * 0.5);
    let g = wa * sample_rate_inv * 0.5;
    let gp1 = 1.0 + g;
    let big_g = g / gp1;
    let k = reso * 1.96;
    // clamp to [0.01..1.96]
    let mk = if k > 1.96 {
        1.96
    } else if k < 0.01 {
        0.01
    } else {
        k
    };

    c[K35_G] = big_g;
    if is_lowpass {
        c[K35_LB] = (mk - mk * big_g) / gp1;
        c[K35_HB] = -1.0 / gp1;
    } else {
        c[K35_LB] = 1.0 / gp1;
        c[K35_HB] = -big_g / gp1;
    }
    c[K35_K] = mk;
    c[K35_ALPHA] = 1.0 / (1.0 - mk * big_g + mk * big_g * big_g);
    c[K35_SATURATION] = saturation;
    c[K35_SATURATION_BLEND] = saturation.min(1.0);
    c[K35_SATURATION_BLEND_INV] = 1.0 - c[K35_SATURATION_BLEND];
    cm.from_direct(&c);
}

#[inline(always)]
fn process_coeffs(f: &mut FilterUnitState) {
    for i in 0..N_CM_COEFFS {
        f.c[i] += f.dc[i];
    }
}

pub fn process_lp(f: &mut FilterUnitState, input: f32) -> f32 {
    process_coeffs(f);
    let g = f.c[K35_G];
    let y1 = do_lpf(g, input, &mut f.r[K35_LZ]);
    // (lpf beta * lpf2 feedback) + (hpf beta * hpf1 feedback)
    let s35 = f.c[K35_LB] * f.r[K35_2Z] + f.c[K35_HB] * f.r[K35_HZ];
    // alpha * (y1 + s35)
    let u_clean = f.c[K35_ALPHA] * (y1 + s35);
    let u_driven = fasttanh_clamped(u_clean * f.c[K35_SATURATION]);
    let u = u_clean * f.c[K35_SATURATION_BLEND_INV] + u_driven * f.c[K35_SATURATION_BLEND];
    // mk * lpf2(u)
    let y = f.c[K35_K] * do_lpf(g, u, &mut f.r[K35_2Z]);
    do_hpf(g, y, &mut f.r[K35_HZ]);
    y / f.c[K35_K]
}

pub fn process_hp(f: &mut FilterUnitState, input: f32) -> f32 {
    process_coeffs(f);
    let g = f.c[K35_G];
    let y1 = do_hpf(g, input, &mut f.r[K35_HZ]);
    let s35 = f.c[K35_HB] * f.r[K35_2Z] + f.c[K35_LB] * f.r[K35_LZ];
    let u = f.c[K35_ALPHA] * (y1 + s35);
    let y_clean = f.c[K35_K] * u;
    let y_driven = fasttanh_clamped(y_clean * f.c[K35_SATURATION]);
    let y = y_clean * f.c[K35_SATURATION_BLEND_INV] + y_driven * f.c[K35_SATURATION_BLEND];
    let h = do_hpf(g, y, &mut f.r[K35_2Z]);
    do_lpf(g, h, &mut f.r[K35_LZ]);
    y / f.c[K35_K]
}
