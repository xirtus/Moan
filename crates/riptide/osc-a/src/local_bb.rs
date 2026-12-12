// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of the sst-basic-blocks / sst-filters / vembertech primitives the osc-a
//! oscillators need, ported from (all GPL-3.0-or-later):
//! - sst-basic-blocks `dsp/Lag.h` (`OnePoleLag` / `SurgeLag`), `dsp/BlockInterpolators.h`
//!   (`lipol`, `lipol_sse`), `dsp/OscillatorDriftUnisonCharacter.h` (`DriftLFO`,
//!   `CharacterFilter`, `UnisonSetup`): Copyright 2019-2026 Paul Walker and the Surge Synth Team.
//! - sst-filters `BiquadFilter.h`: Copyright the Surge Synth Team (originally Vember Audio).
//! - Surge XT `dsp/vembertech/basic_dsp.h` (`megapanL` / `megapanR`): Copyright 2004-2018
//!   Claes Johanson / Vember Audio, 2018-2026 the Surge Synth Team.
//!
//! TODO(dedupe): move to core::bb once the presets helper has ported these into core.
#![allow(dead_code)]

use symp_riptide_core::consts::*;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::wavetable::Wavetable;

// ---------------------------------------------------------------------------------------------
// Lag.h: OnePoleLag / SurgeLag
// ---------------------------------------------------------------------------------------------

macro_rules! one_pole_lag {
    ($name:ident, $t:ty) => {
        /// sst `SurgeLag<T, first_run_checks>` (one-pole smoother).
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
            pub const fn new(first_run_checks: bool) -> Self {
                // OnePoleLag() { setRate(0.004); }
                $name {
                    v: 0.0,
                    target_v: 0.0,
                    first_run: true,
                    first_run_checks,
                    lp: 0.004,
                    lpinv: 1.0 - 0.004,
                }
            }
            #[inline]
            pub fn set_rate(&mut self, lp: $t) {
                self.lp = lp;
                self.lpinv = 1.0 - lp;
            }
            /// `newValue` / `setTarget`.
            #[inline]
            pub fn new_value(&mut self, f: $t) {
                self.target_v = f;
                if self.first_run_checks && self.first_run {
                    self.v = self.target_v;
                    self.first_run = false;
                }
            }
            /// `startValue` / `snapTo`.
            #[inline]
            pub fn start_value(&mut self, f: $t) {
                self.target_v = f;
                self.v = f;
                self.first_run = false;
            }
            /// `instantize` / `snapToTarget`.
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
    };
}
one_pole_lag!(LagF32, f32);
one_pole_lag!(LagF64, f64);

// ---------------------------------------------------------------------------------------------
// BlockInterpolators.h: lipol<T, BS, first_run_checks>
// ---------------------------------------------------------------------------------------------

/// sst `lipol<double, BLOCK_SIZE_OS, true>` (Surge `lipol_os<double, true>`).
#[derive(Clone, Copy, Debug)]
pub struct LipolOsF64 {
    pub v: f64,
    pub new_v: f64,
    pub dv: f64,
    pub bs_inv: f64,
    pub first_run: bool,
}
impl LipolOsF64 {
    pub const fn new() -> Self {
        LipolOsF64 {
            v: 0.0,
            new_v: 0.0,
            dv: 0.0,
            bs_inv: 1.0 / BLOCK_SIZE_OS as f64,
            first_run: true,
        }
    }
    #[inline]
    pub fn new_value(&mut self, f: f64) {
        self.v = self.new_v;
        self.new_v = f;
        if self.first_run {
            self.v = f;
            self.first_run = false;
        }
        self.dv = (self.new_v - self.v) * self.bs_inv;
    }
    #[inline]
    pub fn instantize(&mut self) {
        self.v = self.new_v;
        self.dv = 0.0;
    }
    #[inline]
    pub fn process(&mut self) {
        self.v += self.dv;
    }
}
impl Default for LipolOsF64 {
    fn default() -> Self {
        Self::new()
    }
}

