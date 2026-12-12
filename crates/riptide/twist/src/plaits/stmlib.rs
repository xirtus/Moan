// SPDX-License-Identifier: GPL-3.0-or-later
//! The pieces of Mutable Instruments **stmlib** that Plaits uses: `dsp/dsp.h`, `dsp/units.h`,
//! `dsp/filter.h`, `dsp/limiter.h`, `dsp/parameter_interpolator.h`,
//! `dsp/hysteresis_quantizer.h`, `dsp/polyblep.h`, `dsp/cosine_oscillator.h`, `dsp/rsqrt.h`,
//! `utils/random.h` and `utils/buffer_allocator.h`.
//! stmlib is Copyright 2012-2018 Emilie Gillet (Mutable Instruments), MIT licence (see NOTICE.md).
//! Compiled as in Surge (`TEST` defined: portable `Clip16` / `Sqrt`).
#![allow(dead_code)]

use super::resources::{LUT_PITCH_RATIO_HIGH, LUT_PITCH_RATIO_LOW};
#[allow(unused_imports)]
pub use symp_riptide_core::util::{F64Ext, FloatExt};

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/dsp.h
// ---------------------------------------------------------------------------------------------

/// `MAKE_INTEGRAL_FRACTIONAL(x)`: `int32_t` truncation and the remaining fraction.
#[inline(always)]
pub fn integral_fractional(x: f32) -> (i32, f32) {
    let i = x as i32;
    (i, x - i as f32)
}

/// `stmlib::Interpolate`.
#[inline]
pub fn interpolate(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    // At index == 1.0 the C++ reads one element past the table (multiplied by a zero
    // fraction); clamp instead of reading out of bounds.
    let last = table.len() - 1;
    let i = (i.max(0) as usize).min(last);
    let a = table[i];
    let b = table[(i + 1).min(last)];
    a + (b - a) * f
}

/// `stmlib::InterpolateHermite`. `base` is the offset of the C++ table pointer (e.g. `lut_fold + 1`).
#[inline]
pub fn interpolate_hermite(table: &[f32], base: usize, index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    // In range for every in-range input; a runaway index (e.g. the slope oscillator at a
    // sub-kMinFrequency note under extreme FM) reads outside the table in C++. Clamp it.
    let i = (base as isize + i as isize).clamp(1, table.len() as isize - 3) as usize;
    let xm1 = table[i - 1];
    let x0 = table[i];
    let x1 = table[i + 1];
    let x2 = table[i + 2];
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b_neg = w + a;
    (((a * f) - b_neg) * f + c) * f + x0
}

/// `stmlib::InterpolateWrap`.
#[inline]
pub fn interpolate_wrap(table: &[f32], index: f32, size: f32) -> f32 {
    let index = index - (index as i32) as f32;
    let (i, f) = integral_fractional(index * size);
    // index is in (-1, 1); a negative index reads before the table in C++. Plaits never
    // passes one, but keep the access in range.
    let i = i.max(0) as usize;
    let a = table[i];
    let b = table[i + 1];
    a + (b - a) * f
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

#[inline(always)]
pub fn crossfade(a: f32, b: f32, fade: f32) -> f32 {
    a + (b - a) * fade
}

#[inline(always)]
pub fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

#[inline(always)]
pub fn soft_clip(x: f32) -> f32 {
    if x < -3.0 {
        -1.0
    } else if x > 3.0 {
        1.0
    } else {
        soft_limit(x)
    }
}

#[inline(always)]
pub fn clip16(x: i32) -> i32 {
    x.clamp(-32768, 32767)
}

#[inline(always)]
pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}

