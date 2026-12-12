// SPDX-License-Identifier: MIT
//! Clouds spectral mode: STFT, frame transformation and phase vocoder
//! (Copyright 2014 Emilie Gillet, MIT). Buffer aliasing follows the original:
//! `fft_in == ifft_in` and `fft_out == ifft_out`, phases stored as u32 bits in floats.

use alloc::vec;
use alloc::vec::Vec;

use super::fft;
use super::resources::{ATAN_LUT, LUT_SIN, LUT_SINE_WINDOW_4096};
use super::Parameters;
use crate::bogaudio::dsp::f2i32;
use crate::lumen::stmlib::*;
#[allow(unused_imports)]
use super::random::Random;

pub const MAX_NUM_TEXTURES: usize = 7;
pub const HIGH_FREQUENCY_TRUNCATION: usize = 16;
const FFT_SIZE: usize = 4096;
const HOP_SIZE: usize = FFT_SIZE / 4;

/// stmlib `fast_atan2r`.
#[inline]
fn fast_atan2r(y: f32, x: f32, r: &mut f32) -> u16 {
    let squared_magnitude = x * x + y * y;
    if squared_magnitude == 0.0 {
        *r = 0.0;
        return 0;
    }
    let rinv = fast_rsqrt_carmack(squared_magnitude);
    *r = rinv * squared_magnitude;
    const SIGN_MASK: u32 = 0x8000_0000;
    let ux_s = SIGN_MASK & x.to_bits();
    let uy_s = SIGN_MASK & y.to_bits();
    let quadrant = ((!ux_s & uy_s) >> 29) | (ux_s >> 30);
    let x = x.abs();
    let y = y.abs();
    let mut angle: u16 = if y > x {
        16384u16.wrapping_sub(ATAN_LUT[((x * rinv * 512.0 + 0.5) as i64 as u32) as usize])
    } else {
        ATAN_LUT[((y * rinv * 512.0 + 0.5) as i64 as u32) as usize]
    };
    if ux_s ^ uy_s != 0 {
        angle = angle.wrapping_neg();
    }
    angle.wrapping_add((quadrant << 14) as u16)
}

static WARP_POLYNOMIALS: [[f32; 4]; 6] = [
    [10.5882, -14.8824, 5.29412, 0.0],
    [-7.3333, 9.0, -1.79167, 0.125],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.5, 0.5, 0.0],
    [-7.3333, 9.5, -2.416667, 0.25],
    [-7.3333, 9.5, -2.416667, 0.25],
];

#[derive(Default)]
pub struct FrameTransformation {
    size: usize,
    num_textures: usize,
    textures: Vec<Vec<f32>>,
    phases: Vec<u16>,
    phases_delta: Vec<u16>,
    glitch_algorithm: i8,
}

