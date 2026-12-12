// SPDX-License-Identifier: MIT
//! Plaits physical models (Copyright 2016 Emilie Gillet, MIT): delay line,
//! Karplus-style string with dispersion/curved bridge, modal resonator, and their voices.

use alloc::vec;
use alloc::vec::Vec;

use crate::lumen::plaits::noise::dust;
use crate::lumen::plaits::resources::{LUT_STIFFNESS, LUT_SVF_SHIFT};
use crate::lumen::plaits::SAMPLE_RATE;
use crate::lumen::stmlib::*;

// ---------------------------------------------------------------------------------------------

pub struct DelayLine<const N: usize> {
    line: Vec<f32>,
    write_ptr: usize,
}

impl<const N: usize> Default for DelayLine<N> {
    fn default() -> Self {
        Self { line: vec![0.0; N], write_ptr: 0 }
    }
}

impl<const N: usize> DelayLine<N> {
    pub fn reset(&mut self) {
        self.line.iter_mut().for_each(|x| *x = 0.0);
        self.write_ptr = 0;
    }
    #[inline]
    pub fn write(&mut self, sample: f32) {
        self.line[self.write_ptr] = sample;
        self.write_ptr = (self.write_ptr + N - 1) % N;
    }
    /// `Allpass(sample, size_t delay, coefficient)`: the float delay is truncated.
    #[inline]
    pub fn allpass(&mut self, sample: f32, delay: f32, coefficient: f32) -> f32 {
        let read = self.line[(self.write_ptr + delay as usize) % N];
        let write = sample + coefficient * read;
        self.write(write);
        -write * coefficient + read
    }
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let (di, df) = integral_fractional(delay);
        let base = self.write_ptr.wrapping_add(di as usize);
        let a = self.line[base % N];
        let b = self.line[base.wrapping_add(1) % N];
        a + (b - a) * df
    }
    #[inline]
    pub fn read_hermite(&self, delay: f32) -> f32 {
        let (di, df) = integral_fractional(delay);
        let t = (self.write_ptr as i32).wrapping_add(di).wrapping_add(N as i32);
        let at = |k: i32| self.line[(t.wrapping_add(k) as i64 as u64 as usize) % N];
        let xm1 = at(-1);
        let x0 = at(0);
        let x1 = at(1);
        let x2 = at(2);
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        let f = df;
        (((a * f) - b_neg) * f + c) * f + x0
    }
}

// ---------------------------------------------------------------------------------------------

const DELAY_LINE_SIZE: usize = 1024;

#[derive(Default)]
pub struct KString {
    string: DelayLine<DELAY_LINE_SIZE>,
    stretch: DelayLine<{ DELAY_LINE_SIZE / 4 }>,
    iir_damping_filter: Svf,
    dc_blocker: DcBlocker,
    delay: f32,
    dispersion_noise: f32,
    curved_bridge: f32,
    src_phase: f32,
    out_sample: [f32; 2],
}

