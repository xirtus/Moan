// SPDX-License-Identifier: BSD-3-Clause
//! Port of the Speex resampler (speexdsp `resample.c`, Copyright (C) 2007-2008 Jean-Marc Valin,
//! Copyright (C) 2008 Thorvald Natvig, BSD-3-Clause) in its float build with the x86 SSE inner
//! products, plus Rack's `dsp::SampleRateConverter` wrapper around it.
//!
//! Only the single-precision kernels (quality 0..=8, Rack's default is 4) are ported; higher
//! qualities use the same kernels.

use alloc::vec;
use alloc::vec::Vec;

const KAISER12: [f64; 68] = [
    0.99859849, 1.00000000, 0.99859849, 0.99440475, 0.98745105, 0.97779076, 0.96549770, 0.95066529, 0.93340547, 0.91384741, 0.89213598, 0.86843014, 0.84290116, 0.81573067, 0.78710866, 0.75723148, 0.72629970,
    0.69451601, 0.66208321, 0.62920216, 0.59606986, 0.56287762, 0.52980938, 0.49704014, 0.46473455, 0.43304576, 0.40211431, 0.37206735, 0.34301800, 0.31506490, 0.28829195, 0.26276832, 0.23854851, 0.21567274,
    0.19416736, 0.17404546, 0.15530766, 0.13794294, 0.12192957, 0.10723616, 0.09382272, 0.08164178, 0.07063950, 0.06075685, 0.05193064, 0.04409466, 0.03718069, 0.03111947, 0.02584161, 0.02127838, 0.01736250,
    0.01402878, 0.01121463, 0.00886058, 0.00691064, 0.00531256, 0.00401805, 0.00298291, 0.00216702, 0.00153438, 0.00105297, 0.00069463, 0.00043489, 0.00025272, 0.00013031, 0.0000527734, 0.00001000, 0.00000000,
];
const KAISER10: [f64; 36] = [
    0.99537781, 1.00000000, 0.99537781, 0.98162644, 0.95908712, 0.92831446, 0.89005583, 0.84522401, 0.79486424, 0.74011713, 0.68217934, 0.62226347, 0.56155915, 0.50119680, 0.44221549, 0.38553619, 0.33194107,
    0.28205962, 0.23636152, 0.19515633, 0.15859932, 0.12670280, 0.09935205, 0.07632451, 0.05731132, 0.04193980, 0.02979584, 0.02044510, 0.01345224, 0.00839739, 0.00488951, 0.00257636, 0.00115101, 0.00035515,
    0.00000000, 0.00000000,
];
const KAISER8: [f64; 36] = [
    0.99635258, 1.00000000, 0.99635258, 0.98548012, 0.96759014, 0.94302200, 0.91223751, 0.87580811, 0.83439927, 0.78875245, 0.73966538, 0.68797126, 0.63451750, 0.58014482, 0.52566725, 0.47185369, 0.41941150,
    0.36897272, 0.32108304, 0.27619388, 0.23465776, 0.19672670, 0.16255380, 0.13219758, 0.10562887, 0.08273982, 0.06335451, 0.04724088, 0.03412321, 0.02369490, 0.01563093, 0.00959968, 0.00527363, 0.00233883,
    0.00050000, 0.00000000,
];
const KAISER6: [f64; 36] = [
    0.99733006, 1.00000000, 0.99733006, 0.98935595, 0.97618418, 0.95799003, 0.93501423, 0.90755855, 0.87598009, 0.84068475, 0.80211977, 0.76076565, 0.71712752, 0.67172623, 0.62508937, 0.57774224, 0.53019925,
    0.48295561, 0.43647969, 0.39120616, 0.34752997, 0.30580127, 0.26632152, 0.22934058, 0.19505503, 0.16360756, 0.13508755, 0.10953262, 0.08693120, 0.06722600, 0.05031820, 0.03607231, 0.02432151, 0.01487334,
    0.00752000, 0.00000000,
];

struct FuncDef {
    table: &'static [f64],
    oversample: i32,
}

