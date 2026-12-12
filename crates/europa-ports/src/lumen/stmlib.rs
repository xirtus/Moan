// SPDX-License-Identifier: MIT
//! Port of the parts of Mutable Instruments `stmlib` (Copyright 2012-2021 Emilie Gillet, MIT)
//! that the Lumen modules use, compiled as upstream's `TEST` (desktop) build.

use core::sync::atomic::{AtomicU32, Ordering};

pub use super::stmlib_tables::{LUT_PITCH_RATIO_HIGH, LUT_PITCH_RATIO_LOW};

/// `MAKE_INTEGRAL_FRACTIONAL`.
#[inline(always)]
pub fn integral_fractional(x: f32) -> (i32, f32) {
    let i = x as i32;
    (i, x - i as f32)
}

#[inline]
pub fn interpolate(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let a = table[i as usize];
    // Upstream reads one past the end when `index == 1.0` (weight 0); keep that harmless.
    let b = table.get((i + 1) as usize).copied().unwrap_or(a);
    a + (b - a) * f
}

#[inline]
pub fn interpolate_hermite(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let i = i as isize;
    let at = |k: isize| table[(i + k) as usize];
    let xm1 = at(-1);
    let x0 = at(0);
    let x1 = at(1);
    let x2 = at(2);
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b_neg = w + a;
    (((a * f) - b_neg) * f + c) * f + x0
}

#[inline]
pub fn interpolate_wrap(table: &[f32], mut index: f32, size: f32) -> f32 {
    index -= (index as i32) as f32;
    let (i, f) = integral_fractional(index * size);
    let a = table[i as usize];
    let b = table[(i + 1) as usize];
    a + (b - a) * f
}

#[inline]
pub fn smooth_step(v: f32) -> f32 {
    v * v * (3.0 - 2.0 * v)
}

/// `ONE_POLE(out, in, coefficient)`.
#[inline(always)]
pub fn one_pole(out: &mut f32, input: f32, coefficient: f32) {
    *out += coefficient * (input - *out);
}

/// `SLOPE(out, in, positive, negative)`.
#[inline(always)]
pub fn slope(out: &mut f32, input: f32, positive: f32, negative: f32) {
    let error = input - *out;
    *out += (if error > 0.0 { positive } else { negative }) * error;
}

/// `SLEW(out, in, delta)`.
#[inline(always)]
pub fn slew(out: &mut f32, input: f32, delta: f32) {
    let mut error = input - *out;
    if error > delta {
        error = delta;
    } else if error < -delta {
        error = -delta;
    }
    *out += error;
}

/// `CONSTRAIN(var, min, max)`.
#[inline(always)]
pub fn constrain<T: PartialOrd>(v: T, lo: T, hi: T) -> T {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn crossfade(a: f32, b: f32, fade: f32) -> f32 {
    a + (b - a) * fade
}

#[inline]
pub fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

#[inline]
pub fn soft_clip(x: f32) -> f32 {
    if x < -3.0 {
        -1.0
    } else if x > 3.0 {
        1.0
    } else {
        soft_limit(x)
    }
}

#[inline]
pub fn clip16(x: i32) -> i32 {
    x.clamp(-32768, 32767)
}

#[inline]
pub fn clip_u16(x: i32) -> u16 {
    x.clamp(0, 65535) as u16
}

#[inline]
pub fn sqrt(x: f32) -> f32 {
    libm::sqrtf(x)
}

#[inline]
pub fn soft_convert(x: f32) -> i16 {
    clip16((soft_limit(x * 0.5) * 32768.0) as i32) as i16
}

#[inline]
pub fn semitones_to_ratio(semitones: f32) -> f32 {
    let (i, f) = integral_fractional(semitones + 128.0);
    LUT_PITCH_RATIO_HIGH.get(i as usize).copied().unwrap_or(0.0) * LUT_PITCH_RATIO_LOW[(f * 256.0) as i32 as usize]
}

pub fn semitones_to_ratio_safe(mut semitones: f32) -> f32 {
    let mut scale = 1.0f32;
    while semitones > 120.0 {
        semitones -= 120.0;
        scale *= 1024.0;
    }
    while semitones < -120.0 {
        semitones += 120.0;
        scale *= 1.0 / 1024.0;
    }
    scale * semitones_to_ratio(semitones)
}

// ---------------------------------------------------------------------------------------------

/// `ParameterInterpolator`: linear ramp from the stored state to a new value over a block.
/// Call [`ParameterInterpolator::done`] (upstream: the destructor) to store the final value.
pub struct ParameterInterpolator {
    value: f32,
    increment: f32,
}

impl ParameterInterpolator {
    #[inline]
    pub fn new(state: f32, new_value: f32, size: usize) -> Self {
        ParameterInterpolator { value: state, increment: (new_value - state) / size as f32 }
    }
    #[inline]
    pub fn with_step(state: f32, new_value: f32, step: f32) -> Self {
        ParameterInterpolator { value: state, increment: (new_value - state) * step }
    }
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        self.value += self.increment;
        self.value
    }
    #[inline]
    pub fn subsample(&self, t: f32) -> f32 {
        self.value + self.increment * t
    }
    #[inline]
    pub fn value(&self) -> f32 {
        self.value
    }
    #[inline]
    pub fn done(self, state: &mut f32) {
        *state = self.value;
    }
}

