// SPDX-License-Identifier: GPL-3.0-or-later
//! Effects, ported from Odin 2's `Source/audio/FX`: delay, chorus, flanger, phaser, voice
//! distortion, ring modulator and the zita-rev1 reverb (Fons Adriaensen, GPL) as adapted in Odin.

use crate::filters::{Comb, FilterMods, OnePole};
use crate::math::{fast_cos, odin_pitch_shift, Butter10, DcBlocker};
use crate::osc::{OscBase, OSC_EXP_MOD_RANGE, OSC_FO_MAX};
use crate::tables::{Tables, WT_LEN};
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

/// Plain direct-form biquad as in Odin `BiquadFilter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    a1: f64,
    a2: f64,
    b0: f64,
    b1: f64,
    b2: f64,
    z1: f64,
    z2: f64,
    one_over_sr: f64,
}

impl Biquad {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let left = x - self.z2 * self.a2 - self.z1 * self.a1;
        let out = self.b2 * self.z2 + self.b1 * self.z1 + self.b0 * left;
        self.z2 = self.z1;
        self.z1 = left;
        out
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.one_over_sr = 1.0 / sr as f64;
    }
    /// Odin `BiquadAllpass::setFrequency` with the given pole radius.
    #[inline]
    pub fn set_allpass(&mut self, freq: f32, radius: f32) {
        let w = (freq as f64 * self.one_over_sr * 2.0 * PI) as f32;
        self.b1 = (-2.0 / radius) as f64 * fast_cos(w as f64);
        self.a1 = self.b1;
        self.b0 = (1.0 / (radius * radius)) as f64;
        self.a2 = self.b0;
        self.b2 = 1.0;
    }
    /// Odin `BiquadEQ` peaking filter.
    pub fn set_peak(&mut self, freq: f32, q: f32, gain_db: f32) {
        let w = freq as f64 * 2.0 * PI * self.one_over_sr;
        let alpha = (libm::sin(w) / (2.0 * q as f64)) as f32;
        let a = libm::powf(10.0, gain_db / 40.0);
        let a0 = 1.0 + alpha / a;
        self.b0 = ((1.0 + alpha * a) / a0) as f64;
        self.b1 = (-2.0 * libm::cos(w) as f32 / a0) as f64;
        self.b2 = ((1.0 - alpha * a) / a0) as f64;
        self.a1 = self.b1;
        self.a2 = ((1.0 - alpha / a) / a0) as f64;
    }
}

/// Tempo-sync helper shared by the FX (numerator/denominator of a whole note).
#[derive(Clone, Copy, Debug)]
pub struct SyncTime {
    pub num: f32,
    pub den: f32,
}

impl Default for SyncTime {
    fn default() -> Self {
        SyncTime { num: 3.0, den: 16.0 }
    }
}

impl SyncTime {
    pub fn ratio(&self) -> f32 {
        self.num / self.den
    }
}

const DELAY_LEN: usize = 192_000 * 4;

#[derive(Clone, Copy, Debug, Default)]
pub struct DelayMods {
    pub time: f32,
    pub feedback: f32,
    pub dry: f32,
    pub wet: f32,
    pub hp_freq: f32,
}

/// Odin `Delay`: stereo or ping-pong with highpass in the return and ducking.
pub struct Delay {
    left: Vec<f32>,
    right: Vec<f32>,
    hp_l: OnePole,
    hp_r: OnePole,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    w: usize,
    total: f32,
    mean: f32,
    pub time_control: f32,
    time_smooth: f32,
    pub feedback: f32,
    sr: f32,
    pub dry: f32,
    pub wet: f32,
    pub hp_freq: f32,
    pub ducking: f32,
    pub ping_pong: bool,
    pub sync: SyncTime,
}

impl Default for Delay {
    fn default() -> Self {
        let hp = OnePole { lowpass: false, ..OnePole::default() };
        Delay {
            left: vec![0.0; DELAY_LEN],
            right: vec![0.0; DELAY_LEN],
            hp_l: hp,
            hp_r: hp,
            dc_l: DcBlocker::default(),
            dc_r: DcBlocker::default(),
            w: 0,
            total: 0.0,
            mean: 0.0,
            time_control: 1.0,
            time_smooth: 1.0,
            feedback: 0.45,
            sr: 48_000.0,
            dry: 1.0,
            wet: 0.7,
            hp_freq: 80.0,
            ducking: 0.0,
            ping_pong: false,
            sync: SyncTime::default(),
        }
    }
}