impl KString {
    pub fn init(&mut self) {
        self.delay = 100.0;
        self.reset();
    }
    pub fn reset(&mut self) {
        self.string.reset();
        self.stretch.reset();
        self.iir_damping_filter.init();
        self.dc_blocker.init(1.0 - 20.0 / SAMPLE_RATE);
        self.dispersion_noise = 0.0;
        self.curved_bridge = 0.0;
        self.out_sample = [0.0; 2];
        self.src_phase = 0.0;
    }
    pub fn process(&mut self, f0: f32, non_linearity_amount: f32, brightness: f32, damping: f32, input: &[f32], out: &mut [f32]) {
        if non_linearity_amount <= 0.0 {
            self.process_internal(false, f0, -non_linearity_amount, brightness, damping, input, out);
        } else {
            self.process_internal(true, f0, non_linearity_amount, brightness, damping, input, out);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn process_internal(&mut self, dispersion: bool, f0: f32, nl: f32, mut brightness: f32, damping: f32, input: &[f32], out: &mut [f32]) {
        let delay = constrain(1.0 / f0, 4.0, DELAY_LINE_SIZE as f32 - 4.0);
        let mut src_ratio = delay * f0;
        if src_ratio >= 0.9999 {
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }
        let mut damping_cutoff = (12.0 + damping * damping * 60.0 + brightness * 24.0).min(84.0);
        let mut damping_f = (f0 * semitones_to_ratio(damping_cutoff)).min(0.499);
        if damping >= 0.95 {
            let to_infinite = 20.0 * (damping - 0.95);
            brightness += to_infinite * (1.0 - brightness);
            damping_f += to_infinite * (0.4999 - damping_f);
            damping_cutoff += to_infinite * (128.0 - damping_cutoff);
        }
        self.iir_damping_filter.set_f_q(FreqApprox::Fast, damping_f, 0.5);
        let damping_compensation = interpolate(&LUT_SVF_SHIFT, damping_cutoff, 1.0);
        let mut delay_modulation = ParameterInterpolator::new(self.delay, delay * damping_compensation, out.len());
        let stretch_point = nl * (2.0 - nl) * 0.225;
        let stretch_correction = constrain((160.0 / SAMPLE_RATE) * delay, 1.0, 2.1);
        let noise_amount_sqrt = if nl > 0.75 { 4.0 * (nl - 0.75) } else { 0.0 };
        let noise_amount = noise_amount_sqrt * noise_amount_sqrt * 0.1;
        let noise_filter = 0.06 + 0.94 * brightness * brightness;
        let bridge_curving_sqrt = nl;
        let bridge_curving = bridge_curving_sqrt * bridge_curving_sqrt * 0.01;
        let ap_gain = -0.618 * nl / (0.15 + nl.abs());
        for (o, &x) in out.iter_mut().zip(input) {
            self.src_phase += src_ratio;
            if self.src_phase > 1.0 {
                self.src_phase -= 1.0;
                let mut delay = delay_modulation.next();
                let mut s;
                if dispersion {
                    let noise = Random::get_float() - 0.5;
                    one_pole(&mut self.dispersion_noise, noise, noise_filter);
                    delay *= 1.0 + self.dispersion_noise * noise_amount;
                } else {
                    delay *= 1.0 - self.curved_bridge * bridge_curving;
                }
                if dispersion {
                    let ap_delay = delay * stretch_point;
                    let main_delay = delay - ap_delay * (0.408 - stretch_point * 0.308) * stretch_correction;
                    if ap_delay >= 4.0 && main_delay >= 4.0 {
                        s = self.string.read(main_delay);
                        s = self.stretch.allpass(s, ap_delay, ap_gain);
                    } else {
                        s = self.string.read_hermite(delay);
                    }
                } else {
                    s = self.string.read_hermite(delay);
                }
                if !dispersion {
                    let value = s.abs() - 0.025;
                    let sign = if s > 0.0 { 1.0 } else { -1.5 };
                    self.curved_bridge = (value.abs() + value) * sign;
                }
                s += x;
                s = constrain(s, -20.0, 20.0);
                let mut b = [s];
                self.dc_blocker.process(&mut b);
                s = self.iir_damping_filter.process(FilterMode::LowPass, b[0]);
                self.string.write(s);
                self.out_sample[1] = self.out_sample[0];
                self.out_sample[0] = s;
            }
            *o += crossfade(self.out_sample[1], self.out_sample[0], self.src_phase);
        }
        delay_modulation.done(&mut self.delay);
    }
}

#[derive(Default)]
pub struct StringVoice {
    excitation_filter: Svf,
    string: KString,
    remaining_noise_samples: usize,
}

impl StringVoice {
    pub fn init(&mut self) {
        self.excitation_filter.init();
        self.string.init();
        self.remaining_noise_samples = 0;
    }
    pub fn reset(&mut self) {
        self.string.reset();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, structure: f32, mut brightness: f32, mut damping: f32, temp: &mut [f32], out: &mut [f32], aux: &mut [f32]) {
        let size = out.len();
        let density = brightness * brightness;
        brightness += 0.25 * accent * (1.0 - brightness);
        damping += 0.25 * accent * (1.0 - damping);
        if trigger || sustain {
            let range = 72.0;
            let f = 4.0 * f0;
            let cutoff = (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * range)).min(0.499);
            let q = if sustain { 1.0 } else { 0.5 };
            self.remaining_noise_samples = (1.0 / f0) as usize;
            self.excitation_filter.set_f_q(FreqApprox::Dirty, cutoff, q);
        }
        if sustain {
            let dust_f = 0.00005 + 0.99995 * density * density;
            for t in temp.iter_mut() {
                *t = dust(dust_f) * (8.0 - dust_f * 6.0) * accent;
            }
        } else if self.remaining_noise_samples != 0 {
            let noise_samples = self.remaining_noise_samples.min(size);
            self.remaining_noise_samples -= noise_samples;
            for (i, t) in temp.iter_mut().enumerate() {
                *t = if i < noise_samples { 2.0 * Random::get_float() - 1.0 } else { 0.0 };
            }
        } else {
            temp.iter_mut().for_each(|x| *x = 0.0);
        }
        self.excitation_filter.process_in_place(FilterMode::LowPass, temp);
        for i in 0..size {
            aux[i] += temp[i];
        }
        let non_linearity = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.35135
        } else {
            0.0
        };
        self.string.process(f0, non_linearity, brightness, damping, temp, out);
    }
}

