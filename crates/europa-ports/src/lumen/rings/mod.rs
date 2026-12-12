// SPDX-License-Identifier: MIT
//! Rings resonator DSP (Mutable Instruments, MIT, Copyright 2015 Emilie Gillet): modal
//! resonator, sympathetic/inharmonic strings, FM voice, string-and-reverb, and the
//! "Disastrous Peace" string synth with its formant/chorus/ensemble/reverb effects.

pub mod resources;
pub mod fx;
pub mod part;
pub mod string_synth;

use alloc::vec;
use alloc::vec::Vec;

use crate::lumen::plaits::engines::fm::f2u32;
use crate::lumen::plaits::physical::DelayLine;
use crate::lumen::stmlib::*;
use resources::*;

pub const SAMPLE_RATE: f32 = 48000.0;
pub const A3: f32 = 440.0 / SAMPLE_RATE;
pub const MAX_BLOCK_SIZE: usize = 24;
pub const NUM_CHORDS: i32 = 11;

#[derive(Clone, Copy, Default)]
pub struct Patch {
    pub structure: f32,
    pub brightness: f32,
    pub damping: f32,
    pub position: f32,
}

#[derive(Clone, Copy, Default)]
pub struct PerformanceState {
    pub strum: bool,
    pub internal_exciter: bool,
    pub internal_strum: bool,
    pub internal_note: bool,
    pub tonic: f32,
    pub note: f32,
    pub fm: f32,
    pub chord: i32,
}

// ---------------------------------------------------------------- resonator.h

pub const MAX_MODES: usize = 64;

pub struct Resonator {
    frequency: f32,
    structure: f32,
    brightness: f32,
    position: f32,
    previous_position: f32,
    damping: f32,
    resolution: i32,
    f: Vec<Svf>,
}

impl Default for Resonator {
    fn default() -> Self {
        Resonator {
            frequency: 0.0,
            structure: 0.0,
            brightness: 0.0,
            position: 0.0,
            previous_position: 0.0,
            damping: 0.0,
            resolution: 0,
            f: (0..MAX_MODES).map(|_| Svf::default()).collect(),
        }
    }
}

impl Resonator {
    pub fn init(&mut self) {
        for f in self.f.iter_mut() {
            f.init();
        }
        self.frequency = 220.0 / SAMPLE_RATE;
        self.structure = 0.25;
        self.brightness = 0.5;
        self.damping = 0.3;
        self.position = 0.999;
        self.previous_position = 0.0;
        self.set_resolution(MAX_MODES as i32);
    }
    pub fn set_frequency(&mut self, v: f32) {
        self.frequency = v;
    }
    pub fn set_structure(&mut self, v: f32) {
        self.structure = v;
    }
    pub fn set_brightness(&mut self, v: f32) {
        self.brightness = v;
    }
    pub fn set_damping(&mut self, v: f32) {
        self.damping = v;
    }
    pub fn set_position(&mut self, v: f32) {
        self.position = v;
    }
    pub fn set_resolution(&mut self, mut resolution: i32) {
        resolution -= resolution & 1;
        self.resolution = resolution.min(MAX_MODES as i32);
    }

    fn compute_filters(&mut self) -> usize {
        let mut stiffness = interpolate(&LUT_STIFFNESS, self.structure, 256.0);
        let mut harmonic = self.frequency;
        let mut stretch_factor = 1.0f32;
        let mut q = 500.0 * interpolate(&LUT_4_DECADES, self.damping, 256.0);
        let mut brightness_attenuation = 1.0 - self.structure;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        let brightness = self.brightness * (1.0 - 0.2 * brightness_attenuation);
        let mut q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let q_loss_damping_rate = self.structure * (2.0 - self.structure) * 0.1;
        let mut num_modes = 0;
        for i in 0..(MAX_MODES as i32).min(self.resolution).max(0) as usize {
            let mut partial_frequency = harmonic * stretch_factor;
            if partial_frequency >= 0.49 {
                partial_frequency = 0.49;
            } else {
                num_modes = i + 1;
            }
            self.f[i].set_f_q(FreqApprox::Fast, partial_frequency, 1.0 + partial_frequency * q);
            stretch_factor += stiffness;
            if stiffness < 0.0 {
                stiffness *= 0.93;
            } else {
                stiffness *= 0.98;
            }
            q_loss += q_loss_damping_rate * (1.0 - q_loss);
            harmonic += self.frequency;
            q *= q_loss;
        }
        num_modes
    }

