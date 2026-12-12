// SPDX-License-Identifier: MIT
//! Plaits `ModalEngine`: excited 24-mode resonator.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::physical::ModalVoice;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, MAX_BLOCK_SIZE};
use crate::lumen::stmlib::one_pole;

#[derive(Default)]
pub struct ModalEngine {
    voice: ModalVoice,
    temp_buffer: [f32; MAX_BLOCK_SIZE],
    harmonics_lp: f32,
}

impl Engine for ModalEngine {
    fn init(&mut self) {
        self.harmonics_lp = 0.0;
        self.reset();
    }
    fn reset(&mut self) {
        self.voice.init();
    }
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        out.iter_mut().for_each(|x| *x = 0.0);
        aux.iter_mut().for_each(|x| *x = 0.0);
        one_pole(&mut self.harmonics_lp, p.harmonics, 0.01);
        let (unpatched, rising) = trigger_bits(p.trigger);
        let temp = &mut self.temp_buffer[..out.len()];
        self.voice.render(unpatched, rising, p.accent, note_to_frequency(p.note), self.harmonics_lp, p.timbre, p.morph, temp, out, aux);
    }
}
