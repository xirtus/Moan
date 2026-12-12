// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/hi_hat_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). 808 and FM-ish hi-hat generators.
use super::{temp, Engine};
use crate::plaits::drums::hi_hat::{HiHat, LinearVca, RingModNoise, SquareNoise, SwingVca};
use crate::plaits::stmlib::*;
use crate::plaits::{
    note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

#[derive(Clone, Copy, Default)]
pub struct HiHatEngine {
    hi_hat_1: HiHat<SquareNoise, SwingVca, true>,
    hi_hat_2: HiHat<RingModNoise, LinearVca, false>,
    temp_buffer: [usize; 2],
}

impl Engine for HiHatEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.hi_hat_1.init();
        self.hi_hat_2.init();
        self.temp_buffer[0] = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
        self.temp_buffer[1] = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
    }

    fn reset(&mut self, _ram: RamPtr) {}

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        ram: RamPtr,
    ) {
        let f0 = note_to_frequency(p.note);
        let sustain = p.trigger & TRIGGER_UNPATCHED != 0;
        let trigger = p.trigger & TRIGGER_RISING_EDGE != 0;
        // SAFETY: two disjoint engine-owned scratch regions.
        let t0 = unsafe { temp(ram, self.temp_buffer[0]) };
        let t1 = unsafe { temp(ram, self.temp_buffer[1]) };

        self.hi_hat_1.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            p.harmonics,
            t0,
            t1,
            out,
        );
        self.hi_hat_2.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            p.harmonics,
            t0,
            t1,
            aux,
        );
    }
}
