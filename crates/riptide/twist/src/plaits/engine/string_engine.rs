// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/string_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Inharmonic string model (three voices, round-robin on triggers).
use super::{temp, Engine};
use crate::plaits::physical_modelling::delay_line::DelayLine;
use crate::plaits::physical_modelling::string_voice::StringVoice;
use crate::plaits::stmlib::*;
use crate::plaits::{
    note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

pub const K_NUM_STRINGS: usize = 3;

#[derive(Clone, Copy, Default)]
pub struct StringEngine {
    voice: [StringVoice; K_NUM_STRINGS],
    f0: [f32; K_NUM_STRINGS],
    f0_delay: DelayLine<16>,
    f0_delay_line: usize,
    active_string: usize,
    temp_buffer: usize,
}

impl Engine for StringEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, ram: RamPtr) {
        self.temp_buffer = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
        for i in 0..K_NUM_STRINGS {
            self.voice[i].init(allocator, ram);
            self.f0[i] = 0.01;
        }
        self.active_string = K_NUM_STRINGS - 1;
        self.f0_delay_line = allocator.allocate_f32(16);
        // SAFETY: engine-owned region.
        self.f0_delay
            .init(unsafe { ram.f32s(self.f0_delay_line, 16) });
    }

    fn reset(&mut self, ram: RamPtr) {
        // SAFETY: engine-owned region.
        self.f0_delay
            .reset(unsafe { ram.f32s(self.f0_delay_line, 16) });
        for v in self.voice.iter_mut() {
            v.reset(ram);
        }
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
        // SAFETY: engine-owned regions, disjoint from the string delay lines.
        let delay_line = unsafe { ram.f32s(self.f0_delay_line, 16) };
        let temp_buffer = unsafe { temp(ram, self.temp_buffer) };

        if p.trigger & TRIGGER_RISING_EDGE != 0 {
            // `Read(14)` resolves to the float overload in C++ (fractional part 0).
            self.f0[self.active_string] = self.f0_delay.read(delay_line, 14.0);
            self.active_string = (self.active_string + 1) % K_NUM_STRINGS;
        }

        let f0 = note_to_frequency(p.note);
        self.f0[self.active_string] = f0;
        self.f0_delay.write(delay_line, f0);

        out.fill(0.0);
        aux.fill(0.0);

        for i in 0..K_NUM_STRINGS {
            self.voice[i].render(
                p.trigger & TRIGGER_UNPATCHED != 0 && i == self.active_string,
                p.trigger & TRIGGER_RISING_EDGE != 0 && i == self.active_string,
                p.accent,
                self.f0[i],
                p.harmonics,
                p.timbre * p.timbre,
                p.morph,
                &mut temp_buffer[..size],
                out,
                aux,
                ram,
            );
        }
    }
}
