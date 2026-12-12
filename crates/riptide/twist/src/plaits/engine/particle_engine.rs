// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/particle_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Filtered random pulses, through a granular diffuser.
use super::Engine;
use crate::plaits::fx::diffuser::{Diffuser, DIFFUSER_BUFFER_SIZE};
use crate::plaits::noise::Particle;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, TRIGGER_RISING_EDGE};

pub const K_NUM_PARTICLES: usize = 6;

#[derive(Clone, Copy, Default)]
pub struct ParticleEngine {
    particle: [Particle; K_NUM_PARTICLES],
    diffuser: Diffuser,
    post_filter: Svf,
    diffuser_buffer: usize,
}

impl ParticleEngine {
    /// # Safety
    /// Engine-owned region; no other live borrow.
    unsafe fn buffer<'a>(&self, ram: RamPtr) -> &'a mut [u16] {
        ram.u16s(self.diffuser_buffer, DIFFUSER_BUFFER_SIZE)
    }
}

impl Engine for ParticleEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        for p in self.particle.iter_mut() {
            p.init();
        }
        self.diffuser_buffer = allocator
            .allocate(2, DIFFUSER_BUFFER_SIZE)
            .expect("plaits shared buffer exhausted");
        self.diffuser.init();
        self.post_filter.init();
    }

    fn reset(&mut self, ram: RamPtr) {
        // SAFETY: see `buffer`.
        let buffer = unsafe { self.buffer(ram) };
        self.diffuser.clear(buffer);
    }

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        _ae: &mut bool,
        ram: RamPtr,
    ) {
        let f0 = note_to_frequency(p.note);
        let density_sqrt = note_to_frequency(60.0 + p.timbre * p.timbre * 72.0);
        let density = density_sqrt * density_sqrt * (1.0 / K_NUM_PARTICLES as f32);
        let gain = 1.0 / density;
        let q_sqrt = semitones_to_ratio(if p.morph >= 0.5 {
            (p.morph - 0.5) * 120.0
        } else {
            0.0
        });
        let q = 0.5 + q_sqrt * q_sqrt;
        let spread = 48.0 * p.harmonics * p.harmonics;
        let raw_diffusion_sqrt = 2.0 * (p.morph - 0.5).abs();
        let raw_diffusion = raw_diffusion_sqrt * raw_diffusion_sqrt;
        let diffusion = if p.morph < 0.5 { raw_diffusion } else { 0.0 };
        let sync = p.trigger & TRIGGER_RISING_EDGE != 0;

        out.fill(0.0);
        aux.fill(0.0);

        for particle in self.particle.iter_mut() {
            particle.render(sync, density, gain, f0, spread, q, out, aux);
        }

        self.post_filter
            .set_f_q(FrequencyApproximation::Dirty, f0.min(0.49), 0.5);
        self.post_filter.process_in_place(FilterMode::LowPass, out);

        // SAFETY: see `buffer`.
        let buffer = unsafe { self.buffer(ram) };
        self.diffuser.process(
            0.8 * diffusion * diffusion,
            0.5 * diffusion + 0.25,
            out,
            buffer,
        );
    }
}
