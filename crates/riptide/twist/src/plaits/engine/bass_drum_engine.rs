// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/bass_drum_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). 808 and synthetic bass drum generators.
use super::Engine;
use crate::plaits::drums::analog_bass_drum::AnalogBassDrum;
use crate::plaits::drums::synthetic_bass_drum::SyntheticBassDrum;
use crate::plaits::fx::overdrive::Overdrive;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED};

#[derive(Clone, Copy, Default)]
pub struct BassDrumEngine {
    analog_bass_drum: AnalogBassDrum,
    synthetic_bass_drum: SyntheticBassDrum,
    overdrive: Overdrive,
}

impl Engine for BassDrumEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.analog_bass_drum.init();
        self.synthetic_bass_drum.init();
        self.overdrive.init();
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

        let attack_fm_amount = (p.harmonics * 4.0).min(1.0);
        let self_fm_amount = (p.harmonics * 4.0 - 1.0).min(1.0).max(0.0);
        let drive = (p.harmonics * 2.0 - 1.0).max(0.0) * (1.0 - 16.0 * f0).max(0.0);

        let sustain = p.trigger & TRIGGER_UNPATCHED != 0;
        let trigger = p.trigger & TRIGGER_RISING_EDGE != 0;

        self.analog_bass_drum.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            attack_fm_amount,
            self_fm_amount,
            out,
        );
        self.overdrive.process(0.5 + 0.5 * drive, out);

        self.synthetic_bass_drum.render(
            sustain,
            trigger,
            p.accent,
            f0,
            p.timbre,
            p.morph,
            if sustain {
                p.harmonics
            } else {
                0.4 - 0.25 * p.morph * p.morph
            },
            (p.harmonics * 2.0).min(1.0),
            (p.harmonics * 2.0 - 1.0).max(0.0),
            aux,
        );
    }
}
