// SPDX-License-Identifier: MIT
//! Braids `AnalogOscillator` (MIT, Copyright 2012 Emilie Gillet).

use super::resources::*;
use super::*;

pub const OSC_SHAPE_SAW: u8 = 0;
pub const OSC_SHAPE_VARIABLE_SAW: u8 = 1;
pub const OSC_SHAPE_CSAW: u8 = 2;
pub const OSC_SHAPE_SQUARE: u8 = 3;
pub const OSC_SHAPE_TRIANGLE: u8 = 4;
pub const OSC_SHAPE_SINE: u8 = 5;
pub const OSC_SHAPE_TRIANGLE_FOLD: u8 = 6;
pub const OSC_SHAPE_SINE_FOLD: u8 = 7;
pub const OSC_SHAPE_BUZZ: u8 = 8;

const NUM_ZONES: usize = 15;
const HIGHEST_NOTE: i32 = 128 * 128;
const PITCH_TABLE_START: i32 = 128 * 128;
const OCTAVE: i32 = 12 * 128;

static COMB: [&[i16; 257]; 15] = [
    &WAV_BANDLIMITED_COMB_0, &WAV_BANDLIMITED_COMB_1, &WAV_BANDLIMITED_COMB_2, &WAV_BANDLIMITED_COMB_3,
    &WAV_BANDLIMITED_COMB_4, &WAV_BANDLIMITED_COMB_5, &WAV_BANDLIMITED_COMB_6, &WAV_BANDLIMITED_COMB_7,
    &WAV_BANDLIMITED_COMB_8, &WAV_BANDLIMITED_COMB_9, &WAV_BANDLIMITED_COMB_10, &WAV_BANDLIMITED_COMB_11,
    &WAV_BANDLIMITED_COMB_12, &WAV_BANDLIMITED_COMB_13, &WAV_BANDLIMITED_COMB_14,
];

#[inline(always)]
fn this_blep(t: u32) -> i32 {
    let t = t.min(65535);
    (t * t >> 18) as i32
}

#[inline(always)]
fn next_blep(t: u32) -> i32 {
    let t = 65535 - t.min(65535);
    -((t * t >> 18) as i32)
}

/// Integer division that tolerates a zero divisor (upstream would trap; never hit in range).
#[inline(always)]
pub(crate) fn udiv(a: u32, b: u32) -> u32 {
    if b == 0 { 0 } else { a / b }
}

#[derive(Default)]
pub struct AnalogOscillator {
    phase: u32,
    phase_increment: u32,
    previous_phase_increment: u32,
    high: bool,
    parameter: i16,
    previous_parameter: i16,
    aux_parameter: i16,
    discontinuity_depth: i16,
    pitch: i16,
    next_sample: i32,
    shape: u8,
    previous_shape: u8,
}

pub fn compute_phase_increment(midi_pitch: i16) -> u32 {
    let mut midi_pitch = midi_pitch as i32;
    if midi_pitch >= HIGHEST_NOTE {
        midi_pitch = HIGHEST_NOTE - 1;
    }
    let mut ref_pitch = midi_pitch - PITCH_TABLE_START;
    let mut num_shifts = 0u32;
    while ref_pitch < 0 {
        ref_pitch += OCTAVE;
        num_shifts += 1;
    }
    let a = LUT_OSCILLATOR_INCREMENTS[(ref_pitch >> 4) as usize];
    let b = LUT_OSCILLATOR_INCREMENTS[(ref_pitch >> 4) as usize + 1];
    let pi = a.wrapping_add(((b.wrapping_sub(a) as i32).wrapping_mul(ref_pitch & 0xf) >> 4) as u32);
    pi.wrapping_shr(num_shifts)
}

impl AnalogOscillator {
    pub fn init(&mut self) {
        self.phase = 0;
        self.phase_increment = 1;
        self.high = false;
        self.parameter = 0;
        self.previous_parameter = 0;
        self.aux_parameter = 0;
        self.discontinuity_depth = -16383;
        self.pitch = 60 << 7;
        self.next_sample = 0;
    }
    pub fn set_shape(&mut self, shape: u8) {
        self.shape = shape;
    }
    pub fn set_pitch(&mut self, pitch: i16) {
        self.pitch = pitch;
    }
    pub fn set_parameter(&mut self, p: i16) {
        self.parameter = p;
    }
    pub fn set_aux_parameter(&mut self, p: i16) {
        self.aux_parameter = p;
    }

