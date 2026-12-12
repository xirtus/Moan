// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-waveshapers (`WaveshaperConfiguration.h`, `QuadWaveshaper*.h`, `Saturators.h`,
//! `Effects.h`, `Harmonics.h`, `Rectifiers.h`, `Wavefolders.h`, `Fuzzes.h`, `Trigonometrics.h`,
//! `ADAA.h`, `DCBlocker.h`, `WaveshaperLUT.h`, `WaveshaperTables.h`).
//! Copyright the Surge Synth Team; Vember Audio (pre-2018).
//!
//! The SSE four-lane shapers are evaluated lane by lane with identical arithmetic. `rcp_ps`
//! (an approximate reciprocal) is replaced by an exact division.
// TODO(dedupe): move to core::bb (or the filters crate once its waveshaper API lands)

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// sst `WaveshaperType` (index = stored parameter value).
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WsType {
    none = 0,
    soft,
    hard,
    asym,
    sine,
    digital,
    cheby2,
    cheby3,
    cheby4,
    cheby5,
    fwrectify,
    poswav,
    negwav,
    softrect,
    singlefold,
    dualfold,
    westfold,
    add12,
    add13,
    add14,
    add15,
    add12345,
    addsaw3,
    addsqr3,
    fuzz,
    fuzzsoft,
    fuzzheavy,
    fuzzctr,
    fuzzsoftedge,
    sinpx,
    sin2xpb,
    sin3xpb,
    sin7xpb,
    sin10xpb,
    cyc2,
    cyc7,
    cyc10,
    cyc2bound,
    cyc7bound,
    cyc10bound,
    zamsat,
    ojd,
    softfold,
    linearfold,
    sinefold,
}

pub const N_WS_TYPES: i32 = 45;

impl WsType {
    pub fn from_i32(i: i32) -> WsType {
        if !(0..N_WS_TYPES).contains(&i) {
            return WsType::none;
        }
        // SAFETY: repr(i32) contiguous 0..N_WS_TYPES
        unsafe { core::mem::transmute::<i32, WsType>(i) }
    }
}

/// sst `QuadWaveshaperState` for one lane: registers R[0..4] and the `init` mask.
#[derive(Clone, Copy, Debug)]
pub struct WsLane {
    pub r: [f32; 4],
    pub init: bool,
}

impl Default for WsLane {
    fn default() -> Self {
        Self {
            r: [0.0; 4],
            init: true,
        }
    }
}

/// Four lanes of waveshaper state (the SSE register width).
pub type WsState = [WsLane; 4];

/// `initializeWaveshaperRegister` + `init = all-ones`.
pub fn ws_state_reset(s: &mut WsState) {
    for l in s.iter_mut() {
        *l = WsLane::default();
    }
}

/// `_mm_cvtps_epi32`: round half to even. Out-of-range values saturate (NEON behaviour).
#[inline]
pub fn cvtps(x: f32) -> i32 {
    if x.is_nan() {
        return 0;
    }
    if x >= 2147483520.0 {
        return i32::MAX;
    }
    if x <= -2147483648.0 {
        return i32::MIN;
    }
    if x.abs() >= 8388608.0 {
        return x as i32;
    }
    let m = if x >= 0.0 {
        8388608.0f32
    } else {
        -8388608.0f32
    };
    ((x + m) - m) as i32
}

/// Global tables (`WaveshaperTables`) plus the static LUTs of the table-evaluated shapers.
pub struct WsTables {
    /// soft, hard, asym, sine, digital (1024 entries each, -16..16 at 32/unit)
    pub soft: [f32; 1024],
    pub hard: [f32; 1024],
    pub asym: [f32; 1024],
    pub sine: [f32; 1024],
    pub digital: [f32; 1024],
    fuzz: Vec<f32>,
    fuzzsoft: Vec<f32>,
    fuzzheavy: Vec<f32>,
    fuzzctr: Vec<f32>,
    fuzzedge: Vec<f32>,
    sinpx: Vec<f32>,
    sin2xpb: Vec<f32>,
    sin3xpb: Vec<f32>,
    sin7xpb: Vec<f32>,
    sin10xpb: Vec<f32>,
    cyc2: Vec<f32>,
    cyc7: Vec<f32>,
    cyc10: Vec<f32>,
    cyc2b: Vec<f32>,
    cyc7b: Vec<f32>,
    cyc10b: Vec<f32>,
    single: Folder,
    dual: Folder,
    west: Folder,
}

