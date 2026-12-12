// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/snare_drum_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). 808 and synthetic snare drum generators.
use super::Engine;
use crate::plaits::drums::analog_snare_drum::AnalogSnareDrum;
use crate::plaits::drums::synthetic_snare_drum::SyntheticSnareDrum;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED};

#[derive(Clone, Copy, Default)]
pub struct SnareDrumEngine {
    analog_snare_drum: AnalogSnareDrum,
    synthetic_snare_drum: SyntheticSnareDrum,
}

impl Engine for SnareDrumEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.analog_snare_drum.init();
        self.synthetic_snare_drum.init();
    }

    fn reset(&mut self, _ram: RamPtr) {}

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        _ram: RamPtr,
    ) {
        let f0 = note_to_frequency(p.note);
        let sustain = p.trigger & TRIGGER_UNPATCHED != 0;
        let trigger = p.trigger & TRIGGER_RISING_EDGE != 0;

        self.analog_snare_drum.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            p.harmonics,
            out,
        );
        self.synthetic_snare_drum.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            p.harmonics,
            aux,
        );
    }
}
