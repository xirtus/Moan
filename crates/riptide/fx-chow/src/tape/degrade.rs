// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/DegradeNoise.h`, `DegradeFilter.h` and `DegradeProcessor.h/.cpp`
//! (Surge XT, GPL-3.0-or-later; Jatin Chowdhury): tape degradation (noise, a wandering lowpass
//! and random gain).
//!
//! Upstream seeds each `std::minstd_rand` from `std::random_device`; here each generator is a
//! minstd generator seeded from the host's RNG at construction, so runs are not bit-repeatable
//! upstream either.
use crate::local_bb::lipol::LipolPs;
use crate::shared::smoothed_value::SmoothedMult;
use symp_riptide_core::bb::rng::SurgeRng;
use symp_riptide_core::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `std::uniform_real_distribution<float>(lo, hi)` over a minstd generator.
#[derive(Clone, Debug)]
pub struct UniformRng {
    rng: SurgeRng,
    lo: f32,
    hi: f32,
}
impl UniformRng {
    pub fn new(seed: u32, lo: f32, hi: f32) -> Self {
        UniformRng {
            rng: SurgeRng::new(seed),
            lo,
            hi,
        }
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.lo + self.rng.unif01() * (self.hi - self.lo)
    }
}

/// Noise for the tape degrade effect.
pub struct DegradeNoise {
    cur_gain: f32,
    prev_gain: f32,
    urng: UniformRng, // A uniform -0.5,0.5 RNG
}

impl DegradeNoise {
    pub fn new(seed: u32) -> Self {
        DegradeNoise {
            cur_gain: 0.0,
            prev_gain: 0.0,
            urng: UniformRng::new(seed, -0.5, 0.5),
        }
    }
    pub fn set_gain(&mut self, g: f32) {
        self.cur_gain = g;
    }
    pub fn prepare(&mut self) {
        self.prev_gain = self.cur_gain;
    }
    pub fn process_block(&mut self, buffer: &mut [f32]) {
        let num_samples = buffer.len();
        if self.cur_gain == self.prev_gain {
            for x in buffer.iter_mut() {
                *x += self.urng.next() * self.cur_gain;
            }
        } else {
            for (n, x) in buffer.iter_mut().enumerate() {
                let t = n as f32 / num_samples as f32;
                *x += self.urng.next() * ((self.cur_gain * t) + (self.prev_gain * (1.0 - t)));
            }
            self.prev_gain = self.cur_gain;
        }
    }
}

/// First-order lowpass for the tape degrade effect.
#[derive(Clone, Copy, Debug)]
pub struct DegradeFilter {
    freq: SmoothedMult,
    fs: f32,
    a: [f32; 2],
    b: [f32; 2],
    z: [f32; 2],
}

const DEGRADE_FILTER_NUM_STEPS: i32 = 200;

impl Default for DegradeFilter {
    fn default() -> Self {
        let mut freq = SmoothedMult::new(20000.0);
        freq.reset(DEGRADE_FILTER_NUM_STEPS);
        DegradeFilter {
            freq,
            fs: 44100.0,
            a: [1.0, 0.0],
            b: [1.0, 0.0],
            z: [1.0, 0.0],
        }
    }
}

impl DegradeFilter {
    pub fn reset(&mut self, sample_rate: f32, steps: i32) {
        self.fs = sample_rate;
        self.z = [0.0; 2];
        if steps > 0 {
            self.freq.reset(steps);
        }
        let t = self.freq.get_target_value();
        self.freq.set_current_and_target_value(t);
        self.calc_coefs(self.freq.get_current_value());
    }

    #[inline]
    pub fn calc_coefs(&mut self, fc: f32) {
        let wc = (2.0 * core::f64::consts::PI * fc as f64 / self.fs as f64) as f32;
        let c = 1.0 / (wc / 2.0).tan();
        let a0 = c + 1.0;
        self.b[0] = 1.0 / a0;
        self.b[1] = self.b[0];
        self.a[1] = (1.0 - c) / a0;
    }

    #[inline]
    pub fn process(&mut self, buffer: &mut [f32]) {
        for x in buffer.iter_mut() {
            if self.freq.is_smoothing() {
                let f = self.freq.get_next_value();
                self.calc_coefs(f);
            }
            *x = self.process_sample(*x);
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let y = self.z[1] + x * self.b[0];
        self.z[1] = x * self.b[1] - y * self.a[1];
        y
    }

    pub fn set_freq(&mut self, f: f32) {
        self.freq.set_target_value(f);
    }
}

pub struct DegradeProcessor {
    noise_proc: [DegradeNoise; 2],
    filter_proc: [DegradeFilter; 2],
    gain: LipolPs,
    urng: UniformRng, // A uniform -0.5,0.5 RNG
    fs: f32,
}

impl DegradeProcessor {
    pub fn new(seeds: [u32; 3]) -> Self {
        let mut gain = LipolPs::new();
        gain.set_target(1.0);
        DegradeProcessor {
            noise_proc: [DegradeNoise::new(seeds[1]), DegradeNoise::new(seeds[2])],
            filter_proc: [DegradeFilter::default(); 2],
            gain,
            urng: UniformRng::new(seeds[0], -0.5, 0.5),
            fs: 44100.0,
        }
    }

    pub fn set_params(&mut self, depth_param: f32, amt_param: f32, var_param: f32) {
        let freq_hz = 200.0 * (20000.0f32 / 200.0).powf(1.0 - amt_param);
        for ch in 0..2 {
            self.noise_proc[ch].set_gain(0.5 * depth_param * amt_param);
            let f =
                (freq_hz + (var_param * (freq_hz / 0.6) * self.urng.next())).min(0.49 * self.fs);
            self.filter_proc[ch].set_freq(f);
        }
        let gain_db = (var_param * 36.0 * self.urng.next()).min(3.0);
        self.gain.set_target_smoothed(10.0f32.powf(gain_db * 0.05));
    }

    pub fn prepare_to_play(&mut self, sample_rate: f64, _samples_per_block: usize) {
        self.fs = sample_rate as f32;
        for ch in 0..2 {
            self.noise_proc[ch].prepare();
            self.filter_proc[ch].reset(sample_rate as f32, 20);
        }
    }

    pub fn process_block(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        self.noise_proc[0].process_block(l);
        self.noise_proc[1].process_block(r);
        self.filter_proc[0].process(l);
        self.filter_proc[1].process(r);
        self.gain.multiply_2_blocks(l, r);
    }
}
