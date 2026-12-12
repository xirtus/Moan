// SPDX-License-Identifier: GPL-3.0-or-later
//! Waveshapers: port of sst-waveshapers (`WaveshaperConfiguration.h`, `QuadWaveshaper.h`,
//! `QuadWaveshaper_Impl.h`, `ADAA.h`, `DCBlocker.h`, `Saturators.h`, `Effects.h`,
//! `Rectifiers.h`, `Harmonics.h`, `Wavefolders.h`, `Fuzzes.h`, `Trigonometrics.h`,
//! `WaveshaperLUT.h`). Copyright 2018-2025 the Surge Synth Team, GPL-3.0-or-later. The OJD
//! shaper derives from Jatin Chowdhury's ChowDSP work; ZamSat from Damien Zammit's ZamAudio
//! plugins (GPL).
//!
//! Upstream processes four voices per register (`QuadWaveshaperState`); [`WaveshaperState`] is
//! one voice. Kernels take `(state, input, drive)`.
//!
//! Approximations replaced by exact math: upstream's `rcp_ps` (~12 bit reciprocal estimate) in
//! `TANH`, `DIGI_SSE2`, `SoftOneFold` and the ADAA divide is an exact `1 / x` here.
//!
//! The 1024-entry `globalWaveshaperTables` (Asymmetric, Sine) live in
//! `symp_riptide_core::ws_tables`.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::local_bb::*;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::ws_tables;

/// `n_waveshaper_registers`.
pub const N_WAVESHAPER_REGISTERS: usize = 4;

/// `WaveshaperType` values (patch values).
pub mod wst {
    pub const NONE: i32 = 0;
    pub const SOFT: i32 = 1;
    pub const HARD: i32 = 2;
    pub const ASYM: i32 = 3;
    pub const SINE: i32 = 4;
    pub const DIGITAL: i32 = 5;
    pub const CHEBY2: i32 = 6;
    pub const CHEBY3: i32 = 7;
    pub const CHEBY4: i32 = 8;
    pub const CHEBY5: i32 = 9;
    pub const FWRECTIFY: i32 = 10;
    pub const POSWAV: i32 = 11;
    pub const NEGWAV: i32 = 12;
    pub const SOFTRECT: i32 = 13;
    pub const SINGLEFOLD: i32 = 14;
    pub const DUALFOLD: i32 = 15;
    pub const WESTFOLD: i32 = 16;
    pub const ADD12: i32 = 17;
    pub const ADD13: i32 = 18;
    pub const ADD14: i32 = 19;
    pub const ADD15: i32 = 20;
    pub const ADD12345: i32 = 21;
    pub const ADDSAW3: i32 = 22;
    pub const ADDSQR3: i32 = 23;
    pub const FUZZ: i32 = 24;
    pub const FUZZSOFT: i32 = 25;
    pub const FUZZHEAVY: i32 = 26;
    pub const FUZZCTR: i32 = 27;
    pub const FUZZSOFTEDGE: i32 = 28;
    pub const SINPX: i32 = 29;
    pub const SIN2XPB: i32 = 30;
    pub const SIN3XPB: i32 = 31;
    pub const SIN7XPB: i32 = 32;
    pub const SIN10XPB: i32 = 33;
    pub const CYC2: i32 = 34;
    pub const CYC7: i32 = 35;
    pub const CYC10: i32 = 36;
    pub const CYC2BOUND: i32 = 37;
    pub const CYC7BOUND: i32 = 38;
    pub const CYC10BOUND: i32 = 39;
    pub const ZAMSAT: i32 = 40;
    pub const OJD: i32 = 41;
    pub const SOFTFOLD: i32 = 42;
    pub const LINEARFOLD: i32 = 43;
    pub const SINEFOLD: i32 = 44;
}

/// `n_ws_types`.
pub const N_WS_TYPES: usize = 45;

/// `wst_names`.
pub const WST_NAMES: [&str; N_WS_TYPES] = [
    "Off",
    "Soft",
    "Hard",
    "Asymmetric",
    "Sine",
    "Digital",
    "Soft Harmonic 2",
    "Soft Harmonic 3",
    "Soft Harmonic 4",
    "Soft Harmonic 5",
    "Full Wave",
    "Half Wave Positive",
    "Half Wave Negative",
    "Soft Rectifier",
    "Single Fold",
    "Double Fold",
    "West Coast Fold",
    "Additive 1+2",
    "Additive 1+3",
    "Additive 1+4",
    "Additive 1+5",
    "Additive 12345",
    "Additive Saw 3",
    "Additive Square 3",
    "Fuzz",
    "Fuzz Soft Clip",
    "Heavy Fuzz",
    "Fuzz Center",
    "Fuzz Soft Edge",
    "Sin+x",
    "Sin 2x + x",
    "Sin 3x + x",
    "Sin 7x + x",
    "Sin 10x + x",
    "2 Cycle",
    "7 Cycle",
    "10 Cycle",
    "2 Cycle Bound",
    "7 Cycle Bound",
    "10 Cycle Bound",
    "Medium",
    "OJD",
    "Soft Single Fold",
    "Linear Fold",
    "Sine Fold",
];