// ---------------------------------------------------------------------------------------------

/// `stmlib::Random`: one LCG shared by every module of the plugin (a static in upstream).
pub struct Random;

static RNG_STATE: AtomicU32 = AtomicU32::new(0x21);

impl Random {
    #[inline]
    pub fn state() -> u32 {
        RNG_STATE.load(Ordering::Relaxed)
    }
    pub fn seed(s: u32) {
        RNG_STATE.store(s, Ordering::Relaxed);
    }
    #[inline]
    pub fn get_word() -> u32 {
        let s = RNG_STATE.load(Ordering::Relaxed).wrapping_mul(1664525).wrapping_add(1013904223);
        RNG_STATE.store(s, Ordering::Relaxed);
        s
    }
    #[inline]
    pub fn get_sample() -> i16 {
        (Self::get_word() >> 16) as i16
    }
    #[inline]
    pub fn get_float() -> f32 {
        Self::get_word() as f32 / 4294967296.0
    }
}

// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct HysteresisQuantizer {
    quantized_value: i32,
}

impl HysteresisQuantizer {
    pub fn init(&mut self) {
        self.quantized_value = 0;
    }
    #[inline]
    pub fn process(&mut self, base: i32, mut value: f32, num_steps: i32, hysteresis: f32) -> i32 {
        value *= (num_steps - 1) as f32;
        value += base as f32;
        let fb = if value > self.quantized_value as f32 { -hysteresis } else { hysteresis };
        let q = constrain((value + fb + 0.5) as i32, 0, num_steps - 1);
        self.quantized_value = q;
        q
    }
}

#[derive(Clone, Copy, Default)]
pub struct HysteresisQuantizer2 {
    num_steps: i32,
    hysteresis: f32,
    scale: f32,
    offset: f32,
    quantized_value: i32,
}

impl HysteresisQuantizer2 {
    pub fn init(&mut self, num_steps: i32, hysteresis: f32, symmetric: bool) {
        self.num_steps = num_steps;
        self.hysteresis = hysteresis;
        self.scale = (if symmetric { num_steps - 1 } else { num_steps }) as f32;
        self.offset = if symmetric { 0.0 } else { -0.5 };
        self.quantized_value = 0;
    }
    #[inline]
    pub fn process(&mut self, base: i32, mut value: f32) -> i32 {
        value *= self.scale;
        value += self.offset;
        value += base as f32;
        let sign = if value > self.quantized_value as f32 { -1.0 } else { 1.0 };
        let q = constrain((value + sign * self.hysteresis + 0.5) as i32, 0, self.num_steps - 1);
        self.quantized_value = q;
        q
    }
    pub fn num_steps(&self) -> i32 {
        self.num_steps
    }
    pub fn quantized_value(&self) -> i32 {
        self.quantized_value
    }
}

// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct Limiter {
    peak: f32,
}

