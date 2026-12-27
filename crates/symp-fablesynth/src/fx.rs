// SPDX-License-Identifier: GPL-3.0-only
//! FableSynth WT-1 FX chain:
//! 4-band Parametric EQ -> OTT -> Leveling Compressor -> 8x Oversampled ADAA Drive ->
//! Stereo Chorus -> Tape Echo -> Room/Plate Reverb -> Master Gain -> DC Block -> Lookahead Limiter.
//! Rust port of `Fx.h`, `Fx.cpp`, `PlateReverb.h`, `ActivityGate.h`.

use std::f64::consts::PI;

use crate::filter::flush_denormal;
use crate::lab_fx::{LabFx, LabSettings};
use crate::params::*;

const DB_TO_LN: f64 = 0.1151292546497022842;
const LIM_THR: f64 = 0.398;
const LIM_RATIO: f64 = 14.0;
const PLATE_GAIN: f32 = 0.62;

const HB1_TAPS: usize = 79;
const HB2_TAPS: usize = 33;
const HB3_TAPS: usize = 17;
const HB_BETA: f64 = 8.5;
const DRIVE_LATENCY: usize = (HB1_TAPS - 1) / 2 + (HB2_TAPS - 1) / 4 + (HB3_TAPS - 1) / 8; // 49

#[inline]
fn flush_denormal_f32(x: f32) -> f32 {
    if x.abs() < 1.0e-24 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Smooth {
    pub cur: f32,
    pub target: f32,
    pub coef: f32,
}

impl Smooth {
    pub fn set_time(&mut self, tau: f64, sr: f64) {
        self.coef = (1.0 - (-1.0 / (tau * sr)).exp()) as f32;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.cur += (self.target - self.cur) * self.coef;
        self.cur
    }

    pub fn snap(&mut self, v: f32) {
        self.cur = v;
        self.target = v;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChunkRamp {
    pub cur: f32,
    pub target: f32,
    pub step: f32,
    pub left: usize,
    pub steps: usize,
}

impl Default for ChunkRamp {
    fn default() -> Self {
        Self {
            cur: 0.0,
            target: 0.0,
            step: 0.0,
            left: 0,
            steps: 8,
        }
    }
}

impl ChunkRamp {
    pub fn set_steps(&mut self, s: usize) {
        self.steps = s.max(1);
    }

    pub fn set_target(&mut self, t: f32) {
        if t == self.target {
            return;
        }
        self.target = t;
        self.step = (t - self.cur) / (self.steps as f32);
        self.left = self.steps;
    }

    #[inline]
    pub fn next(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        self.cur = if self.left == 0 {
            self.target
        } else {
            self.cur + self.step
        };
        true
    }

    pub fn snap_to_target(&mut self) {
        self.cur = self.target;
        self.left = 0;
        self.step = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn lowpass(&mut self, freq: f64, q: f64, sr: f64) {
        let w0 = 2.0 * PI * freq.clamp(5.0, sr * 0.49) / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cw) * 0.5 / a0;
        self.b1 = (1.0 - cw) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cw) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn highpass(&mut self, freq: f64, q: f64, sr: f64) {
        let w0 = 2.0 * PI * freq.clamp(5.0, sr * 0.49) / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cw) * 0.5 / a0;
        self.b1 = -(1.0 + cw) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cw) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn low_shelf(&mut self, freq: f64, gain_db: f64, sr: f64, q: f64) {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(5.0, sr * 0.49) / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let tsa = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cw + tsa;
        self.b0 = a * ((a + 1.0) - (a - 1.0) * cw + tsa) / a0;
        self.b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cw) / a0;
        self.b2 = a * ((a + 1.0) - (a - 1.0) * cw - tsa) / a0;
        self.a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cw) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cw - tsa) / a0;
    }

    pub fn high_shelf(&mut self, freq: f64, gain_db: f64, sr: f64, q: f64) {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(5.0, sr * 0.49) / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let tsa = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cw + tsa;
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cw + tsa) / a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cw) / a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cw - tsa) / a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cw) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cw - tsa) / a0;
    }

    pub fn peaking(&mut self, freq: f64, q: f64, gain_db: f64, sr: f64) {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(5.0, sr * 0.49) / sr;
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cw) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cw) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AutoGain {
    pub gain: f64,
    energy_coef: f64,
    gain_coef: f64,
    input: f64,
    wet: f64,
    target: f64,
    tick: usize,
}

impl Default for AutoGain {
    fn default() -> Self {
        Self {
            gain: 1.0,
            energy_coef: 0.0,
            gain_coef: 0.0,
            input: 0.0,
            wet: 0.0,
            target: 1.0,
            tick: 0,
        }
    }
}

impl AutoGain {
    pub fn prepare(&mut self, sr: f64) {
        self.energy_coef = 1.0 - (-1.0 / (0.3 * sr)).exp();
        self.gain_coef = 1.0 - (-1.0 / (0.15 * sr)).exp();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.input = 0.0;
        self.wet = 0.0;
        self.gain = 1.0;
        self.target = 1.0;
        self.tick = 0;
    }

