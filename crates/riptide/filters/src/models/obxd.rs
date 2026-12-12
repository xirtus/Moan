// SPDX-License-Identifier: GPL-3.0-or-later
//! OB-Xd 2-pole, 4-pole and Xpander filters: port of sst-filters `OBXDFilter.h`, an adaptation of
//! the filter from OB-Xd (<https://github.com/reales/OB-Xd,> Source/Engine/Filter.h, GPL-3.0).
//! sst-filters: Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

use crate::coeff::{FilterCoefficientMaker, N_CM_COEFFS};
use crate::local_bb::*;
use crate::tuning::{TuningProvider, MIDI_0_FREQ};
use crate::unit::FilterUnitState;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poles {
    TwoPole,
    FourPole,
    Xpander,
}

// Obxd12dBCoeff
const G12: usize = 0;
const R12: usize = 1;
const MULTIMODE: usize = 2;
const BANDPASS: usize = 3;
const SELF_OSC_PUSH: usize = 4;
const N_OBXD12_COEFF: usize = 5;

// Obxd24dBCoeff
const G24: usize = 0;
const R24: usize = 1;
const RCOR24: usize = 2;
const RCOR24INV: usize = 3;
const LAST_NON_MORPH: usize = RCOR24INV;
const Y1MIX: usize = 4;
const Y2MIX: usize = 5;
const Y3MIX: usize = 6;
const Y4MIX: usize = 7;
const N_OBXD24_COEFF: usize = 8;

// registers
const S1: usize = 0;
const S2: usize = 1;
const S3: usize = 2;
const S4: usize = 3;

const GAIN_ADJUSTMENT_2_POLE: f32 = 0.74;
const GAIN_ADJUSTMENT_4_POLE: f32 = 0.6;

#[allow(clippy::too_many_arguments)]
pub fn make_coefficients<P: TuningProvider + ?Sized>(
    cm: &mut FilterCoefficientMaker,
    p: Poles,
    freq: f32,
    reso: f32,
    sub: i32,
    sample_rate_inv: f32,
    provider: &P,
    continuous_morph: bool,
    morph_pole01: f32,
) {
    let mut lc = [0.0f32; N_CM_COEFFS];
    let rcrate = (44000.0f32 * sample_rate_inv).sqrt();
    let cutoff = (provider.note_to_pitch(freq + 69.0) * MIDI_0_FREQ as f32).min(22000.0)
        * sample_rate_inv
        * PI_F;

    if p == Poles::TwoPole {
        lc[G12] = cutoff.tan();
        lc[R12] = 1.0 - reso;
        lc[BANDPASS] = 0.0;
        match sub {
            0 | 4 => lc[MULTIMODE] = 0.0,
            1 | 5 => {
                lc[MULTIMODE] = 0.5;
                lc[BANDPASS] = 1.0;
            }
            2 | 6 => lc[MULTIMODE] = 1.0,
            3 | 7 => lc[MULTIMODE] = 0.5,
            _ => {}
        }
        lc[SELF_OSC_PUSH] = if sub > 3 { 1.0 } else { 0.0 };
    } else {
        lc[RCOR24] = (970.0f32 / 44000.0f32) * rcrate;
        lc[RCOR24INV] = 1.0 / lc[RCOR24];
        lc[G24] = cutoff.tan();
        lc[R24] = 3.5 * reso;

        if continuous_morph {
            let fsub = clampf(morph_pole01, 0.0, 1.0) as f64 * 3.0;
            // 3 -> all Y4, 2 -> all Y3, 1 all Y2, 0 all Y1
            if fsub < 1.0 {
                lc[Y4MIX] = 0.0;
                lc[Y3MIX] = 0.0;
                lc[Y2MIX] = fsub as f32;
                lc[Y1MIX] = (1.0 - fsub) as f32;
            } else if fsub < 2.0 {
                let lsub = fsub - 1.0;
                lc[Y4MIX] = 0.0;
                lc[Y3MIX] = lsub as f32;
                lc[Y2MIX] = (1.0 - lsub) as f32;
                lc[Y1MIX] = 0.0;
            } else if fsub < 3.0 {
                let lsub = fsub - 2.0;
                lc[Y4MIX] = lsub as f32;
                lc[Y3MIX] = (1.0 - lsub) as f32;
                lc[Y2MIX] = 0.0;
                lc[Y1MIX] = 0.0;
            } else {
                lc[Y4MIX] = 1.0;
                lc[Y3MIX] = 0.0;
                lc[Y2MIX] = 0.0;
                lc[Y1MIX] = 0.0;
            }
        }
    }
    cm.from_direct(&lc);
}

