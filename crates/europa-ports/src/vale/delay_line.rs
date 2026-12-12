// SPDX-License-Identifier: GPL-3.0-or-later
//! ChowDSP `DelayLine<float, Lagrange3rd>` (adapted from JUCE, GPL-3.0).
//!
//! Upstream keeps a fixed 2^21-sample history per line (8 MB). Read and write positions move
//! together, so any power-of-two ring longer than the delay gives the same output; the ring is
//! sized to the longest delay the owner asks for.

use alloc::vec;
use alloc::vec::Vec;

pub struct DelayLine {
    buf: Vec<f32>,
    mask: usize,
    write: usize,
    read: usize,
    delay_frac: f32,
    delay_int: usize,
}

impl DelayLine {
    /// `max_delay`: longest delay in samples this line must hold.
    pub fn new(max_delay: usize) -> Self {
        let n = (max_delay + 8).next_power_of_two();
        DelayLine { buf: vec![0.0; n], mask: n - 1, write: 0, read: 0, delay_frac: 0.0, delay_int: 0 }
    }

    /// Grows the ring (keeping positions) if `max_delay` no longer fits. Clears the history.
    pub fn ensure(&mut self, max_delay: usize) {
        if max_delay + 8 > self.buf.len() {
            *self = DelayLine { delay_frac: self.delay_frac, delay_int: self.delay_int, ..DelayLine::new(max_delay) };
        }
    }

    pub fn reset(&mut self) {
        self.write = 0;
        self.read = 0;
        self.buf.iter_mut().for_each(|v| *v = 0.0);
    }

    pub fn set_delay(&mut self, samples: f32) {
        // Upstream clamps to its 2^21 history; this ring's own length is the limit here.
        let upper = (self.buf.len() - 4) as f32;
        let delay = samples.clamp(0.0, upper);
        let mut di = libm::floorf(delay) as usize;
        let mut df = delay - di as f32;
        if di >= 1 {
            df += 1.0;
            di -= 1;
        }
        self.delay_int = di;
        self.delay_frac = df;
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.buf[self.write] = x;
        self.write = (self.write + self.mask) & self.mask;
    }

    #[inline]
    pub fn pop(&self) -> f32 {
        let i1 = (self.read + self.delay_int) & self.mask;
        let v1 = self.buf[i1];
        let v2 = self.buf[(i1 + 1) & self.mask];
        let v3 = self.buf[(i1 + 2) & self.mask];
        let v4 = self.buf[(i1 + 3) & self.mask];
        let f = self.delay_frac;
        let d1 = f - 1.0;
        let d2 = f - 2.0;
        let d3 = f - 3.0;
        let c1 = -d1 * d2 * d3 / 6.0;
        let c2 = d2 * d3 * 0.5;
        let c3 = -d1 * d3 * 0.5;
        let c4 = d1 * d2 / 6.0;
        v1 * c1 + f * (v2 * c2 + v3 * c3 + v4 * c4)
    }

    #[inline]
    pub fn advance_read(&mut self) {
        self.read = (self.read + self.mask) & self.mask;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.push(x);
        let y = self.pop();
        self.advance_read();
        y
    }
}
