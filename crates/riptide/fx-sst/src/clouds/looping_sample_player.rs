// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/looping_sample_player.h` (Copyright 2014 Emilie Gillet, MIT licence;
//! see NOTICE.md). Fields upstream leaves uninitialised start at 0 (Surge zeroes the processor).
use super::audio_buffer::AudioBuffer;
use super::mem::Mem;
use super::parameters::{FloatFrame, Parameters};
use super::stmlib::{constrain, semitones_to_ratio};

const CROSSFADE_DURATION: f32 = 64.0;

#[derive(Default)]
pub struct LoopingSamplePlayer {
    phase: f32,
    current_delay: f32,
    loop_point: f32,
    loop_duration: f32,
    tail_start: f32,
    tail_duration: f32,
    loop_reset: f32,
    synchronized: bool,
    num_channels: i32,
    tap_delay: i32,
    tap_delay_counter: i32,
}

#[inline(always)]
fn hermite<const MU: bool>(mem: &Mem, b: &AudioBuffer<MU>, pos: i32) -> f32 {
    b.read_hermite(mem, pos >> 12, (pos << 4) as u16)
}

impl LoopingSamplePlayer {
    pub fn init(&mut self, num_channels: i32) {
        self.num_channels = num_channels;
        self.phase = 0.0;
        self.current_delay = 0.0;
        self.loop_point = 0.0;
        self.loop_duration = 0.0;
        self.tap_delay = 0;
        self.tap_delay_counter = 0;
        self.synchronized = false;
        self.tail_duration = 1.0;
    }

    #[inline]
    pub fn synchronized(&self) -> bool {
        self.synchronized
    }

    pub fn play<const MU: bool>(
        &mut self,
        mem: &Mem,
        buffer: &[AudioBuffer<MU>; 2],
        parameters: &Parameters,
        out: &mut [FloatFrame],
    ) {
        let b0 = &buffer[0];
        let b1 = &buffer[1];
        let max_delay = (b0.size() as f32 - CROSSFADE_DURATION) as i32;
        self.tap_delay_counter += out.len() as i32;
        if self.tap_delay_counter > max_delay {
            self.tap_delay = 0;
            self.tap_delay_counter = 0;
            self.synchronized = false;
        }
        if parameters.trigger {
            self.tap_delay = self.tap_delay_counter;
            self.tap_delay_counter = 0;
            self.synchronized = self.tap_delay > 128;
            self.loop_reset = self.phase;
            self.phase = 0.0;
        }

        if !parameters.freeze {
            let n = out.len();
            for (k, o) in out.iter_mut().enumerate() {
                // `size` after the post-decrement in `while (size--)`
                let size = (n - k - 1) as i32;
                let mut target_delay = parameters.position * max_delay as f32;
                if self.synchronized {
                    target_delay = self.tap_delay as f32;
                }
                let error = target_delay - self.current_delay;
                let delay = self.current_delay + 0.00005 * error;
                self.current_delay = delay;
                let mut delay_int = (b0
                    .head()
                    .wrapping_sub(4)
                    .wrapping_sub(size)
                    .wrapping_add(b0.size()))
                .wrapping_shl(12);
                delay_int = delay_int.wrapping_sub((delay * 4096.0) as i32);
                let l = hermite(mem, b0, delay_int);
                if self.num_channels == 1 {
                    *o = [l, l];
                } else {
                    let r = hermite(mem, b1, delay_int);
                    *o = [l, r];
                }
            }
            self.phase = 0.0;
        } else {
            let mut loop_point = parameters.position * max_delay as f32 * 15.0 / 16.0;
            loop_point += CROSSFADE_DURATION;
            let d = parameters.size;
            let mut loop_duration = (0.01 + 0.99 * d * d * d) * max_delay as f32;
            if self.synchronized {
                loop_duration = self.tap_delay as f32;
            }
            if loop_point + loop_duration >= max_delay as f32 {
                loop_point = max_delay as f32 - loop_duration;
            }
            let phase_increment = if self.synchronized {
                1.0
            } else {
                semitones_to_ratio(parameters.pitch)
            };

            for o in out.iter_mut() {
                if self.phase >= self.loop_duration || self.phase == 0.0 {
                    if self.phase >= self.loop_duration {
                        self.loop_reset = self.loop_duration;
                    }
                    if self.loop_reset >= self.loop_duration {
                        self.loop_reset = self.loop_duration;
                    }
                    self.tail_start = self.loop_duration - self.loop_reset + self.loop_point;
                    self.phase = 0.0;
                    self.tail_duration =
                        CROSSFADE_DURATION.min(CROSSFADE_DURATION * phase_increment);
                    self.loop_point = loop_point;
                    self.loop_duration = loop_duration;
                }
                self.phase += phase_increment;

                let mut gain = 1.0f32;
                if self.tail_duration != 0.0 {
                    gain = self.phase / self.tail_duration;
                    gain = constrain(gain, 0.0, 1.0);
                }
                let delay_int =
                    (b0.head().wrapping_sub(4).wrapping_add(b0.size())).wrapping_shl(12);
                let position = delay_int.wrapping_sub(
                    ((self.loop_duration - self.phase + self.loop_point) * 4096.0) as i32,
                );
                let l = hermite(mem, b0, position);
                if self.num_channels == 1 {
                    *o = [l * gain, l * gain];
                } else {
                    let r = hermite(mem, b1, position);
                    *o = [l * gain, r * gain];
                }

                if gain != 1.0 {
                    gain = 1.0 - gain;
                    let position =
                        delay_int.wrapping_sub(((-self.phase + self.tail_start) * 4096.0) as i32);
                    let l = hermite(mem, b0, position);
                    if self.num_channels == 1 {
                        o[0] += l * gain;
                        o[1] += l * gain;
                    } else {
                        let r = hermite(mem, b1, position);
                        o[0] += l * gain;
                        o[1] += r * gain;
                    }
                }
            }
        }
    }
}