/// `CONSTRAIN(var, min, max)`.
#[inline(always)]
pub fn constrain(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/units.h
// ---------------------------------------------------------------------------------------------

/// `stmlib::SemitonesToRatio`. The tables cover semitones in [-128, 128); out-of-range input
/// (undefined behaviour in C++) is clamped to the table.
#[inline]
pub fn semitones_to_ratio(semitones: f32) -> f32 {
    let pitch = semitones + 128.0;
    let (i, f) = integral_fractional(pitch);
    let hi = LUT_PITCH_RATIO_HIGH[i.clamp(0, 255) as usize];
    let lo = LUT_PITCH_RATIO_LOW[((f * 256.0) as i32).clamp(0, 255) as usize];
    hi * lo
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/polyblep.h
// ---------------------------------------------------------------------------------------------

#[inline(always)]
pub fn this_blep_sample(t: f32) -> f32 {
    0.5 * t * t
}
#[inline(always)]
pub fn next_blep_sample(t: f32) -> f32 {
    let t = 1.0 - t;
    -0.5 * t * t
}
#[inline(always)]
pub fn next_integrated_blep_sample(t: f32) -> f32 {
    let t1 = 0.5 * t;
    let t2 = t1 * t1;
    let t4 = t2 * t2;
    0.1875 - t1 + 1.5 * t2 - t4
}
#[inline(always)]
pub fn this_integrated_blep_sample(t: f32) -> f32 {
    next_integrated_blep_sample(1.0 - t)
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/rsqrt.h
// ---------------------------------------------------------------------------------------------

#[inline]
pub fn fast_rsqrt_carmack(x: f32) -> f32 {
    let threehalfs = 1.5f32;
    let mut i = x.to_bits();
    i = 0x5f3759df_u32.wrapping_sub(i >> 1);
    let mut y = f32::from_bits(i);
    let x2 = x * 0.5;
    y = y * (threehalfs - (x2 * y * y));
    y
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/parameter_interpolator.h
// ---------------------------------------------------------------------------------------------

/// `stmlib::ParameterInterpolator`. The C++ destructor writes the final value back to the
/// state variable; here the caller stores [`ParameterInterpolator::value`] back explicitly.
#[derive(Clone, Copy, Default)]
pub struct ParameterInterpolator {
    pub value: f32,
    pub increment: f32,
}

impl ParameterInterpolator {
    #[inline(always)]
    pub fn new(state: f32, new_value: f32, size: usize) -> Self {
        ParameterInterpolator {
            value: state,
            increment: (new_value - state) / size as f32,
        }
    }
    /// The `(state, new_value, float step)` constructor.
    #[inline(always)]
    pub fn with_step(state: f32, new_value: f32, step: f32) -> Self {
        ParameterInterpolator {
            value: state,
            increment: (new_value - state) * step,
        }
    }
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        self.value += self.increment;
        self.value
    }
    #[inline(always)]
    pub fn subsample(&self, t: f32) -> f32 {
        self.value + self.increment * t
    }
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/hysteresis_quantizer.h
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
    pub fn process(&mut self, value: f32, num_steps: i32) -> i32 {
        self.process_h(value, num_steps, 0.25)
    }
    #[inline]
    pub fn process_h(&mut self, value: f32, num_steps: i32, hysteresis: f32) -> i32 {
        self.process_base(0, value, num_steps, hysteresis)
    }
    #[inline]
    pub fn process_base(&mut self, base: i32, value: f32, num_steps: i32, hysteresis: f32) -> i32 {
        let mut value = value * (num_steps - 1) as f32;
        value += base as f32;
        let hysteresis_feedback = if value > self.quantized_value as f32 {
            -hysteresis
        } else {
            hysteresis
        };
        let q = ((value + hysteresis_feedback + 0.5) as i32).clamp(0, num_steps - 1);
        self.quantized_value = q;
        q
    }
}

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/cosine_oscillator.h
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct CosineOscillator {
    y1: f32,
    y0: f32,
    iir_coefficient: f32,
    initial_amplitude: f32,
}

impl CosineOscillator {
    /// `Init<COSINE_OSCILLATOR_APPROXIMATE>`.
    pub fn init_approximate(&mut self, frequency: f32) {
        let mut frequency = frequency;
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
    /// `Init<COSINE_OSCILLATOR_EXACT>`.
    pub fn init_exact(&mut self, frequency: f32) {
        self.iir_coefficient =
            2.0 * ((2.0 * core::f64::consts::PI * frequency as f64) as f32).cos();
        self.initial_amplitude = self.iir_coefficient * 0.25;
        self.start();
    }
    #[inline]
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

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/filter.h
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    BandPass,
    BandPassNormalized,
    HighPass,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrequencyApproximation {
    Exact,
    Accurate,
    Fast,
    Dirty,
}

const M_PI: f64 = core::f64::consts::PI;
const M_PI_F: f32 = core::f32::consts::PI;
// `M_PI_POW_n` macros expand to products of the double M_PI, evaluated left to right.
const M_PI_POW_3: f64 = M_PI * M_PI * M_PI;
const M_PI_POW_5: f64 = M_PI * M_PI * M_PI * M_PI * M_PI;
const M_PI_POW_7: f64 = M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI;
const M_PI_POW_9: f64 = M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI;
const M_PI_POW_11: f64 = M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI;
// `const float a = 3.736e-01 * M_PI_POW_3;` etc. (the coefficient multiplies first).
const DIRTY_A: f32 = (3.736e-01 * M_PI * M_PI * M_PI) as f32;
const FAST_A: f32 = (3.260e-01 * M_PI * M_PI * M_PI) as f32;
const FAST_B: f32 = (1.823e-01 * M_PI * M_PI * M_PI * M_PI * M_PI) as f32;
const ACC_A: f32 = (3.333314036e-01 * M_PI * M_PI * M_PI) as f32;
const ACC_B: f32 = (1.333923995e-01 * M_PI * M_PI * M_PI * M_PI * M_PI) as f32;
const ACC_C: f32 = (5.33740603e-02 * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI) as f32;
const ACC_D: f32 =
    (2.900525e-03 * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI) as f32;
const ACC_E: f32 =
    (9.5168091e-03 * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI * M_PI)
        as f32;
#[allow(dead_code)]
const _POWS: [f64; 5] = [M_PI_POW_3, M_PI_POW_5, M_PI_POW_7, M_PI_POW_9, M_PI_POW_11];

/// `OnePole::tan<approximation>`.
#[inline(always)]
pub fn filter_tan(approximation: FrequencyApproximation, f: f32) -> f32 {
    match approximation {
        FrequencyApproximation::Exact => {
            // Clip coefficient to about 100.
            let f = if f < 0.497 { f } else { 0.497 };
            ((M_PI * f as f64) as f32).tan()
        }
        FrequencyApproximation::Dirty => {
            // Optimized for frequencies below 8kHz.
            f * (M_PI_F + DIRTY_A * f * f)
        }
        FrequencyApproximation::Fast => {
            // The usual tangent approximation uses 3.1755e-01 and 2.033e-01, but
            // the coefficients used here are optimized to minimize error for the
            // 16Hz to 16kHz range, with a sample rate of 48kHz.
            let f2 = f * f;
            f * (M_PI_F + f2 * (FAST_A + FAST_B * f2))
        }
        FrequencyApproximation::Accurate => {
            // These coefficients don't need to be tweaked for the audio range.
            let f2 = f * f;
            f * (M_PI_F + f2 * (ACC_A + f2 * (ACC_B + f2 * (ACC_C + f2 * (ACC_D + f2 * ACC_E)))))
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
    #[inline]
    pub fn process(&mut self, in_out: &mut [f32]) {
        let mut x = self.x;
        let mut y = self.y;
        let pole = self.pole;
        for s in in_out.iter_mut() {
            let old_x = x;
            x = *s;
            y = y * pole + x - old_x;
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
        self.set_f(FrequencyApproximation::Dirty, 0.01);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.state = 0.0;
    }
    #[inline]
    pub fn set_f(&mut self, approximation: FrequencyApproximation, f: f32) {
        self.g = filter_tan(approximation, f);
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
    #[inline]
    pub fn process_buffer(&mut self, mode: FilterMode, in_out: &mut [f32]) {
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

#[inline(always)]
fn svf_select(mode: FilterMode, lp: f32, bp: f32, hp: f32, r: f32) -> f32 {
    match mode {
        FilterMode::LowPass => lp,
        FilterMode::BandPass => bp,
        FilterMode::BandPassNormalized => bp * r,
        FilterMode::HighPass => hp,
    }
}

impl Svf {
    pub fn init(&mut self) {
        self.set_f_q(FrequencyApproximation::Dirty, 0.01, 100.0);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.state_1 = 0.0;
        self.state_2 = 0.0;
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
    pub fn set_f_q(&mut self, approximation: FrequencyApproximation, f: f32, resonance: f32) {
        self.g = filter_tan(approximation, f);
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    #[inline(always)]
    fn tick(&self, input: f32, s1: &mut f32, s2: &mut f32) -> (f32, f32, f32) {
        let hp = (input - self.r * *s1 - self.g * *s1 - *s2) * self.h;
        let bp = self.g * hp + *s1;
        *s1 = self.g * hp + bp;
        let lp = self.g * bp + *s2;
        *s2 = self.g * bp + lp;
        (lp, bp, hp)
    }
    #[inline]
    pub fn process(&mut self, mode: FilterMode, input: f32) -> f32 {
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        let (lp, bp, hp) = self.tick(input, &mut s1, &mut s2);
        self.state_1 = s1;
        self.state_2 = s2;
        svf_select(mode, lp, bp, hp, self.r)
    }
    /// The two-output `Process<mode_1, mode_2>(in, out_1, out_2)`.
    #[inline]
    pub fn process2(&mut self, mode_1: FilterMode, mode_2: FilterMode, input: f32) -> (f32, f32) {
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        let (lp, bp, hp) = self.tick(input, &mut s1, &mut s2);
        self.state_1 = s1;
        self.state_2 = s2;
        (
            svf_select(mode_1, lp, bp, hp, self.r),
            svf_select(mode_2, lp, bp, hp, self.r),
        )
    }
    /// `Process<mode>(in, out, size)` with `in == out`.
    #[inline]
    pub fn process_in_place(&mut self, mode: FilterMode, in_out: &mut [f32]) {
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        for s in in_out.iter_mut() {
            let (lp, bp, hp) = self.tick(*s, &mut s1, &mut s2);
            *s = svf_select(mode, lp, bp, hp, self.r);
        }
        self.state_1 = s1;
        self.state_2 = s2;
    }
    /// `ProcessAdd<mode>(in, out, size, gain)`.
    #[inline]
    pub fn process_add(&mut self, mode: FilterMode, input: &[f32], out: &mut [f32], gain: f32) {
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        for (o, &i) in out.iter_mut().zip(input.iter()) {
            let (lp, bp, hp) = self.tick(i, &mut s1, &mut s2);
            *o += gain * svf_select(mode, lp, bp, hp, self.r);
        }
        self.state_1 = s1;
        self.state_2 = s2;
    }
    /// `ProcessMultimodeLPtoHP(in, out, size, mode)` for a single sample.
    #[inline]
    pub fn process_multimode_lp_to_hp(&mut self, input: f32, mode: f32) -> f32 {
        let hp_gain = (-mode * 2.0 + 1.0).min(0.0);
        let bp_gain = 1.0 - 2.0 * (mode - 0.5).abs();
        let lp_gain = (1.0 - mode * 2.0).max(0.0);
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        let (lp, bp, hp) = self.tick(input, &mut s1, &mut s2);
        self.state_1 = s1;
        self.state_2 = s2;
        hp_gain * hp + bp_gain * bp + lp_gain * lp
    }
    /// `ProcessMultimode(in, out, size, mode)` for a single sample.
    #[inline]
    pub fn process_multimode(&mut self, input: f32, mode: f32) -> f32 {
        let hp_gain = if mode < 0.5 {
            -mode * 2.0
        } else {
            -2.0 + mode * 2.0
        };
        let lp_gain = if mode < 0.5 { 1.0 - mode * 2.0 } else { 0.0 };
        let bp_gain = if mode < 0.5 { 0.0 } else { mode * 2.0 - 1.0 };
        let (mut s1, mut s2) = (self.state_1, self.state_2);
        let (lp, bp, hp) = self.tick(input, &mut s1, &mut s2);
        self.state_1 = s1;
        self.state_2 = s2;
        hp_gain * hp + bp_gain * bp + lp_gain * lp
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

// ---------------------------------------------------------------------------------------------
// stmlib/dsp/limiter.h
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
        for s in in_out.iter_mut() {
            let x = *s * pre_gain;
            slope(&mut self.peak, x.abs(), 0.05, 0.00002);
            let gain = if self.peak <= 1.0 {
                1.0
            } else {
                1.0 / self.peak
            };
            *s = x * gain * 0.8;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// stmlib/utils/random.h (+ random.cc: rng_state_ = 0x21)
// ---------------------------------------------------------------------------------------------

/// `stmlib::Random`: a single linear congruential generator shared by every Plaits voice, as
/// in C++ (a static member). Unit tests use a per-thread state so they can run in parallel and
/// still be reproducible.
pub mod random {
    #[cfg(not(test))]
    use core::sync::atomic::{AtomicU32, Ordering};

    #[cfg(not(test))]
    static RNG_STATE: AtomicU32 = AtomicU32::new(0x21);

    #[cfg(test)]
    std::thread_local! {
        static RNG_STATE: core::cell::Cell<u32> = const { core::cell::Cell::new(0x21) };
    }

    #[cfg(not(test))]
    #[inline]
    fn load() -> u32 {
        RNG_STATE.load(Ordering::Relaxed)
    }
    #[cfg(not(test))]
    #[inline]
    fn store(v: u32) {
        RNG_STATE.store(v, Ordering::Relaxed)
    }
    #[cfg(test)]
    #[inline]
    fn load() -> u32 {
        RNG_STATE.with(|c| c.get())
    }
    #[cfg(test)]
    #[inline]
    fn store(v: u32) {
        RNG_STATE.with(|c| c.set(v))
    }

    #[inline]
    pub fn state() -> u32 {
        load()
    }
    #[inline]
    pub fn seed(seed: u32) {
        store(seed)
    }
    #[inline]
    pub fn get_word() -> u32 {
        let s = load().wrapping_mul(1664525).wrapping_add(1013904223);
        store(s);
        s
    }
    #[inline]
    pub fn get_sample() -> i16 {
        (get_word() >> 16) as i16
    }
    #[inline]
    pub fn get_float() -> f32 {
        get_word() as f32 / 4294967296.0
    }
}

// ---------------------------------------------------------------------------------------------
// stmlib/utils/buffer_allocator.h
// ---------------------------------------------------------------------------------------------

/// `stmlib::BufferAllocator` over the voice's shared scratch RAM. Instead of pointers it hands
/// out byte offsets into [`SharedRam`], so the owning struct stays freely movable.
pub struct BufferAllocator {
    next: usize,
    size: usize,
}

impl BufferAllocator {
    pub fn new(size: usize) -> Self {
        BufferAllocator { next: 0, size }
    }
    /// `Allocate<T>(n)`: byte offset of `n` items of `item_size` bytes, or `None` when full
    /// (C++ returns NULL; never happens with Plaits' 16 kB budget).
    pub fn allocate(&mut self, item_size: usize, n: usize) -> Option<usize> {
        let bytes = item_size * n;
        if bytes <= self.size - self.next {
            let start = self.next;
            self.next += bytes;
            Some(start)
        } else {
            None
        }
    }
    pub fn allocate_f32(&mut self, n: usize) -> usize {
        self.allocate(4, n).expect("plaits shared buffer exhausted")
    }
    pub fn free(&mut self) {
        self.next = 0;
    }
    pub fn free_bytes(&self) -> usize {
        self.size - self.next
    }
}

/// Size of the scratch RAM shared by all Plaits engines (Surge `TwistOscillator::State::sharedBuffer`).
pub const SHARED_RAM_BYTES: usize = 16384;

/// The scratch RAM all engines share (only the active engine uses it; engines re-initialise
/// what they need in `reset`). 16-byte aligned like the C++ buffer.
#[repr(C, align(16))]
pub struct SharedRam {
    words: [u32; SHARED_RAM_BYTES / 4],
}

impl Default for SharedRam {
    fn default() -> Self {
        SharedRam {
            words: [0; SHARED_RAM_BYTES / 4],
        }
    }
}

impl SharedRam {
    #[inline]
    pub fn ptr(&mut self) -> RamPtr {
        RamPtr {
            base: self.words.as_mut_ptr() as *mut u8,
        }
    }
}

/// A raw view of [`SharedRam`] used while one engine renders. Each engine carves disjoint
/// regions out of it at fixed byte offsets (as `BufferAllocator` laid them out in `init`).
#[derive(Clone, Copy)]
pub struct RamPtr {
    base: *mut u8,
}

impl RamPtr {
    /// # Safety
    /// `off..off + 4 * len` must lie inside the RAM, be 4-byte aligned, and not overlap any
    /// other slice alive at the same time.
    #[inline(always)]
    pub unsafe fn f32s<'a>(self, off: usize, len: usize) -> &'a mut [f32] {
        debug_assert!(off % 4 == 0 && off + 4 * len <= SHARED_RAM_BYTES);
        core::slice::from_raw_parts_mut(self.base.add(off) as *mut f32, len)
    }
    /// # Safety
    /// As [`RamPtr::f32s`], for 16-bit words.
    #[inline(always)]
    pub unsafe fn u16s<'a>(self, off: usize, len: usize) -> &'a mut [u16] {
        debug_assert!(off % 2 == 0 && off + 2 * len <= SHARED_RAM_BYTES);
        core::slice::from_raw_parts_mut(self.base.add(off) as *mut u16, len)
    }
    /// # Safety
    /// As [`RamPtr::f32s`], for any plain-old-data `T` (offset aligned for `T`).
    #[inline(always)]
    pub unsafe fn typed<'a, T>(self, off: usize, len: usize) -> &'a mut [T] {
        debug_assert!(off % core::mem::align_of::<T>() == 0);
        debug_assert!(off + core::mem::size_of::<T>() * len <= SHARED_RAM_BYTES);
        core::slice::from_raw_parts_mut(self.base.add(off) as *mut T, len)
    }
    /// # Safety
    /// As [`RamPtr::f32s`], for bytes.
    #[inline(always)]
    pub unsafe fn bytes<'a>(self, off: usize, len: usize) -> &'a mut [u8] {
        debug_assert!(off + len <= SHARED_RAM_BYTES);
        core::slice::from_raw_parts_mut(self.base.add(off), len)
    }
}
