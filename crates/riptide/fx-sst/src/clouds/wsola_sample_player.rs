// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/wsola_sample_player.h` (Copyright 2014 Emilie Gillet, MIT licence; see
//! NOTICE.md). The correlator is owned by the processor and passed in.
use super::audio_buffer::AudioBuffer;
use super::correlator::Correlator;
use super::mem::{Mem, Ptr};
use super::parameters::{FloatFrame, Parameters};
use super::stmlib::{constrain, semitones_to_ratio};
use super::window::Window;

pub const MAX_WSOLA_SIZE: i32 = 4096;

#[derive(Default)]
pub struct WsolaSamplePlayer {
    windows: [Window; 2],
    window_size: i32,
    num_channels: i32,
    pitch: f32,
    smoothed_pitch: f32,
    position: f32,
    size_factor: f32,
    next_pitch_ratio: f32,
    correlator_loaded: bool,
    search_source: i32,
    search_target: i32,
    env_phase: f32,
    env_phase_increment: f32,
    elapsed: i32,
}

impl WsolaSamplePlayer {
    pub fn init(&mut self, num_channels: i32) {
        self.num_channels = num_channels;
        self.pitch = 0.0;
        self.position = 0.0;
        self.smoothed_pitch = 0.0;
        self.windows[0].init();
        self.windows[1].init();
        self.next_pitch_ratio = 1.0;
        self.correlator_loaded = true;
        self.search_source = 0;
        self.search_target = 0;
        self.window_size = MAX_WSOLA_SIZE / 2;
        self.env_phase = 0.0;
        self.env_phase_increment = 0.5;
        self.elapsed = 0;
    }

    pub fn play<const MU: bool>(
        &mut self,
        mem: &Mem,
        buffer: &[AudioBuffer<MU>; 2],
        correlator: &Correlator,
        parameters: &Parameters,
        out: &mut [FloatFrame],
    ) {
        self.elapsed += 1;
        if parameters.trigger {
            self.env_phase = 0.0;
            self.env_phase_increment = 1.0 / self.elapsed as f32;
            self.env_phase_increment = constrain(self.env_phase_increment, 0.0001, 0.1);
            self.elapsed = 0;
        }
        self.env_phase += self.env_phase_increment;
        if self.env_phase >= 1.0 {
            self.env_phase = 1.0;
        }
        self.position = parameters.position;
        self.position += (1.0 - self.env_phase) * (1.0 - self.position);

        self.pitch = parameters.pitch;
        self.size_factor = parameters.size;

        if self.windows[0].done() && self.windows[1].done() {
            self.windows[1].mark_as_regenerated();
            self.schedule_aligned_window(buffer, correlator, 0);
        }

        let nc = self.num_channels;
        for o in out.iter_mut() {
            // Sum the two windows.
            *o = [0.0; 2];
            for i in 0..2 {
                self.windows[i].overlap_add(mem, buffer, o, nc);
            }
            // Regenerate expired windows.
            for i in 0..2 {
                if self.windows[i].needs_regeneration() {
                    self.windows[i].mark_as_regenerated();
                    self.schedule_aligned_window(buffer, correlator, 1 - i);
                    self.windows[1 - i].overlap_add(mem, buffer, o, nc);
                }
            }
        }
    }

    fn read_sign_bits<const NC: usize, const MU: bool>(
        mem: &mut Mem,
        buffer: &[AudioBuffer<MU>; 2],
        phase_increment: i32,
        source: i32,
        size: i32,
        destination: Ptr,
    ) -> i32 {
        let mut phase: i32 = 0;
        let mut bits: u32 = 0;
        let mut bit_counter: u32 = 0;
        let mut num_samples = 0;
        let source = if source < 0 {
            source + buffer[0].size()
        } else {
            source
        };
        while (phase >> 16) < size {
            let integral = source.wrapping_add(phase >> 16);
            let fractional = (phase & 0xffff) as u16;
            let mut s = buffer[0].read_linear(mem, integral, fractional);
            if NC == 2 {
                s += buffer[1].read_linear(mem, integral, fractional);
            }
            bits |= if s > 0.0 { 1 } else { 0 };
            if (bit_counter & 0x1f) == 0x1f {
                mem.set_u32(destination, (bit_counter >> 5) as isize, bits);
                num_samples += 32;
            }
            bit_counter += 1;
            bits <<= 1;
            phase = phase.wrapping_add(phase_increment);
        }
        while bit_counter & 0x1f != 0 {
            if (bit_counter & 0x1f) == 0x1f {
                mem.set_u32(destination, (bit_counter >> 5) as isize, bits);
                num_samples += 32;
            }
            bit_counter += 1;
            bits <<= 1;
        }
        num_samples
    }