    pub fn process(&mut self, input: &[f32], out: &mut [f32], aux: &mut [f32]) {
        let num_modes = self.compute_filters();
        let size = input.len();
        let mut position = ParameterInterpolator::new(self.previous_position, self.position, size);
        for n in 0..size {
            let mut amplitudes = CosineOscillator::default();
            amplitudes.init_approximate(position.next());
            let inp = input[n] * 0.125;
            let mut odd = 0.0f32;
            let mut even = 0.0f32;
            amplitudes.start();
            let mut i = 0;
            while i < num_modes {
                odd += amplitudes.next() * self.f[i].process(FilterMode::BandPass, inp);
                i += 1;
                even += amplitudes.next() * self.f[i].process(FilterMode::BandPass, inp);
                i += 1;
            }
            out[n] = odd;
            aux[n] = even;
        }
        position.done(&mut self.previous_position);
    }
}

// ---------------------------------------------------------------- string.h / string.cc

const DELAY_LINE_SIZE: usize = 2048;

#[derive(Default)]
struct DampingFilter {
    x: f32,
    x_: f32,
    brightness: f32,
    brightness_increment: f32,
    damping: f32,
    damping_increment: f32,
}

impl DampingFilter {
    fn init(&mut self) {
        *self = Self::default();
    }
    fn configure(&mut self, damping: f32, brightness: f32, size: usize) {
        if size == 0 {
            self.damping = damping;
            self.brightness = brightness;
            self.damping_increment = 0.0;
            self.brightness_increment = 0.0;
        } else {
            let step = 1.0 / size as f32;
            self.damping_increment = (damping - self.damping) * step;
            self.brightness_increment = (brightness - self.brightness) * step;
        }
    }
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let h0 = (1.0 + self.brightness) * 0.5;
        let h1 = (1.0 - self.brightness) * 0.25;
        let y = self.damping * (h0 * self.x + h1 * (x + self.x_));
        self.x_ = self.x;
        self.x = x;
        self.brightness += self.brightness_increment;
        self.damping += self.damping_increment;
        y
    }
}

#[derive(Default)]
pub struct RString {
    frequency: f32,
    dispersion: f32,
    brightness: f32,
    damping: f32,
    position: f32,
    delay: f32,
    clamped_position: f32,
    previous_dispersion: f32,
    previous_damping_compensation: f32,
    enable_dispersion: bool,
    dispersion_noise: f32,
    src_phase: f32,
    out_sample: [f32; 2],
    aux_sample: [f32; 2],
    curved_bridge: f32,
    string: DelayLine<DELAY_LINE_SIZE>,
    stretch: DelayLine<{ DELAY_LINE_SIZE / 2 }>,
    fir_damping_filter: DampingFilter,
    iir_damping_filter: Svf,
    dc_blocker: DcBlocker,
}

impl RString {
    pub fn init(&mut self, enable_dispersion: bool) {
        self.enable_dispersion = enable_dispersion;
        self.string.reset();
        self.stretch.reset();
        self.fir_damping_filter.init();
        self.iir_damping_filter.init();
        self.frequency = 220.0 / SAMPLE_RATE;
        self.dispersion = 0.25;
        self.brightness = 0.5;
        self.damping = 0.3;
        self.position = 0.8;
        self.delay = 1.0 / self.frequency;
        self.clamped_position = 0.0;
        self.previous_dispersion = 0.0;
        self.dispersion_noise = 0.0;
        self.curved_bridge = 0.0;
        self.previous_damping_compensation = 0.0;
        self.out_sample = [0.0; 2];
        self.aux_sample = [0.0; 2];
        self.dc_blocker.init(1.0 - 20.0 / SAMPLE_RATE);
    }
    pub fn set_frequency_glide(&mut self, frequency: f32, coefficient: f32) {
        self.frequency += coefficient * (frequency - self.frequency);
    }
    pub fn set_dispersion(&mut self, v: f32) {
        self.dispersion = v;
    }
    pub fn set_brightness(&mut self, v: f32) {
        self.brightness = v;
    }
    pub fn set_damping(&mut self, v: f32) {
        self.damping = v;
    }
    pub fn set_position(&mut self, v: f32) {
        self.position = v;
    }