fn read_lin(buf: &[f32], ri: f32) -> f32 {
    let len = buf.len() as i64;
    // Negative positions occur on every wrap. Truncating toward zero
    // extrapolates the following pair and amplifies feedback transients.
    let mut t = libm::floorf(ri) as i64;
    let mut n = t + 1;
    let frac = ri - t as f32;
    while t < 0 {
        t += len;
    }
    while n < 0 {
        n += len;
    }
    let n = (n % len) as usize;
    (1.0 - frac) * buf[t as usize % len as usize] + frac * buf[n]
}

impl Delay {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.dc_l.set_sample_rate(sr);
        self.dc_r.set_sample_rate(sr);
    }
    pub fn set_freq_bpm(&mut self, bpm: f32) {
        self.time_control = 240.0 * self.sync.ratio() / bpm;
    }
    pub fn reset(&mut self) {
        self.w = 0;
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.hp_l.reset();
        self.hp_r.reset();
        self.time_smooth = self.time_control;
        self.dc_l.reset();
        self.dc_r.reset();
    }
    fn average(&mut self, x: f32) -> f32 {
        self.total += x.abs() - self.mean;
        self.mean = self.total / 441.0;
        (self.mean * 5.0).min(1.0)
    }
    fn hp_update(hp: &mut OnePole, base: f32, m: f32, sr: f32) {
        let mut f = base as f64;
        if m != 0.0 {
            f *= odin_pitch_shift(m * 64.0);
        }
        hp.set_cutoff(f.clamp(20.0, 20_000.0), sr as f64);
    }
    pub fn tick(&mut self, l: f32, r: f32, m: &DelayMods) -> (f32, f32) {
        // left
        self.time_smooth = (self.time_smooth - self.time_control) * 0.999_94 + self.time_control;
        let mut t = self.time_smooth;
        if m.time != 0.0 {
            t *= libm::powf(3.0, m.time);
        }
        let fb = (self.feedback + m.feedback).clamp(0.0, 1.0);
        let wet = (self.wet + m.wet).clamp(0.0, 1.0);
        let dry = (self.dry + m.dry).clamp(0.0, 1.0);
        Self::hp_update(&mut self.hp_l, self.hp_freq, m.hp_freq, self.sr);
        Self::hp_update(&mut self.hp_r, self.hp_freq, m.hp_freq, self.sr);
        let ri = self.w as f32 - t * self.sr;
        let mut yl = read_lin(&self.left, ri);
        if self.ping_pong {
            self.left[self.w] = l / 2.0;
            self.right[self.w] = yl * fb;
        } else {
            self.left[self.w] = l + yl * fb;
        }
        yl = self.hp_l.tick(yl as f64) as f32;
        yl *= 1.0 - self.average(l) * self.ducking;
        let yl = self.dc_l.tick(yl as f64);
        let out_l = yl * wet + l * dry;
        // right
        let mut yr = read_lin(&self.right, ri);
        if self.ping_pong {
            self.left[self.w] += r / 2.0 + yr * fb;
        } else {
            self.right[self.w] = r + yr * fb;
        }
        self.w += 1;
        if self.w >= DELAY_LEN {
            self.w = 0;
        }
        yr = self.hp_r.tick(yr as f64) as f32;
        yr *= 1.0 - self.average(r) * self.ducking;
        let yr = self.dc_r.tick(yr as f64);
        (out_l, yr * wet + r * dry)
    }
}

const CHORUS_LEN: usize = 44_100;

#[derive(Clone, Copy, Debug, Default)]
pub struct ModFxMods {
    pub freq: f32,
    pub amount: f32,
    pub drywet: f32,
    pub feedback: f32,
    /// Phaser base frequency mod.
    pub base_freq: f32,
}

/// Odin `Chorus` (one channel).
pub struct Chorus {
    buf: Vec<f32>,
    ap1: Biquad,
    ap2: Biquad,
    sr: f32,
    pub drywet: f32,
    lfo_inc: f32,
    lfo_pos: f32,
    pub lfo_freq: f32,
    pub lfo_reset_pos: f32,
    amount: f32,
    amount_control: f32,
    w: usize,
    pub feedback: f32,
    pub sync: SyncTime,
}

impl Default for Chorus {
    fn default() -> Self {
        Chorus {
            buf: vec![0.0; CHORUS_LEN],
            ap1: Biquad::default(),
            ap2: Biquad::default(),
            sr: 48_000.0,
            drywet: 1.0,
            lfo_inc: 0.0,
            lfo_pos: 0.0,
            lfo_freq: 0.15,
            lfo_reset_pos: 0.0,
            amount: 0.16,
            amount_control: 0.16,
            w: 0,
            feedback: 0.0,
            sync: SyncTime::default(),
        }
    }
}

