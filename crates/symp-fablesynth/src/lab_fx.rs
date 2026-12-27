// SPDX-License-Identifier: GPL-3.0-only
//! LAB FX: CRUSH -> RESO -> SHIFT -> SPRAY -> GLITCH.
//! Rust port of `LabFx.h`.

use std::f64::consts::{PI, SQRT_2};

use crate::filter::flush_denormal;
use crate::fx::AdaaTanh;

#[inline]
fn flush_denormal_f32(x: f32) -> f32 {
    if x.abs() < 1.0e-24 { 0.0 } else { x }
}

#[derive(Clone, Copy, Debug)]
pub struct LabSettings {
    pub crush_on: bool,
    pub crush_bits: f32,
    pub crush_rate: f32,
    pub crush_chaos: f32,
    pub crush_mix: f32,
    pub reso_on: bool,
    pub reso_note: f32,
    pub reso_chord: i32,
    pub reso_decay: f32,
    pub reso_mix: f32,
    pub shift_on: bool,
    pub shift_hz: f32,
    pub shift_fb: f32,
    pub shift_spread: f32,
    pub shift_mix: f32,
    pub spray_on: bool,
    pub spray_pitch: f32,
    pub spray_density: f32,
    pub spray_scatter: f32,
    pub spray_mix: f32,
    pub glitch_on: bool,
    pub glitch_div: i32,
    pub glitch_chance: f32,
    pub glitch_drift: f32,
    pub glitch_mix: f32,
}

impl Default for LabSettings {
    fn default() -> Self {
        Self {
            crush_on: false,
            crush_bits: 6.0,
            crush_rate: 6000.0,
            crush_chaos: 0.2,
            crush_mix: 1.0,
            reso_on: false,
            reso_note: 48.0,
            reso_chord: 2,
            reso_decay: 0.7,
            reso_mix: 0.5,
            shift_on: false,
            shift_hz: 60.0,
            shift_fb: 0.5,
            shift_spread: 0.5,
            shift_mix: 0.5,
            spray_on: false,
            spray_pitch: 12.0,
            spray_density: 12.0,
            spray_scatter: 0.4,
            spray_mix: 0.45,
            glitch_on: false,
            glitch_div: 2,
            glitch_chance: 0.35,
            glitch_drift: 0.0,
            glitch_mix: 1.0,
        }
    }
}

const RESO_CHORDS: [[i32; 4]; 6] = [
    [0, 12, 24, 36],
    [0, 7, 12, 19],
    [0, 3, 7, 10],
    [0, 4, 7, 14],
    [0, 5, 7, 12],
    [0, 6, 12, 18],
];

#[inline]
fn glitch_beats(div: i32) -> f64 {
    const BEATS: [f64; 5] = [1.0, 0.5, 0.25, 0.125, 0.0625];
    BEATS[div.clamp(0, 4) as usize]
}

#[derive(Clone, Copy, Debug)]
struct LabRng {
    s: u32,
}

impl Default for LabRng {
    fn default() -> Self {
        Self { s: 0x9e3779b9 }
    }
}

impl LabRng {
    #[inline]
    fn uni(&mut self) -> f64 {
        self.s ^= self.s << 13;
        self.s ^= self.s >> 17;
        self.s ^= self.s << 5;
        ((self.s >> 8) as f64) * (1.0 / 16_777_216.0)
    }

    #[inline]
    fn bi(&mut self) -> f64 {
        self.uni() * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    cur: f64,
    target: f64,
    coef: f64,
}

impl Glide {
    #[inline]
    fn next(&mut self) -> f64 {
        self.cur += (self.target - self.cur) * self.coef;
        self.cur
    }

    fn snap(&mut self) {
        self.cur = self.target;
    }
}

#[derive(Clone, Copy, Debug)]
struct LabBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for LabBiquad {
    fn default() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }
}