    pub fn process(&mut self, input: &[f32], out: &mut [f32], aux: &mut [f32]) {
        let size = input.len();
        let enable_dispersion = self.enable_dispersion;
        let mut delay = 1.0 / self.frequency;
        delay = delay.clamp(4.0, DELAY_LINE_SIZE as f32 - 4.0);
        let mut src_ratio = delay * self.frequency;
        if src_ratio >= 0.9999 {
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }
        let clamped_position = 0.5 - 0.98 * libm::fabsf(self.position - 0.5);
        let mut delay_modulation = ParameterInterpolator::new(self.delay, delay, size);
        let mut position_modulation = ParameterInterpolator::new(self.clamped_position, clamped_position, size);
        let mut dispersion_modulation = ParameterInterpolator::new(self.previous_dispersion, self.dispersion, size);
        let lf_damping = self.damping * (2.0 - self.damping);
        let rt60 = 0.07 * semitones_to_ratio(lf_damping * 96.0) * SAMPLE_RATE;
        let rt60_base_2_12 = (-120.0 * delay / src_ratio / rt60).max(-127.0);
        let mut damping_coefficient = semitones_to_ratio(rt60_base_2_12);
        let mut brightness = self.brightness * self.brightness;
        let noise_filter = semitones_to_ratio((self.brightness - 1.0) * 48.0);
        let mut damping_cutoff =
            (24.0 + self.damping * self.damping * 48.0 + self.brightness * self.brightness * 24.0).min(84.0);
        let mut damping_f = (self.frequency * semitones_to_ratio(damping_cutoff)).min(0.499);
        if self.damping >= 0.95 {
            let to_infinite = 20.0 * (self.damping - 0.95);
            damping_coefficient += to_infinite * (1.0 - damping_coefficient);
            brightness += to_infinite * (1.0 - brightness);
            damping_f += to_infinite * (0.4999 - damping_f);
            damping_cutoff += to_infinite * (128.0 - damping_cutoff);
        }
        self.fir_damping_filter.configure(damping_coefficient, brightness, size);
        self.iir_damping_filter.set_f_q(FreqApprox::Accurate, damping_f, 0.5);
        let mut damping_compensation_modulation = ParameterInterpolator::new(
            self.previous_damping_compensation,
            1.0 - interpolate(&LUT_SVF_SHIFT, damping_cutoff, 1.0),
            size,
        );
        for n in 0..size {
            self.src_phase += src_ratio;
            if self.src_phase > 1.0 {
                self.src_phase -= 1.0;
                let mut delay = delay_modulation.next();
                let comb_delay = delay * position_modulation.next();
                delay *= damping_compensation_modulation.next();
                delay -= 1.0;
                let mut s;
                if enable_dispersion {
                    let mut noise = 2.0 * Random::get_float() - 1.0;
                    noise *= 1.0 / (0.2 + noise_filter);
                    self.dispersion_noise += noise_filter * (noise - self.dispersion_noise);
                    let dispersion = dispersion_modulation.next();
                    let stretch_point = if dispersion <= 0.0 { 0.0 } else { dispersion * (2.0 - dispersion) * 0.475 };
                    let mut noise_amount = if dispersion > 0.75 { 4.0 * (dispersion - 0.75) } else { 0.0 };
                    let mut bridge_curving = if dispersion < 0.0 { -dispersion } else { 0.0 };
                    noise_amount = noise_amount * noise_amount * 0.025;
                    let ac_blocking_amount = bridge_curving;
                    bridge_curving = bridge_curving * bridge_curving * 0.01;
                    let ap_gain = -0.618 * dispersion / (0.15 + libm::fabsf(dispersion));
                    let mut delay_fm = 1.0f32;
                    delay_fm += self.dispersion_noise * noise_amount;
                    delay_fm -= self.curved_bridge * bridge_curving;
                    delay *= delay_fm;
                    let ap_delay = delay * stretch_point;
                    let main_delay = delay - ap_delay;
                    if ap_delay >= 4.0 && main_delay >= 4.0 {
                        s = self.string.read_hermite(main_delay);
                        s = self.stretch.allpass(s, ap_delay, ap_gain);
                    } else {
                        s = self.string.read_hermite(delay);
                    }
                    let mut s_ac = [s];
                    self.dc_blocker.process(&mut s_ac);
                    s += ac_blocking_amount * (s_ac[0] - s);
                    let value = libm::fabsf(s) - 0.025;
                    let sign = if s > 0.0 { 1.0 } else { -1.5 };
                    self.curved_bridge = (libm::fabsf(value) + value) * sign;
                } else {
                    s = self.string.read_hermite(delay);
                }
                s += input[n];
                s = self.fir_damping_filter.process(s);
                s = self.iir_damping_filter.process(FilterMode::LowPass, s);
                self.string.write(s);
                self.out_sample[1] = self.out_sample[0];
                self.aux_sample[1] = self.aux_sample[0];
                self.out_sample[0] = s;
                self.aux_sample[0] = self.string.read(comb_delay);
            }
            out[n] += crossfade(self.out_sample[1], self.out_sample[0], self.src_phase);
            aux[n] += crossfade(self.aux_sample[1], self.aux_sample[0], self.src_phase);
        }
        delay_modulation.done(&mut self.delay);
        position_modulation.done(&mut self.clamped_position);
        dispersion_modulation.done(&mut self.previous_dispersion);
        damping_compensation_modulation.done(&mut self.previous_damping_compensation);
    }
}