    #[inline]
    pub fn next(&mut self, in_l: f64, in_r: f64, wet_l: f64, wet_r: f64) -> f64 {
        let input = 0.5 * (in_l * in_l + in_r * in_r);
        let wet = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.input = flush_denormal(self.input + (input - self.input) * self.energy_coef);
        self.wet = flush_denormal(self.wet + (wet - self.wet) * self.energy_coef);
        if self.tick == 0 && input > 1.0e-12 && self.input > 1.0e-12 && self.wet > 1.0e-16 {
            self.target = (self.input / self.wet)
                .sqrt()
                .clamp(0.003981071706, 15.848931925);
        }
        self.tick = (self.tick + 1) & 15;
        self.gain += (self.target - self.gain) * self.gain_coef;
        self.gain
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PeakGuard {
    pub gain: f64,
    release: f64,
    ceiling: f64,
}

impl PeakGuard {
    pub const CEILING: f64 = 0.8912509381337456;
    pub const INTERNAL_CEILING: f64 = 16.0;

    pub fn new(ceiling: f64) -> Self {
        Self {
            gain: 1.0,
            release: 0.0,
            ceiling,
        }
    }

    pub fn prepare(&mut self, sr: f64, ceiling: f64) {
        self.release = 1.0 - (-1.0 / (0.08 * sr)).exp();
        self.ceiling = if ceiling.is_finite() && ceiling > 0.0 {
            ceiling
        } else {
            Self::INTERNAL_CEILING
        };
        self.reset();
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
    }

    #[inline]
    pub fn gain_for(&mut self, l: f64, r: f64) -> f64 {
        if !l.is_finite() || !r.is_finite() {
            return 0.0;
        }
        let peak = l.abs().max(r.abs());
        let req = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        self.gain = req.min(self.gain + (1.0 - self.gain) * self.release);
        if req == 1.0 && 1.0 - self.gain < 1.0e-8 {
            self.gain = 1.0;
        }
        self.gain
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (sl, sr) in l.iter_mut().zip(r.iter_mut()) {
            let lv = *sl as f64;
            let rv = *sr as f64;
            if !lv.is_finite() || !rv.is_finite() {
                *sl = 0.0;
                *sr = 0.0;
                continue;
            }
            let g = self.gain_for(lv, rv);
            if g != 1.0 {
                *sl = (lv * g) as f32;
                *sr = (rv * g) as f32;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AdaaTanh {
    z_prev: f64,
    f_prev: f64,
}

impl AdaaTanh {
    pub fn reset(&mut self) {
        self.z_prev = 0.0;
        self.f_prev = 0.0;
    }

    #[inline]
    pub fn lcosh(z: f64) -> f64 {
        let a = z.abs();
        a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
    }

    #[inline]
    pub fn process(&mut self, mut z: f64) -> f64 {
        if !z.is_finite() {
            z = 0.0;
        }
        z = z.clamp(-100.0, 100.0);
        let f = Self::lcosh(z);
        let dz = z - self.z_prev;
        let y = if dz.abs() > 1.0e-5 {
            (f - self.f_prev) / dz
        } else {
            (0.5 * (z + self.z_prev)).tanh()
        };
        self.z_prev = z;
        self.f_prev = f;
        y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DriveColor {
    fade: f64,
    smooth: f64,
    pole: f64,
    low: f64,
    tape: f64,
    hard: f64,
    tone: f64,
    tape_target: f64,
    hard_target: f64,
    tone_target: f64,
    z_prev: f64,
    f_soft_prev: f64,
    has_soft_prev: bool,
}

impl Default for DriveColor {
    fn default() -> Self {
        Self {
            fade: 0.0,
            smooth: 0.0,
            pole: 0.0,
            low: 0.0,
            tape: 0.0,
            hard: 0.0,
            tone: 0.0,
            tape_target: 0.0,
            hard_target: 0.0,
            tone_target: 0.0,
            z_prev: 0.0,
            f_soft_prev: 0.0,
            has_soft_prev: true,
        }
    }
}

impl DriveColor {
    pub fn prepare(&mut self, sr: f64) {
        self.fade = 1.0 - (-1.0 / (0.005 * sr * 8.0)).exp();
        self.smooth = 1.0 - (-1.0 / (0.02 * sr)).exp();
        self.pole = 1.0 - (-2.0 * PI * 1000.0 / sr).exp();
        self.reset();
    }

    pub fn set_params(&mut self, kind: f32, tone: f32) {
        let r = kind.round() as i32;
        self.tape_target = if r == 1 { 1.0 } else { 0.0 };
        self.hard_target = if r == 2 { 1.0 } else { 0.0 };
        self.tone_target = (tone as f64).clamp(-1.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.low = 0.0;
        self.tape = self.tape_target;
        self.hard = self.hard_target;
        self.tone = self.tone_target;
        self.z_prev = 0.0;
        self.f_soft_prev = 0.0;
        self.has_soft_prev = true;
    }

    #[inline]
    fn eval_tape(z: f64) -> f64 {
        if z.abs() < 1.0 {
            1.5 * z - 0.5 * z * z * z
        } else if z > 0.0 {
            1.0
        } else if z < 0.0 {
            -1.0
        } else {
            0.0
        }
    }

    #[inline]
    fn f_tape(z: f64) -> f64 {
        let a = z.abs();
        if a < 1.0 {
            let z2 = z * z;
            0.75 * z2 - 0.125 * z2 * z2
        } else {
            a - 0.375
        }
    }

    #[inline]
    fn f_hard(z: f64) -> f64 {
        let a = z.abs();
        if a < 1.0 {
            0.5 * z * z
        } else {
            a - 0.5
        }
    }

    #[inline]
    pub fn shape_adaa(&mut self, x: f64, k: f64, norm: f64) -> f64 {
        self.tape += (self.tape_target - self.tape) * self.fade;
        if (self.tape_target - self.tape).abs() < 1.0e-9 {
            self.tape = self.tape_target;
        }
        self.hard += (self.hard_target - self.hard) * self.fade;
        if (self.hard_target - self.hard).abs() < 1.0e-9 {
            self.hard = self.hard_target;
        }
        let mut z = x * k;
        if !z.is_finite() {
            z = 0.0;
        }
        z = z.clamp(-1000.0, 1000.0);
        let dz = z - self.z_prev;
        let use_mid = dz.abs() <= 1.0e-5;
        let zm = 0.5 * (z + self.z_prev);
        let soft_w = (1.0 - self.tape - self.hard).max(0.0);
        let mut y = 0.0;
        if soft_w > 0.0 {
            if !self.has_soft_prev {
                self.f_soft_prev = AdaaTanh::lcosh(self.z_prev);
                self.has_soft_prev = true;
            }
            let f_soft = AdaaTanh::lcosh(z);
            let s = if use_mid {
                zm.tanh()
            } else {
                (f_soft - self.f_soft_prev) / dz
            };
            self.f_soft_prev = f_soft;
            y += soft_w * s;
        } else {
            self.has_soft_prev = false;
        }
        if self.tape > 0.0 {
            let t = if use_mid {
                Self::eval_tape(zm)
            } else {
                (Self::f_tape(z) - Self::f_tape(self.z_prev)) / dz
            };
            y += self.tape * t;
        }
        if self.hard > 0.0 {
            let h = if use_mid {
                zm.clamp(-1.0, 1.0)
            } else {
                (Self::f_hard(z) - Self::f_hard(self.z_prev)) / dz
            };
            y += self.hard * h;
        }
        self.z_prev = z;
        y * norm
    }

    #[inline]
    pub fn process_tone(&mut self, x: f64) -> f64 {
        self.tone += (self.tone_target - self.tone) * self.smooth;
        self.low = flush_denormal(self.low + self.pole * (x - self.low));
        x + self.tone * (if self.tone < 0.0 { 0.5 } else { 1.0 }) * (x - self.low)
    }
}

#[derive(Clone, Debug)]
pub struct WebCompressor {
    pub wet_target: bool,
    pub env: f64,
    pub gain: f64,
    pub auto_gain: AutoGain,
    sr: f64,
    smooth: f64,
    attack: f64,
    release: f64,
    wet: f64,
    threshold: f64,
    threshold_target: f64,
    ratio: f64,
    ratio_target: f64,
    gr_db: f64,
}

impl Default for WebCompressor {
    fn default() -> Self {
        Self {
            wet_target: false,
            env: 0.0,
            gain: 1.0,
            auto_gain: AutoGain::default(),
            sr: 48000.0,
            smooth: 0.0,
            attack: 0.0,
            release: 0.0,
            wet: 0.0,
            threshold: -16.0,
            threshold_target: -16.0,
            ratio: 4.0,
            ratio_target: 4.0,
            gr_db: 0.0,
        }
    }
}

impl WebCompressor {
    pub fn prepare(&mut self, sr: f64) {
        self.sr = sr;
        self.smooth = 1.0 - (-1.0 / (0.02 * sr)).exp();
        self.attack = 1.0 - (-1.0 / (0.003 * sr)).exp();
        self.release = 1.0 - (-1.0 / (0.25 * sr)).exp();
        self.auto_gain.prepare(sr);
        self.wet_target = false;
        self.threshold = -16.0;
        self.threshold_target = -16.0;
        self.ratio = 4.0;
        self.ratio_target = 4.0;
        self.reset();
    }

    pub fn set_params(&mut self, on: bool, threshold_db: f32, attack: f32, release: f32, ratio: f32) {
        self.attack = 1.0 - (-1.0 / ((attack as f64).clamp(0.0001, 0.1) * self.sr)).exp();
        self.release = 1.0 - (-1.0 / ((release as f64).clamp(0.01, 2.0) * self.sr)).exp();
        self.ratio_target = (ratio as f64).clamp(1.0, 20.0);
        self.wet_target = on;
        self.threshold_target = (threshold_db as f64).clamp(-40.0, 0.0);
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.gain = 1.0;
        self.gr_db = 0.0;
        self.wet = 0.0;
        self.auto_gain.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let peak = in_l.abs().max(in_r.abs());
        if !self.wet_target && self.wet < 1.0e-6 {
            if self.wet != 0.0 {
                self.wet = 0.0;
                self.reset();
            }
            return (in_l, in_r);
        }
        let k = if peak > self.env { self.attack } else { self.release };
        self.env = flush_denormal(self.env + (peak - self.env) * k);
        self.threshold += (self.threshold_target - self.threshold) * self.smooth;
        self.ratio += (self.ratio_target - self.ratio) * self.smooth;
        let env_db = 20.0 * self.env.max(1.0e-9).log10();
        let over = env_db - self.threshold;
        self.gr_db = if over <= 0.0 {
            0.0
        } else {
            let slope = 1.0 / self.ratio - 1.0;
            if over < 9.0 {
                slope * over * over / 18.0
            } else {
                slope * (over - 4.5)
            }
        };
        self.gain = if self.gr_db == 0.0 {
            1.0
        } else {
            (self.gr_db * DB_TO_LN).exp()
        };
        let g = self.gain * self.auto_gain.next(in_l, in_r, self.gain * in_l, self.gain * in_r);
        self.wet += ((if self.wet_target { 1.0 } else { 0.0 }) - self.wet) * self.smooth;
        (
            in_l + self.wet * (g * in_l - in_l),
            in_r + self.wet * (g * in_r - in_r),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OttCompressor {
    pub depth_target: f64,
    pub depth: f64,
    pub env: [f64; 3],
    pub gain: [f64; 3],
    pub auto_gain: AutoGain,
    sr: f64,
    low_coef: f64,
    high_coef: f64,
    smooth: f64,
    split: [f64; 4],
    gr_db: [f64; 3],
    bands_l: [f64; 3],
    bands_r: [f64; 3],
    attack: [f64; 3],
    release: [f64; 3],
    up: f64,
    down: f64,
    time: f64,
}

impl Default for OttCompressor {
    fn default() -> Self {
        Self {
            depth_target: 0.0,
            depth: 0.0,
            env: [0.0; 3],
            gain: [1.0; 3],
            auto_gain: AutoGain::default(),
            sr: 48000.0,
            low_coef: 0.0,
            high_coef: 0.0,
            smooth: 0.0,
            split: [0.0; 4],
            gr_db: [0.0; 3],
            bands_l: [0.0; 3],
            bands_r: [0.0; 3],
            attack: [0.0; 3],
            release: [0.0; 3],
            up: 1.0,
            down: 1.0,
            time: 0.0,
        }
    }
}

impl OttCompressor {
    #[inline]
    fn soft_ramp(u: f64, w: f64) -> f64 {
        let half = 0.5 * w;
        if u <= -half {
            0.0
        } else if u < half {
            let t = u + half;
            (t * t) / (2.0 * w)
        } else {
            u
        }
    }

    pub fn prepare(&mut self, sr: f64) {
        self.sr = sr;
        self.low_coef = 1.0 - (-2.0 * PI * 120.0 / sr).exp();
        self.high_coef = 1.0 - (-2.0 * PI * 2500.0 / sr).exp();
        self.smooth = 1.0 - (-1.0 / (0.015 * sr)).exp();
        self.auto_gain.prepare(sr);
        self.time = 0.0;
        self.set_params(false, 0.35, 1.0, 1.0, 1.0);
        self.reset();
    }

    pub fn set_params(&mut self, on: bool, d: f32, time: f32, up: f32, down: f32) {
        self.depth_target = if on { (d as f64).clamp(0.0, 1.0) } else { 0.0 };
        self.up = (up as f64).clamp(0.0, 2.0);
        self.down = (down as f64).clamp(0.0, 2.0);
        let t = (time as f64).clamp(0.01, 10.0);
        if t != self.time {
            self.time = t;
            const A: [f64; 3] = [0.008, 0.003, 0.001];
            const R: [f64; 3] = [0.18, 0.12, 0.08];
            for b in 0..3 {
                self.attack[b] = 1.0 - (-1.0 / ((A[b] * t).max(1.0e-4) * self.sr)).exp();
                self.release[b] = 1.0 - (-1.0 / ((R[b] * t).max(1.0e-4) * self.sr)).exp();
            }
        }
    }

    pub fn reset(&mut self) {
        self.split.fill(0.0);
        self.env.fill(0.0);
        self.gain.fill(1.0);
        self.gr_db.fill(0.0);
        self.bands_l.fill(0.0);
        self.bands_r.fill(0.0);
        self.depth = 0.0;
        self.auto_gain.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if self.depth_target == 0.0 && self.depth < 1.0e-6 {
            if self.depth != 0.0 {
                self.depth = 0.0;
                self.reset();
            }
            return (in_l, in_r);
        }
        let s = &mut self.split;
        s[0] = flush_denormal(s[0] + self.low_coef * (in_l - s[0]));
        s[1] = flush_denormal(s[1] + self.low_coef * (in_r - s[1]));
        s[2] = flush_denormal(s[2] + self.high_coef * (in_l - s[0] - s[2]));
        s[3] = flush_denormal(s[3] + self.high_coef * (in_r - s[1] - s[3]));
        self.bands_l[0] = s[0];
        self.bands_l[1] = s[2];
        self.bands_l[2] = in_l - s[0] - s[2];
        self.bands_r[0] = s[1];
        self.bands_r[1] = s[3];
        self.bands_r[2] = in_r - s[1] - s[3];
        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        for b in 0..3 {
            let peak = self.bands_l[b].abs().max(self.bands_r[b].abs());
            let k = if peak > self.env[b] {
                self.attack[b]
            } else {
                self.release[b]
            };
            self.env[b] = flush_denormal(self.env[b] + (peak - self.env[b]) * k);
            let db = 20.0 * self.env[b].max(1.0e-9).log10();
            let floor = ((db + 90.0) / 18.0).clamp(0.0, 1.0);
            let boost = (Self::soft_ramp(-36.0 - db, 6.0) * 0.75).min(24.0) * self.up * floor;
            let cut = Self::soft_ramp(db + 18.0, 6.0) * 0.9 * self.down;
            let target_gr_db = boost - cut;
            let gk = if target_gr_db < self.gr_db[b] {
                self.attack[b]
            } else {
                self.release[b]
            };
            self.gr_db[b] = flush_denormal(self.gr_db[b] + (target_gr_db - self.gr_db[b]) * gk);
            self.gain[b] = if self.gr_db[b] == 0.0 {
                1.0
            } else {
                (self.gr_db[b] * DB_TO_LN).exp()
            };
            wet_l += self.bands_l[b] * self.gain[b];
            wet_r += self.bands_r[b] * self.gain[b];
        }
        self.depth += (self.depth_target - self.depth) * self.smooth;
        let comp = self.auto_gain.next(in_l, in_r, wet_l, wet_r);
        (
            in_l + self.depth * (wet_l * comp - in_l),
            in_r + self.depth * (wet_r * comp - in_r),
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct DelayLine {
    buf: Vec<f32>,
    w: usize,
    mask: usize,
    max_delay: f64,
}

impl DelayLine {
    pub fn prepare(&mut self, max_samples: usize) {
        let req = max_samples.max(4) + 4;
        let mut sz = 4usize;
        while sz < req && sz < (1 << 28) {
            sz <<= 1;
        }
        self.buf.resize(sz, 0.0);
        self.mask = sz - 1;
        self.max_delay = (sz - 4) as f64;
        self.w = 0;
    }

    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.w = 0;
    }

    #[inline]
    pub fn write(&mut self, x: f32) {
        if self.buf.is_empty() {
            return;
        }
        self.buf[self.w] = x;
        self.w = (self.w + 1) & self.mask;
    }

    #[inline]
    pub fn read(&self, mut delay_samples: f64) -> f32 {
        if self.buf.is_empty() {
            return 0.0;
        }
        if !delay_samples.is_finite() {
            delay_samples = 0.0;
        }
        let d = delay_samples.clamp(0.0, self.max_delay);
        let d_int = d as usize;
        let frac = (d - (d_int as f64)) as f32;
        let i_new = self.w.wrapping_sub(d_int) & self.mask;
        let i_old = self.w.wrapping_sub(d_int + 1) & self.mask;
        let y_new = self.buf[i_new];
        y_new + frac * (self.buf[i_old] - y_new)
    }

    #[inline]
    pub fn read_hermite(&self, mut delay_samples: f64) -> f32 {
        if self.buf.is_empty() {
            return 0.0;
        }
        let min_d = if self.max_delay >= 2.0 { 2.0 } else { 0.0 };
        if !delay_samples.is_finite() {
            delay_samples = min_d;
        }
        let d = delay_samples.clamp(min_d, self.max_delay);
        let d_int = d as usize;
        let t = (d - (d_int as f64)) as f32;
        let y0 = self.buf[self.w.wrapping_sub(d_int).wrapping_add(1) & self.mask];
        let y1 = self.buf[self.w.wrapping_sub(d_int) & self.mask];
        let y2 = self.buf[self.w.wrapping_sub(d_int + 1) & self.mask];
        let y3 = self.buf[self.w.wrapping_sub(d_int + 2) & self.mask];
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    for k in 1..64 {
        term *= x * x / (4.0 * ((k * k) as f64));
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
    }
    sum
}

#[derive(Clone, Debug, Default)]
pub struct HalfBandFir {
    pe: Vec<f64>,
    po: Vec<f64>,
    pe_a: usize,
    pe_b: isize,
    po_a: usize,
    po_b: isize,
    hx: Vec<f64>,
    he: Vec<f64>,
    ho: Vec<f64>,
    np: usize,
    px: usize,
    pd: usize,
}

impl HalfBandFir {
    pub fn design(&mut self, taps: usize, beta: f64) {
        let mut h = vec![0.0_f64; taps];
        let m_len = (taps - 1) as f64;
        let ib = bessel_i0(beta);
        for (i, dst) in h.iter_mut().enumerate() {
            let m = (i as f64) - m_len * 0.5;
            let sinc = if m == 0.0 {
                0.5
            } else {
                (PI * 0.5 * m).sin() / (PI * m)
            };
            let t = 2.0 * m / m_len;
            *dst = sinc * bessel_i0(beta * (1.0 - t * t).max(0.0).sqrt()) / ib;
        }
        if taps % 2 == 1 {
            let c = (taps - 1) / 2;
            for i in 0..taps {
                if i != c && ((i as isize - c as isize) % 2) == 0 {
                    h[i] = 0.0;
                }
            }
        }
        self.pe.resize((taps + 1) / 2, 0.0);
        self.po.resize(taps / 2, 0.0);
        for j in 0..self.pe.len() {
            self.pe[j] = h[2 * j];
        }
        for j in 0..self.po.len() {
            self.po[j] = h[2 * j + 1];
        }
        let range = |v: &[f64]| -> (usize, isize) {
            let mut a = 0usize;
            let mut b = -1isize;
            for (j, &val) in v.iter().enumerate() {
                if val != 0.0 {
                    if b < 0 {
                        a = j;
                    }
                    b = j as isize;
                }
            }
            (a, b)
        };
        (self.pe_a, self.pe_b) = range(&self.pe);
        (self.po_a, self.po_b) = range(&self.po);
        self.np = self.pe.len().max(self.po.len() + 1);
        self.hx.resize(2 * self.np, 0.0);
        self.he.resize(2 * self.np, 0.0);
        self.ho.resize(2 * self.np, 0.0);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.hx.fill(0.0);
        self.he.fill(0.0);
        self.ho.fill(0.0);
        self.px = 0;
        self.pd = 0;
    }

    #[inline]
    pub fn interpolate(&mut self, x: f64) -> (f64, f64) {
        self.px = if self.px == 0 { self.np - 1 } else { self.px - 1 };
        self.hx[self.px] = x;
        self.hx[self.px + self.np] = x;
        let b = &self.hx[self.px..];
        let mut a0 = 0.0;
        let mut a1 = 0.0;
        if self.pe_b >= 0 {
            for j in self.pe_a..=(self.pe_b as usize) {
                a0 += self.pe[j] * b[j];
            }
        }
        if self.po_b >= 0 {
            for j in self.po_a..=(self.po_b as usize) {
                a1 += self.po[j] * b[j];
            }
        }
        (2.0 * a0, 2.0 * a1)
    }

    #[inline]
    pub fn decimate(&mut self, x0: f64, x1: f64) -> f64 {
        self.pd = if self.pd == 0 { self.np - 1 } else { self.pd - 1 };
        self.he[self.pd] = x0;
        self.he[self.pd + self.np] = x0;
        self.ho[self.pd] = x1;
        self.ho[self.pd + self.np] = x1;
        let be = &self.he[self.pd..];
        let bo = &self.ho[self.pd..];
        let mut acc = 0.0;
        if self.pe_b >= 0 {
            for j in self.pe_a..=(self.pe_b as usize) {
                acc += self.pe[j] * be[j];
            }
        }
        if self.po_b >= 0 {
            for j in self.po_a..=(self.po_b as usize) {
                acc += self.po[j] * bo[j + 1];
            }
        }
        acc
    }
}

#[derive(Clone, Debug, Default)]
pub struct LookaheadLimiter {
    dl_l: Vec<f32>,
    dl_r: Vec<f32>,
    qv: Vec<f64>,
    avg_buf: Vec<f64>,
    qi: Vec<i64>,
    la: usize,
    w: usize,
    qcap: usize,
    qh: usize,
    qt: usize,
    hold_samples: usize,
    hold_left: usize,
    t: i64,
    tp_l: [f64; 3],
    tp_r: [f64; 3],
    env_db: f64,
    rel_db: f64,
    avg_sum: f64,
    inv_la: f64,
    rel: f64,
    makeup: f64,
}

impl LookaheadLimiter {
    pub const CEILING: f64 = 0.8912509381337456;

    pub fn prepare(&mut self, sr: f64, makeup: f64) {
        self.la = ((0.0015 * sr).round() as usize).max(8);
        self.qcap = self.la + 2;
        self.dl_l.resize(self.la, 0.0);
        self.dl_r.resize(self.la, 0.0);
        self.avg_buf.resize(self.la, 0.0);
        self.qv.resize(self.qcap, 0.0);
        self.qi.resize(self.qcap, 0);
        self.inv_la = 1.0 / (self.la as f64);
        self.rel = 1.0 - (-1.0 / (0.2 * sr)).exp();
        self.hold_samples = ((0.012 * sr).round() as usize).max(1);
        self.makeup = makeup;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.dl_l.fill(0.0);
        self.dl_r.fill(0.0);
        self.avg_buf.fill(0.0);
        self.qv.fill(0.0);
        self.qi.fill(0);
        self.qh = 0;
        self.qt = 0;
        self.w = 0;
        self.t = 0;
        self.env_db = 0.0;
        self.rel_db = 0.0;
        self.avg_sum = 0.0;
        self.hold_left = 0;
        self.tp_l = [0.0; 3];
        self.tp_r = [0.0; 3];
    }

    #[inline]
    fn next_q(&self, i: usize) -> usize {
        if i + 1 < self.qcap { i + 1 } else { 0 }
    }

    #[inline]
    fn prev_q(&self, i: usize) -> usize {
        if i > 0 { i - 1 } else { self.qcap - 1 }
    }

    #[inline]
    pub fn process(&mut self, l: &mut f32, r: &mut f32) {
        let mut xl = (*l as f64) * self.makeup;
        let mut xr = (*r as f64) * self.makeup;
        if !xl.is_finite() {
            xl = 0.0;
        }
        if !xr.is_finite() {
            xr = 0.0;
        }
        let isp4 = |x0: f64, x1: f64, x2: f64, x3: f64| -> f64 {
            let m50 = -0.0625 * (x0 + x3) + 0.5625 * (x1 + x2);
            let m25 = -0.0703125 * x0 + 0.8671875 * x1 + 0.2265625 * x2 - 0.0234375 * x3;
            let m75 = -0.0234375 * x0 + 0.2265625 * x1 + 0.8671875 * x2 - 0.0703125 * x3;
            x3.abs().max(m25.abs()).max(m50.abs()).max(m75.abs())
        };
        let pk_l = isp4(self.tp_l[0], self.tp_l[1], self.tp_l[2], xl);
        let pk_r = isp4(self.tp_r[0], self.tp_r[1], self.tp_r[2], xr);
        self.tp_l = [self.tp_l[1], self.tp_l[2], xl];
        self.tp_r = [self.tp_r[1], self.tp_r[2], xr];
        let pk = pk_l.max(pk_r);
        let g_db = if pk > Self::CEILING {
            20.0 * (Self::CEILING / pk).log10()
        } else {
            0.0
        };
        while self.qh != self.qt && self.qv[self.prev_q(self.qt)] >= g_db {
            self.qt = self.prev_q(self.qt);
        }
        self.qv[self.qt] = g_db;
        self.qi[self.qt] = self.t;
        self.qt = self.next_q(self.qt);
        if self.qi[self.qh] < self.t - (self.la as i64) {
            self.qh = self.next_q(self.qh);
        }
        let wmin_db = self.qv[self.qh];
        if wmin_db < self.rel_db {
            self.rel_db = wmin_db;
            self.hold_left = self.hold_samples;
        } else if wmin_db < 0.0 && wmin_db <= self.rel_db + 0.6 {
            self.hold_left = self.hold_samples;
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
        } else {
            self.rel_db = flush_denormal(self.rel_db + (wmin_db - self.rel_db) * self.rel);
        }
        if wmin_db == 0.0 && self.rel_db > -1.0e-7 {
            self.rel_db = 0.0;
        }
        self.avg_sum += self.rel_db - self.avg_buf[self.w];
        self.avg_buf[self.w] = self.rel_db;
        self.env_db = flush_denormal(self.avg_sum * self.inv_la);
        if self.rel_db == 0.0 && self.env_db > -1.0e-7 {
            self.env_db = 0.0;
        }
        let dl = self.dl_l[self.w];
        let dr = self.dl_r[self.w];
        self.dl_l[self.w] = xl as f32;
        self.dl_r[self.w] = xr as f32;
        self.w += 1;
        if self.w >= self.la {
            self.w = 0;
            self.avg_sum = self.avg_buf.iter().sum();
        }
        self.t += 1;
        let mut gg = if self.env_db >= 0.0 {
            1.0
        } else {
            (self.env_db * DB_TO_LN).exp()
        };
        let pd = (dl as f64).abs().max((dr as f64).abs());
        if gg * pd > Self::CEILING {
            gg = Self::CEILING / pd;
        }
        *l = ((dl as f64) * gg) as f32;
        *r = ((dr as f64) * gg) as f32;
    }
}

#[derive(Clone, Debug, Default)]
struct FvComb {
    buf: Vec<f32>,
    idx: usize,
    filt: f32,
    damp1: f32,
    damp2: f32,
    feedback: f32,
}

impl FvComb {
    fn prepare(&mut self, n: usize) {
        self.buf.resize(n.max(1), 0.0);
        self.idx = 0;
        self.filt = 0.0;
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.filt = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.filt = flush_denormal_f32(out * self.damp2 + self.filt * self.damp1);
        self.buf[self.idx] = flush_denormal_f32(input + self.filt * self.feedback);
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

#[derive(Clone, Debug, Default)]
struct FvAllpass {
    buf: Vec<f32>,
    idx: usize,
    feedback: f32,
}

impl FvAllpass {
    fn prepare(&mut self, n: usize) {
        self.buf.resize(n.max(1), 0.0);
        self.idx = 0;
        self.feedback = 0.5;
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let bufout = self.buf[self.idx];
        let out = -input + bufout;
        self.buf[self.idx] = flush_denormal_f32(input + bufout * self.feedback);
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

mod plate {
    use super::flush_denormal_f32;

    pub const FS: f64 = 29761.0;
    pub const IN_AP: [usize; 6] = [142, 107, 379, 277, 613, 491];
    pub const IN_G: [f64; 6] = [0.75, 0.75, 0.625, 0.625, 0.6, 0.6];
    pub const EXCURSION: f64 = 16.0;
    pub const MOD_HZ: [f64; 2] = [0.5, 0.31];
    pub const DIFFUSION1: f64 = 0.7;
    pub const LINES: [usize; 6] = [4453, 3720, 1800, 4217, 3163, 2656];
    pub const TAPS_L: [(usize, usize, f64); 7] = [
        (3, 266, 1.0),
        (3, 2974, 1.0),
        (5, 1913, -1.0),
        (4, 1996, 1.0),
        (0, 1990, -1.0),
        (2, 187, -1.0),
        (1, 1066, -1.0),
    ];
    pub const TAPS_R: [(usize, usize, f64); 7] = [
        (0, 353, 1.0),
        (0, 3627, 1.0),
        (2, 1228, -1.0),
        (1, 2673, 1.0),
        (3, 2111, -1.0),
        (5, 335, -1.0),
        (4, 121, -1.0),
    ];
    pub const BRANCH_SEC: f64 = (672 + 4453 + 1800 + 3720 + 908 + 4217 + 2656 + 3163) as f64 / 2.0 / FS;

    #[inline]
    pub fn decay(size: f64) -> f64 {
        let rt60 = (-3.0 * 0.0312) / (0.7 + 0.28 * size.clamp(0.0, 1.0)).log10();
        10.0_f64.powf((-3.0 * BRANCH_SEC) / (2.0 * rt60))
    }

    #[inline]
    pub fn damp_hz(damp: f64) -> f64 {
        16000.0 * 2.0_f64.powf(-4.2 * damp.clamp(0.0, 1.0))
    }

    #[derive(Clone, Debug, Default)]
    pub struct Line {
        buf: Vec<f32>,
        pub len: usize,
        n: usize,
        w: usize,
    }

    impl Line {
        pub fn prepare(&mut self, length: usize) {
            self.len = length.max(2);
            self.n = self.len + 6;
            self.buf.resize(self.n, 0.0);
            self.w = 0;
        }

        pub fn reset(&mut self) {
            self.buf.fill(0.0);
            self.w = 0;
        }

        #[inline]
        pub fn tap(&self, d: usize) -> f32 {
            let mut i = self.w as isize - d as isize;
            if i < 0 {
                i += self.n as isize;
            } else if i >= self.n as isize {
                i -= self.n as isize;
            }
            self.buf[i as usize]
        }

        #[inline]
        pub fn tap_frac(&self, mut d: f64) -> f64 {
            if !d.is_finite() {
                d = 2.0;
            }
            d = d.clamp(2.0, self.len as f64);
            let fl = d.floor();
            let i = fl as usize;
            let t = d - fl;
            let y0 = self.tap(i - 1) as f64;
            let y1 = self.tap(i) as f64;
            let y2 = self.tap(i + 1) as f64;
            let y3 = self.tap(i + 2) as f64;
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * t + c2) * t + c1) * t + y1
        }

        #[inline]
        pub fn write(&mut self, x: f64) {
            self.buf[self.w] = flush_denormal_f32(x as f32);
            self.w += 1;
            if self.w >= self.n {
                self.w = 0;
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlateReverb {
    sr: f64,
    in_ap: [plate::Line; 6],
    lines: [plate::Line; 6],
    mod_ap: [plate::Line; 2],
    mod_len: [usize; 2],
    tap_l: [usize; 7],
    tap_r: [usize; 7],
    exc: f64,
    mod_cos: [f64; 2],
    mod_sin: [f64; 2],
    hp_k: f64,
    decay: f64,
    diffusion2: f64,
    damp: f64,
    hp: f64,
    lp_l: f64,
    lp_r: f64,
    osc0_re: f64,
    osc0_im: f64,
    osc1_re: f64,
    osc1_im: f64,
    renorm_tick: u32,
    pub out_l: f64,
    pub out_r: f64,
}

impl PlateReverb {
    pub fn prepare(&mut self, sr: f64) {
        self.sr = sr;
        let k = sr / plate::FS;
        let len = |n: usize| -> usize { ((n as f64) * k).round().max(2.0) as usize };
        for i in 0..6 {
            self.in_ap[i].prepare(len(plate::IN_AP[i]));
        }
        self.exc = plate::EXCURSION * k;
        self.mod_len[0] = len(672);
        self.mod_len[1] = len(908);
        for i in 0..2 {
            self.mod_ap[i].prepare(self.mod_len[i] + (self.exc.ceil() as usize) + 4);
        }
        for i in 0..6 {
            self.lines[i].prepare(len(plate::LINES[i]));
        }
        for i in 0..7 {
            let (l_line, l_pos, _) = plate::TAPS_L[i];
            self.tap_l[i] = self.lines[l_line].len.min(((l_pos as f64) * k).round().max(1.0) as usize);
            let (r_line, r_pos, _) = plate::TAPS_R[i];
            self.tap_r[i] = self.lines[r_line].len.min(((r_pos as f64) * k).round().max(1.0) as usize);
        }
        for i in 0..2 {
            let inc = 2.0 * PI * plate::MOD_HZ[i] / sr;
            self.mod_cos[i] = inc.cos();
            self.mod_sin[i] = inc.sin();
        }
        self.hp_k = 1.0 - (-2.0 * PI * 120.0 / sr).exp();
        self.set_params(0.5, 0.5);
        self.reset();
    }

    pub fn reset(&mut self) {
        for l in &mut self.in_ap {
            l.reset();
        }
        for l in &mut self.mod_ap {
            l.reset();
        }
        for l in &mut self.lines {
            l.reset();
        }
        self.hp = 0.0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
        self.osc0_re = 1.0;
        self.osc0_im = 0.0;
        self.osc1_re = 0.0;
        self.osc1_im = 1.0;
        self.renorm_tick = 0;
        self.out_l = 0.0;
        self.out_r = 0.0;
    }

    pub fn set_params(&mut self, size: f64, damp: f64) {
        self.decay = plate::decay(size);
        self.diffusion2 = (self.decay + 0.15).clamp(0.25, 0.5);
        self.damp = (-2.0 * PI * plate::damp_hz(damp) / self.sr).exp();
    }

    #[inline]
    pub fn process(&mut self, mut x: f64) {
        self.hp = flush_denormal(self.hp + self.hp_k * (x - self.hp));
        x -= self.hp;
        for i in 0..6 {
            let line = &mut self.in_ap[i];
            let g = plate::IN_G[i];
            let d = line.tap(line.len) as f64;
            let v = x - g * d;
            line.write(v);
            x = d + g * v;
        }
        let decay = self.decay;
        let g2 = self.diffusion2;
        let damp = self.damp;
        let end_l = self.lines[1].tap(self.lines[1].len) as f64;
        let end_r = self.lines[4].tap(self.lines[4].len) as f64;

        let n0_re = self.osc0_re * self.mod_cos[0] - self.osc0_im * self.mod_sin[0];
        let n0_im = self.osc0_re * self.mod_sin[0] + self.osc0_im * self.mod_cos[0];
        self.osc0_re = n0_re;
        self.osc0_im = n0_im;
        let n1_re = self.osc1_re * self.mod_cos[1] - self.osc1_im * self.mod_sin[1];
        let n1_im = self.osc1_re * self.mod_sin[1] + self.osc1_im * self.mod_cos[1];
        self.osc1_re = n1_re;
        self.osc1_im = n1_im;
        self.renorm_tick = self.renorm_tick.wrapping_add(1);
        if (self.renorm_tick & 1023) == 0 {
            let g0 = 0.5 * (3.0 - (self.osc0_re * self.osc0_re + self.osc0_im * self.osc0_im));
            self.osc0_re *= g0;
            self.osc0_im *= g0;
            let g1 = 0.5 * (3.0 - (self.osc1_re * self.osc1_re + self.osc1_im * self.osc1_im));
            self.osc1_re *= g1;
            self.osc1_im *= g1;
        }

        // Left branch
        let mut a = x + decay * end_r;
        let mut d = self.mod_ap[0].tap_frac((self.mod_len[0] as f64) + self.exc * self.osc0_im);
        let mut v = a + plate::DIFFUSION1 * d;
        self.mod_ap[0].write(v);
        a = d - plate::DIFFUSION1 * v;
        d = self.lines[0].tap(self.lines[0].len) as f64;
        self.lines[0].write(a);
        self.lp_l = flush_denormal(d + damp * (self.lp_l - d));
        a = self.lp_l * decay;
        d = self.lines[2].tap(self.lines[2].len) as f64;
        v = a - g2 * d;
        self.lines[2].write(v);
        self.lines[1].write(d + g2 * v);

        // Right branch
        a = x + decay * end_l;
        d = self.mod_ap[1].tap_frac((self.mod_len[1] as f64) + self.exc * self.osc1_im);
        v = a + plate::DIFFUSION1 * d;
        self.mod_ap[1].write(v);
        a = d - plate::DIFFUSION1 * v;
        d = self.lines[3].tap(self.lines[3].len) as f64;
        self.lines[3].write(a);
        self.lp_r = flush_denormal(d + damp * (self.lp_r - d));
        a = self.lp_r * decay;
        d = self.lines[5].tap(self.lines[5].len) as f64;
        v = a - g2 * d;
        self.lines[5].write(v);
        self.lines[4].write(d + g2 * v);

        let mut l = 0.0;
        let mut r = 0.0;
        for i in 0..7 {
            let (l_line, _, l_sign) = plate::TAPS_L[i];
            let (r_line, _, r_sign) = plate::TAPS_R[i];
            l += l_sign * (self.lines[l_line].tap(self.tap_l[i]) as f64);
            r += r_sign * (self.lines[r_line].tap(self.tap_r[i]) as f64);
        }
        self.out_l = 0.6 * l;
        self.out_r = 0.6 * r;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct TapePhasor {
    re: f64,
    im: f64,
    c: f64,
    s: f64,
    hz: f64,
    init_phase: f64,
}

impl TapePhasor {
    fn prepare(&mut self, freq_hz: f64, phase0: f64, sr: f64) {
        self.hz = freq_hz;
        self.init_phase = phase0;
        let w = 2.0 * PI * freq_hz / sr;
        (self.s, self.c) = w.sin_cos();
        self.sync(0.0);
    }

    fn sync(&mut self, t_sec: f64) {
        let ph = 2.0 * PI * self.hz * t_sec + self.init_phase;
        (self.im, self.re) = ph.sin_cos();
    }

    #[inline]
    fn step(&mut self) -> f64 {
        let out = self.im;
        let n_re = self.re * self.c - self.im * self.s;
        let n_im = self.re * self.s + self.im * self.c;
        self.re = n_re;
        self.im = n_im;
        out
    }

    #[inline]
    fn renorm(&mut self) {
        let g = 0.5 * (3.0 - (self.re * self.re + self.im * self.im));
        self.re *= g;
        self.im *= g;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ActivityGate {
    pub idle: bool,
    silent: f64,
    skipped: f64,
}

impl ActivityGate {
    const IDLE_LEVEL: f32 = 1.0e-5;
    const IDLE_HOLD: f64 = 0.25;

    pub fn reset(&mut self) {
        self.idle = false;
        self.silent = 0.0;
        self.skipped = 0.0;
    }

    pub fn loud(l: &[f32], r: &[f32], n: usize) -> bool {
        for i in 0..n {
            if !(l[i].abs() <= Self::IDLE_LEVEL) || !(r[i].abs() <= Self::IDLE_LEVEL) {
                return true;
            }
        }
        false
    }

    pub fn begin(&mut self, in_loud: bool, n: usize) -> (bool, f64) {
        if !self.idle {
            return (false, 0.0);
        }
        if !in_loud {
            self.skipped += n as f64;
            return (true, 0.0);
        }
        let woke = self.skipped;
        self.idle = false;
        self.silent = 0.0;
        self.skipped = 0.0;
        (false, woke)
    }

    pub fn end(&mut self, in_loud: bool, out_pk: f32, tail_pk: f32, n: usize, horizon: f64, sr: f64) {
        if !in_loud && out_pk <= Self::IDLE_LEVEL && tail_pk <= Self::IDLE_LEVEL {
            self.silent += n as f64;
        } else {
            self.silent = 0.0;
        }
        if self.silent >= (Self::IDLE_HOLD + horizon) * sr {
            self.idle = true;
        }
    }
}

#[inline]
fn mix_gate(on: bool, amount: f32, wet: bool) -> f32 {
    if wet {
        if on {
            ((amount as f64) * PI * 0.5).sin() as f32
        } else {
            0.0
        }
    } else if on {
        ((amount as f64) * PI * 0.5).cos() as f32
    } else {
        1.0
    }
}

pub struct Fx {
    sr: f64,
    tempo_bpm: f64,
    gate: ActivityGate,

    eq_lo_db: ChunkRamp,
    eq_mid_db: ChunkRamp,
    eq_mid2_db: ChunkRamp,
    eq_hi_db: ChunkRamp,
    eq_lo_f2: ChunkRamp,
    eq_mid_f2: ChunkRamp,
    eq_mid2_f2: ChunkRamp,
    eq_hi_f2: ChunkRamp,
    eq_lo_q2: ChunkRamp,
    eq_mid_q2: ChunkRamp,
    eq_mid2_q2: ChunkRamp,
    eq_hi_q2: ChunkRamp,
    drive_amt: ChunkRamp,
    ch_rate_t: ChunkRamp,
    ch_depth_t: ChunkRamp,
    verb_size: ChunkRamp,

    eq_lo_hz: f32,
    eq_mid_hz: f32,
    eq_mid2_hz: f32,
    eq_hi_hz: f32,
    eq_lo_q: f32,
    eq_mid_q: f32,
    eq_mid2_q: f32,
    eq_hi_q: f32,
    coef_samples: usize,
    primed: bool,
    force_coefs: bool,

    eq_lo_l: Biquad,
    eq_lo_r: Biquad,
    eq_mid_l: Biquad,
    eq_mid_r: Biquad,
    eq_mid2_l: Biquad,
    eq_mid2_r: Biquad,
    eq_hi_l: Biquad,
    eq_hi_r: Biquad,
    eq_lo_type: i32,
    eq_mid_type: i32,
    eq_mid2_type: i32,
    eq_hi_type: i32,
    eq_band_dirty: [bool; 4],

    drive_k: f32,
    drive_pre: f32,
    drive_norm: f32,
    drive_engage: f64,
    drive_wet: Smooth,
    drive_dry: Smooth,
    up1_l: HalfBandFir,
    up2_l: HalfBandFir,
    up3_l: HalfBandFir,
    dn3_l: HalfBandFir,
    dn2_l: HalfBandFir,
    dn1_l: HalfBandFir,
    up1_r: HalfBandFir,
    up2_r: HalfBandFir,
    up3_r: HalfBandFir,
    dn3_r: HalfBandFir,
    dn2_r: HalfBandFir,
    dn1_r: HalfBandFir,
    dry_l: DelayLine,
    dry_r: DelayLine,
    drive_silent: bool,
    drive_color_l: DriveColor,
    drive_color_r: DriveColor,

    ch_phase: f64,
    ch_rate: f32,
    ch_depth: f32,
    ch_wet: Smooth,
    ch_dry: Smooth,
    ch_dl1: DelayLine,
    ch_dl2: DelayLine,
    chorus_off: bool,
    chorus_gated: bool,

    dl_time: Smooth,
    dl_fb: Smooth,
    dl_wet: Smooth,
    dl_dry: Smooth,
    dl_l: DelayLine,
    dl_r: DelayLine,
    dl_damp: Biquad,
    dl_damp_r: Biquad,
    dl_hp_l: Biquad,
    dl_hp_r: Biquad,
    dl_sat: Smooth,
    dl_wow: Smooth,
    dl_flutter: Smooth,
    dl_width: Smooth,
    dl_mode: Smooth,
    dl_tone_log: Smooth,
    dl_tone_cur: f32,
    dl_sat_l: AdaaTanh,
    dl_sat_r: AdaaTanh,
    tape_osc: [TapePhasor; 6],
    tape_renorm_tick: u32,
    tape_clock: f64,
    dl_drift_l: f64,
    dl_drift_r: f64,
    delay_initialized: bool,
    delay_off: bool,
    delay_gated: bool,

    comb_l: [FvComb; 8],
    comb_r: [FvComb; 8],
    ap_l: [FvAllpass; 4],
    ap_r: [FvAllpass; 4],
    verb_wet: Smooth,
    verb_dry: Smooth,
    room_size: f32,
    verb_off: bool,
    verb_gated: bool,
    plate: PlateReverb,
    verb_type: i32,
    verb_xf_total: usize,
    verb_xf_left: usize,
    verb_damp: f32,
    plate_dirty: bool,

    mod_base: [f32; 6],
    mod_on: [bool; 6],
    mod_sums: [f64; 6],

    ott: OttCompressor,
    comp: WebCompressor,
    headroom_input: PeakGuard,
    headroom_eq: PeakGuard,
    headroom_ott: PeakGuard,
    headroom_comp: PeakGuard,
    headroom_drive: PeakGuard,
    headroom_chorus: PeakGuard,
    lab: LabFx,
    headroom_lab: PeakGuard,
    headroom_delay: PeakGuard,
    headroom_reverb: PeakGuard,
    delay_feedback_guard: PeakGuard,

    master_gain: Smooth,
    dc_l: Biquad,
    dc_r: Biquad,
    lim: LookaheadLimiter,
}

impl Fx {
    const COEF_CHUNK: usize = 32;

    pub fn new(sr: f64) -> Self {
        let mut fx = Self {
            sr: 48000.0,
            tempo_bpm: 120.0,
            gate: ActivityGate::default(),
            eq_lo_db: ChunkRamp::default(),
            eq_mid_db: ChunkRamp::default(),
            eq_mid2_db: ChunkRamp::default(),
            eq_hi_db: ChunkRamp::default(),
            eq_lo_f2: ChunkRamp::default(),
            eq_mid_f2: ChunkRamp::default(),
            eq_mid2_f2: ChunkRamp::default(),
            eq_hi_f2: ChunkRamp::default(),
            eq_lo_q2: ChunkRamp::default(),
            eq_mid_q2: ChunkRamp::default(),
            eq_mid2_q2: ChunkRamp::default(),
            eq_hi_q2: ChunkRamp::default(),
            drive_amt: ChunkRamp::default(),
            ch_rate_t: ChunkRamp::default(),
            ch_depth_t: ChunkRamp::default(),
            verb_size: ChunkRamp::default(),
            eq_lo_hz: 120.0,
            eq_mid_hz: 900.0,
            eq_mid2_hz: 2500.0,
            eq_hi_hz: 6000.0,
            eq_lo_q: 0.70710678,
            eq_mid_q: 0.9,
            eq_mid2_q: 0.9,
            eq_hi_q: 0.70710678,
            coef_samples: 0,
            primed: false,
            force_coefs: true,
            eq_lo_l: Biquad::default(),
            eq_lo_r: Biquad::default(),
            eq_mid_l: Biquad::default(),
            eq_mid_r: Biquad::default(),
            eq_mid2_l: Biquad::default(),
            eq_mid2_r: Biquad::default(),
            eq_hi_l: Biquad::default(),
            eq_hi_r: Biquad::default(),
            eq_lo_type: 0,
            eq_mid_type: 1,
            eq_mid2_type: 1,
            eq_hi_type: 2,
            eq_band_dirty: [true; 4],
            drive_k: 1.0,
            drive_pre: 1.0,
            drive_norm: 1.0,
            drive_engage: 0.0,
            drive_wet: Smooth::default(),
            drive_dry: Smooth::default(),
            up1_l: HalfBandFir::default(),
            up2_l: HalfBandFir::default(),
            up3_l: HalfBandFir::default(),
            dn3_l: HalfBandFir::default(),
            dn2_l: HalfBandFir::default(),
            dn1_l: HalfBandFir::default(),
            up1_r: HalfBandFir::default(),
            up2_r: HalfBandFir::default(),
            up3_r: HalfBandFir::default(),
            dn3_r: HalfBandFir::default(),
            dn2_r: HalfBandFir::default(),
            dn1_r: HalfBandFir::default(),
            dry_l: DelayLine::default(),
            dry_r: DelayLine::default(),
            drive_silent: false,
            drive_color_l: DriveColor::default(),
            drive_color_r: DriveColor::default(),
            ch_phase: 0.0,
            ch_rate: 0.6,
            ch_depth: 0.5,
            ch_wet: Smooth::default(),
            ch_dry: Smooth::default(),
            ch_dl1: DelayLine::default(),
            ch_dl2: DelayLine::default(),
            chorus_off: false,
            chorus_gated: false,
            dl_time: Smooth::default(),
            dl_fb: Smooth::default(),
            dl_wet: Smooth::default(),
            dl_dry: Smooth::default(),
            dl_l: DelayLine::default(),
            dl_r: DelayLine::default(),
            dl_damp: Biquad::default(),
            dl_damp_r: Biquad::default(),
            dl_hp_l: Biquad::default(),
            dl_hp_r: Biquad::default(),
            dl_sat: Smooth::default(),
            dl_wow: Smooth::default(),
            dl_flutter: Smooth::default(),
            dl_width: Smooth::default(),
            dl_mode: Smooth::default(),
            dl_tone_log: Smooth::default(),
            dl_tone_cur: 4500.0,
            dl_sat_l: AdaaTanh::default(),
            dl_sat_r: AdaaTanh::default(),
            tape_osc: [TapePhasor::default(); 6],
            tape_renorm_tick: 0,
            tape_clock: 0.0,
            dl_drift_l: 0.0,
            dl_drift_r: 0.0,
            delay_initialized: false,
            delay_off: false,
            delay_gated: false,
            comb_l: std::array::from_fn(|_| FvComb::default()),
            comb_r: std::array::from_fn(|_| FvComb::default()),
            ap_l: std::array::from_fn(|_| FvAllpass::default()),
            ap_r: std::array::from_fn(|_| FvAllpass::default()),
            verb_wet: Smooth::default(),
            verb_dry: Smooth::default(),
            room_size: 0.84,
            verb_off: false,
            verb_gated: false,
            plate: PlateReverb::default(),
            verb_type: 0,
            verb_xf_total: 192,
            verb_xf_left: 0,
            verb_damp: 0.5,
            plate_dirty: true,
            mod_base: [0.0; 6],
            mod_on: [false; 6],
            mod_sums: [0.0; 6],
            ott: OttCompressor::default(),
            comp: WebCompressor::default(),
            headroom_input: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_eq: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_ott: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_comp: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_drive: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_chorus: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            lab: LabFx::new(sr),
            headroom_lab: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_delay: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            headroom_reverb: PeakGuard::new(PeakGuard::INTERNAL_CEILING),
            delay_feedback_guard: PeakGuard::new(PeakGuard::CEILING),
            master_gain: Smooth::default(),
            dc_l: Biquad::default(),
            dc_r: Biquad::default(),
            lim: LookaheadLimiter::default(),
        };
        fx.prepare(sr);
        fx
    }

    pub fn prepare(&mut self, sr: f64) {
        const COMB_TUNE: [f64; 8] = [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0];
        const AP_TUNE: [f64; 4] = [556.0, 441.0, 341.0, 225.0];
        const STEREO_SPREAD: f64 = 23.0;

        self.sr = sr;
        self.drive_color_l.prepare(sr);
        self.drive_color_r.prepare(sr);
        let scale = sr / 44100.0;
        for i in 0..8 {
            self.comb_l[i].prepare((COMB_TUNE[i] * scale) as usize);
            self.comb_r[i].prepare(((COMB_TUNE[i] + STEREO_SPREAD) * scale) as usize);
        }
        for i in 0..4 {
            self.ap_l[i].prepare((AP_TUNE[i] * scale) as usize);
            self.ap_r[i].prepare(((AP_TUNE[i] + STEREO_SPREAD) * scale) as usize);
        }
        self.ch_dl1.prepare((0.05 * sr) as usize);
        self.ch_dl2.prepare((0.05 * sr) as usize);
        self.dl_l.prepare((2.0 * sr) as usize + 4);
        self.dl_r.prepare((2.0 * sr) as usize + 4);

        self.tape_osc[0].prepare(0.23, 0.0, sr);
        self.tape_osc[1].prepare(0.37, 0.0, sr);
        self.tape_osc[2].prepare(6.70, 0.0, sr);
        self.tape_osc[3].prepare(0.23, 1.8, sr);
        self.tape_osc[4].prepare(0.41, 0.7, sr);
        self.tape_osc[5].prepare(8.30, 1.1, sr);

        self.drive_wet.set_time(0.02, sr);
        self.drive_dry.set_time(0.02, sr);
        self.ch_wet.set_time(0.02, sr);
        self.ch_dry.set_time(0.02, sr);
        self.dl_time.set_time(0.08, sr);
        self.dl_fb.set_time(0.02, sr);
        self.dl_wet.set_time(0.02, sr);
        self.dl_dry.set_time(0.02, sr);
        self.dl_sat.set_time(0.03, sr);
        self.dl_wow.set_time(0.03, sr);
        self.dl_flutter.set_time(0.03, sr);
        self.dl_width.set_time(0.03, sr);
        self.dl_mode.set_time(0.03, sr);
        self.dl_tone_log.set_time(0.03, sr);
        self.dl_tone_log.snap(4500.0_f32.log2());
        self.dl_tone_cur = 4500.0;
        self.verb_wet.set_time(0.02, sr);
        self.verb_dry.set_time(0.02, sr);
        self.verb_xf_total = ((0.004 * sr).round() as usize).max(1);
        self.master_gain.set_time(0.02, sr);
        self.drive_dry.snap(1.0);
        self.ch_dry.snap(1.0);
        self.dl_dry.snap(1.0);
        self.verb_dry.snap(1.0);
        self.dl_width.snap(1.0);

        let steps = ((0.015 * sr / (Self::COEF_CHUNK as f64)).round() as usize).max(1);
        for r in [
            &mut self.eq_lo_db,
            &mut self.eq_mid_db,
            &mut self.eq_mid2_db,
            &mut self.eq_hi_db,
            &mut self.eq_lo_f2,
            &mut self.eq_mid_f2,
            &mut self.eq_mid2_f2,
            &mut self.eq_hi_f2,
            &mut self.eq_lo_q2,
            &mut self.eq_mid_q2,
            &mut self.eq_mid2_q2,
            &mut self.eq_hi_q2,
            &mut self.drive_amt,
            &mut self.ch_rate_t,
            &mut self.ch_depth_t,
            &mut self.verb_size,
        ] {
            r.set_steps(steps);
        }
        self.coef_samples = 0;
        self.primed = false;

        self.dc_l.highpass(8.0, 0.707, sr);
        self.dc_r.highpass(8.0, 0.707, sr);
        self.up1_l.design(HB1_TAPS, HB_BETA);
        self.up2_l.design(HB2_TAPS, HB_BETA);
        self.up3_l.design(HB3_TAPS, HB_BETA);
        self.dn3_l.design(HB3_TAPS, HB_BETA);
        self.dn2_l.design(HB2_TAPS, HB_BETA);
        self.dn1_l.design(HB1_TAPS, HB_BETA);
        self.up1_r.design(HB1_TAPS, HB_BETA);
        self.up2_r.design(HB2_TAPS, HB_BETA);
        self.up3_r.design(HB3_TAPS, HB_BETA);
        self.dn3_r.design(HB3_TAPS, HB_BETA);
        self.dn2_r.design(HB2_TAPS, HB_BETA);
        self.dn1_r.design(HB1_TAPS, HB_BETA);
        self.dry_l.prepare(DRIVE_LATENCY + 4);
        self.dry_r.prepare(DRIVE_LATENCY + 4);
        self.dl_damp.lowpass(4500.0, 0.707, sr);
        self.dl_damp_r.lowpass(4500.0, 0.707, sr);
        self.dl_hp_l.highpass(45.0, 0.707, sr);
        self.dl_hp_r.highpass(45.0, 0.707, sr);
        self.ott.prepare(sr);
        self.comp.prepare(sr);
        self.headroom_input.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_eq.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_ott.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_comp.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_drive.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_chorus.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.lab.prepare(sr);
        self.headroom_lab.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_delay.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.headroom_reverb.prepare(sr, PeakGuard::INTERNAL_CEILING);
        self.delay_feedback_guard.prepare(sr, PeakGuard::CEILING);
        self.plate.prepare(sr);

        let c1 = (1.0 / LIM_THR).powf(1.0 / LIM_RATIO - 1.0);
        self.lim.prepare(sr, (1.0 / c1).powf(0.6));
        self.reset();
    }

    fn reset_room(&mut self) {
        for c in &mut self.comb_l {
            c.reset();
        }
        for c in &mut self.comb_r {
            c.reset();
        }
        for a in &mut self.ap_l {
            a.reset();
        }
        for a in &mut self.ap_r {
            a.reset();
        }
    }

    fn sync_tape_phasors(&mut self) {
        let t_sec = self.tape_clock / self.sr;
        for osc in &mut self.tape_osc {
            osc.sync(t_sec);
        }
        self.tape_renorm_tick = 0;
    }

    pub fn reset(&mut self) {
        self.ch_dl1.reset();
        self.ch_dl2.reset();
        self.dl_l.reset();
        self.dl_r.reset();
        self.dry_l.reset();
        self.dry_r.reset();
        self.reset_room();
        self.plate.reset();
        self.verb_xf_left = 0;
        self.dc_l.reset();
        self.dc_r.reset();
        self.dl_damp.reset();
        self.dl_damp_r.reset();
        self.dl_hp_l.reset();
        self.dl_hp_r.reset();
        self.dl_sat_l.reset();
        self.dl_sat_r.reset();
        self.eq_lo_l.reset();
        self.eq_lo_r.reset();
        self.eq_mid_l.reset();
        self.eq_mid_r.reset();
        self.eq_mid2_l.reset();
        self.eq_mid2_r.reset();
        self.eq_hi_l.reset();
        self.eq_hi_r.reset();
        self.up1_l.reset();
        self.up2_l.reset();
        self.up3_l.reset();
        self.dn3_l.reset();
        self.dn2_l.reset();
        self.dn1_l.reset();
        self.up1_r.reset();
        self.up2_r.reset();
        self.up3_r.reset();
        self.dn3_r.reset();
        self.dn2_r.reset();
        self.dn1_r.reset();
        self.ott.reset();
        self.drive_color_l.reset();
        self.drive_color_r.reset();
        self.comp.reset();
        self.headroom_input.reset();
        self.headroom_eq.reset();
        self.headroom_ott.reset();
        self.headroom_comp.reset();
        self.headroom_drive.reset();
        self.headroom_chorus.reset();
        self.lab.reset();
        self.headroom_lab.reset();
        self.headroom_delay.reset();
        self.headroom_reverb.reset();
        self.delay_feedback_guard.reset();
        self.lim.reset();
        self.ch_phase = 0.0;
        self.drive_silent = false;
        self.chorus_gated = false;
        self.delay_gated = false;
        self.verb_gated = false;
        self.gate.reset();
        self.drive_wet.snap(self.drive_wet.target);
        self.drive_dry.snap(self.drive_dry.target);
        self.ch_wet.snap(self.ch_wet.target);
        self.ch_dry.snap(self.ch_dry.target);
        self.dl_time.snap(self.dl_time.target);
        self.dl_fb.snap(self.dl_fb.target);
        self.dl_wet.snap(self.dl_wet.target);
        self.dl_dry.snap(self.dl_dry.target);
        self.verb_wet.snap(self.verb_wet.target);
        self.verb_dry.snap(self.verb_dry.target);
        self.dl_sat.snap(self.dl_sat.target);
        self.dl_wow.snap(self.dl_wow.target);
        self.dl_flutter.snap(self.dl_flutter.target);
        self.dl_width.snap(self.dl_width.target);
        self.dl_mode.snap(self.dl_mode.target);
        self.dl_tone_log.snap(self.dl_tone_log.target);
        self.dl_tone_cur = self.dl_tone_log.cur.exp2();
        self.dl_damp.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
        self.dl_damp_r.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
        self.tape_clock = 0.0;
        self.sync_tape_phasors();
        self.dl_drift_l = 0.0;
        self.dl_drift_r = 0.0;
        self.delay_initialized = false;
        self.master_gain.snap(self.master_gain.target);
        self.eq_lo_db.snap_to_target();
        self.eq_mid_db.snap_to_target();
        self.eq_mid2_db.snap_to_target();
        self.eq_hi_db.snap_to_target();
        self.eq_lo_f2.snap_to_target();
        self.eq_mid_f2.snap_to_target();
        self.eq_mid2_f2.snap_to_target();
        self.eq_hi_f2.snap_to_target();
        self.eq_lo_q2.snap_to_target();
        self.eq_mid_q2.snap_to_target();
        self.eq_mid2_q2.snap_to_target();
        self.eq_hi_q2.snap_to_target();
        self.drive_amt.snap_to_target();
        self.ch_rate_t.snap_to_target();
        self.ch_depth_t.snap_to_target();
        self.verb_size.snap_to_target();
        self.eq_band_dirty = [true; 4];
        self.force_coefs = true;
        self.coef_samples = 0;
    }

    pub fn set_mod(&mut self, sums: &[f64; 6]) {
        if self.mod_sums == *sums {
            return;
        }
        self.mod_sums = *sums;
        self.apply_mod();
    }

    fn apply_mod(&mut self) {
        const SPAN: [f32; 6] = [1.0, 1.0, 1.0, 0.92, 1.0, 1.0];
        let mut v = [0.0_f32; 6];
        for i in 0..6 {
            v[i] = (self.mod_base[i] + (self.mod_sums[i] as f32) * SPAN[i]).clamp(0.0, SPAN[i]);
        }
        self.drive_amt.set_target(v[0]);
        self.drive_wet.target = mix_gate(self.mod_on[1], v[1], true);
        self.drive_dry.target = mix_gate(self.mod_on[1], v[1], false);
        self.ch_wet.target = mix_gate(self.mod_on[2], v[2] * 0.8, true);
        self.ch_dry.target = mix_gate(self.mod_on[2], v[2] * 0.8, false);
        self.dl_fb.target = v[3];
        self.dl_wet.target = mix_gate(self.mod_on[4], v[4] * 0.85, true);
        self.dl_dry.target = mix_gate(self.mod_on[4], v[4] * 0.85, false);
        self.verb_wet.target = mix_gate(self.mod_on[5], v[5] * 0.9, true);
        self.verb_dry.target = mix_gate(self.mod_on[5], v[5] * 0.9, false);
    }

    pub fn snap_params(&mut self, p: &[f32], tempo_bpm: f64) {
        self.primed = false;
        self.set_params(p, tempo_bpm);
    }

    pub fn set_params(&mut self, p: &[f32], tempo_bpm: f64) {
        let bpm = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
            tempo_bpm
        } else {
            (p[SEQ_BPM] as f64).max(1.0)
        };
        let lab = LabSettings {
            crush_on: p[FXCRUSH_ON] > 0.5,
            crush_bits: p[FXCRUSH_BITS],
            crush_rate: p[FXCRUSH_RATE],
            crush_chaos: p[FXCRUSH_CHAOS],
            crush_mix: p[FXCRUSH_MIX],
            reso_on: p[FXRESO_ON] > 0.5,
            reso_note: p[FXRESO_NOTE],
            reso_chord: p[FXRESO_CHORD].round() as i32,
            reso_decay: p[FXRESO_DECAY],
            reso_mix: p[FXRESO_MIX],
            shift_on: p[FXSHIFT_ON] > 0.5,
            shift_hz: p[FXSHIFT_HZ],
            shift_fb: p[FXSHIFT_FB],
            shift_spread: p[FXSHIFT_SPREAD],
            shift_mix: p[FXSHIFT_MIX],
            spray_on: p[FXSPRAY_ON] > 0.5,
            spray_pitch: p[FXSPRAY_PITCH],
            spray_density: p[FXSPRAY_DENSITY],
            spray_scatter: p[FXSPRAY_SCATTER],
            spray_mix: p[FXSPRAY_MIX],
            glitch_on: p[FXGLITCH_ON] > 0.5,
            glitch_div: p[FXGLITCH_DIV].round() as i32,
            glitch_chance: p[FXGLITCH_CHANCE],
            glitch_drift: p[FXGLITCH_DRIFT],
            glitch_mix: p[FXGLITCH_MIX],
        };
        self.lab.set_params(lab, bpm);

        let eq_on = p[FXEQ_ON] > 0.5;
        let lo_on = p[FXEQLON] > 0.5;
        let mid_on = p[FXEQMON] > 0.5;
        let mid2_on = p[FXEQM2ON] > 0.5;
        let hi_on = p[FXEQHON] > 0.5;

        self.eq_lo_db.set_target(if eq_on && lo_on { p[FXEQ_LOW].clamp(-15.0, 15.0) } else { 0.0 });
        self.eq_mid_db.set_target(if eq_on && mid_on { p[FXEQ_MID].clamp(-15.0, 15.0) } else { 0.0 });
        self.eq_mid2_db.set_target(if eq_on && mid2_on { p[FXEQMID2].clamp(-15.0, 15.0) } else { 0.0 });
        self.eq_hi_db.set_target(if eq_on && hi_on { p[FXEQ_HIGH].clamp(-15.0, 15.0) } else { 0.0 });

        self.eq_lo_hz = p[FXEQLFREQ].clamp(20.0, 20000.0);
        self.eq_mid_hz = p[FXEQ_MFREQ].clamp(20.0, 20000.0);
        self.eq_mid2_hz = p[FXEQM2FREQ].clamp(20.0, 20000.0);
        self.eq_hi_hz = p[FXEQHFREQ].clamp(20.0, 20000.0);
        self.eq_lo_f2.set_target(self.eq_lo_hz.log2());
        self.eq_mid_f2.set_target(self.eq_mid_hz.log2());
        self.eq_mid2_f2.set_target(self.eq_mid2_hz.log2());
        self.eq_hi_f2.set_target(self.eq_hi_hz.log2());

        self.eq_lo_q = p[FXEQLQ].clamp(0.2, 12.0);
        self.eq_mid_q = p[FXEQMQ].clamp(0.2, 12.0);
        self.eq_mid2_q = p[FXEQM2Q].clamp(0.2, 12.0);
        self.eq_hi_q = p[FXEQHQ].clamp(0.2, 12.0);
        self.eq_lo_q2.set_target(self.eq_lo_q.log2());
        self.eq_mid_q2.set_target(self.eq_mid_q.log2());
        self.eq_mid2_q2.set_target(self.eq_mid2_q.log2());
        self.eq_hi_q2.set_target(self.eq_hi_q.log2());

        let lo_t = (p[FXEQLTYPE] as i32).clamp(0, 2);
        let mid_t = (p[FXEQMTYPE] as i32).clamp(0, 2);
        let mid2_t = (p[FXEQM2TYPE] as i32).clamp(0, 2);
        let hi_t = (p[FXEQHTYPE] as i32).clamp(0, 2);
        if lo_t != self.eq_lo_type {
            self.eq_lo_type = lo_t;
            self.eq_band_dirty[0] = true;
        }
        if mid_t != self.eq_mid_type {
            self.eq_mid_type = mid_t;
            self.eq_band_dirty[1] = true;
        }
        if mid2_t != self.eq_mid2_type {
            self.eq_mid2_type = mid2_t;
            self.eq_band_dirty[2] = true;
        }
        if hi_t != self.eq_hi_type {
            self.eq_hi_type = hi_t;
            self.eq_band_dirty[3] = true;
        }

        self.mod_base = [
            p[FXDRIVE_AMT],
            p[FXDRIVE_MIX],
            p[FXCHORUS_MIX],
            p[FXDELAY_FB],
            p[FXDELAY_MIX],
            p[FXREVERB_MIX],
        ];
        self.mod_on = [
            true,
            p[FXDRIVE_ON] > 0.5,
            p[FXCHORUS_ON] > 0.5,
            true,
            p[FXDELAY_ON] > 0.5,
            p[FXREVERB_ON] > 0.5,
        ];

        self.ch_rate_t.set_target(p[FXCHORUS_RATE]);
        self.ch_depth_t.set_target(p[FXCHORUS_DEPTH]);
        self.chorus_off = p[FXCHORUS_ON] <= 0.5;

        const DIVS: [f64; 6] = [1.0, 1.5, 0.5, 0.75, 1.0 / 3.0, 0.25];
        let div = (p[FXDELAY_DIV] as usize).min(5);
        self.tempo_bpm = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
            tempo_bpm
        } else {
            (p[SEQ_BPM] as f64).max(1.0)
        };
        let dl_t = if p[FXDELAY_SYNC] > 0.5 {
            60.0 / self.tempo_bpm * DIVS[div]
        } else {
            p[FXDELAY_TIME] as f64
        };
        self.dl_time.target = dl_t.clamp(0.02, 1.5) as f32;
        if !self.delay_initialized {
            self.dl_time.snap(self.dl_time.target);
            self.delay_initialized = true;
        }
        let tone_hz = if p[FXDELAY_TONE] > 0.0 {
            p[FXDELAY_TONE]
        } else {
            4500.0
        }
        .clamp(400.0, 12000.0);
        self.dl_tone_log.target = tone_hz.log2();
        self.dl_sat.target = p[FXDELAY_SAT].clamp(0.0, 1.0);
        self.dl_wow.target = p[FXDELAY_WOW].clamp(0.0, 1.0);
        self.dl_flutter.target = p[FXDELAY_FLUTTER].clamp(0.0, 1.0);
        self.dl_width.target = p[FXDELAY_WIDTH].clamp(0.0, 1.0);
        self.dl_mode.target = if p[FXDELAY_MODE] > 0.5 { 1.0 } else { 0.0 };
        self.delay_off = p[FXDELAY_ON] <= 0.5;

        self.verb_size.set_target(p[FXREVERB_SIZE]);
        let verb_type = if p[FXREVERB_TYPE] > 0.5 { 1 } else { 0 };
        if verb_type != self.verb_type {
            self.verb_type = verb_type;
            if !self.primed || self.verb_gated {
                self.reset_room();
                self.plate.reset();
                self.verb_xf_left = 0;
            } else {
                if self.verb_type == 1 {
                    self.plate.reset();
                } else {
                    self.reset_room();
                }
                self.verb_xf_left = self.verb_xf_total;
            }
        }
        if p[FXREVERB_DAMP] != self.verb_damp {
            self.verb_damp = p[FXREVERB_DAMP];
            self.plate_dirty = true;
        }
        self.verb_off = p[FXREVERB_ON] <= 0.5;
        self.apply_mod();

        let comp_off = p[FXCOMP_ON] <= 0.5;
        self.drive_color_l.set_params(p[FXDRIVE_TYPE], p[FXDRIVE_TONE]);
        self.drive_color_r.set_params(p[FXDRIVE_TYPE], p[FXDRIVE_TONE]);
        self.comp
            .set_params(!comp_off, p[FXCOMP_THR], p[FXCOMP_ATT], p[FXCOMP_REL], p[FXCOMP_RATIO]);
        self.ott
            .set_params(p[FXOTT_ON] > 0.5, p[FXOTT_DEPTH], p[FXOTT_TIME], p[FXOTT_UP], p[FXOTT_DOWN]);

        let vol = p[MASTER_VOLUME];
        self.master_gain.target = vol * vol * 1.6;

        if !self.primed {
            self.primed = true;
            self.eq_lo_db.snap_to_target();
            self.eq_mid_db.snap_to_target();
            self.eq_mid2_db.snap_to_target();
            self.eq_hi_db.snap_to_target();
            self.eq_lo_f2.snap_to_target();
            self.eq_mid_f2.snap_to_target();
            self.eq_mid2_f2.snap_to_target();
            self.eq_hi_f2.snap_to_target();
            self.eq_lo_q2.snap_to_target();
            self.eq_mid_q2.snap_to_target();
            self.eq_mid2_q2.snap_to_target();
            self.eq_hi_q2.snap_to_target();
            self.dl_tone_log.snap(self.dl_tone_log.target);
            self.dl_tone_cur = self.dl_tone_log.cur.exp2();
            self.dl_damp.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
            self.dl_damp_r.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
            self.drive_amt.snap_to_target();
            self.ch_rate_t.snap_to_target();
            self.ch_depth_t.snap_to_target();
            self.verb_size.snap_to_target();
            self.drive_wet.snap(self.drive_wet.target);
            self.drive_dry.snap(self.drive_dry.target);
            self.ch_wet.snap(self.ch_wet.target);
            self.ch_dry.snap(self.ch_dry.target);
            self.dl_fb.snap(self.dl_fb.target);
            self.dl_wet.snap(self.dl_wet.target);
            self.dl_dry.snap(self.dl_dry.target);
            self.verb_wet.snap(self.verb_wet.target);
            self.verb_dry.snap(self.verb_dry.target);
            self.dl_sat.snap(self.dl_sat.target);
            self.dl_wow.snap(self.dl_wow.target);
            self.dl_flutter.snap(self.dl_flutter.target);
            self.dl_width.snap(self.dl_width.target);
            self.dl_mode.snap(self.dl_mode.target);
            self.master_gain.snap(self.master_gain.target);
            self.force_coefs = true;
        }
    }

    fn advance_coefs(&mut self, force: bool) {
        let design = |b: &mut Biquad, f: f64, q: f64, gain: f64, kind: i32, sr: f64| {
            if kind == 0 {
                b.low_shelf(f, gain, sr, q);
            } else if kind == 2 {
                b.high_shelf(f, gain, sr, q);
            } else {
                b.peaking(f, q, gain, sr);
            }
        };

        let mut changed0 = self.eq_lo_db.next();
        changed0 = self.eq_lo_f2.next() || changed0;
        changed0 = self.eq_lo_q2.next() || changed0;
        if changed0 || self.eq_band_dirty[0] || force {
            let f = if self.eq_lo_f2.left > 0 { self.eq_lo_f2.cur.exp2() } else { self.eq_lo_hz } as f64;
            let q = if self.eq_lo_q2.left > 0 { self.eq_lo_q2.cur.exp2() } else { self.eq_lo_q } as f64;
            design(&mut self.eq_lo_l, f, q, self.eq_lo_db.cur as f64, self.eq_lo_type, self.sr);
            design(&mut self.eq_lo_r, f, q, self.eq_lo_db.cur as f64, self.eq_lo_type, self.sr);
            self.eq_band_dirty[0] = false;
        }

        let mut changed1 = self.eq_mid_db.next();
        changed1 = self.eq_mid_f2.next() || changed1;
        changed1 = self.eq_mid_q2.next() || changed1;
        if changed1 || self.eq_band_dirty[1] || force {
            let f = if self.eq_mid_f2.left > 0 { self.eq_mid_f2.cur.exp2() } else { self.eq_mid_hz } as f64;
            let q = if self.eq_mid_q2.left > 0 { self.eq_mid_q2.cur.exp2() } else { self.eq_mid_q } as f64;
            design(&mut self.eq_mid_l, f, q, self.eq_mid_db.cur as f64, self.eq_mid_type, self.sr);
            design(&mut self.eq_mid_r, f, q, self.eq_mid_db.cur as f64, self.eq_mid_type, self.sr);
            self.eq_band_dirty[1] = false;
        }

        let mut changed2 = self.eq_mid2_db.next();
        changed2 = self.eq_mid2_f2.next() || changed2;
        changed2 = self.eq_mid2_q2.next() || changed2;
        if changed2 || self.eq_band_dirty[2] || force {
            let f = if self.eq_mid2_f2.left > 0 { self.eq_mid2_f2.cur.exp2() } else { self.eq_mid2_hz } as f64;
            let q = if self.eq_mid2_q2.left > 0 { self.eq_mid2_q2.cur.exp2() } else { self.eq_mid2_q } as f64;
            design(&mut self.eq_mid2_l, f, q, self.eq_mid2_db.cur as f64, self.eq_mid2_type, self.sr);
            design(&mut self.eq_mid2_r, f, q, self.eq_mid2_db.cur as f64, self.eq_mid2_type, self.sr);
            self.eq_band_dirty[2] = false;
        }

        let mut changed3 = self.eq_hi_db.next();
        changed3 = self.eq_hi_f2.next() || changed3;
        changed3 = self.eq_hi_q2.next() || changed3;
        if changed3 || self.eq_band_dirty[3] || force {
            let f = if self.eq_hi_f2.left > 0 { self.eq_hi_f2.cur.exp2() } else { self.eq_hi_hz } as f64;
            let q = if self.eq_hi_q2.left > 0 { self.eq_hi_q2.cur.exp2() } else { self.eq_hi_q } as f64;
            design(&mut self.eq_hi_l, f, q, self.eq_hi_db.cur as f64, self.eq_hi_type, self.sr);
            design(&mut self.eq_hi_r, f, q, self.eq_hi_db.cur as f64, self.eq_hi_type, self.sr);
            self.eq_band_dirty[3] = false;
        }

        if self.drive_amt.next() || force {
            let amt = (self.drive_amt.cur as f64).clamp(0.0, 1.0);
            self.drive_pre = (1.0 + amt * 2.0) as f32;
            self.drive_k = (1.0 + amt * 12.0) as f32;
            let peak_den = (self.drive_k as f64).tanh();
            let blend = (amt * 4.0).min(1.0);
            let denom = 1.0 + blend * (peak_den - 1.0);
            self.drive_norm = (1.0 / ((self.drive_pre as f64) * denom)) as f32;
            self.drive_engage = (amt * 20.0).min(1.0);
        }

        let cr = self.ch_rate_t.next();
        let cd = self.ch_depth_t.next();
        if force || cr || cd {
            self.ch_rate = self.ch_rate_t.cur;
            self.ch_depth = self.ch_depth_t.cur;
        }

        if self.verb_size.next() || force || self.plate_dirty {
            let size = self.verb_size.cur;
            self.room_size = 0.7 + size * 0.28;
            let damp441 = (0.4 - (size as f64) * 0.2).clamp(0.0, 0.99);
            let damp = if damp441 > 0.0 {
                damp441.powf(44100.0 / self.sr) as f32
            } else {
                0.0
            };
            for i in 0..8 {
                self.comb_l[i].feedback = self.room_size;
                self.comb_r[i].feedback = self.room_size;
                self.comb_l[i].damp1 = damp;
                self.comb_r[i].damp1 = damp;
                self.comb_l[i].damp2 = 1.0 - damp;
                self.comb_r[i].damp2 = 1.0 - damp;
            }
            self.plate.set_params(size as f64, self.verb_damp as f64);
            self.plate_dirty = false;
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn drive_channel(
        u1: &mut HalfBandFir,
        u2: &mut HalfBandFir,
        u3: &mut HalfBandFir,
        d3: &mut HalfBandFir,
        d2: &mut HalfBandFir,
        d1: &mut HalfBandFir,
        x: f64,
        color: &mut DriveColor,
        drive_k: f64,
        drive_norm: f64,
        drive_pre: f64,
        eng: f64,
    ) -> f32 {
        let inv_pre = 1.0 / drive_pre;
        let shape = |v: f64, col: &mut DriveColor| -> f64 {
            let shaped = col.shape_adaa(v, drive_k, drive_norm);
            if eng >= 1.0 {
                shaped
            } else {
                let clean = v * inv_pre;
                clean + eng * (shaped - clean)
            }
        };
        let (a0, a1) = u1.interpolate(x);
        let (b00, b01) = u2.interpolate(a0);
        let (b10, b11) = u2.interpolate(a1);

        let (e0, e1) = u3.interpolate(b00);
        let d00 = d3.decimate(shape(e0, color), shape(e1, color));
        let (e0, e1) = u3.interpolate(b01);
        let d01 = d3.decimate(shape(e0, color), shape(e1, color));
        let c0 = d2.decimate(d00, d01);

        let (e0, e1) = u3.interpolate(b10);
        let d10 = d3.decimate(shape(e0, color), shape(e1, color));
        let (e0, e1) = u3.interpolate(b11);
        let d11 = d3.decimate(shape(e0, color), shape(e1, color));
        let c1 = d2.decimate(d10, d11);

        d1.decimate(c0, c1) as f32
    }

    pub fn process(&mut self, l_buf: &mut [f32], r_buf: &mut [f32], n: usize) {
        let delay_horizon = (if self.lab.active() { 4.0_f64 } else { 0.0_f64 }).max(if self.delay_gated {
            0.0
        } else {
            self.dl_time.cur.max(self.dl_time.target) as f64
        });
        let in_loud = ActivityGate::loud(l_buf, r_buf, n);
        let (skip, skipped) = self.gate.begin(in_loud, n);
        if skip {
            return;
        }
        if skipped > 0.0 {
            if !self.chorus_gated {
                self.ch_phase = (self.ch_phase + (self.ch_rate as f64) / self.sr * skipped) % 1.0;
            }
            if !self.delay_gated {
                self.tape_clock += skipped;
                self.sync_tape_phasors();
            }
            self.lab.advance_clock(skipped);
        }
        let mut out_pk = 0.0_f32;
        let mut tail_pk = 0.0_f32;

        let drive_silent = self.drive_wet.target == 0.0 && self.drive_wet.cur.abs() < 1.0e-6;
        let chorus_gate = self.chorus_off && self.ch_wet.target == 0.0 && self.ch_wet.cur.abs() < 1.0e-6;
        let delay_gate = self.delay_off && self.dl_wet.target == 0.0 && self.dl_wet.cur.abs() < 1.0e-6;
        let verb_gate = self.verb_off && self.verb_wet.target == 0.0 && self.verb_wet.cur.abs() < 1.0e-6;

        if drive_silent && !self.drive_silent {
            self.drive_wet.snap(0.0);
            self.drive_dry.snap(1.0);
            self.drive_color_l.reset();
            self.drive_color_r.reset();
            self.up1_l.reset();
            self.up2_l.reset();
            self.dn2_l.reset();
            self.dn1_l.reset();
            self.up1_r.reset();
            self.up2_r.reset();
            self.dn2_r.reset();
            self.dn1_r.reset();
        }
        if chorus_gate && !self.chorus_gated {
            self.ch_wet.snap(0.0);
            self.ch_dry.snap(1.0);
            self.ch_dl1.reset();
            self.ch_dl2.reset();
        }
        if delay_gate && !self.delay_gated {
            self.dl_wet.snap(0.0);
            self.dl_dry.snap(1.0);
            self.dl_l.reset();
            self.dl_r.reset();
            self.dl_damp.reset();
            self.dl_damp_r.reset();
            self.dl_hp_l.reset();
            self.dl_hp_r.reset();
            self.dl_sat_l.reset();
            self.dl_sat_r.reset();
            self.delay_feedback_guard.reset();
            self.tape_clock = 0.0;
            self.sync_tape_phasors();
            self.dl_drift_l = 0.0;
            self.dl_drift_r = 0.0;
        }
        if verb_gate && !self.verb_gated {
            self.verb_wet.snap(0.0);
            self.verb_dry.snap(1.0);
            self.reset_room();
            self.plate.reset();
            self.verb_xf_left = 0;
        }

        self.drive_silent = drive_silent;
        self.chorus_gated = chorus_gate;
        self.delay_gated = delay_gate;
        self.verb_gated = verb_gate;

        self.headroom_input.process(&mut l_buf[..n], &mut r_buf[..n]);
        let lab_active = self.lab.active();

        let mut off = 0usize;
        if self.force_coefs && n > 0 {
            self.advance_coefs(true);
            self.force_coefs = false;
            self.coef_samples = Self::COEF_CHUNK;
        }

        while off < n {
            if self.coef_samples == 0 {
                self.advance_coefs(false);
                self.coef_samples = Self::COEF_CHUNK;
            }
            let end = (off + self.coef_samples).min(n);

            for i in off..end {
                let mut l = l_buf[i];
                let mut r = r_buf[i];

                // EQ
                l = self.eq_hi_l.process(self.eq_mid2_l.process(self.eq_mid_l.process(self.eq_lo_l.process(l as f64)))) as f32;
                r = self.eq_hi_r.process(self.eq_mid2_r.process(self.eq_mid_r.process(self.eq_lo_r.process(r as f64)))) as f32;
                let g_eq = self.headroom_eq.gain_for(l as f64, r as f64) as f32;
                l *= g_eq;
                r *= g_eq;

                // OTT -> Comp
                let (ott_l, ott_r) = self.ott.process_sample(l as f64, r as f64);
                l = ott_l as f32;
                r = ott_r as f32;
                let g_ott = self.headroom_ott.gain_for(l as f64, r as f64) as f32;
                l *= g_ott;
                r *= g_ott;

                let (comp_l, comp_r) = self.comp.process_sample(l as f64, r as f64);
                l = comp_l as f32;
                r = comp_r as f32;
                let g_comp = self.headroom_comp.gain_for(l as f64, r as f64) as f32;
                l *= g_comp;
                r *= g_comp;

                // Drive (8x oversampled)
                self.dry_l.write(l);
                self.dry_r.write(r);
                let dly_l = self.dry_l.read((DRIVE_LATENCY + 1) as f64);
                let dly_r = self.dry_r.read((DRIVE_LATENCY + 1) as f64);
                if !self.drive_silent {
                    let wet = self.drive_wet.next();
                    let dry = self.drive_dry.next();
                    let dl = Self::drive_channel(
                        &mut self.up1_l,
                        &mut self.up2_l,
                        &mut self.up3_l,
                        &mut self.dn3_l,
                        &mut self.dn2_l,
                        &mut self.dn1_l,
                        (self.drive_pre as f64) * (l as f64),
                        &mut self.drive_color_l,
                        self.drive_k as f64,
                        self.drive_norm as f64,
                        self.drive_pre as f64,
                        self.drive_engage,
                    );
                    let dr = Self::drive_channel(
                        &mut self.up1_r,
                        &mut self.up2_r,
                        &mut self.up3_r,
                        &mut self.dn3_r,
                        &mut self.dn2_r,
                        &mut self.dn1_r,
                        (self.drive_pre as f64) * (r as f64),
                        &mut self.drive_color_r,
                        self.drive_k as f64,
                        self.drive_norm as f64,
                        self.drive_pre as f64,
                        self.drive_engage,
                    );
                    l = dry * dly_l + wet * (self.drive_color_l.process_tone(dl as f64) as f32);
                    r = dry * dly_r + wet * (self.drive_color_r.process_tone(dr as f64) as f32);
                } else {
                    l = dly_l;
                    r = dly_r;
                }
                let g_drv = self.headroom_drive.gain_for(l as f64, r as f64) as f32;
                l *= g_drv;
                r *= g_drv;

                // LAB FX: crush -> reso -> shift -> spray -> glitch
                if lab_active {
                    self.lab.process_sample(&mut l, &mut r);
                    let g_lab = self.headroom_lab.gain_for(l as f64, r as f64) as f32;
                    l *= g_lab;
                    r *= g_lab;
                }

                // Chorus
                if !self.chorus_gated {
                    self.ch_phase += (self.ch_rate as f64) / self.sr;
                    if self.ch_phase >= 1.0 {
                        self.ch_phase -= 1.0;
                    }
                    let lfo = (2.0 * PI * self.ch_phase).sin();
                    let depth = 0.0008 + (self.ch_depth as f64) * 0.0045;
                    let mono = 0.5 * (l + r);
                    self.ch_dl1.write(mono);
                    self.ch_dl2.write(mono);
                    let d1 = (0.012 + depth * lfo) * self.sr;
                    let d2 = (0.017 - depth * 0.8 * lfo) * self.sr;
                    let c1 = self.ch_dl1.read_hermite(d1);
                    let c2 = self.ch_dl2.read_hermite(d2);
                    let wet = self.ch_wet.next();
                    let dry = self.ch_dry.next();
                    l = dry * l + wet * c1;
                    r = dry * r + wet * c2;
                }
                let g_ch = self.headroom_chorus.gain_for(l as f64, r as f64) as f32;
                l *= g_ch;
                r *= g_ch;

                // Tape Echo
                if !self.delay_gated {
                    if self.dl_tone_log.cur != self.dl_tone_log.target {
                        self.dl_tone_log.next();
                        if (self.dl_tone_log.target - self.dl_tone_log.cur).abs() < 1.0e-6 {
                            self.dl_tone_log.cur = self.dl_tone_log.target;
                        }
                        self.dl_tone_cur = self.dl_tone_log.cur.exp2();
                        self.dl_damp.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
                        self.dl_damp_r.lowpass(self.dl_tone_cur as f64, 0.707, self.sr);
                    }
                    let dt = self.dl_time.next() as f64;
                    let fb = self.dl_fb.next();
                    let wow = self.dl_wow.next() * 0.0025;
                    let flutter = self.dl_flutter.next() * 0.00022;
                    let s0 = self.tape_osc[0].step();
                    let s1 = self.tape_osc[1].step();
                    let s2 = self.tape_osc[2].step();
                    let s3 = self.tape_osc[3].step();
                    let s4 = self.tape_osc[4].step();
                    let s5 = self.tape_osc[5].step();
                    self.tape_renorm_tick = self.tape_renorm_tick.wrapping_add(1);
                    if (self.tape_renorm_tick & 1023) == 0 {
                        for osc in &mut self.tape_osc {
                            osc.renorm();
                        }
                    }
                    self.dl_drift_l = (wow as f64) * (0.72 * s0 + 0.28 * s1) + (flutter as f64) * s2;
                    self.dl_drift_r = (wow as f64) * (0.72 * s3 + 0.28 * s4) + (flutter as f64) * s5;
                    self.tape_clock += 1.0;
                    let d_l = self.dl_l.read_hermite((dt + self.dl_drift_l).max(0.005) * self.sr);
                    let d_r = self.dl_r.read_hermite((dt + self.dl_drift_r).max(0.005) * self.sr);
                    tail_pk = tail_pk.max(d_l.abs().max(d_r.abs()));
                    let mono = 0.5 * (l + r);
                    let mode = self.dl_mode.next();
                    let sat = self.dl_sat.next();
                    let k_sat = 1.0 + sat * 4.0;
                    let mut rec_l = mono + mode * (l - mono) + fb * (d_r + mode * (d_l - d_r));
                    let mut rec_r = mode * r + fb * (d_l + mode * (d_r - d_l));
                    if sat > 0.0 {
                        let sat_l = self.dl_sat_l.process((k_sat as f64) * (rec_l as f64)) / (k_sat as f64);
                        let sat_r = self.dl_sat_r.process((k_sat as f64) * (rec_r as f64)) / (k_sat as f64);
                        rec_l += sat * ((sat_l as f32) - rec_l);
                        rec_r += sat * ((sat_r as f32) - rec_r);
                    } else {
                        self.dl_sat_l.process(rec_l as f64);
                        self.dl_sat_r.process(rec_r as f64);
                    }
                    let f_l = self.dl_damp.process(self.dl_hp_l.process(rec_l as f64)) as f32;
                    let f_r = self.dl_damp_r.process(self.dl_hp_r.process(rec_r as f64)) as f32;
                    let g_fb = self.delay_feedback_guard.gain_for(f_l as f64, f_r as f64) as f32;
                    self.dl_l.write(f_l * g_fb);
                    self.dl_r.write(f_r * g_fb);
                    let wet = self.dl_wet.next();
                    let dry = self.dl_dry.next();
                    let mid = 0.5 * (d_l + d_r);
                    let side = 0.5 * (d_l - d_r) * self.dl_width.next();
                    l = dry * l + wet * (mid + side);
                    r = dry * r + wet * (mid - side);
                }
                let g_dl = self.headroom_delay.gain_for(l as f64, r as f64) as f32;
                l *= g_dl;
                r *= g_dl;

                // Reverb
                if !self.verb_gated {
                    let mut out_l = 0.0_f32;
                    let mut out_r = 0.0_f32;
                    if self.verb_xf_left > 0 {
                        self.plate.process(((l + r) * 0.5) as f64);
                        let p_l = (self.plate.out_l as f32) * PLATE_GAIN;
                        let p_r = (self.plate.out_r as f32) * PLATE_GAIN;

                        let input = (l + r) * 0.015;
                        let mut r_l = 0.0_f32;
                        let mut r_r = 0.0_f32;
                        for c in 0..8 {
                            r_l += self.comb_l[c].process(input);
                            r_r += self.comb_r[c].process(input);
                        }
                        for a in 0..4 {
                            r_l = self.ap_l[a].process(r_l);
                            r_r = self.ap_r[a].process(r_r);
                        }

                        let t = 1.0 - (self.verb_xf_left as f64) / (self.verb_xf_total as f64);
                        let g_new = (t * 0.5 * PI).sin() as f32;
                        let g_old = (t * 0.5 * PI).cos() as f32;
                        if self.verb_type == 1 {
                            out_l = g_new * p_l + g_old * r_l;
                            out_r = g_new * p_r + g_old * r_r;
                        } else {
                            out_l = g_new * r_l + g_old * p_l;
                            out_r = g_new * r_r + g_old * p_r;
                        }
                        self.verb_xf_left -= 1;
                        if self.verb_xf_left == 0 {
                            if self.verb_type == 1 {
                                self.reset_room();
                            } else {
                                self.plate.reset();
                            }
                        }
                    } else if self.verb_type != 0 {
                        self.plate.process(((l + r) * 0.5) as f64);
                        out_l = (self.plate.out_l as f32) * PLATE_GAIN;
                        out_r = (self.plate.out_r as f32) * PLATE_GAIN;
                    } else {
                        let input = (l + r) * 0.015;
                        for c in 0..8 {
                            out_l += self.comb_l[c].process(input);
                            out_r += self.comb_r[c].process(input);
                        }
                        for a in 0..4 {
                            out_l = self.ap_l[a].process(out_l);
                            out_r = self.ap_r[a].process(out_r);
                        }
                    }
                    tail_pk = tail_pk.max(out_l.abs().max(out_r.abs()));
                    let wet = self.verb_wet.next();
                    let dry = self.verb_dry.next();
                    l = dry * l + wet * out_l;
                    r = dry * r + wet * out_r;
                }
                let g_v = self.headroom_reverb.gain_for(l as f64, r as f64) as f32;
                l *= g_v;
                r *= g_v;

                // Master gain
                let mg = self.master_gain.next();
                l *= mg;
                r *= mg;

                // DC block
                l = self.dc_l.process(l as f64) as f32;
                r = self.dc_r.process(r as f64) as f32;

                // Lookahead safety limiter
                self.lim.process(&mut l, &mut r);

                l_buf[i] = l;
                r_buf[i] = r;
                out_pk = out_pk.max(l.abs().max(r.abs()));
            }
            self.coef_samples -= end - off;
            off = end;
        }
        self.gate.end(in_loud, out_pk, tail_pk, n, delay_horizon, self.sr);
    }
}