struct QualityMapping {
    base_length: u32,
    oversample: u32,
    downsample_bandwidth: f32,
    upsample_bandwidth: f32,
    window: FuncDef,
}

const fn qm(base_length: u32, oversample: u32, down: f32, up: f32, table: &'static [f64], fo: i32) -> QualityMapping {
    QualityMapping { base_length, oversample, downsample_bandwidth: down, upsample_bandwidth: up, window: FuncDef { table, oversample: fo } }
}

static QUALITY_MAP: [QualityMapping; 11] = [
    qm(8, 4, 0.830, 0.860, &KAISER6, 32),
    qm(16, 4, 0.850, 0.880, &KAISER6, 32),
    qm(32, 4, 0.882, 0.910, &KAISER6, 32),
    qm(48, 8, 0.895, 0.917, &KAISER8, 32),
    qm(64, 8, 0.921, 0.940, &KAISER8, 32),
    qm(80, 16, 0.922, 0.940, &KAISER10, 32),
    qm(96, 16, 0.940, 0.945, &KAISER10, 32),
    qm(128, 16, 0.950, 0.950, &KAISER10, 32),
    qm(160, 16, 0.960, 0.960, &KAISER10, 32),
    qm(192, 32, 0.968, 0.968, &KAISER12, 64),
    qm(256, 32, 0.975, 0.975, &KAISER12, 64),
];

fn compute_func(x: f32, func: &FuncDef) -> f64 {
    let y = x * func.oversample as f32;
    let ind = libm::floor(y as f64) as i32;
    let frac = (y - ind as f32) as f64;
    let mut interp = [0.0f64; 4];
    interp[3] = -0.1666666667 * frac + 0.1666666667 * (frac * frac * frac);
    interp[2] = frac + 0.5 * (frac * frac) - 0.5 * (frac * frac * frac);
    interp[0] = -0.3333333333 * frac + 0.5 * (frac * frac) - 0.1666666667 * (frac * frac * frac);
    interp[1] = 1.0 - interp[3] - interp[2] - interp[0];
    let t = func.table;
    let i = ind as usize;
    interp[0] * t[i] + interp[1] * t[i + 1] + interp[2] * t[i + 2] + interp[3] * t[i + 3]
}

fn sinc(cutoff: f32, x: f32, n: i32, func: &FuncDef) -> f32 {
    let xx = x * cutoff;
    let ax = libm::fabs(x as f64);
    if ax < 1e-6 {
        cutoff
    } else if ax > 0.5 * n as f64 {
        0.0
    } else {
        let pxx = core::f64::consts::PI * xx as f64;
        (cutoff as f64 * libm::sin(pxx) / pxx * compute_func(libm::fabs(2.0 * x as f64 / n as f64) as f32, func)) as f32
    }
}

fn cubic_coef(frac: f32) -> [f32; 4] {
    let mut interp = [0.0f32; 4];
    interp[0] = -0.16667 * frac + 0.16667 * frac * frac * frac;
    interp[1] = frac + 0.5 * frac * frac - 0.5 * frac * frac * frac;
    interp[3] = -0.33333 * frac + 0.5 * frac * frac - 0.16667 * frac * frac * frac;
    interp[2] = (1.0 - interp[0] as f64 - interp[1] as f64 - interp[3] as f64) as f32;
    interp
}

/// SSE `inner_product_single` (4 lanes, two adds per 8 taps, then (l0+l2)+(l1+l3)).
#[inline]
fn inner_product_single(a: &[f32], b: &[f32], len: usize) -> f32 {
    let mut s = [0.0f32; 4];
    let mut i = 0;
    while i < len {
        for k in 0..4 {
            s[k] += a[i + k] * b[i + k];
        }
        for k in 0..4 {
            s[k] += a[i + 4 + k] * b[i + 4 + k];
        }
        i += 8;
    }
    (s[0] + s[2]) + (s[1] + s[3])
}

