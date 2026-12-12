// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/pvoc/frame_transformation.h/.cc` (Copyright 2014 Emilie Gillet, MIT
//! licence; see NOTICE.md). Works in place on the arena: the magnitude textures, the 16-bit
//! phase buffers stored in the last texture slot, and the FFT buffers whose imaginary halves are
//! re-used as 32-bit phase words, all as upstream.
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::Parameters;
use crate::clouds::resources::LUT_SIN;
use crate::clouds::stmlib::*;

pub const MAX_NUM_TEXTURES: usize = 7;
pub const HIGH_FREQUENCY_TRUNCATION: i32 = 16;

const WARP_POLYNOMIALS: [[f32; 4]; 6] = [
    [10.5882, -14.8824, 5.29412, 0.0],
    [-7.3333, 9.0, -1.79167, 0.125],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.5, 0.5, 0.0],
    [-7.3333, 9.5, -2.416667, 0.25],
    [-7.3333, 9.5, -2.416667, 0.25],
];

#[derive(Default)]
pub struct FrameTransformation {
    fft_size: i32,
    num_textures: i32,
    size: i32,
    textures: [Ptr; MAX_NUM_TEXTURES],
    phases: Ptr,
    phases_delta: Ptr,
    glitch_algorithm: i8,
}

#[inline(always)]
fn interp_mem(mem: &Mem, table: Ptr, index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let a = mem.f32(table, i as isize);
    let b = mem.f32(table, i as isize + 1);
    a + (b - a) * f
}

/// `std::max_element` over `n` floats: index of the first largest.
fn max_element(mem: &Mem, p: Ptr, n: i32) -> isize {
    let mut best = 0isize;
    let mut v = mem.f32(p, 0);
    for i in 1..n as isize {
        let x = mem.f32(p, i);
        if v < x {
            v = x;
            best = i;
        }
    }
    best
}

impl FrameTransformation {
    pub fn init(&mut self, mem: &mut Mem, buffer: Ptr, fft_size: i32, num_textures: i32) {
        self.fft_size = fft_size;
        self.size = (fft_size >> 1) - HIGH_FREQUENCY_TRUNCATION;
        for i in 0..num_textures as usize {
            self.textures[i] = buffer.add(i * self.size as usize * 4);
        }
        self.phases = self.textures[num_textures as usize - 1];
        self.num_textures = num_textures - 1; // Last texture is used for storing phases.
        self.phases_delta = self.phases.add(self.size as usize * 2);
        self.glitch_algorithm = 0;
        self.reset(mem);
    }

    pub fn reset(&mut self, mem: &mut Mem) {
        for i in 0..self.num_textures.max(0) as usize {
            mem.fill_bytes(self.textures[i], self.size as usize * 4, 0);
        }
    }

    pub fn process(
        &mut self,
        mem: &mut Mem,
        rng: &mut Random,
        parameters: &Parameters,
        fft_out: Ptr,
        ifft_in: Ptr,
    ) {
        let half = (self.fft_size >> 1) as isize;
        mem.set_f32(fft_out, 0, 0.0);
        mem.set_f32(fft_out, half, 0.0);

        let freeze = parameters.freeze;
        let glitch = parameters.gate;
        let pitch_ratio = semitones_to_ratio(parameters.pitch);

        if !freeze {
            self.rectangular_to_polar(mem, fft_out);
            self.store_magnitudes(
                mem,
                rng,
                fft_out,
                parameters.position,
                parameters.spectral.refresh_rate,
            );
        }
        let temp = fft_out;
        self.replay_magnitudes(mem, ifft_in, parameters.position);
        self.warp_magnitudes(mem, ifft_in, temp, parameters.spectral.warp);
        self.shift_magnitudes(mem, temp, ifft_in, pitch_ratio);
        if glitch {
            self.add_glitch(mem, rng, ifft_in);
        }
        self.quantize_magnitudes(mem, ifft_in, parameters.spectral.quantization);
        self.set_phases(
            mem,
            rng,
            ifft_in,
            parameters.spectral.phase_randomization,
            pitch_ratio,
        );
        self.polar_to_rectangular(mem, ifft_in);

        if !glitch {
            // Decide on which glitch algorithm will be used next time... if glitch
            // is enabled on the next frame!
            self.glitch_algorithm = (rng.get_sample() & 3) as i8;
        }

        mem.set_f32(ifft_in, 0, 0.0);
        mem.set_f32(ifft_in, half, 0.0);
    }

    fn rectangular_to_polar(&mut self, mem: &mut Mem, fft_data: Ptr) {
        let imag = fft_data.add((self.fft_size >> 1) as usize * 4);
        for i in 1..self.size as isize {
            let re = mem.f32(fft_data, i);
            let im = mem.f32(imag, i);
            let mut magnitude = 0.0f32;
            let angle = fast_atan2r(im, re, &mut magnitude);
            mem.set_f32(fft_data, i, magnitude);
            let prev = mem.u16(self.phases, i);
            mem.set_u16(self.phases_delta, i, angle.wrapping_sub(prev));
            mem.set_u16(self.phases, i, angle);
        }
    }

