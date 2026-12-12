// SPDX-License-Identifier: MIT
//! Braids `MacroOscillator` (MIT, Copyright 2012 Emilie Gillet).

use super::analog::*;
use super::digital::*;
use super::resources::*;
use super::*;

pub const MACRO_OSC_SHAPE_CSAW: u8 = 0;
pub const MACRO_OSC_SHAPE_MORPH: u8 = 1;
pub const MACRO_OSC_SHAPE_SAW_SQUARE: u8 = 2;
pub const MACRO_OSC_SHAPE_SINE_TRIANGLE: u8 = 3;
pub const MACRO_OSC_SHAPE_BUZZ: u8 = 4;
pub const MACRO_OSC_SHAPE_SQUARE_SUB: u8 = 5;
pub const MACRO_OSC_SHAPE_SAW_SUB: u8 = 6;
pub const MACRO_OSC_SHAPE_SQUARE_SYNC: u8 = 7;
pub const MACRO_OSC_SHAPE_SAW_SYNC: u8 = 8;
pub const MACRO_OSC_SHAPE_TRIPLE_SAW: u8 = 9;
pub const MACRO_OSC_SHAPE_TRIPLE_SQUARE: u8 = 10;
pub const MACRO_OSC_SHAPE_TRIPLE_TRIANGLE: u8 = 11;
pub const MACRO_OSC_SHAPE_TRIPLE_SINE: u8 = 12;
pub const MACRO_OSC_SHAPE_TRIPLE_RING_MOD: u8 = 13;
pub const MACRO_OSC_SHAPE_SAW_COMB: u8 = 15;
pub const MACRO_OSC_SHAPE_QUESTION_MARK: u8 = 47;
pub const MACRO_OSC_SHAPE_LAST_ACCESSIBLE_FROM_META: u8 = 46;

const fn semi(s: i32) -> i16 {
    (s * 128) as i16
}

static INTERVALS: [i16; 65] = [
    semi(-24), semi(-24), semi(-24) + 4,
    semi(-23), semi(-22), semi(-21), semi(-20), semi(-19), semi(-18),
    semi(-17) - 4, semi(-17),
    semi(-16), semi(-15), semi(-14), semi(-13),
    semi(-12) - 4, semi(-12),
    semi(-11), semi(-10), semi(-9), semi(-8),
    semi(-7) - 4, semi(-7),
    semi(-6), semi(-5), semi(-4), semi(-3), semi(-2), semi(-1),
    -24, -8, -4, 0, 4, 8, 24,
    semi(1), semi(2), semi(3), semi(4), semi(5), semi(6),
    semi(7), semi(7) + 4,
    semi(8), semi(9), semi(10), semi(11),
    semi(12), semi(12) + 4,
    semi(13), semi(14), semi(15), semi(16),
    semi(17), semi(17) + 4,
    semi(18), semi(19), semi(20), semi(21), semi(22), semi(23),
    semi(24) - 4, semi(24), semi(24),
];

#[derive(Default)]
pub struct MacroOscillator {
    parameter: [i16; 2],
    previous_parameter: [i16; 2],
    pitch: i16,
    sync_buffer: [u8; 24],
    temp_buffer: [i16; 24],
    lp_state: i32,
    analog: [AnalogOscillator; 3],
    digital: DigitalOscillator,
    shape: u8,
}

impl MacroOscillator {
    pub fn init(&mut self) {
        for a in self.analog.iter_mut() {
            a.init();
        }
        self.digital.init();
        self.lp_state = 0;
        self.previous_parameter = [0; 2];
    }
    pub fn set_shape(&mut self, shape: u8) {
        if shape != self.shape {
            self.strike();
        }
        self.shape = shape;
    }
    pub fn shape(&self) -> u8 {
        self.shape
    }
    pub fn set_pitch(&mut self, pitch: i16) {
        self.pitch = pitch;
    }
    pub fn set_parameters(&mut self, p1: i16, p2: i16) {
        self.parameter = [p1, p2];
    }
    pub fn strike(&mut self) {
        self.digital.strike();
    }

    pub fn render(&mut self, sync: &[u8], buffer: &mut [i16]) {
        match self.shape {
            0 => self.render_csaw(sync, buffer),
            1 => self.render_morph(sync, buffer),
            2 => self.render_saw_square(sync, buffer),
            3 => self.render_sine_triangle(sync, buffer),
            4 => self.render_buzz(sync, buffer),
            5 | 6 => self.render_sub(sync, buffer),
            7 | 8 => self.render_dual_sync(sync, buffer),
            9..=12 => self.render_triple(sync, buffer),
            MACRO_OSC_SHAPE_SAW_COMB => self.render_saw_comb(sync, buffer),
            _ => self.render_digital(sync, buffer),
        }
    }

    fn render_csaw(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let a = &mut self.analog[0];
        a.set_pitch(self.pitch);
        a.set_shape(OSC_SHAPE_CSAW);
        a.set_parameter(self.parameter[0]);
        a.set_aux_parameter(self.parameter[1]);
        a.render(sync, buffer, None);
        let shift = ((-(self.parameter[1] as i32 - 32767)) >> 4) as i16;
        for b in buffer.iter_mut() {
            let s = *b as i32 + shift as i32;
            *b = ((s * 13) >> 3) as i16;
        }
    }

