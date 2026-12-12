// SPDX-License-Identifier: GPL-3.0-or-later
//! LR4 crossover from two cascaded Butterworth Cytomic SVFs: port of sst-filters
//! `LinkwitzRiley.h`. Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later.

use crate::cytomic_svf::{CytomicSVF, Mode};
use crate::local_bb::F4;

/// `LinkwitzRileyLR4Crossover`: lanes [lowL, lowR, highL, highR].
#[derive(Clone, Debug)]
pub struct LinkwitzRileyLR4Crossover {
    pub stage1: CytomicSVF,
    pub stage2: CytomicSVF,
    da1: F4,
    da2: F4,
    da3: F4,
    first_block: bool,
}

impl Default for LinkwitzRileyLR4Crossover {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkwitzRileyLR4Crossover {
    pub const BUTTERWORTH_RES: f32 = 0.2928932188134524;
    pub const CROSSOVER_MODES: [Mode; 4] =
        [Mode::Lowpass, Mode::Lowpass, Mode::Highpass, Mode::Highpass];

    pub fn new() -> Self {
        LinkwitzRileyLR4Crossover {
            stage1: CytomicSVF::new(),
            stage2: CytomicSVF::new(),
            da1: F4::ZERO,
            da2: F4::ZERO,
            da3: F4::ZERO,
            first_block: true,
        }
    }

    pub fn init(&mut self) {
        self.stage1.init();
        self.stage2.init();
    }

    /// Set the crossover frequency directly (no smoothing).
    pub fn set_coeff(&mut self, crossover_freq: f32, sr_inv: f32) {
        self.stage1.set_coeff_modes(
            Self::CROSSOVER_MODES,
            crossover_freq,
            Self::BUTTERWORTH_RES,
            sr_inv,
            1.0,
        );
        let s1 = self.stage1.clone();
        self.stage2.fetch_coeffs(&s1);
    }

    /// One stereo sample in; returns (lowL, lowR, highL, highR). low + high reconstructs the input.
    #[inline]
    pub fn step(&mut self, l: f32, r: f32) -> (f32, f32, f32, f32) {
        let vin = F4::set_ps(r, l, r, l);
        let s1 = self.stage1.step4(vin);
        let s2 = self.stage2.step4(s1);
        (s2[0], s2[1], s2[2], s2[3])
    }

    pub fn set_coeff_for_block(&mut self, block_size: usize, crossover_freq: f32, sr_inv: f32) {
        let (mut a1p, mut a2p, mut a3p) = (self.stage1.a1, self.stage1.a2, self.stage1.a3);
        self.set_coeff(crossover_freq, sr_inv);
        if self.first_block {
            a1p = self.stage1.a1;
            a2p = self.stage1.a2;
            a3p = self.stage1.a3;
            self.first_block = false;
        }
        let obs = F4::splat(1.0f32 / block_size as f32);
        self.da1 = (self.stage1.a1 - a1p) * obs;
        self.da2 = (self.stage1.a2 - a2p) * obs;
        self.da3 = (self.stage1.a3 - a3p) * obs;
        self.set_stage_a(a1p, a2p, a3p);
    }

    pub fn retain_coeff_for_block(&mut self) {
        self.da1 = F4::ZERO;
        self.da2 = F4::ZERO;
        self.da3 = F4::ZERO;
    }

    pub fn process_block_step(&mut self, l: f32, r: f32) -> (f32, f32, f32, f32) {
        let o = self.step(l, r);
        let (a1, a2, a3) = (
            self.stage1.a1 + self.da1,
            self.stage1.a2 + self.da2,
            self.stage1.a3 + self.da3,
        );
        self.set_stage_a(a1, a2, a3);
        o
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        low_l: &mut [f32],
        low_r: &mut [f32],
        high_l: &mut [f32],
        high_r: &mut [f32],
    ) {
        for i in 0..in_l.len() {
            let (a, b, c, d) = self.process_block_step(in_l[i], in_r[i]);
            low_l[i] = a;
            low_r[i] = b;
            high_l[i] = c;
            high_r[i] = d;
        }
    }

    fn set_stage_a(&mut self, a1: F4, a2: F4, a3: F4) {
        self.stage1.a1 = a1;
        self.stage1.a2 = a2;
        self.stage1.a3 = a3;
        self.stage2.a1 = a1;
        self.stage2.a2 = a2;
        self.stage2.a3 = a3;
    }
}
