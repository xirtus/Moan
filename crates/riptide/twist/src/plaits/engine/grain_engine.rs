// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/grain_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Granular formant oscillator (grainlets) and Z-oscillator.
use super::Engine;
use crate::plaits::oscillator::grainlet_oscillator::GrainletOscillator;
use crate::plaits::oscillator::z_oscillator::ZOscillator;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters};

#[derive(Clone, Copy, Default)]
pub struct GrainEngine {
    grainlet: [GrainletOscillator; 2],
    z_oscillator: ZOscillator,
    dc_blocker: [OnePole; 2],
}

impl Engine for GrainEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.grainlet[0].init();
        self.grainlet[1].init();
        self.z_oscillator.init();
        self.dc_blocker[0].init();
        self.dc_blocker[1].init();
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
        let size = out.len();
        let root = p.note;
        let f0 = note_to_frequency(root);

        let f1 = note_to_frequency(24.0 + 84.0 * p.timbre);
        let ratio = semitones_to_ratio(-24.0 + 48.0 * p.harmonics);
        let carrier_bleed = if p.harmonics < 0.5 {
            1.0 - 2.0 * p.harmonics
        } else {
            0.0
        };
        let carrier_bleed_fixed = carrier_bleed * (2.0 - carrier_bleed);
        let carrier_shape = 0.33 + (p.morph - 0.33) * (1.0 - f0 * 24.0).max(0.0);

        self.grainlet[0].render(f0, f1, carrier_shape, carrier_bleed_fixed, out);
        self.grainlet[1].render(f0, f1 * ratio, carrier_shape, carrier_bleed_fixed, aux);
        self.dc_blocker[0].set_f(FrequencyApproximation::Dirty, 0.3 * f0);
        for i in 0..size {
            out[i] = self.dc_blocker[0].process(FilterMode::HighPass, out[i] + aux[i]);
        }

        let cutoff = note_to_frequency(root + 96.0 * p.timbre);
        self.z_oscillator
            .render(f0, cutoff, p.morph, p.harmonics, aux);

        self.dc_blocker[1].set_f(FrequencyApproximation::Dirty, 0.3 * f0);
        self.dc_blocker[1].process_buffer(FilterMode::HighPass, aux);
    }
}