fn shafted_tanh(x: f64) -> f64 {
    (x.exp() - (-x * 1.2).exp()) / (x.exp() + (-x).exp())
}

/// libc++ `minstd_rand`-style engine (a = 48271) + `uniform_real_distribution<float>`.
struct MinStd {
    s: u64,
}
impl MinStd {
    fn new(seed: u64) -> Self {
        Self {
            s: seed % 2147483647,
        }
    }
    fn next(&mut self) -> u64 {
        self.s = (self.s * 48271) % 2147483647;
        self.s
    }
    /// `uniform_real_distribution<float>(a, b)(gen)` as implemented by libc++.
    fn uniform(&mut self, a: f32, b: f32) -> f32 {
        let c = (self.next() - 1) as f32 / 2147483646.0f32;
        (b - a) * c + a
    }
}

/// `LUTBase<N, F>`: N+1 samples of F on [-1, 1].
fn lut<F: FnMut(f32) -> f32>(n: usize, mut f: F) -> Vec<f32> {
    let dx = 2.0f32 / n as f32;
    let mut v = vec![0.0f32; n + 1];
    for (i, d) in v.iter_mut().enumerate() {
        let x = ((i as f32 * dx) as f64 - 1.0) as f32;
        *d = f(x);
    }
    v
}

fn fuzz_table(scale: i32, gen: &mut MinStd) -> Vec<f32> {
    let range = (0.1 * scale as f64) as f32;
    lut(1024, |x| x * (1.0 - range) + gen.uniform(-range, range))
}

fn sin_nx_plus_x_bound(t: i32) -> impl FnMut(f32) -> f32 {
    move |x| {
        let z = 1.0 - x.abs();
        let r = z as f64 * (x as f64 * PI * t as f64).sin();
        (r + x as f64) as f32
    }
}
fn sin_nx(t: i32) -> impl FnMut(f32) -> f32 {
    move |x| (x as f64 * PI * t as f64).sin() as f32
}
fn sin_nx_bound(t: i32) -> impl FnMut(f32) -> f32 {
    move |x| {
        let z = 1.0 - x.abs();
        (z as f64 * (x as f64 * PI * t as f64).sin()) as f32
    }
}

impl WsTables {
    /// Builds every table. Allocates: call from an effect's constructor.
    ///
    /// Upstream the fuzz tables are lazily built function-local statics; `wst_fuzz` and
    /// `wst_fuzzsoft` share one RNG, so their content depends on which is used first in the
    /// process. Here `fuzz` is always drawn first, then `fuzzsoft`.
    pub fn new_boxed() -> Box<Self> {
        let mut soft = [0.0f32; 1024];
        let mut hard = [0.0f32; 1024];
        let mut asym = [0.0f32; 1024];
        let mut sine = [0.0f32; 1024];
        let mut digital = [0.0f32; 1024];
        let mult = 1.0 / 32.0;
        for i in 0..1024 {
            let x = (i as f64 - 512.0) * mult;
            soft[i] = x.tanh() as f32;
            let mut h = (x.abs().powf(5.0)).tanh().powf(0.2) as f32;
            if x < 0.0 {
                h = -h;
            }
            hard[i] = h;
            asym[i] = ((shafted_tanh(x + 0.5) as f32) as f64 - shafted_tanh(0.5)) as f32;
            sine[i] = ((i as f64 - 512.0) * PI / 512.0).sin() as f32;
            digital[i] = x.tanh() as f32;
        }
        let mut g1 = MinStd::new(2112);
        let fuzz = fuzz_table(1, &mut g1);
        let fuzzsoft = fuzz_table(1, &mut g1);
        let mut g3 = MinStd::new(2112);
        let fuzzheavy = fuzz_table(3, &mut g3);
        let mut gc = MinStd::new(2112);
        let fuzzctr = lut(2048, |x| {
            let b = 20.0f32;
            let g = (-x * x * b).exp();
            x + g * gc.uniform(-1.0, 1.0)
        });
        let mut ge = MinStd::new(2112);
        let fuzzedge = lut(2048, |x| {
            let g = x * x * x * x;
            (0.85 * x as f64 + 0.15 * g as f64 * ge.uniform(-1.0, 1.0) as f64) as f32
        });
        Box::new(Self {
            soft,
            hard,
            asym,
            sine,
            digital,
            fuzz,
            fuzzsoft,
            fuzzheavy,
            fuzzctr,
            fuzzedge,
            sinpx: lut(1024, |x| (x as f64 - (x as f64 * PI).sin()) as f32),
            sin2xpb: lut(2048, sin_nx_plus_x_bound(2)),
            sin3xpb: lut(2048, sin_nx_plus_x_bound(3)),
            sin7xpb: lut(2048, sin_nx_plus_x_bound(7)),
            sin10xpb: lut(2048, sin_nx_plus_x_bound(10)),
            cyc2: lut(2048, sin_nx(2)),
            cyc7: lut(2048, sin_nx(7)),
            cyc10: lut(2048, sin_nx(10)),
            cyc2b: lut(2048, sin_nx_bound(2)),
            cyc7b: lut(2048, sin_nx_bound(7)),
            cyc10b: lut(2048, sin_nx_bound(10)),
            single: Folder::new(&[-10.0, -0.7, 0.7, 10.0], &[-1.0, 1.0, -1.0, 1.0]),
            dual: Folder::new(
                &[-10.0, -3.0, -1.0, -0.3, 0.3, 1.0, 3.0, 10.0],
                &[-1.0, -0.9, 1.0, -1.0, 1.0, -1.0, 0.9, 1.0],
            ),
            west: Folder::new(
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
            ),
        })
    }