/// SSE `interpolate_product_single`.
#[inline]
fn interpolate_product_single(a: &[f32], b: &[f32], b0: usize, len: usize, oversample: usize, frac: &[f32; 4]) -> f32 {
    let mut s = [0.0f32; 4];
    let mut i = 0;
    while i < len {
        let o = b0 + i * oversample;
        for k in 0..4 {
            s[k] += a[i] * b[o + k];
        }
        let o = b0 + (i + 1) * oversample;
        for k in 0..4 {
            s[k] += a[i + 1] * b[o + k];
        }
        i += 2;
    }
    for k in 0..4 {
        s[k] *= frac[k];
    }
    (s[0] + s[2]) + (s[1] + s[3])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kernel {
    Direct,
    Interpolate,
}

pub struct SpeexResampler {
    in_rate: u32,
    out_rate: u32,
    num_rate: u32,
    den_rate: u32,
    quality: i32,
    nb_channels: u32,
    filt_len: u32,
    mem_alloc_size: u32,
    buffer_size: u32,
    int_advance: i32,
    frac_advance: i32,
    cutoff: f32,
    oversample: u32,
    initialised: bool,
    started: bool,
    last_sample: Vec<i32>,
    samp_frac_num: Vec<u32>,
    magic_samples: Vec<u32>,
    mem: Vec<f32>,
    sinc_table: Vec<f32>,
    kernel: Kernel,
    in_stride: usize,
    out_stride: usize,
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a;
        a = b;
        b = t % b;
    }
    a
}

fn multiply_frac(value: u32, num: u32, den: u32) -> Option<u32> {
    let major = value / den;
    let remain = value % den;
    if remain > u32::MAX / num || major > u32::MAX / num || major * num > u32::MAX - remain * num / den {
        return None;
    }
    Some(remain * num / den + major * num)
}

impl SpeexResampler {
    pub fn new(nb_channels: u32, in_rate: u32, out_rate: u32, quality: i32) -> Self {
        let n = nb_channels as usize;
        let mut st = SpeexResampler {
            in_rate: 0,
            out_rate: 0,
            num_rate: 0,
            den_rate: 0,
            quality: -1,
            nb_channels,
            filt_len: 0,
            mem_alloc_size: 0,
            buffer_size: 160,
            int_advance: 0,
            frac_advance: 0,
            cutoff: 1.0,
            oversample: 0,
            initialised: false,
            started: false,
            last_sample: vec![0; n],
            samp_frac_num: vec![0; n],
            magic_samples: vec![0; n],
            mem: Vec::new(),
            sinc_table: Vec::new(),
            kernel: Kernel::Direct,
            in_stride: 1,
            out_stride: 1,
        };
        st.set_quality(quality.clamp(0, 10));
        st.set_rate_frac(in_rate, out_rate, in_rate, out_rate);
        st.update_filter();
        st.initialised = true;
        st
    }

    pub fn set_quality(&mut self, q: i32) {
        if self.quality == q {
            return;
        }
        self.quality = q;
        if self.initialised {
            self.update_filter();
        }
    }

    pub fn set_rate_frac(&mut self, ratio_num: u32, ratio_den: u32, in_rate: u32, out_rate: u32) {
        if self.in_rate == in_rate && self.out_rate == out_rate && self.num_rate == ratio_num && self.den_rate == ratio_den {
            return;
        }
        let old_den = self.den_rate;
        self.in_rate = in_rate;
        self.out_rate = out_rate;
        self.num_rate = ratio_num;
        self.den_rate = ratio_den;
        let fact = gcd(self.num_rate, self.den_rate);
        self.num_rate /= fact;
        self.den_rate /= fact;
        if old_den > 0 {
            for i in 0..self.nb_channels as usize {
                match multiply_frac(self.samp_frac_num[i], self.den_rate, old_den) {
                    Some(v) => self.samp_frac_num[i] = v,
                    None => return,
                }
                if self.samp_frac_num[i] >= self.den_rate {
                    self.samp_frac_num[i] = self.den_rate - 1;
                }
            }
        }
        if self.initialised {
            self.update_filter();
        }
    }