/// sst `lipol_sse<BLOCK_SIZE_OS, false>` (Surge `lipol_ps`): a linear ramp over one
/// oversampled block, stored as 16 four-lane registers.
#[derive(Clone, Copy, Debug)]
pub struct LipolPs {
    line: [f32; BLOCK_SIZE_OS],
    pub target: f32,
    pub current: f32,
}
impl LipolPs {
    const NUM_REGISTERS: usize = BLOCK_SIZE_OS >> 2;
    pub const fn new() -> Self {
        LipolPs {
            line: [0.0; BLOCK_SIZE_OS],
            target: 0.0,
            current: 0.0,
        }
    }
    /// `set_target` (no first-run checks for `lipol_ps`).
    pub fn set_target(&mut self, f: f32) {
        self.current = self.target;
        self.target = f;
        self.update_line();
    }
    pub fn set_target_smoothed(&mut self, f: f32) {
        const COEF: f32 = 0.25;
        const COEF_M1: f32 = 1.0 - COEF;
        self.current = self.target;
        let p1 = COEF * f;
        let p2 = COEF_M1 * self.target;
        self.target = p1 + p2;
        self.update_line();
    }
    pub fn instantize(&mut self) {
        let t = self.target;
        self.set_target_instant(t);
    }
    pub fn set_target_instant(&mut self, f: f32) {
        self.target = f;
        self.current = f;
        self.update_line();
    }
    pub fn store_block(&self, out: &mut [f32; BLOCK_SIZE_OS]) {
        out.copy_from_slice(&self.line);
    }
    fn update_line(&mut self) {
        let register_size_inv = 1.0f32 / (BLOCK_SIZE_OS >> 2) as f32;
        let zbq = [0.25f32, 0.5, 0.75, 1.0];
        let cs = self.current;
        let dy0 = (self.target - self.current) * register_size_inv;
        let mut dy = [dy0 * zbq[0], dy0 * zbq[1], dy0 * zbq[2], dy0 * zbq[3]];
        for i in 0..Self::NUM_REGISTERS {
            for j in 0..4 {
                self.line[(i << 2) + j] = cs + dy[j];
                dy[j] += dy0;
            }
        }
        self.current = self.target;
    }
}
impl Default for LipolPs {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------
// OscillatorDriftUnisonCharacter.h
// ---------------------------------------------------------------------------------------------

/// `(float)rand() / (float)RAND_MAX` with the C library RNG replaced by the storage RNG
/// (Surge's `storage->rand()`, which draws from 0..RAND_MAX = 2^31-1).
#[inline]
fn crand01(storage: &Storage) -> f32 {
    storage.rand() as f32 / 2147483647.0f32
}

/// sst `DriftLFO`: slow random drift (filtered noise), one per unison voice.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriftLfo {
    pub d: f32,
    pub d2: f32,
}
impl DriftLfo {
    pub const fn new() -> Self {
        DriftLfo { d: 0.0, d2: 0.0 }
    }
    pub fn init(&mut self, storage: &Storage, nzi: bool) {
        self.d = 0.0;
        self.d2 = 0.0;
        if nzi {
            self.d2 = 0.0005 * crand01(storage);
        }
    }
    #[inline]
    fn drift_noise(storage: &Storage, lastval: &mut f32) -> f32 {
        const FILTER: f32 = 0.00001;
        const M: f32 = 316.227766017; // 1.f / sqrt(filter);
        let rand11 = crand01(storage) * 2.0 - 1.0;
        *lastval = *lastval * (1.0 - FILTER) + rand11 * FILTER;
        *lastval * M
    }
    #[inline]
    pub fn next(&mut self, storage: &Storage) -> f32 {
        let mut d2 = self.d2;
        self.d = Self::drift_noise(storage, &mut d2);
        self.d2 = d2;
        self.d
    }
    #[inline]
    pub fn val(&self) -> f32 {
        self.d
    }
}