    fn render_morph(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_pitch(self.pitch);
        let p0 = self.parameter[0] as i32;
        let balance: u16;
        if p0 <= 10922 {
            self.analog[0].set_parameter(0);
            self.analog[1].set_parameter(0);
            self.analog[0].set_shape(OSC_SHAPE_TRIANGLE);
            self.analog[1].set_shape(OSC_SHAPE_SAW);
            balance = (p0 * 6) as u16;
        } else if p0 <= 21845 {
            self.analog[0].set_parameter(0);
            self.analog[1].set_parameter(0);
            self.analog[0].set_shape(OSC_SHAPE_SQUARE);
            self.analog[1].set_shape(OSC_SHAPE_SAW);
            balance = (65535 - (p0 - 10923) * 6) as u16;
        } else {
            self.analog[0].set_parameter(((p0 - 21846) * 3) as i16);
            self.analog[1].set_parameter(0);
            self.analog[0].set_shape(OSC_SHAPE_SQUARE);
            self.analog[1].set_shape(OSC_SHAPE_SINE);
            balance = 0;
        }
        self.analog[0].render(sync, buffer, None);
        self.analog[1].render(sync, &mut self.temp_buffer[..size], None);
        let p1 = self.parameter[1] as i32;
        let pitch = self.pitch as i32;
        let lp_cutoff = (pitch - (p1 >> 1) + 128 * 128).clamp(0, 32767);
        let f = interp824_u16(&LUT_SVF_CUTOFF, (lp_cutoff << 17) as u32) as i32;
        let mut lp_state = self.lp_state;
        let mut fuzz_amount = p1 << 1;
        if pitch > (80 << 7) {
            fuzz_amount -= (pitch - (80 << 7)) << 4;
            if fuzz_amount < 0 {
                fuzz_amount = 0;
            }
        }
        for n in 0..size {
            let sample = mix(buffer[n], self.temp_buffer[n], balance);
            lp_state = lp_state.wrapping_add((sample as i32 - lp_state).wrapping_mul(f) >> 15);
            lp_state = clip(lp_state);
            let shifted_sample = lp_state + 32768;
            let fuzzed = interp88_i16(&WS_VIOLENT_OVERDRIVE, shifted_sample as u16);
            buffer[n] = mix(sample, fuzzed, fuzz_amount as u16);
        }
        self.lp_state = lp_state;
    }

    fn render_saw_square(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        self.analog[0].set_parameter(self.parameter[0]);
        self.analog[1].set_parameter(self.parameter[0]);
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_pitch(self.pitch);
        self.analog[0].set_shape(OSC_SHAPE_VARIABLE_SAW);
        self.analog[1].set_shape(OSC_SHAPE_SQUARE);
        self.analog[0].render(sync, buffer, None);
        self.analog[1].render(sync, &mut self.temp_buffer[..size], None);
        let mut pi = ParamInterp::new(self.previous_parameter[1], self.parameter[1], size);
        for n in 0..size {
            let parameter_1 = pi.next();
            let balance = (parameter_1 << 1) as u16;
            let attenuated_square = ((self.temp_buffer[n] as i32 * 148) >> 8) as i16;
            buffer[n] = mix(buffer[n], attenuated_square, balance);
        }
        self.previous_parameter[1] = self.parameter[1];
    }

    fn render_triple(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let base_shape = match self.shape {
            MACRO_OSC_SHAPE_TRIPLE_SAW => OSC_SHAPE_SAW,
            MACRO_OSC_SHAPE_TRIPLE_TRIANGLE => OSC_SHAPE_TRIANGLE,
            MACRO_OSC_SHAPE_TRIPLE_SQUARE => OSC_SHAPE_SQUARE,
            _ => OSC_SHAPE_SINE,
        };
        for a in self.analog.iter_mut() {
            a.set_parameter(0);
        }
        self.analog[0].set_pitch(self.pitch);
        for i in 0..2 {
            let p = self.parameter[i] as i32;
            let detune_1 = INTERVALS[(p >> 9) as usize] as i32;
            let detune_2 = INTERVALS[(((p >> 8) + 1) >> 1) as usize] as i32;
            let xfade = (p << 8) as u16 as i32;
            let detune = (detune_1 + ((detune_2 - detune_1) * xfade >> 16)) as i16;
            self.analog[i + 1].set_pitch((self.pitch as i32 + detune as i32) as i16);
        }
        for a in self.analog.iter_mut() {
            a.set_shape(base_shape);
        }
        buffer.fill(0);
        for i in 0..3 {
            self.analog[i].render(sync, &mut self.temp_buffer[..size], None);
            for j in 0..size {
                buffer[j] = (buffer[j] as i32 + (self.temp_buffer[j] as i32 * 21 >> 6)) as i16;
            }
        }
    }

