// SPDX-License-Identifier: MIT
//! Plaits `SwarmEngine`: 8 enveloped saw/sine voices.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::osc::{FastSineOscillator, MAX_FREQUENCY};
use crate::lumen::plaits::resources::LUT_SINE;
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters};
use crate::lumen::stmlib::*;

const NUM_SWARM_VOICES: usize = 8;

#[derive(Default)]
struct GrainEnvelope {
    from: f32,
    interval: f32,
    phase: f32,
    fm: f32,
    amplitude: f32,
    previous_size_ratio: f32,
    filter_coefficient: f32,
}

impl GrainEnvelope {
    fn init(&mut self) {
        self.from = 0.0;
        self.interval = 1.0;
        self.phase = 1.0;
        self.fm = 0.0;
        self.amplitude = 0.5;
        self.previous_size_ratio = 0.0;
    }
    fn step(&mut self, rate: f32, burst_mode: bool, start_burst: bool) {
        let mut randomize = false;
        if start_burst {
            self.phase = 0.5;
            self.fm = 16.0;
            randomize = true;
        } else {
            self.phase += rate * self.fm;
            if self.phase >= 1.0 {
                self.phase -= (self.phase as i32) as f32;
                randomize = true;
            }
        }
        if randomize {
            self.from += self.interval;
            self.interval = Random::get_float() - self.from;
            if burst_mode {
                self.fm *= 0.8 + 0.2 * Random::get_float();
            } else {
                self.fm = 0.5 + 1.5 * Random::get_float();
            }
        }
    }
    fn frequency(&self, size_ratio: f32) -> f32 {
        if size_ratio < 1.0 {
            2.0 * (self.from + self.interval * self.phase) - 1.0
        } else {
            self.from
        }
    }
    fn amplitude(&mut self, size_ratio: f32) -> f32 {
        let mut target_amplitude = 1.0;
        if size_ratio >= 1.0 {
            let phase = constrain((self.phase - 0.5) * size_ratio, -1.0, 1.0);
            let e = interpolate_wrap(&LUT_SINE, 0.5 * phase + 1.25, 1024.0);
            target_amplitude = 0.5 * (e + 1.0);
        }
        if (size_ratio >= 1.0) ^ (self.previous_size_ratio >= 1.0) {
            self.filter_coefficient = 0.5;
        }
        self.filter_coefficient *= 0.95;
        self.previous_size_ratio = size_ratio;
        one_pole(&mut self.amplitude, target_amplitude, 0.5 - self.filter_coefficient);
        self.amplitude
    }
}

#[derive(Default)]
struct AdditiveSawOscillator {
    phase: f32,
    next_sample: f32,
    frequency: f32,
    gain: f32,
}

impl AdditiveSawOscillator {
    fn init(&mut self) {
        self.phase = 0.0;
        self.next_sample = 0.0;
        self.frequency = 0.01;
        self.gain = 0.0;
    }
    fn render(&mut self, frequency: f32, level: f32, out: &mut [f32]) {
        let frequency = if frequency >= MAX_FREQUENCY { MAX_FREQUENCY } else { frequency };
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, out.len());
        let mut gain = ParameterInterpolator::new(self.gain, level, out.len());
        let mut next_sample = self.next_sample;
        let mut phase = self.phase;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            next_sample = 0.0;
            let frequency = fm.next();
            phase += frequency;
            if phase >= 1.0 {
                phase -= 1.0;
                let t = phase / frequency;
                this_sample -= this_blep_sample(t);
                next_sample -= next_blep_sample(t);
            }
            next_sample += phase;
            *o += (2.0 * this_sample - 1.0) * gain.next();
        }
        self.phase = phase;
        self.next_sample = next_sample;
        fm.done(&mut self.frequency);
        gain.done(&mut self.gain);
    }
}

#[derive(Default)]
struct SwarmVoice {
    rank: f32,
    envelope: GrainEnvelope,
    saw: AdditiveSawOscillator,
    sine: FastSineOscillator,
}

impl SwarmVoice {
    fn init(&mut self, rank: f32) {
        self.rank = rank;
        self.envelope.init();
        self.saw.init();
        self.sine.init();
    }
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, mut f0: f32, density: f32, burst_mode: bool, start_burst: bool, spread: f32, size_ratio: f32, saw: &mut [f32], sine: &mut [f32]) {
        self.envelope.step(density, burst_mode, start_burst);
        let scale = 1.0 / NUM_SWARM_VOICES as f32;
        let amplitude = self.envelope.amplitude(size_ratio) * scale;
        let expo_amount = self.envelope.frequency(size_ratio);
        f0 *= semitones_to_ratio(48.0 * expo_amount * spread * self.rank);
        let linear_amount = self.rank * (self.rank + 0.01) * spread * 0.25;
        f0 *= 1.0 + linear_amount;
        self.saw.render(f0, amplitude, saw);
        self.sine.render_add(f0, amplitude, sine);
    }
}

#[derive(Default)]
pub struct SwarmEngine {
    voice: [SwarmVoice; NUM_SWARM_VOICES],
}

impl Engine for SwarmEngine {
    fn init(&mut self) {
        // C++: `const float n = (kNumSwarmVoices - 1) / 2;` is integer division (3).
        let n = ((NUM_SWARM_VOICES - 1) / 2) as f32;
        for (i, v) in self.voice.iter_mut().enumerate() {
            v.init((i as f32 - n) / n);
        }
    }
    fn reset(&mut self) {}
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], _e: &mut bool) {
        let f0 = note_to_frequency(p.note);
        let control_rate = out.len() as f32;
        let density = note_to_frequency(p.timbre * 120.0) * 0.025 * control_rate;
        let spread = p.harmonics * p.harmonics * p.harmonics;
        let mut size_ratio = 0.25 * semitones_to_ratio((1.0 - p.morph) * 84.0);
        let (unpatched, rising) = trigger_bits(p.trigger);
        let burst_mode = !unpatched;
        let start_burst = rising;
        out.iter_mut().for_each(|x| *x = 0.0);
        aux.iter_mut().for_each(|x| *x = 0.0);
        for v in self.voice.iter_mut() {
            v.render(f0, density, burst_mode, start_burst, spread, size_ratio, out, aux);
            size_ratio *= 0.97;
        }
    }
}
