// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/Oversampling.h` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury).
//!
//! Generalised oversampling for effects processing: anti-imaging half-band filters for
//! upsampling, anti-aliasing filters for downsampling, ratio `2^OS_FACTOR`, applied to one
//! `BLOCK_SIZE` block. Filter order 3 (M = 3 allpass sections), non-steep, as upstream's defaults.
//!
//! ```ignore
//! os.upsample(l, r);
//! process(&mut os.left_up[..os.up_block_size()], ...);
//! os.downsample(l, r);
//! ```
use crate::local_bb::halfrate::HalfRateFilter;
use alloc::vec::Vec;
use symp_riptide_core::consts::BLOCK_SIZE;

/// Largest supported up block (OS_FACTOR = 2).
pub const MAX_UP_BLOCK: usize = BLOCK_SIZE * 4;

pub struct Oversampling<const OS_FACTOR: usize> {
    hr_filts_up: Vec<HalfRateFilter>,
    hr_filts_down: Vec<HalfRateFilter>,
    pub left_up: [f32; MAX_UP_BLOCK],
    pub right_up: [f32; MAX_UP_BLOCK],
}

impl<const OS_FACTOR: usize> Default for Oversampling<OS_FACTOR> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const OS_FACTOR: usize> Oversampling<OS_FACTOR> {
    pub const OS_RATIO: usize = 1 << OS_FACTOR;
    pub const UP_BLOCK_SIZE: usize = BLOCK_SIZE * (1 << OS_FACTOR);

    pub fn new() -> Self {
        Self::with_filter(3, false)
    }

    /// `Oversampling<OSFactor, block_size, FilterOrd, steep>`.
    pub fn with_filter(filter_ord: usize, steep: bool) -> Self {
        assert!(Self::UP_BLOCK_SIZE <= MAX_UP_BLOCK);
        Oversampling {
            hr_filts_up: (0..OS_FACTOR)
                .map(|_| HalfRateFilter::new(filter_ord, steep))
                .collect(),
            hr_filts_down: (0..OS_FACTOR)
                .map(|_| HalfRateFilter::new(filter_ord, steep))
                .collect(),
            left_up: [0.0; MAX_UP_BLOCK],
            right_up: [0.0; MAX_UP_BLOCK],
        }
    }

    /// Resets the processing pipeline.
    pub fn reset(&mut self) {
        for f in self.hr_filts_up.iter_mut() {
            f.reset();
        }
        for f in self.hr_filts_down.iter_mut() {
            f.reset();
        }
        for x in self.left_up[..Self::UP_BLOCK_SIZE].iter_mut() {
            *x = 0.0;
        }
        for x in self.right_up[..Self::UP_BLOCK_SIZE].iter_mut() {
            *x = 0.0;
        }
    }

    /// Upsamples the input block into `left_up` / `right_up`.
    #[inline]
    pub fn upsample(&mut self, l: &[f32; BLOCK_SIZE], r: &[f32; BLOCK_SIZE]) {
        self.left_up[..BLOCK_SIZE].copy_from_slice(l);
        self.right_up[..BLOCK_SIZE].copy_from_slice(r);
        for i in 0..OS_FACTOR {
            let n = BLOCK_SIZE * (1 << (i + 1));
            self.hr_filts_up[i].process_block_u2(&mut self.left_up, &mut self.right_up, n);
        }
    }

    /// Downsamples `left_up` / `right_up` into the output block.
    #[inline]
    pub fn downsample(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        for i in (1..=OS_FACTOR).rev() {
            let n = BLOCK_SIZE * (1 << i);
            self.hr_filts_down[i - 1].process_block_d2(&mut self.left_up, &mut self.right_up, n);
        }
        l.copy_from_slice(&self.left_up[..BLOCK_SIZE]);
        r.copy_from_slice(&self.right_up[..BLOCK_SIZE]);
    }

    #[inline]
    pub const fn up_block_size(&self) -> usize {
        Self::UP_BLOCK_SIZE
    }
    #[inline]
    pub const fn os_ratio(&self) -> usize {
        Self::OS_RATIO
    }
}
