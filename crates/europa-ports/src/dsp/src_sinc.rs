// SPDX-License-Identifier: BSD-2-Clause
//! Mono port of libsamplerate's sinc converter (`src_sinc.c` + `src_process`, SRC_SINC_FASTEST),
//! (c) 2002-2016 Erik de Castro Lopo, 2-clause BSD
//! (https://github.com/libsndfile/libsamplerate/blob/master/COPYING).
//! Same fixed-point stepping, buffer handling and coefficient table as the C library.

use alloc::vec;
use alloc::vec::Vec;

use super::src_fastest_coeffs::{COEFFS, INCREMENT};

const SHIFT_BITS: i32 = 12;
const FP_ONE: f64 = (1i32 << SHIFT_BITS) as f64;
const INV_FP_ONE: f64 = 1.0 / FP_ONE;
const SRC_MAX_RATIO: f64 = 256.0;

/// C `lrint` (round half to even, as SSE `cvtsd2si`).
#[inline]
fn lrint(x: f64) -> i32 {
    libm::rint(x) as i32
}
#[inline]
fn double_to_fp(x: f64) -> i32 {
    lrint(x * FP_ONE)
}
#[inline]
fn int_to_fp(x: i32) -> i32 {
    x << SHIFT_BITS
}
#[inline]
fn fp_to_int(x: i32) -> i32 {
    x >> SHIFT_BITS
}
#[inline]
fn fp_to_double(x: i32) -> f64 {
    (x & ((1 << SHIFT_BITS) - 1)) as f64 * INV_FP_ONE
}
#[inline]
fn fmod_one(x: f64) -> f64 {
    let r = x - lrint(x) as f64;
    if r < 0.0 {
        r + 1.0
    } else {
        r
    }
}

/// One `src_process` call's data (`SRC_DATA`).
pub struct SrcData<'a> {
    pub data_in: &'a [f32],
    pub data_out: &'a mut [f32],
    pub src_ratio: f64,
    pub end_of_input: bool,
    pub input_frames_used: usize,
    pub output_frames_gen: usize,
}

pub struct SincMono {
    coeffs: Vec<f32>,
    coeff_half_len: i32,
    index_inc: i32,
    b_current: i32,
    b_end: i32,
    b_real_end: i32,
    b_len: i32,
    buffer: Vec<f32>,
    last_ratio: f64,
    last_position: f64,
    in_count: i64,
    in_used: i64,
}

impl Default for SincMono {
    fn default() -> Self {
        Self::new()
    }
}

impl SincMono {
    /// `src_new(SRC_SINC_FASTEST, 1)`
    pub fn new() -> Self {
        let coeffs: Vec<f32> = COEFFS.iter().map(|&b| f32::from_bits(b)).collect();
        let coeff_half_len = coeffs.len() as i32 - 2;
        let index_inc = INCREMENT;
        let mut b_len = 3 * lrint((coeff_half_len as f64 + 2.0) / index_inc as f64 * SRC_MAX_RATIO + 1.0);
        b_len = b_len.max(4096);
        b_len += 1;
        let mut s = SincMono {
            coeffs,
            coeff_half_len,
            index_inc,
            b_current: 0,
            b_end: 0,
            b_real_end: -1,
            b_len,
            buffer: vec![0.0; b_len as usize + 1],
            last_ratio: 0.0,
            last_position: 0.0,
            in_count: 0,
            in_used: 0,
        };
        s.reset();
        s
    }

    pub fn reset(&mut self) {
        self.b_current = 0;
        self.b_end = 0;
        self.b_real_end = -1;
        self.last_ratio = 0.0;
        self.last_position = 0.0;
        self.buffer.fill(0.0);
    }

    fn calc_output_single(&self, increment: i32, start_filter_index: i32) -> f64 {
        let c = &self.coeffs;
        let max_filter_index = int_to_fp(self.coeff_half_len);
        let mut filter_index = start_filter_index;
        let coeff_count = (max_filter_index - filter_index) / increment;
        filter_index += coeff_count * increment;
        let mut data_index = self.b_current - coeff_count;
        if data_index < 0 {
            let steps = -data_index;
            filter_index -= increment * steps;
            data_index += steps;
        }
        let mut left = 0.0f64;
        while filter_index >= 0 {
            let fraction = fp_to_double(filter_index);
            let indx = fp_to_int(filter_index) as usize;
            let icoeff = c[indx] as f64 + fraction * (c[indx + 1] - c[indx]) as f64;
            left += icoeff * self.buffer[data_index as usize] as f64;
            filter_index -= increment;
            data_index += 1;
        }
        let mut filter_index = increment - start_filter_index;
        let coeff_count = (max_filter_index - filter_index) / increment;
        filter_index += coeff_count * increment;
        let mut data_index = self.b_current + 1 + coeff_count;
        let mut right = 0.0f64;
        loop {
            let fraction = fp_to_double(filter_index);
            let indx = fp_to_int(filter_index) as usize;
            let icoeff = c[indx] as f64 + fraction * (c[indx + 1] - c[indx]) as f64;
            right += icoeff * self.buffer[data_index as usize] as f64;
            filter_index -= increment;
            data_index -= 1;
            if filter_index <= 0 {
                break;
            }
        }
        left + right
    }