    pub fn render(&mut self, sync_in: &[u8], buffer: &mut [i16], sync_out: Option<&mut [u8]>) {
        if self.shape != self.previous_shape {
            self.init();
            self.previous_shape = self.shape;
        }
        self.phase_increment = compute_phase_increment(self.pitch);
        if self.pitch as i32 > HIGHEST_NOTE {
            self.pitch = HIGHEST_NOTE as i16;
        } else if self.pitch < 0 {
            self.pitch = 0;
        }
        match self.shape {
            OSC_SHAPE_SAW => self.render_saw(sync_in, buffer, sync_out),
            OSC_SHAPE_VARIABLE_SAW => self.render_variable_saw(sync_in, buffer, sync_out),
            OSC_SHAPE_CSAW => self.render_csaw(sync_in, buffer, sync_out),
            OSC_SHAPE_SQUARE => self.render_square(sync_in, buffer, sync_out),
            OSC_SHAPE_TRIANGLE => self.render_triangle(sync_in, buffer),
            OSC_SHAPE_SINE => self.render_sine(sync_in, buffer),
            OSC_SHAPE_TRIANGLE_FOLD => self.render_triangle_fold(sync_in, buffer),
            OSC_SHAPE_SINE_FOLD => self.render_sine_fold(sync_in, buffer),
            _ => self.render_buzz(sync_in, buffer),
        }
    }

    #[inline(always)]
    fn write_sync(&self, sync_out: &mut Option<&mut [u8]>, i: usize, phase_increment: u32) {
        if let Some(s) = sync_out {
            s[i] = if self.phase < phase_increment { (udiv(self.phase, phase_increment >> 7) + 1) as u8 } else { 0 };
        }
    }

    fn render_csaw(&mut self, sync_in: &[u8], buffer: &mut [i16], mut sync_out: Option<&mut [u8]>) {
        let size = buffer.len();
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut next_sample = self.next_sample;
        for n in 0..size {
            let mut sync_reset = false;
            let mut self_reset = false;
            let mut transition_during_reset = false;
            let mut reset_time = 0u32;
            let phase_increment = pii.next();
            let mut pw = (self.parameter as i32 as u32).wrapping_mul(49152);
            if pw < phase_increment.wrapping_mul(8) {
                pw = phase_increment.wrapping_mul(8);
            }
            let mut this_sample = next_sample;
            next_sample = 0;
            if sync_in[n] != 0 {
                reset_time = ((sync_in[n] as u32).wrapping_sub(1)) << 9;
                let phase_at_reset = self.phase.wrapping_add((65535u32.wrapping_sub(reset_time)).wrapping_mul(phase_increment >> 16));
                sync_reset = true;
                transition_during_reset = false;
                if phase_at_reset < self.phase || (!self.high && phase_at_reset >= pw) {
                    transition_during_reset = true;
                }
                if self.phase >= pw {
                    self.discontinuity_depth = (-2048 + (self.aux_parameter as i32 >> 2)) as i16;
                    let before = (phase_at_reset >> 18) as i32;
                    let after = self.discontinuity_depth as i32;
                    let discontinuity = after - before;
                    this_sample = this_sample.wrapping_add(discontinuity.wrapping_mul(this_blep(reset_time)) >> 15);
                    next_sample = next_sample.wrapping_add(discontinuity.wrapping_mul(next_blep(reset_time)) >> 15);
                }
            }
            self.phase = self.phase.wrapping_add(phase_increment);
            if self.phase < phase_increment {
                self_reset = true;
            }
            self.write_sync(&mut sync_out, n, phase_increment);
            while transition_during_reset || !sync_reset {
                if !self.high {
                    if self.phase < pw {
                        break;
                    }
                    let t = udiv(self.phase.wrapping_sub(pw), phase_increment >> 16);
                    let before = self.discontinuity_depth;
                    let after = (self.phase >> 18) as i16;
                    let discontinuity = after.wrapping_sub(before) as i32;
                    this_sample = this_sample.wrapping_add(discontinuity * this_blep(t) >> 15);
                    next_sample = next_sample.wrapping_add(discontinuity * next_blep(t) >> 15);
                    self.high = true;
                }
                if self.high {
                    if !self_reset {
                        break;
                    }
                    self_reset = false;
                    self.discontinuity_depth = (-2048 + (self.aux_parameter as i32 >> 2)) as i16;
                    let t = udiv(self.phase, phase_increment >> 16);
                    let before: i16 = 16383;
                    let after = self.discontinuity_depth;
                    let discontinuity = after.wrapping_sub(before) as i32;
                    this_sample = this_sample.wrapping_add(discontinuity * this_blep(t) >> 15);
                    next_sample = next_sample.wrapping_add(discontinuity * next_blep(t) >> 15);
                    self.high = false;
                }
            }
            if sync_reset {
                self.phase = reset_time.wrapping_mul(phase_increment >> 16);
                self.high = false;
            }
            next_sample = next_sample.wrapping_add(if self.phase < pw {
                self.discontinuity_depth as i32
            } else {
                (self.phase >> 18) as i32
            });
            buffer[n] = (this_sample.wrapping_sub(8192)).wrapping_shl(1) as i16;
        }
        self.next_sample = next_sample;
        self.previous_phase_increment = pii.value;
    }

