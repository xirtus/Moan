// SPDX-License-Identifier: MIT
//! Braids macro oscillator DSP (Mutable Instruments, MIT, Copyright 2012 Emilie Gillet),
//! ported to Rust with the same fixed-point arithmetic (C integer promotions, truncating
//! stores and x86 wrapping behaviour are reproduced on purpose).

pub mod resources;
pub mod analog;
pub mod digital;
pub mod macro_osc;

use resources::*;

// ---------------------------------------------------------------- stmlib/utils/dsp.h

#[inline(always)]
pub fn interp824_i16(t: &[i16], phase: u32) -> i16 {
    let i = (phase >> 24) as usize;
    let a = t[i] as i32;
    let b = t[i + 1] as i32;
    a.wrapping_add((b - a).wrapping_mul(((phase >> 8) & 0xffff) as i32) >> 16) as i16
}

#[inline(always)]
pub fn interp824_u16(t: &[u16], phase: u32) -> u16 {
    let i = (phase >> 24) as usize;
    let a = t[i] as u32;
    let b = t[i + 1] as u32;
    a.wrapping_add(b.wrapping_sub(a).wrapping_mul((phase >> 8) & 0xffff) >> 16) as u16
}

#[inline(always)]
pub fn interp824_u8(t: &[u8], phase: u32) -> i16 {
    let i = (phase >> 24) as usize;
    let a = t[i] as i32;
    let b = t[i + 1] as i32;
    ((a << 8).wrapping_add((b - a).wrapping_mul((phase & 0xffffff) as i32) >> 16) - 32768) as i16
}

#[inline(always)]
pub fn interp88_i16(t: &[i16], index: u16) -> i16 {
    let i = (index >> 8) as usize;
    let a = t[i] as i32;
    let b = t[i + 1] as i32;
    (a + ((b - a) * (index & 0xff) as i32 >> 8)) as i16
}

#[inline(always)]
pub fn interp1022(t: &[i16], phase: u32) -> i16 {
    let i = (phase >> 22) as usize;
    let a = t[i] as i32;
    let b = t[i + 1] as i32;
    a.wrapping_add((b - a).wrapping_mul(((phase >> 6) & 0xffff) as i32) >> 16) as i16
}

#[inline(always)]
pub fn crossfade_i16(ta: &[i16], tb: &[i16], phase: u32, balance: u16) -> i16 {
    let a = interp824_i16(ta, phase) as i32;
    let b = interp824_i16(tb, phase) as i32;
    a.wrapping_add((b - a).wrapping_mul(balance as i32) >> 16) as i16
}

#[inline(always)]
pub fn crossfade_u8(ta: &[u8], tb: &[u8], phase: u32, balance: u16) -> i16 {
    let a = interp824_u8(ta, phase) as i32;
    let b = interp824_u8(tb, phase) as i32;
    a.wrapping_add((b - a).wrapping_mul(balance as i32) >> 16) as i16
}

#[inline(always)]
pub fn mix(a: i16, b: i16, balance: u16) -> i16 {
    ((a as i32).wrapping_mul(65535 - balance as i32).wrapping_add((b as i32).wrapping_mul(balance as i32)) >> 16) as i16
}

#[inline(always)]
pub fn clip(x: i32) -> i32 {
    x.clamp(-32767, 32767)
}

/// The 129-byte wave `index` of `WT_WAVES`.
#[inline(always)]
pub fn wt_wave(index: usize) -> &'static [u8] {
    &WT_WAVES[index * 129..index * 129 + 129]
}

// ---------------------------------------------------------------- parameter_interpolation.h

/// BEGIN/INTERPOLATE for a single int16 parameter.
pub struct ParamInterp {
    start: i32,
    delta: i32,
    increment: i32,
    xfade: i32,
}

impl ParamInterp {
    #[inline(always)]
    pub fn new(previous: i16, current: i16, size: usize) -> Self {
        ParamInterp {
            start: previous as i32,
            delta: current as i32 - previous as i32,
            increment: 32767 / size as i32,
            xfade: 0,
        }
    }
    #[inline(always)]
    pub fn next(&mut self) -> i32 {
        self.xfade += self.increment;
        self.start.wrapping_add(self.delta.wrapping_mul(self.xfade) >> 15)
    }
}

/// BEGIN/INTERPOLATE_PHASE_INCREMENT.
pub struct PhaseIncInterp {
    pub value: u32,
    inc: u32,
}

impl PhaseIncInterp {
    #[inline(always)]
    pub fn new(previous: u32, current: u32, size: usize) -> Self {
        let size = size as u32;
        let inc = if previous < current { (current - previous) / size } else { !((previous - current) / size) };
        PhaseIncInterp { value: previous, inc }
    }
    #[inline(always)]
    pub fn next(&mut self) -> u32 {
        self.value = self.value.wrapping_add(self.inc);
        self.value
    }
}

// ---------------------------------------------------------------- svf.h

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SvfMode {
    Lp,
    #[default]
    Bp,
    Hp,
}

#[derive(Default)]
pub struct Svf {
    dirty: bool,
    frequency: i16,
    resonance: i16,
    punch: i32,
    f: i32,
    damp: i32,
    lp: i32,
    bp: i32,
    mode: SvfMode,
}

