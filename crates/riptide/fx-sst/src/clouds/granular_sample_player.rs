// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/granular_sample_player.h` (Copyright 2014 Emilie Gillet, MIT licence;
//! see NOTICE.md).
use super::audio_buffer::AudioBuffer;
use super::grain::{Grain, GRAIN_QUALITY_HIGH, GRAIN_QUALITY_MEDIUM};
use super::mem::Mem;
use super::parameters::{FloatFrame, Parameters, MAX_BLOCK_SIZE};
use super::resources::{LUT_GRAIN_SIZE, LUT_SIN};
use super::stmlib::*;

pub const MAX_NUM_GRAINS: usize = 64;

pub struct GranularSamplePlayer {
    max_num_grains: i32,
    num_midfi_grains: i32,
    num_channels: i32,
    num_grains: f32,
    gain_normalization: f32,
    grain_size_hint: f32,
    grain_rate_phasor: f32,
    grains: [Grain; MAX_NUM_GRAINS],
    available_grains: [i32; MAX_NUM_GRAINS],
    envelope_buffer: [f32; MAX_BLOCK_SIZE],
}

impl Default for GranularSamplePlayer {
    fn default() -> Self {
        GranularSamplePlayer {
            max_num_grains: 0,
            num_midfi_grains: 0,
            num_channels: 0,
            num_grains: 0.0,
            gain_normalization: 0.0,
            grain_size_hint: 0.0,
            grain_rate_phasor: 0.0,
            grains: [Grain::default(); MAX_NUM_GRAINS],
            available_grains: [0; MAX_NUM_GRAINS],
            envelope_buffer: [0.0; MAX_BLOCK_SIZE],
        }
    }
}

impl GranularSamplePlayer {
    pub fn init(&mut self, num_channels: i32, max_num_grains: i32) {
        self.max_num_grains = max_num_grains;
        self.num_midfi_grains = 3 * max_num_grains / 4;
        self.gain_normalization = 1.0;
        for g in self.grains.iter_mut() {
            g.init();
        }
        self.num_grains = 0.0;
        self.num_channels = num_channels;
        self.grain_size_hint = 1024.0;
    }

    pub fn play<const MU: bool>(
        &mut self,
        mem: &Mem,
        buffer: &[AudioBuffer<MU>; 2],
        parameters: &Parameters,
        out: &mut [FloatFrame],
        rng: &mut Random,
    ) {
        let size = out.len();
        let mut overlap = parameters.granular.overlap;
        overlap = overlap * overlap * overlap;
        let target_num_grains = self.max_num_grains as f32 * overlap;
        let mut p = target_num_grains / self.grain_size_hint;
        let space_between_grains = self.grain_size_hint / target_num_grains;
        if parameters.granular.use_deterministic_seed {
            p = -1.0;
        } else {
            self.grain_rate_phasor = -1000.0;
        }

        // Build a list of available grains.
        let mut num_available_grains = self.fill_available_grains_list();

        // Try to schedule new grains.
        let mut seed_trigger = parameters.trigger;
        for t in 0..size {
            self.grain_rate_phasor += 1.0;
            let seed_probabilistic = rng.get_float() < p && target_num_grains > self.num_grains;
            let seed_deterministic = self.grain_rate_phasor >= space_between_grains;
            let seed = seed_probabilistic || seed_deterministic || seed_trigger;
            if num_available_grains != 0 && seed {
                num_available_grains -= 1;
                let index = self.available_grains[num_available_grains as usize] as usize;
                let quality = if num_available_grains < self.num_midfi_grains {
                    GRAIN_QUALITY_MEDIUM
                } else {
                    GRAIN_QUALITY_HIGH
                };
                self.schedule_grain(
                    index,
                    parameters,
                    t as i32,
                    buffer[0].size(),
                    buffer[0].head() - size as i32 + t as i32,
                    quality,
                    rng,
                );
                self.grain_rate_phasor = 0.0;
                seed_trigger = false;
            }
        }

        // Overlap grains.
        out.iter_mut().for_each(|f| *f = [0.0; 2]);
        let e = &mut self.envelope_buffer;
        let mono = self.num_channels == 1;
        for g in self.grains[..self.max_num_grains.max(0) as usize].iter_mut() {
            match (g.recommended_quality(), mono) {
                (GRAIN_QUALITY_HIGH, true) => {
                    g.overlap_add::<1, GRAIN_QUALITY_HIGH, MU>(mem, buffer, out, e)
                }
                (GRAIN_QUALITY_HIGH, false) => {
                    g.overlap_add::<2, GRAIN_QUALITY_HIGH, MU>(mem, buffer, out, e)
                }
                (GRAIN_QUALITY_MEDIUM, true) => {
                    g.overlap_add::<1, GRAIN_QUALITY_MEDIUM, MU>(mem, buffer, out, e)
                }
                (GRAIN_QUALITY_MEDIUM, false) => {
                    g.overlap_add::<2, GRAIN_QUALITY_MEDIUM, MU>(mem, buffer, out, e)
                }
                (_, true) => g.overlap_add::<1, 0, MU>(mem, buffer, out, e),
                (_, false) => g.overlap_add::<2, 0, MU>(mem, buffer, out, e),
            }
        }

        // Compute normalization factor.
        let active_grains = self.max_num_grains - num_available_grains;
        slope(&mut self.num_grains, active_grains as f32, 0.9, 0.2);

        let mut gain_normalization = if self.num_grains > 2.0 {
            fast_rsqrt_carmack(self.num_grains - 1.0)
        } else {
            1.0
        };
        let mut window_gain = 1.0 + 2.0 * parameters.granular.window_shape;
        window_gain = constrain(window_gain, 1.0, 2.0);
        gain_normalization *= crossfade(1.0, window_gain, parameters.granular.overlap);

        // Apply gain normalization.
        for f in out.iter_mut() {
            one_pole(&mut self.gain_normalization, gain_normalization, 0.01);
            f[0] *= self.gain_normalization;
            f[1] *= self.gain_normalization;
        }
    }