// ---------------------------------------------------------------- plucker.h

#[derive(Default)]
pub struct Plucker {
    svf: Svf,
    comb_filter: DelayLine<256>,
    remaining_samples: usize,
    comb_filter_period: f32,
    comb_filter_gain: f32,
}

impl Plucker {
    pub fn init(&mut self) {
        self.svf.init();
        self.comb_filter.reset();
        self.remaining_samples = 0;
        self.comb_filter_period = 0.0;
    }
    pub fn trigger(&mut self, frequency: f32, cutoff: f32, position: f32) {
        let ratio = position * 0.9 + 0.05;
        let mut comb_period = 1.0 / frequency * ratio;
        self.remaining_samples = comb_period as usize;
        while comb_period >= 255.0 {
            comb_period *= 0.5;
        }
        self.comb_filter_period = comb_period;
        self.comb_filter_gain = (1.0 - position) * 0.8;
        self.svf.set_f_q(FreqApprox::Dirty, cutoff.min(0.499), 1.0);
    }
    pub fn process(&mut self, out: &mut [f32]) {
        let comb_gain = self.comb_filter_gain;
        let comb_delay = self.comb_filter_period;
        for o in out.iter_mut() {
            let mut input = 0.0;
            if self.remaining_samples != 0 {
                input = 2.0 * Random::get_float() - 1.0;
                self.remaining_samples -= 1;
            }
            *o = input + comb_gain * self.comb_filter.read(comb_delay);
            self.comb_filter.write(*o);
        }
        self.svf.process_in_place(FilterMode::LowPass, out);
    }
}

// ---------------------------------------------------------------- note_filter.h

/// `stmlib::DelayLine<float, 16>` used with a fixed delay.
#[derive(Default)]
struct FixedDelay16 {
    line: [f32; 16],
    write_ptr: usize,
    delay: usize,
}

impl FixedDelay16 {
    fn init(&mut self) {
        self.line = [0.0; 16];
        self.delay = 1;
        self.write_ptr = 0;
    }
    fn write(&mut self, v: f32) {
        self.line[self.write_ptr] = v;
        self.write_ptr = (self.write_ptr + 15) % 16;
    }
    fn read(&self) -> f32 {
        self.line[(self.write_ptr + self.delay) % 16]
    }
}

#[derive(Default)]
pub struct NoteFilter {
    previous_values: [f32; 4],
    note: f32,
    stable_note: f32,
    delayed_stable_note: FixedDelay16,
    coefficient: f32,
    stable_coefficient: f32,
    fast_coefficient: f32,
    slow_coefficient: f32,
    lag_coefficient: f32,
}

