// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/drums/hi_hat.h` (Copyright 2016 Emilie Gillet, MIT licence).
//! 808 HH, with a few extra parameters to push things to the CY territory...
//! The metallic noise source can be swapped for another kind of "metallic noise", for
//! results which are more similar to KR-55 or FM hi-hats.
use crate::plaits::oscillator::oscillator::{Oscillator, OscillatorShape};
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

/// 808 style "metallic noise" with 6 square oscillators.
#[derive(Clone, Copy, Default)]
pub struct SquareNoise {
    phase: [u32; 6],
}

impl SquareNoise {
    pub fn init(&mut self) {
        self.phase = [0; 6];
    }

    pub fn render(&mut self, f0: f32, _temp_1: &mut [f32], _temp_2: &mut [f32], out: &mut [f32]) {
        // Nominal f0: 414 Hz
        const RATIOS: [f32; 6] = [1.0, 1.304, 1.466, 1.787, 1.932, 2.536];

        let mut increment = [0u32; 6];
        let mut phase = [0u32; 6];
        for i in 0..6 {
            let mut f = f0 * RATIOS[i];
            if f >= 0.499 {
                f = 0.499;
            }
            increment[i] = (f * 4294967296.0) as u32;
            phase[i] = self.phase[i];
        }

        for o in out.iter_mut() {
            let mut noise = 0u32;
            for i in 0..6 {
                phase[i] = phase[i].wrapping_add(increment[i]);
                noise += phase[i] >> 31;
            }
            *o = 0.33 * noise as f32 - 1.0;
        }

        self.phase = phase;
    }
}

#[derive(Clone, Copy, Default)]
pub struct RingModNoise {
    oscillator: [Oscillator; 6],
}

impl RingModNoise {
    pub fn init(&mut self) {
        for o in self.oscillator.iter_mut() {
            o.init();
        }
    }

    pub fn render(&mut self, f0: f32, temp_1: &mut [f32], temp_2: &mut [f32], out: &mut [f32]) {
        let ratio = f0 / (0.01 + f0);
        let f1a = 200.0 / K_SAMPLE_RATE * ratio;
        let f1b = 7530.0 / K_SAMPLE_RATE * ratio;
        let f2a = 510.0 / K_SAMPLE_RATE * ratio;
        let f2b = 8075.0 / K_SAMPLE_RATE * ratio;
        let f3a = 730.0 / K_SAMPLE_RATE * ratio;
        let f3b = 10500.0 / K_SAMPLE_RATE * ratio;

        out.fill(0.0);

        Self::render_pair(&mut self.oscillator[0..2], f1a, f1b, temp_1, temp_2, out);
        Self::render_pair(&mut self.oscillator[2..4], f2a, f2b, temp_1, temp_2, out);
        Self::render_pair(&mut self.oscillator[4..6], f3a, f3b, temp_1, temp_2, out);
    }

    fn render_pair(
        osc: &mut [Oscillator],
        f1: f32,
        f2: f32,
        temp_1: &mut [f32],
        temp_2: &mut [f32],
        out: &mut [f32],
    ) {
        let size = out.len();
        osc[0].render(OscillatorShape::Square, f1, 0.5, &mut temp_1[..size]);
        osc[1].render(OscillatorShape::Saw, f2, 0.5, &mut temp_2[..size]);
        for i in 0..size {
            out[i] += temp_1[i] * temp_2[i];
        }
    }
}

/// The metallic noise sources a [`HiHat`] can use.
pub trait MetallicNoiseSource: Default + Copy {
    fn init(&mut self);
    fn render(&mut self, f0: f32, temp_1: &mut [f32], temp_2: &mut [f32], out: &mut [f32]);
}
impl MetallicNoiseSource for SquareNoise {
    fn init(&mut self) {
        SquareNoise::init(self)
    }
    fn render(&mut self, f0: f32, t1: &mut [f32], t2: &mut [f32], out: &mut [f32]) {
        SquareNoise::render(self, f0, t1, t2, out)
    }
}
impl MetallicNoiseSource for RingModNoise {
    fn init(&mut self) {
        RingModNoise::init(self)
    }
    fn render(&mut self, f0: f32, t1: &mut [f32], t2: &mut [f32], out: &mut [f32]) {
        RingModNoise::render(self, f0, t1, t2, out)
    }
}

