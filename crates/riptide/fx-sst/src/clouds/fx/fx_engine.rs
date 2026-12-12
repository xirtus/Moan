// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/fx/fx_engine.h` (Copyright 2014 Emilie Gillet, MIT licence; see
//! NOTICE.md). The delay memory lives in the processor arena; `FMT` is the storage format
//! (0 = `FORMAT_12_BIT`, 1 = `FORMAT_16_BIT`, both as `uint16_t`; 2 = `FORMAT_32_BIT`, `float`).
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::stmlib::{clip16, integral_fractional, CosineOscillator};

pub const FORMAT_12_BIT: u8 = 0;
pub const FORMAT_16_BIT: u8 = 1;
pub const FORMAT_32_BIT: u8 = 2;

/// One `DelayLine<Memory, index>`: its base offset and length in the engine memory.
#[derive(Clone, Copy)]
pub struct DelayLine {
    pub base: i32,
    pub length: i32,
}

/// The `Reserve<l0, Reserve<l1, ...>>` layout: line k starts after lines 0..k plus one guard
/// sample each.
pub const fn delay_lines<const N: usize>(lengths: [i32; N]) -> [DelayLine; N] {
    let mut out = [DelayLine { base: 0, length: 0 }; N];
    let mut base = 0;
    let mut i = 0;
    while i < N {
        out[i] = DelayLine {
            base,
            length: lengths[i],
        };
        base += lengths[i] + 1;
        i += 1;
    }
    out
}

pub struct FxEngine<const SIZE: usize, const FMT: u8> {
    write_ptr: i32,
    buffer: Ptr,
    lfo: [CosineOscillator; 2],
}

impl<const SIZE: usize, const FMT: u8> Default for FxEngine<SIZE, FMT> {
    fn default() -> Self {
        FxEngine {
            write_ptr: 0,
            buffer: Ptr::NULL,
            lfo: [CosineOscillator::default(); 2],
        }
    }
}

const fn elem_size(fmt: u8) -> usize {
    if fmt == FORMAT_32_BIT {
        4
    } else {
        2
    }
}

impl<const SIZE: usize, const FMT: u8> FxEngine<SIZE, FMT> {
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr) {
        self.buffer = buffer;
        self.clear(mem);
    }

    pub fn clear(&mut self, mem: &mut Mem) {
        mem.fill_bytes(self.buffer, SIZE * elem_size(FMT), 0);
        self.write_ptr = 0;
    }

    pub fn set_lfo_frequency(&mut self, index: usize, frequency: f32) {
        self.lfo[index].init_approximate(frequency * 32.0);
    }

    #[inline]
    pub fn start(&mut self, c: &mut Context<SIZE, FMT>) {
        self.write_ptr -= 1;
        if self.write_ptr < 0 {
            self.write_ptr += SIZE as i32;
        }
        c.accumulator = 0.0;
        c.previous_read = 0.0;
        c.buffer = self.buffer;
        c.write_ptr = self.write_ptr;
        if (self.write_ptr & 31) == 0 {
            c.lfo_value[0] = self.lfo[0].next();
            c.lfo_value[1] = self.lfo[1].next();
        } else {
            c.lfo_value[0] = self.lfo[0].value();
            c.lfo_value[1] = self.lfo[1].value();
        }
    }
}

pub struct Context<const SIZE: usize, const FMT: u8> {
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
    buffer: Ptr,
    write_ptr: i32,
}

impl<const SIZE: usize, const FMT: u8> Default for Context<SIZE, FMT> {
    fn default() -> Self {
        Context {
            accumulator: 0.0,
            previous_read: 0.0,
            lfo_value: [0.0; 2],
            buffer: Ptr::NULL,
            write_ptr: 0,
        }
    }
}

impl<const SIZE: usize, const FMT: u8> Context<SIZE, FMT> {
    const MASK: i32 = SIZE as i32 - 1;

    #[inline(always)]
    fn get(&self, mem: &Mem, idx: i32) -> f32 {
        let i = (idx & Self::MASK) as isize;
        match FMT {
            FORMAT_12_BIT => mem.i16(self.buffer, i) as f32 / 4096.0,
            FORMAT_16_BIT => mem.i16(self.buffer, i) as f32 / 32768.0,
            _ => mem.f32(self.buffer, i),
        }
    }

    #[inline(always)]
    fn put(&self, mem: &mut Mem, idx: i32, v: f32) {
        let i = (idx & Self::MASK) as isize;
        match FMT {
            FORMAT_12_BIT => mem.set_i16(self.buffer, i, clip16((v * 4096.0) as i32) as i16),
            FORMAT_16_BIT => mem.set_i16(self.buffer, i, clip16((v * 32768.0) as i32) as i16),
            _ => mem.set_f32(self.buffer, i, v),
        }
    }

    #[inline(always)]
    pub fn load(&mut self, value: f32) {
        self.accumulator = value;
    }
    #[inline(always)]
    pub fn read_value(&mut self, value: f32, scale: f32) {
        self.accumulator += value * scale;
    }
    #[inline(always)]
    pub fn read_value1(&mut self, value: f32) {
        self.accumulator += value;
    }
    #[inline(always)]
    pub fn write_value(&mut self, value: &mut f32) {
        *value = self.accumulator;
    }
    #[inline(always)]
    pub fn write_value_scale(&mut self, value: &mut f32, scale: f32) {
        *value = self.accumulator;
        self.accumulator *= scale;
    }

    #[inline(always)]
    fn index(&self, d: DelayLine, offset: i32) -> i32 {
        if offset == -1 {
            self.write_ptr + d.base + d.length - 1
        } else {
            self.write_ptr + d.base + offset
        }
    }

    #[inline(always)]
    pub fn write(&mut self, mem: &mut Mem, d: DelayLine, offset: i32, scale: f32) {
        self.put(mem, self.index(d, offset), self.accumulator);
        self.accumulator *= scale;
    }

    #[inline(always)]
    pub fn write_all_pass(&mut self, mem: &mut Mem, d: DelayLine, offset: i32, scale: f32) {
        self.write(mem, d, offset, scale);
        self.accumulator += self.previous_read;
    }

    #[inline(always)]
    pub fn read(&mut self, mem: &Mem, d: DelayLine, offset: i32, scale: f32) {
        let r = self.get(mem, self.index(d, offset));
        self.previous_read = r;
        self.accumulator += r * scale;
    }

    #[inline(always)]
    pub fn lp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator = *state;
    }

    #[inline(always)]
    pub fn interpolate(&mut self, mem: &Mem, d: DelayLine, offset: f32, scale: f32) {
        let (oi, of) = integral_fractional(offset);
        let a = self.get(mem, self.write_ptr + oi + d.base);
        let b = self.get(mem, self.write_ptr + oi + d.base + 1);
        let x = a + (b - a) * of;
        self.previous_read = x;
        self.accumulator += x * scale;
    }

    #[inline(always)]
    pub fn interpolate_lfo(
        &mut self,
        mem: &Mem,
        d: DelayLine,
        offset: f32,
        lfo: usize,
        amplitude: f32,
        scale: f32,
    ) {
        let offset = offset + amplitude * self.lfo_value[lfo];
        self.interpolate(mem, d, offset, scale);
    }
}