impl NoteFilter {
    pub fn init(&mut self, sample_rate: f32, fast_edge: f32, steady_part: f32, edge_recovery: f32, edge_avoidance: f32) {
        self.fast_coefficient = 1.0 / (fast_edge * sample_rate);
        self.slow_coefficient = 1.0 / (steady_part * sample_rate);
        self.lag_coefficient = 1.0 / (edge_recovery * sample_rate);
        self.delayed_stable_note.init();
        self.delayed_stable_note.delay = 15usize.min((edge_avoidance * sample_rate) as usize);
        self.stable_note = 69.0;
        self.note = 69.0;
        self.coefficient = self.fast_coefficient;
        self.stable_coefficient = self.slow_coefficient;
        self.previous_values = [self.note; 4];
    }
    pub fn process(&mut self, note: f32, strum: bool) -> f32 {
        if libm::fabsf(note - self.note) > 0.4 || strum {
            self.stable_note = note;
            self.note = note;
            self.coefficient = self.fast_coefficient;
            self.stable_coefficient = self.slow_coefficient;
            self.previous_values = [note; 4];
        } else {
            self.previous_values.rotate_left(1);
            self.previous_values[3] = note;
            let mut sorted = self.previous_values;
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
            let median = 0.5 * (sorted[1] + sorted[2]);
            self.note += self.coefficient * (median - self.note);
            self.stable_note += self.stable_coefficient * (self.note - self.stable_note);
            self.coefficient += self.lag_coefficient * (self.slow_coefficient - self.coefficient);
            self.stable_coefficient += self.lag_coefficient * (self.lag_coefficient - self.stable_coefficient);
            self.delayed_stable_note.write(self.stable_note);
        }
        self.note
    }
    pub fn note(&self) -> f32 {
        self.note
    }
    pub fn stable_note(&self) -> f32 {
        self.delayed_stable_note.read()
    }
}

// ---------------------------------------------------------------- limiter.h

#[derive(Default)]
pub struct RLimiter {
    peak: f32,
}

impl RLimiter {
    pub fn init(&mut self) {
        self.peak = 0.5;
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], pre_gain: f32) {
        for i in 0..l.len() {
            let l_pre = l[i] * pre_gain;
            let r_pre = r[i] * pre_gain;
            let l_peak = libm::fabsf(l_pre);
            let r_peak = libm::fabsf(r_pre);
            let s_peak = libm::fabsf(r_pre - l_pre);
            let peak = l_peak.max(r_peak).max(s_peak);
            slope(&mut self.peak, peak, 0.05, 0.00002);
            let gain = if self.peak <= 1.0 { 1.0 } else { 1.0 / self.peak };
            l[i] = soft_limit(l_pre * gain * 0.8);
            r[i] = soft_limit(r_pre * gain * 0.8);
        }
    }
}

// ---------------------------------------------------------------- follower.h / fm_voice

#[derive(Default)]
struct Follower {
    low_mid_filter: NaiveSvf,
    mid_high_filter: NaiveSvf,
    attack: [f32; 3],
    decay: [f32; 3],
    detector: [f32; 3],
    centroid: f32,
}

impl Follower {
    fn init(&mut self, low: f32, low_mid: f32, mid_high: f32) {
        self.low_mid_filter.init();
        self.mid_high_filter.init();
        self.low_mid_filter.set_f_q(FreqApprox::Dirty, low_mid, 0.5);
        self.mid_high_filter.set_f_q(FreqApprox::Dirty, mid_high, 0.5);
        self.attack[0] = low_mid;
        self.decay[0] = sqrt(low_mid * low);
        self.attack[1] = sqrt(low_mid * mid_high);
        self.decay[1] = low_mid;
        self.attack[2] = sqrt(mid_high * 0.5);
        self.decay[2] = sqrt(mid_high * low_mid);
        self.detector = [0.0; 3];
        self.centroid = 0.0;
    }
    fn process(&mut self, sample: f32) -> (f32, f32) {
        let mut bands = [0.0f32; 3];
        bands[2] = self.mid_high_filter.process(FilterMode::HighPass, sample);
        bands[1] = self.low_mid_filter.process(FilterMode::HighPass, self.mid_high_filter.lp());
        bands[0] = self.low_mid_filter.lp();
        let mut weighted = 0.0f32;
        let mut total = 0.0f32;
        let mut frequency = 0.0f32;
        for i in 0..3 {
            slope(&mut self.detector[i], libm::fabsf(bands[i]), self.attack[i], self.decay[i]);
            weighted += self.detector[i] * frequency;
            total += self.detector[i];
            frequency += 0.5;
        }
        let error = weighted / (total + 0.001) - self.centroid;
        let coefficient = if error > 0.0 { 0.05 } else { 0.001 };
        self.centroid += error * coefficient;
        (total, self.centroid)
    }
}

#[derive(Default)]
pub struct FmVoice {
    carrier_frequency: f32,
    ratio: f32,
    brightness: f32,
    damping: f32,
    position: f32,
    feedback_amount: f32,
    previous_carrier_frequency: f32,
    previous_modulator_frequency: f32,
    previous_brightness: f32,
    previous_damping: f32,
    previous_feedback_amount: f32,
    amplitude_envelope: f32,
    brightness_envelope: f32,
    gain: f32,
    fm_amount: f32,
    carrier_phase: u32,
    modulator_phase: u32,
    previous_sample: f32,
    follower: Follower,
}