impl Limiter {
    pub fn init(&mut self) {
        self.peak = 0.5;
    }
    pub fn process(&mut self, pre_gain: f32, in_out: &mut [f32]) {
        for x in in_out.iter_mut() {
            let s = *x * pre_gain;
            slope(&mut self.peak, s.abs(), 0.05, 0.00002);
            let gain = if self.peak <= 1.0 { 1.0 } else { 1.0 / self.peak };
            *x = s * gain * 0.8;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Filters

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    BandPass,
    BandPassNormalized,
    HighPass,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FreqApprox {
    Exact,
    Accurate,
    Fast,
    Dirty,
}

const PI: f64 = core::f64::consts::PI;
const PI_F: f32 = core::f32::consts::PI;

/// `OnePole::tan<approximation>`.
#[inline]
pub fn svf_tan(approx: FreqApprox, f: f32) -> f32 {
    match approx {
        FreqApprox::Exact => {
            let f = if f < 0.497 { f } else { 0.497 };
            libm::tanf((PI * f as f64) as f32)
        }
        FreqApprox::Dirty => {
            let a = (3.736e-01 * PI * PI * PI) as f32;
            f * (PI_F + a * f * f)
        }
        FreqApprox::Fast => {
            let a = (3.260e-01 * PI * PI * PI) as f32;
            let b = (1.823e-01 * PI * PI * PI * PI * PI) as f32;
            let f2 = f * f;
            f * (PI_F + f2 * (a + b * f2))
        }
        FreqApprox::Accurate => {
            let a = (3.333314036e-01 * PI * PI * PI) as f32;
            let b = (1.333923995e-01 * PI * PI * PI * PI * PI) as f32;
            let c = (5.33740603e-02 * PI * PI * PI * PI * PI * PI * PI) as f32;
            let d = (2.900525e-03 * PI * PI * PI * PI * PI * PI * PI * PI * PI) as f32;
            let e = (9.5168091e-03 * PI * PI * PI * PI * PI * PI * PI * PI * PI * PI * PI) as f32;
            let f2 = f * f;
            f * (PI_F + f2 * (a + f2 * (b + f2 * (c + f2 * (d + f2 * e)))))
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct DcBlocker {
    pole: f32,
    x: f32,
    y: f32,
}

impl DcBlocker {
    pub fn init(&mut self, pole: f32) {
        self.x = 0.0;
        self.y = 0.0;
        self.pole = pole;
    }
    pub fn process(&mut self, in_out: &mut [f32]) {
        let (mut x, mut y) = (self.x, self.y);
        for s in in_out.iter_mut() {
            let old_x = x;
            x = *s;
            y = y * self.pole + x - old_x;
            *s = y;
        }
        self.x = x;
        self.y = y;
    }
}

#[derive(Clone, Copy, Default)]
pub struct OnePole {
    g: f32,
    gi: f32,
    state: f32,
}

impl OnePole {
    pub fn init(&mut self) {
        self.set_f(FreqApprox::Dirty, 0.01);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.state = 0.0;
    }
    #[inline]
    pub fn set_f(&mut self, approx: FreqApprox, f: f32) {
        self.g = svf_tan(approx, f);
        self.gi = 1.0 / (1.0 + self.g);
    }
    #[inline]
    pub fn process(&mut self, mode: FilterMode, input: f32) -> f32 {
        let lp = (self.g * input + self.state) * self.gi;
        self.state = self.g * (input - lp) + lp;
        match mode {
            FilterMode::LowPass => lp,
            FilterMode::HighPass => input - lp,
            _ => 0.0,
        }
    }
    pub fn process_buf(&mut self, mode: FilterMode, in_out: &mut [f32]) {
        for s in in_out.iter_mut() {
            *s = self.process(mode, *s);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Svf {
    g: f32,
    r: f32,
    h: f32,
    state_1: f32,
    state_2: f32,
}

/// One SVF tick: returns (hp, bp, lp).
#[inline(always)]
fn svf_tick(g: f32, r: f32, h: f32, s1: &mut f32, s2: &mut f32, input: f32) -> (f32, f32, f32) {
    let hp = (input - r * *s1 - g * *s1 - *s2) * h;
    let bp = g * hp + *s1;
    *s1 = g * hp + bp;
    let lp = g * bp + *s2;
    *s2 = g * bp + lp;
    (hp, bp, lp)
}

impl Svf {
    pub fn init(&mut self) {
        self.set_f_q(FreqApprox::Dirty, 0.01, 100.0);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.state_1 = 0.0;
        self.state_2 = 0.0;
    }
    #[inline]
    pub fn set(&mut self, o: &Svf) {
        self.g = o.g;
        self.r = o.r;
        self.h = o.h;
    }
    #[inline]
    pub fn set_g_r_h(&mut self, g: f32, r: f32, h: f32) {
        self.g = g;
        self.r = r;
        self.h = h;
    }
    #[inline]
    pub fn set_g_r(&mut self, g: f32, r: f32) {
        self.g = g;
        self.r = r;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline]
    pub fn set_g_q(&mut self, g: f32, resonance: f32) {
        self.g = g;
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline]
    pub fn set_f_q(&mut self, approx: FreqApprox, f: f32, resonance: f32) {
        self.g = svf_tan(approx, f);
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline(always)]
    fn pick(&self, mode: FilterMode, hp: f32, bp: f32, lp: f32) -> f32 {
        match mode {
            FilterMode::LowPass => lp,
            FilterMode::BandPass => bp,
            FilterMode::BandPassNormalized => bp * self.r,
            FilterMode::HighPass => hp,
        }
    }
    #[inline]
    pub fn process(&mut self, mode: FilterMode, input: f32) -> f32 {
        let (hp, bp, lp) = svf_tick(self.g, self.r, self.h, &mut self.state_1, &mut self.state_2, input);
        self.pick(mode, hp, bp, lp)
    }
    #[inline]
    pub fn process2(&mut self, m1: FilterMode, m2: FilterMode, input: f32) -> (f32, f32) {
        let (hp, bp, lp) = svf_tick(self.g, self.r, self.h, &mut self.state_1, &mut self.state_2, input);
        (self.pick(m1, hp, bp, lp), self.pick(m2, hp, bp, lp))
    }
    pub fn process_buf(&mut self, mode: FilterMode, input: &[f32], out: &mut [f32]) {
        for (o, &x) in out.iter_mut().zip(input) {
            *o = self.process(mode, x);
        }
    }
    pub fn process_in_place(&mut self, mode: FilterMode, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x = self.process(mode, *x);
        }
    }
    pub fn process_add(&mut self, mode: FilterMode, input: &[f32], out: &mut [f32], gain: f32) {
        for (o, &x) in out.iter_mut().zip(input) {
            *o += gain * self.process(mode, x);
        }
    }
    pub fn process_multimode(&mut self, input: &[f32], out: &mut [f32], mode: f32) {
        let hp_gain = if mode < 0.5 { -mode * 2.0 } else { -2.0 + mode * 2.0 };
        let lp_gain = if mode < 0.5 { 1.0 - mode * 2.0 } else { 0.0 };
        let bp_gain = if mode < 0.5 { 0.0 } else { mode * 2.0 - 1.0 };
        for (o, &x) in out.iter_mut().zip(input) {
            let (hp, bp, lp) = svf_tick(self.g, self.r, self.h, &mut self.state_1, &mut self.state_2, x);
            *o = hp_gain * hp + bp_gain * bp + lp_gain * lp;
        }
    }
    pub fn process_multimode_lp_to_hp(&mut self, input: &[f32], out: &mut [f32], mode: f32) {
        let hp_gain = (-mode * 2.0 + 1.0).min(0.0);
        let bp_gain = 1.0 - 2.0 * (mode - 0.5).abs();
        let lp_gain = (1.0 - mode * 2.0).max(0.0);
        for (o, &x) in out.iter_mut().zip(input) {
            let (hp, bp, lp) = svf_tick(self.g, self.r, self.h, &mut self.state_1, &mut self.state_2, x);
            *o = hp_gain * hp + bp_gain * bp + lp_gain * lp;
        }
    }
    /// `Process<mode>(in, out_1, out_2, size, gain_1, gain_2)`.
    pub fn process_add2(&mut self, mode: FilterMode, input: &[f32], out_1: &mut [f32], out_2: &mut [f32], g1: f32, g2: f32) {
        for i in 0..input.len() {
            let v = self.process(mode, input[i]);
            out_1[i] += v * g1;
            out_2[i] += v * g2;
        }
    }
    pub fn g(&self) -> f32 {
        self.g
    }
    pub fn r(&self) -> f32 {
        self.r
    }
    pub fn h(&self) -> f32 {
        self.h
    }
}

#[derive(Clone, Copy, Default)]
pub struct NaiveSvf {
    f: f32,
    damp: f32,
    lp: f32,
    bp: f32,
}

impl NaiveSvf {
    pub fn init(&mut self) {
        self.set_f_q(FreqApprox::Dirty, 0.01, 100.0);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.lp = 0.0;
        self.bp = 0.0;
    }
    #[inline]
    pub fn set_f_q(&mut self, approx: FreqApprox, f: f32, resonance: f32) {
        if approx == FreqApprox::Exact {
            let f = if f < 0.497 { f } else { 0.497 };
            self.f = 2.0 * libm::sinf(PI_F * f);
        } else {
            let f = if f < 0.158 { f } else { 0.158 };
            self.f = 2.0 * PI_F * f;
        }
        self.damp = 1.0 / resonance;
    }
    #[inline]
    pub fn process(&mut self, mode: FilterMode, input: f32) -> f32 {
        let bp_normalized = self.bp * self.damp;
        let notch = input - bp_normalized;
        self.lp += self.f * self.bp;
        let hp = notch - self.lp;
        self.bp += self.f * hp;
        match mode {
            FilterMode::LowPass => self.lp,
            FilterMode::BandPass => self.bp,
            FilterMode::BandPassNormalized => bp_normalized,
            FilterMode::HighPass => hp,
        }
    }
    pub fn lp(&self) -> f32 {
        self.lp
    }
    pub fn bp(&self) -> f32 {
        self.bp
    }
    /// `Split(in, low, high, size)`; `input` may alias an output (copied per sample).
    pub fn split(&mut self, input: &[f32], low: &mut [f32], high: &mut [f32]) {
        let mut lp = self.lp;
        let mut bp = self.bp;
        for i in 0..input.len() {
            let bp_normalized = bp * self.damp;
            let notch = input[i] - bp_normalized;
            lp += self.f * bp;
            let hp = notch - lp;
            bp += self.f * hp;
            low[i] = lp;
            high[i] = hp;
        }
        self.lp = lp;
        self.bp = bp;
    }
}

// ---------------------------------------------------------------------------------------------

#[inline]
pub fn this_blep_sample(t: f32) -> f32 {
    0.5 * t * t
}
#[inline]
pub fn next_blep_sample(t: f32) -> f32 {
    let t = 1.0 - t;
    -0.5 * t * t
}
#[inline]
pub fn next_integrated_blep_sample(t: f32) -> f32 {
    let t1 = 0.5 * t;
    let t2 = t1 * t1;
    let t4 = t2 * t2;
    0.1875 - t1 + 1.5 * t2 - t4
}
#[inline]
pub fn this_integrated_blep_sample(t: f32) -> f32 {
    next_integrated_blep_sample(1.0 - t)
}

#[derive(Clone, Copy, Default)]
pub struct CosineOscillator {
    y1: f32,
    y0: f32,
    iir_coefficient: f32,
    initial_amplitude: f32,
}

impl CosineOscillator {
    pub fn init_exact(&mut self, frequency: f32) {
        self.iir_coefficient = 2.0 * libm::cosf((2.0 * PI * frequency as f64) as f32);
        self.initial_amplitude = self.iir_coefficient * 0.25;
        self.start();
    }
    pub fn init_approximate(&mut self, mut frequency: f32) {
        let mut sign = 16.0f32;
        frequency -= 0.25;
        if frequency < 0.0 {
            frequency = -frequency;
        } else if frequency > 0.5 {
            frequency -= 0.5;
        } else {
            sign = -16.0;
        }
        self.iir_coefficient = sign * frequency * (1.0 - 2.0 * frequency);
        self.initial_amplitude = self.iir_coefficient * 0.25;
        self.start();
    }
    pub fn start(&mut self) {
        self.y1 = self.initial_amplitude;
        self.y0 = 0.5;
    }
    #[inline]
    pub fn value(&self) -> f32 {
        self.y1 + 0.5
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        let temp = self.y0;
        self.y0 = self.iir_coefficient * self.y0 - self.y1;
        self.y1 = temp;
        temp + 0.5
    }
}

#[inline]
pub fn fast_rsqrt_carmack(x: f32) -> f32 {
    let i = 0x5f3759dfu32.wrapping_sub(x.to_bits() >> 1);
    let y = f32::from_bits(i);
    let x2 = x * 0.5;
    y * (1.5 - (x2 * y * y))
}