fn read_wrap(buf: &[f32], ri: f32) -> f32 {
    let base = libm::floorf(ri);
    let f = ri - base;
    let i = (base as i64).rem_euclid(buf.len() as i64) as usize;
    // Four-point Lagrange interpolation keeps the upper partials audible
    // between integer taps as the chorus sweeps.
    let a = buf[(i + buf.len() - 1) % buf.len()];
    let b = buf[i];
    let c = buf[(i + 1) % buf.len()];
    let d = buf[(i + 2) % buf.len()];
    b + f * ((c - b) - (1.0 - f) *
        ((2.0 - f) * (a - 2.0*b + c) + (1.0 + f) * (b - 2.0*c + d)) / 6.0)
}

/// Odin's parabolic LFO used in chorus, flanger and phaser (phase 0..2 or 0..1 + sign).
#[inline]
fn parabola(p: f32) -> f32 {
    4.0 * (p * (1.0 - p))
}

impl Chorus {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.set_lfo_freq(self.lfo_freq);
        self.ap1.set_sample_rate(sr);
        self.ap1.set_allpass(1000.0, 1.25);
        self.ap2.set_sample_rate(sr);
        self.ap2.set_allpass(5000.0, 1.3);
    }
    pub fn set_amount(&mut self, a: f32) {
        self.amount_control = a * a;
    }
    pub fn set_lfo_freq(&mut self, f: f32) {
        self.lfo_inc = 2.0 * f / self.sr;
        self.lfo_freq = f;
    }
    pub fn set_freq_bpm(&mut self, bpm: f32) {
        self.set_lfo_freq(bpm / self.sync.ratio() / 240.0);
    }
    pub fn reset_lfo(&mut self) {
        self.lfo_pos = self.lfo_reset_pos;
    }
    pub fn reset(&mut self) {
        self.buf.fill(0.0);
        self.ap1.reset();
        self.ap2.reset();
        self.lfo_pos = 0.0;
        self.amount = self.amount_control;
    }
    pub fn tick(&mut self, x: f32, m: &ModFxMods) -> f32 {
        self.amount = (self.amount - self.amount_control) * 0.995 + self.amount_control;
        let mut inc = self.lfo_inc;
        if m.freq != 0.0 {
            inc *= libm::powf(4.0, m.freq * 2.0);
        }
        self.lfo_pos += inc;
        while self.lfo_pos > 2.0 {
            self.lfo_pos -= 2.0;
        }
        let mut p2 = self.lfo_pos + 0.5;
        if p2 > 2.0 {
            p2 -= 2.0;
        }
        let s1 = if self.lfo_pos < 1.0 { 1.0 } else { -1.0 };
        let c1 = if self.lfo_pos > 1.0 { self.lfo_pos - 1.0 } else { self.lfo_pos };
        let lfo_sin = parabola(c1) * s1 * 0.5 + 0.5;
        let _ = p2; // Odin computes a second phase but only uses the first.
        let amt = (self.amount + m.amount).max(0.0);
        let ri = self.w as f32 - (0.015 + lfo_sin * 0.02 * amt) * self.sr;
        let mut out = self.ap1.tick(self.ap2.tick(read_wrap(&self.buf, ri) as f64)) as f32;
        let ri = self.w as f32 - (0.011 + (1.0 - lfo_sin) * 0.02 * amt) * self.sr;
        out -= read_wrap(&self.buf, ri);
        out += x * 0.5;
        out *= 0.4;
        let fb = (self.feedback + m.feedback).clamp(-1.0, 1.0);
        self.buf[self.w] = x + out * fb;
        self.w += 1;
        if self.w >= CHORUS_LEN {
            self.w = 0;
        }
        let dw = (self.drywet + m.drywet).clamp(0.0, 1.0);
        out * dw + (1.0 - dw) * x
    }
}

/// Odin `Flanger` (one channel): a comb filter swept by a parabolic LFO.
pub struct Flanger {
    comb: alloc::boxed::Box<Comb>,
    lfo_sign: f32,
    pub base_time: f32,
    pub lfo_freq: f32,
    pub lfo_amount: f32,
    index: f32,
    pub lfo_reset_pos: f32,
    inc: f32,
    pub drywet: f32,
    sr: f32,
    pub sync: SyncTime,
}