    pub fn set_input_stride(&mut self, s: usize) {
        self.in_stride = s;
    }
    pub fn set_output_stride(&mut self, s: usize) {
        self.out_stride = s;
    }

    fn update_filter(&mut self) {
        let old_length = self.filt_len;
        let old_alloc_size = self.mem_alloc_size;
        let q = &QUALITY_MAP[self.quality as usize];
        self.int_advance = (self.num_rate / self.den_rate) as i32;
        self.frac_advance = (self.num_rate % self.den_rate) as i32;
        self.oversample = q.oversample;
        self.filt_len = q.base_length;
        if self.num_rate > self.den_rate {
            self.cutoff = q.downsample_bandwidth * self.den_rate as f32 / self.num_rate as f32;
            match multiply_frac(self.filt_len, self.num_rate, self.den_rate) {
                Some(v) => self.filt_len = v,
                None => {
                    self.filt_len = old_length;
                    return;
                }
            }
            self.filt_len = ((self.filt_len - 1) & !0x7) + 8;
            for k in [2, 4, 8, 16] {
                if k * self.den_rate < self.num_rate {
                    self.oversample >>= 1;
                }
            }
            if self.oversample < 1 {
                self.oversample = 1;
            }
        } else {
            self.cutoff = q.upsample_bandwidth;
        }
        let use_direct = self.filt_len * self.den_rate <= self.filt_len * self.oversample + 8;
        let min_len = if use_direct { self.filt_len * self.den_rate } else { self.filt_len * self.oversample + 8 } as usize;
        if self.sinc_table.len() < min_len {
            self.sinc_table.resize(min_len, 0.0);
        }
        let n = self.filt_len as i32;
        if use_direct {
            for i in 0..self.den_rate {
                for j in 0..n {
                    let x = (j - n / 2 + 1) as f32 - (i as f32) / self.den_rate as f32;
                    self.sinc_table[(i * self.filt_len) as usize + j as usize] = sinc(self.cutoff, x, n, &q.window);
                }
            }
            self.kernel = Kernel::Direct;
        } else {
            let ov = self.oversample as i32;
            for i in -4..(ov * n + 4) {
                let x = i as f32 / ov as f32 - (self.filt_len / 2) as f32;
                self.sinc_table[(i + 4) as usize] = sinc(self.cutoff, x, n, &q.window);
            }
            self.kernel = Kernel::Interpolate;
        }

        let min_alloc_size = self.filt_len - 1 + self.buffer_size;
        if min_alloc_size > self.mem_alloc_size {
            // realloc keeps the old contents at the start of the block
            self.mem.resize((self.nb_channels * min_alloc_size) as usize, 0.0);
            self.mem_alloc_size = min_alloc_size;
        }
        let nb = self.nb_channels as usize;
        let mas = self.mem_alloc_size as usize;
        if !self.started {
            self.mem.iter_mut().for_each(|x| *x = 0.0);
        } else if self.filt_len > old_length {
            for i in (0..nb).rev() {
                let start = i * mas;
                let mut magic = self.magic_samples[i];
                let olen = old_length + 2 * magic;
                let mut j = old_length - 1 + magic;
                while j > 0 {
                    j -= 1;
                    self.mem[start + (j + magic) as usize] = self.mem[i * old_alloc_size as usize + j as usize];
                }
                for j in 0..magic {
                    self.mem[start + j as usize] = 0.0;
                }
                self.magic_samples[i] = 0;
                if self.filt_len > olen {
                    let mut j = 0;
                    while j < olen - 1 {
                        self.mem[start + (self.filt_len - 2 - j) as usize] = self.mem[start + (olen - 2 - j) as usize];
                        j += 1;
                    }
                    while j < self.filt_len - 1 {
                        self.mem[start + (self.filt_len - 2 - j) as usize] = 0.0;
                        j += 1;
                    }
                    self.last_sample[i] += ((self.filt_len - olen) / 2) as i32;
                } else {
                    magic = (olen - self.filt_len) / 2;
                    for j in 0..(self.filt_len - 1 + magic) as usize {
                        self.mem[start + j] = self.mem[start + j + magic as usize];
                    }
                    self.magic_samples[i] = magic;
                }
            }
        } else if self.filt_len < old_length {
            for i in 0..nb {
                let old_magic = self.magic_samples[i];
                self.magic_samples[i] = (old_length - self.filt_len) / 2;
                let m = self.magic_samples[i] as usize;
                for j in 0..(self.filt_len - 1 + self.magic_samples[i] + old_magic) as usize {
                    self.mem[i * mas + j] = self.mem[i * mas + j + m];
                }
                self.magic_samples[i] += old_magic;
            }
        }
    }

