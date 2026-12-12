// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of the sst-basic-blocks / sst-filters / vembertech primitives the osc-b
//! oscillators need, ported faithfully (scalar or `[f32; 4]`-lane arithmetic identical to the
//! SIMD originals).
//!
//! Upstream files (all GPL-3.0-or-later, Copyright 2019-2026 Paul Walker and the Surge Synth Team;
//! pre-2018 parts Claes Johanson / Vember Audio):
//! - sst-basic-blocks `dsp/FastMath.h`, `dsp/Lag.h`, `dsp/BlockInterpolators.h` (`lipol_sse`),
//!   `dsp/OscillatorDriftUnisonCharacter.h` (`DriftLFO`, `CharacterFilter`, `UnisonSetup`),
//!   `dsp/QuadratureOscillators.h` (`SurgeQuadrOsc`, `SurgeQuadrOscRamped`),
//!   `dsp/SSESincDelayLine.h`, `mechanics/simd-ops.h` (`sum_ps_to_ss`)
//! - sst-filters `BiquadFilter.h`, `HalfRateFilter.h`
//! - libc++ `std::minstd_rand` + `std::uniform_real_distribution<float>` (as used by Surge).
//!
// TODO(dedupe): move to core::bb
#![allow(dead_code, clippy::excessive_precision)]

use symp_riptide_core::consts::*;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const PI_F64: f64 = core::f64::consts::PI;
/// `RAND_MAX` of the C library Surge runs on (Apple / glibc: 2^31 - 1).
pub const RAND_MAX: i32 = 0x7fff_ffff;

// ---------------------------------------------------------------------------------------------
// FastMath.h
// ---------------------------------------------------------------------------------------------

/// JUCE6 Pade approximation of sin, valid in [-PI, PI] (`fastsin` / `fastsinSSE`, which give
/// bit-identical results).
#[inline]
pub fn fastsin(x: f32) -> f32 {
    let x2 = x * x;
    let num = -1.0f32
        * (x * ((x2 * (1640635920.0f32 + x2 * ((x2 * 479249.0f32) - 52785432.0f32)))
            - 11511339840.0f32));
    let den = 11511339840.0f32 + x2 * (277920720.0f32 + x2 * (3177720.0f32 + x2 * 18361.0f32));
    num / den
}

/// JUCE6 Pade approximation of cos, valid in [-PI, PI] (`fastcos` / `fastcosSSE`).
#[inline]
pub fn fastcos(x: f32) -> f32 {
    let x2 = x * x;
    let num = 39251520.0f32 - x2 * (18471600.0f32 + x2 * ((14615.0f32 * x2) - 1075032.0f32));
    let den = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
    num / den
}

/// Scalar `clampToPiRange`: push x into [-PI, PI] periodically.
#[inline]
pub fn clamp_to_pi_range(x: f32) -> f32 {
    if (x as f64) <= PI_F64 && (x as f64) >= -PI_F64 {
        return x;
    }
    let y = (x as f64 + PI_F64) as f32; // so now I am 0,2PI
    const OO2P: f32 = (1.0 / (2.0 * PI_F64)) as f32;
    let mut p = (y as f64 - 2.0 * PI_F64 * ((y * OO2P) as i32) as f64) as f32;
    if p < 0.0 {
        p = (p as f64 + 2.0 * PI_F64) as f32;
    }
    (p as f64 - PI_F64) as f32
}

/// One lane of `clampToPiRangeSSE` (pure float arithmetic, no early-out).
#[inline]
pub fn clamp_to_pi_range_sse(x: f32) -> f32 {
    const MPI: f32 = PI_F64 as f32;
    const M2PI: f32 = (2.0 * PI_F64) as f32;
    const OO2P: f32 = (1.0 / (2.0 * PI_F64)) as f32;
    let y = x + MPI;
    let yip = cvtt(y * OO2P) as f32;
    let mut p = y - M2PI * yip;
    if p < 0.0 {
        p += M2PI;
    }
    p - MPI
}

/// `_mm_cvttps_epi32` on one lane: truncation, with the x86 "integer indefinite" value for
/// out-of-range input.
#[inline]
pub fn cvtt(x: f32) -> i32 {
    if x.is_nan() || x >= 2147483648.0 || x < -2147483648.0 {
        i32::MIN
    } else {
        x as i32
    }
}

/// `fastexp`, valid in [-6, 4].
#[inline]
pub fn fastexp(x: f32) -> f32 {
    let num = 1680.0f32 + x * (840.0f32 + x * (180.0f32 + x * (20.0f32 + x)));
    let den = 1680.0f32 + x * (-840.0f32 + x * (180.0f32 + x * (-20.0f32 + x)));
    num / den
}