    fn render_square(&mut self, sync_in: &[u8], buffer: &mut [i16], mut sync_out: Option<&mut [u8]>) {
        let size = buffer.len();
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        if self.parameter > 32000 {
            self.parameter = 32000;
        }
        let mut next_sample = self.next_sample;
        for n in 0..size {
            let mut sync_reset = false;
            let mut self_reset = false;
            let mut transition_during_reset = false;
            let mut reset_time = 0u32;
            let phase_increment = pii.next();
            let pw = ((32768 - self.parameter as i32) as u32) << 16;
            let mut this_sample = next_sample;
            next_sample = 0;
            if sync_in[n] != 0 {
                reset_time = ((sync_in[n] as u32).wrapping_sub(1)) << 9;
                let phase_at_reset = self.phase.wrapping_add((65535u32.wrapping_sub(reset_time)).wrapping_mul(phase_increment >> 16));
                sync_reset = true;
                if phase_at_reset < self.phase || (!self.high && phase_at_reset >= pw) {
                    transition_during_reset = true;
                }
                if phase_at_reset >= pw {
                    this_sample -= this_blep(reset_time);
                    next_sample -= next_blep(reset_time);
                }
            }
            self.phase = self.phase.wrapping_add(phase_increment);
            if self.phase < phase_increment {
                self_reset = true;
            }
            self.write_sync(&mut sync_out, n, phase_increment);
            while transition_during_reset || !sync_reset {
                if !self.high {
                    if self.phase < pw {
                        break;
                    }
                    let t = udiv(self.phase.wrapping_sub(pw), phase_increment >> 16);
                    this_sample += this_blep(t);
                    next_sample += next_blep(t);
                    self.high = true;
                }
                if self.high {
                    if !self_reset {
                        break;
                    }
                    self_reset = false;
                    let t = udiv(self.phase, phase_increment >> 16);
                    this_sample -= this_blep(t);
                    next_sample -= next_blep(t);
                    self.high = false;
                }
            }
            if sync_reset {
                self.phase = reset_time.wrapping_mul(phase_increment >> 16);
                self.high = false;
            }
            next_sample += if self.phase < pw { 0 } else { 32767 };
            buffer[n] = (this_sample.wrapping_sub(16384)).wrapping_shl(1) as i16;
        }
        self.next_sample = next_sample;
        self.previous_phase_increment = pii.value;
    }

    fn render_saw(&mut self, sync_in: &[u8], buffer: &mut [i16], mut sync_out: Option<&mut [u8]>) {
        let size = buffer.len();
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut next_sample = self.next_sample;
        for n in 0..size {
            let mut sync_reset = false;
            let mut self_reset = false;
            let mut transition_during_reset = false;
            let mut reset_time = 0u32;
            let phase_increment = pii.next();
            let mut this_sample = next_sample;
            next_sample = 0;
            if sync_in[n] != 0 {
                reset_time = ((sync_in[n] as u32).wrapping_sub(1)) << 9;
                let phase_at_reset = self.phase.wrapping_add((65535u32.wrapping_sub(reset_time)).wrapping_mul(phase_increment >> 16));
                sync_reset = true;
                if phase_at_reset < self.phase {
                    transition_during_reset = true;
                }
                let discontinuity = (phase_at_reset >> 17) as i32;
                this_sample = this_sample.wrapping_sub(discontinuity.wrapping_mul(this_blep(reset_time)) >> 15);
                next_sample = next_sample.wrapping_sub(discontinuity.wrapping_mul(next_blep(reset_time)) >> 15);
            }
            self.phase = self.phase.wrapping_add(phase_increment);
            if self.phase < phase_increment {
                self_reset = true;
            }
            self.write_sync(&mut sync_out, n, phase_increment);
            if (transition_during_reset || !sync_reset) && self_reset {
                let t = udiv(self.phase, phase_increment >> 16);
                this_sample -= this_blep(t);
                next_sample -= next_blep(t);
            }
            if sync_reset {
                self.phase = reset_time.wrapping_mul(phase_increment >> 16);
                self.high = false;
            }
            next_sample = next_sample.wrapping_add((self.phase >> 17) as i32);
            buffer[n] = (this_sample.wrapping_sub(16384)).wrapping_shl(1) as i16;
        }
        self.next_sample = next_sample;
        self.previous_phase_increment = pii.value;
    }