    /// The kernel: reads `mem[mem0..]`, writes `out[out0 + k*out_stride]`. Returns samples out.
    fn run_kernel(&mut self, ch: usize, mem0: usize, in_len: u32, out: &mut [f32], out0: usize, out_len: u32) -> u32 {
        let n = self.filt_len as usize;
        let mut out_sample = 0u32;
        let mut last_sample = self.last_sample[ch];
        let mut samp_frac_num = self.samp_frac_num[ch];
        let (int_advance, frac_advance, den_rate) = (self.int_advance, self.frac_advance as u32, self.den_rate);
        while !(last_sample >= in_len as i32 || out_sample >= out_len) {
            let iptr = &self.mem[mem0 + last_sample as usize..];
            let sum = match self.kernel {
                Kernel::Direct => {
                    let s0 = (samp_frac_num as usize) * n;
                    inner_product_single(&self.sinc_table[s0..], iptr, n)
                }
                Kernel::Interpolate => {
                    let ov = self.oversample;
                    let offset = (samp_frac_num * ov / den_rate) as usize;
                    let frac = ((samp_frac_num * ov) % den_rate) as f32 / den_rate as f32;
                    let interp = cubic_coef(frac);
                    let b0 = ov as usize + 4 - offset - 2;
                    interpolate_product_single(iptr, &self.sinc_table, b0, n, ov as usize, &interp)
                }
            };
            out[out0 + self.out_stride * out_sample as usize] = sum;
            out_sample += 1;
            last_sample += int_advance;
            samp_frac_num += frac_advance;
            if samp_frac_num >= den_rate {
                samp_frac_num -= den_rate;
                last_sample += 1;
            }
        }
        self.last_sample[ch] = last_sample;
        self.samp_frac_num[ch] = samp_frac_num;
        out_sample
    }

    fn process_native(&mut self, ch: usize, in_len: &mut u32, out: &mut [f32], out0: usize, out_len: &mut u32) {
        let n = self.filt_len as usize;
        let mem0 = ch * self.mem_alloc_size as usize;
        self.started = true;
        let out_sample = self.run_kernel(ch, mem0, *in_len, out, out0, *out_len);
        if self.last_sample[ch] < *in_len as i32 {
            *in_len = self.last_sample[ch] as u32;
        }
        *out_len = out_sample;
        self.last_sample[ch] -= *in_len as i32;
        let ilen = *in_len as usize;
        for j in 0..n.saturating_sub(1) {
            self.mem[mem0 + j] = self.mem[mem0 + j + ilen];
        }
    }

    fn magic(&mut self, ch: usize, out: &mut [f32], out0: &mut usize, out_len: u32) -> u32 {
        let mut tmp_in_len = self.magic_samples[ch];
        let mem0 = ch * self.mem_alloc_size as usize;
        let n = self.filt_len as usize;
        let mut ol = out_len;
        self.process_native(ch, &mut tmp_in_len, out, *out0, &mut ol);
        self.magic_samples[ch] -= tmp_in_len;
        if self.magic_samples[ch] != 0 {
            for i in 0..self.magic_samples[ch] as usize {
                self.mem[mem0 + n - 1 + i] = self.mem[mem0 + n - 1 + i + tmp_in_len as usize];
            }
        }
        *out0 += ol as usize * self.out_stride;
        ol
    }