impl Svf {
    pub fn init(&mut self) {
        self.lp = 0;
        self.bp = 0;
        self.frequency = 33 << 7;
        self.resonance = 16384;
        self.dirty = true;
        self.punch = 0;
        self.mode = SvfMode::Bp;
    }
    pub fn set_frequency(&mut self, frequency: i16) {
        self.dirty = self.dirty || self.frequency != frequency;
        self.frequency = frequency;
    }
    pub fn set_resonance(&mut self, resonance: i16) {
        self.resonance = resonance;
        self.dirty = true;
    }
    pub fn set_punch(&mut self, punch: u16) {
        self.punch = ((punch as u32 * punch as u32) >> 24) as i32;
    }
    pub fn set_mode(&mut self, mode: SvfMode) {
        self.mode = mode;
    }
    #[inline]
    pub fn process(&mut self, input: i32) -> i32 {
        if self.dirty {
            self.f = interp824_u16(&LUT_SVF_CUTOFF, (self.frequency as i32).wrapping_shl(17) as u32) as i32;
            self.damp = interp824_u16(&LUT_SVF_DAMP, (self.resonance as i32).wrapping_shl(17) as u32) as i32;
            self.dirty = false;
        }
        let mut f = self.f;
        let mut damp = self.damp;
        if self.punch != 0 {
            let punch_signal = if self.lp > 4096 { self.lp } else { 2048 };
            f = f.wrapping_add(((punch_signal >> 4).wrapping_mul(self.punch)) >> 9);
            damp = damp.wrapping_add((punch_signal - 2048) >> 3);
        }
        let notch = input.wrapping_sub(self.bp.wrapping_mul(damp) >> 15);
        self.lp = clip(self.lp.wrapping_add(f.wrapping_mul(self.bp) >> 15));
        let hp = notch.wrapping_sub(self.lp);
        self.bp = clip(self.bp.wrapping_add(f.wrapping_mul(hp) >> 15));
        match self.mode {
            SvfMode::Bp => self.bp,
            SvfMode::Hp => hp,
            SvfMode::Lp => self.lp,
        }
    }
}

// ---------------------------------------------------------------- excitation.h

#[derive(Default)]
pub struct Excitation {
    delay: u32,
    decay: u32,
    counter: i32,
    state: i32,
    level: i32,
}

impl Excitation {
    pub fn init(&mut self) {
        self.delay = 0;
        self.decay = 4093;
        self.counter = 0;
        self.state = 0;
    }
    pub fn set_delay(&mut self, delay: u16) {
        self.delay = delay as u32;
    }
    pub fn set_decay(&mut self, decay: u16) {
        self.decay = decay as u32;
    }
    pub fn trigger(&mut self, level: i32) {
        self.level = level;
        self.counter = self.delay as i32 + 1;
    }
    pub fn done(&self) -> bool {
        self.counter == 0
    }
    #[inline]
    pub fn process(&mut self) -> i32 {
        self.state = ((self.state as u32).wrapping_mul(self.decay) >> 12) as i32;
        if self.counter > 0 {
            self.counter -= 1;
            if self.counter == 0 {
                self.state = self.state.wrapping_add(self.level.wrapping_abs());
            }
        }
        if self.level < 0 { self.state.wrapping_neg() } else { self.state }
    }
}

// ---------------------------------------------------------------- signature_waveshaper.h

pub struct SignatureWaveshaper {
    transfer: [i32; 257],
}

impl Default for SignatureWaveshaper {
    fn default() -> Self {
        SignatureWaveshaper { transfer: [0; 257] }
    }
}

impl SignatureWaveshaper {
    pub fn init(&mut self, mut seed: u32) {
        let skew = (seed & 15) as i32;
        seed >>= 4;
        let sigmoid_strength = (seed & 31) as i32;
        seed >>= 5;
        let mut bumplets_frequency = (seed & 3) as i32;
        seed >>= 2;
        bumplets_frequency += 3;
        let mut bumplets_width = (seed & 7) as i32;
        bumplets_width += 1;
        bumplets_width <<= 7;
        bumplets_width *= bumplets_width;
        for i in 0..256i32 {
            let mut x = ((i - 128) << 8) as i16;
            let x_skew = (i * i - 32768) as i16;
            x = mix(x, x_skew, (skew << 11) as u16);
            let xi = x as i32;
            let sigmoid = (xi * (8192 + (sigmoid_strength << 10)) / (8192 + (sigmoid_strength * xi.abs() >> 5))) as i16;
            let bumplets = WAV_SINE[((i * bumplets_frequency) & 255) as usize];
            let mut bumplet_gain = (xi * xi / bumplets_width + 16) as u16;
            bumplet_gain = (32768 * 128 / (128 + bumplet_gain as i32)) as u16;
            self.transfer[i as usize] = mix(sigmoid, bumplets, bumplet_gain) as i32;
        }
        self.transfer[256] = self.transfer[255];
    }
    #[inline]
    pub fn transform(&self, sample: i16) -> i32 {
        let i = (sample as i32 + 32768) as u16;
        let a = self.transfer[(i >> 8) as usize];
        let b = self.transfer[(i >> 8) as usize + 1];
        a + ((b - a) * (i & 0xff) as i32 >> 8)
    }
}

// ---------------------------------------------------------------- vco_jitter_source.h

#[derive(Default)]
pub struct VcoJitterSource {
    phase_step: u32,
    phase: u32,
    external_temperature: i32,
    room_temperature: i32,
}

impl VcoJitterSource {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    pub fn render(&mut self, intensity: i32) -> i16 {
        let toss = super::stmlib::Random::get_word() as u16;
        if toss == 0 {
            self.phase_step = self.phase_step.wrapping_mul(1664525).wrapping_add(1013904223);
            self.phase = self.phase.wrapping_add((self.phase_step >> 16).wrapping_mul(self.phase_step >> 16));
            self.external_temperature = (WAV_SINE[(self.phase >> 24) as usize] as i32) << 8;
        }
        self.room_temperature += (self.external_temperature - self.room_temperature) >> 16;
        (self.room_temperature.wrapping_mul(intensity) >> 19) as i16
    }
}
