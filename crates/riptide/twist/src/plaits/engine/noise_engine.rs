// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/noise_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Clocked noise processed by a multimode filter.
use super::{temp, Engine};
use crate::plaits::noise::ClockedNoise;
use crate::plaits::stmlib::*;
use crate::plaits::{
    note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

#[derive(Clone, Copy, Default)]
pub struct NoiseEngine {
    clocked_noise: [ClockedNoise; 2],
    lp_hp_filter: Svf,
    bp_filter: [Svf; 2],
    previous_f0: f32,
    previous_f1: f32,
    previous_q: f32,
    previous_mode: f32,
    temp_buffer: usize,
}

impl Engine for NoiseEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.clocked_noise[0].init();
        self.clocked_noise[1].init();
        self.lp_hp_filter.init();
        self.bp_filter[0].init();
        self.bp_filter[1].init();
        self.previous_f0 = 0.0;
        self.previous_f1 = 0.0;
        self.previous_q = 0.0;
        self.previous_mode = 0.0;
        self.temp_buffer = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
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
        let size = out.len();
        // SAFETY: engine-owned scratch region.
        let temp_buffer = &mut unsafe { temp(ram, self.temp_buffer) }[..size];

        let f0 = note_to_frequency(p.note);
        let f1 = note_to_frequency(p.note + p.harmonics * 48.0 - 24.0);
        let clock_lowest_note = if p.trigger & TRIGGER_UNPATCHED != 0 {
            0.0
        } else {
            -24.0
        };
        let clock_f = note_to_frequency(p.timbre * (128.0 - clock_lowest_note) + clock_lowest_note);
        let q = 0.5 * semitones_to_ratio(p.morph * 120.0);
        let sync = p.trigger & TRIGGER_RISING_EDGE != 0;
        self.clocked_noise[0].render(sync, clock_f, aux);
        self.clocked_noise[1].render(sync, clock_f * f1 / f0, temp_buffer);

        let mut f0_modulation = ParameterInterpolator::new(self.previous_f0, f0, size);
        let mut f1_modulation = ParameterInterpolator::new(self.previous_f1, f1, size);
        let mut q_modulation = ParameterInterpolator::new(self.previous_q, q, size);
        let mut mode_modulation = ParameterInterpolator::new(self.previous_mode, p.harmonics, size);

        for i in 0..size {
            let f0 = f0_modulation.next();
            let f1 = f1_modulation.next();
            let q = q_modulation.next();
            let gain = 1.0 / sqrt((0.5 + q) * 40.0 * f0);
            self.lp_hp_filter
                .set_f_q(FrequencyApproximation::Accurate, f0, q);
            self.bp_filter[0].set_f_q(FrequencyApproximation::Accurate, f0, q);
            self.bp_filter[1].set_f_q(FrequencyApproximation::Accurate, f1, q);

            let input_1 = aux[i] * gain;
            let input_2 = temp_buffer[i] * gain;
            out[i] = self
                .lp_hp_filter
                .process_multimode_lp_to_hp(input_1, mode_modulation.next());
            aux[i] = self.bp_filter[0].process(FilterMode::BandPass, input_1)
                + self.bp_filter[1].process(FilterMode::BandPass, input_2);
        }
        self.previous_f0 = f0_modulation.value;
        self.previous_f1 = f1_modulation.value;
        self.previous_q = q_modulation.value;
        self.previous_mode = mode_modulation.value;
    }
}