    /// sst `lookup_waveshape(wst_soft, x)` (double-precision arguments as upstream).
    pub fn lookup_soft(&self, x: f64) -> f64 {
        let x = x * 32.0 + 512.0;
        let e = x as i32;
        let a = (x - e as f64) as f32;
        if e > 0x3fd {
            return 1.0;
        }
        if e < 1 {
            return -1.0;
        }
        ((1.0 - a) * self.soft[(e & 0x3ff) as usize] + a * self.soft[((e + 1) & 0x3ff) as usize])
            as f64
    }

    /// Generic `lookup_waveshape` on one of the five filled global tables (others are zero
    /// upstream).
    pub fn lookup(&self, t: WsType, x: f32) -> f32 {
        let tbl: &[f32; 1024] = match t {
            WsType::soft => &self.soft,
            WsType::hard => &self.hard,
            WsType::asym => &self.asym,
            WsType::sine => &self.sine,
            WsType::digital => &self.digital,
            _ => return 0.0,
        };
        let x = x * 32.0 + 512.0;
        let e = x as i32;
        let a = x - e as f32;
        if e > 0x3fd {
            return 1.0;
        }
        if e < 1 {
            return -1.0;
        }
        (1.0 - a) * tbl[(e & 0x3ff) as usize] + a * tbl[((e + 1) & 0x3ff) as usize]
    }
}

// ---------------------------------------------------------------------------------------------
// lane kernels

#[inline]
fn clip(x: f32, drive: f32) -> f32 {
    (x * drive).min(1.0).max(-1.0)
}

#[inline]
fn tanh_ws(x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let xx = x * x;
    let denom = 27.0 + 9.0 * xx;
    let y = x * (27.0 + xx);
    let y = y * (1.0 / denom);
    y.min(1.0).max(-1.0)
}

#[inline]
fn dc_block(s: &mut WsLane, r1: usize, r2: usize, x: f32) -> f32 {
    let fac = 0.9999f32;
    let dx = x - s.r[r1];
    let filtval = dx + fac * s.r[r2];
    s.r[r1] = x;
    s.r[r2] = filtval;
    s.init = false;
    filtval
}

#[inline]
fn adaa<F: Fn(f32) -> (f32, f32)>(
    s: &mut WsLane,
    x: f32,
    xr: usize,
    ar: usize,
    update_init: bool,
    fad: F,
) -> f32 {
    let x_prior = s.r[xr];
    let ad_prior = s.r[ar];
    let (f, ad) = fad(x);
    let dx = x - x_prior;
    let dad = ad - ad_prior;
    let tol = 0.0001f32;
    let ltt = (dx < tol && dx > -tol) || s.init;
    let r = if ltt { f } else { dad * (1.0 / dx) };
    s.r[xr] = x;
    s.r[ar] = ad;
    if update_init {
        s.init = false;
    }
    r
}

