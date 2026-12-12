// SPDX-License-Identifier: GPL-3.0-or-later
//! Core Noise: port of VCV Fundamental `Noise` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! White, pink (Voss), red, violet, blue, gray (inverse A-weighting) and black (uniform) noise.

use alloc::boxed::Box;

use crate::dsp::fft::RealFft;
use crate::dsp::{IirFilter, Random};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

/// Voss pink-noise generator (Fundamental `PinkNoiseGenerator<8>`).
pub struct PinkNoise {
    frame: i32,
    values: [f32; 8],
}

impl Default for PinkNoise {
    fn default() -> Self {
        PinkNoise { frame: -1, values: [0.0; 8] }
    }
}

impl PinkNoise {
    pub fn process(&mut self, rng: &mut Random) -> f32 {
        let last = self.frame;
        self.frame += 1;
        if self.frame >= 1 << 8 {
            self.frame = 0;
        }
        let diff = last ^ self.frame;
        let mut sum = 0.0;
        for i in 0..8 {
            if diff & (1 << i) != 0 {
                self.values[i] = rng.uniform() - 0.5;
            }
            sum += self.values[i];
        }
        sum
    }
}

const GRAY_LEN: usize = 1024;

/// Fundamental `InverseAWeightingFFTFilter`: block FFT filter, 1024-sample latency.
/// (Its bin-to-frequency mapping is half the true frequency; kept so it sounds the same.)
struct GrayFilter {
    input: Box<[f32; GRAY_LEN]>,
    output: Box<[f32; GRAY_LEN]>,
    freq: Box<[f32; GRAY_LEN * 2]>,
    frame: usize,
    fft: RealFft,
}

impl GrayFilter {
    fn new() -> Self {
        GrayFilter {
            input: Box::new([0.0; GRAY_LEN]),
            output: Box::new([0.0; GRAY_LEN]),
            freq: Box::new([0.0; GRAY_LEN * 2]),
            frame: 0,
            fft: RealFft::new(GRAY_LEN),
        }
    }
    fn process(&mut self, delta_time: f32, x: f32) -> f32 {
        self.input[self.frame] = x;
        self.frame += 1;
        if self.frame >= GRAY_LEN {
            self.frame = 0;
            self.fft.rfft(&self.input[..], &mut self.freq[..GRAY_LEN]);
            for i in 0..GRAY_LEN {
                let f = 1.0 / delta_time / 2.0 / GRAY_LEN as f32 * i as f32;
                let mut amp = 0.0;
                if (80.0..=20000.0).contains(&f) {
                    let f2 = f * f;
                    amp = ((424.36 + f2) * libm::sqrtf((11599.3 + f2) * (544496.0 + f2)) * (148693636.0 + f2))
                        / (148693636.0 * f2 * f2);
                }
                self.freq[2 * i] *= amp / GRAY_LEN as f32;
                self.freq[2 * i + 1] *= amp / GRAY_LEN as f32;
            }
            self.fft.irfft(&self.freq[..GRAY_LEN], &mut self.output[..]);
        }
        self.output[self.frame]
    }
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.noise",
    name: "Core Noise",
    family: "Core",
    description: "Seven colours of noise: white, pink, red, violet, blue, gray and black",
    tags: &["noise", "random"],
    hp: 3,
    params: &[],
    inputs: &[],
    outputs: &["White", "Pink", "Red", "Violet", "Blue", "Gray", "Black"],
    lights: 0,
    origin: Origin { model: "Noise", ..FUNDAMENTAL },
};

pub struct Noise {
    rng: Random,
    pink: PinkNoise,
    red: IirFilter<2, 2>,
    last_white: f32,
    last_pink: f32,
    gray: GrayFilter,
}

impl Default for Noise {
    fn default() -> Self {
        let mut red = IirFilter::default();
        red.set_coefficients(&[0.004_256_11, 0.004_256_11], &[-0.991_487_8]);
        Noise { rng: Random::default(), pink: PinkNoise::default(), red, last_white: 0.0, last_pink: 0.0, gray: GrayFilter::new() }
    }
}

impl Noise {
    /// Seed this module's generator (each module gets its own stream; upstream shares one per thread).
    pub fn with_rng(mut self, rng: Random) -> Self {
        self.rng = rng;
        self
    }
}

impl RackModule for Noise {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let gain = 5.0 / libm::sqrtf(2.0);
        let on: [bool; 7] = core::array::from_fn(|k| io.outputs[k].is_connected());
        if on[0] || on[2] || on[3] || on[5] {
            let white = self.rng.normal();
            io.outputs[0].voltages[0] = white * gain;
            if on[2] {
                let red = self.red.process(white) / 0.0645;
                io.outputs[2].voltages[0] = red * gain;
            }
            if on[3] {
                let violet = (white - self.last_white) / 1.41;
                self.last_white = white;
                io.outputs[3].voltages[0] = violet * gain;
            }
            if on[5] {
                let gray = self.gray.process(args.sample_time, white) / 1.67;
                io.outputs[5].voltages[0] = gray * gain;
            }
        }
        if on[1] || on[4] {
            let pink = self.pink.process(&mut self.rng) / 0.816;
            io.outputs[1].voltages[0] = pink * gain;
            if on[4] {
                let blue = (pink - self.last_pink) / 0.705;
                self.last_pink = pink;
                io.outputs[4].voltages[0] = blue * gain;
            }
        }
        if on[6] {
            let u = self.rng.uniform();
            io.outputs[6].voltages[0] = u * 10.0 - 5.0;
        }
    }
}
