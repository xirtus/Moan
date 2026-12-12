// SPDX-License-Identifier: MIT
//! Clouds (parasites) `FxEngine` with its diffuser, reverb and Hermite pitch shifter
//! (Copyright 2014 Emilie Gillet, MIT; parasites additions by Matthias Puech, MIT).

use alloc::vec;
use alloc::vec::Vec;

use super::resources::LUT_WINDOW;
use super::FloatFrame;
use crate::bogaudio::dsp::f2i32;
use crate::lumen::stmlib::*;
#[allow(unused_imports)]
use super::random::Random;

/// Delay-memory sample format.
pub trait Format {
    type T: Copy + Default;
    fn decompress(v: Self::T) -> f32;
    fn compress(v: f32) -> Self::T;
}

pub struct Bit12;
pub struct Bit16;
pub struct Float32;

impl Format for Bit12 {
    type T = u16;
    #[inline]
    fn decompress(v: u16) -> f32 {
        (v as i16) as f32 / 4096.0
    }
    #[inline]
    fn compress(v: f32) -> u16 {
        clip16(f2i32(v * 4096.0)) as u16
    }
}
impl Format for Bit16 {
    type T = u16;
    #[inline]
    fn decompress(v: u16) -> f32 {
        (v as i16) as f32 / 32768.0
    }
    #[inline]
    fn compress(v: f32) -> u16 {
        clip16(f2i32(v * 32768.0)) as u16
    }
}
impl Format for Float32 {
    type T = f32;
    #[inline]
    fn decompress(v: f32) -> f32 {
        v
    }
    #[inline]
    fn compress(v: f32) -> f32 {
        v
    }
}

#[derive(Clone, Copy)]
pub struct DelayLine {
    pub base: i32,
    pub length: i32,
}

pub fn layout<const N: usize>(lengths: [i32; N]) -> [DelayLine; N] {
    let mut out = [DelayLine { base: 0, length: 0 }; N];
    let mut base = 0;
    for (i, &l) in lengths.iter().enumerate() {
        out[i] = DelayLine { base, length: l };
        base += l + 1;
    }
    out
}

pub const TAIL: i32 = -1;

/// Engine state; the delay memory is passed to `start` so it can be shared.
#[derive(Default)]
pub struct FxEngine {
    size: i32,
    write_ptr: i32,
    lfo: [CosineOscillator; 2],
}

pub struct Context<'a, F: Format> {
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
    buffer: &'a mut [F::T],
    mask: i32,
    write_ptr: i32,
}

impl FxEngine {
    pub fn new(size: i32) -> Self {
        Self { size, write_ptr: 0, lfo: Default::default() }
    }
    pub fn clear<T: Copy + Default>(&mut self, buffer: &mut [T]) {
        buffer[..self.size as usize].iter_mut().for_each(|x| *x = T::default());
        self.write_ptr = 0;
    }
    pub fn set_lfo_frequency(&mut self, index: usize, frequency: f32) {
        self.lfo[index].init_approximate(frequency * 32.0);
    }
    pub fn start<'a, F: Format>(&mut self, buffer: &'a mut [F::T]) -> Context<'a, F> {
        self.write_ptr -= 1;
        if self.write_ptr < 0 {
            self.write_ptr += self.size;
        }
        let lfo_value = if self.write_ptr & 31 == 0 {
            [self.lfo[0].next(), self.lfo[1].next()]
        } else {
            [self.lfo[0].value(), self.lfo[1].value()]
        };
        Context { accumulator: 0.0, previous_read: 0.0, lfo_value, buffer, mask: self.size - 1, write_ptr: self.write_ptr }
    }
}