impl Default for Flanger {
    fn default() -> Self {
        let mut comb = alloc::boxed::Box::new(Comb::default());
        comb.feedback = 0.6;
        comb.fb_low = -0.97;
        comb.fb_high = 0.97;
        Flanger {
            comb,
            lfo_sign: 1.0,
            base_time: 0.0105,
            lfo_freq: 0.2,
            lfo_amount: 0.3,
            index: 0.0,
            lfo_reset_pos: 0.0,
            inc: 0.0,
            drywet: 1.0,
            sr: 48_000.0,
            sync: SyncTime::default(),
        }
    }
}

impl Flanger {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.comb.set_sample_rate(sr);
        self.set_lfo_freq(self.lfo_freq);
    }
    pub fn set_lfo_freq(&mut self, f: f32) {
        self.inc = f / self.sr * 2.0;
        self.lfo_freq = f;
    }
    pub fn set_freq_bpm(&mut self, bpm: f32) {
        self.set_lfo_freq(bpm / self.sync.ratio() / 240.0);
    }
    pub fn set_feedback(&mut self, f: f32) {
        self.comb.feedback = f.clamp(-0.98, 0.98);
    }
    pub fn reset_lfo(&mut self) {
        self.index = self.lfo_reset_pos;
    }
    pub fn reset(&mut self) {
        self.comb.reset();
        self.reset_lfo();
    }
    pub fn tick(&mut self, x: f32, m: &ModFxMods) -> f32 {
        let mut inc = self.inc;
        if m.freq != 0.0 {
            inc *= libm::powf(4.0, m.freq * 2.0);
        }
        self.index += inc;
        while self.index > 1.0 {
            self.index -= 1.0;
            self.lfo_sign = -self.lfo_sign;
        }
        let lfo = parabola(self.index) * self.lfo_sign;
        let amt = (self.lfo_amount + m.amount).clamp(0.0, 1.0);
        self.comb.set_delay_time((self.base_time + lfo * amt * 0.0095) as f64);
        let dw = (self.drywet + m.drywet).clamp(0.0, 1.0);
        let fm = FilterMods { res: m.feedback, ..FilterMods::default() };
        dw * self.comb.tick(x, &fm) + (1.0 - dw) * x
    }
}

const PHASER_SPREAD: [f32; 12] = [-0.4, 0.0, 0.2, 0.4, -0.13, -0.34, -0.375, -0.23, 0.13, 0.36, -0.09, -0.29];

/// Odin `Phaser`: 12 allpasses per channel swept by a parabolic LFO, with feedback.
#[derive(Clone, Debug)]
pub struct Phaser {
    ap: [[Biquad; 12]; 2],
    sign: [f32; 2],
    pub lfo_freq: f32,
    pub amount: f32,
    index: [f32; 2],
    inc: f32,
    radius: f32,
    sr: f32,
    feedback: f32,
    store: [f32; 2],
    drywet: f32,
    pub base_freq: f32,
    pub sync: SyncTime,
}

impl Default for Phaser {
    fn default() -> Self {
        Phaser {
            ap: [[Biquad::default(); 12]; 2],
            sign: [1.0; 2],
            lfo_freq: 0.25,
            amount: 0.3,
            index: [0.0, 0.5],
            inc: 0.25,
            radius: 1.25, // Odin constructs with 1.32 but initializeModules sets 1.25
            sr: 48_000.0,
            feedback: 0.25 * 0.97,
            store: [0.0; 2],
            drywet: 0.5,
            base_freq: 4000.0,
            sync: SyncTime::default(),
        }
    }
}

