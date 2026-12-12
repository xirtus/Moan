// SPDX-License-Identifier: GPL-3.0-or-later
//! Rack `dsp::DoubleRingBuffer` (GPL-3.0-or-later, (c) VCV): a ring buffer whose contents can
//! be read and written as contiguous slices. `M` is how much of the start is mirrored past the
//! end: Rack mirrors all `S` samples; readers that only ever take `M` contiguous samples can
//! use a smaller mirror and save memory.

use alloc::vec;
use alloc::vec::Vec;

pub struct DoubleRingBuffer {
    s: usize,
    m: usize,
    start: usize,
    end: usize,
    data: Vec<f32>,
}

impl DoubleRingBuffer {
    pub fn new(s: usize, m: usize) -> Self {
        assert!(m <= s);
        DoubleRingBuffer { s, m, start: 0, end: 0, data: vec![0.0; s + m] }
    }
    pub fn push(&mut self, t: f32) {
        let i = self.end % self.s;
        self.data[i] = t;
        if i < self.m {
            self.data[i + self.s] = t;
        }
        self.end += 1;
    }
    pub fn shift(&mut self) -> f32 {
        let t = self.data[self.start % self.s];
        self.start += 1;
        t
    }
    pub fn clear(&mut self) {
        self.start = self.end;
    }
    pub fn empty(&self) -> bool {
        self.start >= self.end
    }
    pub fn full(&self) -> bool {
        self.end - self.start >= self.s
    }
    pub fn size(&self) -> usize {
        self.end - self.start
    }
    pub fn capacity(&self) -> usize {
        self.s - self.size()
    }
    /// Up to `m` contiguous samples from the read position.
    pub fn start_data(&self) -> &[f32] {
        let i = self.start % self.s;
        &self.data[i..i + self.m]
    }
    pub fn start_incr(&mut self, n: usize) {
        self.start += n;
    }
    /// Contiguous space to append into (needs a full mirror, `m == s`).
    pub fn end_data(&mut self) -> &mut [f32] {
        let i = self.end % self.s;
        let s = self.s;
        &mut self.data[i..i + s]
    }
    pub fn end_incr(&mut self, n: usize) {
        let s = self.s;
        let i = self.end % s;
        let e1 = i + n;
        let e2 = e1.min(s);
        self.data.copy_within(i..e2, s + i);
        if e1 > s {
            self.data.copy_within(s..e1, 0);
        }
        self.end += n;
    }
}