    fn fill_available_grains_list(&mut self) -> i32 {
        let mut n = 0;
        for i in 0..self.max_num_grains.max(0) as usize {
            if !self.grains[i].active() {
                self.available_grains[n] = i as i32;
                n += 1;
            }
        }
        n as i32
    }

    #[allow(clippy::too_many_arguments)]
    fn schedule_grain(
        &mut self,
        index: usize,
        parameters: &Parameters,
        pre_delay: i32,
        buffer_size: i32,
        buffer_head: i32,
        quality: u8,
        rng: &mut Random,
    ) {
        let position = parameters.position;
        let pitch = parameters.pitch;
        let window_shape = parameters.granular.window_shape;
        let mut grain_size = interpolate(&LUT_GRAIN_SIZE, parameters.size, 256.0);
        let pitch_ratio = semitones_to_ratio(pitch);
        let inv_pitch_ratio = semitones_to_ratio(-pitch);
        let pan = 0.5 + parameters.stereo_spread * (rng.get_float() - 0.5);
        let (gain_l, gain_r);
        if self.num_channels == 1 {
            gain_l = interpolate(&LUT_SIN, pan, 256.0);
            gain_r = interpolate(&LUT_SIN[256..], pan, 256.0);
        } else if pan < 0.5 {
            gain_l = 1.0;
            gain_r = 2.0 * pan;
        } else {
            gain_r = 1.0;
            gain_l = 2.0 * (1.0 - pan);
        }

        if pitch_ratio > 1.0 {
            // The grain's play-head moves faster than the buffer record-head.
            grain_size = grain_size.min(buffer_size as f32 * 0.25 * inv_pitch_ratio);
        }

        let eaten_by_play_head = grain_size * pitch_ratio;
        let eaten_by_recording_head = grain_size;

        let mut available = 0.0f32;
        available += buffer_size as f32;
        available -= eaten_by_play_head;
        available -= eaten_by_recording_head;

        let size = (grain_size as i32) & !1;
        let start = buffer_head.wrapping_sub((position * available + eaten_by_play_head) as i32);
        self.grains[index].start(
            pre_delay,
            buffer_size,
            start,
            size,
            (pitch_ratio * 65536.0) as u32 as i32,
            window_shape,
            gain_l,
            gain_r,
            quality,
        );
        one_pole(&mut self.grain_size_hint, grain_size, 0.1);
    }
}
