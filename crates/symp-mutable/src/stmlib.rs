//! Small DSP building blocks from Mutable Instruments' stmlib, ported to Rust.
//!
//! Copyright 2014 Emilie Gillet. MIT license (see THIRD_PARTY.md). Rust port for SYMP, 2026.

use libm::{cosf, powf, tanf};

/// Linear congruential generator, as `stmlib::Random`, but owned per instance.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u32);

impl Rng {
    #[inline]
    pub fn word(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
    }
    /// Uniform in [0, 1).
    #[inline]
    pub fn uniform(&mut self) -> f32 {
        self.word() as f32 / 4_294_967_296.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfMode {
    LowPass,
    BandPass,
    BandPassNormalized,
    HighPass,
}

/// Trapezoidal state-variable filter (`stmlib::Svf`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    g: f32,
    r: f32,
    h: f32,
    s1: f32,
    s2: f32,
}

impl Svf {
    pub fn new() -> Self {
        let mut s = Self::default();
        s.set_f_q(0.01, 100.0);
        s
    }
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
    #[inline]
    pub fn g(&self) -> f32 {
        self.g
    }
    /// `f` is normalised frequency (cycles per sample), clamped below Nyquist.
    #[inline]
    pub fn set_f_q(&mut self, f: f32, resonance: f32) {
        self.g = tanf(core::f32::consts::PI * f.min(0.497));
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline]
    pub fn set_g_q(&mut self, g: f32, resonance: f32) {
        self.g = g;
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline]
    pub fn set_g_r(&mut self, g: f32, r: f32) {
        self.g = g;
        self.r = r;
        self.h = 1.0 / (1.0 + r * g + g * g);
    }
    #[inline]
    pub fn set_g_r_h(&mut self, g: f32, r: f32, h: f32) {
        self.g = g;
        self.r = r;
        self.h = h;
    }
    #[inline]
    pub fn process(&mut self, x: f32, mode: SvfMode) -> f32 {
        let hp = (x - self.r * self.s1 - self.g * self.s1 - self.s2) * self.h;
        let bp = self.g * hp + self.s1;
        self.s1 = self.g * hp + bp;
        let lp = self.g * bp + self.s2;
        self.s2 = self.g * bp + lp;
        match mode {
            SvfMode::LowPass => lp,
            SvfMode::BandPass => bp,
            SvfMode::BandPassNormalized => bp * self.r,
            SvfMode::HighPass => hp,
        }
    }
}

/// The "approximate" cosine oscillator used to weight modes by pickup position. Returns
/// `0.5 + 0.5 cos(2 pi f n)`-like values for n = 0, 1, 2, ...
#[derive(Clone, Copy, Debug, Default)]
pub struct CosineOsc {
    y0: f32,
    y1: f32,
    k: f32,
    init: f32,
}

impl CosineOsc {
    pub fn approximate(frequency: f32) -> Self {
        let mut f = frequency - 0.25;
        let mut sign = 16.0;
        if f < 0.0 {
            f = -f;
        } else if f > 0.5 {
            f -= 0.5;
        } else {
            sign = -16.0;
        }
        let k = sign * f * (1.0 - 2.0 * f);
        let mut o = Self { y0: 0.5, y1: k * 0.25, k, init: k * 0.25 };
        o.start();
        o
    }
    #[inline]
    pub fn start(&mut self) {
        self.y1 = self.init;
        self.y0 = 0.5;
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        let t = self.y0;
        self.y0 = self.k * self.y0 - self.y1;
        self.y1 = t;
        t + 0.5
    }
}

/// Fixed-size delay line (`stmlib::DelayLine`), integer delay.
#[derive(Clone, Copy, Debug)]
pub struct DelayLine<const N: usize> {
    line: [f32; N],
    write: usize,
    delay: usize,
}

impl<const N: usize> Default for DelayLine<N> {
    fn default() -> Self {
        Self { line: [0.0; N], write: 0, delay: 1 }
    }
}

impl<const N: usize> DelayLine<N> {
    #[inline]
    pub fn reset(&mut self) {
        self.line.fill(0.0);
        self.write = 0;
        self.delay = 1;
    }
    #[inline]
    pub fn set_delay(&mut self, d: usize) {
        self.delay = d.min(N - 1);
    }
    #[inline]
    pub fn write(&mut self, x: f32) {
        self.line[self.write] = x;
        self.write = (self.write + N - 1) % N;
    }
    #[inline]
    pub fn read(&self) -> f32 {
        self.line[(self.write + self.delay) % N]
    }
}

#[inline]
pub fn semitones_to_ratio(s: f32) -> f32 {
    powf(2.0, s / 12.0)
}

#[inline]
pub fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// `stmlib::SoftClip`: hard limits beyond +-3, soft limits inside.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    if x < -3.0 { -1.0 } else if x > 3.0 { 1.0 } else { soft_limit(x) }
}

#[inline]
pub fn cos2pi(x: f32) -> f32 {
    cosf(2.0 * core::f32::consts::PI * x)
}