/// `WaveshaperGroupName()`: (type, menu group) in menu order.
pub const WAVESHAPER_GROUP_NAMES: [(i32, &str); N_WS_TYPES] = {
    use wst::*;
    [
        (NONE, ""),
        (SOFT, "Saturator"),
        (ZAMSAT, "Saturator"),
        (HARD, "Saturator"),
        (ASYM, "Saturator"),
        (OJD, "Saturator"),
        (SINE, "Effect"),
        (DIGITAL, "Effect"),
        (CHEBY2, "Harmonic"),
        (CHEBY3, "Harmonic"),
        (CHEBY4, "Harmonic"),
        (CHEBY5, "Harmonic"),
        (ADD12, "Harmonic"),
        (ADD13, "Harmonic"),
        (ADD14, "Harmonic"),
        (ADD15, "Harmonic"),
        (ADD12345, "Harmonic"),
        (ADDSAW3, "Harmonic"),
        (ADDSQR3, "Harmonic"),
        (FWRECTIFY, "Rectifiers"),
        (POSWAV, "Rectifiers"),
        (NEGWAV, "Rectifiers"),
        (SOFTRECT, "Rectifiers"),
        (SOFTFOLD, "Wavefolder"),
        (SINGLEFOLD, "Wavefolder"),
        (DUALFOLD, "Wavefolder"),
        (WESTFOLD, "Wavefolder"),
        (LINEARFOLD, "Wavefolder"),
        (SINEFOLD, "Wavefolder"),
        (FUZZ, "Fuzz"),
        (FUZZHEAVY, "Fuzz"),
        (FUZZCTR, "Fuzz"),
        (FUZZSOFT, "Fuzz"),
        (FUZZSOFTEDGE, "Fuzz"),
        (SINPX, "Trigonometric"),
        (SIN2XPB, "Trigonometric"),
        (SIN3XPB, "Trigonometric"),
        (SIN7XPB, "Trigonometric"),
        (SIN10XPB, "Trigonometric"),
        (CYC2, "Trigonometric"),
        (CYC7, "Trigonometric"),
        (CYC10, "Trigonometric"),
        (CYC2BOUND, "Trigonometric"),
        (CYC7BOUND, "Trigonometric"),
        (CYC10BOUND, "Trigonometric"),
    ]
};

/// One voice of `QuadWaveshaperState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveshaperState {
    pub r: [f32; N_WAVESHAPER_REGISTERS],
    /// Set at every block start (`SurgeVoice::SetQFB`); ADAA and DC-blocker kernels read and
    /// clear it.
    pub init: bool,
}

impl Default for WaveshaperState {
    fn default() -> Self {
        WaveshaperState {
            r: [0.0; N_WAVESHAPER_REGISTERS],
            init: true,
        }
    }
}

/// `QuadWaveshaperPtr` for one voice: `(state, input, drive) -> output`.
pub type WaveshaperFn = fn(&mut WaveshaperState, f32, f32) -> f32;

#[inline(always)]
fn sel(m: bool, v: f32) -> f32 {
    if m {
        v
    } else {
        0.0
    }
}

// ------------------------------------------------------------------------------------------------
// ADAA.h, DCBlocker.h
// ------------------------------------------------------------------------------------------------

#[inline(always)]
fn adaa<const XR: usize, const AR: usize, const UPDATE_INIT: bool>(
    s: &mut WaveshaperState,
    x: f32,
    fand_adf: impl Fn(f32) -> (f32, f32),
) -> f32 {
    let x_prior = s.r[XR];
    let ad_prior = s.r[AR];
    let (f, ad) = fand_adf(x);
    let dx = x - x_prior;
    let dad = ad - ad_prior;
    let tol = 0.0001f64 as f32;
    let ltt = (dx < tol && dx > -tol) || s.init;
    let dx_div = 1.0 / (sel(ltt, tol) + sel(!ltt, dx));
    let f_from_ad = dad * dx_div;
    let r = sel(ltt, f) + sel(!ltt, f_from_ad);
    s.r[XR] = x;
    s.r[AR] = ad;
    if UPDATE_INIT {
        s.init = false;
    }
    r
}