/// The VCA models (`SwingVCA` / `LinearVCA`).
pub trait Vca: Default + Copy {
    fn apply(s: f32, gain: f32) -> f32;
}
#[derive(Clone, Copy, Default)]
pub struct SwingVca;
impl Vca for SwingVca {
    #[inline(always)]
    fn apply(s: f32, gain: f32) -> f32 {
        let s = s * if s > 0.0 { 10.0 } else { 0.1 };
        let s = s / (1.0 + s.abs());
        (s + 1.0) * gain
    }
}
#[derive(Clone, Copy, Default)]
pub struct LinearVca;
impl Vca for LinearVca {
    #[inline(always)]
    fn apply(s: f32, gain: f32) -> f32 {
        s * gain
    }
}

/// `HiHat<MetallicNoiseSource, VCA, resonance>`.
#[derive(Clone, Copy, Default)]
pub struct HiHat<M: MetallicNoiseSource, V: Vca, const RESONANCE: bool> {
    envelope: f32,
    noise_clock: f32,
    noise_sample: f32,
    sustain_gain: f32,
    metallic_noise: M,
    noise_coloration_svf: Svf,
    hpf: Svf,
    _vca: V,
}

impl<M: MetallicNoiseSource, V: Vca, const RESONANCE: bool> HiHat<M, V, RESONANCE> {
    pub fn init(&mut self) {
        self.envelope = 0.0;
        self.noise_clock = 0.0;
        self.noise_sample = 0.0;
        self.sustain_gain = 0.0;
        self.metallic_noise.init();
        self.noise_coloration_svf.init();
        self.hpf.init();
    }

    pub fn render(
        &mut self,
        sustain: bool,
        trigger: bool,
        accent: f32,
        f0: f32,
        tone: f32,
        decay: f32,
        noisiness: f32,
        temp_1: &mut [f32],
        temp_2: &mut [f32],
        out: &mut [f32],
    ) {
        let size = out.len();
        let envelope_decay = 1.0 - 0.003 * semitones_to_ratio(-decay * 84.0);
        let cut_decay = 1.0 - 0.0025 * semitones_to_ratio(-decay * 36.0);

        if trigger {
            self.envelope = (1.5 + 0.5 * (1.0 - decay)) * (0.3 + 0.7 * accent);
        }

        // Render the metallic noise.
        self.metallic_noise.render(2.0 * f0, temp_1, temp_2, out);

        // Apply BPF on the metallic noise.
        let cutoff = constrain(
            150.0 / K_SAMPLE_RATE * semitones_to_ratio(tone * 72.0),
            0.0,
            16000.0 / K_SAMPLE_RATE,
        );
        self.noise_coloration_svf.set_f_q(
            FrequencyApproximation::Accurate,
            cutoff,
            if RESONANCE { 3.0 + 6.0 * tone } else { 1.0 },
        );
        self.noise_coloration_svf
            .process_in_place(FilterMode::BandPass, out);

        // This is not at all part of the 808 circuit! But to add more variety, we
        // add a variable amount of clocked noise to the output of the 6 schmitt
        // trigger oscillators.
        let noisiness = noisiness * noisiness;
        let noise_f = constrain(f0 * (16.0 + 16.0 * (1.0 - noisiness)), 0.0, 0.5);

        for o in out.iter_mut() {
            self.noise_clock += noise_f;
            if self.noise_clock >= 1.0 {
                self.noise_clock -= 1.0;
                self.noise_sample = random::get_float() - 0.5;
            }
            *o += noisiness * (self.noise_sample - *o);
        }

        // Apply VCA.
        let mut sustain_gain = ParameterInterpolator::new(self.sustain_gain, accent * decay, size);
        for o in out.iter_mut() {
            self.envelope *= if self.envelope > 0.5 {
                envelope_decay
            } else {
                cut_decay
            };
            *o = V::apply(
                *o,
                if sustain {
                    sustain_gain.next()
                } else {
                    self.envelope
                },
            );
        }
        self.sustain_gain = sustain_gain.value;

        self.hpf
            .set_f_q(FrequencyApproximation::Accurate, cutoff, 0.5);
        self.hpf.process_in_place(FilterMode::HighPass, out);
    }
}
