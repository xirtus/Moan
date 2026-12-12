// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/window.h` (Copyright 2014 Emilie Gillet, MIT licence; see NOTICE.md).
use super::audio_buffer::AudioBuffer;
use super::mem::Mem;
use super::parameters::FloatFrame;

#[derive(Clone, Copy, Default)]
pub struct Window {
    first_sample: i32,
    phase: i32,
    phase_increment: i32,
    envelope_phase_increment: f32,
    done: bool,
    half: bool,
    regenerated: bool,
}

impl Window {
    pub fn init(&mut self) {
        self.done = true;
        self.regenerated = false;
        self.half = false;
    }

    pub fn start(&mut self, buffer_size: i32, start: i32, width: i32, phase_increment: i32) {
        self.first_sample = start.wrapping_add(buffer_size).wrapping_rem(buffer_size);
        self.phase_increment = phase_increment;
        self.phase = 0;
        self.done = false;
        self.regenerated = false;
        self.envelope_phase_increment = 2.0 / width as f32;
    }

    #[inline]
    pub fn overlap_add<const MU: bool>(
        &mut self,
        mem: &Mem,
        buffer: &[AudioBuffer<MU>; 2],
        samples: &mut FloatFrame,
        channels: i32,
    ) {
        if self.done {
            return;
        }
        let phase_integral = self.phase >> 16;
        let phase_fractional = (self.phase & 0xffff) as u16;
        let sample_index = self.first_sample.wrapping_add(phase_integral);

        let envelope_phase = phase_integral as f32 * self.envelope_phase_increment;
        self.done = envelope_phase >= 2.0;
        self.half = envelope_phase >= 1.0;
        let gain = if envelope_phase >= 1.0 {
            2.0 - envelope_phase
        } else {
            envelope_phase
        };

        let l = buffer[0].read_hermite(mem, sample_index, phase_fractional) * gain;
        if channels == 1 {
            samples[0] += l;
            samples[1] += l;
        } else if channels == 2 {
            let r = buffer[1].read_hermite(mem, sample_index, phase_fractional) * gain;
            samples[0] += l;
            samples[1] += r;
        }
        self.phase = self.phase.wrapping_add(self.phase_increment);
    }

    #[inline]
    pub fn done(&self) -> bool {
        self.done
    }
    #[inline]
    pub fn needs_regeneration(&self) -> bool {
        self.half && !self.regenerated
    }
    #[inline]
    pub fn mark_as_regenerated(&mut self) {
        self.regenerated = true;
    }
}
