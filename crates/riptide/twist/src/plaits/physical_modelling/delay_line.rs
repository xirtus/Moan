// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/physical_modelling/delay_line.h` (Copyright 2016 Emilie Gillet, MIT
//! licence). Delay line (same implementation as from stmlib, but does not own its buffer):
//! the buffer is a slice of the voice's shared RAM, passed to every call.
use crate::plaits::stmlib::integral_fractional;

#[derive(Clone, Copy, Default)]
pub struct DelayLine<const MAX_DELAY: usize> {
    write_ptr: usize,
}

impl<const MAX_DELAY: usize> DelayLine<MAX_DELAY> {
    /// `Init(buffer)` + `Reset()`.
    pub fn init(&mut self, line: &mut [f32]) {
        self.reset(line);
    }

    pub fn reset(&mut self, line: &mut [f32]) {
        line[..MAX_DELAY].fill(0.0);
        self.write_ptr = 0;
    }

    #[inline(always)]
    pub fn write(&mut self, line: &mut [f32], sample: f32) {
        line[self.write_ptr] = sample;
        self.write_ptr = (self.write_ptr + MAX_DELAY - 1) % MAX_DELAY;
    }

    #[inline(always)]
    pub fn allpass(
        &mut self,
        line: &mut [f32],
        sample: f32,
        delay: usize,
        coefficient: f32,
    ) -> f32 {
        let read = line[(self.write_ptr.wrapping_add(delay)) % MAX_DELAY];
        let write = sample + coefficient * read;
        self.write(line, write);
        -write * coefficient + read
    }

    #[inline(always)]
    pub fn write_read(&mut self, line: &mut [f32], sample: f32, delay: f32) -> f32 {
        self.write(line, sample);
        self.read(line, delay)
    }

    #[inline(always)]
    pub fn read(&self, line: &[f32], delay: f32) -> f32 {
        let (di, df) = integral_fractional(delay);
        // size_t + int32_t: the int is converted to size_t (wrapping), as in C++.
        let a = line[self.write_ptr.wrapping_add(di as isize as usize) % MAX_DELAY];
        let b = line[self.write_ptr.wrapping_add((di + 1) as isize as usize) % MAX_DELAY];
        a + (b - a) * df
    }

    #[inline(always)]
    pub fn read_hermite(&self, line: &[f32], delay: f32) -> f32 {
        let (di, f) = integral_fractional(delay);
        let t = (self.write_ptr as i32)
            .wrapping_add(di)
            .wrapping_add(MAX_DELAY as i32);
        let m = MAX_DELAY as i32;
        let xm1 = line[((t - 1) % m) as usize];
        let x0 = line[(t % m) as usize];
        let x1 = line[((t + 1) % m) as usize];
        let x2 = line[((t + 2) % m) as usize];
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        (((a * f) - b_neg) * f + c) * f + x0
    }
}