impl LabBiquad {
    fn set(&mut self, high: bool, hz: f64, q: f64, sr: f64) {
        let fc = hz.clamp(5.0, 0.49 * sr);
        let w = 2.0 * PI * fc / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        let k = if high { (1.0 + c) * 0.5 } else { (1.0 - c) * 0.5 };
        self.b0 = k / a0;
        self.b1 = (if high { -2.0 * k } else { 2.0 * k }) / a0;
        self.b2 = k / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Butter8 {
    s: [LabBiquad; 4],
}

impl Butter8 {
    fn set(&mut self, high: bool, hz: f64, sr: f64) {
        const Q: [f64; 4] = [
            0.5097955791041592,
            0.6013448869350453,
            0.8999762231364156,
            2.5629154477415055,
        ];
        for i in 0..4 {
            self.s[i].set(high, hz, Q[i], sr);
        }
    }

    #[inline]
    fn process(&mut self, mut x: f64) -> f64 {
        for b in &mut self.s {
            x = b.process(x);
        }
        x
    }

    fn reset(&mut self) {
        for b in &mut self.s {
            b.reset();
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Ring {
    b: Vec<f32>,
    mask: i64,
    w: i64,
}

impl Ring {
    fn prepare(&mut self, min_size: usize) {
        let mut n = 1usize;
        while n < min_size {
            n <<= 1;
        }
        self.b.resize(n, 0.0);
        self.mask = (n - 1) as i64;
        self.w = 0;
    }

    fn clear(&mut self) {
        self.b.fill(0.0);
        self.w = 0;
    }

    #[inline]
    fn write(&mut self, x: f64) {
        let idx = (self.w & self.mask) as usize;
        self.b[idx] = flush_denormal_f32(x as f32);
        self.w += 1;
    }

    #[inline]
    fn at(&self, i: i64) -> f64 {
        self.b[(i & self.mask) as usize] as f64
    }

    #[inline]
    fn hermite(&self, p: f64) -> f64 {
        let fl = p.floor();
        let i = fl as i64;
        let t = p - fl;
        let y0 = self.at(i - 1);
        let y1 = self.at(i);
        let y2 = self.at(i + 1);
        let y3 = self.at(i + 2);
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }
}

#[derive(Clone, Debug, Default)]
struct SincTable {
    h: Vec<f64>,
}

impl SincTable {
    const HALF: usize = 8;
    const RES: usize = 512;

    fn bessel0(x: f64) -> f64 {
        let mut sum = 1.0;
        let mut term = 1.0;
        for k in 1..50 {
            let d = x / (2.0 * (k as f64));
            term *= d * d;
            sum += term;
            if term < 1e-15 * sum {
                break;
            }
        }
        sum
    }

    fn build(&mut self) {
        let beta = 7.5;
        let norm = Self::bessel0(beta);
        let n = Self::HALF * Self::RES;
        self.h.resize(n + 2, 0.0);
        for i in 0..=n {
            let x = (i as f64) / (Self::RES as f64);
            let r = x / (Self::HALF as f64);
            let sinc = if i == 0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            self.h[i] = sinc * Self::bessel0(beta * (1.0 - r * r).max(0.0).sqrt()) / norm;
        }
    }

    #[inline]
    fn tap(&self, x: f64) -> f64 {
        let ax = x.abs() * (Self::RES as f64);
        let i = ax as usize;
        if i >= Self::HALF * Self::RES {
            return 0.0;
        }
        self.h[i] + (ax - (i as f64)) * (self.h[i + 1] - self.h[i])
    }

    #[inline]
    fn read(&self, r: &Ring, p: f64, fc: f64) -> f64 {
        let half = ((Self::HALF as f64) / fc).ceil() as i64;
        let fl = p.floor();
        let i0 = fl as i64;
        let frac = p - fl;
        let mut sum = 0.0;
        for k in (1 - half)..=half {
            sum += self.tap(((k as f64) - frac) * fc) * r.at(i0 + k);
        }
        sum * fc
    }
}

fn comb_delay(hz: f64, sr: f64, damp: f64) -> f64 {
    let w = 2.0 * PI * hz / sr;
    let b = 1.0 - damp;
    let tau_lp = (b * w.sin()).atan2(1.0 - b * w.cos()) / w + 0.5;
    let mut d = sr / hz - tau_lp;
    for _ in 0..4 {
        let t = d.ceil() - d;
        let c = [
            -0.5 * t + t * t - 0.5 * t * t * t,
            1.0 - 2.5 * t * t + 1.5 * t * t * t,
            0.5 * t + 2.0 * t * t - 1.5 * t * t * t,
            -0.5 * t * t + 0.5 * t * t * t,
        ];
        let mut re = 0.0;
        let mut im = 0.0;
        for (idx, &ck) in c.iter().enumerate() {
            let k = (idx as isize) - 1;
            let ph = -w * (t - (k as f64));
            re += ck * ph.cos();
            im += ck * ph.sin();
        }
        d = sr / hz - tau_lp + im.atan2(re) / w;
    }
    d
}

#[derive(Clone, Copy, Debug, Default)]
struct Hilbert {
    xa: [[f64; 2]; 4],
    ya: [[f64; 2]; 4],
    xb: [[f64; 2]; 4],
    yb: [[f64; 2]; 4],
    delayed: f64,
}

impl Hilbert {
    const KA: [f64; 4] = [
        0.6923878 * 0.6923878,
        0.9360654322959 * 0.9360654322959,
        0.9882295226860 * 0.9882295226860,
        0.9987488452737 * 0.9987488452737,
    ];
    const KB: [f64; 4] = [
        0.4021921162426 * 0.4021921162426,
        0.8561710882420 * 0.8561710882420,
        0.9722909545651 * 0.9722909545651,
        0.9952884791278 * 0.9952884791278,
    ];

    fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn chain(k: &[f64; 4], xs: &mut [[f64; 2]; 4], ys: &mut [[f64; 2]; 4], mut x: f64) -> f64 {
        for i in 0..4 {
            let y = flush_denormal(k[i] * (x + ys[i][1]) - xs[i][1]);
            xs[i][1] = xs[i][0];
            xs[i][0] = flush_denormal(x);
            ys[i][1] = ys[i][0];
            ys[i][0] = y;
            x = y;
        }
        x
    }

    #[inline]
    fn process(&mut self, x: f64) -> (f64, f64) {
        let re = self.delayed;
        self.delayed = Self::chain(&Self::KA, &mut self.xa, &mut self.ya, x);
        let im = Self::chain(&Self::KB, &mut self.xb, &mut self.yb, x);
        (re, im)
    }
}

#[derive(Clone, Copy, Debug)]
struct Wet {
    cur: f64,
    target: f64,
    coef: f64,
    cleared: bool,
}

impl Default for Wet {
    fn default() -> Self {
        Self { cur: 0.0, target: 0.0, coef: 0.001, cleared: true }
    }
}

impl Wet {
    #[inline]
    fn live(&self) -> bool {
        self.target > 0.0 || self.cur > 1.0e-5
    }
}

#[derive(Clone, Debug, Default)]
struct Comb {
    ring: Ring,
    sat: AdaaTanh,
    lp: f64,
    d: f64,
    target: f64,
}

#[derive(Clone, Debug)]
struct ShiftChannel {
    ring: Ring,
    hilbert: Hilbert,
    lp: LabBiquad,
    // use Butter8 for bandlimit
    lp8: Butter8,
    hp8: Butter8,
    sat: AdaaTanh,
    phase: f64,
    dc_x: f64,
    dc_y: f64,
    hz: f64,
}

impl Default for ShiftChannel {
    fn default() -> Self {
        Self {
            ring: Ring::default(),
            hilbert: Hilbert::default(),
            lp: LabBiquad::default(),
            lp8: Butter8::default(),
            hp8: Butter8::default(),
            sat: AdaaTanh::default(),
            phase: 0.0,
            dc_x: 0.0,
            dc_y: 0.0,
            hz: 1e9,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    on: bool,
    pos: f64,
    inc: f64,
    gl: f64,
    gr: f64,
    len: i32,
    age: i32,
}

#[derive(Clone, Copy, Debug)]
struct Head {
    live: bool,
    pos: f64,
    rate: f64,
}

impl Default for Head {
    fn default() -> Self {
        Self { live: true, pos: 0.0, rate: 1.0 }
    }
}

pub struct LabFx {
    sr: f64,
    bpm: f64,
    beat: f64,
    patch_bpm: f64,
    dc_coef: f64,
    fade: f64,
    gate_step: f64,
    reso_delay_coef: f64,
    reso_damp: f64,
    settings: LabSettings,
    rng: LabRng,
    sinc: SincTable,

    crush_wet: Wet,
    reso_wet: Wet,
    shift_wet: Wet,
    spray_wet: Wet,
    glitch_wet: Wet,

    crush_bits: Glide,
    crush_rate: Glide,
    crush_phase: f64,
    crush_l: f64,
    crush_r: f64,
    crush_prev_l: f64,
    crush_prev_r: f64,

    combs: [Comb; 4],
    reso_fb: Glide,

    shift: [ShiftChannel; 2],
    shift_hz: Glide,
    shift_fb: Glide,
    shift_spread: Glide,
    shift_delay: f64,
    shift_tick: i32,

    spray: Ring,
    spray_lp: Butter8,
    grains: [Grain; 24],
    spray_cut_log: Glide,
    spray_ratio: f64,
    spray_interval: f64,
    spray_len: f64,
    spray_countdown: f64,
    spray_norm: f64,
    spray_cut: f64,
    spray_tick: i32,
    spray_cut_primed: bool,

    glitch: [Ring; 2],
    head: Head,
    tail: Head,
    xfade: i32,
    glitch_slice: f64,
    glitch_start: f64,
    glitch_pos: f64,
    glitch_gate: f64,
    glitch_period: i64,
    glitch_repeat: i32,
    glitch_active: bool,
}

impl Default for LabFx {
    fn default() -> Self {
        Self::new(48000.0)
    }
}

impl LabFx {
    const COEF_CHUNK: i32 = 32;
    const DAMP48: f64 = 0.65;

    pub fn new(sr: f64) -> Self {
        let mut s = Self {
            sr: 48000.0,
            bpm: 120.0,
            beat: 0.0,
            patch_bpm: 120.0,
            dc_coef: 0.997,
            fade: 96.0,
            gate_step: 0.003,
            reso_delay_coef: 0.0015,
            reso_damp: 0.65,
            settings: LabSettings::default(),
            rng: LabRng::default(),
            sinc: SincTable::default(),
            crush_wet: Wet::default(),
            reso_wet: Wet::default(),
            shift_wet: Wet::default(),
            spray_wet: Wet::default(),
            glitch_wet: Wet::default(),
            crush_bits: Glide::default(),
            crush_rate: Glide::default(),
            crush_phase: 1.0,
            crush_l: 0.0,
            crush_r: 0.0,
            crush_prev_l: 0.0,
            crush_prev_r: 0.0,
            combs: std::array::from_fn(|_| Comb::default()),
            reso_fb: Glide::default(),
            shift: std::array::from_fn(|_| ShiftChannel::default()),
            shift_hz: Glide::default(),
            shift_fb: Glide::default(),
            shift_spread: Glide::default(),
            shift_delay: 6000.0,
            shift_tick: 0,
            spray: Ring::default(),
            spray_lp: Butter8::default(),
            grains: [Grain::default(); 24],
            spray_cut_log: Glide::default(),
            spray_ratio: 2.0,
            spray_interval: 4000.0,
            spray_len: 4000.0,
            spray_countdown: 0.0,
            spray_norm: 1.0,
            spray_cut: -1.0,
            spray_tick: 0,
            spray_cut_primed: false,
            glitch: std::array::from_fn(|_| Ring::default()),
            head: Head::default(),
            tail: Head::default(),
            xfade: 0,
            glitch_slice: 1000.0,
            glitch_start: 0.0,
            glitch_pos: 0.0,
            glitch_gate: 0.0,
            glitch_period: -1,
            glitch_repeat: 0,
            glitch_active: false,
        };
        s.prepare(sr);
        s
    }

    pub fn prepare(&mut self, sr: f64) {
        self.sr = sr;
        let glide = 1.0 - (-1.0 / (0.02 * sr)).exp();
        for w in [
            &mut self.crush_wet,
            &mut self.reso_wet,
            &mut self.shift_wet,
            &mut self.spray_wet,
            &mut self.glitch_wet,
        ] {
            w.coef = glide;
        }
        for g in [
            &mut self.crush_bits,
            &mut self.crush_rate,
            &mut self.reso_fb,
            &mut self.shift_hz,
            &mut self.shift_fb,
            &mut self.shift_spread,
            &mut self.spray_cut_log,
        ] {
            g.coef = glide;
        }
        self.reso_delay_coef = 1.0 - (-1.0 / (0.0139 * sr)).exp();
        self.reso_damp = 1.0 - (1.0 - Self::DAMP48).powf(48000.0 / sr);
        self.sinc.build();
        for c in &mut self.combs {
            c.ring.prepare((sr / 30.0) as usize + 8);
        }
        for s in &mut self.shift {
            s.ring.prepare((sr * 0.4) as usize + 8);
        }
        self.spray.prepare((sr * 2.5) as usize);
        for g in &mut self.glitch {
            g.prepare((sr * 4.0) as usize);
        }
        self.dc_coef = (-2.0 * PI * 20.0 / sr).exp();
        self.fade = (0.002 * sr).round().max(8.0);
        self.gate_step = 1.0 / (0.006 * sr);
        self.spray_cut = -1.0;
        self.spray_cut_primed = false;
        self.set_params(self.settings, self.patch_bpm);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.crush_wet.cur = 0.0;
        self.crush_wet.cleared = true;
        self.reso_wet.cur = 0.0;
        self.reso_wet.cleared = true;
        self.shift_wet.cur = 0.0;
        self.shift_wet.cleared = true;
        self.spray_wet.cur = 0.0;
        self.spray_wet.cleared = true;
        self.glitch_wet.cur = 0.0;
        self.glitch_wet.cleared = true;
        self.clear_crush();
        self.clear_reso();
        self.clear_shift();
        self.clear_spray();
        self.clear_glitch();
        self.beat = 0.0;
        self.crush_bits.snap();
        self.crush_rate.snap();
        self.reso_fb.snap();
        self.shift_hz.snap();
        self.shift_fb.snap();
        self.shift_spread.snap();
        self.spray_cut_log.snap();
        for c in &mut self.combs {
            c.d = c.target;
        }
        self.spray_cut = self.spray_cut_log.cur.exp2();
        self.spray_lp.set(false, self.spray_cut, self.sr);
    }

    pub fn set_params(&mut self, s: LabSettings, bpm: f64) {
        self.settings = s;
        self.patch_bpm = bpm;
        self.bpm = if bpm.is_finite() && bpm > 1.0 { bpm } else { 120.0 }.clamp(40.0, 300.0);

        self.crush_wet.target = if s.crush_on { (s.crush_mix as f64).clamp(0.0, 1.0) } else { 0.0 };
        self.reso_wet.target = if s.reso_on { (s.reso_mix as f64).clamp(0.0, 1.0) } else { 0.0 };
        self.shift_wet.target = if s.shift_on { (s.shift_mix as f64).clamp(0.0, 1.0) } else { 0.0 };
        self.spray_wet.target = if s.spray_on { (s.spray_mix as f64).clamp(0.0, 1.0) } else { 0.0 };
        self.glitch_wet.target = if s.glitch_on { (s.glitch_mix as f64).clamp(0.0, 1.0) } else { 0.0 };

        self.crush_bits.target = (s.crush_bits as f64).clamp(1.0, 16.0);
        self.crush_rate.target = (s.crush_rate as f64).clamp(50.0, self.sr);

        let chord = &RESO_CHORDS[s.reso_chord.clamp(0, 5) as usize];
        let max_delay = (self.combs[0].ring.b.len() as f64) - 8.0;
        for (i, c) in self.combs.iter_mut().enumerate() {
            let hz = 440.0 * (((s.reso_note as f64).clamp(24.0, 84.0) + (chord[i] as f64) - 69.0) / 12.0).exp2();
            c.target = comb_delay(hz, self.sr, self.reso_damp).clamp(4.0, max_delay.max(4.0));
        }
        self.reso_fb.target = 0.6 + 0.395 * (s.reso_decay as f64).clamp(0.0, 1.0);

        self.shift_hz.target = (s.shift_hz as f64).clamp(-1000.0, 1000.0);
        self.shift_fb.target = (s.shift_fb as f64).clamp(0.0, 0.9);
        self.shift_spread.target = (s.shift_spread as f64).clamp(0.0, 1.0);
        self.shift_delay = (15.0 / self.bpm * self.sr).min(((self.shift[0].ring.b.len() as f64) - 8.0).max(8.0));

        self.spray_ratio = ((s.spray_pitch as f64).clamp(-24.0, 24.0) / 12.0).exp2();
        let density = (s.spray_density as f64).clamp(1.0, 40.0);
        self.spray_interval = self.sr / density;
        self.spray_len = (3.0 / density).clamp(0.04, 0.3) * self.sr;
        self.spray_norm = 1.0 / (density * self.spray_len / self.sr).max(1.0).sqrt();
        let max_ratio = self.spray_ratio * ((s.spray_scatter as f64).clamp(0.0, 1.0) * 0.3 / 12.0).exp2();
        let cut = ((0.45 / max_ratio).min(0.45) * self.sr).clamp(5.0, 0.49 * self.sr);
        self.spray_cut_log.target = cut.log2();
        if !self.spray_cut_primed {
            self.spray_cut_log.snap();
            self.spray_cut = cut;
            self.spray_lp.set(false, cut, self.sr);
            self.spray_cut_primed = true;
        }
    }

    pub fn advance_clock(&mut self, samples: f64) {
        self.beat += self.bpm / 60.0 / self.sr * samples;
    }

    pub fn active(&self) -> bool {
        self.crush_wet.live()
            || !self.crush_wet.cleared
            || self.reso_wet.live()
            || !self.reso_wet.cleared
            || self.shift_wet.live()
            || !self.shift_wet.cleared
            || self.spray_wet.live()
            || !self.spray_wet.cleared
            || self.glitch_wet.live()
            || !self.glitch_wet.cleared
    }

    #[inline]
    pub fn process_sample(&mut self, l: &mut f32, r: &mut f32) {
        let mut x = *l as f64;
        let mut y = *r as f64;

        if self.crush_wet.live() {
            self.crush_wet.cleared = false;
            self.crush_wet.cur += (self.crush_wet.target - self.crush_wet.cur) * self.crush_wet.coef;
            let (mut wl, mut wr) = (x, y);
            self.crush(&mut wl, &mut wr);
            x += self.crush_wet.cur * (wl - x);
            y += self.crush_wet.cur * (wr - y);
        } else if !self.crush_wet.cleared {
            self.crush_wet.cur = 0.0;
            self.crush_wet.cleared = true;
            self.clear_crush();
        }

        if self.reso_wet.live() {
            self.reso_wet.cleared = false;
            self.reso_wet.cur += (self.reso_wet.target - self.reso_wet.cur) * self.reso_wet.coef;
            let (mut wl, mut wr) = (x, y);
            self.reso(&mut wl, &mut wr);
            x += self.reso_wet.cur * (wl - x);
            y += self.reso_wet.cur * (wr - y);
        } else if !self.reso_wet.cleared {
            self.reso_wet.cur = 0.0;
            self.reso_wet.cleared = true;
            self.clear_reso();
        }

        if self.shift_wet.live() {
            self.shift_wet.cleared = false;
            self.shift_wet.cur += (self.shift_wet.target - self.shift_wet.cur) * self.shift_wet.coef;
            let (mut wl, mut wr) = (x, y);
            self.shift_proc(&mut wl, &mut wr);
            x += self.shift_wet.cur * (wl - x);
            y += self.shift_wet.cur * (wr - y);
        } else if !self.shift_wet.cleared {
            self.shift_wet.cur = 0.0;
            self.shift_wet.cleared = true;
            self.clear_shift();
        }

        if self.spray_wet.live() {
            self.spray_wet.cleared = false;
            self.spray_wet.cur += (self.spray_wet.target - self.spray_wet.cur) * self.spray_wet.coef;
            let (mut wl, mut wr) = (x, y);
            self.spray_proc(&mut wl, &mut wr);
            x += self.spray_wet.cur * (wl - x);
            y += self.spray_wet.cur * (wr - y);
        } else if !self.spray_wet.cleared {
            self.spray_wet.cur = 0.0;
            self.spray_wet.cleared = true;
            self.clear_spray();
        }

        if self.glitch_wet.live() {
            self.glitch_wet.cleared = false;
            self.glitch_wet.cur += (self.glitch_wet.target - self.glitch_wet.cur) * self.glitch_wet.coef;
            let (mut wl, mut wr) = (x, y);
            self.glitch_proc(&mut wl, &mut wr);
            x += self.glitch_wet.cur * (wl - x);
            y += self.glitch_wet.cur * (wr - y);
        } else if !self.glitch_wet.cleared {
            self.glitch_wet.cur = 0.0;
            self.glitch_wet.cleared = true;
            self.clear_glitch();
        }

        self.beat += self.bpm / 60.0 / self.sr;
        *l = x as f32;
        *r = y as f32;
    }

    fn quantize(&mut self, x: f64, steps: f64) -> f64 {
        let mut y = (x * steps).round() / steps;
        let chaos = self.settings.crush_chaos as f64;
        if chaos > 0.0 && self.rng.uni() < chaos * 0.15 {
            y += if self.rng.uni() < 0.5 { -1.0 } else { 1.0 } / steps;
        }
        y.clamp(-1.0, 1.0)
    }

    fn crush(&mut self, l: &mut f64, r: &mut f64) {
        let bits = self.crush_bits.next();
        let inc = self.crush_rate.next() / self.sr;
        let mut out_l = self.crush_l;
        let mut out_r = self.crush_r;
        self.crush_phase += inc;
        if self.crush_phase >= 1.0 {
            self.crush_phase -= 1.0;
            let ago = (self.crush_phase / inc).min(1.0);
            let steps = (bits - 1.0).exp2();
            let new_l = self.quantize(*l + ago * (self.crush_prev_l - *l), steps);
            let new_r = self.quantize(*r + ago * (self.crush_prev_r - *r), steps);
            out_l = self.crush_l + ago * (new_l - self.crush_l);
            out_r = self.crush_r + ago * (new_r - self.crush_r);
            self.crush_l = new_l;
            self.crush_r = new_r;
            let chaos = self.settings.crush_chaos as f64;
            if chaos > 0.0 {
                self.crush_phase -= chaos * 0.9 * self.rng.uni();
            }
        }
        self.crush_prev_l = *l;
        self.crush_prev_r = *r;
        *l = out_l;
        *r = out_r;
    }

    fn clear_crush(&mut self) {
        self.crush_phase = 1.0;
        self.crush_l = 0.0;
        self.crush_r = 0.0;
        self.crush_prev_l = 0.0;
        self.crush_prev_r = 0.0;
    }

    fn reso(&mut self, l: &mut f64, r: &mut f64) {
        let x = 0.5 * (*l + *r);
        let g = self.reso_fb.next();
        let excitation = (1.0 - g * g).sqrt();
        let mut out = [0.0_f64; 4];
        for (i, c) in self.combs.iter_mut().enumerate() {
            c.d += (c.target - c.d) * self.reso_delay_coef;
            let y = c.ring.hermite((c.ring.w as f64) - c.d);
            c.lp = flush_denormal(c.lp + self.reso_damp * (y - c.lp));
            c.ring.write(c.sat.process(x * excitation + g * c.lp));
            out[i] = y;
        }
        *l = 0.5 * (out[0] + out[2] + 0.5 * (out[1] + out[3]));
        *r = 0.5 * (out[1] + out[3] + 0.5 * (out[0] + out[2]));
    }

    fn clear_reso(&mut self) {
        for c in &mut self.combs {
            c.ring.clear();
            c.sat.reset();
            c.lp = 0.0;
            c.d = c.target;
        }
    }

    fn tune_shift(c: &mut ShiftChannel, hz: f64, sr: f64) {
        let lp_hz = (0.47 * sr - hz.max(0.0)).clamp(500.0, 0.45 * sr);
        let hp_hz = if hz < 0.0 { -hz * 1.05 } else { 20.0 }.clamp(20.0, 0.4 * sr);
        c.lp8.set(false, lp_hz, sr);
        c.hp8.set(true, hp_hz, sr);
        c.hz = hz;
    }

    fn shift_channel(c: &mut ShiftChannel, x: f64, hz: f64, fb: f64, sr: f64, shift_delay: f64, dc_coef: f64) -> f64 {
        let fed = x + fb * c.ring.hermite((c.ring.w as f64) - shift_delay);
        let lp_out = c.lp8.process(fed);
        let hp_out = c.hp8.process(lp_out);
        let (re, im) = c.hilbert.process(hp_out);
        c.phase += hz / sr;
        c.phase -= c.phase.floor();
        let a = 2.0 * PI * c.phase;
        let y = re * a.cos() + im * a.sin();
        c.dc_y = flush_denormal(y - c.dc_x + dc_coef * c.dc_y);
        c.dc_x = y;
        c.ring.write(c.sat.process(c.dc_y));
        y
    }

    fn shift_proc(&mut self, l: &mut f64, r: &mut f64) {
        let hz = self.shift_hz.next();
        let fb = self.shift_fb.next();
        let spread = self.shift_spread.next();
        let hz_r = hz * (1.0 - 2.0 * spread);
        self.shift_tick -= 1;
        if self.shift_tick <= 0 {
            self.shift_tick = Self::COEF_CHUNK;
            if (hz - self.shift[0].hz).abs() > 0.01 {
                Self::tune_shift(&mut self.shift[0], hz, self.sr);
            }
            if (hz_r - self.shift[1].hz).abs() > 0.01 {
                Self::tune_shift(&mut self.shift[1], hz_r, self.sr);
            }
        }
        *l = Self::shift_channel(&mut self.shift[0], *l, hz, fb, self.sr, self.shift_delay, self.dc_coef);
        *r = Self::shift_channel(&mut self.shift[1], *r, hz_r, fb, self.sr, self.shift_delay, self.dc_coef);
    }

    fn clear_shift(&mut self) {
        for c in &mut self.shift {
            c.ring.clear();
            c.hilbert.reset();
            c.lp.reset();
            c.lp8.reset();
            c.hp8.reset();
            c.sat.reset();
            c.phase = 0.0;
            c.dc_x = 0.0;
            c.dc_y = 0.0;
            c.hz = 1e9;
        }
        self.shift_tick = 0;
    }

    fn spawn_grain(&mut self) {
        for i in 0..self.grains.len() {
            if self.grains[i].on {
                continue;
            }
            let scatter = self.settings.spray_scatter as f64;
            let ratio = self.spray_ratio * (scatter * 0.3 * self.rng.bi() / 12.0).exp2();
            let reverse = self.rng.uni() < scatter * 0.35;
            let len = (self.spray_len as i32).max(16);
            let inc = if reverse { -ratio } else { ratio };
            let behind = 64.0
                + if reverse { 0.0 } else { ((len as f64) * (ratio - 1.0)).max(0.0) }
                + scatter * self.rng.uni() * 0.8 * self.sr;
            let pos = (self.spray.w as f64) - behind;
            let pan = self.rng.bi() * (0.3 + scatter).min(1.0);
            let a = (pan + 1.0) * 0.25 * PI;
            let (s, c) = a.sin_cos();
            let rt2 = SQRT_2;
            let g = &mut self.grains[i];
            g.len = len;
            g.inc = inc;
            g.pos = pos;
            g.gl = c * rt2;
            g.gr = s * rt2;
            g.age = 0;
            g.on = true;
            return;
        }
    }

    fn spray_proc(&mut self, l: &mut f64, r: &mut f64) {
        let cut_log = self.spray_cut_log.next();
        self.spray_tick -= 1;
        if self.spray_tick <= 0 {
            self.spray_tick = Self::COEF_CHUNK;
            let next_cut = cut_log.exp2();
            if (next_cut - self.spray_cut).abs() > 0.01 {
                self.spray_cut = next_cut;
                self.spray_lp.set(false, self.spray_cut, self.sr);
            }
        }
        let filtered = self.spray_lp.process(0.5 * (*l + *r));
        self.spray.write(filtered);
        self.spray_countdown -= 1.0;
        if self.spray_countdown <= 0.0 {
            self.spawn_grain();
            self.spray_countdown += self.spray_interval * (0.5 + self.rng.uni());
        }
        let mut ol = 0.0;
        let mut or = 0.0;
        for g in &mut self.grains {
            if !g.on {
                continue;
            }
            let s = (PI * (g.age as f64) / (g.len as f64)).sin();
            let v = self.spray.hermite(g.pos) * s * s;
            ol += v * g.gl;
            or += v * g.gr;
            g.pos += g.inc;
            g.age += 1;
            if g.age >= g.len {
                g.on = false;
            }
        }
        *l = ol * self.spray_norm;
        *r = or * self.spray_norm;
    }

    fn clear_spray(&mut self) {
        self.spray.clear();
        self.spray_lp.reset();
        for g in &mut self.grains {
            g.on = false;
        }
        self.spray_countdown = 0.0;
        self.spray_tick = 0;
    }

    fn read_head(&self, h: &Head, ch: usize, dry: f64) -> f64 {
        if h.live {
            return dry;
        }
        let fc = 0.94 * (1.0_f64).min(1.0 / h.rate);
        let half = ((SincTable::HALF as f64) / fc).ceil() as i64;
        let ring = &self.glitch[ch];
        let max_p = (ring.w - 1 - half) as f64;
        let min_p = (ring.w - (ring.b.len() as i64) + half) as f64;
        let p = h.pos.clamp(min_p, max_p);
        self.sinc.read(ring, p, fc)
    }

    fn glitch_proc(&mut self, l: &mut f64, r: &mut f64) {
        let now = self.glitch[0].w as f64;
        self.glitch[0].write(*l);
        self.glitch[1].write(*r);
        let period = (self.beat / 2.0).floor() as i64;
        if period != self.glitch_period {
            let first = self.glitch_period == -1;
            self.glitch_period = period;
            self.glitch_active = !first && self.rng.uni() < (self.settings.glitch_chance as f64);
            if self.glitch_active {
                let late = (self.beat - 2.0 * (period as f64)) * 60.0 / self.bpm * self.sr;
                self.glitch_slice = (glitch_beats(self.settings.glitch_div) * 60.0 / self.bpm * self.sr).max(64.0);
                self.glitch_start = now - late.min(0.5 * self.glitch_slice);
                if self.glitch_gate > 0.0 {
                    self.tail = self.head;
                    self.head = Head { live: true, pos: now, rate: 1.0 };
                    self.xfade = self.fade as i32;
                } else {
                    self.head = Head { live: true, pos: now, rate: 1.0 };
                    self.xfade = 0;
                }
                self.glitch_pos = now - self.glitch_start;
                self.glitch_repeat = 0;
                self.glitch_gate = 1.0;
            }
        }
        if !self.glitch_active {
            self.glitch_gate = (self.glitch_gate - self.gate_step).max(0.0);
        }
        if self.glitch_gate <= 0.0 {
            return;
        }
        let mut hl = self.read_head(&self.head, 0, *l);
        let mut hr = self.read_head(&self.head, 1, *r);
        if self.xfade > 0 {
            let t = 1.0 - (self.xfade as f64) / self.fade;
            let a = (t * 0.5 * PI).sin();
            let b = (t * 0.5 * PI).cos();
            hl = a * hl + b * self.read_head(&self.tail, 0, *l);
            hr = a * hr + b * self.read_head(&self.tail, 1, *r);
            self.tail.pos += self.tail.rate;
            self.xfade -= 1;
        }
        self.head.pos += self.head.rate;
        if self.glitch_active {
            self.glitch_pos += self.head.rate;
            if self.glitch_pos >= self.glitch_slice {
                self.glitch_pos -= self.glitch_slice;
                self.glitch_repeat += 1;
                let rate = ((self.settings.glitch_drift as f64) * 0.25 * (self.glitch_repeat as f64))
                    .exp2()
                    .clamp(0.25, 4.0);
                self.tail = self.head;
                self.head = Head { live: false, pos: self.glitch_start + self.glitch_pos, rate };
                self.xfade = self.fade as i32;
            }
        }
        let a = (self.glitch_gate * 0.5 * PI).sin();
        let b = (self.glitch_gate * 0.5 * PI).cos();
        *l = a * hl + b * (*l);
        *r = a * hr + b * (*r);
    }

    fn clear_glitch(&mut self) {
        for g in &mut self.glitch {
            g.clear();
        }
        self.head = Head::default();
        self.tail = Head::default();
        self.xfade = 0;
        self.glitch_active = false;
        self.glitch_gate = 0.0;
        self.glitch_period = -1;
        self.glitch_pos = 0.0;
        self.glitch_repeat = 0;
    }
}