    fn set_phases(
        &mut self,
        mem: &mut Mem,
        rng: &mut Random,
        destination: Ptr,
        phase_randomization: f32,
        pitch_ratio: f32,
    ) {
        let synthesis_phase = destination.add((self.fft_size >> 1) as usize * 4);
        for i in 0..self.size as isize {
            let ph = mem.u16(self.phases, i);
            mem.set_u32(synthesis_phase, i, ph as u32);
            let d = mem.u16(self.phases_delta, i);
            mem.set_u16(
                self.phases,
                i,
                ph.wrapping_add((d as f32 * pitch_ratio) as u32 as u16),
            );
        }
        let mut r = phase_randomization;
        r = (r - 0.05) * 1.06;
        r = constrain(r, 0.0, 1.0);
        r *= r;
        let amount = (r * 32768.0) as i32;
        for i in 0..self.size as isize {
            let add = (rng.get_sample() as i32).wrapping_mul(amount) >> 14;
            let v = mem.u32(synthesis_phase, i);
            mem.set_u32(synthesis_phase, i, v.wrapping_add(add as u32));
        }
    }

    fn polar_to_rectangular(&mut self, mem: &mut Mem, fft_data: Ptr) {
        let half = (self.fft_size >> 1) as isize;
        let imag = fft_data.add(half as usize * 4);
        for i in 1..self.size as isize {
            let magnitude = mem.f32(fft_data, i);
            let angle = (mem.u32(imag, i) as u16) >> 6;
            mem.set_f32(fft_data, i, magnitude * LUT_SIN[angle as usize + 256]);
            mem.set_f32(imag, i, magnitude * LUT_SIN[angle as usize]);
        }
        for i in self.size as isize..half {
            mem.set_f32(fft_data, i, 0.0);
            mem.set_f32(imag, i, 0.0);
        }
    }

    fn add_glitch(&mut self, mem: &mut Mem, rng: &mut Random, x: Ptr) {
        let size = self.size as isize;
        match self.glitch_algorithm {
            0 => {
                // Spectral hold and blow.
                let mut held = 0.0f32;
                for i in 0..size {
                    if (rng.get_sample() & 15) == 0 {
                        held = mem.f32(x, i);
                    }
                    mem.set_f32(x, i, held);
                    held *= 1.01;
                }
            }
            1 => {
                // Spectral shift up with aliasing.
                let factor = 1.0 + (rng.get_sample() & 7) as f32 / 4.0;
                let mut source = 0.0f32;
                for i in 0..size {
                    source += factor;
                    if source >= self.size as f32 {
                        source = 0.0;
                    }
                    let v = mem.f32(x, source as i32 as isize);
                    mem.set_f32(x, i, v);
                }
            }
            2 => {
                // Kill largest harmonic and boost second largest.
                let m = max_element(mem, x, self.size);
                mem.set_f32(x, m, 0.0);
                let m = max_element(mem, x, self.size);
                let v = mem.f32(x, m);
                mem.set_f32(x, m, v * 8.0);
            }
            3 => {
                // Nasty high-pass
                for i in 0..size {
                    let random = (rng.get_sample() as u32) & 15;
                    if random == 0 {
                        let v = mem.f32(x, i);
                        mem.set_f32(x, i, v * (i as f32 / 16.0));
                    }
                }
            }
            _ => {}
        }
    }

    fn quantize_magnitudes(&mut self, mem: &mut Mem, xf_polar: Ptr, amount: f32) {
        let size = self.size as isize;
        if amount <= 0.48 {
            let amount = amount * 2.0;
            let scale_down =
                0.5 * semitones_to_ratio(-108.0 * (1.0 - amount * amount)) / self.fft_size as f32;
            let scale_up = 1.0 / scale_down;
            for i in 0..size {
                let v = mem.f32(xf_polar, i);
                mem.set_f32(xf_polar, i, scale_up * ((scale_down * v) as i32) as f32);
            }
        } else if amount >= 0.52 {
            let amount = (amount - 0.52) * 2.0;
            let norm = mem.f32(xf_polar, max_element(mem, xf_polar, self.size));
            let inv_norm = 1.0 / (norm + 0.0001);
            for i in 1..size {
                let x = mem.f32(xf_polar, i) * inv_norm;
                let warped = 4.0 * x * (1.0 - x) * (1.0 - x) * (1.0 - x);
                mem.set_f32(xf_polar, i, (x + (warped - x) * amount) * norm);
            }
        }
    }