impl<F: Format> Context<'_, F> {
    #[inline]
    pub fn load(&mut self, v: f32) {
        self.accumulator = v;
    }
    #[inline]
    pub fn read_value(&mut self, v: f32, scale: f32) {
        self.accumulator += v * scale;
    }
    #[inline]
    pub fn read_raw(&mut self, v: f32) {
        self.accumulator += v;
    }
    #[inline]
    pub fn write_to(&mut self, v: &mut f32) {
        *v = self.accumulator;
    }
    #[inline]
    pub fn write_value(&mut self, v: &mut f32, scale: f32) {
        *v = self.accumulator;
        self.accumulator *= scale;
    }
    #[inline]
    fn index(&self, d: DelayLine, offset: i32) -> usize {
        let o = if offset == -1 { d.base + d.length - 1 } else { d.base + offset };
        ((self.write_ptr + o) & self.mask) as usize
    }
    #[inline]
    pub fn write(&mut self, d: DelayLine, offset: i32, scale: f32) {
        let i = self.index(d, offset);
        self.buffer[i] = F::compress(self.accumulator);
        self.accumulator *= scale;
    }
    #[inline]
    pub fn write_all_pass(&mut self, d: DelayLine, offset: i32, scale: f32) {
        self.write(d, offset, scale);
        self.accumulator += self.previous_read;
    }
    #[inline]
    pub fn read(&mut self, d: DelayLine, offset: i32, scale: f32) {
        let r = F::decompress(self.buffer[self.index(d, offset)]);
        self.previous_read = r;
        self.accumulator += r * scale;
    }
    #[inline]
    pub fn lp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator = *state;
    }
    #[inline]
    pub fn interpolate(&mut self, d: DelayLine, offset: f32, scale: f32) {
        let (oi, of) = integral_fractional(offset);
        let a = F::decompress(self.buffer[((self.write_ptr + oi + d.base) & self.mask) as usize]);
        let b = F::decompress(self.buffer[((self.write_ptr + oi + d.base + 1) & self.mask) as usize]);
        let x = a + (b - a) * of;
        self.previous_read = x;
        self.accumulator += x * scale;
    }
    #[inline]
    pub fn hp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator -= *state;
    }
    #[inline]
    pub fn soft_limit(&mut self) {
        self.accumulator = soft_limit(self.accumulator);
    }
    #[inline]
    pub fn interpolate_hermite(&mut self, d: DelayLine, offset: f32, scale: f32) {
        let (oi, t) = integral_fractional(offset);
        let at = |k: i32| F::decompress(self.buffer[((self.write_ptr + oi + d.base + k) & self.mask) as usize]);
        let xm1 = at(-1);
        let x0 = at(0);
        let x1 = at(1);
        let x2 = at(2);
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        let x = (((a * t) - b_neg) * t + c) * t + x0;
        self.previous_read = x;
        self.accumulator += x * scale;
    }
    #[inline]
    pub fn interpolate_hermite_lfo(&mut self, d: DelayLine, offset: f32, lfo: usize, amplitude: f32, scale: f32) {
        let offset = offset + amplitude * self.lfo_value[lfo];
        self.interpolate_hermite(d, offset, scale);
    }
    #[inline]
    pub fn interpolate_lfo(&mut self, d: DelayLine, offset: f32, lfo: usize, amplitude: f32, scale: f32) {
        let offset = offset + amplitude * self.lfo_value[lfo];
        self.interpolate(d, offset, scale);
    }
}

// ---------------------------------------------------------------------------------------------

pub struct Diffuser {
    engine: FxEngine,
    buffer: Vec<f32>,
    amount: f32,
}

impl Default for Diffuser {
    fn default() -> Self {
        Self { engine: FxEngine::new(2048), buffer: vec![0.0; 2048], amount: 0.0 }
    }
}

impl Diffuser {
    pub fn init(&mut self) {
        self.engine.clear(&mut self.buffer);
    }
    pub fn set_amount(&mut self, amount: f32) {
        self.amount = amount;
    }
    pub fn process(&mut self, in_out: &mut [FloatFrame]) {
        let [apl1, apl2, apl3, apl4, apr1, apr2, apr3, apr4] = layout([126, 180, 269, 444, 151, 205, 245, 405]);
        const KAP: f32 = 0.625;
        for f in in_out.iter_mut() {
            let mut c = self.engine.start::<Float32>(&mut self.buffer);
            let mut wet = 0.0;
            c.read_raw(f.l);
            for d in [apl1, apl2, apl3, apl4] {
                c.read(d, TAIL, KAP);
                c.write_all_pass(d, 0, -KAP);
            }
            c.write_value(&mut wet, 0.0);
            f.l += self.amount * (wet - f.l);
            c.read_raw(f.r);
            for d in [apr1, apr2, apr3, apr4] {
                c.read(d, TAIL, KAP);
                c.write_all_pass(d, 0, -KAP);
            }
            c.write_value(&mut wet, 0.0);
            f.r += self.amount * (wet - f.r);
        }
    }
}

pub struct Reverb {
    engine: FxEngine,
    buffer: Vec<u16>,
    amount: f32,
    input_gain: f32,
    reverb_time: f32,
    diffusion: f32,
    lp: f32,
    lp_decay_1: f32,
    lp_decay_2: f32,
}

impl Default for Reverb {
    fn default() -> Self {
        Self {
            engine: FxEngine::new(16384),
            buffer: vec![0; 16384],
            amount: 0.0,
            input_gain: 0.0,
            reverb_time: 0.0,
            diffusion: 0.0,
            lp: 0.0,
            lp_decay_1: 0.0,
            lp_decay_2: 0.0,
        }
    }
}