    pub fn load_correlator<const MU: bool>(
        &mut self,
        mem: &mut Mem,
        buffer: &[AudioBuffer<MU>; 2],
        correlator: &mut Correlator,
    ) {
        if self.correlator_loaded {
            return;
        }
        let mut stride = self.window_size as f32 / 2048.0;
        stride = constrain(stride, 1.0, 2.0);
        stride *= 65536.0;
        let increment = (stride
            * if self.next_pitch_ratio < 1.25 {
                1.25
            } else {
                self.next_pitch_ratio
            }) as i32;
        let (src, dst) = (correlator.source(), correlator.destination());
        let ws = self.window_size;
        let num_samples = if self.num_channels == 1 {
            let n =
                Self::read_sign_bits::<1, MU>(mem, buffer, increment, self.search_source, ws, src);
            Self::read_sign_bits::<1, MU>(
                mem,
                buffer,
                increment,
                self.search_target - ws,
                ws * 2,
                dst,
            );
            n
        } else {
            let n =
                Self::read_sign_bits::<2, MU>(mem, buffer, increment, self.search_source, ws, src);
            Self::read_sign_bits::<2, MU>(
                mem,
                buffer,
                increment,
                self.search_target - ws,
                ws * 2,
                dst,
            );
            n
        };
        correlator.start_search(num_samples, self.search_target - ws + (ws >> 1), increment);
        self.correlator_loaded = true;
    }

    fn schedule_aligned_window<const MU: bool>(
        &mut self,
        buffer: &[AudioBuffer<MU>; 2],
        correlator: &Correlator,
        w: usize,
    ) {
        let next_window_position = correlator.best_match();
        self.correlator_loaded = false;
        self.windows[w].start(
            buffer[0].size(),
            next_window_position.wrapping_sub(self.window_size >> 1),
            self.window_size,
            (self.next_pitch_ratio * 65536.0) as u32 as i32,
        );

        let mut pitch_error = self.pitch - self.smoothed_pitch;
        let pitch_error_sign = if pitch_error < 0.0 { -1.0f32 } else { 1.0 };
        pitch_error *= pitch_error_sign;
        if pitch_error >= 12.0 {
            pitch_error = 12.0;
        }
        self.smoothed_pitch += pitch_error * pitch_error_sign;
        let pitch_ratio = semitones_to_ratio(self.smoothed_pitch);
        let inv_pitch_ratio = semitones_to_ratio(-self.smoothed_pitch);
        self.next_pitch_ratio = pitch_ratio;

        let size_factor = semitones_to_ratio((self.size_factor - 1.0) * 60.0);
        let mut new_window_size = (size_factor * MAX_WSOLA_SIZE as f32) as i32;
        if (new_window_size - self.window_size).abs() > 64 {
            let error = (new_window_size - self.window_size) >> 5;
            new_window_size = self.window_size + error;
            self.window_size = new_window_size - (new_window_size % 4);
        }

        // The center offset of the window we want to mix in.
        let mut limit = buffer[0].size();
        limit -= (2.0 * self.window_size as f32 * inv_pitch_ratio) as i32;
        limit -= 2 * self.window_size;
        if limit < 0 {
            limit = 0;
        }

        let position = self.position;
        let mut target_position = buffer[0].head();
        target_position -= (limit as f32 * position) as i32;
        target_position -= self.window_size;

        self.search_source = next_window_position;
        self.search_target = target_position;
    }
}