impl Phaser {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.set_lfo_freq(self.lfo_freq);
        self.ap.iter_mut().flatten().for_each(|a| a.set_sample_rate(sr));
    }
    pub fn set_lfo_freq(&mut self, f: f32) {
        self.inc = 2.0 * f / self.sr;
        self.lfo_freq = f;
    }
    pub fn set_freq_bpm(&mut self, bpm: f32) {
        self.set_lfo_freq(bpm / self.sync.ratio() / 240.0);
    }
    pub fn set_feedback(&mut self, f: f32) {
        self.feedback = f * 0.97;
    }
    pub fn set_drywet(&mut self, d: f32) {
        self.drywet = d * 0.5;
    }
    pub fn reset_lfo(&mut self) {
        self.index = [0.0, 0.5];
    }
    pub fn reset(&mut self) {
        self.ap.iter_mut().flatten().for_each(|a| a.reset());
        self.index = [0.0, 0.0];
        self.store = [0.0; 2];
    }
    pub fn tick(&mut self, ch: usize, x: f32, m: &ModFxMods) -> f32 {
        let fb = (self.feedback + m.feedback).clamp(0.0, 0.97);
        let input = x + self.store[ch] * fb;
        let mut inc = self.inc;
        if m.freq != 0.0 {
            // Odin uses 4^mod on the left and 4^(2 mod) on the right.
            inc *= libm::powf(4.0, if ch == 0 { m.freq } else { m.freq * 2.0 });
        }
        self.index[ch] += inc;
        while self.index[ch] > 1.0 {
            self.index[ch] -= 1.0;
            self.sign[ch] = -self.sign[ch];
        }
        let lfo = parabola(self.index[ch]) * self.sign[ch];
        let amt = (self.amount + m.amount).clamp(0.0, 1.5);
        let base = (self.base_freq + m.base_freq * 2000.0).clamp(400.0, 8000.0);
        let f = base + lfo * amt * 4000.0;
        let r = self.radius;
        let aps = &mut self.ap[ch];
        for (a, s) in aps.iter_mut().zip(PHASER_SPREAD.iter()) {
            a.set_allpass(f * (1.0 + s), r);
        }
        // Odin's order: 3,2,1 then 6,5,4 then 9,8,7 then 12,11,10 (innermost first).
        let mut y = input as f64;
        for group in 0..4 {
            let b = group * 3;
            y = aps[b + 2].tick(y);
            y = aps[b + 1].tick(y);
            y = aps[b].tick(y);
        }
        let dw = (self.drywet + m.drywet * 0.5).clamp(0.0, 0.5);
        self.store[ch] = y as f32;
        (1.0 - dw) * x + dw * y as f32
    }
}

/// Odin `OversamplingDistortion` algorithms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DistAlgo {
    Clamp = 1,
    Fold = 2,
    Zero = 3,
    Sine = 4,
    Cube = 5,
}

#[derive(Clone, Debug)]
pub struct Distortion {
    pub algo: DistAlgo,
    last: f64,
    threshold: f32,
    threshold_smooth: f32,
    pub drywet: f32,
    aa: Butter10,
}

impl Default for Distortion {
    fn default() -> Self {
        Distortion { algo: DistAlgo::Clamp, last: 0.0, threshold: 0.343, threshold_smooth: 0.343, drywet: 1.0, aa: Butter10::default() }
    }
}

impl Distortion {
    pub fn set_threshold(&mut self, t: f32) {
        let t = 1.0 - t;
        self.threshold = t * t * t;
    }
    pub fn reset(&mut self) {
        self.aa.reset();
        self.threshold_smooth = self.threshold;
    }
    pub fn tick(&mut self, x: f64, threshold_mod: f32, drywet_mod: f32) -> f64 {
        let mut up = [0.666_666_66 * self.last + 0.333_333_33 * x, 0.333_333_33 * self.last + 0.666_666_66 * x, x];
        self.last = x;
        self.threshold_smooth = self.threshold_smooth * 0.998 + 0.002 * self.threshold;
        let mut th = ((self.threshold_smooth - threshold_mod) * 0.95 + 0.05).clamp(0.05, 1.0);
        let b = 0.0f64;
        match self.algo {
            DistAlgo::Clamp => {
                for u in &mut up {
                    if *u > b + th as f64 {
                        *u = b + th as f64;
                    } else if *u < b - th as f64 {
                        *u = b - th as f64;
                    }
                }
            }
            DistAlgo::Zero => {
                th = 0.5 + th * 0.5;
                for u in &mut up {
                    if u.abs() > th as f64 {
                        *u = 0.0;
                    }
                }
            }
            DistAlgo::Sine | DistAlgo::Cube => {
                if self.algo == DistAlgo::Sine {
                    for u in &mut up {
                        *u = libm::sin(*u);
                    }
                }
                // Odin's Sine case falls through into Cube.
                for u in &mut up {
                    *u = *u * *u * *u;
                }
            }
            DistAlgo::Fold => {
                let t = th as f64;
                for u in &mut up {
                    while u.abs() > t {
                        *u = if *u > t { 2.0 * t - *u } else { -2.0 * t - *u };
                    }
                }
            }
        }
        self.aa.tick(up[0]);
        self.aa.tick(up[1]);
        let y = self.aa.tick(up[2]);
        let dw = (self.drywet + drywet_mod).clamp(0.0, 1.0) as f64;
        match self.algo {
            DistAlgo::Clamp | DistAlgo::Fold | DistAlgo::Zero => y * dw / th as f64 + x * (1.0 - dw),
            _ => y * dw + x * (1.0 - dw),
        }
    }
}