// ---------------------------------------------------------------------------------------------
// Lag.h (SurgeLag = OnePoleLag with legacy names), for f32 and f64
// ---------------------------------------------------------------------------------------------

macro_rules! surge_lag {
    ($name:ident, $t:ty) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $name {
            pub v: $t,
            pub target_v: $t,
            pub first_run: bool,
            first_run_checks: bool,
            lp: $t,
            lpinv: $t,
        }
        impl $name {
            pub const fn new_with(first_run_checks: bool) -> Self {
                let lp = 0.004 as $t;
                $name {
                    v: 0.0,
                    target_v: 0.0,
                    first_run: true,
                    first_run_checks,
                    lp,
                    lpinv: 1.0 - lp,
                }
            }
            pub const fn new() -> Self {
                Self::new_with(true)
            }
            pub fn set_rate(&mut self, lp: $t) {
                self.lp = lp;
                self.lpinv = 1.0 - lp;
            }
            #[inline]
            pub fn new_value(&mut self, f: $t) {
                self.target_v = f;
                if self.first_run_checks && self.first_run {
                    self.v = self.target_v;
                    self.first_run = false;
                }
            }
            #[inline]
            pub fn start_value(&mut self, f: $t) {
                self.target_v = f;
                self.v = f;
                self.first_run = false;
            }
            #[inline]
            pub fn instantize(&mut self) {
                let t = self.target_v;
                self.start_value(t);
            }
            #[inline]
            pub fn process(&mut self) {
                self.v = self.v * self.lpinv + self.target_v * self.lp;
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}
surge_lag!(LagF32, f32);
surge_lag!(LagF64, f64);

// ---------------------------------------------------------------------------------------------
// BlockInterpolators.h: lipol_sse<BLOCK_SIZE_OS, false> (vembertech `lipol_ps`)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct LipolPs {
    line: [f32; BLOCK_SIZE_OS],
    pub target: f32,
    pub current: f32,
    first_run: bool,
    first_run_checks: bool,
}

impl LipolPs {
    pub const fn new(first_run_checks: bool) -> Self {
        LipolPs {
            line: [0.0; BLOCK_SIZE_OS],
            target: 0.0,
            current: 0.0,
            first_run: true,
            first_run_checks,
        }
    }
    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
        if self.first_run_checks && self.first_run {
            self.first_run = false;
            self.current = f;
        }
        self.update_line();
    }
    pub fn set_target_instant(&mut self, f: f32) {
        self.target = f;
        self.current = f;
        self.update_line();
    }
    fn update_line(&mut self) {
        const ZUBQ: [f32; 4] = [0.25, 0.5, 0.75, 1.0];
        let register_size_inv = 1.0f32 / (BLOCK_SIZE_OS >> 2) as f32;
        let cs = self.current;
        let dy0 = (self.target - self.current) * register_size_inv;
        let mut dy = [dy0 * ZUBQ[0], dy0 * ZUBQ[1], dy0 * ZUBQ[2], dy0 * ZUBQ[3]];
        for i in 0..(BLOCK_SIZE_OS >> 2) {
            for j in 0..4 {
                self.line[(i << 2) + j] = cs + dy[j];
                dy[j] += dy0;
            }
        }
        self.current = self.target;
    }
    pub fn store_block(&self, out: &mut [f32; BLOCK_SIZE_OS]) {
        out.copy_from_slice(&self.line);
    }
}

// ---------------------------------------------------------------------------------------------
// OscillatorDriftUnisonCharacter.h
// ---------------------------------------------------------------------------------------------

/// `DriftLFO`. The C++ draws from the C library `rand()`; we draw from the shared storage RNG.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriftLfo {
    pub d: f32,
    pub d2: f32,
}

#[inline]
fn rand01(storage: &Storage) -> f32 {
    storage.rand() as f32 / RAND_MAX as f32
}

impl DriftLfo {
    pub const fn new() -> Self {
        DriftLfo { d: 0.0, d2: 0.0 }
    }
    pub fn init(&mut self, nzi: bool, storage: &Storage) {
        self.d = 0.0;
        self.d2 = 0.0;
        if nzi {
            self.d2 = (0.0005 * rand01(storage) as f64) as f32;
        }
    }
    #[inline]
    fn drift_noise(lastval: &mut f32, storage: &Storage) -> f32 {
        const FILTER: f32 = 0.00001;
        const M: f32 = 316.227766017; // 1.f / sqrt(filter);
        let rand11 = rand01(storage) * 2.0 - 1.0;
        *lastval = *lastval * (1.0 - FILTER) + rand11 * FILTER;
        *lastval * M
    }
    #[inline]
    pub fn next(&mut self, storage: &Storage) -> f32 {
        self.d = Self::drift_noise(&mut self.d2, storage);
        self.d
    }
    #[inline]
    pub fn val(&self) -> f32 {
        self.d
    }
}