/// Taylor approximation of a slightly mismatched diode pair.
#[inline(always)]
fn diode_pair_resistance_approx(x: f32) -> f32 {
    (((((0.0103592f32 * x) + 0.00920833f32) * x + 0.185f32) * x + 0.05f32) * x) + 1.0f32
}

/// Resolve the zero-delay feedback.
#[inline(always)]
fn newton_raphson_12db(sample: f32, f: &FilterUnitState) -> f32 {
    let d = diode_pair_resistance_approx(f.r[S1] * 0.0876f32);
    let tcfb = if f.c[SELF_OSC_PUSH] == 1.0 {
        d - 1.035f32
    } else {
        d - 1.0
    };
    // ((sample - 2*(s1*(R+tCfb)) - g*s1 - s2)/(1+ g*(2*(R+tCfb)+ g)))
    (((sample - 2.0 * (f.r[S1] * (f.c[R12] + tcfb))) - f.c[G12] * f.r[S1]) - f.r[S2])
        / (1.0 + f.c[G12] * (2.0 * (f.c[R12] + tcfb) + f.c[G12]))
}

/// `process_2_pole`.
pub fn process_2_pole(f: &mut FilterUnitState, sample: f32) -> f32 {
    for i in 0..N_OBXD12_COEFF {
        f.c[i] += f.dc[i];
    }
    let v = newton_raphson_12db(sample, f);
    let y1 = v * f.c[G12] + f.r[S1];
    f.r[S1] = v * f.c[G12] + y1;
    let y2 = y1 * f.c[G12] + f.r[S2];
    f.r[S2] = y1 * f.c[G12] + y2;

    let mm = f.c[MULTIMODE];
    let mc = if f.c[BANDPASS] == 0.0 {
        (1.0 - mm) * y2 + mm * v
    } else if mm < 0.5 {
        (0.5 - mm) * y2 + mm * y1
    } else {
        (1.0 - mm) * y1 + (mm - 0.5) * v
    };
    mc * GAIN_ADJUSTMENT_2_POLE
}

#[inline(always)]
fn newton_raphson_24db(sample: f32, lpc: f32, f: &FilterUnitState) -> f32 {
    let ml = 1.0 / (1.0 + f.c[G24]);
    let s = (lpc * (lpc * (lpc * f.r[S1] + f.r[S2]) + f.r[S3]) + f.r[S4]) * ml;
    let g = ((lpc * lpc) * lpc) * lpc;
    (sample - f.c[R24] * s) / (1.0 + f.c[R24] * g)
}

#[inline(always)]
fn tptpc(state: &mut f32, inp: f32, cutoff: f32) -> f32 {
    let v = ((inp - *state) * cutoff) / (1.0 + cutoff);
    let res = v + *state;
    *state = res + v;
    res
}

