// SPDX-License-Identifier: GPL-3.0-or-later
//! The pieces of Mutable Instruments **stmlib** that Clouds uses: `dsp/dsp.h`, `dsp/units.h`,
//! `dsp/rsqrt.h`, `dsp/atan.h`, `dsp/filter.h` (`Svf`), `dsp/parameter_interpolator.h`,
//! `dsp/cosine_oscillator.h`, `utils/random.h` and `utils/buffer_allocator.h`.
//! stmlib is Copyright 2012-2014 Emilie Gillet (Mutable Instruments), MIT licence (see NOTICE.md).
//! Compiled as in Surge (`TEST` defined: portable `Clip16`).
//! TODO(dedupe): the twist crate carries its own copy of most of this; move both to core::bb.
#![allow(dead_code)]

use super::mem::Ptr;
use super::resources::{ATAN_LUT, LUT_PITCH_RATIO_HIGH, LUT_PITCH_RATIO_LOW};
#[allow(unused_imports)]
use symp_riptide_core::util::*;

// ---------------------------------------------------------------------------------------------
// dsp/dsp.h
// ---------------------------------------------------------------------------------------------

/// `MAKE_INTEGRAL_FRACTIONAL(x)`: `int32_t` truncation and the remaining fraction.
#[inline(always)]
pub fn integral_fractional(x: f32) -> (i32, f32) {
    let i = x as i32;
    (i, x - i as f32)
}

/// `stmlib::Interpolate` on a table. An index of exactly 1.0 reads one element past the table
/// in C++ (multiplied by a zero fraction); that read is clamped here.
#[inline]
pub fn interpolate(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let last = table.len() - 1;
    let i = (i.max(0) as usize).min(last);
    let a = table[i];
    let b = table[(i + 1).min(last)];
    a + (b - a) * f
}

#[inline(always)]
pub fn one_pole(out: &mut f32, input: f32, coefficient: f32) {
    *out += coefficient * (input - *out);
}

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
pub fn clip16(x: i32) -> i32 {
    x.clamp(-32768, 32767)
}

/// `SoftConvert`: soft-limit and convert to 16 bit.
#[inline(always)]
pub fn soft_convert(x: f32) -> i16 {
    clip16((soft_limit(x * 0.5) * 32768.0) as i32) as i16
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
// dsp/units.h
// ---------------------------------------------------------------------------------------------

/// `SemitonesToRatio`. The tables cover semitones in [-128, 128); upstream reads past the end
/// for out-of-range input (undefined behaviour), clamped here.
#[inline]
pub fn semitones_to_ratio(semitones: f32) -> f32 {
    let pitch = semitones + 128.0;
    let (i, f) = integral_fractional(pitch);
    let hi = LUT_PITCH_RATIO_HIGH[i.clamp(0, 255) as usize];
    let lo = LUT_PITCH_RATIO_LOW[((f * 256.0) as i32).clamp(0, 255) as usize];
    hi * lo
}

// ---------------------------------------------------------------------------------------------
// dsp/rsqrt.h, dsp/atan.h
// ---------------------------------------------------------------------------------------------

#[inline]
pub fn fast_rsqrt_carmack(x: f32) -> f32 {
    let mut i = x.to_bits();
    i = 0x5f3759df_u32.wrapping_sub(i >> 1);
    let y = f32::from_bits(i);
    let x2 = x * 0.5;
    y * (1.5 - (x2 * y * y))
}

/// `fast_atan2r`: 16-bit angle of (x, y), magnitude in `r`.
#[inline]
pub fn fast_atan2r(y: f32, x: f32, r: &mut f32) -> u16 {
    let squared_magnitude = x * x + y * y;
    if squared_magnitude == 0.0 {
        *r = 0.0;
        return 0;
    }
    let rinv = fast_rsqrt_carmack(squared_magnitude);
    *r = rinv * squared_magnitude;
    let sign_mask = 0x8000_0000u32;
    let ux_s = sign_mask & x.to_bits();
    let uy_s = sign_mask & y.to_bits();
    let quadrant = (!ux_s & uy_s) >> 29 | ux_s >> 30;
    let x = x.abs();
    let y = y.abs();
    let lut = |v: f32| ATAN_LUT[((v * rinv * 512.0 + 0.5) as u32).min(512) as usize];
    let mut angle: u16 = if y > x {
        16384u16.wrapping_sub(lut(x))
    } else {
        lut(y)
    };
    if ux_s ^ uy_s != 0 {
        angle = angle.wrapping_neg();
    }
    angle.wrapping_add((quadrant << 14) as u16)
}

// ---------------------------------------------------------------------------------------------
// dsp/parameter_interpolator.h
// ---------------------------------------------------------------------------------------------

/// `ParameterInterpolator`. The C++ destructor writes the value back to the state; here the
/// caller stores [`ParameterInterpolator::value`] back explicitly.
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
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        self.value += self.increment;
        self.value
    }
}