/// `CharacterFilter<float>`: the patch-global "Character" one-pole tilt (0 warm, 1 neutral,
/// 2 bright).
#[derive(Clone, Copy, Debug)]
pub struct CharacterFilter {
    pub ty: i32,
    pub do_filter: bool,
    coef_b0: f32,
    coef_b1: f32,
    coef_a1: f32,
    starting: bool,
    prior_y_l: f32,
    prior_x_l: f32,
    prior_y_r: f32,
    prior_x_r: f32,
}

impl CharacterFilter {
    pub const fn new() -> Self {
        CharacterFilter {
            ty: 1,
            do_filter: false,
            coef_b0: 1.0,
            coef_b1: 0.0,
            coef_a1: 0.0,
            starting: false,
            prior_y_l: 0.0,
            prior_x_l: 0.0,
            prior_y_r: 0.0,
            prior_x_r: 0.0,
        }
    }
    pub fn init(&mut self, itype: i32, storage: &Storage) {
        self.ty = itype;
        match itype {
            0 => {
                let mut filt = (1.0 - 2.0 * 5000.0 * storage.dsamplerate_inv) as f32;
                filt *= filt;
                self.coef_b0 = 1.0 - filt;
                self.coef_b1 = 0.0;
                self.coef_a1 = filt;
                self.do_filter = true;
            }
            2 => {
                let mut filt = (1.0 - 2.0 * 5000.0 * storage.dsamplerate_inv) as f32;
                filt *= filt;
                let a0 = 1.0 / (1.0 - filt);
                self.coef_b0 = 1.0 * a0;
                self.coef_b1 = -filt * a0;
                self.coef_a1 = 0.0;
                self.do_filter = true;
            }
            _ => {
                self.coef_b0 = 1.0;
                self.coef_b1 = 0.0;
                self.coef_a1 = 0.0;
                self.do_filter = false;
            }
        }
    }
    pub fn process_block(&mut self, output: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = output[0];
            self.prior_x_l = output[0];
        }
        self.starting = false;
        for o in output.iter_mut() {
            let pf =
                self.coef_a1 * self.prior_y_l + self.coef_b0 * *o + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf;
            self.prior_x_l = *o;
            *o = pf;
        }
    }
    pub fn process_block_stereo(&mut self, output: &mut [f32], output_r: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = output[0];
            self.prior_x_l = output[0];
            self.prior_y_r = output_r[0];
            self.prior_x_r = output_r[0];
        }
        self.starting = false;
        for i in 0..output.len() {
            let pf_l = self.coef_a1 * self.prior_y_l
                + self.coef_b0 * output[i]
                + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf_l;
            self.prior_x_l = output[i];
            output[i] = pf_l;
            let pf_r = self.coef_a1 * self.prior_y_r
                + self.coef_b0 * output_r[i]
                + self.coef_b1 * self.prior_x_r;
            self.prior_y_r = pf_r;
            self.prior_x_r = output_r[i];
            output_r[i] = pf_r;
        }
    }
}

impl Default for CharacterFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// `UnisonSetup<float>`.
#[derive(Clone, Copy, Debug)]
pub struct UnisonSetup {
    pub odd: bool,
    pub mid: f32,
    pub half: i32,
    pub n_unison: i32,
    pub sqrt_uni: f64,
    pub sqrt_uni_inv: f64,
    pub bias: f64,
}