    fn render_sub(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let base_shape = if self.shape == MACRO_OSC_SHAPE_SQUARE_SUB { OSC_SHAPE_SQUARE } else { OSC_SHAPE_VARIABLE_SAW };
        self.analog[0].set_parameter(self.parameter[0]);
        self.analog[0].set_shape(base_shape);
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_parameter(0);
        self.analog[1].set_shape(OSC_SHAPE_SQUARE);
        let octave: i32 = if self.parameter[1] < 16384 { 24 << 7 } else { 12 << 7 };
        self.analog[1].set_pitch((self.pitch as i32 - octave) as i16);
        self.analog[0].render(sync, buffer, None);
        self.analog[1].render(sync, &mut self.temp_buffer[..size], None);
        let mut pi = ParamInterp::new(self.previous_parameter[1], self.parameter[1], size);
        for n in 0..size {
            let parameter_1 = pi.next();
            let sub_gain = ((if parameter_1 < 16384 { 16383 - parameter_1 } else { parameter_1 - 16384 }) << 1) as u16;
            buffer[n] = mix(buffer[n], self.temp_buffer[n], sub_gain);
        }
        self.previous_parameter[1] = self.parameter[1];
    }

    fn render_dual_sync(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let base_shape = if self.shape == MACRO_OSC_SHAPE_SQUARE_SYNC { OSC_SHAPE_SQUARE } else { OSC_SHAPE_SAW };
        self.analog[0].set_parameter(0);
        self.analog[0].set_shape(base_shape);
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_parameter(0);
        self.analog[1].set_shape(base_shape);
        self.analog[1].set_pitch((self.pitch as i32 + (self.parameter[0] as i32 >> 2)) as i16);
        self.analog[0].render(sync, buffer, Some(&mut self.sync_buffer[..size]));
        self.analog[1].render(&self.sync_buffer[..size], &mut self.temp_buffer[..size], None);
        let mut pi = ParamInterp::new(self.previous_parameter[1], self.parameter[1], size);
        for n in 0..size {
            let parameter_1 = pi.next();
            let balance = (parameter_1 << 1) as u16;
            buffer[n] = ((mix(buffer[n], self.temp_buffer[n], balance) >> 2) as i32 * 3) as i16;
        }
        self.previous_parameter[1] = self.parameter[1];
    }

    fn render_sine_triangle(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let pitch = self.pitch as i32;
        let attenuation_sine = (32767 - 6 * (pitch - (92 << 7))).clamp(0, 32767);
        let attenuation_tri = (32767 - 7 * (pitch - (80 << 7))).clamp(0, 32767);
        let timbre = self.parameter[0] as i32;
        self.analog[0].set_parameter((timbre * attenuation_sine >> 15) as i16);
        self.analog[1].set_parameter((timbre * attenuation_tri >> 15) as i16);
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_pitch(self.pitch);
        self.analog[0].set_shape(OSC_SHAPE_SINE_FOLD);
        self.analog[1].set_shape(OSC_SHAPE_TRIANGLE_FOLD);
        self.analog[0].render(sync, buffer, None);
        self.analog[1].render(sync, &mut self.temp_buffer[..size], None);
        let mut pi = ParamInterp::new(self.previous_parameter[1], self.parameter[1], size);
        for n in 0..size {
            let parameter_1 = pi.next();
            let balance = (parameter_1 << 1) as u16;
            buffer[n] = mix(buffer[n], self.temp_buffer[n], balance);
        }
        self.previous_parameter[1] = self.parameter[1];
    }

    fn render_buzz(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        self.analog[0].set_parameter(self.parameter[0]);
        self.analog[0].set_shape(OSC_SHAPE_BUZZ);
        self.analog[0].set_pitch(self.pitch);
        self.analog[1].set_parameter(self.parameter[0]);
        self.analog[1].set_shape(OSC_SHAPE_BUZZ);
        self.analog[1].set_pitch((self.pitch as i32 + (self.parameter[1] as i32 >> 8)) as i16);
        self.analog[0].render(sync, buffer, None);
        self.analog[1].render(sync, &mut self.temp_buffer[..size], None);
        for n in 0..size {
            buffer[n] >>= 1;
            buffer[n] = (buffer[n] as i32 + (self.temp_buffer[n] as i32 >> 1)) as i16;
        }
    }

    fn render_digital(&mut self, sync: &[u8], buffer: &mut [i16]) {
        self.digital.set_parameters(self.parameter[0], self.parameter[1]);
        self.digital.set_pitch(self.pitch);
        self.digital.set_shape(self.shape.wrapping_sub(MACRO_OSC_SHAPE_TRIPLE_RING_MOD));
        self.digital.render(sync, buffer);
    }

    fn render_saw_comb(&mut self, sync: &[u8], buffer: &mut [i16]) {
        self.analog[0].set_parameter(0);
        self.analog[0].set_pitch(self.pitch);
        self.analog[0].set_shape(OSC_SHAPE_SAW);
        self.analog[0].render(sync, buffer, None);
        self.digital.set_parameters(self.parameter[0], self.parameter[1]);
        self.digital.set_pitch(self.pitch);
        self.digital.set_shape(OSC_SHAPE_COMB_FILTER);
        self.digital.render(sync, buffer);
    }
}
