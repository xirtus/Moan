// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/swarm_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Swarm of sawtooths and sines.
use super::Engine;
use crate::plaits::oscillator::oscillator::K_MAX_FREQUENCY;
use crate::plaits::oscillator::sine_oscillator::FastSineOscillator;
use crate::plaits::resources::LUT_SINE;
use crate::plaits::stmlib::*;
use crate::plaits::{note_to_frequency, EngineParameters, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED};

pub const K_NUM_SWARM_VOICES: usize = 8;

#[derive(Clone, Copy, Default)]
pub struct GrainEnvelope {
    from: f32,
    interval: f32,
    phase: f32,
    fm: f32,
    amplitude: f32,
    previous_size_ratio: f32,
    /// Not set by `Init` in C++; starts from zero here.
    filter_coefficient: f32,
}

impl GrainEnvelope {
    pub fn init(&mut self) {
        self.from = 0.0;
        self.interval = 1.0;
        self.phase = 1.0;
        self.fm = 0.0;
        self.amplitude = 0.5;
        self.previous_size_ratio = 0.0;
    }

    #[inline]
    pub fn step(&mut self, rate: f32, burst_mode: bool, start_burst: bool) {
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
            self.interval = random::get_float() - self.from;
            // Randomize the duration of the grain.
            if burst_mode {
                self.fm *= 0.8 + 0.2 * random::get_float();
            } else {
                self.fm = 0.5 + 1.5 * random::get_float();
            }
        }
    }

    #[inline]
    pub fn frequency(&self, size_ratio: f32) -> f32 {
        // We approximate two overlapping grains of frequencies f1 and f2
        // By a continuous tone ramping from f1 to f2. This allows a continuous
        // transition between the "grain cloud" and "swarm of glissandi" textures.
        if size_ratio < 1.0 {
            2.0 * (self.from + self.interval * self.phase) - 1.0
        } else {
            self.from
        }
    }

    #[inline]
    pub fn amplitude(&mut self, size_ratio: f32) -> f32 {
        let mut target_amplitude = 1.0f32;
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
        one_pole(
            &mut self.amplitude,
            target_amplitude,
            0.5 - self.filter_coefficient,
        );
        self.amplitude
    }
}

#[derive(Clone, Copy, Default)]
pub struct AdditiveSawOscillator {
    phase: f32,
    next_sample: f32,
    frequency: f32,
    gain: f32,
}

impl AdditiveSawOscillator {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.next_sample = 0.0;
        self.frequency = 0.01;
        self.gain = 0.0;
    }

    #[inline]
    pub fn render(&mut self, frequency: f32, level: f32, out: &mut [f32]) {
        let size = out.len();
        let frequency = if frequency >= K_MAX_FREQUENCY {
            K_MAX_FREQUENCY
        } else {
            frequency
        };
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut gain = ParameterInterpolator::new(self.gain, level, size);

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
        self.frequency = fm.value;
        self.gain = gain.value;
    }
}

#[derive(Clone, Copy, Default)]
pub struct SwarmVoice {
    rank: f32,
    envelope: GrainEnvelope,
    saw: AdditiveSawOscillator,
    sine: FastSineOscillator,
}

impl SwarmVoice {
    pub fn init(&mut self, rank: f32) {
        self.rank = rank;
        self.envelope.init();
        self.saw.init();
        self.sine.init();
    }

    pub fn render(
        &mut self,
        f0: f32,
        density: f32,
        burst_mode: bool,
        start_burst: bool,
        spread: f32,
        size_ratio: f32,
        saw: &mut [f32],
        sine: &mut [f32],
    ) {
        self.envelope.step(density, burst_mode, start_burst);

        let scale = 1.0 / K_NUM_SWARM_VOICES as f32;
        let amplitude = self.envelope.amplitude(size_ratio) * scale;

        let expo_amount = self.envelope.frequency(size_ratio);
        let mut f0 = f0 * semitones_to_ratio(48.0 * expo_amount * spread * self.rank);

        let linear_amount = self.rank * (self.rank + 0.01) * spread * 0.25;
        f0 *= 1.0 + linear_amount;

        self.saw.render(f0, amplitude, saw);
        self.sine.render_add(f0, amplitude, sine);
    }
}

#[derive(Clone, Copy, Default)]
pub struct SwarmEngine {
    swarm_voice: [SwarmVoice; K_NUM_SWARM_VOICES],
}

impl Engine for SwarmEngine {
    fn init(&mut self, _allocator: &mut BufferAllocator, _ram: RamPtr) {
        // `(kNumSwarmVoices - 1) / 2` is an integer division in C++.
        let n = ((K_NUM_SWARM_VOICES - 1) / 2) as f32;
        for (i, v) in self.swarm_voice.iter_mut().enumerate() {
            let rank = (i as f32 - n) / n;
            v.init(rank);
        }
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
        let f0 = note_to_frequency(p.note);
        let control_rate = size as f32;
        let density = note_to_frequency(p.timbre * 120.0) * 0.025 * control_rate;
        let spread = p.harmonics * p.harmonics * p.harmonics;
        let mut size_ratio = 0.25 * semitones_to_ratio((1.0 - p.morph) * 84.0);

        let burst_mode = p.trigger & TRIGGER_UNPATCHED == 0;
        let start_burst = p.trigger & TRIGGER_RISING_EDGE != 0;

        out.fill(0.0);
        aux.fill(0.0);

        for v in self.swarm_voice.iter_mut() {
            v.render(
                f0,
                density,
                burst_mode,
                start_burst,
                spread,
                size_ratio,
                out,
                aux,
            );
            size_ratio *= 0.97;
        }
    }
}