impl FrameTransformation {
    pub fn init(&mut self, num_textures: usize) {
        self.size = (FFT_SIZE >> 1) - HIGH_FREQUENCY_TRUNCATION;
        self.num_textures = num_textures - 1;
        self.textures = vec![vec![0.0; self.size]; self.num_textures];
        self.phases = vec![0; self.size];
        self.phases_delta = vec![0; self.size];
        self.glitch_algorithm = 0;
        self.reset();
    }
    pub fn reset(&mut self) {
        for t in self.textures.iter_mut() {
            t.iter_mut().for_each(|x| *x = 0.0);
        }
    }
    /// `Process(parameters, fft_out, ifft_in)`.
    pub fn process(&mut self, p: &Parameters, fft_out: &mut [f32], ifft_in: &mut [f32]) {
        fft_out[0] = 0.0;
        fft_out[FFT_SIZE >> 1] = 0.0;
        let freeze = p.freeze;
        let glitch = p.gate;
        let pitch_ratio = semitones_to_ratio(p.pitch);
        if !freeze {
            self.rectangular_to_polar(fft_out);
            self.store_magnitudes(fft_out, p.position, p.spectral.refresh_rate);
        }
        self.replay_magnitudes(ifft_in, p.position);
        self.warp_magnitudes(ifft_in, fft_out, p.spectral.warp);
        self.shift_magnitudes(fft_out, ifft_in, pitch_ratio);
        if glitch {
            self.add_glitch(ifft_in);
        }
        self.quantize_magnitudes(ifft_in, p.spectral.quantization);
        self.set_phases(ifft_in, p.spectral.phase_randomization, pitch_ratio);
        self.polar_to_rectangular(ifft_in);
        if !glitch {
            self.glitch_algorithm = (Random::get_sample() & 3) as i8;
        }
        ifft_in[0] = 0.0;
        ifft_in[FFT_SIZE >> 1] = 0.0;
    }
    fn rectangular_to_polar(&mut self, d: &mut [f32]) {
        let h = FFT_SIZE >> 1;
        for i in 1..self.size {
            let mut m = 0.0;
            let angle = fast_atan2r(d[h + i], d[i], &mut m);
            d[i] = m;
            self.phases_delta[i] = angle.wrapping_sub(self.phases[i]);
            self.phases[i] = angle;
        }
    }
    fn set_phases(&mut self, dest: &mut [f32], phase_randomization: f32, pitch_ratio: f32) {
        let h = FFT_SIZE >> 1;
        for i in 0..self.size {
            dest[h + i] = f32::from_bits(self.phases[i] as u32);
            let inc = f2i32(self.phases_delta[i] as f32 * pitch_ratio) as u16;
            self.phases[i] = self.phases[i].wrapping_add(inc);
        }
        let mut r = phase_randomization;
        r = constrain((r - 0.05) * 1.06, 0.0, 1.0);
        r *= r;
        let amount = f2i32(r * 32768.0);
        for i in 0..self.size {
            let add = ((Random::get_sample() as i32).wrapping_mul(amount)) >> 14;
            dest[h + i] = f32::from_bits(dest[h + i].to_bits().wrapping_add(add as u32));
        }
    }
    fn polar_to_rectangular(&self, d: &mut [f32]) {
        let h = FFT_SIZE >> 1;
        for i in 1..self.size {
            let magnitude = d[i];
            let angle = (d[h + i].to_bits() as u16) >> 6;
            d[i] = magnitude * LUT_SIN[angle as usize + 256];
            d[h + i] = magnitude * LUT_SIN[angle as usize];
        }
        for i in self.size..h {
            d[i] = 0.0;
            d[h + i] = 0.0;
        }
    }
    fn add_glitch(&mut self, x: &mut [f32]) {
        let size = self.size;
        match self.glitch_algorithm {
            0 => {
                let mut held = 0.0f32;
                for v in x[..size].iter_mut() {
                    if (Random::get_sample() & 15) == 0 {
                        held = *v;
                    }
                    *v = held;
                    held *= 1.01;
                }
            }
            1 => {
                let factor = 1.0 + (Random::get_sample() & 7) as f32 / 4.0;
                let mut source = 0.0f32;
                for i in 0..size {
                    source += factor;
                    if source >= size as f32 {
                        source = 0.0;
                    }
                    x[i] = x[source as i32 as usize];
                }
            }
            2 => {
                let m = max_element(&x[..size]);
                x[m] = 0.0;
                let m = max_element(&x[..size]);
                x[m] *= 8.0;
            }
            3 => {
                for i in 0..size {
                    let random = (Random::get_sample() as i32 as u32) & 15;
                    if random == 0 {
                        x[i] *= i as f32 / 16.0;
                    }
                }
            }
            _ => {}
        }
    }
    fn quantize_magnitudes(&self, x: &mut [f32], mut amount: f32) {
        let size = self.size;
        if amount <= 0.48 {
            amount *= 2.0;
            let scale_down = 0.5 * semitones_to_ratio(-108.0 * (1.0 - amount * amount)) / FFT_SIZE as f32;
            let scale_up = 1.0 / scale_down;
            for v in x[..size].iter_mut() {
                *v = scale_up * f2i32(scale_down * *v) as f32;
            }
        } else if amount >= 0.52 {
            amount = (amount - 0.52) * 2.0;
            let norm = x[max_element(&x[..size])];
            let inv_norm = 1.0 / (norm + 0.0001);
            for v in x[1..size].iter_mut() {
                let xx = *v * inv_norm;
                let warped = 4.0 * xx * (1.0 - xx) * (1.0 - xx) * (1.0 - xx);
                *v = (xx + (warped - xx) * amount) * norm;
            }
        }
    }
    fn warp_magnitudes(&self, source: &[f32], xf: &mut [f32], amount: f32) {
        let size = self.size;
        let bin_width = 1.0 / size as f32;
        let mut f = 0.0f32;
        let (ai, af) = integral_fractional(amount * 4.0);
        let ai = ai as usize;
        let mut co = [0.0f32; 4];
        for i in 0..4 {
            co[i] = crossfade(WARP_POLYNOMIALS[ai][i], WARP_POLYNOMIALS[ai + 1][i], af);
        }
        let (a, b, c, d) = (co[0], co[1], co[2], co[3]);
        for v in xf[1..size].iter_mut() {
            f += bin_width;
            let wf = (d + f * (c + f * (b + a * f))) * size as f32;
            *v = interpolate(source, wf, 1.0);
        }
    }
    fn shift_magnitudes(&self, source: &[f32], xf: &mut [f32], pitch_ratio: f32) {
        let size = self.size;
        let (dest, temp) = xf.split_at_mut(size);
        if pitch_ratio == 1.0 {
            temp[..size].copy_from_slice(&source[..size]);
        } else if pitch_ratio > 1.0 {
            let mut index = 1.0f32;
            let increment = 1.0 / pitch_ratio;
            for t in temp[1..size].iter_mut() {
                *t = interpolate(source, index, 1.0);
                index += increment;
            }
        } else {
            temp[..size].iter_mut().for_each(|x| *x = 0.0);
            let mut index = 1.0f32;
            let increment = pitch_ratio;
            for i in 1..size {
                let (ii, fi) = integral_fractional(index);
                temp[ii as usize] += (1.0 - fi) * source[i];
                temp[ii as usize + 1] += fi * source[i];
                index += increment;
            }
        }
        dest.copy_from_slice(&temp[..size]);
    }
    fn texture_indices(&self, position: f32) -> (usize, usize, f32) {
        let index_float = position * (self.num_textures as f32 - 1.0);
        let index_int = index_float as i32;
        let frac = index_float - index_int as f32;
        let a = index_int as usize;
        let b = a + if position == 1.0 { 0 } else { 1 };
        (a, b, frac)
    }
    fn store_magnitudes(&mut self, xf: &[f32], position: f32, mut feedback: f32) {
        let size = self.size;
        let (ia, ib, index_fractional) = self.texture_indices(position);
        let mut gain_a = 1.0 - index_fractional;
        let mut gain_b = index_fractional;
        if feedback >= 0.5 {
            feedback = 2.0 * (feedback - 0.5);
            if feedback < 0.5 {
                gain_a *= 1.0 - feedback;
                gain_b *= 1.0 - feedback;
                for i in 0..size {
                    let x = xf[i];
                    let t = &mut self.textures;
                    t[ia][i] = crossfade(t[ia][i], x, gain_a);
                    t[ib][i] = crossfade(t[ib][i], x, gain_b);
                }
            } else {
                let t = (feedback - 0.5) * 0.7 + 0.5;
                let mut gain_new = t - 0.5;
                gain_new = gain_new * gain_new * 2.0 + 0.5;
                let gain_new_a = gain_a * gain_new;
                let gain_new_b = gain_b * gain_new;
                let gain_old_a = 1.0 - gain_a * (1.0 - t);
                let gain_old_b = 1.0 - gain_b * (1.0 - t);
                for i in 0..size {
                    let x = xf[i];
                    let tx = &mut self.textures;
                    tx[ia][i] = tx[ia][i] * gain_old_a + x * gain_new_a;
                    tx[ib][i] = tx[ib][i] * gain_old_b + x * gain_new_b;
                }
            }
        } else {
            feedback *= 2.0;
            feedback *= feedback;
            let threshold = f2i32(feedback * 65535.0) as u16;
            for i in 0..size {
                let x = xf[i];
                let gain = if (Random::get_sample() as u16) <= threshold { 1.0 } else { 0.0 };
                let t = &mut self.textures;
                t[ia][i] = crossfade(t[ia][i], x, gain_a * gain);
                t[ib][i] = crossfade(t[ib][i], x, gain_b * gain);
            }
        }
    }
    fn replay_magnitudes(&self, xf: &mut [f32], position: f32) {
        let (ia, ib, frac) = self.texture_indices(position);
        for i in 0..self.size {
            xf[i] = crossfade(self.textures[ia][i], self.textures[ib][i], frac);
        }
    }
}