macro_rules! character_filter {
    ($name:ident, $t:ty) => {
        /// sst `CharacterFilter<valtype, SurgeStorage>`: the global Character (warm / neutral /
        /// bright) one-pole tilt applied to the BLIT oscillators.
        #[derive(Clone, Copy, Debug)]
        pub struct $name {
            pub type_: i32,
            pub do_filter: bool,
            pub coef_b0: $t,
            pub coef_b1: $t,
            pub coef_a1: $t,
            pub starting: bool,
            pub prior_y_l: $t,
            pub prior_x_l: $t,
            pub prior_y_r: $t,
            pub prior_x_r: $t,
        }
        impl $name {
            pub const fn new() -> Self {
                $name {
                    type_: 1,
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
            pub fn init(&mut self, storage: &Storage, itype: i32) {
                self.type_ = itype;
                match itype {
                    0 => {
                        let mut filt: $t = (1.0 - 2.0 * 5000.0 * storage.dsamplerate_inv) as $t;
                        filt *= filt;
                        self.coef_b0 = (1.0f64 - filt as f64) as $t;
                        self.coef_b1 = 0.0;
                        self.coef_a1 = filt;
                        self.do_filter = true;
                    }
                    2 => {
                        let mut filt: $t = (1.0 - 2.0 * 5000.0 * storage.dsamplerate_inv) as $t;
                        filt *= filt;
                        let a0: $t = (1.0f64 / (1.0f64 - filt as f64)) as $t;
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
        }
    };
}
character_filter!(CharacterFilterF32, f32);
character_filter!(CharacterFilterF64, f64);

impl CharacterFilterF64 {
    /// `process_block` on `float` data with `double` state (Modern oscillator).
    pub fn process_block(&mut self, output: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = output[0] as f64;
            self.prior_x_l = output[0] as f64;
        }
        self.starting = false;
        for o in output.iter_mut() {
            let pf_l = self.coef_a1 * self.prior_y_l
                + self.coef_b0 * *o as f64
                + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf_l;
            self.prior_x_l = *o as f64;
            *o = pf_l as f32;
        }
    }
    pub fn process_block_stereo(&mut self, output: &mut [f32], output_r: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = output[0] as f64;
            self.prior_x_l = output[0] as f64;
            self.prior_y_r = output_r[0] as f64;
            self.prior_x_r = output_r[0] as f64;
        }
        self.starting = false;
        for i in 0..output.len() {
            let pf_l = self.coef_a1 * self.prior_y_l
                + self.coef_b0 * output[i] as f64
                + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf_l;
            self.prior_x_l = output[i] as f64;
            output[i] = pf_l as f32;

            let pf_r = self.coef_a1 * self.prior_y_r
                + self.coef_b0 * output_r[i] as f64
                + self.coef_b1 * self.prior_x_r;
            self.prior_y_r = pf_r;
            self.prior_x_r = output_r[i] as f64;
            output_r[i] = pf_r as f32;
        }
    }
}

/// sst `UnisonSetup<valtype>`; computed in double precision as upstream and cast on read.
#[derive(Clone, Copy, Debug)]
pub struct UnisonSetup {
    pub odd: bool,
    pub mid: f64,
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
            odd: nv & 1 != 0,
            mid: nv as f64 * 0.5 - 0.5,
            half: nv >> 1,
            n_unison: nv,
            sqrt_uni,
            sqrt_uni_inv: 1.0 / sqrt_uni,
            bias: if nv == 1 { 1.0 } else { 2.0 / (nv - 1) as f64 },
        }
    }
    #[inline]
    pub fn detune_bias(&self) -> f64 {
        self.bias
    }
    #[inline]
    pub fn detune_offset(&self) -> f64 {
        if self.n_unison == 1 {
            0.0
        } else {
            -1.0
        }
    }
    #[inline]
    pub fn detune(&self, voice: i32) -> f64 {
        self.detune_bias() * voice as f64 + self.detune_offset()
    }
    /// `panLaw` with `valtype = float` (the arithmetic in `fabs(...)/mid` is done in the
    /// valtype, here float).
    pub fn pan_law_f32(&self, voice: i32) -> (f32, f32) {
        if self.n_unison == 1 {
            return (1.0, 1.0);
        }
        let mid = self.mid as f32;
        let mut d = ((voice as f32) - mid).abs() / mid;
        if self.odd && voice >= self.half {
            d = -d;
        }
        if voice & 1 != 0 {
            d = -d;
        }
        (1.0 - d, 1.0 + d)
    }
    /// `panLaw` with `valtype = double`.
    pub fn pan_law_f64(&self, voice: i32) -> (f64, f64) {
        if self.n_unison == 1 {
            return (1.0, 1.0);
        }
        // `float d = fabs((valtype)voice - mid) / mid;` -- d is a float even for double.
        let mut d = (((voice as f64) - self.mid).abs() / self.mid) as f32;
        if self.odd && voice >= self.half {
            d = -d;
        }
        if voice & 1 != 0 {
            d = -d;
        }
        ((1.0f32 - d) as f64, (1.0f32 + d) as f64)
    }
    #[inline]
    pub fn attenuation(&self) -> f64 {
        self.sqrt_uni_inv
    }
    #[inline]
    pub fn attenuation_inv(&self) -> f64 {
        self.sqrt_uni
    }
    pub fn attenuated_pan_law_f64(&self, voice: i32) -> (f64, f64) {
        let (l, r) = self.pan_law_f64(voice);
        (l * self.attenuation(), r * self.attenuation())
    }
}

// ---------------------------------------------------------------------------------------------
// basic_dsp.h
// ---------------------------------------------------------------------------------------------

/// Surge `megapanL` (valid range -2 .. 2, > +-1 is inverted phase).
#[inline]
pub fn megapan_l(pos: f32) -> f32 {
    let pos = pos.clamp(-2.0, 2.0);
    1.0 - 0.75 * pos - 0.25 * pos * pos
}
/// Surge `megapanR`.
#[inline]
pub fn megapan_r(pos: f32) -> f32 {
    let pos = pos.clamp(-2.0, 2.0);
    1.0 + 0.75 * pos - 0.25 * pos * pos
}

// ---------------------------------------------------------------------------------------------
// sst-filters BiquadFilter<SurgeStorage, BLOCK_SIZE>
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

/// sst-filters `BiquadFilter<SurgeStorage, BLOCK_SIZE>` (the parts the oscillators use).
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
fn flush_denormal_f64(d: &mut f64) {
    if d.abs() < 1e-30 {
        *d = 0.0;
    }
}

impl BiquadFilter {
    pub const fn new() -> Self {
        const Z: VLag = VLag {
            v: 0.0,
            target_v: 0.0,
        };
        BiquadFilter {
            a1: Z,
            a2: Z,
            b0: Z,
            b1: Z,
            b2: Z,
            reg0: [0.0; 2],
            reg1: [0.0; 2],
            first_run: true,
        }
    }
    pub fn suspend(&mut self) {
        *self = Self::new();
    }
    /// `calc_omega(scfreq)`: omega for a note-scaled frequency (`scfreq` in octaves rel. 440 Hz).
    pub fn calc_omega(storage: &Storage, scfreq: f64) -> f64 {
        (2.0 * 3.14159265358979323846)
            * 440.0
            * storage.note_to_pitch_ignoring_tuning((12.0 * scfreq) as f32) as f64
            * storage.dsamplerate_inv
    }
    pub fn coeff_lp2b(&mut self, omega: f64, q: f64) {
        use core::f64::consts::PI;
        if omega > PI {
            self.set_coef(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else {
            let w_sq = omega * omega;
            let den = (w_sq * w_sq) + (PI * PI * PI * PI) + w_sq * (PI * PI) * (1.0 / q - 2.0);
            let g1 = (((w_sq * w_sq) / den).sqrt() * 0.5).min(1.0);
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
        use core::f64::consts::PI;
        if omega > PI {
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
    fn lag(&mut self) {
        self.a1.process();
        self.a2.process();
        self.b0.process();
        self.b1.process();
        self.b2.process();
    }
    /// Mono `process_block(float *data)` over `BLOCK_SIZE` samples.
    pub fn process_block(&mut self, data: &mut [f32]) {
        for x in data.iter_mut().take(BLOCK_SIZE) {
            self.lag();
            let input = *x as f64;
            let op = input * self.b0.v + self.reg0[0];
            self.reg0[0] = input * self.b1.v - self.a1.v * op + self.reg1[0];
            self.reg1[0] = input * self.b2.v - self.a2.v * op;
            *x = op as f32;
        }
        flush_denormal_f64(&mut self.reg0[0]);
        flush_denormal_f64(&mut self.reg1[0]);
    }
    /// Stereo `process_block(float *dataL, float *dataR)` over `BLOCK_SIZE` samples.
    pub fn process_block_stereo(&mut self, data_l: &mut [f32], data_r: &mut [f32]) {
        for k in 0..BLOCK_SIZE {
            self.lag();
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
        flush_denormal_f64(&mut self.reg0[0]);
        flush_denormal_f64(&mut self.reg1[0]);
        flush_denormal_f64(&mut self.reg0[1]);
        flush_denormal_f64(&mut self.reg1[1]);
    }
}
impl Default for BiquadFilter {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------
// Wavetable helpers (Surge `Wavetable::SourceFrameCount` / `ComputeSourceFrameCount`)
// ---------------------------------------------------------------------------------------------

/// Surge `Wavetable::ComputeSourceFrameCount`: `n_tables` minus trailing silent frames for a
/// sample (frames of real content). Core's `Wavetable` does not cache `source_n_tables` /
/// `data_n_tables` yet, so this scans; callers cache the answer.
/// TODO(dedupe): read `Wavetable::source_n_tables` once core has it.
pub fn source_frame_count(wt: &Wavetable) -> i32 {
    if wt.size <= 0 || wt.n_tables == 0 || wt.f32_offsets.is_empty() {
        return 0;
    }
    let mut nf = wt.n_tables as i32;
    if wt.flags & symp_riptide_core::wavetable::wtflags::IS_SAMPLE != 0 {
        while nf > 1 {
            let f = wt.table_f32(0, (nf - 1) as usize);
            let silent = f[..wt.size as usize].iter().all(|&x| x == 0.0);
            if !silent {
                break;
            }
            nf -= 1;
        }
    }
    nf
}

/// `std::bit_width` for u32.
#[inline]
pub fn bit_width(x: u32) -> i32 {
    32 - x.leading_zeros() as i32
}

/// Surge `limit_range` on ints (`std::clamp`; never panics, unlike `Ord::clamp`, when the
/// bounds cross: returns `low` for `x < low`, else `high` for `x > high`).
#[inline]
pub fn clampi(x: i32, low: i32, high: i32) -> i32 {
    if x < low {
        low
    } else if high < x {
        high
    } else {
        x
    }
}

/// C `modff`: (fractional part, integral part), both carrying the sign of x.
#[inline]
pub fn modff(x: f32) -> (f32, f32) {
    let i = x.trunc();
    (x - i, i)
}