    fn prepare_data(&mut self, data: &SrcData, half: i32) -> Result<(), ()> {
        if self.b_real_end >= 0 {
            return Ok(());
        }
        let mut len;
        if self.b_current == 0 {
            len = self.b_len - 2 * half;
            self.b_current = half;
            self.b_end = half;
        } else if self.b_end + half + 1 < self.b_len {
            len = (self.b_len - self.b_current - half).max(0);
        } else {
            len = self.b_end - self.b_current;
            let from = (self.b_current - half) as usize;
            self.buffer.copy_within(from..from + (half + len) as usize, 0);
            self.b_current = half;
            self.b_end = self.b_current + len;
            len = (self.b_len - self.b_current - half).max(0);
        }
        len = ((self.in_count - self.in_used) as i32).min(len);
        if len < 0 || self.b_end + len > self.b_len {
            return Err(());
        }
        let (e, u) = (self.b_end as usize, self.in_used as usize);
        self.buffer[e..e + len as usize].copy_from_slice(&data.data_in[u..u + len as usize]);
        self.b_end += len;
        self.in_used += len as i64;
        if self.in_used == self.in_count && self.b_end - self.b_current < 2 * half && data.end_of_input {
            if self.b_len - self.b_end < half + 5 {
                let len = self.b_end - self.b_current;
                let from = (self.b_current - half) as usize;
                self.buffer.copy_within(from..from + (half + len) as usize, 0);
                self.b_current = half;
                self.b_end = self.b_current + len;
            }
            self.b_real_end = self.b_end;
            let mut len = half + 5;
            if len < 0 || self.b_end + len > self.b_len {
                len = self.b_len - self.b_end;
            }
            let e = self.b_end as usize;
            self.buffer[e..e + len as usize].fill(0.0);
            self.b_end += len;
        }
        Ok(())
    }

    /// `src_process`. Returns false on the same errors the C library reports.
    pub fn process(&mut self, data: &mut SrcData) -> bool {
        data.input_frames_used = 0;
        data.output_frames_gen = 0;
        if !(1.0 / SRC_MAX_RATIO..=SRC_MAX_RATIO).contains(&data.src_ratio) {
            return false;
        }
        if self.last_ratio < 1.0 / SRC_MAX_RATIO {
            self.last_ratio = data.src_ratio;
        }
        self.in_count = data.data_in.len() as i64;
        let out_count = data.data_out.len() as i64;
        self.in_used = 0;
        let mut out_gen = 0i64;
        let mut src_ratio = self.last_ratio;
        let mut count = (self.coeff_half_len as f64 + 2.0) / self.index_inc as f64;
        let mn = self.last_ratio.min(data.src_ratio);
        if mn < 1.0 {
            count /= mn;
        }
        let half = lrint(count) + 1;
        let mut input_index = self.last_position;
        let rem = fmod_one(input_index);
        self.b_current = (self.b_current + lrint(input_index - rem)) % self.b_len;
        input_index = rem;
        let terminate = 1.0 / src_ratio + 1e-20;

        while out_gen < out_count {
            let mut in_hand = (self.b_end - self.b_current + self.b_len) % self.b_len;
            if in_hand <= half {
                if self.prepare_data(data, half).is_err() {
                    return false;
                }
                in_hand = (self.b_end - self.b_current + self.b_len) % self.b_len;
                if in_hand <= half {
                    break;
                }
            }
            if self.b_real_end >= 0 && self.b_current as f64 + input_index + terminate > self.b_real_end as f64 {
                break;
            }
            if out_count > 0 && (self.last_ratio - data.src_ratio).abs() > 1e-10 {
                src_ratio = self.last_ratio + out_gen as f64 * (data.src_ratio - self.last_ratio) / out_count as f64;
            }
            let float_increment = self.index_inc as f64 * if src_ratio < 1.0 { src_ratio } else { 1.0 };
            let increment = double_to_fp(float_increment);
            let start = double_to_fp(input_index * float_increment);
            data.data_out[out_gen as usize] =
                ((float_increment / self.index_inc as f64) * self.calc_output_single(increment, start)) as f32;
            out_gen += 1;
            input_index += 1.0 / src_ratio;
            let rem = fmod_one(input_index);
            self.b_current = (self.b_current + lrint(input_index - rem)) % self.b_len;
            input_index = rem;
        }
        self.last_position = input_index;
        self.last_ratio = src_ratio;
        data.input_frames_used = self.in_used as usize;
        data.output_frames_gen = out_gen as usize;
        true
    }
}