impl Reverb {
    pub fn init(&mut self) {
        self.engine.clear(&mut self.buffer);
        self.engine.set_lfo_frequency(0, 0.5 / 32000.0);
        self.engine.set_lfo_frequency(1, 0.3 / 32000.0);
        self.lp = 0.7;
        self.diffusion = 0.625;
    }
    pub fn set_amount(&mut self, v: f32) {
        self.amount = v;
    }
    pub fn set_input_gain(&mut self, v: f32) {
        self.input_gain = v;
    }
    pub fn set_time(&mut self, v: f32) {
        self.reverb_time = v;
    }
    pub fn set_diffusion(&mut self, v: f32) {
        self.diffusion = v;
    }
    pub fn set_lp(&mut self, v: f32) {
        self.lp = v;
    }
    pub fn process(&mut self, in_out: &mut [FloatFrame]) {
        let [ap1, ap2, ap3, ap4, dap1a, dap1b, del1, dap2a, dap2b, del2] =
            layout([113, 162, 241, 399, 1653, 2038, 3411, 1913, 1663, 4782]);
        let kap = self.diffusion;
        let klp = self.lp;
        let krt = self.reverb_time;
        let amount = self.amount;
        let gain = self.input_gain;
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;
        for f in in_out.iter_mut() {
            let mut wet = 0.0;
            let mut apout = 0.0;
            let mut c = self.engine.start::<Bit12>(&mut self.buffer);
            c.interpolate_lfo(ap1, 10.0, 0, 60.0, 1.0);
            c.write(ap1, 100, 0.0);
            c.read_value(f.l + f.r, gain);
            c.read(ap1, TAIL, kap);
            c.write_all_pass(ap1, 0, -kap);
            c.read(ap2, TAIL, kap);
            c.write_all_pass(ap2, 0, -kap);
            c.read(ap3, TAIL, kap);
            c.write_all_pass(ap3, 0, -kap);
            c.read(ap4, TAIL, kap);
            c.write_all_pass(ap4, 0, -kap);
            c.write_to(&mut apout);
            c.load(apout);
            c.interpolate_lfo(del2, 4680.0, 1, 100.0, krt);
            c.lp(&mut lp_1, klp);
            c.read(dap1a, TAIL, -kap);
            c.write_all_pass(dap1a, 0, kap);
            c.read(dap1b, TAIL, kap);
            c.write_all_pass(dap1b, 0, -kap);
            c.write(del1, 0, 2.0);
            c.write_value(&mut wet, 0.0);
            f.l += (wet - f.l) * amount;
            c.load(apout);
            c.read(del1, TAIL, krt);
            c.lp(&mut lp_2, klp);
            c.read(dap2a, TAIL, kap);
            c.write_all_pass(dap2a, 0, -kap);
            c.read(dap2b, TAIL, -kap);
            c.write_all_pass(dap2b, 0, kap);
            c.write(del2, 0, 2.0);
            c.write_value(&mut wet, 0.0);
            f.r += (wet - f.r) * amount;
        }
        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
    }
}

/// Pitch shifter; its 4096-sample delay memory is shared with the correlator.
pub struct PitchShifter {
    engine: FxEngine,
    phase: f32,
    ratio: f32,
    size: f32,
    dry_wet: f32,
}

impl Default for PitchShifter {
    fn default() -> Self {
        Self { engine: FxEngine::new(4096), phase: 0.0, ratio: 0.0, size: 0.0, dry_wet: 0.0 }
    }
}

impl PitchShifter {
    pub fn init(&mut self, mem: &mut [u16]) {
        self.engine.clear(mem);
        self.phase = 0.0;
        self.size = 2047.0;
        self.dry_wet = 0.0;
    }
    pub fn set_dry_wet(&mut self, v: f32) {
        self.dry_wet = v;
    }
    pub fn clear(&mut self, mem: &mut [u16]) {
        self.engine.clear(mem);
    }
    pub fn set_ratio(&mut self, r: f32) {
        self.ratio = r;
    }
    pub fn set_size(&mut self, size: f32) {
        let target_size = 128.0 + (2047.0 - 128.0) * size * size * size;
        one_pole(&mut self.size, target_size, 0.05);
    }
    pub fn process(&mut self, mem: &mut [u16], io: &mut [FloatFrame]) {
        let [left, right] = layout([2047, 2047]);
        for f in io.iter_mut() {
            let mut c = self.engine.start::<Bit16>(mem);
            self.phase += (1.0 - self.ratio) / self.size;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            if self.phase <= 0.0 {
                self.phase += 1.0;
            }
            let mut tri = 2.0 * if self.phase >= 0.5 { 1.0 - self.phase } else { self.phase };
            tri = interpolate(&LUT_WINDOW, tri, (LUT_WINDOW.len() - 1) as f32);
            let phase = self.phase * self.size;
            let mut half = phase + self.size * 0.5;
            if half >= self.size {
                half -= self.size;
            }
            c.read_value(f.l, 1.0);
            c.write(left, 0, 0.0);
            let mut wet = 0.0;
            c.interpolate_hermite(left, phase, tri);
            c.interpolate_hermite(left, half, 1.0 - tri);
            c.write_value(&mut wet, 0.0);
            f.l += (wet - f.l) * self.dry_wet;
            c.read_value(f.r, 1.0);
            c.write(right, 0, 0.0);
            c.interpolate_hermite(right, phase, tri);
            c.interpolate_hermite(right, half, 1.0 - tri);
            c.write_value(&mut wet, 0.0);
            f.r += (wet - f.r) * self.dry_wet;
        }
    }
}