/// `std::max_element`: index of the first largest element.
fn max_element(x: &[f32]) -> usize {
    let mut best = 0;
    for i in 1..x.len() {
        if x[best] < x[i] {
            best = i;
        }
    }
    best
}

#[derive(Default)]
pub struct Stft {
    buffer_size: usize,
    analysis: Vec<i16>,
    synthesis: Vec<i16>,
    buffer_ptr: usize,
    process_ptr: usize,
    block_size: usize,
    ready: usize,
    done: usize,
    has_parameters: bool,
    pub modifier: FrameTransformation,
}

impl Stft {
    pub fn init(&mut self) {
        self.buffer_size = FFT_SIZE + HOP_SIZE;
        self.analysis = vec![0; self.buffer_size];
        self.synthesis = vec![0; self.buffer_size];
        self.has_parameters = false;
        self.reset();
    }
    pub fn reset(&mut self) {
        self.buffer_ptr = 0;
        self.process_ptr = (2 * HOP_SIZE) % self.buffer_size;
        self.block_size = 0;
        self.analysis.iter_mut().for_each(|x| *x = 0);
        self.synthesis.iter_mut().for_each(|x| *x = 0);
        self.ready = 0;
        self.done = 0;
    }
    /// Processes channel `ch` of interleaved stereo frames.
    pub fn process(&mut self, io: &mut [super::FloatFrame], input: &[super::FloatFrame], ch: usize) {
        self.has_parameters = true;
        let mut size = input.len();
        let mut k = 0;
        while size > 0 {
            let processed = size.min(HOP_SIZE - self.block_size);
            for i in 0..processed {
                let x = if ch == 0 { input[k].l } else { input[k].r };
                let sample = f2i32(x * 32768.0);
                self.analysis[self.buffer_ptr + i] = clip16(sample) as i16;
                let y = self.synthesis[self.buffer_ptr + i] as f32 / 16384.0;
                if ch == 0 {
                    io[k].l = y;
                } else {
                    io[k].r = y;
                }
                k += 1;
            }
            self.block_size += processed;
            size -= processed;
            self.buffer_ptr += processed;
            if self.buffer_ptr >= self.buffer_size {
                self.buffer_ptr -= self.buffer_size;
            }
            if self.block_size >= HOP_SIZE {
                self.block_size -= HOP_SIZE;
                self.ready += 1;
            }
        }
    }
    pub fn buffer(&mut self, p: &Parameters, fft_in: &mut [f32], fft_out: &mut [f32]) {
        if self.ready == self.done {
            return;
        }
        let mut source_ptr = self.process_ptr;
        for i in 0..FFT_SIZE {
            fft_in[i] = LUT_SINE_WINDOW_4096[i] * self.analysis[source_ptr] as f32;
            source_ptr += 1;
            if source_ptr >= self.buffer_size {
                source_ptr -= self.buffer_size;
            }
        }
        fft::direct(fft_in, fft_out);
        if self.has_parameters {
            self.modifier.process(p, fft_out, fft_in);
        } else {
            fft_in[..FFT_SIZE].copy_from_slice(&fft_out[..FFT_SIZE]);
        }
        fft::inverse(fft_in, fft_out);
        let mut destination_ptr = self.process_ptr;
        let inverse_window_size = 1.0 / ((FFT_SIZE * FFT_SIZE / HOP_SIZE) >> 1) as f32;
        for i in 0..FFT_SIZE {
            let s = fft_out[i] * LUT_SINE_WINDOW_4096[i] * inverse_window_size;
            let mut x = f2i32(s);
            if i < FFT_SIZE - HOP_SIZE {
                x = x.wrapping_add(self.synthesis[destination_ptr] as i32);
            }
            self.synthesis[destination_ptr] = clip16(x) as i16;
            destination_ptr += 1;
            if destination_ptr >= self.buffer_size {
                destination_ptr -= self.buffer_size;
            }
        }
        self.done += 1;
        self.process_ptr += HOP_SIZE;
        if self.process_ptr >= self.buffer_size {
            self.process_ptr -= self.buffer_size;
        }
    }
}