#[inline(always)]
fn dc_block<const R1: usize, const R2: usize>(s: &mut WaveshaperState, x: f32) -> f32 {
    let fac = 0.9999f32;
    let dx = x - s.r[R1];
    let filtval = dx + fac * s.r[R2];
    s.r[R1] = x;
    s.r[R2] = filtval;
    s.init = false;
    filtval
}

// ------------------------------------------------------------------------------------------------
// Saturators.h
// ------------------------------------------------------------------------------------------------

/// `CLIP`.
pub fn clip(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    max_ps(min_ps(input * drive, 1.0), -1.0)
}

#[inline(always)]
fn tanh_core(input: f32, drive: f32) -> f32 {
    let x = input * drive;
    let xx = x * x;
    let denom = 27.0 + 9.0 * xx;
    let mut y = x * (27.0 + xx);
    y *= 1.0 / denom;
    max_ps(min_ps(y, 1.0), -1.0)
}

/// `TANH` (a Pade tanh, clipped to +-1).
pub fn tanh(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    tanh_core(input, drive)
}

/// `ZAMSAT`.
pub fn zamsat(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let x = clip(s, x, drive);
    let gz = x >= 0.0;
    let sgn = sel(gz, 1.0) - sel(!gz, 1.0);
    let twox = 2.0 * x;
    twox - sgn * (x * x)
}

/// `WS_LUT<xRes, xCenter, size>`.
#[inline(always)]
fn ws_lut<const XRES: i32, const XCENTER: i32, const SIZE: i32>(
    table: &[f32],
    input: f32,
    drive: f32,
) -> f32 {
    let mut x = input * drive;
    x = x * XRES as f32 + XCENTER as f32;
    let e = cvtps_epi32(x);
    let a = x - e as f32;
    let e16 = (packs_epi32(e) as i32).min(SIZE - 1).max(0);
    let ws = table[(e16 & SIZE) as usize];
    let wsn = table[((e16 + 1) & SIZE) as usize];
    (1.0 - a) * ws + a * wsn
}

/// `ASYM_SSE2`.
pub fn asym(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    ws_lut::<32, 512, 0x3ff>(ws_tables::table(wst::ASYM), input, drive)
}

/// `OJD`.
pub fn ojd(_s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    crate::models::cutoff_warp::ojd_waveshaper(x * drive)
}

// ------------------------------------------------------------------------------------------------
// Effects.h
// ------------------------------------------------------------------------------------------------

/// `DIGI_SSE2`.
pub fn digi(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let invdrive = 1.0 / drive;
    let a = cvtps_epi32(0.5 + invdrive * (16.0 * input));
    drive * (0.0625 * (a as f32 - 0.5))
}

/// `SINUS_SSE2<DO_FOLD>`.
pub fn sinus<const DO_FOLD: bool>(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let mut x = input * drive;
    x = x * 256.0 + 512.0;
    let e = cvtps_epi32(x);
    let a = x - e as f32;
    let e16 = if DO_FOLD {
        packs_epi32(e & 0x3ff) as i32
    } else {
        (packs_epi32(e) as i32).min(0x3fe).max(0)
    };
    let table = ws_tables::table(wst::SINE);
    let ws = table[(e16 & 0x3ff) as usize];
    let wsn = table[((e16 + 1) & 0x3ff) as usize];
    (1.0 - a) * ws + a * wsn
}

// ------------------------------------------------------------------------------------------------
// Rectifiers.h
// ------------------------------------------------------------------------------------------------

#[inline(always)]
fn posrect_kernel(x: f32) -> (f32, f32) {
    let f = sel(x >= 0.0, x);
    (f, 0.5 * (f * f))
}
#[inline(always)]
fn negrect_kernel(x: f32) -> (f32, f32) {
    let f = sel(x <= 0.0, x);
    (f, 0.5 * (f * f))
}
#[inline(always)]
fn fwrect_kernel(x: f32) -> (f32, f32) {
    let gz = x >= 0.0;
    let sgn = sel(gz, 1.0) - sel(!gz, 1.0);
    let f = sgn * x;
    (f, f * (x * 0.5))
}
#[inline(always)]
fn softrect_kernel(x: f32) -> (f32, f32) {
    let gz = x >= 0.0;
    let sgn = sel(gz, 1.0) - sel(!gz, 1.0);
    let f = 2.0 * (sgn * x) - 1.0;
    (f, sgn * (x * x) - x)
}

