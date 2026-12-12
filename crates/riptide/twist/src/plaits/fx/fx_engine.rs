// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/fx/fx_engine.h` (Copyright 2014 Emilie Gillet, MIT licence).
//! Base class for building reverbs: a circular buffer of compressed samples with an
//! accumulator-style "context". Only the 12-bit format is used by Plaits (the diffuser).
//! Delay lines are described by `(base, length)` pairs computed as the C++ `Reserve<>` chain
//! does (`base[n] = base[n-1] + length[n-1] + 1`).
use crate::plaits::stmlib::*;

/// `DataType<FORMAT_12_BIT>::Decompress`.
#[inline(always)]
pub fn decompress_12(value: u16) -> f32 {
    value as i16 as f32 / 4096.0
}

/// `DataType<FORMAT_12_BIT>::Compress`.
#[inline(always)]
pub fn compress_12(value: f32) -> u16 {
    clip16((value * 4096.0) as i32) as u16
}

#[derive(Clone, Copy)]
pub enum LfoIndex {
    Lfo1 = 0,
    Lfo2 = 1,
}

#[derive(Clone, Copy, Default)]
pub struct DelayLine {
    pub base: i32,
    pub length: i32,
}

/// Lay out delay lines like `Reserve<l0, Reserve<l1, ...>>` + `DelayLine<Memory, i>`.
pub const fn reserve<const N: usize>(lengths: [i32; N]) -> [DelayLine; N] {
    let mut out = [DelayLine { base: 0, length: 0 }; N];
    let mut i = 0;
    let mut base = 0;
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

/// `FxEngine<size, FORMAT_12_BIT>`; the buffer lives in the voice's shared RAM and is passed
/// to [`FxEngine::start`] each sample.
#[derive(Clone, Copy, Default)]
pub struct FxEngine<const SIZE: usize> {
    write_ptr: i32,
    lfo: [CosineOscillator; 2],
}

/// `FxEngine::Context`.
pub struct Context<'a> {
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
    buffer: &'a mut [u16],
    write_ptr: i32,
    mask: i32,
}

impl<const SIZE: usize> FxEngine<SIZE> {
    const MASK: i32 = SIZE as i32 - 1;

    pub fn init(&mut self) {
        // C++ `Init` only stores the buffer pointer; write_ptr_ is set by Clear() (called from
        // the engine's Reset) and the second LFO is never initialised (zero here).
    }

    pub fn clear(&mut self, buffer: &mut [u16]) {
        buffer[..SIZE].fill(0);
        self.write_ptr = 0;
    }

    pub fn set_lfo_frequency(&mut self, index: LfoIndex, frequency: f32) {
        self.lfo[index as usize].init_approximate(frequency * 32.0);
    }

    #[inline]
    pub fn start<'a>(&mut self, buffer: &'a mut [u16]) -> Context<'a> {
        self.write_ptr -= 1;
        if self.write_ptr < 0 {
            self.write_ptr += SIZE as i32;
        }
        let lfo_value = if (self.write_ptr & 31) == 0 {
            [self.lfo[0].next(), self.lfo[1].next()]
        } else {
            [self.lfo[0].value(), self.lfo[1].value()]
        };
        Context {
            accumulator: 0.0,
            previous_read: 0.0,
            lfo_value,
            buffer,
            write_ptr: self.write_ptr,
            mask: Self::MASK,
        }
    }
}

impl<'a> Context<'a> {
    #[inline(always)]
    fn idx(&self, i: i32) -> usize {
        (i & self.mask) as usize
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
    pub fn read_input(&mut self, value: f32) {
        self.accumulator += value;
    }
    /// `Write(float& value)`.
    #[inline(always)]
    pub fn write_value(&mut self) -> f32 {
        self.accumulator
    }
    /// `Write(float& value, float scale)`.
    #[inline(always)]
    pub fn write_value_scaled(&mut self, scale: f32) -> f32 {
        let v = self.accumulator;
        self.accumulator *= scale;
        v
    }
    /// `Write(d, offset, scale)`; `offset == -1` is `TAIL`.
    #[inline(always)]
    pub fn write(&mut self, d: DelayLine, offset: i32, scale: f32) {
        let w = compress_12(self.accumulator);
        let i = if offset == -1 {
            self.idx(self.write_ptr + d.base + d.length - 1)
        } else {
            self.idx(self.write_ptr + d.base + offset)
        };
        self.buffer[i] = w;
        self.accumulator *= scale;
    }
    #[inline(always)]
    pub fn write_all_pass(&mut self, d: DelayLine, offset: i32, scale: f32) {
        self.write(d, offset, scale);
        self.accumulator += self.previous_read;
    }
    /// `Read(d, offset, scale)`; `offset == -1` is `TAIL`.
    #[inline(always)]
    pub fn read(&mut self, d: DelayLine, offset: i32, scale: f32) {
        let i = if offset == -1 {
            self.idx(self.write_ptr + d.base + d.length - 1)
        } else {
            self.idx(self.write_ptr + d.base + offset)
        };
        let r_f = decompress_12(self.buffer[i]);
        self.previous_read = r_f;
        self.accumulator += r_f * scale;
    }
    #[inline(always)]
    pub fn lp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator = *state;
    }
    #[inline(always)]
    pub fn hp(&mut self, state: &mut f32, coefficient: f32) {
        *state += coefficient * (self.accumulator - *state);
        self.accumulator -= *state;
    }
    #[inline(always)]
    pub fn interpolate(&mut self, d: DelayLine, offset: f32, scale: f32) {
        let (oi, of) = integral_fractional(offset);
        let a = decompress_12(self.buffer[self.idx(self.write_ptr + oi + d.base)]);
        let b = decompress_12(self.buffer[self.idx(self.write_ptr + oi + d.base + 1)]);
        let x = a + (b - a) * of;
        self.previous_read = x;
        self.accumulator += x * scale;
    }
    #[inline(always)]
    pub fn interpolate_lfo(
        &mut self,
        d: DelayLine,
        offset: f32,
        index: LfoIndex,
        amplitude: f32,
        scale: f32,
    ) {
        let offset = offset + amplitude * self.lfo_value[index as usize];
        self.interpolate(d, offset, scale);
    }
}