impl UnisonSetup {
    pub fn new(nv: i32) -> Self {
        let sqrt_uni = (1.0 * nv as f64).sqrt();
        UnisonSetup {
            odd: (nv & 1) != 0,
            mid: (nv as f64 * 0.5 - 0.5) as f32,
            half: nv >> 1,
            n_unison: nv,
            sqrt_uni,
            sqrt_uni_inv: 1.0 / sqrt_uni,
            bias: if nv == 1 { 1.0 } else { 2.0 / (nv - 1) as f64 },
        }
    }
    #[inline]
    pub fn detune_bias(&self) -> f32 {
        self.bias as f32
    }
    #[inline]
    pub fn detune_offset(&self) -> f32 {
        if self.n_unison == 1 {
            0.0
        } else {
            -1.0
        }
    }
    #[inline]
    pub fn detune(&self, voice: i32) -> f32 {
        self.detune_bias() * voice as f32 + self.detune_offset()
    }
    pub fn pan_law(&self, voice: i32) -> (f32, f32) {
        if self.n_unison == 1 {
            return (1.0, 1.0);
        }
        let mut d = (voice as f32 - self.mid).abs() / self.mid;
        if self.odd && voice >= self.half {
            d = -d;
        }
        if (voice & 1) != 0 {
            d = -d;
        }
        (1.0 - d, 1.0 + d)
    }
    #[inline]
    pub fn attenuation(&self) -> f32 {
        self.sqrt_uni_inv as f32
    }
    #[inline]
    pub fn attenuation_inv(&self) -> f32 {
        self.sqrt_uni as f32
    }
    pub fn attenuated_pan_law(&self, voice: i32) -> (f32, f32) {
        let (l, r) = self.pan_law(voice);
        (l * self.attenuation(), r * self.attenuation())
    }
}

// ---------------------------------------------------------------------------------------------
// QuadratureOscillators.h
// ---------------------------------------------------------------------------------------------

/// `SurgeQuadrOsc<float>`.
#[derive(Clone, Copy, Debug)]
pub struct SurgeQuadrOsc {
    pub r: f32,
    pub i: f32,
    dr: f32,
    di: f32,
}

impl SurgeQuadrOsc {
    pub const fn new() -> Self {
        SurgeQuadrOsc {
            r: 0.0,
            i: -1.0,
            dr: 0.0,
            di: 0.0,
        }
    }
    pub fn set_rate(&mut self, w: f32) {
        self.dr = w.cos();
        self.di = w.sin();
        // normalize vector
        let n = 1.0f32 / (self.r * self.r + self.i * self.i).sqrt();
        self.r *= n;
        self.i *= n;
    }
    pub fn set_phase(&mut self, w: f32) {
        self.r = w.sin();
        self.i = -w.cos();
    }
    #[inline]
    pub fn process(&mut self) {
        let lr = self.r;
        let li = self.i;
        self.r = self.dr * lr - self.di * li;
        self.i = self.dr * li + self.di * lr;
    }
}

/// `SurgeQuadrOscRamped<float, BLOCK_SIZE_OS>`.
#[derive(Clone, Copy, Debug)]
pub struct SurgeQuadrOscRamped {
    pub r: f32,
    pub i: f32,
    dr: f32,
    di: f32,
    ddr: f32,
    ddi: f32,
    prior_rate: f32,
    primed: bool,
}

impl SurgeQuadrOscRamped {
    pub const fn new() -> Self {
        SurgeQuadrOscRamped {
            r: 0.0,
            i: -1.0,
            dr: 1.0,
            di: 0.0,
            ddr: 1.0,
            ddi: 0.0,
            prior_rate: 0.0,
            primed: false,
        }
    }
    pub fn set_rate(&mut self, w: f32) {
        // the first block after a phase reset has nothing to ramp from
        if !self.primed {
            self.prior_rate = w;
            self.primed = true;
        }
        let bs = BLOCK_SIZE_OS as f32;
        let step = (w - self.prior_rate) / bs;
        let start = w - step * 0.5f32 * (BLOCK_SIZE_OS as i32 - 1) as f32;
        self.prior_rate = w;
        self.dr = start.cos();
        self.di = start.sin();
        self.ddr = step.cos();
        self.ddi = step.sin();
        // normalize vector
        let n = 1.0f32 / (self.r * self.r + self.i * self.i).sqrt();
        self.r = (self.r as f64 * n as f64) as f32;
        self.i = (self.i as f64 * n as f64) as f32;
    }
    pub fn set_phase(&mut self, w: f32) {
        self.r = w.sin();
        self.i = -w.cos();
        self.primed = false;
    }
    #[inline]
    pub fn process(&mut self) {
        let lr = self.r;
        let li = self.i;
        self.r = self.dr * lr - self.di * li;
        self.i = self.dr * li + self.di * lr;
        let ldr = self.dr;
        let ldi = self.di;
        self.dr = self.ddr * ldr - self.ddi * ldi;
        self.di = self.ddr * ldi + self.ddi * ldr;
    }
}

