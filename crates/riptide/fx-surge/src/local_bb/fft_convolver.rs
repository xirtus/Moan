// SPDX-License-Identifier: GPL-3.0-or-later
//! Native replacement for the pffft-based `pffft::TwoStageConvolver` (`fft_convolve.hpp`) used by
//! Surge XT's convolution effect. The algorithm follows the uniformly partitioned, zero-latency
//! `FFTConvolver` / `TwoStageFFTConvolver` design (HiFi-LoFi FFTConvolver, Copyright (c) 2017
//! HiFi-LoFi, MIT licence) that the pffft fork is built on; the FFT is a plain radix-2 real FFT
//! written here. See NOTICE.md.
//!
//! All buffers are allocated in `init`; `process` does not allocate.
// TODO(dedupe): move to core::bb

use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Real FFT of power-of-two size `n` (complex FFT of `n / 2` plus split).
#[derive(Default)]
pub struct RealFft {
    n: usize,
    m: usize,
    bitrev: Vec<u32>,
    tw: Vec<(f32, f32)>,    // exp(-2 pi i j / m), j < m / 2
    split: Vec<(f32, f32)>, // exp(-2 pi i k / n), k <= m
    work: Vec<(f32, f32)>,
}

impl RealFft {
    pub fn new(n: usize) -> Self {
        assert!(n >= 4 && n.is_power_of_two());
        let m = n / 2;
        let bits = m.trailing_zeros();
        let bitrev = (0..m as u32)
            .map(|i| {
                if bits == 0 {
                    0
                } else {
                    i.reverse_bits() >> (32 - bits)
                }
            })
            .collect();
        let tw = (0..m / 2)
            .map(|j| {
                let a = -2.0 * core::f64::consts::PI * j as f64 / m as f64;
                (a.cos() as f32, a.sin() as f32)
            })
            .collect();
        let split = (0..=m)
            .map(|k| {
                let a = -2.0 * core::f64::consts::PI * k as f64 / n as f64;
                (a.cos() as f32, a.sin() as f32)
            })
            .collect();
        Self {
            n,
            m,
            bitrev,
            tw,
            split,
            work: vec![(0.0, 0.0); m],
        }
    }

    pub fn size(&self) -> usize {
        self.n
    }

    /// Complex bins `0..=n/2`.
    pub fn complex_size(&self) -> usize {
        self.m + 1
    }

