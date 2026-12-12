// SPDX-License-Identifier: MIT
//! Clouds `AudioBuffer`: circular recording buffer, 16-bit or 8-bit mu-law,
//! with freeze crossfade tail (Copyright 2014 Emilie Gillet, MIT).

use alloc::vec;
use alloc::vec::Vec;

use super::resources::LUT_ULAW;
use crate::bogaudio::dsp::f2i32;
use crate::lumen::stmlib::clip16;

pub const CROSS_FADE_SIZE: i32 = 256;
pub const INTERPOLATION_TAIL: i32 = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Bit16,
    MuLaw8,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Interp {
    Zoh,
    Linear,
    Hermite,
}

#[inline]
pub fn mu_law_to_lin(u: u8) -> i16 {
    LUT_ULAW[u as usize]
}

#[inline]
pub fn lin_to_mu_law(pcm: i16) -> u8 {
    let mut pcm_val = pcm >> 2;
    let mask: i16;
    if pcm_val < 0 {
        pcm_val = -pcm_val;
        mask = 0x7f;
    } else {
        mask = 0xff;
    }
    if pcm_val > 8159 {
        pcm_val = 8159;
    }
    pcm_val += 0x84 >> 2;
    let seg: i16 = if pcm_val <= 0x3f {
        0
    } else if pcm_val <= 0x7f {
        1
    } else if pcm_val <= 0xff {
        2
    } else if pcm_val <= 0x1ff {
        3
    } else if pcm_val <= 0x3ff {
        4
    } else if pcm_val <= 0x7ff {
        5
    } else if pcm_val <= 0xfff {
        6
    } else if pcm_val <= 0x1fff {
        7
    } else {
        8
    };
    if seg >= 8 {
        (0x7f ^ mask) as u8
    } else {
        let uval = ((seg << 4) | ((pcm_val >> (seg + 1)) & 0x0f)) as u8;
        uval ^ (mask as u8)
    }
}

pub struct AudioBuffer {
    res: Resolution,
    s16: Vec<i16>,
    s8: Vec<i8>,
    size: i32,
    write_head: i32,
    crossfade_counter: i32,
    tail: [i16; 257],
}

impl Default for AudioBuffer {
    fn default() -> Self {
        Self { res: Resolution::Bit16, s16: Vec::new(), s8: Vec::new(), size: 0, write_head: 0, crossfade_counter: 0, tail: [0; 257] }
    }
}

impl AudioBuffer {
    /// `size` counts samples (bytes for 8-bit, halfwords for 16-bit).
    pub fn init(&mut self, res: Resolution, size: i32) {
        self.res = res;
        self.size = size - INTERPOLATION_TAIL;
        self.write_head = 0;
        self.crossfade_counter = 0;
        match res {
            Resolution::Bit16 => {
                self.s16 = vec![0; size as usize];
                self.s8 = Vec::new();
            }
            Resolution::MuLaw8 => {
                self.s8 = vec![127; size as usize];
                self.s16 = Vec::new();
            }
        }
    }
    pub fn resync(&mut self, head: i32) {
        self.write_head = head;
        self.crossfade_counter = 0;
    }
    #[inline]
    fn write(&mut self, input: f32) {
        let wh = self.write_head as usize;
        match self.res {
            Resolution::Bit16 => {
                self.s16[wh] = clip16(f2i32(input * 32768.0)) as i16;
                if self.write_head < INTERPOLATION_TAIL {
                    self.s16[wh + self.size as usize] = self.s16[wh];
                }
            }
            Resolution::MuLaw8 => {
                let sample = clip16(f2i32(input * 32768.0)) as i16;
                self.s8[wh] = lin_to_mu_law(sample) as i8;
                if self.write_head < INTERPOLATION_TAIL {
                    self.s8[wh + self.size as usize] = self.s8[wh];
                }
            }
        }
        self.write_head += 1;
        if self.write_head >= self.size {
            self.write_head = 0;
        }
    }
    /// `WriteFade(in, size, stride, write)` over interleaved `input[offset + k*stride]`.
    pub fn write_fade(&mut self, input: &[f32], offset: usize, size: i32, stride: usize, write: bool) {
        let mut idx = offset;
        if !write {
            if self.crossfade_counter < CROSS_FADE_SIZE {
                for _ in 0..size {
                    if self.crossfade_counter < CROSS_FADE_SIZE {
                        self.tail[self.crossfade_counter as usize] = clip16(f2i32(input[idx] * 32767.0)) as i16;
                        self.crossfade_counter += 1;
                        idx += stride;
                    }
                }
            }
        } else if self.crossfade_counter == 0
            && self.res == Resolution::Bit16
            && self.write_head >= INTERPOLATION_TAIL
            && self.write_head < (self.size - size)
        {
            for _ in 0..size {
                self.s16[self.write_head as usize] = clip16(f2i32(input[idx] * 32767.0)) as i16;
                self.write_head += 1;
                idx += stride;
            }
        } else {
            for _ in 0..size {
                let mut sample = input[idx];
                if self.crossfade_counter != 0 {
                    self.crossfade_counter -= 1;
                    let tail_sample = self.tail[(CROSS_FADE_SIZE - self.crossfade_counter) as usize] as f32;
                    let gain = self.crossfade_counter as f32 * (1.0 / CROSS_FADE_SIZE as f32);
                    sample += (tail_sample / 32768.0 - sample) * gain;
                }
                self.write(sample);
                idx += stride;
            }
        }
    }
    #[inline]
    fn at(&self, i: i32) -> f32 {
        match self.res {
            Resolution::Bit16 => self.s16[i as usize] as f32,
            Resolution::MuLaw8 => mu_law_to_lin(self.s8[i as usize] as u8) as f32,
        }
    }
    #[inline]
    pub fn read(&self, method: Interp, integral: i32, fractional: u16) -> f32 {
        match method {
            Interp::Zoh => self.read_zoh(integral),
            Interp::Linear => self.read_linear(integral, fractional),
            Interp::Hermite => self.read_hermite(integral, fractional),
        }
    }
    #[inline]
    pub fn read_zoh(&self, mut integral: i32) -> f32 {
        if integral >= self.size {
            integral -= self.size;
        }
        self.at(integral) * (1.0 / 32768.0)
    }
    #[inline]
    pub fn read_linear(&self, mut integral: i32, fractional: u16) -> f32 {
        if integral >= self.size {
            integral -= self.size;
        }
        let t = fractional as f32 / 65536.0;
        let x0 = self.at(integral);
        let x1 = self.at(integral + 1);
        (x0 + (x1 - x0) * t) * (1.0 / 32768.0)
    }
    #[inline]
    pub fn read_hermite(&self, mut integral: i32, fractional: u16) -> f32 {
        if integral >= self.size {
            integral -= self.size;
        }
        let t = fractional as f32 / 65536.0;
        let xm1 = self.at(integral);
        let x0 = self.at(integral + 1);
        let x1 = self.at(integral + 2);
        let x2 = self.at(integral + 3);
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        ((((a * t) - b_neg) * t + c) * t + x0) * (1.0 / 32768.0)
    }
    #[inline]
    pub fn size(&self) -> i32 {
        self.size
    }
    #[inline]
    pub fn head(&self) -> i32 {
        self.write_head
    }
}