/// `WS_LUT<32, 512, 0x3ff>`
#[inline]
fn ws_lut(table: &[f32; 1024], x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let x = x * 32.0 + 512.0;
    let e = cvtps(x);
    let a = x - e as f32;
    let e = e.clamp(0, 0x3fe) as usize;
    (1.0 - a) * table[e & 0x3ff] + a * table[(e + 1) & 0x3ff]
}

/// `WS_PM1_LUT<N>`
#[inline]
fn ws_pm1_lut(table: &[f32], n: usize, x: f32) -> f32 {
    let half = n as f32 / 2.0;
    let x = x * half + half;
    let e = cvtps(x.min(n as f32 - 1.0).max(0.0));
    let frac = x - e as f32;
    let e = e as usize;
    (1.0 - frac) * table[e] + frac * table[e + 1]
}

#[inline]
fn sinus<const FOLD: bool>(sine: &[f32; 1024], x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let x = x * 256.0 + 512.0;
    let e = cvtps(x);
    let a = x - e as f32;
    let e = if FOLD {
        (e & 0x3ff) as usize
    } else {
        e.clamp(0, 0x3fe) as usize
    };
    (1.0 - a) * sine[e & 0x3ff] + a * sine[(e + 1) & 0x3ff]
}

#[inline]
fn digi(x: f32, drive: f32) -> f32 {
    let invdrive = 1.0 / drive;
    let a = cvtps(0.5 + invdrive * (16.0 * x));
    drive * (0.0625 * (a as f32 - 0.5))
}

#[inline]
fn ojd(x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let den_low = 1.0f32 / (4.0 * (1.0 - 0.3f32));
    let den_high = 1.0f32 / (4.0 * (1.0 - 0.9f32));
    let mask_neg = x <= -1.7;
    let mask_pos = x >= 1.1;
    let mask_low = !mask_neg && x < -0.3;
    let mask_high = !mask_pos && x > 0.9;
    let mask_mid = x >= -0.3 && x <= 0.9;
    let xlow = x - -0.3f32;
    let v_low = xlow + den_low * (xlow * xlow) + -0.3f32;
    let xhi = x - 0.9f32;
    let v_hi = xhi - den_high * (xhi * xhi) + 0.9f32;
    let m = |b: bool, v: f32| if b { v } else { 0.0 };
    ((m(mask_neg, -1.0) + m(mask_low, v_low)) + (m(mask_high, v_hi) + m(mask_pos, 1.0)))
        + m(mask_mid, x)
}

#[inline]
fn zamsat(x: f32, drive: f32) -> f32 {
    let x = clip(x, drive);
    let sgn = if x >= 0.0 { 1.0 } else { -1.0 };
    2.0 * x - sgn * (x * x)
}

#[inline]
fn cheb2(x: f32) -> f32 {
    2.0 * (x * x) - 1.0
}
#[inline]
fn cheb3(x: f32) -> f32 {
    let x2 = x * x;
    (4.0 * x2 - 3.0) * x
}
#[inline]
fn cheb4(x: f32) -> f32 {
    let x2 = x * x;
    8.0 * (x2 * (x2 - 1.0)) + 1.0
}
#[inline]
fn cheb5(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    16.0 * x5 + (-20.0 * x3 + 5.0 * x)
}

#[inline]
fn cheb_series(w: &[f32], x: f32) -> f32 {
    let mut tm1 = 1.0f32;
    let mut tn = x;
    let mut res = w[0] + w[1] * x;
    for &wi in w.iter().skip(2) {
        let nxt = (2.0 * tn) * x - tm1;
        tm1 = tn;
        tn = nxt;
        res += wi * tn;
    }
    res
}

#[inline]
fn k_posrect(x: f32) -> (f32, f32) {
    let f = if x >= 0.0 { x } else { 0.0 };
    (f, 0.5 * (f * f))
}
#[inline]
fn k_negrect(x: f32) -> (f32, f32) {
    let f = if x <= 0.0 { x } else { 0.0 };
    (f, 0.5 * (f * f))
}
#[inline]
fn k_fwrect(x: f32) -> (f32, f32) {
    let sgn = if x >= 0.0 { 1.0 } else { -1.0 };
    let f = sgn * x;
    (f, f * (x * 0.5))
}
#[inline]
fn k_softrect(x: f32) -> (f32, f32) {
    let sgn = if x >= 0.0 { 1.0f32 } else { -1.0 };
    (2.0 * (sgn * x) - 1.0, sgn * (x * x) - x)
}

