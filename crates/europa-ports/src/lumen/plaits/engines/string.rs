// SPDX-License-Identifier: MIT
//! Plaits `StringEngine`: three plucked/bowed string voices in rotation.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::physical::{DelayLine, StringVoice};
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, MAX_BLOCK_SIZE};

const NUM_STRINGS: usize = 3;

#[derive(Default)]
pub struct StringEngine {
    voice: [StringVoice; NUM_STRINGS],
    f0: [f32; NUM_STRINGS],
    f0_delay: DelayLine<16>,
    active_string: usize,
    temp_buffer: [f32; MAX_BLOCK_SIZE],
}

impl Engine for StringEngine {
    fn init(&mut self) {
        for i in 0..NUM_STRINGS {
            self.voice[i].init();
            self.f0[i] = 0.01;
        }
        self.active_string = NUM_STRINGS - 1;
        self.f0_delay.reset();
    }
    fn reset(&mut self) {
        self.f0_delay.reset();
        for v in self.voice.iter_mut() {
            v.reset();
        }
    }
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let (unpatched, rising) = trigger_bits(p.trigger);
        if rising {
            self.f0[self.active_string] = self.f0_delay.read(14.0);
            self.active_string = (self.active_string + 1) % NUM_STRINGS;
        }
        let f0 = note_to_frequency(p.note);
        self.f0[self.active_string] = f0;
        self.f0_delay.write(f0);
        out.iter_mut().for_each(|x| *x = 0.0);
        aux.iter_mut().for_each(|x| *x = 0.0);
        let temp = &mut self.temp_buffer[..out.len()];
        for i in 0..NUM_STRINGS {
            self.voice[i].render(
                unpatched && i == self.active_string,
                rising && i == self.active_string,
                p.accent,
                self.f0[i],
                p.harmonics,
                p.timbre * p.timbre,
                p.morph,
                temp,
                out,
                aux,
            );
        }
    }
}
