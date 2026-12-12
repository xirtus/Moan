// SPDX-License-Identifier: MIT
//! Plaits `ParticleEngine`: filtered dust through a diffuser.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::fx::Diffuser;
use crate::lumen::plaits::noise::Particle;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters};
use crate::lumen::stmlib::*;

const NUM_PARTICLES: usize = 6;

#[derive(Default)]
pub struct ParticleEngine {
    particle: [Particle; NUM_PARTICLES],
    diffuser: Diffuser,
    post_filter: Svf,
}

impl Engine for ParticleEngine {
    fn init(&mut self) {
        for p in self.particle.iter_mut() {
            p.init();
        }
        self.diffuser.init();
        self.post_filter.init();
    }
    fn reset(&mut self) {
        self.diffuser.clear();
    }
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let f0 = note_to_frequency(p.note);
        let density_sqrt = note_to_frequency(60.0 + p.timbre * p.timbre * 72.0);
        let density = density_sqrt * density_sqrt * (1.0 / NUM_PARTICLES as f32);
        let gain = 1.0 / density;
        let q_sqrt = semitones_to_ratio(if p.morph >= 0.5 { (p.morph - 0.5) * 120.0 } else { 0.0 });
        let q = 0.5 + q_sqrt * q_sqrt;
        let spread = 48.0 * p.harmonics * p.harmonics;
        let raw_diffusion_sqrt = 2.0 * (p.morph - 0.5).abs();
        let raw_diffusion = raw_diffusion_sqrt * raw_diffusion_sqrt;
        let diffusion = if p.morph < 0.5 { raw_diffusion } else { 0.0 };
        let (_, sync) = trigger_bits(p.trigger);
        out.iter_mut().for_each(|x| *x = 0.0);
        aux.iter_mut().for_each(|x| *x = 0.0);
        for pa in self.particle.iter_mut() {
            pa.render(sync, density, gain, f0, spread, q, out, aux);
        }
        self.post_filter.set_f_q(FreqApprox::Dirty, f0.min(0.49), 0.5);
        self.post_filter.process_in_place(FilterMode::LowPass, out);
        self.diffuser.process(0.8 * diffusion * diffusion, 0.5 * diffusion + 0.25, out);
    }
}