    fn cfft(&mut self, inverse: bool) {
        let m = self.m;
        let w = &mut self.work;
        for i in 0..m {
            let j = self.bitrev[i] as usize;
            if j > i {
                w.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= m {
            let half = len / 2;
            let step = m / len;
            let mut start = 0;
            while start < m {
                for k in 0..half {
                    let (tr, ti0) = self.tw[k * step];
                    let ti = if inverse { -ti0 } else { ti0 };
                    let (ar, ai) = w[start + k];
                    let (br, bi) = w[start + k + half];
                    let xr = br * tr - bi * ti;
                    let xi = br * ti + bi * tr;
                    w[start + k] = (ar + xr, ai + xi);
                    w[start + k + half] = (ar - xr, ai - xi);
                }
                start += len;
            }
            len <<= 1;
        }
    }

    /// Forward transform of `input` (len n) into `re`/`im` (len n/2 + 1).
    pub fn forward(&mut self, input: &[f32], re: &mut [f32], im: &mut [f32]) {
        let m = self.m;
        for k in 0..m {
            self.work[k] = (input[2 * k], input[2 * k + 1]);
        }
        self.cfft(false);
        for k in 0..=m {
            let (zr, zi) = self.work[k % m];
            let (cr, ci) = {
                let (r, i) = self.work[(m - k) % m];
                (r, -i)
            };
            let er = 0.5 * (zr + cr);
            let ei = 0.5 * (zi + ci);
            // (Z - conj) / (2i) = (dr + i di) / (2i) = (di - i dr) / 2
            let dr = zr - cr;
            let di = zi - ci;
            let or = 0.5 * di;
            let oi = -0.5 * dr;
            let (wr, wi) = self.split[k];
            re[k] = er + (wr * or - wi * oi);
            im[k] = ei + (wr * oi + wi * or);
        }
    }

    /// Inverse transform (scaled by 1/n) of `re`/`im` into `out` (len n).
    pub fn inverse(&mut self, re: &[f32], im: &[f32], out: &mut [f32]) {
        let m = self.m;
        for k in 0..m {
            let (xr, xi) = (re[k], im[k]);
            let (cr, ci) = (re[m - k], -im[m - k]);
            let er = 0.5 * (xr + cr);
            let ei = 0.5 * (xi + ci);
            let dr = 0.5 * (xr - cr);
            let di = 0.5 * (xi - ci);
            // O = D * W^-k
            let (wr, wi0) = self.split[k];
            let wi = -wi0;
            let or = dr * wr - di * wi;
            let oi = dr * wi + di * wr;
            // Z = E + i O
            self.work[k] = (er - oi, ei + or);
        }
        self.cfft(true);
        let s = 1.0 / m as f32;
        for k in 0..m {
            out[2 * k] = self.work[k].0 * s;
            out[2 * k + 1] = self.work[k].1 * s;
        }
    }
}

#[inline]
fn cmac(acc_r: &mut [f32], acc_i: &mut [f32], ar: &[f32], ai: &[f32], br: &[f32], bi: &[f32]) {
    for k in 0..acc_r.len() {
        acc_r[k] += ar[k] * br[k] - ai[k] * bi[k];
        acc_i[k] += ar[k] * bi[k] + ai[k] * br[k];
    }
}

/// Uniformly partitioned zero-latency convolver (`FFTConvolver`).
#[derive(Default)]
pub struct FftConvolver {
    block_size: usize,
    seg_size: usize,
    seg_count: usize,
    seg_count_active: usize,
    complex_size: usize,
    fft: Option<RealFft>,
    fft_buffer: Vec<f32>,
    segments_re: Vec<Vec<f32>>,
    segments_im: Vec<Vec<f32>>,
    segments_ir_re: Vec<Vec<f32>>,
    segments_ir_im: Vec<Vec<f32>>,
    pre_re: Vec<f32>,
    pre_im: Vec<f32>,
    conv_re: Vec<f32>,
    conv_im: Vec<f32>,
    overlap: Vec<f32>,
    current: usize,
    input_buffer: Vec<f32>,
    input_buffer_fill: usize,
}

impl FftConvolver {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn init(&mut self, block_size: usize, ir: &[f32]) -> bool {
        self.reset();
        if block_size == 0 {
            return false;
        }
        // Ignore zeros at the end of the impulse response because they only waste computation time
        let mut ir_len = ir.len();
        while ir_len > 0 && ir[ir_len - 1].abs() < 0.000001 {
            ir_len -= 1;
        }
        if ir_len == 0 {
            return true;
        }
        self.block_size = block_size.next_power_of_two();
        self.seg_size = 2 * self.block_size;
        self.seg_count = (ir_len as f64 / self.block_size as f64).ceil() as usize;
        self.seg_count_active = self.seg_count;
        let mut fft = RealFft::new(self.seg_size);
        self.complex_size = fft.complex_size();
        self.fft_buffer = vec![0.0; self.seg_size];
        let cs = self.complex_size;
        self.segments_re = (0..self.seg_count).map(|_| vec![0.0; cs]).collect();
        self.segments_im = (0..self.seg_count).map(|_| vec![0.0; cs]).collect();
        for i in 0..self.seg_count {
            let mut re = vec![0.0; cs];
            let mut im = vec![0.0; cs];
            let remaining = ir_len - i * self.block_size;
            let size = remaining.min(self.block_size);
            self.fft_buffer.fill(0.0);
            self.fft_buffer[..size]
                .copy_from_slice(&ir[i * self.block_size..i * self.block_size + size]);
            fft.forward(&self.fft_buffer, &mut re, &mut im);
            self.segments_ir_re.push(re);
            self.segments_ir_im.push(im);
        }
        self.fft = Some(fft);
        self.pre_re = vec![0.0; cs];
        self.pre_im = vec![0.0; cs];
        self.conv_re = vec![0.0; cs];
        self.conv_im = vec![0.0; cs];
        self.overlap = vec![0.0; self.block_size];
        self.input_buffer = vec![0.0; self.block_size];
        self.input_buffer_fill = 0;
        self.current = 0;
        true
    }

    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        let len = input.len();
        if self.seg_count == 0 {
            output[..len].fill(0.0);
            return;
        }
        let fft = self.fft.as_mut().unwrap();
        let bs = self.block_size;
        let mut processed = 0;
        while processed < len {
            let input_buffer_was_empty = self.input_buffer_fill == 0;
            let processing = (len - processed).min(bs - self.input_buffer_fill);
            let pos = self.input_buffer_fill;
            self.input_buffer[pos..pos + processing]
                .copy_from_slice(&input[processed..processed + processing]);

            // Forward FFT
            self.fft_buffer[..bs].copy_from_slice(&self.input_buffer);
            self.fft_buffer[bs..].fill(0.0);
            fft.forward(
                &self.fft_buffer,
                &mut self.segments_re[self.current],
                &mut self.segments_im[self.current],
            );

            // Complex multiplication
            if input_buffer_was_empty {
                self.pre_re.fill(0.0);
                self.pre_im.fill(0.0);
                for i in 1..self.seg_count_active {
                    let index_audio = (self.current + i) % self.seg_count;
                    cmac(
                        &mut self.pre_re,
                        &mut self.pre_im,
                        &self.segments_ir_re[i],
                        &self.segments_ir_im[i],
                        &self.segments_re[index_audio],
                        &self.segments_im[index_audio],
                    );
                }
            }
            self.conv_re.copy_from_slice(&self.pre_re);
            self.conv_im.copy_from_slice(&self.pre_im);
            cmac(
                &mut self.conv_re,
                &mut self.conv_im,
                &self.segments_re[self.current],
                &self.segments_im[self.current],
                &self.segments_ir_re[0],
                &self.segments_ir_im[0],
            );

            // Backward FFT
            fft.inverse(&self.conv_re, &self.conv_im, &mut self.fft_buffer);

            // Add overlap
            for k in 0..processing {
                output[processed + k] = self.fft_buffer[pos + k] + self.overlap[pos + k];
            }

            // Input buffer full => next block
            self.input_buffer_fill += processing;
            if self.input_buffer_fill == bs {
                self.input_buffer.fill(0.0);
                self.input_buffer_fill = 0;
                self.overlap.copy_from_slice(&self.fft_buffer[bs..]);
                self.current = if self.current > 0 {
                    self.current - 1
                } else {
                    self.seg_count_active - 1
                };
            }
            processed += processing;
        }
    }
}

/// Two-stage (short head partitions, long tail partitions) zero-latency convolver
/// (`TwoStageFFTConvolver`, with the tail convolved in the audio thread as upstream does).
#[derive(Default)]
pub struct TwoStageConvolver {
    head_block_size: usize,
    tail_block_size: usize,
    head: FftConvolver,
    tail0: FftConvolver,
    tail_output0: Vec<f32>,
    tail_precalculated0: Vec<f32>,
    tail: FftConvolver,
    tail_output: Vec<f32>,
    tail_precalculated: Vec<f32>,
    tail_input: Vec<f32>,
    tail_input_fill: usize,
    precalculated_pos: usize,
}

impl TwoStageConvolver {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns false when the sizes are invalid (`head > tail` is rejected, like the upstream fork).
    pub fn init(&mut self, head_block_size: usize, tail_block_size: usize, ir: &[f32]) -> bool {
        self.reset();
        if head_block_size == 0 || tail_block_size == 0 || head_block_size > tail_block_size {
            return false;
        }
        let mut ir_len = ir.len();
        while ir_len > 0 && ir[ir_len - 1].abs() < 0.000001 {
            ir_len -= 1;
        }
        if ir_len == 0 {
            return true;
        }
        self.head_block_size = head_block_size.next_power_of_two();
        self.tail_block_size = tail_block_size.next_power_of_two();
        let tbs = self.tail_block_size;
        let head_ir_len = ir_len.min(tbs);
        self.head.init(self.head_block_size, &ir[..head_ir_len]);
        if ir_len > tbs {
            let conv1_ir_len = (ir_len - tbs).min(tbs);
            self.tail0
                .init(self.head_block_size, &ir[tbs..tbs + conv1_ir_len]);
            self.tail_output0 = vec![0.0; tbs];
            self.tail_precalculated0 = vec![0.0; tbs];
        }
        if ir_len > 2 * tbs {
            self.tail.init(tbs, &ir[2 * tbs..ir_len]);
            self.tail_output = vec![0.0; tbs];
            self.tail_precalculated = vec![0.0; tbs];
        }
        if !self.tail_precalculated0.is_empty() || !self.tail_precalculated.is_empty() {
            self.tail_input = vec![0.0; tbs];
        }
        self.tail_input_fill = 0;
        self.precalculated_pos = 0;
        true
    }

    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        let len = input.len();
        if self.head_block_size == 0 {
            output[..len].fill(0.0);
            return;
        }
        // Head
        self.head.process(input, output);

