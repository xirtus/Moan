// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of `plaits/dsp/noise/*.h` (Copyright 2016 Emilie Gillet, MIT licence).
#![allow(dead_code)]
use super::stmlib::*;

// ---- clocked_noise.h: noise processed by a sample and hold running at a target frequency. ----

#[derive(Clone, Copy, Default)]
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
        let size = out.len();
        let frequency = constrain(frequency, 0.0, 1.0);
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut next_sample = self.next_sample;
        let mut sample = self.sample;

        if sync {
            self.phase = 1.0;
        }

        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;

            let frequency = fm.next();
            let raw_sample = random::get_float() * 2.0 - 1.0;
            let raw_amount = constrain(4.0 * (frequency - 0.25), 0.0, 1.0);

            self.phase += frequency;

            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let t = self.phase / frequency;
                let new_sample = raw_sample;
                let discontinuity = new_sample - sample;
                this_sample += discontinuity * this_blep_sample(t);
                next_sample += discontinuity * next_blep_sample(t);
                sample = new_sample;
            }
            next_sample += sample;
            *o = this_sample + raw_amount * (raw_sample - this_sample);
        }
        self.next_sample = next_sample;
        self.sample = sample;
        self.frequency = fm.value;
    }
}

// ---- dust.h: randomly clocked samples. ----

#[inline]
pub fn dust(frequency: f32) -> f32 {
    let inv_frequency = 1.0 / frequency;
    let u = random::get_float();
    if u < frequency {
        u * inv_frequency
    } else {
        0.0
    }
}

// ---- particle.h: random impulse train processed by a resonant filter. ----

#[derive(Clone, Copy, Default)]
pub struct Particle {
    pre_gain: f32,
    filter: Svf,
}

impl Particle {
    pub fn init(&mut self) {
        self.pre_gain = 0.0;
        self.filter.init();
    }

    pub fn render(
        &mut self,
        sync: bool,
        density: f32,
        gain: f32,
        frequency: f32,
        spread: f32,
        q: f32,
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let mut u = random::get_float();
        if sync {
            u = density;
        }
        let mut can_radomize_frequency = true;
        for (o, a) in out.iter_mut().zip(aux.iter_mut()) {
            let mut s = 0.0f32;
            if u <= density {
                s = u * gain;
                if can_radomize_frequency {
                    let u = 2.0 * random::get_float() - 1.0;
                    let f = (semitones_to_ratio(spread * u) * frequency).min(0.25);
                    self.pre_gain = 0.5 / sqrt(q * f * sqrt(density));
                    self.filter.set_f_q(FrequencyApproximation::Dirty, f, q);
                    // Keep the cutoff constant for this whole block.
                    can_radomize_frequency = false;
                }
            }
            *a += s;
            *o += self.filter.process(FilterMode::BandPass, self.pre_gain * s);
            u = random::get_float();
        }
    }
}

// ---- smooth_random_generator.h: smooth random generator for the internal modulations. ----

#[derive(Clone, Copy, Default)]
pub struct SmoothRandomGenerator {
    phase: f32,
    from: f32,
    interval: f32,
}

impl SmoothRandomGenerator {
    pub fn init(&mut self) {
        *self = SmoothRandomGenerator::default();
    }
    pub fn render(&mut self, frequency: f32) -> f32 {
        self.phase += frequency;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from += self.interval;
            self.interval = random::get_float() * 2.0 - 1.0 - self.from;
        }
        let t = self.phase * self.phase * (3.0 - 2.0 * self.phase);
        self.from + self.interval * t
    }
}

// ---- fractal_random_generator.h: stack octaves of a noise source to generate a fractal noise. ----

#[derive(Clone, Copy)]
pub struct FractalRandomGenerator<const ORDER: usize> {
    generator: [SmoothRandomGenerator; ORDER],
}

impl<const ORDER: usize> Default for FractalRandomGenerator<ORDER> {
    fn default() -> Self {
        FractalRandomGenerator {
            generator: [SmoothRandomGenerator::default(); ORDER],
        }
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
    pub fn render_decay(&mut self, frequency: f32, decay: f32) -> f32 {
        let mut frequency = frequency;
        let mut gain = 0.5f32;
        let mut sum = 0.0f32;
        for g in self.generator.iter_mut() {
            sum += g.render(frequency) * gain;
            gain *= decay;
            frequency *= 2.0;
        }
        sum
    }
}