/// `ADAA_POS_WAVE<0, 1>`.
pub fn adaa_pos_wave(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let x = clip(s, x, drive);
    adaa::<0, 1, true>(s, x, posrect_kernel)
}
/// `ADAA_NEG_WAVE<0, 1>`.
pub fn adaa_neg_wave(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let x = clip(s, x, drive);
    adaa::<0, 1, true>(s, x, negrect_kernel)
}
/// `ADAA_FULL_WAVE`.
pub fn adaa_full_wave(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let x = clip(s, x, drive);
    adaa::<0, 1, true>(s, x, fwrect_kernel)
}
/// `ADAA_SOFTRECT_WAVE` (note: drive applies after the rectifier, as upstream).
pub fn adaa_softrect_wave(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let a = adaa::<0, 1, false>(s, x, softrect_kernel);
    let b = dc_block::<2, 3>(s, a);
    tanh(s, b, drive)
}

// ------------------------------------------------------------------------------------------------
// Harmonics.h
// ------------------------------------------------------------------------------------------------

#[inline(always)]
fn cheb2(x: f32) -> f32 {
    2.0 * (x * x) - 1.0
}
#[inline(always)]
fn cheb3(x: f32) -> f32 {
    let x2 = x * x;
    (4.0 * x2 - 3.0) * x
}
#[inline(always)]
fn cheb4(x: f32) -> f32 {
    let x2 = x * x;
    8.0 * (x2 * (x2 - 1.0)) + 1.0
}
#[inline(always)]
fn cheb5(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    16.0 * x5 + (-20.0 * x3 + 5.0 * x)
}

#[inline(always)]
fn cheby_core<const K: u8>(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let b = max_ps(min_ps(x, 1.0), -1.0);
    let bound = match K {
        2 => cheb2(b),
        3 => cheb3(b),
        4 => cheb4(b),
        _ => cheb5(b),
    };
    let bound = dc_block::<0, 1>(s, bound);
    tanh(s, bound, drive)
}
pub fn cheby2(s: &mut WaveshaperState, x: f32, d: f32) -> f32 {
    cheby_core::<2>(s, x, d)
}
pub fn cheby3(s: &mut WaveshaperState, x: f32, d: f32) -> f32 {
    cheby_core::<3>(s, x, d)
}
pub fn cheby4(s: &mut WaveshaperState, x: f32, d: f32) -> f32 {
    cheby_core::<4>(s, x, d)
}
pub fn cheby5(s: &mut WaveshaperState, x: f32, d: f32) -> f32 {
    cheby_core::<5>(s, x, d)
}

/// `ChebSeries<len>::eval`.
#[inline(always)]
fn cheb_series(weights: &[f32], x: f32) -> f32 {
    let mut tm1 = 1.0f32;
    let mut tn = x;
    let mut res = weights[0] + weights[1] * x;
    for &w in &weights[2..] {
        let nxt = (2.0 * tn) * x - tm1;
        tm1 = tn;
        tn = nxt;
        res += w * tn;
    }
    res
}

const SCALE_066: f32 = 0.66;

pub fn plus12(s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let v = cheb_series(&[0.0, 0.5, 0.5], tanh_core(input * SCALE_066, drive));
    dc_block::<0, 1>(s, v)
}
pub fn plus13(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    cheb_series(&[0.0, 0.5, 0.0, 0.5], tanh_core(input * SCALE_066, drive))
}
pub fn plus14(s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let v = cheb_series(
        &[0.0, 0.5, 0.0, 0.0, 0.5],
        tanh_core(input * SCALE_066, drive),
    );
    dc_block::<0, 1>(s, v)
}
pub fn plus15(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    cheb_series(
        &[0.0, 0.5, 0.0, 0.0, 0.0, 0.5],
        tanh_core(input * SCALE_066, drive),
    )
}
pub fn plus12345(s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let v = cheb_series(
        &[0.0, 0.2, 0.2, 0.2, 0.2, 0.2],
        tanh_core(input * SCALE_066, drive),
    );
    dc_block::<0, 1>(s, v)
}
pub fn plus_saw3(s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let fac = (0.9f32 as f64 / (1.0f64 + 0.5 + 0.25)) as f32;
    let w = [0.0, -fac, fac * 0.5, -fac * 0.25];
    let v = cheb_series(&w, tanh_core(input * -SCALE_066, drive)); // flip direction
    dc_block::<0, 1>(s, v)
}
pub fn plus_sqr3(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let fac = (0.9f32 as f64 / (1.0f64 - 0.25 + 1.0 / 16.0)) as f32;
    let w = [0.0, fac, 0.0, -fac * 0.25, 0.0, fac / 16.0];
    cheb_series(&w, tanh_core(input * SCALE_066, drive))
}