/// `FolderADAA<pts>`.
pub struct Folder {
    xs: Vec<f32>,
    ys: Vec<f32>,
    slopes: Vec<f32>,
    intercepts: Vec<f32>,
}

impl Folder {
    fn new(xi: &[f64], yi: &[f64]) -> Self {
        let pts = xi.len();
        let xs: Vec<f32> = xi.iter().map(|&v| v as f32).collect();
        let ys: Vec<f32> = yi.iter().map(|&v| v as f32).collect();
        let mut slopes = vec![0.0f32; pts];
        let mut dxs = vec![0.0f32; pts];
        let mut intercepts = vec![0.0f32; pts];
        intercepts[0] = -xs[0] * ys[0];
        for i in 0..pts - 1 {
            dxs[i] = xs[i + 1] - xs[i];
            slopes[i] = (ys[i + 1] - ys[i]) / dxs[i];
            let v_left = slopes[i] * dxs[i] * dxs[i] / 2.0 + ys[i] * xs[i + 1] + intercepts[i];
            let v_right = ys[i + 1] * xs[i + 1];
            intercepts[i + 1] = -v_right + v_left;
        }
        Self {
            xs,
            ys,
            slopes,
            intercepts,
        }
    }
    #[inline]
    fn evaluate(&self, x: f32) -> (f32, f32) {
        let mut res = 0.0f32;
        let mut adres = 0.0f32;
        for i in 0..self.xs.len() - 1 {
            let in_range = x >= self.xs[i] && x < self.xs[i + 1];
            let ox = x - self.xs[i];
            let val = self.slopes[i] * ox + self.ys[i];
            let adval = (ox * ox) * (self.slopes[i] * 0.5) + (self.ys[i] * x + self.intercepts[i]);
            if i == 0 {
                res = if in_range { val } else { 0.0 };
                adres = if in_range { adval } else { 0.0 };
            } else {
                res += if in_range { val } else { 0.0 };
                adres += if in_range { adval } else { 0.0 };
            }
        }
        (res, adres)
    }
}

#[inline]
fn soft_one_fold(x: f32, drive: f32) -> f32 {
    let y = x * drive;
    let y2 = y * y;
    let num = 0.4 + 0.7 * y2;
    y * (1.0 / num)
}

#[inline]
fn linfold(x: f32, drive: f32) -> f32 {
    let x = x * drive;
    let x = x * 0.25;
    let x = x + 0.75;
    let e = cvtps(x);
    let mut a = x - e as f32;
    if a < 0.0 {
        a += 1.0;
    }
    a *= -4.0;
    a += 2.0;
    a = a.abs();
    a - 1.0
}

const SCALE: f32 = 0.66;