        // Tail
        if self.tail_input.is_empty() {
            return;
        }
        let hbs = self.head_block_size;
        let tbs = self.tail_block_size;
        let mut processed = 0;
        while processed < len {
            let remaining = len - processed;
            let processing = remaining.min(hbs - (self.tail_input_fill % hbs));

            // Sum head and tail
            let (sb, se) = (processed, processed + processing);
            if !self.tail_precalculated0.is_empty() {
                let mut p = self.precalculated_pos;
                for i in sb..se {
                    output[i] += self.tail_precalculated0[p];
                    p += 1;
                }
            }
            if !self.tail_precalculated.is_empty() {
                let mut p = self.precalculated_pos;
                for i in sb..se {
                    output[i] += self.tail_precalculated[p];
                    p += 1;
                }
            }
            self.precalculated_pos += processing;

            // Fill input buffer for tail convolution
            let f = self.tail_input_fill;
            self.tail_input[f..f + processing]
                .copy_from_slice(&input[processed..processed + processing]);
            self.tail_input_fill += processing;

            // Convolution: 1st tail block
            if !self.tail_precalculated0.is_empty() && self.tail_input_fill % hbs == 0 {
                let off = self.tail_input_fill - hbs;
                let (inp, out) = (
                    &self.tail_input[off..off + hbs],
                    &mut self.tail_output0[off..off + hbs],
                );
                self.tail0.process(inp, out);
                if self.tail_input_fill == tbs {
                    core::mem::swap(&mut self.tail_precalculated0, &mut self.tail_output0);
                }
            }

            // Convolution: 2nd-Nth tail block
            if !self.tail_precalculated.is_empty()
                && self.tail_input_fill == tbs
                && self.tail_output.len() == tbs
            {
                core::mem::swap(&mut self.tail_precalculated, &mut self.tail_output);
                self.tail.process(&self.tail_input, &mut self.tail_output);
            }

            if self.tail_input_fill == tbs {
                self.tail_input_fill = 0;
                self.precalculated_pos = 0;
            }
            processed += processing;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direct(x: &[f32], h: &[f32]) -> Vec<f32> {
        let mut y = vec![0.0f32; x.len()];
        for n in 0..x.len() {
            let mut acc = 0.0f64;
            for k in 0..h.len().min(n + 1) {
                acc += x[n - k] as f64 * h[k] as f64;
            }
            y[n] = acc as f32;
        }
        y
    }

    #[test]
    fn fft_roundtrip() {
        let mut f = RealFft::new(64);
        let x: Vec<f32> = (0..64).map(|i| ((i * 37 % 11) as f32) - 5.0).collect();
        let mut re = vec![0.0; 33];
        let mut im = vec![0.0; 33];
        f.forward(&x, &mut re, &mut im);
        // DC bin
        let dc: f32 = x.iter().sum();
        assert!((re[0] - dc).abs() < 1e-3);
        let mut y = vec![0.0; 64];
        f.inverse(&re, &im, &mut y);
        for i in 0..64 {
            assert!((x[i] - y[i]).abs() < 1e-4, "{} {} {}", i, x[i], y[i]);
        }
    }

    #[test]
    fn two_stage_matches_direct() {
        let mut seed = 1u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        let h: Vec<f32> = (0..3000)
            .map(|i| rnd() * (-(i as f32) / 800.0).exp())
            .collect();
        let x: Vec<f32> = (0..6400).map(|_| rnd()).collect();
        let mut c = TwoStageConvolver::default();
        assert!(c.init(32, 256, &h));
        let mut y = vec![0.0f32; x.len()];
        for b in 0..x.len() / 32 {
            c.process(&x[b * 32..b * 32 + 32], &mut y[b * 32..b * 32 + 32]);
        }
        let r = direct(&x, &h);
        let mut maxe = 0.0f32;
        for i in 0..x.len() {
            maxe = maxe.max((r[i] - y[i]).abs());
        }
        assert!(maxe < 1e-4, "max err {}", maxe);
    }
}