// ------------------------------------------------------------------------------------------------
// Wavefolders.h
// ------------------------------------------------------------------------------------------------

/// `FolderADAA<pts>`: piecewise-linear folder with its antiderivative.
struct FolderAdaa {
    xs: Vec<f32>,
    ys: Vec<f32>,
    slopes: Vec<f32>,
    intercepts: Vec<f32>,
}

impl FolderAdaa {
    fn new(xi: &[f64], yi: &[f64]) -> Self {
        let pts = xi.len();
        let xs: Vec<f32> = xi.iter().map(|v| *v as f32).collect();
        let ys: Vec<f32> = yi.iter().map(|v| *v as f32).collect();
        let mut dxs = alloc::vec![0.0f32; pts];
        let mut slopes = alloc::vec![0.0f32; pts];
        let mut intercepts = alloc::vec![0.0f32; pts];
        intercepts[0] = -xs[0] * ys[0];
        for i in 0..pts - 1 {
            dxs[i] = xs[i + 1] - xs[i];
            slopes[i] = (ys[i + 1] - ys[i]) / dxs[i];
            let v_left = slopes[i] * dxs[i] * dxs[i] / 2.0 + ys[i] * xs[i + 1] + intercepts[i];
            let v_right = ys[i + 1] * xs[i + 1];
            intercepts[i + 1] = -v_right + v_left;
        }
        FolderAdaa {
            xs,
            ys,
            slopes,
            intercepts,
        }
    }

    #[inline(always)]
    fn evaluate(&self, x: f32) -> (f32, f32) {
        let pts = self.xs.len();
        let mut res = 0.0f32;
        let mut adres = 0.0f32;
        for i in 0..pts - 1 {
            let m = x >= self.xs[i] && x < self.xs[i + 1];
            let ox = x - self.xs[i];
            let val = self.slopes[i] * ox + self.ys[i];
            let ad_val = (ox * ox) * (self.slopes[i] * 0.5) + (self.ys[i] * x + self.intercepts[i]);
            if i == 0 {
                res = sel(m, val);
                adres = sel(m, ad_val);
            } else {
                res += sel(m, val);
                adres += sel(m, ad_val);
            }
        }
        (res, adres)
    }
}

static SINGLE_FOLD: OnceCell<FolderAdaa> = OnceCell::new();
static DUAL_FOLD: OnceCell<FolderAdaa> = OnceCell::new();
static WEST_FOLD: OnceCell<FolderAdaa> = OnceCell::new();

fn single_fold() -> &'static FolderAdaa {
    SINGLE_FOLD.get_or_init(|| FolderAdaa::new(&[-10.0, -0.7, 0.7, 10.0], &[-1.0, 1.0, -1.0, 1.0]))
}
fn dual_fold() -> &'static FolderAdaa {
    DUAL_FOLD.get_or_init(|| {
        FolderAdaa::new(
            &[-10.0, -3.0, -1.0, -0.3, 0.3, 1.0, 3.0, 10.0],
            &[-1.0, -0.9, 1.0, -1.0, 1.0, -1.0, 0.9, 1.0],
        )
    })
}
fn west_fold() -> &'static FolderAdaa {
    WEST_FOLD.get_or_init(|| {
        FolderAdaa::new(
            &[
                -10.0,
                -2.0,
                -1.0919091909190919,
                -0.815881588158816,
                -0.5986598659865987,
                -0.3598359835983597,
                -0.11981198119811971,
                0.11981198119811971,
                0.3598359835983597,
                0.5986598659865987,
                0.8158815881588157,
                1.0919091909190919,
                2.0,
                10.0,
            ],
            &[
                1.0,
                0.9,
                -0.679765619488133,
                0.5309659972270625,
                -0.6255506631744251,
                0.5991799179917987,
                -0.5990599059905986,
                0.5990599059905986,
                -0.5991799179917987,
                0.6255506631744251,
                -0.5309659972270642,
                0.679765619488133,
                -0.9,
                -1.0,
            ],
        )
    })
}