    fn render_variable_saw(&mut self, sync_in: &[u8], buffer: &mut [i16], mut sync_out: Option<&mut [u8]>) {
        let size = buffer.len();
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut next_sample = self.next_sample;
        if self.parameter < 1024 {
            self.parameter = 1024;
        }
        for n in 0..size {
            let mut sync_reset = false;
            let mut self_reset = false;
            let mut transition_during_reset = false;
            let mut reset_time = 0u32;
            let phase_increment = pii.next();
            let pw = (self.parameter as i32 as u32) << 16;
            let mut this_sample = next_sample;
            next_sample = 0;
            if sync_in[n] != 0 {
                reset_time = ((sync_in[n] as u32).wrapping_sub(1)) << 9;
                let phase_at_reset = self.phase.wrapping_add((65535u32.wrapping_sub(reset_time)).wrapping_mul(phase_increment >> 16));
                sync_reset = true;
                if phase_at_reset < self.phase || (!self.high && phase_at_reset >= pw) {
                    transition_during_reset = true;
                }
                let before = ((phase_at_reset >> 18).wrapping_add(phase_at_reset.wrapping_sub(pw) >> 18)) as i32;
                let after = (0u32.wrapping_sub(pw) >> 18) as i32;
                let discontinuity = after.wrapping_sub(before);
                this_sample = this_sample.wrapping_add(discontinuity.wrapping_mul(this_blep(reset_time)) >> 15);
                next_sample = next_sample.wrapping_add(discontinuity.wrapping_mul(next_blep(reset_time)) >> 15);
            }
            self.phase = self.phase.wrapping_add(phase_increment);
            if self.phase < phase_increment {
                self_reset = true;
            }
            self.write_sync(&mut sync_out, n, phase_increment);
            while transition_during_reset || !sync_reset {
                if !self.high {
                    if self.phase < pw {
                        break;
                    }
                    let t = udiv(self.phase.wrapping_sub(pw), phase_increment >> 16);
                    this_sample -= this_blep(t) >> 1;
                    next_sample -= next_blep(t) >> 1;
                    self.high = true;
                }
                if self.high {
                    if !self_reset {
                        break;
                    }
                    self_reset = false;
                    let t = udiv(self.phase, phase_increment >> 16);
                    this_sample -= this_blep(t) >> 1;
                    next_sample -= next_blep(t) >> 1;
                    self.high = false;
                }
            }
            if sync_reset {
                self.phase = reset_time.wrapping_mul(phase_increment >> 16);
                self.high = false;
            }
            next_sample = next_sample.wrapping_add((self.phase >> 18) as i32);
            next_sample = next_sample.wrapping_add((self.phase.wrapping_sub(pw) >> 18) as i32);
            buffer[n] = (this_sample.wrapping_sub(16384)).wrapping_shl(1) as i16;
        }
        self.next_sample = next_sample;
        self.previous_phase_increment = pii.value;
    }

    #[inline(always)]
    fn tri16(phase: u32) -> i16 {
        let phase_16 = (phase >> 16) as u16;
        let mut triangle = (((phase_16 as i32) << 1) ^ (if phase_16 & 0x8000 != 0 { 0xffff } else { 0 })) as i16;
        triangle = (triangle as i32 + 32768) as i16;
        triangle
    }

