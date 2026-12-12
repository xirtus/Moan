// SPDX-License-Identifier: MIT
//! Plaits `FxEngine` (12-bit delay memory) and `Diffuser` (Copyright 2016 Emilie Gillet, MIT).

use alloc::vec;
use alloc::vec::Vec;

use crate::bogaudio::dsp::f2i32;
use crate::lumen::stmlib::*;

/// A delay line inside the engine memory: (`base`, `length`).
#[derive(Clone, Copy)]
pub struct DelayLine {
    pub base: i32,
    pub length: i32,
}

/// Lays out delay lines like `Reserve<..>`: each line takes `length + 1` cells.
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

#[inline]
fn decompress(v: u16) -> f32 {
    (v as i16) as f32 / 4096.0
}
#[inline]
fn compress(v: f32) -> u16 {
    clip16(f2i32(v * 4096.0)) as u16
}

pub struct FxEngine {
    buffer: Vec<u16>,
    mask: i32,
    write_ptr: i32,
    lfo: [CosineOscillator; 2],
}

pub struct Context<'a> {
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
    buffer: &'a mut [u16],
    mask: i32,
    write_ptr: i32,
}

impl FxEngine {
    pub fn new(size: usize) -> Self {
        Self { buffer: vec![0; size], mask: size as i32 - 1, write_ptr: 0, lfo: Default::default() }
    }
    pub fn clear(&mut self) {
        self.buffer.iter_mut().for_each(|x| *x = 0);
        self.write_ptr = 0;
    }
    pub fn set_lfo_frequency(&mut self, index: usize, frequency: f32) {
        self.lfo[index].init_approximate(frequency * 32.0);
    }
    pub fn start(&mut self) -> Context<'_> {
        self.write_ptr -= 1;
        if self.write_ptr < 0 {
            self.write_ptr += self.buffer.len() as i32;
        }
        let lfo_value = if self.write_ptr & 31 == 0 {
            [self.lfo[0].next(), self.lfo[1].next()]
        } else {
            [self.lfo[0].value(), self.lfo[1].value()]
        };
        Context {
            accumulator: 0.0,
            previous_read: 0.0,
            lfo_value,
            buffer: &mut self.buffer,
            mask: self.mask,
            write_ptr: self.write_ptr,
        }
    }
}

impl Context<'_> {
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
        self.buffer[i] = compress(self.accumulator);
        self.accumulator *= scale;
    }
    #[inline]
    pub fn write_all_pass(&mut self, d: DelayLine, offset: i32, scale: f32) {
        self.write(d, offset, scale);
        self.accumulator += self.previous_read;
    }
    #[inline]
    pub fn read(&mut self, d: DelayLine, offset: i32, scale: f32) {
        let r = decompress(self.buffer[self.index(d, offset)]);
        self.previous_read = r;
        self.accumulator += r * scale;
    }
    #[inline]
    pub fn lp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator = *state;
    }
    #[inline]
    pub fn hp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator -= *state;
    }
    #[inline]
    pub fn interpolate(&mut self, d: DelayLine, offset: f32, scale: f32) {
        let (oi, of) = integral_fractional(offset);
        let a = decompress(self.buffer[((self.write_ptr + oi + d.base) & self.mask) as usize]);
        let b = decompress(self.buffer[((self.write_ptr + oi + d.base + 1) & self.mask) as usize]);
        let x = a + (b - a) * of;
        self.previous_read = x;
        self.accumulator += x * scale;
    }
    #[inline]
    pub fn interpolate_lfo(&mut self, d: DelayLine, offset: f32, lfo: usize, amplitude: f32, scale: f32) {
        let offset = offset + amplitude * self.lfo_value[lfo];
        self.interpolate(d, offset, scale);
    }
}

pub struct Diffuser {
    engine: FxEngine,
    lp_decay: f32,
}

impl Default for Diffuser {
    fn default() -> Self {
        Self { engine: FxEngine::new(8192), lp_decay: 0.0 }
    }
}

impl Diffuser {
    pub fn init(&mut self) {
        self.engine.set_lfo_frequency(0, 0.3 / 48000.0);
        self.lp_decay = 0.0;
    }
    pub fn clear(&mut self) {
        self.engine.clear();
    }
    pub fn process(&mut self, amount: f32, rt: f32, in_out: &mut [f32]) {
        let [ap1, ap2, ap3, ap4, dapa, dapb, del] = layout([126, 180, 269, 444, 1653, 2010, 3411]);
        const KAP: f32 = 0.625;
        const KLP: f32 = 0.75;
        let mut lp = self.lp_decay;
        for x in in_out.iter_mut() {
            let mut wet = 0.0;
            let mut c = self.engine.start();
            c.read_raw(*x);
            c.read(ap1, TAIL, KAP);
            c.write_all_pass(ap1, 0, -KAP);
            c.read(ap2, TAIL, KAP);
            c.write_all_pass(ap2, 0, -KAP);
            c.read(ap3, TAIL, KAP);
            c.write_all_pass(ap3, 0, -KAP);
            c.interpolate_lfo(ap4, 400.0, 0, 43.0, KAP);
            c.write_all_pass(ap4, 0, -KAP);
            c.interpolate_lfo(del, 3070.0, 0, 340.0, rt);
            c.lp(&mut lp, KLP);
            c.read(dapa, TAIL, -KAP);
            c.write_all_pass(dapa, 0, KAP);
            c.read(dapb, TAIL, KAP);
            c.write_all_pass(dapb, 0, -KAP);
            c.write(del, 0, 2.0);
            c.write_value(&mut wet, 0.0);
            *x += amount * (wet - *x);
        }
        self.lp_decay = lp;
    }
}