/// `WAVEFOLDER<singleFoldADAA>`.
pub fn single_fold_ws(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let f = single_fold();
    adaa::<0, 1, true>(s, x * drive, |v| f.evaluate(v))
}
/// `WAVEFOLDER<dualFoldADAA>`.
pub fn dual_fold_ws(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let f = dual_fold();
    adaa::<0, 1, true>(s, x * drive, |v| f.evaluate(v))
}
/// `WAVEFOLDER<westCoastFoldADAA>`.
pub fn west_fold_ws(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let f = west_fold();
    adaa::<0, 1, true>(s, x * drive, |v| f.evaluate(v))
}

/// `SoftOneFold`.
pub fn soft_one_fold(_s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    let y = x * drive;
    let y2 = y * y;
    let num = 0.4f32 + 0.7f32 * y2;
    y * (1.0 / num)
}

/// `LINFOLD_SSE2`.
pub fn linfold(_s: &mut WaveshaperState, input: f32, drive: f32) -> f32 {
    let mut x = input * drive;
    x *= 0.25;
    x += 0.75;
    let e = cvtps_epi32(x);
    let mut a = x - e as f32;
    a += sel(a < 0.0, 1.0);
    a *= -4.0;
    a += 2.0;
    a = fabs(a);
    a - 1.0
}

// ------------------------------------------------------------------------------------------------
// WaveshaperLUT.h / Fuzzes.h / Trigonometrics.h tables
// ------------------------------------------------------------------------------------------------

/// `WS_PM1_LUT<N>`.
#[inline(always)]
fn ws_pm1_lut<const N: usize>(table: &[f32], input: f32) -> f32 {
    let dx = N as f32 / 2.0;
    let ctr = N as f32 / 2.0;
    let ub = N as f32 - 1.0;
    let x = input * dx + ctr;
    let e = cvtps_epi32(max_ps(min_ps(x, ub), 0.0));
    let a = e as f32;
    let frac = x - a;
    let e16 = packs_epi32(e) as i32;
    // e is within [0, N - 1] after the clamp (NaN input clamps to 0 via max_ps semantics)
    let i = e16.clamp(0, N as i32 - 1) as usize;
    (1.0 - frac) * table[i] + frac * table[i + 1]
}

/// `LUTBase<N, F>`: `N + 1` samples of `F` on [-1, 1].
fn lut_base<const N: usize>(mut f: impl FnMut(f32) -> f32) -> Box<[f32]> {
    let dx = (2.0f64 / N as f64) as f32;
    let mut data = alloc::vec![0.0f32; N + 1];
    for (i, d) in data.iter_mut().enumerate() {
        let x = ((i as f32 * dx) as f64 - 1.0) as f32;
        *d = f(x);
    }
    data.into_boxed_slice()
}

/// `std::linear_congruential_engine<uint_fast32_t, 48271, 0, 2147483647>` (`minstd_rand`).
struct MinstdRand(u64);
impl MinstdRand {
    fn new(seed: u64) -> Self {
        let s = seed % 2147483647;
        MinstdRand(if s == 0 { 1 } else { s })
    }
    fn next(&mut self) -> u32 {
        self.0 = (self.0 * 48271) % 2147483647;
        self.0 as u32
    }
}

/// libc++ `std::uniform_real_distribution<float>(a, b)` driven by `minstd_rand`:
/// `generate_canonical<float, 24>` takes one draw: `(g() - 1) / 2^31`.
struct UniformRealF32 {
    a: f32,
    b: f32,
}
impl UniformRealF32 {
    fn sample(&self, g: &mut MinstdRand) -> f32 {
        let rp = 2147483646.0f32 + 1.0; // float(max - min) + 1
        let sp = (g.next() - 1) as f32;
        let canon = sp / rp;
        (self.b - self.a) * canon + self.a
    }
}

const FUZZ_SEED: u64 = 2112;

/// `FuzzTable<scale>` sampled by `LUTBase<1024>`. Upstream's generator is a function-local
/// static shared by every table built from the same `scale`: the "Fuzz" and "Fuzz Soft Clip"
/// tables both use scale 1, so whichever is first used in a process starts from the seed and
/// the other continues the sequence. This port fixes that order deterministically: "Fuzz"
/// takes the first 1025 draws and "Fuzz Soft Clip" the next 1025 (`skip_tables`), which is
/// what upstream produces whenever "Fuzz" is used first.
fn fuzz_table(scale: i32, skip_tables: usize) -> Box<[f32]> {
    let mut gen = MinstdRand::new(FUZZ_SEED);
    for _ in 0..skip_tables * 1025 {
        gen.next();
    }
    let range = (0.1f64 * scale as f64) as f32;
    let dist = UniformRealF32 {
        a: -range,
        b: range,
    };
    lut_base::<1024>(|x| x * (1.0 - range) + dist.sample(&mut gen))
}

