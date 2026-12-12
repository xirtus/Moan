// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/audio_buffer.h` and `dsp/mu_law.h` (Copyright 2014 Emilie Gillet, MIT
//! licence; see NOTICE.md). Only the two resolutions Clouds instantiates exist here:
//! `RESOLUTION_16_BIT` (`MU = false`) and `RESOLUTION_8_BIT_MU_LAW` (`MU = true`).
use super::mem::{Mem, Ptr};
use super::parameters::FloatFrame;
use super::resources::LUT_ULAW;
use super::stmlib::clip16;

pub const CROSS_FADE_SIZE: i32 = 256;
pub const INTERPOLATION_TAIL: i32 = 8;

#[inline]
pub fn mu_law_to_lin(u: u8) -> i16 {
    LUT_ULAW[u as usize]
}

pub fn lin_to_mu_law(pcm_val: i16) -> u8 {
    let mut pcm_val = pcm_val >> 2;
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

/// The processor's `int16_t tail_buffer_[2][256]`, plus what lies right after it.
///
/// `WriteFade` reads `tail_[kCrossFadeSize - crossfade_counter_]` right after decrementing
/// the counter, so the first crossfaded sample after a full-length freeze reads index 256, one
/// past the channel's tail: channel 0 lands on channel 1's first entry and channel 1 on the
/// next member of `GranularProcessor`, `parameters_.position` (low half of the float on a
/// little-endian machine). Both reads are reproduced.
#[derive(Clone, Copy)]
pub struct Tails {
    pub t: [[i16; 256]; 2],
}

impl Default for Tails {
    fn default() -> Self {
        Tails { t: [[0; 256]; 2] }
    }
}

impl Tails {
    #[inline]
    fn get(&self, ch: usize, idx: i32, position: f32) -> i16 {
        let flat = ch * 256 + idx as usize;
        if flat < 512 {
            self.t[flat / 256][flat % 256]
        } else {
            let b = position.to_bits();
            if cfg!(target_endian = "little") {
                b as u16 as i16
            } else {
                (b >> 16) as u16 as i16
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct AudioBuffer<const MU: bool> {
    base: Ptr,
    size: i32,
    write_head: i32,
    crossfade_counter: i32,
    ch: usize,
}

impl<const MU: bool> AudioBuffer<MU> {
    /// `Init(buffer, size, tail_buffer)`; `ch` selects the tail buffer.
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr, size: i32, ch: usize) {
        self.base = buffer;
        self.size = size - INTERPOLATION_TAIL;
        self.write_head = 0;
        self.crossfade_counter = 0;
        if MU {
            mem.fill_bytes(buffer, size.max(0) as usize, 127);
        } else {
            mem.fill_bytes(buffer, size.max(0) as usize * 2, 0);
        }
        self.ch = ch;
    }

    #[inline]
    pub fn size(&self) -> i32 {
        self.size
    }
    #[inline]
    pub fn head(&self) -> i32 {
        self.write_head
    }

    #[inline]
    fn store(&self, mem: &mut Mem, i: i32, in_: f32) {
        let s = clip16((in_ * 32768.0) as i32) as i16;
        if MU {
            mem.set_i8(self.base, i as isize, lin_to_mu_law(s) as i8);
        } else {
            mem.set_i16(self.base, i as isize, s);
        }
    }

    #[inline]
    pub fn write(&mut self, mem: &mut Mem, in_: f32) {
        let wh = self.write_head;
        self.store(mem, wh, in_);
        if wh < INTERPOLATION_TAIL {
            if MU {
                let v = mem.i8(self.base, wh as isize);
                mem.set_i8(self.base, (wh + self.size) as isize, v);
            } else {
                let v = mem.i16(self.base, wh as isize);
                mem.set_i16(self.base, (wh + self.size) as isize, v);
            }
        }
        self.write_head += 1;
        if self.write_head >= self.size {
            self.write_head = 0;
        }
    }

    /// `WriteFade(&input[0].l + ch, size, 2, write)`.
    pub fn write_fade(
        &mut self,
        mem: &mut Mem,
        tails: &mut Tails,
        input: &[FloatFrame],
        ch: usize,
        write: bool,
        position: f32,
    ) {
        let size = input.len() as i32;
        if !write {
            if self.crossfade_counter < CROSS_FADE_SIZE {
                let mut k = 0;
                for _ in 0..size {
                    if self.crossfade_counter < CROSS_FADE_SIZE {
                        tails.t[self.ch][self.crossfade_counter as usize] =
                            clip16((input[k][ch] * 32767.0) as i32) as i16;
                        self.crossfade_counter += 1;
                        k += 1;
                    }
                }
            }
        } else if self.crossfade_counter == 0
            && !MU
            && self.write_head >= INTERPOLATION_TAIL
            && self.write_head < (self.size - size)
        {
            for fr in input {
                mem.set_i16(
                    self.base,
                    self.write_head as isize,
                    clip16((fr[ch] * 32767.0) as i32) as i16,
                );
                self.write_head += 1;
            }
        } else {
            for fr in input {
                let mut sample = fr[ch];
                if self.crossfade_counter != 0 {
                    self.crossfade_counter -= 1;
                    let tail_sample =
                        tails.get(self.ch, CROSS_FADE_SIZE - self.crossfade_counter, position)
                            as f32;
                    let gain = self.crossfade_counter as f32 * (1.0 / CROSS_FADE_SIZE as f32);
                    sample += (tail_sample / 32768.0 - sample) * gain;
                }
                self.write(mem, sample);
            }
        }
    }

    #[inline(always)]
    fn raw(&self, mem: &Mem, i: i32) -> f32 {
        if MU {
            mu_law_to_lin(mem.i8(self.base, i as isize) as u8) as f32
        } else {
            mem.i16(self.base, i as isize) as f32
        }
    }

    #[inline]
    pub fn read_zoh(&self, mem: &Mem, integral: i32, _fractional: u16) -> f32 {
        let integral = if integral >= self.size {
            integral - self.size
        } else {
            integral
        };
        self.raw(mem, integral) * (1.0 / 32768.0)
    }

    #[inline]
    pub fn read_linear(&self, mem: &Mem, integral: i32, fractional: u16) -> f32 {
        let integral = if integral >= self.size {
            integral - self.size
        } else {
            integral
        };
        let t = fractional as f32 / 65536.0;
        let x0 = self.raw(mem, integral);
        let x1 = self.raw(mem, integral + 1);
        (x0 + (x1 - x0) * t) * (1.0 / 32768.0)
    }

    #[inline]
    pub fn read_hermite(&self, mem: &Mem, integral: i32, fractional: u16) -> f32 {
        let integral = if integral >= self.size {
            integral - self.size
        } else {
            integral
        };
        let t = fractional as f32 / 65536.0;
        let xm1 = self.raw(mem, integral);
        let x0 = self.raw(mem, integral + 1);
        let x1 = self.raw(mem, integral + 2);
        let x2 = self.raw(mem, integral + 3);
        // Laurent de Soras's Hermite interpolator.
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        ((((a * t) - b_neg) * t + c) * t + x0) * (1.0 / 32768.0)
    }

    /// `Read<InterpolationMethod(quality)>`: 0 = ZOH, 1 = linear, 2 = Hermite.
    #[inline(always)]
    pub fn read<const Q: u8>(&self, mem: &Mem, integral: i32, fractional: u16) -> f32 {
        match Q {
            0 => self.read_zoh(mem, integral, fractional),
            1 => self.read_linear(mem, integral, fractional),
            _ => self.read_hermite(mem, integral, fractional),
        }
    }
}
