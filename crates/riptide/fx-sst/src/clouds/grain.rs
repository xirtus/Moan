// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/grain.h` (Copyright 2014 Emilie Gillet, MIT licence; see NOTICE.md).
use super::audio_buffer::AudioBuffer;
use super::mem::Mem;
use super::parameters::FloatFrame;
use super::resources::LUT_WINDOW;
use super::stmlib::interpolate;

pub const GRAIN_QUALITY_LOW: u8 = 0;
pub const GRAIN_QUALITY_MEDIUM: u8 = 1;
pub const GRAIN_QUALITY_HIGH: u8 = 2;

#[derive(Clone, Copy, Default)]
pub struct Grain {
    first_sample: i32,
    width: i32,
    phase: i32,
    phase_increment: i32,
    pre_delay: i32,
    envelope_smoothness: f32,
    envelope_slope: f32,
    envelope_phase: f32,
    envelope_phase_increment: f32,
    gain_l: f32,
    gain_r: f32,
    active: bool,
    recommended_quality: u8,
}

impl Grain {
    pub fn init(&mut self) {
        self.active = false;
        self.envelope_phase = 2.0;
        self.recommended_quality = GRAIN_QUALITY_LOW;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        pre_delay: i32,
        buffer_size: i32,
        start: i32,
        width: i32,
        phase_increment: i32,
        window_shape: f32,
        gain_l: f32,
        gain_r: f32,
        recommended_quality: u8,
    ) {
        self.pre_delay = pre_delay;
        self.width = width;
        self.first_sample = start.wrapping_add(buffer_size).wrapping_rem(buffer_size);
        self.phase_increment = phase_increment;
        self.phase = 0;
        self.envelope_phase = 0.0;
        self.envelope_phase_increment = 2.0 / width as f32;
        if window_shape >= 0.5 {
            self.envelope_smoothness = (window_shape - 0.5) * 2.0;
            self.envelope_slope = 0.0;
        } else {
            self.envelope_smoothness = 0.0;
            self.envelope_slope = 0.5 / (window_shape + 0.01);
        }
        self.active = true;
        self.gain_l = gain_l;
        self.gain_r = gain_r;
        self.recommended_quality = recommended_quality;
    }

    #[inline]
    fn render_envelope<const LUT: bool, const Q: u8>(
        &mut self,
        destination: &mut [f32],
        size: usize,
    ) {
        let increment = self.envelope_phase_increment;
        let smoothness = self.envelope_smoothness;
        let slope = self.envelope_slope;
        let mut phase = self.envelope_phase;
        let mut d = 0;
        for _ in 0..size {
            let mut gain = phase;
            gain = if gain >= 1.0 { 2.0 - gain } else { gain };
            if LUT {
                if Q == GRAIN_QUALITY_HIGH {
                    // dont read off the end of table for phase 1
                    let window = if gain >= 1.0 {
                        LUT_WINDOW[LUT_WINDOW.len() - 1]
                    } else {
                        interpolate(&LUT_WINDOW, gain, 4096.0)
                    };
                    gain += smoothness * (window - gain);
                }
            } else if Q >= GRAIN_QUALITY_MEDIUM {
                gain *= slope;
                if gain >= 1.0 {
                    gain = 1.0;
                }
            }
            phase += increment;
            if phase >= 2.0 {
                destination[d] = -1.0;
                break;
            }
            destination[d] = gain;
            d += 1;
        }
        self.envelope_phase = phase;
    }

    /// `OverlapAdd<num_channels, quality>`.
    #[inline]
    pub fn overlap_add<const NC: usize, const Q: u8, const MU: bool>(
        &mut self,
        mem: &Mem,
        buffer: &[AudioBuffer<MU>; 2],
        destination: &mut [FloatFrame],
        envelope: &mut [f32],
    ) {
        if !self.active {
            return;
        }
        let mut size = destination.len();
        let mut d = 0;
        // Rendering is done on 32-sample long blocks. The pre-delay allows grains
        // to start at arbitrary samples within a block, rather than at block
        // boundaries.
        while self.pre_delay != 0 && size != 0 {
            d += 1;
            size -= 1;
            self.pre_delay -= 1;
        }
        if self.envelope_smoothness == 0.0 {
            self.render_envelope::<false, Q>(envelope, size);
        } else {
            self.render_envelope::<true, Q>(envelope, size);
        }
        let phase_increment = self.phase_increment;
        let first_sample = self.first_sample;
        let gain_l = self.gain_l;
        let gain_r = self.gain_r;
        let mut phase = self.phase;
        for e in 0..size {
            let sample_index = first_sample.wrapping_add(phase >> 16);
            let gain = envelope[e];
            if gain == -1.0 {
                self.active = false;
                break;
            }
            let frac = (phase & 65535) as u16;
            let l = buffer[0].read::<Q>(mem, sample_index, frac) * gain;
            let out = &mut destination[d];
            if NC == 1 {
                out[0] += l * gain_l;
                out[1] += l * gain_r;
            } else {
                let r = buffer[1].read::<Q>(mem, sample_index, frac) * gain;
                out[0] += l * gain_l + r * (1.0 - gain_r);
                out[1] += r * gain_r + l * (1.0 - gain_l);
            }
            d += 1;
            phase = phase.wrapping_add(phase_increment);
        }
        self.phase = phase;
    }

    #[inline]
    pub fn active(&self) -> bool {
        self.active
    }
    #[inline]
    pub fn recommended_quality(&self) -> u8 {
        self.recommended_quality
    }
}