    fn warp_magnitudes(&mut self, mem: &mut Mem, source: Ptr, xf_polar: Ptr, amount: f32) {
        let bin_width = 1.0 / self.size as f32;
        let mut f = 0.0f32;
        let (ai, af) = integral_fractional(amount * 4.0);
        let ai = ai.clamp(0, 4) as usize;
        let mut coefficients = [0.0f32; 4];
        for (i, c) in coefficients.iter_mut().enumerate() {
            *c = crossfade(WARP_POLYNOMIALS[ai][i], WARP_POLYNOMIALS[ai + 1][i], af);
        }
        let [a, b, c, d] = coefficients;
        for i in 1..self.size as isize {
            f += bin_width;
            let wf = (d + f * (c + f * (b + a * f))) * self.size as f32;
            let v = interp_mem(mem, source, wf, 1.0);
            mem.set_f32(xf_polar, i, v);
        }
    }

    fn shift_magnitudes(&mut self, mem: &mut Mem, source: Ptr, xf_polar: Ptr, pitch_ratio: f32) {
        let size = self.size as isize;
        let destination = xf_polar;
        let temp = xf_polar.add(self.size as usize * 4);
        if pitch_ratio == 1.0 {
            for i in 0..size {
                let v = mem.f32(source, i);
                mem.set_f32(temp, i, v);
            }
        } else if pitch_ratio > 1.0 {
            let mut index = 1.0f32;
            let increment = 1.0 / pitch_ratio;
            for i in 1..size {
                let v = interp_mem(mem, source, index, 1.0);
                mem.set_f32(temp, i, v);
                index += increment;
            }
        } else {
            mem.fill_bytes(temp, self.size as usize * 4, 0);
            let mut index = 1.0f32;
            let increment = pitch_ratio;
            for i in 1..size {
                let (ii, fi) = integral_fractional(index);
                let s = mem.f32(source, i);
                let t0 = mem.f32(temp, ii as isize);
                mem.set_f32(temp, ii as isize, t0 + (1.0 - fi) * s);
                let t1 = mem.f32(temp, ii as isize + 1);
                mem.set_f32(temp, ii as isize + 1, t1 + fi * s);
                index += increment;
            }
        }
        for i in 0..size {
            let v = mem.f32(temp, i);
            mem.set_f32(destination, i, v);
        }
    }

    fn texture_pair(&self, position: f32) -> (Ptr, Ptr, f32) {
        let index_float = position * (self.num_textures - 1) as f32;
        let index_int = index_float as i32;
        let index_fractional = index_float - index_int as f32;
        let ia = index_int.clamp(0, MAX_NUM_TEXTURES as i32 - 1) as usize;
        let ib = (index_int + if position == 1.0 { 0 } else { 1 })
            .clamp(0, MAX_NUM_TEXTURES as i32 - 1) as usize;
        (self.textures[ia], self.textures[ib], index_fractional)
    }

    fn store_magnitudes(
        &mut self,
        mem: &mut Mem,
        rng: &mut Random,
        xf_polar: Ptr,
        position: f32,
        feedback: f32,
    ) {
        // Write into magnitude buffers.
        let (a, b, index_fractional) = self.texture_pair(position);
        let mut gain_a = 1.0 - index_fractional;
        let mut gain_b = index_fractional;
        let size = self.size as isize;

        if feedback >= 0.5 {
            let feedback = 2.0 * (feedback - 0.5);
            if feedback < 0.5 {
                gain_a *= 1.0 - feedback;
                gain_b *= 1.0 - feedback;
                for i in 0..size {
                    let x = mem.f32(xf_polar, i);
                    let va = mem.f32(a, i);
                    mem.set_f32(a, i, crossfade(va, x, gain_a));
                    let vb = mem.f32(b, i);
                    mem.set_f32(b, i, crossfade(vb, x, gain_b));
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
                    let x = mem.f32(xf_polar, i);
                    let va = mem.f32(a, i);
                    mem.set_f32(a, i, va * gain_old_a + x * gain_new_a);
                    let vb = mem.f32(b, i);
                    mem.set_f32(b, i, vb * gain_old_b + x * gain_new_b);
                }
            }
        } else {
            let mut feedback = feedback * 2.0;
            feedback *= feedback;
            let threshold = (feedback * 65535.0) as u16;
            for i in 0..size {
                let x = mem.f32(xf_polar, i);
                let gain = if (rng.get_sample() as u16) <= threshold {
                    1.0
                } else {
                    0.0
                };
                let va = mem.f32(a, i);
                mem.set_f32(a, i, crossfade(va, x, gain_a * gain));
                let vb = mem.f32(b, i);
                mem.set_f32(b, i, crossfade(vb, x, gain_b * gain));
            }
        }
    }

    fn replay_magnitudes(&mut self, mem: &mut Mem, xf_polar: Ptr, position: f32) {
        let (a, b, index_fractional) = self.texture_pair(position);
        for i in 0..self.size as isize {
            let va = mem.f32(a, i);
            let vb = mem.f32(b, i);
            mem.set_f32(xf_polar, i, crossfade(va, vb, index_fractional));
        }
    }
}
