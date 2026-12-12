// SPDX-License-Identifier: GPL-3.0-or-later
//! Glacier Forge: port of Valley `Terrorform` (Copyright (C) 2020 Dale Johnson, Valley Audio
//! Soft, GPL-3.0-or-later): a polyphonic scanning wavetable oscillator. 64 factory banks
//! (the upstream ROM, see `terrorform_rom.rs`) plus 64 user banks stored in the patch,
//! 27 phase shapers, 11 "enhancers" (bitcrush, quantise, bit logic, drive, fold...), 16 sync
//! modes, a sub oscillator, through-zero/phase FM, phase feedback skew and a lowpass gate.
//!
//! Upstream runs voices in SSE groups of four; every lane is computed here with the same
//! sequence of single-precision operations. Upstream seeds the warble shaper's noise from
//! `time()`; here it uses glibc `rand()` after `srand(1)`, so renders are reproducible.
//! Like upstream, one sync-edge register is shared by all voice groups.

use super::interzone::{clampv, polyblep, VecOnePole};
use super::origin;
use super::terrorform_rom::ROM;
use crate::dsp::simdmath;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};
use alloc::string::String;
#[cfg(feature = "std")]
use alloc::vec;
use alloc::vec::Vec;

type F4 = [f32; 4];

const PI_F: f32 = core::f64::consts::PI as f32;
const TWO_PI: f64 = 2.0 * core::f64::consts::PI;
const NUM_ROM_BANKS: usize = 64;
const MAX_BANKS: usize = 64;
const MAX_NUM_WAVES: usize = 64;
const WAVELENGTH_CAP: usize = 256;
const NUM_SHAPES: usize = 27;
const NUM_ENHANCERS: usize = 11;
const NUM_SYNC_MODES: i64 = 16;

/// glibc `rand()` after `srand(1)`.
const GLIBC_RAND_SEED1: [u32; 8] =
    [1804289383, 846930886, 1681692777, 1714636915, 1957747793, 424238335, 719885386, 1649760492];

mod p {
    pub const OCTAVE: usize = 0;
    pub const COARSE: usize = 1;
    pub const FINE: usize = 2;
    pub const BANK: usize = 3;
    pub const WAVE: usize = 4;
    pub const SHAPE_TYPE: usize = 5;
    pub const SHAPE_DEPTH: usize = 6;
    pub const ENHANCE_TYPE: usize = 7;
    pub const ENHANCE_DEPTH: usize = 8;
    pub const LPG_ATTACK: usize = 9;
    pub const LPG_DECAY: usize = 10;
    pub const SKEW: usize = 11;
    pub const SUB_LEVEL: usize = 12;
    pub const SUB_WAVE: usize = 13;
    pub const VOCT_1_CV: usize = 14;
    pub const VOCT_2_CV: usize = 15;
    pub const BANK_CV_1: usize = 16;
    pub const BANK_CV_2: usize = 17;
    pub const WAVE_CV_1: usize = 18;
    pub const WAVE_CV_2: usize = 19;
    pub const SHAPE_TYPE_CV_1: usize = 20;
    pub const SHAPE_TYPE_CV_2: usize = 21;
    pub const SHAPE_DEPTH_CV_1: usize = 22;
    pub const SHAPE_DEPTH_CV_2: usize = 23;
    pub const ENHANCE_TYPE_CV_1: usize = 24;
    pub const ENHANCE_TYPE_CV_2: usize = 25;
    pub const ENHANCE_DEPTH_CV_1: usize = 26;
    pub const ENHANCE_DEPTH_CV_2: usize = 27;
    pub const LPG_ATTACK_CV_1: usize = 28;
    pub const LPG_ATTACK_CV_2: usize = 29;
    pub const LPG_DECAY_CV_1: usize = 30;
    pub const LPG_DECAY_CV_2: usize = 31;
    pub const FM_A_VCA: usize = 32;
    pub const FM_A1: usize = 33;
    pub const FM_A2: usize = 34;
    pub const FM_B_VCA: usize = 35;
    pub const FM_B1: usize = 36;
    pub const FM_B2: usize = 37;
    pub const LPG_MODE: usize = 38;
    pub const LPG_LONG: usize = 39;
    pub const LPG_VELOCITY: usize = 40;
    pub const LPG_TRIGGER: usize = 41;
    pub const USER_BANK: usize = 42;
    pub const WEAK_SYNC_1: usize = 43;
    pub const WEAK_SYNC_2: usize = 44;
    pub const TRUE_FM: usize = 45;
    pub const SWAP: usize = 46;
    pub const LFO: usize = 47;
    pub const ZERO: usize = 48;
    pub const POST_PM_SHAPE: usize = 49;
    pub const DISPLAY_CV: usize = 50;
}

mod i {
    pub const VOCT_1: usize = 0;
    pub const VOCT_2: usize = 1;
    pub const BANK_1: usize = 2;
    pub const BANK_2: usize = 3;
    pub const WAVE_1: usize = 4;
    pub const WAVE_2: usize = 5;
    pub const SHAPE_TYPE_1: usize = 6;
    pub const SHAPE_TYPE_2: usize = 7;
    pub const SHAPE_DEPTH_1: usize = 8;
    pub const SHAPE_DEPTH_2: usize = 9;
    pub const ENHANCE_TYPE_1: usize = 10;
    pub const ENHANCE_TYPE_2: usize = 11;
    pub const ENHANCE_DEPTH_1: usize = 12;
    pub const ENHANCE_DEPTH_2: usize = 13;
    pub const FM_A_VCA: usize = 14;
    pub const FM_A1: usize = 15;
    pub const FM_A2: usize = 16;
    pub const FM_B_VCA: usize = 17;
    pub const FM_B1: usize = 18;
    pub const FM_B2: usize = 19;
    pub const SYNC_1: usize = 20;
    pub const SYNC_2: usize = 21;
    pub const ATTACK_1: usize = 22;
    pub const ATTACK_2: usize = 23;
    pub const DECAY_1: usize = 24;
    pub const DECAY_2: usize = 25;
    pub const TRIGGER_1: usize = 26;
    pub const TRIGGER_2: usize = 27;
    pub const SKEW: usize = 28;
}

mod o {
    pub const PHASOR: usize = 0;
    pub const EOC: usize = 1;
    pub const SHAPED_PHASOR: usize = 2;
    pub const RAW: usize = 3;
    pub const ENHANCER: usize = 4;
    pub const ENVELOPE: usize = 5;
    pub const SUB: usize = 6;
    pub const MAIN: usize = 7;
}

mod l {
    pub const LPG_RED: usize = 0;
    pub const LPG_GREEN: usize = 1;
    pub const LPG_BLUE: usize = 2;
    pub const LPG_LONG: usize = 3;
    pub const LPG_VELOCITY: usize = 4;
    pub const LPG_TRIGGER: usize = 5;
    pub const USER_BANK: usize = 6;
    pub const WEAK_SYNC_1: usize = 8;
    pub const WEAK_SYNC_2: usize = 9;
    pub const TRUE_FM: usize = 10;
    pub const SWAP: usize = 11;
    pub const LFO: usize = 12;
    pub const ZERO: usize = 13;
    pub const POST_PM_SHAPE: usize = 14;
    pub const DISPLAY_CV: usize = 15;
}

// ---------------------------------------------------------------------------------------------
// SSE helpers (one lane)

#[inline]
fn cvtt(x: f32) -> i32 {
    if x.is_nan() || x >= 2147483648.0 || x < -2147483648.0 {
        i32::MIN
    } else {
        x as i32
    }
}