fn fuzz_ctr_table() -> Box<[f32]> {
    let mut gen = MinstdRand::new(FUZZ_SEED);
    let b = 20.0f32;
    let dist = UniformRealF32 { a: -1.0, b: 1.0 };
    lut_base::<2048>(|x| {
        let g = (-x * x * b).exp();
        x + g * dist.sample(&mut gen)
    })
}

fn fuzz_edge_table() -> Box<[f32]> {
    let mut gen = MinstdRand::new(FUZZ_SEED);
    let dist = UniformRealF32 { a: -1.0, b: 1.0 };
    lut_base::<2048>(|x| {
        let g = x * x * x * x;
        (0.85 * x as f64 + 0.15 * g as f64 * dist.sample(&mut gen) as f64) as f32
    })
}

fn sin_plus_x(x: f32) -> f32 {
    (x as f64 - (x as f64 * PI).sin()) as f32
}
fn sin_nx_plus_x_bound(t: i32, x: f32) -> f32 {
    let z = 1.0 - fabs(x);
    let r = z as f64 * (x as f64 * PI * t as f64).sin();
    (r + x as f64) as f32
}
fn sin_nx(t: i32, x: f32) -> f32 {
    (x as f64 * PI * t as f64).sin() as f32
}
fn sin_nx_bound(t: i32, x: f32) -> f32 {
    let z = 1.0 - fabs(x);
    (z as f64 * (x as f64 * PI * t as f64).sin()) as f32
}

/// Lazily built LUT for each table-driven type (index = type - FUZZ).
static LUTS: [OnceCell<Box<[f32]>>; 16] = [const { OnceCell::new() }; 16];

fn lut(ty: i32) -> &'static [f32] {
    use wst::*;
    let idx = (ty - FUZZ) as usize;
    LUTS[idx].get_or_init(|| match ty {
        FUZZ => fuzz_table(1, 0),
        FUZZSOFT => fuzz_table(1, 1),
        FUZZHEAVY => fuzz_table(3, 0),
        FUZZCTR => fuzz_ctr_table(),
        FUZZSOFTEDGE => fuzz_edge_table(),
        SINPX => lut_base::<1024>(sin_plus_x),
        SIN2XPB => lut_base::<2048>(|x| sin_nx_plus_x_bound(2, x)),
        SIN3XPB => lut_base::<2048>(|x| sin_nx_plus_x_bound(3, x)),
        SIN7XPB => lut_base::<2048>(|x| sin_nx_plus_x_bound(7, x)),
        SIN10XPB => lut_base::<2048>(|x| sin_nx_plus_x_bound(10, x)),
        CYC2 => lut_base::<2048>(|x| sin_nx(2, x)),
        CYC7 => lut_base::<2048>(|x| sin_nx(7, x)),
        CYC10 => lut_base::<2048>(|x| sin_nx(10, x)),
        CYC2BOUND => lut_base::<2048>(|x| sin_nx_bound(2, x)),
        CYC7BOUND => lut_base::<2048>(|x| sin_nx_bound(7, x)),
        _ => lut_base::<2048>(|x| sin_nx_bound(10, x)),
    })
}

/// `TableEval<F, N, C, block>` where `TY` selects F/N/C/block.
fn table_eval<const TY: i32>(s: &mut WaveshaperState, x: f32, drive: f32) -> f32 {
    use wst::*;
    let t = lut(TY);
    match TY {
        FUZZ | FUZZHEAVY => {
            let c = clip(s, x, drive);
            dc_block::<0, 1>(s, ws_pm1_lut::<1024>(t, c))
        }
        FUZZSOFT => {
            let c = tanh_core(x, drive);
            dc_block::<0, 1>(s, ws_pm1_lut::<1024>(t, c))
        }
        FUZZCTR | FUZZSOFTEDGE => {
            let c = tanh_core(x, drive);
            dc_block::<0, 1>(s, ws_pm1_lut::<2048>(t, c))
        }
        SINPX => ws_pm1_lut::<1024>(t, clip(s, x, drive)),
        _ => ws_pm1_lut::<2048>(t, clip(s, x, drive)),
    }
}

/// Build every lazily computed table now (call off the audio thread, e.g. at engine init).
pub fn prepare_tables() {
    let _ = ws_tables::table(wst::SINE);
    for ty in wst::FUZZ..=wst::CYC10BOUND {
        let _ = lut(ty);
    }
    let _ = (single_fold(), dual_fold(), west_fold());
}