#[inline]
fn sine_fm(phase: u32, fm: f32) -> f32 {
    let phase = phase.wrapping_add(f2u32((fm + 4.0) * 536870912.0) << 3);
    let integral = (phase >> 20) as usize;
    let fractional = (phase << 12) as f32 / 4294967296.0;
    let a = LUT_SINE[integral];
    let b = LUT_SINE[integral + 1];
    a + (b - a) * fractional
}

impl FmVoice {
    pub fn init(&mut self) {
        self.carrier_frequency = 220.0 / SAMPLE_RATE;
        self.ratio = 0.5;
        self.brightness = 0.5;
        self.damping = 0.5;
        self.position = 0.5;
        self.feedback_amount = 0.0;
        self.previous_carrier_frequency = self.carrier_frequency;
        self.previous_modulator_frequency = self.carrier_frequency;
        self.previous_brightness = self.brightness;
        self.previous_damping = self.damping;
        self.previous_feedback_amount = self.feedback_amount;
        self.amplitude_envelope = 0.0;
        self.brightness_envelope = 0.0;
        self.carrier_phase = 0;
        self.modulator_phase = 0;
        self.gain = 0.0;
        self.fm_amount = 0.0;
        self.follower.init(8.0 / SAMPLE_RATE, 160.0 / SAMPLE_RATE, 1600.0 / SAMPLE_RATE);
    }
    pub fn set_frequency(&mut self, v: f32) {
        self.carrier_frequency = v;
    }
    pub fn set_ratio(&mut self, v: f32) {
        self.ratio = v;
    }
    pub fn set_brightness(&mut self, v: f32) {
        self.brightness = v;
    }
    pub fn set_damping(&mut self, v: f32) {
        self.damping = v;
    }
    pub fn set_position(&mut self, v: f32) {
        self.position = v;
    }
    pub fn set_feedback_amount(&mut self, v: f32) {
        self.feedback_amount = v;
    }
    pub fn trigger_internal_envelope(&mut self) {
        self.amplitude_envelope = 1.0;
        self.brightness_envelope = 1.0;
    }
    pub fn process(&mut self, input: &[f32], out: &mut [f32], aux: &mut [f32]) {
        let size = input.len();
        let envelope_amount = if self.damping < 0.9 { 1.0 } else { (1.0 - self.damping) * 10.0 };
        let amplitude_rt60 = 0.1 * semitones_to_ratio(self.damping * 96.0) * SAMPLE_RATE;
        let amplitude_decay = 1.0 - libm::powf(0.001, 1.0 / amplitude_rt60);
        let brightness_rt60 = 0.1 * semitones_to_ratio(self.damping * 84.0) * SAMPLE_RATE;
        let brightness_decay = 1.0 - libm::powf(0.001, 1.0 / brightness_rt60);
        let ratio = interpolate(&LUT_FM_FREQUENCY_QUANTIZER, self.ratio, 128.0);
        let mut modulator_frequency = self.carrier_frequency * semitones_to_ratio(ratio);
        if modulator_frequency > 0.5 {
            modulator_frequency = 0.5;
        }
        let feedback = (self.feedback_amount - 0.5) * 2.0;
        let mut carrier_increment = ParameterInterpolator::new(self.previous_carrier_frequency, self.carrier_frequency, size);
        let mut modulator_increment = ParameterInterpolator::new(self.previous_modulator_frequency, modulator_frequency, size);
        let mut brightness = ParameterInterpolator::new(self.previous_brightness, self.brightness, size);
        let mut feedback_amount = ParameterInterpolator::new(self.previous_feedback_amount, feedback, size);
        let mut carrier_phase = self.carrier_phase;
        let mut modulator_phase = self.modulator_phase;
        let mut previous_sample = self.previous_sample;
        for n in 0..size {
            let (amplitude_envelope, mut brightness_envelope) = self.follower.process(input[n]);
            brightness_envelope *= 2.0 * amplitude_envelope * (2.0 - amplitude_envelope);
            slope(&mut self.amplitude_envelope, amplitude_envelope, 0.05, amplitude_decay);
            slope(&mut self.brightness_envelope, brightness_envelope, 0.01, brightness_decay);
            let mut brightness_value = brightness.next();
            brightness_value *= brightness_value;
            let fm_amount_min = if brightness_value < 0.5 { 0.0 } else { brightness_value * 2.0 - 1.0 };
            let fm_amount_max = if brightness_value < 0.5 { 2.0 * brightness_value } else { 1.0 };
            let fm_envelope = 0.5 + envelope_amount * (self.brightness_envelope - 0.5);
            let fm_amount = (fm_amount_min + fm_amount_max * fm_envelope) * 2.0;
            slew(&mut self.fm_amount, fm_amount, 0.005 + fm_amount_max * 0.015);
            let phase_feedback = if feedback < 0.0 { 0.5 * feedback * feedback } else { 0.0 };
            modulator_phase = modulator_phase
                .wrapping_add(f2u32(4294967296.0 * modulator_increment.next() * (1.0 + previous_sample * phase_feedback)));
            carrier_phase = carrier_phase.wrapping_add(f2u32(4294967296.0 * carrier_increment.next()));
            let fb = feedback_amount.next();
            let modulator_fb = if fb > 0.0 { 0.25 * fb * fb } else { 0.0 };
            let modulator = sine_fm(modulator_phase, modulator_fb * previous_sample);
            let carrier = sine_fm(carrier_phase, self.fm_amount * modulator);
            one_pole(&mut previous_sample, carrier, 0.1);
            let gain = 1.0 + envelope_amount * (self.amplitude_envelope - 1.0);
            one_pole(&mut self.gain, gain, 0.005 + 0.045 * self.fm_amount);
            out[n] = (carrier + 0.5 * modulator) * self.gain;
            aux[n] = 0.5 * modulator * self.gain;
        }
        carrier_increment.done(&mut self.previous_carrier_frequency);
        modulator_increment.done(&mut self.previous_modulator_frequency);
        brightness.done(&mut self.previous_brightness);
        feedback_amount.done(&mut self.previous_feedback_amount);
        self.carrier_phase = carrier_phase;
        self.modulator_phase = modulator_phase;
        self.previous_sample = previous_sample;
    }
}

