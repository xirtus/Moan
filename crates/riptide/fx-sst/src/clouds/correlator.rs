// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/correlator.h` / `correlator.cc` (Copyright 2014 Emilie Gillet, MIT
//! licence; see NOTICE.md). The source/destination bit words live in the processor arena.
use super::mem::{Mem, Ptr};

#[derive(Default)]
pub struct Correlator {
    source: Ptr,
    destination: Ptr,
    offset: i32,
    increment: i32,
    size: i32,
    candidate: i32,
    best_score: u32,
    best_match: i32,
    done: bool,
}

impl Correlator {
    pub fn init(&mut self, source: Ptr, destination: Ptr) {
        self.source = source;
        self.destination = destination;
        self.offset = 0;
        self.best_match = 0;
        self.done = true;
    }

    pub fn start_search(&mut self, size: i32, offset: i32, increment: i32) {
        self.offset = offset;
        self.increment = increment;
        self.best_score = 0;
        self.best_match = 0;
        self.candidate = 0;
        self.size = size;
        self.done = false;
    }

    #[inline]
    pub fn best_match(&self) -> i32 {
        self.offset
            .wrapping_add(self.best_match.wrapping_mul(self.increment >> 4) >> 12)
    }

    pub fn evaluate_some_candidates(&mut self, mem: &Mem) {
        let mut num_candidates = (self.size >> 2) as usize + 16;
        while num_candidates != 0 {
            self.evaluate_next_candidate(mem);
            num_candidates -= 1;
        }
    }

    pub fn evaluate_next_candidate(&mut self, mem: &Mem) {
        if self.done {
            return;
        }
        let num_words = (self.size as u32) >> 5;
        let offset_words = (self.candidate as u32) >> 5;
        let offset_bits = (self.candidate as u32) & 0x1f;
        let mut xcorr: u32 = 0;
        for i in 0..num_words {
            let source_bits = mem.u32(self.source, i as isize);
            let d0 = mem.u32(self.destination, (offset_words + i) as isize);
            let d1 = mem.u32(self.destination, (offset_words + i + 1) as isize);
            // `x >> (32 - offset_bits)` with offset_bits == 0 is a shift by 32 (undefined in
            // C++). Surge's clang arm64 build yields 0 there (no bits from the next word),
            // which is also the intended maths; a bare 32-bit shift instruction would instead
            // leave x unshifted. Verified bit-exact against the C++ in stretch mode.
            let destination_bits =
                (d0 << offset_bits) | d1.checked_shr(32 - offset_bits).unwrap_or(0);
            let mut count = !(source_bits ^ destination_bits);
            count = count.wrapping_sub((count >> 1) & 0x55555555);
            count = (count & 0x33333333).wrapping_add((count >> 2) & 0x33333333);
            count = ((count.wrapping_add(count >> 4)) & 0xf0f0f0f).wrapping_mul(0x1010101) >> 24;
            xcorr = xcorr.wrapping_add(count);
        }
        if xcorr > self.best_score {
            self.best_match = self.candidate;
            self.best_score = xcorr;
        }
        self.candidate += 1;
        self.done = self.candidate >= self.size;
    }

    pub fn source(&self) -> Ptr {
        self.source
    }
    pub fn destination(&self) -> Ptr {
        self.destination
    }
}