#[inline]
fn maxps(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

#[inline]
fn minps(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

#[inline]
fn lerp(a: f32, b: f32, f: f32) -> f32 {
    a + f * (b - a)
}

#[inline]
fn absps(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

/// `_mm_circle_ps`: folds into [-1, 1).
#[inline]
fn circle(a: f32) -> f32 {
    let mut pos = maxps(a, 0.0);
    let mut neg = minps(a, 0.0);
    let sh = cvtt(pos * 0.5 + 0.5) as f32 * 2.0;
    pos -= sh;
    let sh = cvtt(absps(neg) * 0.5 + 0.5) as f32 * 2.0;
    neg += sh;
    pos + neg
}

#[inline]
fn wrap1(a: f32) -> f32 {
    a - cvtt(a) as f32
}

const F3: f32 = 0.1666666667f64 as f32;
const F5: f32 = 0.008333333333f64 as f32;
const F7: f32 = 0.0001984126984f64 as f32;
const F9: f32 = 0.000002755731922f64 as f32;
const C4: f32 = 0.04166666667f64 as f32;
const C6: f32 = 0.001388888889f64 as f32;
const C8: f32 = 0.0000248015873f64 as f32;

/// `valley::_mm_sine_ps`: 9th-order Taylor series.
#[inline]
fn vsine(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x2 * x3;
    let x7 = x2 * x5;
    let x9 = x2 * x7;
    let mut out = x - x3 * F3;
    out += x5 * F5;
    out -= x7 * F7;
    out + x9 * F9
}

/// `valley::_mm_cosine_ps`.
#[inline]
fn vcosine(x: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x6 * x2;
    let mut out = 1.0 - x2 * 0.5;
    out += x4 * C4;
    out -= x6 * C6;
    out + x8 * C8
}

/// `_mm_mirror_ps`.
#[inline]
fn mirror_ps(a: f32, f: f32) -> f32 {
    let k = absps(f) * 9.0 + 1.0;
    let mut x = (a * 2.0 - 1.0) * k;
    x = (x + 1.0) * 0.5;
    x = absps(x);
    x *= 0.5;
    x -= cvtt(x) as f32;
    let mut y = (a * 2.0 - 1.0) * k;
    y = (y + 1.0) * 0.5;
    y = absps(y);
    let z = y - cvtt(y) as f32;
    if x >= 0.5 {
        1.0 - z
    } else {
        z
    }
}

/// `vecDriveSignal`.
#[inline]
fn drive_signal(x: f32, drive: f32) -> f32 {
    let xd = x * drive;
    let mut a = xd * (-2.5 - xd) - 0.5625;
    a = (1.0 - a) - 1.0;
    let b = xd * (2.5 - xd) - 0.5625;
    let mut out = xd;
    if xd < -0.75 {
        out = a;
    }
    if xd < -1.25 {
        out = -1.0;
    }
    if xd > 0.75 {
        out = b;
    }
    if xd > 1.25 {
        out = 1.0;
    }
    out
}

#[inline]
fn expf(x: f32) -> f32 {
    libm::exp(x as f64) as f32
}

/// Valley `pitch2freq`.
#[inline]
fn pitch2freq(pitch: f32) -> f32 {
    261.6255 * expf(pitch * 0.6931471806)
}

/// Valley `mwcRand(w, z)`; Terrorform's shaper calls it as `mwcRand(_z[i], _w[i])`.
#[inline]
fn mwc_rand(w: &mut u32, z: &mut u32) -> u32 {
    *z = 36969u32.wrapping_mul(*z & 65535).wrapping_add(*z >> 16);
    *w = 18000u32.wrapping_mul(*w & 65535).wrapping_add(*w >> 16);
    (*z << 16).wrapping_add(*w)
}

// ---------------------------------------------------------------------------------------------
// Shaper

mod shape {
    pub const BEND: usize = 0;
    pub const TILT: usize = 1;
    pub const LEAN: usize = 2;
    pub const TWIST: usize = 3;
    pub const WRAP: usize = 4;
    pub const MIRROR: usize = 5;
    pub const REFLECT: usize = 6;
    pub const PULSE: usize = 7;
    pub const STEP4: usize = 8;
    pub const STEP8: usize = 9;
    pub const STEP16: usize = 10;
    pub const VARSTEP: usize = 11;
    pub const WARBLE: usize = 12;
    pub const SINEWRAP: usize = 13;
    pub const HARMONICS: usize = 14;
    pub const BUZZ_X2: usize = 15;
    pub const BUZZ_X4: usize = 16;
    pub const BUZZ_X8: usize = 17;
    pub const WRINKLE_X2: usize = 18;
    pub const WRINKLE_X4: usize = 19;
    pub const WRINKLE_X8: usize = 20;
    pub const SINE_DOWN_X2: usize = 21;
    pub const SINE_DOWN_X4: usize = 22;
    pub const SINE_DOWN_X8: usize = 23;
    pub const SINE_UP_X2: usize = 24;
    pub const SINE_UP_X4: usize = 25;
    pub const SINE_UP_X8: usize = 26;
}

/// Shape-type knob position -> shaper mode (upstream `phasorShapeMap`).
const PHASOR_SHAPE_MAP: [usize; NUM_SHAPES] = [
    shape::BEND,
    shape::TILT,
    shape::LEAN,
    shape::TWIST,
    shape::WRAP,
    shape::SINEWRAP,
    shape::MIRROR,
    shape::HARMONICS,
    shape::WARBLE,
    shape::REFLECT,
    shape::PULSE,
    shape::STEP4,
    shape::STEP8,
    shape::STEP16,
    shape::VARSTEP,
    shape::BUZZ_X2,
    shape::BUZZ_X4,
    shape::BUZZ_X8,
    shape::WRINKLE_X2,
    shape::WRINKLE_X4,
    shape::WRINKLE_X8,
    shape::SINE_DOWN_X2,
    shape::SINE_DOWN_X4,
    shape::SINE_DOWN_X8,
    shape::SINE_UP_X2,
    shape::SINE_UP_X4,
    shape::SINE_UP_X8,
];

#[derive(Clone, Copy)]
struct Shaper {
    mode: usize,
    z: [u32; 4],
    w: [u32; 4],
    filter1: VecOnePole,
    filter2: VecOnePole,
}

#[inline]
fn fold_out(v: f32) -> f32 {
    let o = circle(v * 2.0 - 1.0);
    (o + 1.0) * 0.5
}

impl Shaper {
    fn new() -> Self {
        let mut z = [0u32; 4];
        let mut w = [0u32; 4];
        z.copy_from_slice(&GLIBC_RAND_SEED1[0..4]);
        w.copy_from_slice(&GLIBC_RAND_SEED1[4..8]);
        let mut f = VecOnePole::new();
        f.set_sample_rate(44100.0);
        f.set_cutoff_freq(40.0);
        Shaper { mode: shape::BEND, z, w, filter1: f, filter2: f }
    }

    fn process(&mut self, a: &F4, f: &F4) -> F4 {
        let mut out = [0.0f32; 4];
        if self.mode == shape::WARBLE {
            let mut noise = [0.0f32; 4];
            for k in 0..4 {
                let r = mwc_rand(&mut self.z[k], &mut self.w[k]);
                let v = r as f32 / u32::MAX as f32;
                noise[k] = v * 4.0 - 2.0;
            }
            let n = self.filter1.lp(&noise);
            let n = self.filter2.lp(&n);
            for k in 0..4 {
                out[k] = fold_out(a[k] + n[k] * f[k]);
            }
            return out;
        }
        for k in 0..4 {
            out[k] = shape_lane(self.mode, a[k], f[k]);
        }
        out
    }
}

fn shape_lane(mode: usize, a: f32, f: f32) -> f32 {
    use shape::*;
    match mode {
        TILT => {
            let mut x = absps(f * 3.0);
            x += 1.0;
            x = a * x;
            x + if f < 0.0 { f * 3.0 } else { 0.0 }
        }
        LEAN => {
            let mut x = a * a;
            x = x * x;
            lerp(a, x, f)
        }
        TWIST => {
            let ff = f * 1.98 + 1.0;
            let mid = a > 0.333333 && a <= 0.666666;
            let high = a > 0.666666;
            let k = ff * -0.5 + 1.5;
            let x1 = a * k;
            let x2 = a * ff + (ff - 1.0) * -0.5;
            if high {
                x1 + (1.0 - k)
            } else if mid {
                x2
            } else {
                x1
            }
        }
        WRAP => {
            let x = a * (absps(f) * 8.0 + 1.0);
            x - cvtt(x) as f32
        }
        MIRROR => {
            let k = absps(f) * 9.0 + 1.0;
            let mut x = (a * 2.0 - 1.0) * k;
            x = (x + 1.0) * 0.5;
            x = absps(x);
            x *= 0.5;
            x -= cvtt(x) as f32;
            let mut y = (a * 2.0 - 1.0) * k;
            y = (y + 1.0) * 0.5;
            y = absps(y);
            let z = y - cvtt(y) as f32;
            if x > 0.5 {
                1.0 - z
            } else {
                z
            }
        }
        REFLECT => {
            if a < f {
                1.0 - a
            } else {
                a
            }
        }
        PULSE => {
            let mut x = a * 0.5;
            x *= absps(f) * 8.0 + 1.0;
            x -= cvtt(x) as f32;
            if x > 0.5 {
                1.0
            } else {
                a
            }
        }
        STEP4 => lerp(a, cvtt(a * 4.0) as f32 * 0.25, absps(f)),
        STEP8 => lerp(a, cvtt(a * 8.0) as f32 * 0.125, absps(f)),
        STEP16 => lerp(a, cvtt(a * 16.0) as f32 * 0.0625, absps(f)),
        VARSTEP => {
            let af = absps(f);
            let ff = 128.0 - af * 128.0;
            let s = cvtt(a * ff) as f32 / ff;
            let k = clampv(af * 100.0, 0.0, 1.0);
            lerp(a, s, k)
        }
        SINEWRAP => {
            let y = maxps(f, 0.0625);
            let x = circle((a * 2.0 - 1.0) * (y * 8.0));
            let mut out = vsine(x * PI_F);
            out = out * 0.5 + 0.5;
            lerp(a, out, minps(f * 8.0, 1.0))
        }
        HARMONICS => {
            let mut ff = maxps(f, 0.0625) - 0.0625;
            ff *= 6.4;
            let m = minps(f * 16.0, 1.0);
            let ai = cvtt(ff + 1.0) as f32;
            let b = vsine(circle((a * ai) * 2.0 - 1.0) * PI_F);
            let c = vsine(circle((a * (ai + 1.0)) * 2.0 - 1.0) * PI_F);
            let mut out = lerp(b, c, wrap1(ff));
            out = out * 0.5 + 0.5;
            lerp(a, out, m)
        }
        BUZZ_X2 | BUZZ_X4 | BUZZ_X8 => {
            let n = [2.0, 4.0, 8.0][mode - BUZZ_X2];
            a + circle(a * n) * f
        }
        WRINKLE_X2 | WRINKLE_X4 | WRINKLE_X8 => {
            let n = [2.0, 4.0, 8.0][mode - WRINKLE_X2];
            let x = vsine(circle(a * n) * PI_F);
            fold_out(a + x * f)
        }
        SINE_DOWN_X2 | SINE_DOWN_X4 | SINE_DOWN_X8 => {
            let n = [2.0, 4.0, 8.0][mode - SINE_DOWN_X2];
            let x = (1.0 - a) * f;
            let y = x * vsine(circle(a * n) * PI_F);
            fold_out(a + y)
        }
        SINE_UP_X2 | SINE_UP_X4 | SINE_UP_X8 => {
            let n = [2.0, 4.0, 8.0][mode - SINE_UP_X2];
            let x = a * f;
            let y = x * vsine(circle(a * n) * PI_F);
            fold_out(a + y)
        }
        _ => {
            // BEND
            let x = (1.0 - f) * 0.5;
            let mask = a < x;
            let denom = if mask { x } else { 1.0 - x };
            let m = 0.5 / denom;
            let c = 0.5 - m * x;
            m * a + if mask { 0.0 } else { c }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// ScanningQuadOsc

#[derive(Clone, Copy)]
struct ScanOsc {
    input_phase: F4,
    a: F4,
    read_phase: F4,
    eoc: F4,
    dir: F4,
    output_level: F4,
    output: F4,
    sync_state: [bool; 4],
    mt_mask: [bool; 4],
    frequency: F4,
    step: F4,
    sample_rate: f32,
    nyquist: f32,
    shape: F4,
    low_bank: [i32; 4],
    high_bank: [i32; 4],
    fade: F4,
    num_waves: i32,
    tab_size: i32,
    pm_post_shape: bool,
    sync_mode: i32,
    shaper: Shaper,
}

impl ScanOsc {
    fn new() -> Self {
        let mut o = ScanOsc {
            input_phase: [0.0; 4],
            a: [0.0; 4],
            read_phase: [0.0; 4],
            eoc: [0.0; 4],
            dir: [1.0; 4],
            output_level: [1.0; 4],
            output: [0.0; 4],
            sync_state: [false; 4],
            mt_mask: [false; 4],
            frequency: [0.0; 4],
            step: [0.0; 4],
            sample_rate: 44100.0,
            nyquist: 22050.0,
            shape: [0.0; 4],
            low_bank: [0; 4],
            high_bank: [0; 4],
            fade: [0.0; 4],
            num_waves: 0,
            tab_size: 0,
            pm_post_shape: false,
            sync_mode: 0,
            shaper: Shaper::new(),
        };
        o.set_frequency(&[1.0; 4]);
        o
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.nyquist = sr / 2.0;
        self.calc_step();
    }

    fn calc_step(&mut self) {
        for k in 0..4 {
            self.step[k] = self.frequency[k] / self.sample_rate;
        }
    }

    fn set_frequency(&mut self, f: &F4) {
        for k in 0..4 {
            self.frequency[k] = if f[k] > self.nyquist { self.nyquist } else { f[k] };
        }
        self.calc_step();
    }

    fn set_wavebank(&mut self, num_waves: i32, tab_size: i32) {
        self.num_waves = num_waves;
        self.tab_size = tab_size;
    }

    fn set_scan_position(&mut self, pos: &F4) {
        let nw1 = self.num_waves.wrapping_sub(1);
        for k in 0..4 {
            let lo = cvtt(pos[k]);
            let mut hi = lo.wrapping_add(1);
            if hi < 0 {
                hi = 0;
            }
            if hi > nw1 {
                hi = nw1;
            }
            self.low_bank[k] = lo;
            self.high_bank[k] = hi;
            self.fade[k] = pos[k] - lo as f32;
        }
    }

    fn set_sync_mode(&mut self, mode: i32) {
        if self.sync_mode != mode {
            self.sync_mode = mode;
            self.output_level = [1.0; 4];
            self.dir = [1.0; 4];
        }
    }

    fn reset_phase(&mut self) {
        self.a = [0.5; 4];
    }

    fn sync(&mut self, src: &F4) {
        let mut s = [false; 4];
        for k in 0..4 {
            let syncing = self.sync_state[k];
            self.sync_state[k] = src[k] > 0.0;
            s[k] = self.sync_state[k] && !syncing;
        }
        // Sync is always enabled in Terrorform.
        for k in 0..4 {
            let sk = s[k];
            let a = &mut self.a[k];
            let d = &mut self.dir[k];
            match self.sync_mode {
                1 => {
                    // fifth
                    *d *= if sk { 1.5 } else { 1.0 };
                    if *d > 1.5 {
                        *d = 1.0;
                    }
                }
                2 => {
                    *d *= if sk { 2.0 } else { 1.0 };
                    if *d > 2.0 {
                        *d = 1.0;
                    }
                }
                3 => {
                    *d *= if sk { 0.5 } else { 1.0 };
                    if *d < 0.5 {
                        *d = 1.0;
                    }
                }
                4 => {
                    *d += if sk { 0.5 } else { 0.0 };
                    if *d > 2.0 {
                        *d = 1.0;
                    }
                }
                5 => {
                    *d += if sk { 0.5 } else { 0.0 };
                    if *d > 4.0 {
                        *d = 1.0;
                    }
                }
                6 => {
                    *d -= if sk { 0.5 } else { 0.0 };
                    if *d < 1.0 {
                        *d = 2.0;
                    }
                }
                7 => {
                    *d -= if sk { 0.5 } else { 0.0 };
                    if *d < 1.0 {
                        *d = 4.0;
                    }
                }
                8 => *a -= if sk { 0.5 } else { 0.0 },
                9 => *a -= if sk { 0.25 } else { 0.0 },
                10 => *a += if sk { 0.25 } else { 0.0 },
                11 => *a += if sk { 0.5 } else { 0.0 },
                12 => {
                    *d -= if sk { 1.0 } else { 0.0 };
                    if *d < 0.0 {
                        *d = 1.0;
                    }
                }
                13 | 14 => {
                    let lv = &mut self.output_level[k];
                    if self.mt_mask[k] {
                        *lv = 0.0;
                    }
                    if sk {
                        *lv = 1.0;
                    }
                    if self.mt_mask[k] {
                        *d = 0.0;
                    }
                    if sk {
                        *d = 1.0;
                    }
                    if self.sync_mode == 13 && sk {
                        *a = 0.0;
                    }
                    if *d != 1.0 {
                        *a = 0.0;
                    }
                }
                15 => *d *= if sk { -1.0 } else { 1.0 },
                _ => {
                    // hard sync: a - (a & mask)
                    *a -= if sk { *a } else { 0.0 };
                }
            }
        }
    }

    #[inline]
    fn wrap_phase(rp: f32) -> f32 {
        let neg = rp < 0.0;
        let mut shifts = cvtt(rp) as f32;
        shifts -= if neg { 1.0 } else { 0.0 };
        let mut r = rp - shifts;
        let one = r == 1.0;
        r -= if one && neg { 1.0 } else { 0.0 };
        r
    }

    fn tick(&mut self, data: &[f32]) {
        let mut rp = [0.0f32; 4];
        if self.pm_post_shape {
            let s = self.shaper.process(&self.a, &self.shape);
            for k in 0..4 {
                let v = clampv(s[k], 0.0, 1.0) + self.input_phase[k];
                rp[k] = clampv(Self::wrap_phase(v), 0.0, 1.0);
            }
        } else {
            let mut w = [0.0f32; 4];
            for k in 0..4 {
                w[k] = Self::wrap_phase(self.a[k] + self.input_phase[k]);
            }
            let s = self.shaper.process(&w, &self.shape);
            for k in 0..4 {
                rp[k] = clampv(s[k], 0.0, 1.0);
            }
        }
        self.read_phase = rp;
        let tab = self.tab_size as f32;
        let tab1 = tab - 1.0;
        let ts = self.tab_size;
        let get = |i: i32| -> f32 {
            if i < 0 {
                0.0
            } else {
                data.get(i as usize).copied().unwrap_or(0.0)
            }
        };
        for k in 0..4 {
            let scaled = rp[k] * tab1;
            let mut b = scaled + 1.0;
            if b >= tab {
                b -= tab;
            }
            let ai = cvtt(scaled);
            let bi = cvtt(b);
            let frac = scaled - ai as f32;
            let lo = self.low_bank[k].wrapping_mul(ts);
            let hi = self.high_bank[k].wrapping_mul(ts);
            let low1 = get(lo.wrapping_add(ai));
            let low2 = get(hi.wrapping_add(ai));
            let high1 = get(lo.wrapping_add(bi));
            let high2 = get(hi.wrapping_add(bi));
            let r1 = lerp(low1, high1, frac);
            let r2 = lerp(low2, high2, frac);
            let out = lerp(r1, r2, self.fade[k]);
            self.output[k] = out * self.output_level[k];

            let mut a = self.a[k] + self.step[k] * self.dir[k];
            let mt = a >= 1.0;
            let lt = a < 0.0;
            a += if lt { 1.0 } else { 0.0 };
            a -= if mt { 1.0 } else { 0.0 };
            self.a[k] = a;
            self.mt_mask[k] = mt;
            self.eoc[k] = if lt || mt { 1.0 } else { 0.0 };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sub oscillator

#[derive(Clone, Copy)]
struct SubOsc {
    counter: F4,
    trig: F4,
    prev: F4,
    wave: [F4; 3],
}

impl SubOsc {
    fn new() -> Self {
        let mut s = SubOsc { counter: [0.0; 4], trig: [0.0; 4], prev: [0.0; 4], wave: [[0.0; 4]; 3] };
        s.set_wave(0.25);
        s
    }

    fn set_wave(&mut self, p: f32) {
        let t = p * 3.0;
        self.wave[0] = [minps(t, 1.0); 4];
        self.wave[1] = [clampv(t - 1.0, 0.0, 1.0); 4];
        self.wave[2] = [clampv(t - 2.0, 0.0, 1.0); 4];
    }

    fn process(&mut self, x: &F4, phasor: &F4, eoc: &F4, step: &F4, dir: &F4) -> F4 {
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let mut c = self.counter[k] + eoc[k];
            if c > 1.0 {
                c = 0.0;
            }
            self.counter[k] = c;
            let st = step[k] * dir[k];
            let a = phasor[k] * 0.5 + c * 0.5;
            let mut b = a + 0.5;
            b -= if b >= 1.0 { 1.0 } else { 0.0 };
            let saw = (b * 2.0 - 1.0) - polyblep(b, st);
            let mut y = if a < 0.5 { 1.0 } else { -1.0 };
            y += polyblep(a, st);
            let square = y - polyblep(b, st);
            let cc = (a - 0.5) * 2.005;
            let sine = vsine(cc * 3.1415926) * -1.0;
            if x[k] > 0.00001 && self.prev[k] <= -0.00001 {
                self.trig[k] = 1.0 - self.trig[k];
            }
            self.prev[k] = x[k];
            let glitch = self.trig[k] * 2.0 - 1.0;
            let mut o = lerp(sine, saw, self.wave[0][k]);
            o = lerp(o, square, self.wave[1][k]);
            out[k] = lerp(o, glitch, self.wave[2][k]);
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Enhancer

#[derive(Clone, Copy)]
struct Enhancer {
    mode: i32,
    update_rate_scale: f32,
    update_rate_offset: f32,
    counter: F4,
    y: F4,
    a: F4,
    b: F4,
    phasor: F4,
    output: F4,
}

impl Enhancer {
    fn new() -> Self {
        let mut e = Enhancer {
            mode: 0,
            update_rate_scale: 0.0,
            update_rate_offset: 0.0,
            counter: [0.0; 4],
            y: [0.0; 4],
            a: [0.0; 4],
            b: [0.0; 4],
            phasor: [0.0; 4],
            output: [0.0; 4],
        };
        e.set_sample_rate(44100.0);
        e
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.update_rate_offset = 0.03 * (44100.0 / sr);
        self.update_rate_scale = 1.0 - self.update_rate_offset;
    }

    fn set_mode(&mut self, mode: i32) {
        if mode != self.mode {
            self.mode = mode.clamp(0, NUM_ENHANCERS as i32 - 1);
        }
    }

    fn process(&mut self, x: &F4, param: &F4) -> F4 {
        const INT_MAX_F: f32 = 2147483648.0;
        const INV_INT_MAX_F: f32 = 1.0 / 2147483648.0;
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let xk = x[k];
            let pk = param[k];
            let mut ur = 1.0 - pk;
            ur = ur * ur;
            ur = ur * ur;
            ur *= self.update_rate_scale;
            ur += self.update_rate_offset;
            out[k] = match self.mode {
                0 => {
                    self.counter[k] += ur;
                    if self.counter[k] >= 1.0 {
                        self.counter[k] -= 1.0;
                        self.y[k] = xk;
                    }
                    self.y[k]
                }
                1 => {
                    let mut a = 1.0 - pk * 0.8;
                    a = (a * a) * 64.0;
                    self.a[k] = a;
                    let y = cvtt(xk * a) as f32 / a;
                    self.y[k] = y;
                    lerp(xk, y, clampv(pk * 64.0, 0.0, 1.0))
                }
                2 | 3 => {
                    let xi = cvtt(xk * INT_MAX_F);
                    let yi = cvtt(self.phasor[k] * INT_MAX_F);
                    let r = if self.mode == 2 { xi & yi } else { xi ^ yi };
                    let v = r as f32 * INV_INT_MAX_F;
                    if self.mode == 2 {
                        self.y[k] = v;
                    } else {
                        self.a[k] = v;
                    }
                    lerp(xk, v, pk)
                }
                4 => lerp(xk, f32::from_bits(xk.to_bits() & self.phasor[k].to_bits()), pk),
                5 => {
                    self.a[k] = pk + 1.0;
                    drive_signal(xk, self.a[k])
                }
                6 => {
                    let a = pk * 16.0;
                    self.a[k] = a;
                    let y = xk * vcosine(circle(self.phasor[k] * a) * PI_F);
                    self.y[k] = y;
                    lerp(xk, y, clampv(a, 0.0, 1.0))
                }
                7 => {
                    let mut y = ((xk * xk) * xk) * xk;
                    if xk < 0.0 {
                        y *= -1.0;
                    }
                    self.y[k] = y;
                    lerp(xk, y, pk)
                }
                8 => {
                    let a = pk * 8.0;
                    self.a[k] = a;
                    let y = vsine(circle(xk * a) * PI_F);
                    self.y[k] = y;
                    lerp(xk, y, clampv(a, 0.0, 1.0))
                }
                9 => {
                    let mut y = xk * 0.5 + 0.5;
                    y = mirror_ps(y, pk + 0.00001);
                    y = (y + -0.5) * 2.0;
                    self.y[k] = y;
                    y
                }
                _ => {
                    let a = pk * 4.0;
                    let ai = cvtt(a + 1.0);
                    let a = wrap1(a);
                    self.a[k] = a;
                    let b = ai as f32 - 0.000001;
                    self.b[k] = b;
                    lerp(circle(xk * b), circle(xk * (b + 1.0)), a)
                }
            };
        }
        self.output = out;
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Lowpass gate with AR envelope

#[derive(Clone, Copy)]
struct OnePoleAlt {
    max_cutoff: f32,
    sin_k: f32,
    a: F4,
    b: F4,
    z: F4,
}

impl OnePoleAlt {
    fn new() -> Self {
        let mut f = OnePoleAlt { max_cutoff: 0.0, sin_k: 0.0, a: [0.0; 4], b: [1.0; 4], z: [0.0; 4] };
        f.set_sample_rate(44100.0);
        f
    }

    fn set_sample_rate(&mut self, sr: f32) {
        let inv = 1.0 / sr;
        self.max_cutoff = sr / 2.0 - 2.0;
        self.sin_k = libm::sin(TWO_PI * inv as f64) as f32;
    }
}

#[derive(Clone, Copy)]
struct Lpg {
    mode: i32,
    env: F4,
    // VecAREnvelope / VecSegment
    seg: F4,
    rate: F4,
    epsilon: F4,
    inv_time_scale: F4,
    prev_trigger: F4,
    rising: [bool; 4],
    target: F4,
    rise_rate: F4,
    fall_rate: F4,
    one_shot: bool,
    lpf1: OnePoleAlt,
    lpf2: OnePoleAlt,
}

impl Lpg {
    fn new() -> Self {
        let mut g = Lpg {
            mode: 0,
            env: [0.0; 4],
            seg: [0.0; 4],
            rate: [1.0; 4],
            epsilon: [0.000031; 4],
            inv_time_scale: [1.0; 4],
            prev_trigger: [0.0; 4],
            rising: [false; 4],
            target: [0.0; 4],
            rise_rate: [0.99; 4],
            fall_rate: [0.99; 4],
            one_shot: false,
            lpf1: OnePoleAlt::new(),
            lpf2: OnePoleAlt::new(),
        };
        g.set_decay(&[1.0; 4], false);
        g
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.lpf1.set_sample_rate(sr);
        self.lpf2.set_sample_rate(sr);
        let ts = sr / 44100.0;
        self.inv_time_scale = [1.0 / ts; 4];
    }

    fn curve(v: f32, long: bool, base: f32, top: f32) -> f32 {
        let off = if long { 0.25 } else { 0.0 };
        let mut x = clampv(v, 0.0, 1.0) * (0.75 + off);
        x = base - base * x;
        let mut r = x * x;
        r *= x;
        r *= x;
        r *= x;
        r *= x;
        top - r
    }

    fn set_attack(&mut self, v: &F4, long: bool) {
        for k in 0..4 {
            self.rise_rate[k] = Self::curve(v[k], long, 0.62, 0.99999);
        }
    }

    fn set_decay(&mut self, v: &F4, long: bool) {
        for k in 0..4 {
            self.fall_rate[k] = Self::curve(v[k], long, 0.4, 0.999995);
        }
    }

    fn process(&mut self, x: &F4, trigger: &F4) -> F4 {
        const IN_EPS: f32 = 0.0001;
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let t = trigger[k];
            let rising_edge = t > IN_EPS && self.prev_trigger[k] <= IN_EPS;
            let falling_edge;
            if self.one_shot {
                if rising_edge {
                    self.rising[k] = true;
                }
                let finished = self.seg[k] < self.epsilon[k];
                falling_edge = self.rising[k] && !rising_edge && finished;
                if falling_edge {
                    self.rising[k] = false;
                }
            } else {
                falling_edge = t <= IN_EPS && self.prev_trigger[k] > IN_EPS;
                self.rising[k] = t > 0.0;
            }
            if rising_edge {
                self.target[k] = t;
                self.seg[k] = self.target[k] - self.seg[k];
            }
            if falling_edge {
                self.seg[k] = self.target[k] - self.seg[k];
            }
            if rising_edge {
                self.epsilon[k] = 0.002;
            }
            if falling_edge {
                self.epsilon[k] = 0.000031;
            }
            self.rate[k] = if self.rising[k] { self.rise_rate[k] } else { self.fall_rate[k] };
            self.seg[k] *= simdmath::pow(self.rate[k], self.inv_time_scale[k]);
            let env = if self.rising[k] { self.target[k] - self.seg[k] } else { self.seg[k] };
            self.env[k] = env;
            self.prev_trigger[k] = t;

            let vca = x[k] * env;
            let cutoff = ((env * env) * env) * 22050.0;
            let fc = clampv(cutoff * 0.5, 1.0, self.lpf1.max_cutoff) * self.lpf1.sin_k;
            let a = vsine(fc);
            let b = 1.0 - a;
            self.lpf1.a[k] = a;
            self.lpf1.b[k] = b;
            self.lpf2.a[k] = a;
            self.lpf2.b[k] = b;
            self.lpf1.z[k] = a * x[k] + self.lpf1.z[k] * b;
            self.lpf2.z[k] = a * self.lpf1.z[k] + self.lpf2.z[k] * b;
            let filter = self.lpf2.z[k];
            out[k] = match self.mode {
                1 => vca,
                2 => filter,
                3 => env * filter,
                _ => x[k],
            };
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Module

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.glacier.forge",
    name: "Glacier Forge",
    family: "Glacier",
    description: "Polyphonic scanning wavetable oscillator: 64 factory + 64 user banks, 27 phase shapers, 11 enhancers, 16 sync modes, sub oscillator, FM, feedback skew and lowpass gate",
    tags: &["oscillator", "wavetable", "polyphonic", "lowpass gate", "fm"],
    hp: 28,
    params: &[
        ParamSpec::knob("Octave", -3.0, 3.0, 0.0).snapped(),
        ParamSpec::knob("Coarse tune", -1.0, 1.0, 0.0).unit(" semitones", 0.0, 12.0, 0.0),
        ParamSpec::knob("Fine tune", -0.041666, 0.041666, 0.0).unit(" cents", 0.0, 1200.0, 0.0),
        ParamSpec::knob("Bank", 0.0, 63.0, 0.0).snapped(),
        ParamSpec::knob("Wave", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Shape type", 0.0, 26.0, 0.0, &[
            "Bend", "Tilt", "Lean", "Twist", "Wrap", "Sine wrap", "Mirror", "Harmonics", "Warble",
            "Reflect", "Pulse", "Step 4", "Step 8", "Step 16", "Variable step", "Buzz x2", "Buzz x4",
            "Buzz x8", "Wrinkle x2", "Wrinkle x4", "Wrinkle x8", "Sine down x2", "Sine down x4",
            "Sine down x8", "Sine up x2", "Sine up x4", "Sine up x8",
        ]),
        ParamSpec::knob("Shape depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Enhancer type", 0.0, 10.0, 0.0, &[
            "Bitcrush", "Quantise", "Bit AND", "Bit XOR", "Float AND", "Overdrive", "Ring multiply",
            "Sharpen", "Sine fold", "Fold", "Mirror",
        ]),
        ParamSpec::knob("Enhancer depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Gate attack", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Gate decay", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Phase feedback skew", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sub oscillator level", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sub oscillator wave", 0.0, 1.0, 0.0),
        ParamSpec::knob("V/oct 1 depth", -1.0, 1.0, 1.0),
        ParamSpec::knob("V/oct 2 depth", -1.0, 1.0, 1.0),
        ParamSpec::knob("Bank CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Bank CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Wave CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Wave CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Shape type CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Shape type CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Shape depth CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Shape depth CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Enhancer type CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Enhancer type CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Enhancer depth CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Enhancer depth CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Gate attack CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Gate attack CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Gate decay CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Gate decay CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("FM A VCA gain", 0.0, 1.0, 0.0),
        ParamSpec::knob("FM A1 level", 0.0, 1.0, 0.0),
        ParamSpec::knob("FM A2 level", 0.0, 1.0, 0.0),
        ParamSpec::knob("FM B VCA gain", 0.0, 1.0, 0.0),
        ParamSpec::knob("FM B1 level", 0.0, 1.0, 0.0),
        ParamSpec::knob("FM B2 level", 0.0, 1.0, 0.0),
        ParamSpec::button("Gate mode (tap to cycle, hold to toggle)"),
        ParamSpec::switch("Gate time range", 0.0, 1.0, 0.0, &["Short", "Long"]),
        ParamSpec::switch("Gate velocity sensitivity", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Gate trigger mode", 0.0, 1.0, 0.0, &["Gate", "Trigger"]),
        ParamSpec::switch("User waves", 0.0, 1.0, 0.0, &["Factory", "User"]),
        ParamSpec::switch("Weak sync 1", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Weak sync 2", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("FM mode", 0.0, 1.0, 0.0, &["Phase", "Through-zero"]),
        ParamSpec::switch("Enhancer and gate order", 0.0, 1.0, 0.0, &["Enhancer first", "Gate first"]),
        ParamSpec::switch("LFO mode", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Zero frequency mode", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Phasor shaping", 0.0, 1.0, 0.0, &["Before PM", "After PM"]),
        ParamSpec::switch("Display CV offset", 0.0, 1.0, 1.0, &["Off", "On"]),
    ],
    inputs: &[
        "V/oct 1",
        "V/oct 2",
        "Bank CV 1",
        "Bank CV 2",
        "Wave CV 1",
        "Wave CV 2",
        "Shape type CV 1",
        "Shape type CV 2",
        "Shape depth CV 1",
        "Shape depth CV 2",
        "Enhancer type CV 1",
        "Enhancer type CV 2",
        "Enhancer depth CV 1",
        "Enhancer depth CV 2",
        "FM A VCA",
        "FM A1",
        "FM A2",
        "FM B VCA",
        "FM B1",
        "FM B2",
        "Sync 1",
        "Sync 2",
        "Gate attack CV 1",
        "Gate attack CV 2",
        "Gate decay CV 1",
        "Gate decay CV 2",
        "Gate trigger 1",
        "Gate trigger 2",
        "Skew CV",
    ],
    outputs: &["Phasor", "End of cycle", "Shaped phasor", "Raw wave", "Enhancer", "Envelope", "Sub oscillator", "Main"],
    lights: 16,
    origin: origin("Terrorform"),
};

const GROUPS: usize = 4;
static NO_DATA: [f32; 0] = [];

/// Factory bank names, in bank-knob order.
pub fn bank_name(bank: usize) -> &'static str {
    ROM.get(bank).map(|b| b.name).unwrap_or("")
}

struct UserBank {
    data: Option<Vec<f32>>,
    size: i32,
    wavelength: i32,
    filled: bool,
    name: String,
}

impl UserBank {
    fn empty(bank: usize) -> Self {
        UserBank {
            data: None,
            size: 1,
            wavelength: WAVELENGTH_CAP as i32,
            filled: false,
            name: alloc::format!("EMPTY_{}", bank + 1),
        }
    }
}

pub struct Terrorform {
    counter: i32,
    num_voices: i32,
    num_active_channels: usize,
    num_active_groups: usize,
    spread_active: bool,
    panel_style: i64,
    display_style: i64,

    osc: [ScanOsc; GROUPS],
    enhancer: [Enhancer; GROUPS],
    lpg: [Lpg; GROUPS],
    sub_osc: [SubOsc; GROUPS],
    main_dc: [VecOnePole; GROUPS],
    raw_dc: [VecOnePole; GROUPS],
    enhancer_dc: [VecOnePole; GROUPS],

    user: Vec<UserBank>,
    read_from_user: bool,
    max_num_banks: i32,
    bank_i: i32,
    num_waves_in_table: f32,
    shape_type_i: usize,
    enhance_type_i: i32,
    post_pm_shape: bool,
    lfo_mode: bool,
    zero_freq: bool,
    weak_sync: [bool; 2],
    sync_choice: i64,

    lpg_mode: i32,
    lpg_timer: f32,
    lpg_held: bool,
    lpg_prev: bool,
    lpg_long: bool,
    lpg_velocity: bool,
    lpg_trigger_mode: bool,
    true_fm_enabled: bool,
    prev_true_fm: f32,
    minus_12db: bool,

    mono: [bool; 10],
    fm_vca_connected: [bool; 2],
    skew_param: f32,
    skew_cv: f32,

    freqs: [f32; 16],
    waves: [f32; 16],
    shapes: [f32; 16],
    enhances: [f32; 16],
    attacks: [f32; 16],
    decays: [f32; 16],
    skew: [f32; 16],
    prev_sync: [F4; 2],
}

impl Default for Terrorform {
    fn default() -> Self {
        let mut raw_dc = VecOnePole::new();
        raw_dc.set_cutoff_freq(2.0);
        let mut enh_dc = VecOnePole::new();
        enh_dc.set_cutoff_freq(2.0);
        let mut osc = ScanOsc::new();
        osc.set_wavebank(ROM[0].num_waves, ROM[0].wave_len);
        osc.set_scan_position(&[0.0; 4]);
        Terrorform {
            counter: 512,
            num_voices: 0,
            num_active_channels: 0,
            num_active_groups: 0,
            spread_active: false,
            panel_style: 0,
            display_style: 0,
            osc: [osc; GROUPS],
            enhancer: [Enhancer::new(); GROUPS],
            lpg: [Lpg::new(); GROUPS],
            sub_osc: [SubOsc::new(); GROUPS],
            main_dc: [VecOnePole::new(); GROUPS],
            raw_dc: [raw_dc; GROUPS],
            enhancer_dc: [enh_dc; GROUPS],
            user: (0..MAX_BANKS).map(UserBank::empty).collect(),
            read_from_user: false,
            max_num_banks: NUM_ROM_BANKS as i32,
            bank_i: -1,
            num_waves_in_table: 1.0,
            shape_type_i: 0,
            enhance_type_i: 0,
            post_pm_shape: false,
            lfo_mode: false,
            zero_freq: false,
            weak_sync: [false; 2],
            sync_choice: 0,
            lpg_mode: 0,
            lpg_timer: 0.0,
            lpg_held: false,
            lpg_prev: false,
            lpg_long: false,
            lpg_velocity: false,
            lpg_trigger_mode: false,
            true_fm_enabled: false,
            prev_true_fm: 0.0,
            minus_12db: false,
            mono: [false; 10],
            fm_vca_connected: [false; 2],
            skew_param: 0.0,
            skew_cv: 0.0,
            freqs: [0.0; 16],
            waves: [0.0; 16],
            shapes: [0.0; 16],
            enhances: [0.0; 16],
            attacks: [0.0; 16],
            decays: [0.0; 16],
            skew: [0.0; 16],
            prev_sync: [[0.0; 4]; 2],
        }
    }
}

/// Mono-broadcast or per-lane load of four voltages (upstream `isMono ? set1 : load`).
#[inline]
fn load4(io: &ModuleIo, port: usize, mono: bool, g: usize) -> F4 {
    let v = &io.inputs[port].voltages;
    if mono {
        [v[0]; 4]
    } else {
        [v[g], v[g + 1], v[g + 2], v[g + 3]]
    }
}

impl Terrorform {
    fn bank_data(&self) -> (&[f32], i32, i32) {
        let b = self.bank_i.max(0) as usize;
        if self.read_from_user {
            let u = &self.user[b.min(MAX_BANKS - 1)];
            (u.data.as_deref().unwrap_or(&NO_DATA), u.size, u.wavelength)
        } else {
            let r = &ROM[b.min(NUM_ROM_BANKS - 1)];
            (r.data(), r.num_waves, r.wave_len)
        }
    }

    fn slow_update(&mut self, io: &mut ModuleIo) {
        let prm = |k: usize| io.params[k];
        let vin = |k: usize| io.inputs[k].voltage(0);
        self.read_from_user = prm(p::USER_BANK) > 0.5;
        self.max_num_banks = if self.read_from_user { MAX_BANKS as i32 } else { NUM_ROM_BANKS as i32 };

        let root_bank = prm(p::BANK);
        let mut bank_cv = (vin(i::BANK_1) * prm(p::BANK_CV_1) * 0.1) + (vin(i::BANK_2) * prm(p::BANK_CV_2) * 0.1);
        bank_cv *= (self.max_num_banks - 1) as f32;
        let bank = (bank_cv + root_bank).clamp(0.0, (self.max_num_banks - 1) as f32);
        if self.bank_i != bank as i32 {
            self.bank_i = bank as i32;
        }

        let root_shape = prm(p::SHAPE_TYPE);
        let mut shape_cv = (vin(i::SHAPE_TYPE_1) * prm(p::SHAPE_TYPE_CV_1) * 0.1)
            + (vin(i::SHAPE_TYPE_2) * prm(p::SHAPE_TYPE_CV_2) * 0.1);
        shape_cv *= NUM_SHAPES as f32 - 1.0;
        let shape_type = (shape_cv + root_shape).clamp(0.0, NUM_SHAPES as f32 - 1.0);
        self.shape_type_i = PHASOR_SHAPE_MAP[shape_type as usize];

        self.post_pm_shape = prm(p::POST_PM_SHAPE) > 0.0;

        let root_enh = prm(p::ENHANCE_TYPE);
        let mut enh_cv = (vin(i::ENHANCE_TYPE_1) * prm(p::ENHANCE_TYPE_CV_1) * 0.1)
            + (vin(i::ENHANCE_TYPE_2) * prm(p::ENHANCE_TYPE_CV_2) * 0.1);
        enh_cv *= (NUM_ENHANCERS - 1) as f32;
        let enh = (enh_cv + root_enh).clamp(0.0, (NUM_ENHANCERS - 1) as f32);
        self.enhance_type_i = enh as i32;

        self.lfo_mode = prm(p::LFO) > 0.0;
        self.weak_sync[0] = prm(p::WEAK_SYNC_1) > 0.5;
        self.weak_sync[1] = prm(p::WEAK_SYNC_2) > 0.5;

        let zero = prm(p::ZERO) > 0.0;
        if !self.zero_freq && zero {
            for o in self.osc.iter_mut() {
                o.reset_phase();
            }
        }
        self.zero_freq = zero;

        let (_, nw, ts) = self.bank_data();
        let dc_cut = if self.lfo_mode { 0.0 } else { 2.0 };
        for c in 0..GROUPS {
            self.lpg[c].mode = self.lpg_mode;
            io.lights[l::USER_BANK] = if self.read_from_user { 1.0 } else { 0.0 };
            self.osc[c].set_wavebank(nw, ts);
            self.osc[c].shaper.mode = self.shape_type_i;
            self.enhancer[c].set_mode(self.enhance_type_i);
            self.osc[c].set_sync_mode(self.sync_choice as i32);
            self.osc[c].pm_post_shape = self.post_pm_shape;
            self.main_dc[c].set_cutoff_freq(dc_cut);
            self.raw_dc[c].set_cutoff_freq(dc_cut);
        }
        self.num_waves_in_table = self.osc[0].num_waves as f32 - 1.0;

        let (r, g, b) = match self.lpg_mode {
            1 => (1.0, 0.0, 0.0),
            2 => (0.0, 1.0, 0.0),
            3 => (0.0, 0.0, 1.0),
            _ => (0.0, 0.0, 0.0),
        };
        io.lights[l::LPG_RED] = r;
        io.lights[l::LPG_GREEN] = g;
        io.lights[l::LPG_BLUE] = b;

        self.lpg_long = prm(p::LPG_LONG) > 0.0;
        self.lpg_velocity = prm(p::LPG_VELOCITY) > 0.0;
        self.lpg_trigger_mode = prm(p::LPG_TRIGGER) > 0.0;
        let dim = if self.lpg_mode == 0 { 0.5 } else { 1.0 };
        io.lights[l::LPG_LONG] = (if self.lpg_long { 1.0 } else { 0.0 }) * dim;
        io.lights[l::LPG_VELOCITY] = (if self.lpg_velocity { 1.0 } else { 0.0 }) * dim;
        io.lights[l::LPG_TRIGGER] = (if self.lpg_trigger_mode { 1.0 } else { 0.0 }) * dim;

        let b2f = |b: bool| if b { 1.0 } else { 0.0 };
        io.lights[l::TRUE_FM] = b2f(self.true_fm_enabled);
        io.lights[l::POST_PM_SHAPE] = b2f(self.post_pm_shape);
        io.lights[l::SWAP] = prm(p::SWAP);
        io.lights[l::WEAK_SYNC_1] = b2f(self.weak_sync[0]);
        io.lights[l::WEAK_SYNC_2] = b2f(self.weak_sync[1]);
        io.lights[l::LFO] = b2f(self.lfo_mode);
        io.lights[l::ZERO] = b2f(self.zero_freq);
        io.lights[l::DISPLAY_CV] = b2f(prm(p::DISPLAY_CV) > 0.5);

        let mono_ports = [
            i::TRIGGER_1,
            i::TRIGGER_2,
            i::SYNC_1,
            i::SYNC_2,
            i::FM_A1,
            i::FM_A2,
            i::FM_B1,
            i::FM_B2,
            i::FM_A_VCA,
            i::FM_B_VCA,
        ];
        for (k, &port) in mono_ports.iter().enumerate() {
            self.mono[k] = io.inputs[port].is_monophonic();
        }
        self.fm_vca_connected = [io.inputs[i::FM_A_VCA].is_connected(), io.inputs[i::FM_B_VCA].is_connected()];

        let skew_conn = io.inputs[i::SKEW].is_connected();
        self.skew_param = if skew_conn { 0.0 } else { prm(p::SKEW) * 0.18 };
        self.skew_cv = if skew_conn { prm(p::SKEW) } else { 0.0 };

        // manageVoices
        let ch = if self.num_voices == 0 {
            io.inputs[i::VOCT_1].channels().max(io.inputs[i::VOCT_2].channels()) as i32
        } else {
            self.num_voices
        };
        self.num_active_channels = ch.clamp(1, 16) as usize;
        self.num_active_groups = libm::ceilf(self.num_active_channels as f32 / 4.0).max(1.0) as usize;
    }

    fn clear_user_banks(&mut self) {
        for (b, u) in self.user.iter_mut().enumerate() {
            *u = UserBank::empty(b);
        }
    }
}

impl RackModule for Terrorform {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        for c in 0..GROUPS {
            self.osc[c].set_sample_rate(sr);
            self.enhancer[c].set_sample_rate(sr);
            self.lpg[c].set_sample_rate(sr);
            self.main_dc[c].set_sample_rate(sr);
            self.raw_dc[c].set_sample_rate(sr);
            self.enhancer_dc[c].set_sample_rate(sr);
        }
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        for k in [p::WEAK_SYNC_1, p::WEAK_SYNC_2, p::ZERO, p::POST_PM_SHAPE, p::TRUE_FM, p::SWAP] {
            io.params[k] = 0.0;
        }
        self.minus_12db = false;
        self.lpg_mode = 0;
        self.sync_choice = 0;
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        self.counter += 1;
        if self.counter > 512 {
            self.slow_update(io);
            self.counter = 0;
        }

        // Gate mode button: tap cycles VCA/filter/both, hold for 0.5 s toggles bypass.
        let pressed = io.params[p::LPG_MODE] > 0.5;
        if pressed {
            if self.lpg_timer < 0.5 {
                self.lpg_timer += args.sample_time;
            }
            if self.lpg_timer >= 0.5 && !self.lpg_held {
                self.lpg_held = true;
                self.lpg_mode = if self.lpg_mode > 0 { 0 } else { 1 };
            }
        }
        if !pressed && self.lpg_prev {
            if !self.lpg_held && self.lpg_mode != 0 {
                self.lpg_mode += 1;
                if self.lpg_mode == 4 {
                    self.lpg_mode = 1;
                }
            }
            self.lpg_held = false;
            self.lpg_timer = 0.0;
        }
        self.lpg_prev = pressed;

        let prm = |k: usize| io.params[k];
        let swap = prm(p::SWAP) > 0.0;
        let true_fm_value = prm(p::TRUE_FM);
        self.true_fm_enabled = true_fm_value > 0.0;
        if true_fm_value != self.prev_true_fm {
            for c in 0..self.num_active_groups {
                self.osc[c].reset_phase();
            }
        }
        self.prev_true_fm = true_fm_value;

        let mut root_pitch = (prm(p::OCTAVE) as i32) as f32;
        root_pitch += prm(p::COARSE);
        root_pitch += prm(p::FINE);
        let root_wave = prm(p::WAVE);
        let root_shape = prm(p::SHAPE_DEPTH);
        let root_enh = prm(p::ENHANCE_DEPTH);
        let attack_param = prm(p::LPG_ATTACK);
        let decay_param = prm(p::LPG_DECAY);
        let (pcv1, pcv2) = (prm(p::VOCT_1_CV), prm(p::VOCT_2_CV));
        let (wcv1, wcv2) = (prm(p::WAVE_CV_1), prm(p::WAVE_CV_2));
        let (scv1, scv2) = (prm(p::SHAPE_DEPTH_CV_1), prm(p::SHAPE_DEPTH_CV_2));
        let (ecv1, ecv2) = (prm(p::ENHANCE_DEPTH_CV_1), prm(p::ENHANCE_DEPTH_CV_2));
        let (acv1, acv2) = (prm(p::LPG_ATTACK_CV_1), prm(p::LPG_ATTACK_CV_2));
        let (dcv1, dcv2) = (prm(p::LPG_DECAY_CV_1), prm(p::LPG_DECAY_CV_2));
        let nwt = self.num_waves_in_table;
        {
            let pv = |port: usize, c: usize| io.inputs[port].poly_voltage(c);
            for c in 0..self.num_active_channels {
                self.freqs[c] = pitch2freq(pv(i::VOCT_1, c) * pcv1 + pv(i::VOCT_2, c) * pcv2 + root_pitch);
                let mut wcv = pv(i::WAVE_1, c) * wcv1 * 0.1;
                wcv += pv(i::WAVE_2, c) * wcv2 * 0.1;
                self.waves[c] = (root_wave + wcv) * nwt;
                let mut scv = pv(i::SHAPE_DEPTH_1, c) * scv1 * 0.1;
                scv += pv(i::SHAPE_DEPTH_2, c) * scv2 * 0.1;
                self.shapes[c] = root_shape + scv;
                let mut ecv = pv(i::ENHANCE_DEPTH_1, c) * ecv1 * 0.1;
                ecv += pv(i::ENHANCE_DEPTH_2, c) * ecv2 * 0.1;
                self.enhances[c] = root_enh + ecv;
                let mut a = attack_param;
                a += pv(i::ATTACK_1, c) * acv1 * 0.1;
                a += pv(i::ATTACK_2, c) * acv2 * 0.1;
                self.attacks[c] = a;
                let mut d = decay_param;
                d += pv(i::DECAY_1, c) * dcv1 * 0.1;
                d += pv(i::DECAY_2, c) * dcv2 * 0.1;
                self.decays[c] = d;
                let mut s = self.skew_param;
                s += pv(i::SKEW, c) * self.skew_cv * 0.018;
                self.skew[c] = s;
            }
        }

        let fm_a1 = prm(p::FM_A1) * 0.2;
        let fm_a2 = prm(p::FM_A2) * 0.2;
        let fm_b1 = prm(p::FM_B1) * 0.2;
        let fm_b2 = prm(p::FM_B2) * 0.2;
        let fm_avca = prm(p::FM_A_VCA) * 0.1;
        let fm_bvca = prm(p::FM_B_VCA) * 0.1;
        let sub_wave = prm(p::SUB_WAVE);
        let sub_level = prm(p::SUB_LEVEL);
        let main_level = if self.minus_12db { 1.25 } else { 5.0 };
        let [m_tr1, m_tr2, m_s1, m_s2, m_a1, m_a2, m_b1, m_b2, m_av, m_bv] = self.mono;

        let (data_ptr, data_len) = {
            let (d, _, _) = self.bank_data();
            (d.as_ptr(), d.len())
        };
        // SAFETY: `bank_data` points into static ROM or a user bank that is not modified
        // during `process`.
        let data: &[f32] = unsafe { core::slice::from_raw_parts(data_ptr, data_len) };

        for c in 0..self.num_active_groups {
            let g = c * 4;
            // Sync
            let s1 = load4(io, i::SYNC_1, m_s1, g);
            let s2 = load4(io, i::SYNC_2, m_s2, g);
            let mut pulse = [0.0f32; 4];
            for k in 0..4 {
                let quarter = self.osc[c].a[k] < 0.25;
                let mut p1 = if self.prev_sync[0][k] <= 0.0 && s1[k] > 0.0 { 1.0 } else { 0.0 };
                let mut p2 = if self.prev_sync[1][k] <= 0.0 && s2[k] > 0.0 { 1.0 } else { 0.0 };
                if self.weak_sync[0] && !quarter {
                    p1 = 0.0;
                }
                if self.weak_sync[1] && !quarter {
                    p2 = 0.0;
                }
                pulse[k] = p1 + p2;
            }
            self.prev_sync = [s1, s2];
            self.osc[c].sync(&pulse);

            // Gate triggers
            let mut t1 = load4(io, i::TRIGGER_1, m_tr1, g);
            let mut t2 = load4(io, i::TRIGGER_2, m_tr2, g);
            let mut trig = [0.0f32; 4];
            for k in 0..4 {
                t1[k] *= 0.1;
                t2[k] *= 0.1;
                if !self.lpg_velocity {
                    t1[k] = if t1[k] > 0.0 { 1.0 } else { 0.0 };
                    t2[k] = if t2[k] > 0.0 { 1.0 } else { 0.0 };
                }
                trig[k] = clampv(t1[k] + t2[k], 0.0, 1.0);
            }
            let mut tmp = [0.0f32; 4];
            tmp.copy_from_slice(&self.attacks[g..g + 4]);
            self.lpg[c].set_attack(&tmp, self.lpg_long);
            tmp.copy_from_slice(&self.decays[g..g + 4]);
            self.lpg[c].set_decay(&tmp, self.lpg_long);
            self.lpg[c].one_shot = self.lpg_trigger_mode;

            // FM
            let a1 = load4(io, i::FM_A1, m_a1, g);
            let a2 = load4(io, i::FM_A2, m_a2, g);
            let av = load4(io, i::FM_A_VCA, m_av, g);
            let b1 = load4(io, i::FM_B1, m_b1, g);
            let b2 = load4(io, i::FM_B2, m_b2, g);
            let bv = load4(io, i::FM_B_VCA, m_bv, g);
            let mut freq = [0.0f32; 4];
            let mut wave = [0.0f32; 4];
            let mut shp = [0.0f32; 4];
            let mut enh = [0.0f32; 4];
            for k in 0..4 {
                let mut fa = a1[k] * fm_a1;
                fa += a2[k] * fm_a2;
                let va = if self.fm_vca_connected[0] { av[k] * fm_avca } else { 1.0 };
                fa *= va;
                let mut fb = b1[k] * fm_b1;
                fb += b2[k] * fm_b2;
                let vb = if self.fm_vca_connected[1] { bv[k] * fm_bvca } else { 1.0 };
                fb *= vb;
                let sum = fa + fb;
                let mut f = self.freqs[g + k];
                f *= if self.lfo_mode { 0.01 } else { 1.0 };
                f *= if self.zero_freq { 0.0 } else { 1.0 };
                f += if self.true_fm_enabled { sum * 1000.0 } else { 0.0 };
                freq[k] = f;
                let ip = if self.true_fm_enabled { 0.0 } else { sum };
                self.osc[c].input_phase[k] = ip + self.osc[c].output[k] * self.skew[g + k];
                wave[k] = clampv(self.waves[g + k], 0.0, nwt);
                shp[k] = clampv(self.shapes[g + k], 0.0, 1.0);
                enh[k] = clampv(self.enhances[g + k], 0.0, 1.0);
            }
            let osc = &mut self.osc[c];
            osc.set_frequency(&freq);
            osc.set_scan_position(&wave);
            osc.shape = shp;
            osc.tick(data);

            self.sub_osc[c].set_wave(sub_wave);
            let sub = self.sub_osc[c].process(&osc.output, &osc.a, &osc.eoc, &osc.step, &osc.dir);
            let mut phasor_out = [0.0f32; 4];
            let mut shaped_out = [0.0f32; 4];
            for k in 0..4 {
                phasor_out[k] = (osc.a[k] * -2.0 + 1.0) * -5.0;
                shaped_out[k] = osc.read_phase[k] * 2.0 - 1.0;
            }
            self.enhancer[c].phasor = osc.a;
            let mut pre = osc.output;

            let mut main;
            if swap {
                let mut lin = [0.0f32; 4];
                for k in 0..4 {
                    lin[k] = pre[k] + sub[k] * sub_level;
                }
                main = self.lpg[c].process(&lin, &trig);
                for v in pre.iter_mut() {
                    *v *= 5.0;
                }
                main = self.enhancer[c].process(&main, &enh);
            } else {
                main = self.enhancer[c].process(&pre, &enh);
                for v in pre.iter_mut() {
                    *v *= 5.0;
                }
                let mut lin = [0.0f32; 4];
                for k in 0..4 {
                    lin[k] = main[k] + sub[k] * sub_level;
                }
                main = self.lpg[c].process(&lin, &trig);
            }
            for v in main.iter_mut() {
                *v *= main_level;
                *v = minps(maxps(*v, -10.0), 10.0);
            }

            let raw = self.raw_dc[c].hp(&pre);
            let mut eo = self.enhancer[c].output;
            for v in eo.iter_mut() {
                *v *= 5.0;
            }
            let eo = self.enhancer_dc[c].hp(&eo);
            let mo = self.main_dc[c].hp(&main);
            let osc = &self.osc[c];
            for k in 0..4 {
                let ch = g + k;
                io.outputs[o::PHASOR].voltages[ch] = phasor_out[k];
                io.outputs[o::EOC].voltages[ch] = osc.eoc[k] * 5.0;
                io.outputs[o::SHAPED_PHASOR].voltages[ch] = shaped_out[k] * 5.0;
                io.outputs[o::RAW].voltages[ch] = raw[k];
                io.outputs[o::ENHANCER].voltages[ch] = eo[k];
                io.outputs[o::SUB].voltages[ch] = sub[k] * 5.0;
                io.outputs[o::MAIN].voltages[ch] = mo[k];
                io.outputs[o::ENVELOPE].voltages[ch] = self.lpg[c].env[k] * 10.0;
            }
        }

        for k in 0..8 {
            io.outputs[k].set_channels(self.num_active_channels);
        }
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let int = |k: &str| j.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
        self.panel_style = int("panelStyle").min(1);
        self.display_style = int("displayStyle").min(4);
        self.lpg_mode = int("lpgMode").min(3) as i32;
        self.sync_choice = int("syncChoice").min(NUM_SYNC_MODES - 1);
        self.minus_12db = int("reduceOutputLevel") != 0;
        if let Some(v) = j.get("spreadActive").and_then(|v| v.as_i64()) {
            self.spread_active = v != 0;
        }
        if let Some(v) = j.get("numVoices").and_then(|v| v.as_i64()) {
            self.num_voices = v.clamp(0, 16) as i32;
        }

        self.clear_user_banks();
        let empty = Vec::new();
        let waves_j = j.get("userWaves").and_then(|v| v.as_array()).unwrap_or(&empty);
        for wj in waves_j.iter().take(MAX_NUM_WAVES) {
            let dest = wj.get("bank").and_then(|v| v.as_i64()).unwrap_or(0);
            if !(0..MAX_BANKS as i64).contains(&dest) {
                continue;
            }
            let u = &mut self.user[dest as usize];
            let table = wj.get("waveTableData").and_then(|v| v.as_array());
            let num_waves = table.map(|t| t.len()).unwrap_or(0).min(MAX_NUM_WAVES);
            if let Some(n) = wj.get("shortname").and_then(|v| v.as_str()) {
                u.name = String::from(n);
            }
            if num_waves > 0 {
                u.size = num_waves as i32;
                u.filled = true;
            } else {
                u.size = 1;
            }
            let first_len = table.and_then(|t| t.first()).and_then(|w| w.as_array()).map(|w| w.len()).unwrap_or(0);
            // Upstream does not bound this; keep the bank inside its 64 x 256 buffer.
            let cap = MAX_NUM_WAVES * WAVELENGTH_CAP;
            let wl = if num_waves > 0 { first_len.min(cap / num_waves) } else { first_len.min(cap) };
            u.wavelength = wl as i32;
            if num_waves > 0 {
                let mut data = vec![0.0f32; cap];
                for (w, wave) in table.unwrap().iter().take(num_waves).enumerate() {
                    let off = w * wl;
                    for i in 0..wl {
                        let v = wave.get(i);
                        let x = match v {
                            Some(serde_json::Value::String(s)) => atof(s),
                            Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
                            _ => 0.0,
                        };
                        data[off + i] = x as f32;
                    }
                }
                u.data = Some(data);
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let mut user = Vec::new();
        for (b, u) in self.user.iter().enumerate() {
            if !u.filled {
                continue;
            }
            let mut table = Vec::new();
            let wl = u.wavelength.max(0) as usize;
            for w in 0..u.size.max(0) as usize {
                let wave: Vec<serde_json::Value> = (0..wl)
                    .map(|i| {
                        let v = u.data.as_ref().and_then(|d| d.get(w * wl + i)).copied().unwrap_or(0.0);
                        serde_json::Value::String(c_exp_format(v as f64))
                    })
                    .collect();
                table.push(serde_json::Value::Array(wave));
            }
            user.push(serde_json::json!({ "bank": b, "shortname": u.name, "waveTableData": table }));
        }
        Some(serde_json::json!({
            "version": 204,
            "panelStyle": self.panel_style,
            "displayStyle": self.display_style,
            "lpgMode": self.lpg_mode,
            "syncChoice": self.sync_choice,
            "reduceOutputLevel": self.minus_12db as i32,
            "spreadActive": self.spread_active as i32,
            "numVoices": self.num_voices,
            "userWaves": user,
        }))
    }
}

/// C `atof` for the decimal / exponent strings Terrorform writes.
#[cfg(feature = "std")]
fn atof(s: &str) -> f64 {
    let t = s.trim_start();
    let mut end = 0;
    let b = t.as_bytes();
    let mut best = 0.0;
    while end < b.len() {
        end += 1;
        if let Ok(v) = t[..end].parse::<f64>() {
            best = v;
        }
    }
    best
}

/// C `printf("%e")`: six fraction digits, signed exponent of at least two digits.
#[cfg(feature = "std")]
fn c_exp_format(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { String::from("nan") } else if v > 0.0 { String::from("inf") } else { String::from("-inf") };
    }
    let s = alloc::format!("{:.6e}", v);
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = exp.parse().unwrap_or(0);
    alloc::format!("{}e{}{:02}", mant, if e < 0 { '-' } else { '+' }, e.abs())
}