// ---------------------------------------------------------------- onset_detector.h / strummer.h

#[derive(Default)]
struct ZScorer {
    coefficient: f32,
    mean: f32,
    variance: f32,
}

impl ZScorer {
    fn init(&mut self, cutoff: f32) {
        self.coefficient = cutoff;
        self.mean = 0.0;
        self.variance = 0.0;
    }
    fn update(&mut self, sample: f32) -> f32 {
        let centered = sample - self.mean;
        self.mean += self.coefficient * centered;
        self.variance += self.coefficient * (centered * centered - self.variance);
        centered
    }
    fn test(&mut self, sample: f32, threshold: f32, absolute_threshold: f32) -> bool {
        let value = self.update(sample);
        value > sqrt(self.variance) * threshold && value > absolute_threshold
    }
}

#[derive(Default)]
struct Compressor {
    attack: f32,
    decay: f32,
    level: f32,
    skew: f32,
}

impl Compressor {
    fn init(&mut self, attack: f32, decay: f32, max_gain: f32) {
        self.attack = attack;
        self.decay = decay;
        self.level = 0.0;
        self.skew = 1.0 / max_gain;
    }
    fn process(&mut self, input: &[f32], out: &mut [f32]) {
        let mut level = self.level;
        for i in 0..input.len() {
            slope(&mut level, libm::fabsf(input[i]), self.attack, self.decay);
            out[i] = input[i] / (self.skew + level);
        }
        self.level = level;
    }
}

#[derive(Default)]
struct OnsetDetector {
    compressor: Compressor,
    low_mid_filter: NaiveSvf,
    mid_high_filter: NaiveSvf,
    attack: [f32; 3],
    decay: [f32; 3],
    energy: [f32; 3],
    envelope: [f32; 3],
    onset_df: f32,
    bands: [[f32; 32]; 3],
    z_df: ZScorer,
    inhibit_threshold: f32,
    inhibit_decay: f32,
    inhibit_time: i32,
    inhibit_counter: i32,
}