// ---------------------------------------------------------------------------------------------

pub const MAX_NUM_MODES: usize = 24;
const MODE_BATCH_SIZE: usize = 4;

#[derive(Clone, Copy)]
pub struct ResonatorSvf<const B: usize> {
    state_1: [f32; B],
    state_2: [f32; B],
}

impl<const B: usize> Default for ResonatorSvf<B> {
    fn default() -> Self {
        Self { state_1: [0.0; B], state_2: [0.0; B] }
    }
}

impl<const B: usize> ResonatorSvf<B> {
    pub fn init(&mut self) {
        self.state_1 = [0.0; B];
        self.state_2 = [0.0; B];
    }
    /// `Process<mode, add>`; `mode` is low-pass when `lp`, band-pass otherwise.
    #[allow(clippy::too_many_arguments)]
    pub fn process(&mut self, lp: bool, add: bool, f: &[f32; B], q: &[f32; B], gain: &[f32; B], input: &[f32], out: &mut [f32]) {
        let mut g = [0.0f32; B];
        let mut r_plus_g = [0.0f32; B];
        let mut h = [0.0f32; B];
        let mut s1 = self.state_1;
        let mut s2 = self.state_2;
        for i in 0..B {
            g[i] = svf_tan(FreqApprox::Fast, f[i]);
            let r = 1.0 / q[i];
            h[i] = 1.0 / (1.0 + r * g[i] + g[i] * g[i]);
            r_plus_g[i] = r + g[i];
        }
        for (o, &s_in) in out.iter_mut().zip(input) {
            let mut s_out = 0.0f32;
            for i in 0..B {
                let hp = (s_in - r_plus_g[i] * s1[i] - s2[i]) * h[i];
                let bp = g[i] * hp + s1[i];
                s1[i] = g[i] * hp + bp;
                let lpv = g[i] * bp + s2[i];
                s2[i] = g[i] * bp + lpv;
                s_out += gain[i] * if lp { lpv } else { bp };
            }
            if add {
                *o += s_out;
            } else {
                *o = s_out;
            }
        }
        self.state_1 = s1;
        self.state_2 = s2;
    }
}

#[derive(Default)]
pub struct Resonator {
    resolution: usize,
    mode_amplitude: [f32; MAX_NUM_MODES],
    mode_filters: [ResonatorSvf<MODE_BATCH_SIZE>; MAX_NUM_MODES / MODE_BATCH_SIZE],
}

fn nth_harmonic_compensation(n: i32, mut stiffness: f32) -> f32 {
    let mut stretch_factor = 1.0f32;
    for _ in 0..(n - 1) {
        stretch_factor += stiffness;
        if stiffness < 0.0 {
            stiffness *= 0.93;
        } else {
            stiffness *= 0.98;
        }
    }
    1.0 / stretch_factor
}