// ---------------------------------------------------------------------------------------------
// sst-filters BiquadFilter.h (BiquadFilter<SurgeStorage, BLOCK_SIZE>)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct VLag {
    v: f64,
    target_v: f64,
}
impl VLag {
    const D_LP: f64 = 0.004;
    const D_LPINV: f64 = 1.0 - 0.004;
    #[inline]
    fn process(&mut self) {
        self.v = self.v * Self::D_LPINV + self.target_v * Self::D_LP;
    }
    #[inline]
    fn new_value(&mut self, f: f64) {
        self.target_v = f;
    }
    #[inline]
    fn instantize(&mut self) {
        self.v = self.target_v;
    }
    #[inline]
    fn start_value(&mut self, f: f64) {
        self.target_v = f;
        self.v = f;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BiquadFilter {
    a1: VLag,
    a2: VLag,
    b0: VLag,
    b1: VLag,
    b2: VLag,
    reg0: [f64; 2],
    reg1: [f64; 2],
    first_run: bool,
}

#[inline]
fn flush_denormal_d(d: &mut f64) {
    if d.abs() < 1E-30 {
        *d = 0.0;
    }
}

impl BiquadFilter {
    pub const fn new() -> Self {
        let z = VLag {
            v: 0.0,
            target_v: 0.0,
        };
        BiquadFilter {
            a1: z,
            a2: z,
            b0: z,
            b1: z,
            b2: z,
            reg0: [0.0; 2],
            reg1: [0.0; 2],
            first_run: true,
        }
    }
    pub fn suspend(&mut self) {
        *self = Self::new();
    }
    /// `calc_omega(scfreq)`: scfreq in octaves relative to 440 Hz, at the base sample rate.
    pub fn calc_omega(storage: &Storage, scfreq: f64) -> f64 {
        (2.0 * PI_F64)
            * 440.0
            * storage.note_to_pitch_ignoring_tuning((12.0f32 as f64 * scfreq) as f32) as f64
            * storage.dsamplerate_inv
    }
    pub fn coeff_lp(&mut self, omega: f64, q: f64) {
        if omega > PI_F64 {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 - cosi) * 0.5;
            let b1 = 1.0 - cosi;
            let b2 = (1.0 - cosi) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }
    /// Compared to coeff_LP, this version adds a small boost at high frequencies.
    pub fn coeff_lp2b(&mut self, omega: f64, q: f64) {
        if omega > PI_F64 {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let w_sq = omega * omega;
            let den = (w_sq * w_sq)
                + (PI_F64 * PI_F64 * PI_F64 * PI_F64)
                + w_sq * (PI_F64 * PI_F64) * (1.0 / q - 2.0);
            let g1 = (1.0f64).min(((w_sq * w_sq) / den).sqrt() * 0.5);
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let a = 2.0 * g1.sqrt() * (2.0 - g1).sqrt();
            let b0 = (1.0 - cosi + g1 * (1.0 + cosi) + a * sinu) * 0.5;
            let b1 = 1.0 - cosi - g1 * (1.0 + cosi);
            let b2 = (1.0 - cosi + g1 * (1.0 + cosi) - a * sinu) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }
    pub fn coeff_hp(&mut self, omega: f64, q: f64) {
        if omega > PI_F64 {
            self.set_coef(1.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        } else {
            let cosi = omega.cos();
            let sinu = omega.sin();
            let alpha = sinu / (2.0 * q);
            let b0 = (1.0 + cosi) * 0.5;
            let b1 = -(1.0 + cosi);
            let b2 = (1.0 + cosi) * 0.5;
            let a0 = 1.0 + alpha;
            let a1 = -2.0 * cosi;
            let a2 = 1.0 - alpha;
            self.set_coef(a0, a1, a2, b0, b1, b2);
        }
    }
    pub fn coeff_instantize(&mut self) {
        self.a1.instantize();
        self.a2.instantize();
        self.b0.instantize();
        self.b1.instantize();
        self.b2.instantize();
    }
    fn set_coef(&mut self, a0: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64) {
        let a0inv = 1.0 / a0;
        let b0 = b0 * a0inv;
        let b1 = b1 * a0inv;
        let b2 = b2 * a0inv;
        let a1 = a1 * a0inv;
        let a2 = a2 * a0inv;
        if self.first_run {
            self.a1.start_value(a1);
            self.a2.start_value(a2);
            self.b0.start_value(b0);
            self.b1.start_value(b1);
            self.b2.start_value(b2);
            self.first_run = false;
        }
        self.a1.new_value(a1);
        self.a2.new_value(a2);
        self.b0.new_value(b0);
        self.b1.new_value(b1);
        self.b2.new_value(b2);
    }
    #[inline]
    fn lag_all(&mut self) {
        self.a1.process();
        self.a2.process();
        self.b0.process();
        self.b1.process();
        self.b2.process();
    }
    /// Stereo `process_block(dataL, dataR)` over `BLOCK_SIZE` samples.
    pub fn process_block_stereo(&mut self, data_l: &mut [f32], data_r: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag_all();
            let input = data_l[k] as f64;
            let op = input * self.b0.v + self.reg0[0];
            self.reg0[0] = input * self.b1.v - self.a1.v * op + self.reg1[0];
            self.reg1[0] = input * self.b2.v - self.a2.v * op;
            data_l[k] = op as f32;

            let input = data_r[k] as f64;
            let op = input * self.b0.v + self.reg0[1];
            self.reg0[1] = input * self.b1.v - self.a1.v * op + self.reg1[1];
            self.reg1[1] = input * self.b2.v - self.a2.v * op;
            data_r[k] = op as f32;
        }
        flush_denormal_d(&mut self.reg0[0]);
        flush_denormal_d(&mut self.reg1[0]);
        flush_denormal_d(&mut self.reg0[1]);
        flush_denormal_d(&mut self.reg1[1]);
    }
    /// `process_sample(L, R, lOut, rOut)`.
    #[inline]
    pub fn process_sample_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.lag_all();
        let input = l as f64;
        let op = input * self.b0.v + self.reg0[0];
        self.reg0[0] = input * self.b1.v - self.a1.v * op + self.reg1[0];
        self.reg1[0] = input * self.b2.v - self.a2.v * op;
        let lo = op as f32;
        let input = r as f64;
        let op = input * self.b0.v + self.reg0[1];
        self.reg0[1] = input * self.b1.v - self.a1.v * op + self.reg1[1];
        self.reg1[1] = input * self.b2.v - self.a2.v * op;
        (lo, op as f32)
    }
    /// `process_sample_nolag(L, R)` (in place).
    #[inline]
    pub fn process_sample_nolag(&mut self, l: &mut f32, r: &mut f32) {
        let op = *l as f64 * self.b0.v + self.reg0[0];
        self.reg0[0] = *l as f64 * self.b1.v - self.a1.v * op + self.reg1[0];
        self.reg1[0] = *l as f64 * self.b2.v - self.a2.v * op;
        *l = op as f32;
        let op = *r as f64 * self.b0.v + self.reg0[1];
        self.reg0[1] = *r as f64 * self.b1.v - self.a1.v * op + self.reg1[1];
        self.reg1[1] = *r as f64 * self.b2.v - self.a2.v * op;
        *r = op as f32;
    }
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------
// sst-filters HalfRateFilter.h (only what the String oscillator uses: 2x downsampling)
// ---------------------------------------------------------------------------------------------

pub const HALFRATE_MAX_M: usize = 6;

/// `HalfRateFilter(M, steep)`: polyphase IIR half-band. Each SIMD lane of the C++ is one
/// all-pass cascade; lanes are `[A(L), B(L), A(R), B(R)]`.
#[derive(Clone, Copy, Debug)]
pub struct HalfRateFilter {
    va: [[f32; 4]; HALFRATE_MAX_M],
    vx0: [[f32; 4]; HALFRATE_MAX_M],
    vx1: [[f32; 4]; HALFRATE_MAX_M],
    vx2: [[f32; 4]; HALFRATE_MAX_M],
    vy0: [[f32; 4]; HALFRATE_MAX_M],
    vy1: [[f32; 4]; HALFRATE_MAX_M],
    vy2: [[f32; 4]; HALFRATE_MAX_M],
    m: usize,
}

impl HalfRateFilter {
    pub fn new(m: usize, steep: bool) -> Self {
        let mut h = HalfRateFilter {
            va: [[0.0; 4]; HALFRATE_MAX_M],
            vx0: [[0.0; 4]; HALFRATE_MAX_M],
            vx1: [[0.0; 4]; HALFRATE_MAX_M],
            vx2: [[0.0; 4]; HALFRATE_MAX_M],
            vy0: [[0.0; 4]; HALFRATE_MAX_M],
            vy1: [[0.0; 4]; HALFRATE_MAX_M],
            vy2: [[0.0; 4]; HALFRATE_MAX_M],
            m: m.clamp(1, HALFRATE_MAX_M),
        };
        h.load_coefficients(steep);
        h.reset();
        h
    }
    fn load_coefficients(&mut self, steep: bool) {
        let order = self.m << 1;
        let (a, b): (&[f32], &[f32]) = if steep {
            match order {
                12 => (
                    &[
                        0.036681502163648017,
                        0.2746317593794541,
                        0.56109896978791948,
                        0.769741833862266,
                        0.8922608180038789,
                        0.962094548378084,
                    ],
                    &[
                        0.13654762463195771,
                        0.42313861743656667,
                        0.6775400499741616,
                        0.839889624849638,
                        0.9315419599631839,
                        0.9878163707328971,
                    ],
                ),
                10 => (
                    &[
                        0.051457617441190984,
                        0.35978656070567017,
                        0.6725475931034693,
                        0.8590884928249939,
                        0.9540209867860787,
                    ],
                    &[
                        0.18621906251989334,
                        0.529951372847964,
                        0.7810257527489514,
                        0.9141815687605308,
                        0.985475023014907,
                    ],
                ),
                8 => (
                    &[
                        0.07711507983241622,
                        0.4820706250610472,
                        0.7968204713315797,
                        0.9412514277740471,
                    ],
                    &[
                        0.2659685265210946,
                        0.6651041532634957,
                        0.8841015085506159,
                        0.9820054141886075,
                    ],
                ),
                6 => (
                    &[0.1271414136264853, 0.6528245886369117, 0.9176942834328115],
                    &[0.40056789819445626, 0.8204163891923343, 0.9763114515836773],
                ),
                4 => (
                    &[0.12073211751675449, 0.6632020224193995],
                    &[0.3903621872345006, 0.890786832653497],
                ),
                _ => (&[0.23647102099689224], &[0.7145421497126001]),
            }
        } else {
            match order {
                12 => (
                    &[
                        0.01677466677723562,
                        0.13902148819717805,
                        0.3325011117394731,
                        0.53766105314488,
                        0.7214184024215805,
                        0.8821858402078155,
                    ],
                    &[
                        0.06501319274445962,
                        0.23094129990840923,
                        0.4364942348420355,
                        0.6329609551399348,
                        0.80378086794111226,
                        0.9599687404800694,
                    ],
                ),
                10 => (
                    &[
                        0.02366831419883467,
                        0.18989476227180174,
                        0.43157318062118555,
                        0.6632020224193995,
                        0.860015542499582,
                    ],
                    &[
                        0.09056555904993387,
                        0.3078575723749043,
                        0.5516782402507934,
                        0.7652146863779808,
                        0.95247728378667541,
                    ],
                ),
                8 => (
                    &[
                        0.03583278843106211,
                        0.2720401433964576,
                        0.5720571972357003,
                        0.827124761997324,
                    ],
                    &[
                        0.1340901419430669,
                        0.4243248712718685,
                        0.7062921421386394,
                        0.9415030941737551,
                    ],
                ),
                6 => (
                    &[0.06029739095712437, 0.4125907203610563, 0.7727156537429234],
                    &[0.21597144456092948, 0.6043586264658363, 0.9238861386532906],
                ),
                4 => (
                    &[0.07986642623635751, 0.5453536510711322],
                    &[0.28382934487410993, 0.8344118914807379],
                ),
                _ => (&[0.23647102099689224], &[0.7145421497126001]),
            }
        };
        for i in 0..self.m {
            // _mm_set_ps(cB, cA, cB, cA) -> lanes [cA, cB, cA, cB]
            self.va[i] = [a[i], b[i], a[i], b[i]];
        }
    }
    pub fn reset(&mut self) {
        for i in 0..self.m {
            self.vx0[i] = [0.0; 4];
            self.vx1[i] = [0.0; 4];
            self.vx2[i] = [0.0; 4];
            self.vy0[i] = [0.0; 4];
            self.vy1[i] = [0.0; 4];
            self.vy2[i] = [0.0; 4];
        }
    }
    /// `process_block_D2(inL, inR, nsamples, outL, outR)`: `nsamples` input samples (multiple
    /// of 8, at most 256) become `nsamples / 2` output samples.
    pub fn process_block_d2(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        nsamples: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let mut o = [[0.0f32; 4]; 256];
        for k in 0..nsamples {
            o[k] = [in_l[k], in_l[k], in_r[k], in_r[k]];
        }
        for j in 0..self.m {
            let mut tx0 = self.vx0[j];
            let mut tx1 = self.vx1[j];
            let mut tx2 = self.vx2[j];
            let mut ty0 = self.vy0[j];
            let mut ty1 = self.vy1[j];
            let mut ty2 = self.vy2[j];
            let ta = self.va[j];
            for ok in o.iter_mut().take(nsamples) {
                tx2 = tx1;
                tx1 = tx0;
                tx0 = *ok;
                ty2 = ty1;
                ty1 = ty0;
                for l in 0..4 {
                    ty0[l] = tx2[l] + (tx0[l] - ty2[l]) * ta[l];
                }
                *ok = ty0;
            }
            self.vx0[j] = tx0;
            self.vx1[j] = tx1;
            self.vx2[j] = tx2;
            self.vy0[j] = ty0;
            self.vy1[j] = ty1;
            self.vy2[j] = ty2;
        }
        // L[i] = 0.5 * (B_L[2i] + A_L[2i+1]) and likewise for R (lanes 3 and 2).
        for i in 0..(nsamples >> 1) {
            out_l[i] = (o[2 * i][1] + o[2 * i + 1][0]) * 0.5;
            out_r[i] = (o[2 * i + 1][2] + o[2 * i][3]) * 0.5;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// SSESincDelayLine.h
// ---------------------------------------------------------------------------------------------

/// `SSESincDelayLine<COMB_SIZE>`; reads its sinc taps from `Storage::sinc.sinctable`.
#[derive(Clone)]
pub struct SseSincDelayLine<const N: usize, const NP: usize> {
    pub buffer: [f32; NP],
    pub wp: i32,
}

impl<const N: usize, const NP: usize> SseSincDelayLine<N, NP> {
    pub const COMB_SIZE: usize = N;
    pub const fn new() -> Self {
        assert!(N.is_power_of_two() && NP == N + FIRIPOL_N);
        SseSincDelayLine {
            buffer: [0.0; NP],
            wp: 0,
        }
    }
    #[inline]
    pub fn write(&mut self, f: f32) {
        let wp = self.wp as usize;
        self.buffer[wp] = f;
        self.buffer[wp + (wp < FIRIPOL_N) as usize * N] = f;
        self.wp = (self.wp + 1) & (N as i32 - 1);
    }
    #[inline]
    pub fn read(&self, sinctable: &[f32], delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac_delay = delay - i_delay as f32;
        let sinc_table_offset =
            (((1.0 - frac_delay) * FIRIPOL_M as f32) as i32) as usize * FIRIPOL_N * 2;
        let read_ptr = ((self.wp - i_delay - (FIRIPOL_N as i32 >> 1)) & (N as i32 - 1)) as usize;
        let b = &self.buffer[read_ptr..read_ptr + 12];
        let s = &sinctable[sinc_table_offset..sinc_table_offset + 12];
        let mut o = [0.0f32; 4];
        for l in 0..4 {
            o[l] = b[l] * s[l];
        }
        for l in 0..4 {
            o[l] += b[4 + l] * s[4 + l];
        }
        for l in 0..4 {
            o[l] += b[8 + l] * s[8 + l];
        }
        // sum_ps_to_ss
        (o[0] + o[2]) + (o[1] + o[3])
    }
    #[inline]
    pub fn read_linear(&self, delay: f32) -> f32 {
        let i_delay = delay as i32;
        let frac = delay - i_delay as f32;
        let rp = (self.wp - i_delay) & (N as i32 - 1);
        let rpp = if rp == 0 { N as i32 - 1 } else { rp - 1 };
        self.buffer[rp as usize] * (1.0 - frac) + self.buffer[rpp as usize] * frac
    }
    #[inline]
    pub fn read_zoh(&self, delay: f32) -> f32 {
        let i_delay = delay as i32;
        let rp = (self.wp - i_delay) & (N as i32 - 1);
        let rpp = if rp == 0 { N as i32 - 1 } else { rp - 1 };
        self.buffer[rpp as usize]
    }
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.wp = 0;
    }
}

// ---------------------------------------------------------------------------------------------
// libc++ std::minstd_rand and uniform_real_distribution<float>
// ---------------------------------------------------------------------------------------------

/// `std::minstd_rand` (a = 48271, m = 2^31 - 1).
#[derive(Clone, Copy, Debug)]
pub struct MinStdRand {
    x: u32,
}

impl MinStdRand {
    pub const fn new(seed: u32) -> Self {
        let s = seed % 2147483647;
        MinStdRand {
            x: if s == 0 { 1 } else { s },
        }
    }
    pub fn seed_i32(seed: i32) -> Self {
        // the seed is converted to the engine's unsigned result_type
        Self::new(seed as u32)
    }
    #[inline]
    pub fn next(&mut self) -> u32 {
        self.x = ((self.x as u64 * 48271) % 2147483647) as u32;
        self.x
    }
    /// libc++ `generate_canonical<float, 24>`: one draw, (x - min) / 2^31 in float.
    #[inline]
    pub fn canonical_f32(&mut self) -> f32 {
        let sp = (self.next() - 1) as f32;
        let base = (2147483646u32 - 1) as f32 + 1.0f32;
        sp / base
    }
    /// `std::uniform_real_distribution<float>(a, b)(gen)`.
    #[inline]
    pub fn uniform_f32(&mut self, a: f32, b: f32) -> f32 {
        (b - a) * self.canonical_f32() + a
    }
}