/// Modulation inputs of a ring modulator used as a filter slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct RingMods {
    /// Exponential pitch mod (the filter-slot frequency destination), scaled by 24 semitones.
    pub freq: f32,
    pub amount: f32,
    pub env: f32,
    pub vel: f32,
    pub kbd: f32,
}

/// Odin `RingModulator`: a sine oscillator multiplied into the signal.
#[derive(Clone, Debug, Default)]
pub struct RingMod {
    pub base: OscBase,
    read: f64,
    pub amount: f32,
    pub kbd_amount: f32,
    pub midi_note: i32,
    pub env_value: f32,
    pub env_amount: f32,
    pub midi_velocity: i32,
    pub vel_amount: f32,
}

impl RingMod {
    pub fn new() -> Self {
        RingMod { amount: 1.0, ..Default::default() }
    }
    pub fn update(&mut self, freq: f32, m: &RingMods) {
        let b = &mut self.base;
        b.freq_glide_target = freq as f64;
        b.freq_base = freq as f64;
        let kbd = (self.kbd_amount + m.kbd).max(0.0);
        let vel = (self.vel_amount + m.vel).max(0.0);
        let mut f = b.freq_base
            * odin_pitch_shift(
                m.freq * OSC_EXP_MOD_RANGE
                    + kbd * self.midi_note as f32
                    + (self.env_value * (self.env_amount + m.env) + vel * self.midi_velocity as f32 / 127.0) * 48.0,
            );
        f += b.mod_freq_lin;
        b.freq_modded = f.clamp(-OSC_FO_MAX, OSC_FO_MAX);
        b.increment = b.freq_modded / b.sample_rate;
    }
    pub fn tick(&mut self, t: &Tables, x: f32, m: &RingMods) -> f32 {
        let table = t.get(0, 0);
        let ti = self.read as usize % WT_LEN;
        let frac = (self.read - ti as f64) as f32;
        let n = if ti + 1 >= WT_LEN { 0 } else { ti + 1 };
        let osc = frac * (table[n] - table[ti]) + table[ti];
        self.read += WT_LEN as f64 * self.base.increment;
        while self.read >= WT_LEN as f64 {
            self.read -= WT_LEN as f64;
        }
        while self.read < 0.0 {
            self.read += WT_LEN as f64;
        }
        let a = (self.amount + m.amount).clamp(0.0, 1.0);
        x * (osc * a + (1.0 - a))
    }
}

// ---------------------------------------------------------------------------
// zita-rev1 (Fons Adriaensen, GPL-3.0-or-later) as used in Odin 2.
// ---------------------------------------------------------------------------

struct Diff1 {
    line: Vec<f32>,
    i: usize,
    c: f32,
}

impl Diff1 {
    fn new(size: usize, c: f32) -> Self {
        Diff1 { line: vec![0.0; size.max(1)], i: 0, c }
    }
    #[inline]
    fn process(&mut self, mut x: f32) -> f32 {
        let z = self.line[self.i];
        x -= self.c * z;
        self.line[self.i] = x;
        self.i += 1;
        if self.i == self.line.len() {
            self.i = 0;
        }
        z + self.c * x
    }
}

#[derive(Default, Clone, Copy)]
struct Filt1 {
    gmf: f32,
    glo: f32,
    wlo: f32,
    whi: f32,
    slo: f32,
    shi: f32,
}

impl Filt1 {
    fn set_params(&mut self, del: f32, tmf: f32, tlo: f32, wlo: f32, thi: f32, chi: f32) {
        self.gmf = libm::powf(0.001, del / tmf);
        self.glo = libm::powf(0.001, del / tlo) / self.gmf - 1.0;
        self.wlo = wlo;
        let g = libm::powf(0.001, del / thi) / self.gmf;
        let t = (1.0 - g * g) / (2.0 * g * g * chi);
        self.whi = (libm::sqrtf(1.0 + 4.0 * t) - 1.0) / (2.0 * t);
    }
    #[inline]
    fn process(&mut self, mut x: f32) -> f32 {
        self.slo += self.wlo * (x - self.slo) + 1e-10;
        x += self.glo * self.slo;
        self.shi += self.whi * (x - self.shi);
        self.gmf * self.shi
    }
}

struct RevDelay {
    line: Vec<f32>,
    i: usize,
}

impl RevDelay {
    fn new(size: usize) -> Self {
        RevDelay { line: vec![0.0; size.max(1)], i: 0 }
    }
    #[inline]
    fn read(&self) -> f32 {
        self.line[self.i]
    }
    #[inline]
    fn write(&mut self, x: f32) {
        self.line[self.i] = x;
        self.i += 1;
        if self.i == self.line.len() {
            self.i = 0;
        }
    }
}