// ------------------------------------------------------------------------------------------------
// dispatch
// ------------------------------------------------------------------------------------------------

/// `GetQuadWaveshaper(type)`: `None` for Off or out of range.
pub fn get_waveshaper(ty: i32) -> Option<WaveshaperFn> {
    use wst::*;
    let f: WaveshaperFn = match ty {
        SOFT => tanh,
        ZAMSAT => zamsat,
        HARD => clip,
        ASYM => asym,
        OJD => ojd,
        SINE => sinus::<false>,
        DIGITAL => digi,
        CHEBY2 => cheby2,
        CHEBY3 => cheby3,
        CHEBY4 => cheby4,
        CHEBY5 => cheby5,
        ADD12 => plus12,
        ADD13 => plus13,
        ADD14 => plus14,
        ADD15 => plus15,
        ADD12345 => plus12345,
        ADDSAW3 => plus_saw3,
        ADDSQR3 => plus_sqr3,
        FWRECTIFY => adaa_full_wave,
        SOFTRECT => adaa_softrect_wave,
        POSWAV => adaa_pos_wave,
        NEGWAV => adaa_neg_wave,
        SOFTFOLD => soft_one_fold,
        SINGLEFOLD => single_fold_ws,
        DUALFOLD => dual_fold_ws,
        WESTFOLD => west_fold_ws,
        LINEARFOLD => linfold,
        SINEFOLD => sinus::<true>,
        FUZZ => table_eval::<FUZZ>,
        FUZZHEAVY => table_eval::<FUZZHEAVY>,
        FUZZCTR => table_eval::<FUZZCTR>,
        FUZZSOFT => table_eval::<FUZZSOFT>,
        FUZZSOFTEDGE => table_eval::<FUZZSOFTEDGE>,
        SINPX => table_eval::<SINPX>,
        SIN2XPB => table_eval::<SIN2XPB>,
        SIN3XPB => table_eval::<SIN3XPB>,
        SIN7XPB => table_eval::<SIN7XPB>,
        SIN10XPB => table_eval::<SIN10XPB>,
        CYC2 => table_eval::<CYC2>,
        CYC7 => table_eval::<CYC7>,
        CYC10 => table_eval::<CYC10>,
        CYC2BOUND => table_eval::<CYC2BOUND>,
        CYC7BOUND => table_eval::<CYC7BOUND>,
        CYC10BOUND => table_eval::<CYC10BOUND>,
        _ => return None,
    };
    Some(f)
}

/// `initializeWaveshaperRegister`: every type starts from zeroed registers.
pub fn initialize_waveshaper_register(_ty: i32, r: &mut [f32; N_WAVESHAPER_REGISTERS]) {
    *r = [0.0; N_WAVESHAPER_REGISTERS];
}

// ------------------------------------------------------------------------------------------------
// drive handling (QuadFilterChain)
// ------------------------------------------------------------------------------------------------

/// The per-voice waveshaper stage of the filter chain: the half-sample average in front of the
/// shaper (`wsLPF = 0.5 * (wsLPF + x)`), the drive ramp (`Drive += dDrive`) and the state.
/// Mirrors `SurgeVoice::SetQFB` / `GetQFB`: each block starts from the previous block's *target*
/// drive (`FBP.Drive`) and ramps to the new one with `dDrive = (new - old) * BLOCK_SIZE_OS_INV`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WaveshaperUnit {
    pub state: WaveshaperState,
    pub ws_lpf: f32,
    pub drive: f32,
    pub d_drive: f32,
    /// `FBP.Drive`: the target of the previous block.
    pub last_drive_target: f32,
}

impl WaveshaperUnit {
    /// Block start. `drive_target` is linear (`db_to_linear(drive)`), `block_size_inv` is
    /// `BLOCK_SIZE_OS_INV`. Sets `init` as `SetQFB` does.
    pub fn begin_block(&mut self, drive_target: f32, block_size_inv: f32) {
        self.drive = self.last_drive_target;
        self.d_drive = (drive_target - self.last_drive_target) * block_size_inv;
        self.last_drive_target = drive_target;
        self.state.init = true;
    }
    /// One sample (`wsLPF` average, drive step, shaper).
    #[inline]
    pub fn process(&mut self, f: WaveshaperFn, x: f32) -> f32 {
        self.ws_lpf = 0.5 * (self.ws_lpf + x);
        self.drive += self.d_drive;
        f(&mut self.state, self.ws_lpf, self.drive)
    }
}