impl WsTables {
    /// One lane of `GetQuadWaveshaper(t)(state, x, drive)`. Returns `None` for `wst_none`.
    #[inline]
    pub fn shape(&self, t: WsType, s: &mut WsLane, x: f32, drive: f32) -> f32 {
        use WsType::*;
        match t {
            none => x,
            soft => tanh_ws(x, drive),
            zamsat => self::zamsat(x, drive),
            hard => clip(x, drive),
            asym => ws_lut(&self.asym, x, drive),
            ojd => self::ojd(x, drive),
            sine => sinus::<false>(&self.sine, x, drive),
            digital => digi(x, drive),
            cheby2 | cheby3 | cheby4 | cheby5 => {
                let b = x.min(1.0).max(-1.0);
                let k = match t {
                    cheby2 => cheb2(b),
                    cheby3 => cheb3(b),
                    cheby4 => cheb4(b),
                    _ => cheb5(b),
                };
                let k = dc_block(s, 0, 1, k);
                tanh_ws(k, drive)
            }
            add12 => {
                let v = cheb_series(&[0.0, 0.5, 0.5], tanh_ws(x * SCALE, drive));
                dc_block(s, 0, 1, v)
            }
            add13 => cheb_series(&[0.0, 0.5, 0.0, 0.5], tanh_ws(x * SCALE, drive)),
            add14 => {
                let v = cheb_series(&[0.0, 0.5, 0.0, 0.0, 0.5], tanh_ws(x * SCALE, drive));
                dc_block(s, 0, 1, v)
            }
            add15 => cheb_series(&[0.0, 0.5, 0.0, 0.0, 0.0, 0.5], tanh_ws(x * SCALE, drive)),
            add12345 => {
                let v = cheb_series(&[0.0, 0.2, 0.2, 0.2, 0.2, 0.2], tanh_ws(x * SCALE, drive));
                dc_block(s, 0, 1, v)
            }
            addsaw3 => {
                let fac = (0.9f32 as f64 / (1.0 + 0.5 + 0.25)) as f32;
                let v = cheb_series(
                    &[0.0, -fac, fac * 0.5, -fac * 0.25],
                    tanh_ws(x * -SCALE, drive),
                );
                dc_block(s, 0, 1, v)
            }
            addsqr3 => {
                let fac = (0.9f32 as f64 / (1.0 - 0.25 + 1.0 / 16.0)) as f32;
                cheb_series(
                    &[0.0, fac, 0.0, -fac * 0.25, 0.0, fac / 16.0],
                    tanh_ws(x * SCALE, drive),
                )
            }
            fwrectify => adaa(s, clip(x, drive), 0, 1, true, k_fwrect),
            softrect => {
                let a = adaa(s, x, 0, 1, false, k_softrect);
                let d = dc_block(s, 2, 3, a);
                tanh_ws(d, drive)
            }
            poswav => adaa(s, clip(x, drive), 0, 1, true, k_posrect),
            negwav => adaa(s, clip(x, drive), 0, 1, true, k_negrect),
            softfold => soft_one_fold(x, drive),
            singlefold => adaa(s, x * drive, 0, 1, true, |v| self.single.evaluate(v)),
            dualfold => adaa(s, x * drive, 0, 1, true, |v| self.dual.evaluate(v)),
            westfold => adaa(s, x * drive, 0, 1, true, |v| self.west.evaluate(v)),
            linearfold => linfold(x, drive),
            sinefold => sinus::<true>(&self.sine, x, drive),
            fuzz => dc_block(s, 0, 1, ws_pm1_lut(&self.fuzz, 1024, clip(x, drive))),
            fuzzheavy => dc_block(s, 0, 1, ws_pm1_lut(&self.fuzzheavy, 1024, clip(x, drive))),
            fuzzctr => dc_block(s, 0, 1, ws_pm1_lut(&self.fuzzctr, 2048, tanh_ws(x, drive))),
            fuzzsoft => dc_block(s, 0, 1, ws_pm1_lut(&self.fuzzsoft, 1024, tanh_ws(x, drive))),
            fuzzsoftedge => dc_block(s, 0, 1, ws_pm1_lut(&self.fuzzedge, 2048, tanh_ws(x, drive))),
            sinpx => ws_pm1_lut(&self.sinpx, 1024, clip(x, drive)),
            sin2xpb => ws_pm1_lut(&self.sin2xpb, 2048, clip(x, drive)),
            sin3xpb => ws_pm1_lut(&self.sin3xpb, 2048, clip(x, drive)),
            sin7xpb => ws_pm1_lut(&self.sin7xpb, 2048, clip(x, drive)),
            sin10xpb => ws_pm1_lut(&self.sin10xpb, 2048, clip(x, drive)),
            cyc2 => ws_pm1_lut(&self.cyc2, 2048, clip(x, drive)),
            cyc7 => ws_pm1_lut(&self.cyc7, 2048, clip(x, drive)),
            cyc10 => ws_pm1_lut(&self.cyc10, 2048, clip(x, drive)),
            cyc2bound => ws_pm1_lut(&self.cyc2b, 2048, clip(x, drive)),
            cyc7bound => ws_pm1_lut(&self.cyc7b, 2048, clip(x, drive)),
            cyc10bound => ws_pm1_lut(&self.cyc10b, 2048, clip(x, drive)),
        }
    }

    /// Four-lane form (`QuadWaveshaperPtr`).
    #[inline]
    pub fn shape4(&self, t: WsType, s: &mut WsState, x: [f32; 4], drive: [f32; 4]) -> [f32; 4] {
        [
            self.shape(t, &mut s[0], x[0], drive[0]),
            self.shape(t, &mut s[1], x[1], drive[1]),
            self.shape(t, &mut s[2], x[2], drive[2]),
            self.shape(t, &mut s[3], x[3], drive[3]),
        ]
    }
}

/// `true` if `GetQuadWaveshaper(t)` is non-null.
pub fn has_shaper(t: WsType) -> bool {
    t != WsType::none
}