// ---------------------------------------------------------------------------------------------
// dsp/cosine_oscillator.h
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
// dsp/filter.h
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
}

const M_PI: f64 = core::f64::consts::PI;
const M_PI_F: f32 = core::f32::consts::PI;
// `const float a = 3.260e-01 * M_PI_POW_3;`: the macros expand to a left-to-right double product.
const DIRTY_A: f32 = (3.736e-01 * M_PI * M_PI * M_PI) as f32;
const FAST_A: f32 = (3.260e-01 * M_PI * M_PI * M_PI) as f32;
const FAST_B: f32 = (1.823e-01 * M_PI * M_PI * M_PI * M_PI * M_PI) as f32;

/// `OnePole::tan<FREQUENCY_FAST>`.
#[inline(always)]
pub fn tan_fast(f: f32) -> f32 {
    let f2 = f * f;
    f * (M_PI_F + f2 * (FAST_A + FAST_B * f2))
}

/// `OnePole::tan<FREQUENCY_DIRTY>`.
#[inline(always)]
pub fn tan_dirty(f: f32) -> f32 {
    f * (M_PI_F + DIRTY_A * f * f)
}

/// `stmlib::Svf`, the modes and entry points Clouds uses.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    g: f32,
    r: f32,
    h: f32,
    state_1: f32,
    state_2: f32,
}

impl Svf {
    pub fn init(&mut self) {
        self.g = tan_dirty(0.01);
        self.r = 1.0 / 100.0;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
        self.state_1 = 0.0;
        self.state_2 = 0.0;
    }
    /// `set(const Svf&)`: copy the coefficients.
    #[inline]
    pub fn set(&mut self, f: &Svf) {
        self.g = f.g;
        self.r = f.r;
        self.h = f.h;
    }
    /// `set_f_q<FREQUENCY_FAST>`.
    #[inline]
    pub fn set_f_q_fast(&mut self, f: f32, resonance: f32) {
        self.g = tan_fast(f);
        self.r = 1.0 / resonance;
        self.h = 1.0 / (1.0 + self.r * self.g + self.g * self.g);
    }
    /// `Process<mode>(in, out, size, stride)` in place on channel `ch` of a frame buffer.
    #[inline]
    pub fn process_frames(&mut self, mode: FilterMode, frames: &mut [[f32; 2]], ch: usize) {
        let (g, r, h) = (self.g, self.r, self.h);
        let mut state_1 = self.state_1;
        let mut state_2 = self.state_2;
        for fr in frames.iter_mut() {
            let hp = (fr[ch] - r * state_1 - g * state_1 - state_2) * h;
            let bp = g * hp + state_1;
            state_1 = g * hp + bp;
            let lp = g * bp + state_2;
            state_2 = g * bp + lp;
            fr[ch] = if mode == FilterMode::LowPass { lp } else { hp };
        }
        self.state_1 = state_1;
        self.state_2 = state_2;
    }
}

// ---------------------------------------------------------------------------------------------
// utils/random.h
// ---------------------------------------------------------------------------------------------

/// `stmlib::Random`. Upstream this is one process-wide static (seeded 0x21) shared by every
/// eurorack module instance; here each Clouds processor owns its own generator, seeded the same.
#[derive(Clone, Copy)]
pub struct Random {
    pub state: u32,
}

impl Default for Random {
    fn default() -> Self {
        Random { state: 0x21 }
    }
}

impl Random {
    #[inline]
    pub fn get_word(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.state
    }
    #[inline]
    pub fn get_sample(&mut self) -> i16 {
        (self.get_word() >> 16) as i16
    }
    #[inline]
    pub fn get_float(&mut self) -> f32 {
        self.get_word() as f32 / 4294967296.0
    }
}

// ---------------------------------------------------------------------------------------------
// utils/buffer_allocator.h
// ---------------------------------------------------------------------------------------------

/// `BufferAllocator` over a region of a [`super::mem::Mem`] arena; allocations are byte offsets
/// and a failed allocation is `Ptr::NULL`, as upstream returns `NULL`.
pub struct BufferAllocator {
    next: Ptr,
    free: usize,
}

impl BufferAllocator {
    pub fn new(buffer: Ptr, size: usize) -> Self {
        BufferAllocator {
            next: buffer,
            free: if buffer.is_null() { 0 } else { size },
        }
    }
    pub fn allocate(&mut self, elem_size: usize, n: usize) -> Ptr {
        let bytes = elem_size * n;
        if bytes <= self.free {
            let start = self.next;
            self.next = self.next.add(bytes);
            self.free -= bytes;
            start
        } else {
            Ptr::NULL
        }
    }
    pub fn free(&self) -> usize {
        self.free
    }
}