pub struct PhaseVocoder {
    fft_in: Vec<f32>,
    fft_out: Vec<f32>,
    stft: [Stft; 2],
    num_channels: usize,
}

impl Default for PhaseVocoder {
    fn default() -> Self {
        Self { fft_in: vec![0.0; FFT_SIZE], fft_out: vec![0.0; FFT_SIZE], stft: Default::default(), num_channels: 2 }
    }
}

impl PhaseVocoder {
    /// `buffer_size`: byte sizes of the two memory blocks as handed out by the processor.
    pub fn init(&mut self, buffer_size: [usize; 2], num_channels: usize) {
        self.num_channels = num_channels;
        let texture_size = (FFT_SIZE >> 1) - HIGH_FREQUENCY_TRUNCATION;
        let mut free = buffer_size;
        let alloc = |which: usize, bytes: usize, free: &mut [usize; 2]| {
            if bytes <= free[which] {
                free[which] -= bytes;
            }
        };
        alloc(0, FFT_SIZE * 4, &mut free);
        alloc(num_channels - 1, FFT_SIZE * 4, &mut free);
        let mut num_textures = MAX_NUM_TEXTURES;
        for i in 0..num_channels {
            alloc(i, (FFT_SIZE + (FFT_SIZE >> 1)) * 2 * 2, &mut free);
            num_textures = num_textures.min(free[i] / (4 * texture_size));
            self.stft[i].init();
        }
        for i in 0..num_channels {
            self.stft[i].modifier.init(num_textures);
        }
        self.fft_in.iter_mut().for_each(|x| *x = 0.0);
        self.fft_out.iter_mut().for_each(|x| *x = 0.0);
    }
    pub fn process(&mut self, input: &[super::FloatFrame], output: &mut [super::FloatFrame]) {
        for i in 0..self.num_channels {
            self.stft[i].process(output, input, i);
        }
    }
    pub fn buffer(&mut self, p: &Parameters) {
        for i in 0..self.num_channels {
            self.stft[i].buffer(p, &mut self.fft_in, &mut self.fft_out);
        }
    }
}