    fn render_triangle(&mut self, sync_in: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut phase = self.phase;
        for n in 0..size {
            let phase_increment = pii.next();
            if sync_in[n] != 0 {
                phase = 0;
            }
            phase = phase.wrapping_add(phase_increment >> 1);
            let triangle = Self::tri16(phase);
            buffer[n] = triangle >> 1;
            phase = phase.wrapping_add(phase_increment >> 1);
            let triangle = Self::tri16(phase);
            buffer[n] = (buffer[n] as i32 + (triangle as i32 >> 1)) as i16;
        }
        self.phase = phase;
        self.previous_phase_increment = pii.value;
    }

    fn render_sine(&mut self, sync_in: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut phase = self.phase;
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        for n in 0..size {
            let phase_increment = pii.next();
            phase = phase.wrapping_add(phase_increment);
            if sync_in[n] != 0 {
                phase = 0;
            }
            buffer[n] = interp824_i16(&WAV_SINE, phase);
        }
        self.previous_phase_increment = pii.value;
        self.phase = phase;
    }

    fn render_triangle_fold(&mut self, sync_in: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut phase = self.phase;
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut pi = ParamInterp::new(self.previous_parameter, self.parameter, size);
        for n in 0..size {
            let parameter = pi.next();
            let phase_increment = pii.next();
            let gain = (2048 + (parameter.wrapping_mul(30720) >> 15)) as i16 as i32;
            if sync_in[n] != 0 {
                phase = 0;
            }
            phase = phase.wrapping_add(phase_increment >> 1);
            let mut triangle = Self::tri16(phase);
            triangle = ((triangle as i32 * gain) >> 15) as i16;
            triangle = interp88_i16(&WS_TRI_FOLD, (triangle as i32 + 32768) as u16);
            buffer[n] = triangle >> 1;
            phase = phase.wrapping_add(phase_increment >> 1);
            let mut triangle = Self::tri16(phase);
            triangle = ((triangle as i32 * gain) >> 15) as i16;
            triangle = interp88_i16(&WS_TRI_FOLD, (triangle as i32 + 32768) as u16);
            buffer[n] = (buffer[n] as i32 + (triangle as i32 >> 1)) as i16;
        }
        self.previous_parameter = self.parameter;
        self.previous_phase_increment = pii.value;
        self.phase = phase;
    }

    fn render_sine_fold(&mut self, sync_in: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut phase = self.phase;
        let mut pii = PhaseIncInterp::new(self.previous_phase_increment, self.phase_increment, size);
        let mut pi = ParamInterp::new(self.previous_parameter, self.parameter, size);
        for n in 0..size {
            let parameter = pi.next();
            let phase_increment = pii.next();
            let gain = (2048 + (parameter.wrapping_mul(30720) >> 15)) as i16 as i32;
            if sync_in[n] != 0 {
                phase = 0;
            }
            phase = phase.wrapping_add(phase_increment >> 1);
            let mut sine = interp824_i16(&WAV_SINE, phase);
            sine = ((sine as i32 * gain) >> 15) as i16;
            sine = interp88_i16(&WS_SINE_FOLD, (sine as i32 + 32768) as u16);
            buffer[n] = sine >> 1;
            phase = phase.wrapping_add(phase_increment >> 1);
            let mut sine = interp824_i16(&WAV_SINE, phase);
            sine = ((sine as i32 * gain) >> 15) as i16;
            sine = interp88_i16(&WS_SINE_FOLD, (sine as i32 + 32768) as u16);
            buffer[n] = (buffer[n] as i32 + (sine as i32 >> 1)) as i16;
        }
        self.previous_parameter = self.parameter;
        self.previous_phase_increment = pii.value;
        self.phase = phase;
    }

    fn render_buzz(&mut self, sync_in: &[u8], buffer: &mut [i16]) {
        let shifted_pitch = self.pitch as i32 + ((32767 - self.parameter as i32) >> 1);
        let crossfade = (shifted_pitch << 6) as u16;
        let mut index = if shifted_pitch < 0 { usize::MAX } else { (shifted_pitch >> 10) as usize };
        if index >= NUM_ZONES {
            index = NUM_ZONES - 1;
        }
        let wave_1 = COMB[index];
        index += 1;
        if index >= NUM_ZONES {
            index = NUM_ZONES - 1;
        }
        let wave_2 = COMB[index];
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            if sync_in[n] != 0 {
                self.phase = 0;
            }
            buffer[n] = crossfade_i16(wave_1, wave_2, self.phase, crossfade);
        }
    }
}
