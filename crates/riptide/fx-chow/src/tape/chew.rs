// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/ChewDropout.h` and `ChewProcessor.h/.cpp` (Surge XT,
//! GPL-3.0-or-later; Jatin Chowdhury): tape "chew" (crinkled tape dropouts with random timing).
use super::degrade::{DegradeFilter, UniformRng};
use crate::shared::smoothed_value::SmoothedLinear;
use symp_riptide_core::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Default)]
pub struct ChewDropout {
    mix_smooth: SmoothedLinear,
    power_smooth: [SmoothedLinear; 2],
}

impl ChewDropout {
    pub fn set_mix(&mut self, m: f32) {
        self.mix_smooth.set_target_value(m);
    }
    pub fn set_power(&mut self, p: f32) {
        for s in self.power_smooth.iter_mut() {
            s.set_target_value(p);
        }
    }
    pub fn prepare(&mut self, sr: f64) {
        self.mix_smooth.reset_sr(sr, 0.01);
        let t = self.mix_smooth.get_target_value();
        self.mix_smooth.set_current_and_target_value(t);
        for s in self.power_smooth.iter_mut() {
            s.reset_sr(sr, 0.005);
            let t = s.get_target_value();
            s.set_current_and_target_value(t);
        }
    }
    pub fn process(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        if self.mix_smooth.get_target_value() == 0.0 && !self.mix_smooth.is_smoothing() {
            return;
        }
        for n in 0..BLOCK_SIZE {
            let mix = self.mix_smooth.get_next_value();
            l[n] = mix * self.dropout(l[n], 0) + (1.0 - mix) * l[n];
            r[n] = mix * self.dropout(r[n], 1) + (1.0 - mix) * r[n];
        }
    }
    #[inline]
    fn dropout(&mut self, x: f32, ch: usize) -> f32 {
        let sign = if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        };
        x.abs().powf(self.power_smooth[ch].get_next_value()) * sign
    }
}

pub struct ChewProcessor {
    freq: f32,
    depth: f32,
    var: f32,
    mix: f32,
    power: f32,
    dropout: ChewDropout,
    filt: [DegradeFilter; 2],
    urng02: UniformRng, // A uniform 0,2 RNG
    urng01: UniformRng, // A uniform 0,1 RNG
    samples_until_change: i32,
    is_crinkled: bool,
    sample_counter: i32,
    sample_rate: f32,
}

impl ChewProcessor {
    pub fn new(seeds: [u32; 2]) -> Self {
        ChewProcessor {
            freq: 0.0,
            depth: 0.0,
            var: 0.0,
            mix: 0.0,
            power: 0.0,
            dropout: ChewDropout::default(),
            filt: [DegradeFilter::default(); 2],
            urng02: UniformRng::new(seeds[0], 0.0, 2.0),
            urng01: UniformRng::new(seeds[1], 0.0, 1.0),
            samples_until_change: 1000,
            is_crinkled: false,
            sample_counter: 0,
            sample_rate: 44100.0,
        }
    }

    fn get_dry_time(&mut self) -> i32 {
        let t_scale = self.freq.powf(0.1);
        let var_scale = self.urng02.next().powf(self.var);
        let low_samples =
            ((1.0 - t_scale as f64) * self.sample_rate as f64 * var_scale as f64) as i32;
        let high_samples =
            ((2.0 - 1.99 * t_scale as f64) * self.sample_rate as f64 * var_scale as f64) as i32;
        low_samples + (self.urng01.next() * (high_samples - low_samples) as f32) as i32
    }

    fn get_wet_time(&mut self) -> i32 {
        let t_scale = self.freq.powf(0.1);
        let start = 0.2 + 0.8 * self.depth;
        let end = start - (0.001 + 0.01 * self.depth);
        let var_scale = self.urng02.next().powf(self.var);
        let low_samples =
            ((1.0 - t_scale as f64) * self.sample_rate as f64 * var_scale as f64) as i32;
        let high_samples = (((1.0 - t_scale as f64) + start as f64 - (end * t_scale) as f64)
            * self.sample_rate as f64
            * var_scale as f64) as i32;
        low_samples + (self.urng01.next() * (high_samples - low_samples) as f32) as i32
    }

    pub fn set_params(&mut self, new_freq: f32, new_depth: f32, new_var: f32) {
        self.freq = new_freq;
        self.depth = new_depth;
        self.var = new_var;
    }

    pub fn prepare(&mut self, sr: f64, _samples_per_block: usize) {
        self.sample_rate = sr as f32;
        self.dropout.prepare(sr);
        self.filt[0].reset(self.sample_rate, (sr * 0.02) as i32);
        self.filt[1].reset(self.sample_rate, (sr * 0.02) as i32);
        self.is_crinkled = false;
        self.samples_until_change = self.get_dry_time();
        self.sample_counter = 0;
    }

    pub fn process_block(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        let high_freq = 22000.0f32.min(0.49 * self.sample_rate);
        let freq_change = high_freq - 5000.0;

        if self.freq == 0.0 {
            self.mix = 0.0;
            self.filt[0].set_freq(high_freq);
            self.filt[1].set_freq(high_freq);
        } else if self.freq == 1.0 {
            self.mix = 1.0;
            self.power = 3.0 * self.depth;
            self.filt[0].set_freq(high_freq - freq_change * self.depth);
            self.filt[1].set_freq(high_freq - freq_change * self.depth);
        } else if self.sample_counter >= self.samples_until_change {
            self.sample_counter = 0;
            self.is_crinkled = !self.is_crinkled;

            if self.is_crinkled {
                // start crinkle
                self.mix = 1.0;
                self.power = (1.0 + self.urng02.next()) * self.depth;
                self.filt[0].set_freq(high_freq - freq_change * self.depth);
                self.filt[1].set_freq(high_freq - freq_change * self.depth);
                self.samples_until_change = self.get_wet_time();
            } else {
                // end crinkle
                self.mix = 0.0;
                self.filt[0].set_freq(high_freq);
                self.filt[1].set_freq(high_freq);
                self.samples_until_change = self.get_dry_time();
            }
        } else {
            self.power = (1.0 + self.urng02.next()) * self.depth;
            if self.is_crinkled {
                self.filt[0].set_freq(high_freq - freq_change * self.depth);
                self.filt[1].set_freq(high_freq - freq_change * self.depth);
            }
        }

        self.dropout.set_mix(self.mix);
        self.dropout.set_power(1.0 + self.power);
        self.dropout.process(l, r);
        self.filt[0].process(l);
        self.filt[1].process(r);
        self.sample_counter += BLOCK_SIZE as i32;
    }
}
