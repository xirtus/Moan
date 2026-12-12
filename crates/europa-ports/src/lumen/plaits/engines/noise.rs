// SPDX-License-Identifier: MIT
//! Plaits `NoiseEngine`: clocked noise through LP/HP and twin band-pass filters.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::noise::ClockedNoise;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, MAX_BLOCK_SIZE};
use crate::lumen::stmlib::*;

#[derive(Default)]
pub struct NoiseEngine {
    clocked_noise: [ClockedNoise; 2],
    lp_hp_filter: Svf,
    bp_filter: [Svf; 2],
    previous_f0: f32,
    previous_f1: f32,
    previous_q: f32,
    previous_mode: f32,
    temp_buffer: [f32; MAX_BLOCK_SIZE],
}

impl Engine for NoiseEngine {
    fn init(&mut self) {
        self.clocked_noise[0].init();
        self.clocked_noise[1].init();
        self.lp_hp_filter.init();
        self.bp_filter[0].init();
        self.bp_filter[1].init();
        self.previous_f0 = 0.0;
        self.previous_f1 = 0.0;
        self.previous_q = 0.0;
        self.previous_mode = 0.0;
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let size = out.len();
        let (unpatched, rising) = trigger_bits(p.trigger);
        let f0 = note_to_frequency(p.note);
        let f1 = note_to_frequency(p.note + p.harmonics * 48.0 - 24.0);
        let clock_lowest_note = if unpatched { 0.0 } else { -24.0 };
        let clock_f = note_to_frequency(p.timbre * (128.0 - clock_lowest_note) + clock_lowest_note);
        let q = 0.5 * semitones_to_ratio(p.morph * 120.0);
        let sync = rising;
        self.clocked_noise[0].render(sync, clock_f, aux);
        let tmp = &mut self.temp_buffer[..size];
        self.clocked_noise[1].render(sync, clock_f * f1 / f0, tmp);

        let mut f0_mod = ParameterInterpolator::new(self.previous_f0, f0, size);
        let mut f1_mod = ParameterInterpolator::new(self.previous_f1, f1, size);
        let mut q_mod = ParameterInterpolator::new(self.previous_q, q, size);
        let mut mode_mod = ParameterInterpolator::new(self.previous_mode, p.harmonics, size);
        for i in 0..size {
            let f0 = f0_mod.next();
            let f1 = f1_mod.next();
            let q = q_mod.next();
            let gain = 1.0 / sqrt((0.5 + q) * 40.0 * f0);
            self.lp_hp_filter.set_f_q(FreqApprox::Accurate, f0, q);
            self.bp_filter[0].set_f_q(FreqApprox::Accurate, f0, q);
            self.bp_filter[1].set_f_q(FreqApprox::Accurate, f1, q);
            let input_1 = aux[i] * gain;
            let input_2 = tmp[i] * gain;
            let mut o = [0.0f32];
            self.lp_hp_filter.process_multimode_lp_to_hp(&[input_1], &mut o, mode_mod.next());
            out[i] = o[0];
            aux[i] = self.bp_filter[0].process(FilterMode::BandPass, input_1)
                + self.bp_filter[1].process(FilterMode::BandPass, input_2);
        }
        f0_mod.done(&mut self.previous_f0);
        f1_mod.done(&mut self.previous_f1);
        q_mod.done(&mut self.previous_q);
        mode_mod.done(&mut self.previous_mode);
    }
}
