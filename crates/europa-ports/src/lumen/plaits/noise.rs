// SPDX-License-Identifier: MIT
//! Plaits noise sources (Copyright 2016 Emilie Gillet, MIT): clocked noise, dust,
//! particles, smooth/fractal random generators.

use crate::lumen::stmlib::*;

#[derive(Default)]
pub struct ClockedNoise {
    phase: f32,
    sample: f32,
    next_sample: f32,
    frequency: f32,
}

impl ClockedNoise {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.sample = 0.0;
        self.next_sample = 0.0;
        self.frequency = 0.001;
    }
    pub fn render(&mut self, sync: bool, frequency: f32, out: &mut [f32]) {
        let frequency = constrain(frequency, 0.0, 1.0);
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, out.len());
        let mut next_sample = self.next_sample;
        let mut sample = self.sample;
        if sync {
            self.phase = 1.0;
        }
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let frequency = fm.next();
            let raw_sample = Random::get_float() * 2.0 - 1.0;
            let raw_amount = constrain(4.0 * (frequency - 0.25), 0.0, 1.0);
            self.phase += frequency;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let t = self.phase / frequency;
                let discontinuity = raw_sample - sample;
                this_sample += discontinuity * this_blep_sample(t);
                next_sample += discontinuity * next_blep_sample(t);
                sample = raw_sample;
            }
            next_sample += sample;
            *o = this_sample + raw_amount * (raw_sample - this_sample);
        }
        self.next_sample = next_sample;
        self.sample = sample;
        fm.done(&mut self.frequency);
    }
}

#[inline]
pub fn dust(frequency: f32) -> f32 {
    let inv_frequency = 1.0 / frequency;
    let u = Random::get_float();
    if u < frequency { u * inv_frequency } else { 0.0 }
}

#[derive(Default)]
pub struct Particle {
    pre_gain: f32,
    filter: Svf,
}

impl Particle {
    pub fn init(&mut self) {
        self.pre_gain = 0.0;
        self.filter.init();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sync: bool, density: f32, gain: f32, frequency: f32, spread: f32, q: f32, out: &mut [f32], aux: &mut [f32]) {
        let mut u = Random::get_float();
        if sync {
            u = density;
        }
        let mut can_randomize_frequency = true;
        for i in 0..out.len() {
            let mut s = 0.0;
            if u <= density {
                s = u * gain;
                if can_randomize_frequency {
                    let u = 2.0 * Random::get_float() - 1.0;
                    let f = (semitones_to_ratio(spread * u) * frequency).min(0.25);
                    self.pre_gain = 0.5 / sqrt(q * f * sqrt(density));
                    self.filter.set_f_q(FreqApprox::Dirty, f, q);
                    can_randomize_frequency = false;
                }
            }
            aux[i] += s;
            out[i] += self.filter.process(FilterMode::BandPass, self.pre_gain * s);
            u = Random::get_float();
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct SmoothRandomGenerator {
    phase: f32,
    from: f32,
    interval: f32,
}

impl SmoothRandomGenerator {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    pub fn render(&mut self, frequency: f32) -> f32 {
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from += self.interval;
            self.interval = Random::get_float() * 2.0 - 1.0 - self.from;
        }
        let t = self.phase * self.phase * (3.0 - 2.0 * self.phase);
        self.from + self.interval * t
    }
}

pub struct FractalRandomGenerator<const ORDER: usize> {
    generator: [SmoothRandomGenerator; ORDER],
}

impl<const ORDER: usize> Default for FractalRandomGenerator<ORDER> {
    fn default() -> Self {
        Self { generator: [SmoothRandomGenerator::default(); ORDER] }
    }
}

impl<const ORDER: usize> FractalRandomGenerator<ORDER> {
    pub fn init(&mut self) {
        for g in self.generator.iter_mut() {
            g.init();
        }
    }
    pub fn render(&mut self, frequency: f32) -> f32 {
        self.render_decay(frequency, 0.5)
    }
    pub fn render_decay(&mut self, mut frequency: f32, decay: f32) -> f32 {
        let mut gain = 0.5;
        let mut sum = 0.0;
        for g in self.generator.iter_mut() {
            sum += g.render(frequency) * gain;
            gain *= decay;
            frequency *= 2.0;
        }
        sum
    }
}
