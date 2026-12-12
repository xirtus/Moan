// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/modal_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Modal synthesis.
use super::{temp, Engine};
use crate::plaits::physical_modelling::modal_voice::ModalVoice;
use crate::plaits::stmlib::*;
use crate::plaits::{
    note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

#[derive(Clone, Copy, Default)]
pub struct ModalEngine {
    voice: ModalVoice,
    harmonics_lp: f32,
    temp_buffer: usize,
}

impl Engine for ModalEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, ram: RamPtr) {
        self.temp_buffer = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
        self.harmonics_lp = 0.0;
        self.reset(ram);
    }

    fn reset(&mut self, _ram: RamPtr) {
        self.voice.init();
    }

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
        let temp_buffer = unsafe { temp(ram, self.temp_buffer) };
        out.fill(0.0);
        aux.fill(0.0);

        one_pole(&mut self.harmonics_lp, p.harmonics, 0.01);

        self.voice.render(
            p.trigger & TRIGGER_UNPATCHED != 0,
            p.trigger & TRIGGER_RISING_EDGE != 0,
            p.accent,
            note_to_frequency(p.note),
            self.harmonics_lp,
            p.timbre,
            p.morph,
            &mut temp_buffer[..size],
            out,
            aux,
        );
    }
}