impl Resonator {
    pub fn init(&mut self, position: f32, resolution: usize) {
        self.resolution = resolution.min(MAX_NUM_MODES);
        let mut amplitudes = CosineOscillator::default();
        amplitudes.init_approximate(position);
        for i in 0..resolution {
            self.mode_amplitude[i] = amplitudes.next() * 0.25;
        }
        for f in self.mode_filters.iter_mut() {
            f.init();
        }
    }
    pub fn process(&mut self, mut f0: f32, structure: f32, mut brightness: f32, damping: f32, input: &[f32], out: &mut [f32]) {
        let mut stiffness = interpolate(&LUT_STIFFNESS, structure, 64.0);
        f0 *= nth_harmonic_compensation(3, stiffness);
        let mut harmonic = f0;
        let mut stretch_factor = 1.0f32;
        let q_sqrt = semitones_to_ratio(damping * 79.7);
        let mut q = 500.0 * q_sqrt * q_sqrt;
        brightness *= 1.0 - structure * 0.3;
        brightness *= 1.0 - damping * 0.3;
        let q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let mut mode_q = [0.0f32; MODE_BATCH_SIZE];
        let mut mode_f = [0.0f32; MODE_BATCH_SIZE];
        let mut mode_a = [0.0f32; MODE_BATCH_SIZE];
        let mut batch_counter = 0;
        let mut batch = 0;
        for i in 0..self.resolution {
            let mode_frequency = (harmonic * stretch_factor).min_c(0.499);
            let mode_attenuation = 1.0 - mode_frequency * 2.0;
            mode_f[batch_counter] = mode_frequency;
            mode_q[batch_counter] = 1.0 + mode_frequency * q;
            mode_a[batch_counter] = self.mode_amplitude[i] * mode_attenuation;
            batch_counter += 1;
            if batch_counter == MODE_BATCH_SIZE {
                batch_counter = 0;
                self.mode_filters[batch].process(false, true, &mode_f, &mode_q, &mode_a, input, out);
                batch += 1;
            }
            stretch_factor += stiffness;
            if stiffness < 0.0 {
                stiffness *= 0.93;
            } else {
                stiffness *= 0.98;
            }
            harmonic += f0;
            q *= q_loss;
        }
    }
}

/// `if (x >= lim) x = lim;` (keeps NaN, unlike `f32::min`).
trait MinC {
    fn min_c(self, lim: f32) -> f32;
}
impl MinC for f32 {
    #[inline]
    fn min_c(self, lim: f32) -> f32 {
        if self >= lim { lim } else { self }
    }
}

#[derive(Default)]
pub struct ModalVoice {
    excitation_filter: ResonatorSvf<1>,
    resonator: Resonator,
}

impl ModalVoice {
    pub fn init(&mut self) {
        self.excitation_filter.init();
        self.resonator.init(0.015, MAX_NUM_MODES);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, sustain: bool, trigger: bool, accent: f32, f0: f32, structure: f32, mut brightness: f32, mut damping: f32, temp: &mut [f32], out: &mut [f32], aux: &mut [f32]) {
        let density = brightness * brightness;
        brightness += 0.25 * accent * (1.0 - brightness);
        damping += 0.25 * accent * (1.0 - damping);
        let range = if sustain { 36.0 } else { 60.0 };
        let f = if sustain { 4.0 * f0 } else { 2.0 * f0 };
        let cutoff = (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * range)).min(0.499);
        let q = if sustain { 0.7 } else { 1.5 };
        if sustain {
            let dust_f = 0.00005 + 0.99995 * density * density;
            for t in temp.iter_mut() {
                *t = dust(dust_f) * (4.0 - dust_f * 3.0) * accent;
            }
        } else {
            temp.iter_mut().for_each(|x| *x = 0.0);
            if trigger {
                let attenuation = 1.0 - damping * 0.5;
                let amplitude = (0.12 + 0.08 * accent) * attenuation;
                temp[0] = amplitude * semitones_to_ratio(cutoff * cutoff * 24.0) / cutoff;
            }
        }
        let tmp_in: [f32; super::MAX_BLOCK_SIZE] = {
            let mut a = [0.0; super::MAX_BLOCK_SIZE];
            a[..temp.len()].copy_from_slice(temp);
            a
        };
        self.excitation_filter.process(true, false, &[cutoff], &[q], &[1.0], &tmp_in[..temp.len()], temp);
        for i in 0..out.len() {
            aux[i] += temp[i];
        }
        self.resonator.process(f0, structure, brightness, damping, temp, out);
    }
}