impl OnsetDetector {
    fn init(&mut self, low: f32, low_mid: f32, mid_high: f32, decimated_sr: f32, ioi_time: f32) {
        let ioi_f = 1.0 / (ioi_time * decimated_sr);
        self.compressor.init(ioi_f * 10.0, ioi_f * 0.05, 40.0);
        self.low_mid_filter.init();
        self.mid_high_filter.init();
        self.low_mid_filter.set_f_q(FreqApprox::Dirty, low_mid, 0.5);
        self.mid_high_filter.set_f_q(FreqApprox::Dirty, mid_high, 0.5);
        self.attack = [low_mid; 3];
        self.decay = [low * 0.25; 3];
        self.envelope = [0.0; 3];
        self.energy = [0.0; 3];
        self.z_df.init(ioi_f * 0.05);
        self.inhibit_time = (ioi_time * decimated_sr) as i32;
        self.inhibit_decay = 1.0 / (ioi_time * decimated_sr);
        self.inhibit_threshold = 0.0;
        self.inhibit_counter = 0;
        self.onset_df = 0.0;
    }
    fn process(&mut self, samples: &[f32]) -> bool {
        let size = samples.len();
        let [b0, b1, b2] = &mut self.bands;
        self.compressor.process(samples, &mut b0[..size]);
        self.mid_high_filter.split(&b0[..size], &mut b1[..size], &mut b2[..size]);
        let tmp: [f32; 32] = *b1;
        self.low_mid_filter.split(&tmp[..size], &mut b0[..size], &mut b1[..size]);
        let mut onset_df = 0.0f32;
        let mut total_energy = 0.0f32;
        for i in 0..3 {
            let s = &self.bands[i];
            let mut energy = 0.0f32;
            let mut envelope = self.envelope[i];
            let increment = 4usize >> i;
            let mut j = 0;
            while j < size {
                slope(&mut envelope, s[j] * s[j], self.attack[i], self.decay[i]);
                energy += envelope;
                j += increment;
            }
            energy = sqrt(energy) * increment as f32;
            self.envelope[i] = envelope;
            let derivative = energy - self.energy[i];
            onset_df += derivative + libm::fabsf(derivative);
            self.energy[i] = energy;
            total_energy += energy;
        }
        self.onset_df += 0.05 * (onset_df - self.onset_df);
        let outlier_in_df = self.z_df.test(self.onset_df, 1.0, 0.01);
        let exceeds_energy_threshold = total_energy >= self.inhibit_threshold;
        let not_inhibited = self.inhibit_counter == 0;
        let has_onset = outlier_in_df && exceeds_energy_threshold && not_inhibited;
        if has_onset {
            self.inhibit_threshold = total_energy * 1.5;
            self.inhibit_counter = self.inhibit_time;
        } else {
            self.inhibit_threshold -= self.inhibit_decay * self.inhibit_threshold;
            if self.inhibit_counter != 0 {
                self.inhibit_counter -= 1;
            }
        }
        has_onset
    }
}

#[derive(Default)]
pub struct Strummer {
    previous_note: f32,
    inhibit_counter: i32,
    inhibit_timer: i32,
    onset_detector: OnsetDetector,
}

impl Strummer {
    pub fn init(&mut self, ioi: f32, sr: f32) {
        self.onset_detector.init(8.0 / SAMPLE_RATE, 160.0 / SAMPLE_RATE, 1600.0 / SAMPLE_RATE, sr, ioi);
        self.inhibit_timer = (ioi * sr) as i32;
        self.inhibit_counter = 0;
        self.previous_note = 69.0;
    }
    pub fn process(&mut self, input: Option<&[f32]>, ps: &mut PerformanceState) {
        let has_onset = match input {
            Some(i) => self.onset_detector.process(i),
            None => false,
        };
        let note_changed = libm::fabsf(ps.note - self.previous_note) > 0.4;
        let mut inhibit_timer = self.inhibit_timer;
        if ps.internal_strum {
            let has_external_note_cv = !ps.internal_note;
            let has_external_exciter = !ps.internal_exciter;
            if has_external_note_cv {
                ps.strum = note_changed;
            } else if has_external_exciter {
                ps.strum = has_onset;
                inhibit_timer *= 4;
            } else {
                ps.strum = false;
            }
        }
        if self.inhibit_counter != 0 {
            self.inhibit_counter -= 1;
            ps.strum = false;
        } else if ps.strum {
            self.inhibit_counter = inhibit_timer;
        }
        self.previous_note = ps.note;
    }
}

/// Shared 32768-word reverb memory of the module (`uint16_t reverb_buffer[32768]`).
pub fn new_reverb_buffer() -> Vec<u16> {
    vec![0; 32768]
}