/// `FourPoleMode` values (const generic parameter of [`process_4_pole`]).
pub mod mode {
    pub const MORPH: u8 = 0;
    pub const LP6: u8 = 1;
    pub const LP12: u8 = 2;
    pub const LP18: u8 = 3;
    pub const LP24: u8 = 4;
    pub const LP24_BROKEN: u8 = 5;
    pub const XPANDER_HP3: u8 = 6;
    pub const XPANDER_HP2: u8 = 7;
    pub const XPANDER_HP1: u8 = 8;
    pub const XPANDER_BP4: u8 = 9;
    pub const XPANDER_BP2: u8 = 10;
    pub const XPANDER_N2: u8 = 11;
    pub const XPANDER_PH3: u8 = 12;
    pub const XPANDER_HP2LP1: u8 = 13;
    pub const XPANDER_HP3LP1: u8 = 14;
    pub const XPANDER_N2LP1: u8 = 15;
    pub const XPANDER_PH3LP1: u8 = 16;
}

/// `process_4_pole<FourPoleMode>`.
pub fn process_4_pole<const FPM: u8>(f: &mut FilterUnitState, sample: f32) -> f32 {
    use mode::*;
    if FPM == MORPH {
        for i in 0..N_OBXD24_COEFF {
            f.c[i] += f.dc[i];
        }
    } else {
        // don't need the pole mix evolved
        for i in 0..=LAST_NON_MORPH {
            f.c[i] += f.dc[i];
        }
    }

    let lpc = f.c[G24] / (1.0 + f.c[G24]);
    let y0 = newton_raphson_24db(sample, lpc, f);

    // first lowpass in cascade
    let v = (y0 - f.r[S1]) * lpc;
    let res = v + f.r[S1];
    f.r[S1] = res + v;

    // damping: s1 = atan(s1 * rcor24) * rcor24inv
    let s1r = f.r[S1] * f.c[RCOR24];
    let s1r = if f.active { s1r.atan() } else { 0.0 };
    f.r[S1] = s1r * f.c[RCOR24INV];

    let y1 = res;
    let g = f.c[G24];
    let y2 = tptpc(&mut f.r[S2], y1, g);
    let y3 = tptpc(&mut f.r[S3], y2, g);
    let y4 = tptpc(&mut f.r[S4], y3, g);

    let mc = match FPM {
        LP6 => y1,
        LP12 => y2,
        LP18 => y3,
        LP24 => y4,
        LP24_BROKEN => y3 + y4,
        // 1 -3 3 -1 0
        XPANDER_HP3 => (y0 - y1 * 3.0) + (y2 * 3.0 - y3),
        // 1 -2 1 0 0
        XPANDER_HP2 => (y0 - y1) + (y2 - y1),
        // 1 -1 0 0 0
        XPANDER_HP1 => y0 - y1,
        // 0 0 2 -4 2
        XPANDER_BP4 => 2.0 * ((y2 - y3) + (y4 - y3)),
        // 0 -2 2 0 0
        XPANDER_BP2 => 2.0 * (y2 - y1),
        // 1 -2 2 0 0
        XPANDER_N2 => y0 + 2.0 * (y2 - y1),
        // 1 -3 6 -4 0
        XPANDER_PH3 => (y0 - y1 * 3.0) + 2.0 * (y2 * 3.0 - y3 * 2.0),
        // 0 -1 2 -1 0
        XPANDER_HP2LP1 => (y2 - y1) + (y2 - y3),
        // 0 -1 3 -3 1
        XPANDER_HP3LP1 => (y2 * 3.0 - y1) + (y4 - y3 * 3.0),
        // 0 -1 2 -2 0
        XPANDER_N2LP1 => (y2 * 2.0 - y1) - y3 * 2.0,
        // 0 -1 3 -6 4
        XPANDER_PH3LP1 => (y2 * 3.0 - y1) + 2.0 * (y4 * 2.0 - y3 * 3.0),
        _ => {
            let t1 = f.c[Y1MIX] * y1;
            let t2 = f.c[Y2MIX] * y2;
            let t3 = f.c[Y3MIX] * y3;
            let t4 = f.c[Y4MIX] * y4;
            t1 + (t2 + (t3 + t4))
        }
    };

    // half volume compensation
    let out = mc * (1.0 + f.c[R24] * 0.45f32);
    out * GAIN_ADJUSTMENT_4_POLE
}