struct VDelay {
    line: Vec<f32>,
    ir: usize,
    iw: usize,
}

impl VDelay {
    fn new(size: usize) -> Self {
        VDelay { line: vec![0.0; size.max(1)], ir: 0, iw: 0 }
    }
    fn set_delay(&mut self, del: i64) {
        let size = self.line.len() as i64;
        let mut ir = self.iw as i64 - del;
        if ir < 0 {
            ir += size;
        }
        self.ir = ir.clamp(0, size - 1) as usize;
    }
    #[inline]
    fn read(&mut self) -> f32 {
        let x = self.line[self.ir];
        self.ir += 1;
        if self.ir == self.line.len() {
            self.ir = 0;
        }
        x
    }
    #[inline]
    fn write(&mut self, x: f32) {
        self.line[self.iw] = x;
        self.iw += 1;
        if self.iw == self.line.len() {
            self.iw = 0;
        }
    }
}

const TDIFF1: [f32; 8] = [20346e-6, 24421e-6, 31604e-6, 27333e-6, 22904e-6, 29291e-6, 13458e-6, 19123e-6];
const TDELAY: [f32; 8] = [153129e-6, 210389e-6, 127837e-6, 256891e-6, 174713e-6, 192303e-6, 125000e-6, 219991e-6];

/// zita-rev1 feedback delay network reverb with a parametric EQ on the wet signal.
pub struct ZitaReverb {
    fs: f32,
    vd0: VDelay,
    vd1: VDelay,
    diff: Vec<Diff1>,
    filt: [Filt1; 8],
    delay: Vec<RevDelay>,
    ipdel: f32,
    xover: f32,
    rtlow: f32,
    rtmid: f32,
    fdamp: f32,
    opmix: f32,
    g0: f32,
    g1: f32,
    eq: [Biquad; 2],
    eq_freq: f32,
    eq_q: f32,
    eq_gain: f32,
}