    /// `speex_resampler_process_float(st, channel, in + in0, &in_len, out + out0, &out_len)`.
    pub fn process_float(&mut self, ch: usize, input: &[f32], in0: usize, in_len: &mut u32, out: &mut [f32], out0: usize, out_len: &mut u32) {
        let mut ilen = *in_len;
        let mut olen = *out_len;
        let mem0 = ch * self.mem_alloc_size as usize;
        let filt_offs = self.filt_len as usize - 1;
        let xlen = self.mem_alloc_size - filt_offs as u32;
        let istride = self.in_stride;
        let mut out_pos = out0;
        let mut in_pos = in0;
        if self.magic_samples[ch] != 0 {
            olen -= self.magic(ch, out, &mut out_pos, olen);
        }
        if self.magic_samples[ch] == 0 {
            while ilen != 0 && olen != 0 {
                let mut ichunk = ilen.min(xlen);
                let mut ochunk = olen;
                for j in 0..ichunk as usize {
                    self.mem[mem0 + j + filt_offs] = input[in_pos + j * istride];
                }
                self.process_native(ch, &mut ichunk, out, out_pos, &mut ochunk);
                ilen -= ichunk;
                olen -= ochunk;
                out_pos += ochunk as usize * self.out_stride;
                in_pos += ichunk as usize * istride;
            }
        }
        *in_len -= ilen;
        *out_len -= olen;
    }
}

/// Rack `dsp::SampleRateConverter<MAX_CHANNELS>` (speex, quality 4 by default).
pub struct SampleRateConverter {
    st: Option<SpeexResampler>,
    max_channels: usize,
    channels: usize,
    quality: i32,
    in_rate: i32,
    out_rate: i32,
}

impl SampleRateConverter {
    pub fn new(max_channels: usize) -> Self {
        let mut s = SampleRateConverter { st: None, max_channels, channels: max_channels, quality: 4, in_rate: 44100, out_rate: 44100 };
        s.refresh_state();
        s
    }
    pub fn set_channels(&mut self, channels: usize) {
        if channels == self.channels {
            return;
        }
        self.channels = channels;
        self.refresh_state();
    }
    pub fn set_quality(&mut self, q: i32) {
        if q == self.quality {
            return;
        }
        self.quality = q;
        self.refresh_state();
    }
    pub fn set_rates(&mut self, in_rate: i32, out_rate: i32) {
        if in_rate == self.in_rate && out_rate == self.out_rate {
            return;
        }
        self.in_rate = in_rate;
        self.out_rate = out_rate;
        self.refresh_state();
    }
    fn refresh_state(&mut self) {
        self.st = None;
        if self.channels > 0 && self.in_rate != self.out_rate {
            self.st = Some(SpeexResampler::new(self.channels as u32, self.in_rate as u32, self.out_rate as u32, self.quality));
        }
    }
    /// Interleaved buffers with stride `max_channels`. Returns (in frames used, out frames made).
    pub fn process(&mut self, input: &[f32], in_frames: usize, out: &mut [f32], out_frames: usize) -> (usize, usize) {
        let stride = self.max_channels;
        if let Some(st) = self.st.as_mut() {
            st.set_input_stride(stride);
            st.set_output_stride(stride);
            let (mut il, mut ol) = (0u32, 0u32);
            for c in 0..self.channels {
                il = in_frames as u32;
                ol = out_frames as u32;
                st.process_float(c, input, c, &mut il, out, c, &mut ol);
            }
            (il as usize, ol as usize)
        } else {
            let frames = in_frames.min(out_frames);
            for i in 0..frames {
                for c in 0..self.channels {
                    out[stride * i + c] = input[stride * i + c];
                }
            }
            (frames, frames)
        }
    }
    /// Frame-array convenience: `in`/`out` are arrays of `[f32; N]` frames with N == max_channels.
    pub fn process_frames<const N: usize>(&mut self, input: &[[f32; N]], out: &mut [[f32; N]]) -> (usize, usize) {
        debug_assert_eq!(N, self.max_channels);
        let inf = input.as_flattened();
        let (il, ol) = (input.len(), out.len());
        let outf = out.as_flattened_mut();
        self.process(inf, il, outf, ol)
    }
}