impl ZitaReverb {
    pub fn new(fs: f32) -> Self {
        let mut diff = Vec::with_capacity(8);
        let mut delay = Vec::with_capacity(8);
        for i in 0..8 {
            let k1 = libm::floorf(TDIFF1[i] * fs + 0.5) as usize;
            let k2 = libm::floorf(TDELAY[i] * fs + 0.5) as usize;
            diff.push(Diff1::new(k1, if i & 1 == 1 { -0.6 } else { 0.6 }));
            delay.push(RevDelay::new(k2 - k1));
        }
        let mut z = ZitaReverb {
            fs,
            vd0: VDelay::new((0.1 * fs) as usize),
            vd1: VDelay::new((0.1 * fs) as usize),
            diff,
            filt: [Filt1::default(); 8],
            delay,
            ipdel: 0.04,
            xover: 200.0,
            rtlow: 3.0,
            rtmid: 2.0,
            fdamp: 3e3,
            opmix: 0.25,
            g0: 0.0,
            g1: 0.0,
            eq: [Biquad::default(); 2],
            eq_freq: 1000.0,
            eq_q: 0.9,
            eq_gain: 0.0,
        };
        for e in &mut z.eq {
            e.set_sample_rate(fs);
        }
        z.prepare(true, true, true);
        z.update_eq();
        z
    }
    fn update_eq(&mut self) {
        let (f, q, g) = (self.eq_freq, self.eq_q, self.eq_gain);
        for e in &mut self.eq {
            e.set_peak(f, q, g);
        }
    }
    fn prepare(&mut self, a: bool, b: bool, c: bool) {
        if a {
            let k = libm::floorf((self.ipdel - 0.020) * self.fs + 0.5) as i64;
            self.vd0.set_delay(k);
            self.vd1.set_delay(k);
        }
        if b {
            let wlo = 6.2832 * self.xover / self.fs;
            let chi = if self.fdamp > 0.49 * self.fs { 2.0 } else { 1.0 - libm::cosf(6.2832 * self.fdamp / self.fs) };
            for i in 0..8 {
                self.filt[i].set_params(TDELAY[i], self.rtmid, self.rtlow, wlo, 0.5 * self.rtmid, chi);
            }
        }
        if c {
            self.g0 = (1.0 - self.opmix) * (1.0 - self.opmix);
            self.g1 = 1.0 - self.g0;
        }
    }
    pub fn set_delay(&mut self, v: f32) {
        self.ipdel = v;
        self.prepare(true, false, false);
    }
    pub fn set_xover(&mut self, v: f32) {
        self.xover = v;
        self.prepare(false, true, false);
    }
    /// Odin marks only the mix dirty here, so low RT changes wait for the next mid/damp change.
    pub fn set_rtlow(&mut self, v: f32) {
        self.rtlow = v;
        self.prepare(false, false, true);
    }
    pub fn set_rtmid(&mut self, v: f32) {
        self.rtmid = v;
        self.prepare(false, true, true);
    }
    pub fn set_fdamp(&mut self, v: f32) {
        self.fdamp = v;
        self.prepare(false, true, false);
    }
    pub fn set_opmix(&mut self, v: f32) {
        self.opmix = v;
        self.prepare(false, false, true);
    }
    pub fn set_eq_gain(&mut self, g: f32) {
        self.eq_gain = g;
        self.update_eq();
    }
    pub fn set_eq_freq(&mut self, f: f32) {
        self.eq_freq = f;
        self.update_eq();
    }
    pub fn reset(&mut self) {
        self.vd0.line.fill(0.0);
        self.vd1.line.fill(0.0);
        for d in &mut self.diff {
            d.line.fill(0.0);
            d.i = 0;
        }
        for f in &mut self.filt {
            f.slo = 0.0;
            f.shi = 0.0;
        }
        for d in &mut self.delay {
            d.line.fill(0.0);
            d.i = 0;
        }
    }
    pub fn process(&mut self, io: &mut [f32; 2]) {
        let g = 0.353_55f32;
        self.vd0.write(io[0]);
        self.vd1.write(io[1]);
        let mut x = [0.0f32; 8];
        let t = 0.3 * self.vd0.read();
        x[0] = self.diff[0].process(self.delay[0].read() + t);
        x[1] = self.diff[1].process(self.delay[1].read() + t);
        x[2] = self.diff[2].process(self.delay[2].read() - t);
        x[3] = self.diff[3].process(self.delay[3].read() - t);
        let t = 0.3 * self.vd1.read();
        x[4] = self.diff[4].process(self.delay[4].read() + t);
        x[5] = self.diff[5].process(self.delay[5].read() + t);
        x[6] = self.diff[6].process(self.delay[6].read() - t);
        x[7] = self.diff[7].process(self.delay[7].read() - t);
        for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
            let t = x[a] - x[b];
            x[a] += x[b];
            x[b] = t;
        }
        let mut out = [self.g1 * (x[1] + x[2]), self.g1 * (x[1] - x[2])];
        for i in 0..8 {
            let v = self.filt[i].process(g * x[i]);
            self.delay[i].write(v);
        }
        out[0] = self.eq[0].tick(out[0] as f64) as f32;
        out[1] = self.eq[1].tick(out[1] as f64) as f32;
        io[0] = out[0] + self.g0 * io[0];
        io[1] = out[1] + self.g0 * io[1];
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn delay_wrap_interpolates_across_the_ring() {
        let buf = [1., 0., -1., 0.];
        assert_eq!(super::read_lin(&buf, -0.5), 0.5);
        assert_eq!(super::read_lin(&buf, -0.5), super::read_lin(&buf, 3.5));
        assert!((super::read_wrap(&buf, -0.5) - 0.625).abs() < 1e-6);
    }

    use super::*;

    #[test]
    fn reverb_tail_decays() {
        let mut z = ZitaReverb::new(48_000.0);
        z.set_opmix(1.0);
        let mut io = [1.0f32, 1.0];
        z.process(&mut io);
        let mut late = 0.0f32;
        for i in 0..48_000 * 6 {
            let mut io = [0.0f32; 2];
            z.process(&mut io);
            if i > 48_000 * 5 {
                late = late.max(io[0].abs());
            }
            assert!(io[0].is_finite());
        }
        assert!(late < 1e-3, "late {late}");
    }

    #[test]
    fn delay_echoes_after_its_time() {
        let mut d = Delay::default();
        d.set_sample_rate(48_000.0);
        d.time_control = 0.1;
        d.reset();
        d.dry = 0.0;
        d.wet = 1.0;
        d.hp_freq = 20.0;
        let m = DelayMods::default();
        let mut peak_at = 0;
        let mut peak = 0.0;
        for i in 0..10_000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let (l, _) = d.tick(x, x, &m);
            if l.abs() > peak {
                peak = l.abs();
                peak_at = i;
            }
        }
        assert!((4_790..4_810).contains(&peak_at), "peak at {peak_at}");
    }
}
