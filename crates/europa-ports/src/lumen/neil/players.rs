// SPDX-License-Identifier: MIT
//! Clouds playback engines: granular grains, WSOLA time stretch with sign-bit
//! correlator, looping delay (Copyright 2014 Emilie Gillet, MIT).

use super::audio_buffer::{AudioBuffer, Interp};
use super::resources::{LUT_GRAIN_SIZE, LUT_SIN};
use super::Parameters;
use crate::lumen::plaits::engines::fm::f2u32;
use crate::lumen::stmlib::*;
#[allow(unused_imports)]
use super::random::Random;

pub const MAX_BLOCK_SIZE: usize = 32;

// ---------------------------------------------------------------------------------------------
// Grains

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum GrainQuality {
    #[default]
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Default)]
struct Grain {
    first_sample: i32,
    width: i32,
    phase: i32,
    phase_increment: i32,
    pre_delay: i32,
    envelope_slope: f32,
    envelope_bias: f32,
    envelope_phase: f32,
    envelope_phase_increment: f32,
    gain_l: f32,
    gain_r: f32,
    active: bool,
    recommended_quality: GrainQuality,
}

impl Grain {
    fn init(&mut self) {
        self.active = false;
        self.envelope_phase = 2.0;
    }
    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, pre_delay: i32, buffer_size: i32, start: i32, width: i32, reverse: bool, phase_increment: i32, window_shape: f32, gain_l: f32, gain_r: f32, q: GrainQuality) {
        self.pre_delay = pre_delay;
        self.width = width;
        self.first_sample = (start.wrapping_add(buffer_size)) % buffer_size;
        if reverse {
            self.phase_increment = phase_increment.wrapping_neg();
            self.phase = width.wrapping_mul(phase_increment);
        } else {
            self.phase_increment = phase_increment;
            self.phase = 0;
        }
        self.envelope_phase = 0.0;
        self.envelope_phase_increment = 2.0 / width as f32;
        let mut slope = interpolate_plateau(&SLOPE_RESPONSE, window_shape, 3.0);
        slope *= slope * slope;
        slope *= slope * slope;
        slope *= slope * slope;
        self.envelope_slope = slope;
        self.envelope_bias = interpolate_plateau(&BIAS_RESPONSE, window_shape, 3.0);
        self.active = true;
        self.gain_l = gain_l;
        self.gain_r = gain_r;
        self.recommended_quality = q;
    }
    fn render_envelope(&mut self, dest: &mut [f32]) {
        let increment = self.envelope_phase_increment;
        let slope = self.envelope_slope;
        let bias = self.envelope_bias;
        let mut phase = self.envelope_phase;
        for d in dest.iter_mut() {
            let mut gain = if phase <= bias { phase * slope / bias } else { (2.0 - phase) * slope / (2.0 - bias) };
            if gain > 1.0 {
                gain = 1.0;
            }
            phase += increment;
            if phase >= 2.0 {
                *d = -1.0;
                break;
            }
            *d = gain;
        }
        self.envelope_phase = phase;
    }
    fn overlap_add(&mut self, nch: i32, q: GrainQuality, buffer: &[AudioBuffer; 2], out: &mut [f32], envelope: &mut [f32]) {
        if !self.active {
            return;
        }
        let mut size = out.len() / 2;
        let mut o = 0;
        while self.pre_delay != 0 && size != 0 {
            o += 2;
            size -= 1;
            self.pre_delay -= 1;
        }
        let env = &mut envelope[..size];
        self.render_envelope(env);
        let method = match q {
            GrainQuality::Low => Interp::Zoh,
            GrainQuality::Medium => Interp::Linear,
            GrainQuality::High => Interp::Hermite,
        };
        let mut phase = self.phase;
        for k in 0..size {
            let sample_index = self.first_sample + (phase >> 16);
            let gain = env[k];
            if gain == -1.0 {
                self.active = false;
                break;
            }
            let frac = (phase & 65535) as u16;
            let l = buffer[0].read(method, sample_index, frac) * gain;
            if nch == 1 {
                out[o] += l * self.gain_l;
                out[o + 1] += l * self.gain_r;
            } else {
                let r = buffer[1].read(method, sample_index, frac) * gain;
                out[o] += l * self.gain_l + r * (1.0 - self.gain_r);
                out[o + 1] += r * self.gain_r + l * (1.0 - self.gain_l);
            }
            o += 2;
            phase = phase.wrapping_add(self.phase_increment);
        }
        self.phase = phase;
    }
}

const SLOPE_RESPONSE: [f32; 4] = [1.3, 1.0, 1.0, 1.0];
const BIAS_RESPONSE: [f32; 4] = [1.0, 2.0 - 1.0 / 500.0, 1.0 / 500.0, 1.0];

/// grain.h `InterpolatePlateau` (plateau 1.1). At index 1.0 upstream reads one past the
/// table; the fractional part is then 0 so the result is the last entry.
#[inline]
fn interpolate_plateau(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let a = table[i as usize];
    let b = table.get(i as usize + 1).copied().unwrap_or(a);
    if f < 1.0 / 1.1 { a + (b - a) * f * 1.1 } else { b }
}

const MAX_NUM_GRAINS: usize = 40;

pub struct GranularSamplePlayer {
    max_num_grains: i32,
    num_midfi_grains: i32,
    num_channels: i32,
    num_grains: f32,
    gain_normalization: f32,
    grain_size_hint: f32,
    grain_rate_phasor: f32,
    grains: [Grain; MAX_NUM_GRAINS],
    available_grains: [i32; MAX_NUM_GRAINS],
    envelope_buffer: [f32; MAX_BLOCK_SIZE],
}

impl Default for GranularSamplePlayer {
    fn default() -> Self {
        Self {
            max_num_grains: 0,
            num_midfi_grains: 0,
            num_channels: 0,
            num_grains: 0.0,
            gain_normalization: 0.0,
            grain_size_hint: 0.0,
            grain_rate_phasor: 0.0,
            grains: [Grain::default(); MAX_NUM_GRAINS],
            available_grains: [0; MAX_NUM_GRAINS],
            envelope_buffer: [0.0; MAX_BLOCK_SIZE],
        }
    }
}

impl GranularSamplePlayer {
    pub fn init(&mut self, num_channels: i32, max_num_grains: i32) {
        self.max_num_grains = max_num_grains;
        self.num_midfi_grains = 3 * max_num_grains / 4;
        self.gain_normalization = 1.0;
        for g in self.grains.iter_mut() {
            g.init();
        }
        self.num_grains = 0.0;
        self.num_channels = num_channels;
        self.grain_size_hint = 1024.0;
    }
    fn fill_available_grains_list(&mut self) -> i32 {
        let mut n = 0;
        for i in 0..self.max_num_grains {
            if !self.grains[i as usize].active {
                self.available_grains[n as usize] = i;
                n += 1;
            }
        }
        n
    }
    pub fn play(&mut self, buffer: &[AudioBuffer; 2], p: &Parameters, out: &mut [f32]) {
        let size = out.len() / 2;
        let mut overlap = p.granular.overlap;
        overlap = (overlap * overlap) * (overlap * overlap);
        let target_num_grains = self.max_num_grains as f32 * overlap;
        let mut prob = target_num_grains / self.grain_size_hint;
        let space_between_grains = self.grain_size_hint / target_num_grains;
        if p.granular.use_deterministic_seed {
            prob = -1.0;
        } else {
            self.grain_rate_phasor = -1000.0;
        }
        let mut num_available_grains = self.fill_available_grains_list();
        let mut seed_trigger = p.trigger;
        for t in 0..size {
            self.grain_rate_phasor += 1.0;
            let seed_probabilistic = Random::get_float() < prob && target_num_grains > self.num_grains;
            let seed_deterministic = self.grain_rate_phasor >= space_between_grains;
            let seed = seed_probabilistic || seed_deterministic || seed_trigger;
            if num_available_grains != 0 && seed {
                num_available_grains -= 1;
                let index = self.available_grains[num_available_grains as usize] as usize;
                let quality = if num_available_grains < self.num_midfi_grains { GrainQuality::Medium } else { GrainQuality::High };
                let buffer_head = buffer[0].head().wrapping_sub(size as i32).wrapping_add(t as i32);
                self.schedule_grain(index, p, t as i32, buffer[0].size(), buffer_head, quality);
                self.grain_rate_phasor = 0.0;
                seed_trigger = false;
            }
        }
        out.iter_mut().for_each(|x| *x = 0.0);
        for i in 0..self.max_num_grains as usize {
            let q = self.grains[i].recommended_quality;
            let nch = self.num_channels;
            let env = &mut self.envelope_buffer;
            self.grains[i].overlap_add(nch, q, buffer, out, env);
        }
        let active_grains = self.max_num_grains - num_available_grains;
        slope(&mut self.num_grains, active_grains as f32, 0.9, 0.2);
        let mut gain_normalization = if self.num_grains > 2.0 { fast_rsqrt_carmack(self.num_grains - 1.0) } else { 1.0 };
        let window_gain = constrain(1.0 + 2.0 * p.granular.window_shape, 1.0, 2.0);
        gain_normalization *= crossfade(1.0, window_gain, p.granular.overlap);
        for k in 0..size {
            one_pole(&mut self.gain_normalization, gain_normalization, 0.01);
            out[2 * k] *= self.gain_normalization;
            out[2 * k + 1] *= self.gain_normalization;
        }
    }
    fn schedule_grain(&mut self, index: usize, p: &Parameters, pre_delay: i32, buffer_size: i32, buffer_head: i32, q: GrainQuality) {
        let position = p.position;
        let pitch = p.pitch;
        let window_shape = p.granular.window_shape;
        let mut grain_size = interpolate(&LUT_GRAIN_SIZE, p.size, 256.0);
        let pitch_ratio = semitones_to_ratio(pitch);
        let inv_pitch_ratio = semitones_to_ratio(-pitch);
        let pan = 0.5 + p.stereo_spread * (Random::get_float() - 0.5);
        let (gain_l, gain_r);
        if self.num_channels == 1 {
            gain_l = interpolate(&LUT_SIN, pan, 256.0);
            gain_r = interpolate(&LUT_SIN[256..], pan, 256.0);
        } else if pan < 0.5 {
            gain_l = 1.0;
            gain_r = 2.0 * pan;
        } else {
            gain_r = 1.0;
            gain_l = 2.0 * (1.0 - pan);
        }
        if pitch_ratio > 1.0 {
            grain_size = grain_size.min(buffer_size as f32 * 0.25 * inv_pitch_ratio);
        }
        let eaten_by_play_head = grain_size * pitch_ratio;
        let eaten_by_recording_head = grain_size;
        let mut available = 0.0f32;
        available += buffer_size as f32;
        available -= eaten_by_play_head;
        available -= eaten_by_recording_head;
        let size = (grain_size as i32) & !1;
        let start = buffer_head.wrapping_sub((position * available + eaten_by_play_head) as i32);
        let reverse = p.granular.reverse;
        self.grains[index].start(pre_delay, buffer_size, start, size, reverse, f2u32(pitch_ratio * 65536.0) as i32, window_shape, gain_l, gain_r, q);
        self.grain_size_hint = grain_size;
    }
}

// ---------------------------------------------------------------------------------------------
// WSOLA

#[derive(Default)]
struct Window {
    first_sample: i32,
    phase: i32,
    phase_increment: i32,
    envelope_phase_increment: f32,
    done: bool,
    half: bool,
    regenerated: bool,
}

impl Window {
    fn init(&mut self) {
        self.done = true;
        self.regenerated = false;
        self.half = false;
    }
    fn start(&mut self, buffer_size: i32, start: i32, width: i32, phase_increment: i32) {
        self.first_sample = (start.wrapping_add(buffer_size)) % buffer_size;
        self.phase_increment = phase_increment;
        self.phase = 0;
        self.done = false;
        self.regenerated = false;
        self.envelope_phase_increment = 2.0 / width as f32;
    }
    fn overlap_add(&mut self, buffer: &[AudioBuffer; 2], samples: &mut [f32], channels: i32, swap: f32) {
        if self.done {
            return;
        }
        let phase_integral = self.phase >> 16;
        let phase_fractional = (self.phase & 0xffff) as u16;
        let sample_index = self.first_sample + phase_integral;
        let envelope_phase = phase_integral as f32 * self.envelope_phase_increment;
        self.done = envelope_phase >= 2.0;
        self.half = envelope_phase >= 1.0;
        let gain = if envelope_phase >= 1.0 { 2.0 - envelope_phase } else { envelope_phase };
        let l = buffer[0].read_hermite(sample_index, phase_fractional) * gain;
        if channels == 1 {
            samples[0] += l;
            samples[1] += l;
        } else if channels == 2 {
            let r = buffer[1].read_hermite(sample_index, phase_fractional) * gain;
            samples[0] += l + (r - l) * swap;
            samples[1] += r + (l - r) * swap;
        }
        self.phase = self.phase.wrapping_add(self.phase_increment);
    }
    fn needs_regeneration(&self) -> bool {
        self.half && !self.regenerated
    }
}

pub const MAX_WSOLA_SIZE: i32 = 4096;
pub const CORRELATOR_BLOCK_SIZE: usize = (MAX_WSOLA_SIZE as usize / 32) + 2;

/// Sign-bit cross-correlator. Its words live in memory shared with the pitch shifter
/// (`mem` as little-endian u16 pairs): source at word 0, destination at word `CORRELATOR_BLOCK_SIZE`.
#[derive(Default)]
pub struct Correlator {
    offset: i32,
    increment: i32,
    size: i32,
    candidate: i32,
    best_score: u32,
    best_match: i32,
    done: bool,
}

#[inline]
pub fn word(mem: &[u16], i: usize) -> u32 {
    mem[2 * i] as u32 | (mem[2 * i + 1] as u32) << 16
}
#[inline]
pub fn set_word(mem: &mut [u16], i: usize, v: u32) {
    mem[2 * i] = v as u16;
    mem[2 * i + 1] = (v >> 16) as u16;
}

impl Correlator {
    pub fn init(&mut self) {
        self.offset = 0;
        self.best_match = 0;
        self.done = true;
    }
    pub fn start_search(&mut self, size: i32, offset: i32, increment: i32) {
        self.offset = offset;
        self.increment = increment;
        self.best_score = 0;
        self.best_match = 0;
        self.candidate = 0;
        self.size = size;
        self.done = false;
    }
    pub fn best_match(&self) -> i32 {
        self.offset + ((self.best_match.wrapping_mul(self.increment >> 4)) >> 12)
    }
    pub fn evaluate_some_candidates(&mut self, mem: &[u16]) {
        let mut n = ((self.size as u32 as usize) >> 2) + 16;
        while n > 0 {
            self.evaluate_next_candidate(mem);
            n -= 1;
        }
    }
    fn evaluate_next_candidate(&mut self, mem: &[u16]) {
        if self.done {
            return;
        }
        let num_words = (self.size as u32) >> 5;
        let offset_words = (self.candidate as u32) >> 5;
        let offset_bits = (self.candidate as u32) & 0x1f;
        let dst = CORRELATOR_BLOCK_SIZE + offset_words as usize;
        let mut xcorr: u32 = 0;
        for i in 0..num_words as usize {
            let source_bits = word(mem, i);
            let mut destination_bits = 0u32;
            destination_bits |= word(mem, dst + i) << offset_bits;
            // x86 masks the shift count, so a shift by 32 is a shift by 0.
            destination_bits |= word(mem, dst + i + 1) >> ((32 - offset_bits) & 31);
            let mut count = !(source_bits ^ destination_bits);
            count = count.wrapping_sub((count >> 1) & 0x5555_5555);
            count = (count & 0x3333_3333) + ((count >> 2) & 0x3333_3333);
            count = (((count.wrapping_add(count >> 4)) & 0x0f0f_0f0f).wrapping_mul(0x0101_0101)) >> 24;
            xcorr = xcorr.wrapping_add(count);
        }
        if xcorr > self.best_score {
            self.best_match = self.candidate;
            self.best_score = xcorr;
        }
        self.candidate += 1;
        self.done = self.candidate >= self.size;
    }
}

#[derive(Default)]
pub struct WsolaSamplePlayer {
    windows: [Window; 2],
    window_size: i32,
    num_channels: i32,
    pitch: f32,
    smoothed_pitch: f32,
    position: f32,
    size_factor: f32,
    next_pitch_ratio: f32,
    correlator_loaded: bool,
    search_source: i32,
    search_target: i32,
    env_phase: f32,
    env_phase_increment: f32,
    tap_delay: i32,
    tap_delay_counter: i32,
    synchronized: bool,
}

impl WsolaSamplePlayer {
    pub fn init(&mut self, num_channels: i32) {
        self.num_channels = num_channels;
        self.pitch = 0.0;
        self.position = 0.0;
        self.smoothed_pitch = 0.0;
        self.windows[0].init();
        self.windows[1].init();
        self.next_pitch_ratio = 1.0;
        self.correlator_loaded = true;
        self.search_source = 0;
        self.search_target = 0;
        self.window_size = MAX_WSOLA_SIZE / 2;
        self.env_phase = 0.0;
        self.env_phase_increment = 0.5;
        self.tap_delay = 0;
        self.tap_delay_counter = 0;
        self.synchronized = false;
    }
    pub fn synchronized(&self) -> bool {
        self.synchronized
    }
    pub fn play(&mut self, buffer: &[AudioBuffer; 2], correlator: &Correlator, p: &Parameters, out: &mut [f32]) {
        let size = out.len() / 2;
        let max_delay = buffer[0].size() - 2 * self.window_size;
        self.tap_delay_counter += size as i32;
        if self.tap_delay_counter > max_delay {
            self.tap_delay = 0;
            self.tap_delay_counter = 0;
            self.synchronized = false;
        }
        if p.trigger && !p.freeze {
            if self.tap_delay_counter > 128 {
                self.synchronized = true;
                self.tap_delay = self.tap_delay_counter;
            }
            self.tap_delay_counter = 0;
        }
        self.env_phase += self.env_phase_increment;
        if self.env_phase >= 1.0 {
            self.env_phase = 1.0;
        }
        self.position = p.position;
        self.position += (1.0 - self.env_phase) * (1.0 - self.position);
        self.pitch = p.pitch;
        self.size_factor = p.size;
        if self.windows[0].done && self.windows[1].done {
            self.windows[1].regenerated = true;
            self.schedule_aligned_window(buffer, correlator, 0);
        }
        let swap = p.stereo_spread;
        for k in 0..size {
            let o = &mut out[2 * k..2 * k + 2];
            o[0] = 0.0;
            o[1] = 0.0;
            for i in 0..2 {
                self.windows[i].overlap_add(buffer, o, self.num_channels, swap);
            }
            for i in 0..2 {
                if self.windows[i].needs_regeneration() {
                    self.windows[i].regenerated = true;
                    self.schedule_aligned_window(buffer, correlator, 1 - i);
                    self.windows[1 - i].overlap_add(buffer, o, self.num_channels, swap);
                }
            }
        }
    }
    fn read_sign_bits(&self, buffer: &[AudioBuffer; 2], nch: i32, phase_increment: i32, mut source: i32, size: i32, mem: &mut [u16], dest_word: usize) -> i32 {
        let mut phase: i32 = 0;
        let mut bits: u32 = 0;
        let mut bit_counter: u32 = 0;
        let mut num_samples = 0;
        if source < 0 {
            source += buffer[0].size();
        }
        while (phase >> 16) < size {
            let integral = source + (phase >> 16);
            let fractional = (phase & 0xffff) as u16;
            let mut s = buffer[0].read_linear(integral, fractional);
            if nch == 2 {
                s += buffer[1].read_linear(integral, fractional);
            }
            bits |= if s > 0.0 { 1 } else { 0 };
            if (bit_counter & 0x1f) == 0x1f {
                set_word(mem, dest_word + (bit_counter >> 5) as usize, bits);
                num_samples += 32;
            }
            bit_counter += 1;
            bits <<= 1;
            phase = phase.wrapping_add(phase_increment);
        }
        while bit_counter & 0x1f != 0 {
            if (bit_counter & 0x1f) == 0x1f {
                set_word(mem, dest_word + (bit_counter >> 5) as usize, bits);
                num_samples += 32;
            }
            bit_counter += 1;
            bits <<= 1;
        }
        num_samples
    }
    pub fn load_correlator(&mut self, buffer: &[AudioBuffer; 2], correlator: &mut Correlator, mem: &mut [u16]) {
        if self.correlator_loaded {
            return;
        }
        let mut stride = constrain(self.window_size as f32 / 2048.0, 1.0, 2.0);
        stride *= 65536.0;
        let increment = (stride * if self.next_pitch_ratio < 1.25 { 1.25 } else { self.next_pitch_ratio }) as i32;
        let nch = self.num_channels;
        let num_samples = self.read_sign_bits(buffer, nch, increment, self.search_source, self.window_size, mem, 0);
        self.read_sign_bits(buffer, nch, increment, self.search_target - self.window_size, self.window_size * 2, mem, CORRELATOR_BLOCK_SIZE);
        correlator.start_search(num_samples, self.search_target - self.window_size + (self.window_size >> 1), increment);
        self.correlator_loaded = true;
    }
    fn schedule_aligned_window(&mut self, buffer: &[AudioBuffer; 2], correlator: &Correlator, w: usize) {
        let next_window_position = correlator.best_match();
        self.correlator_loaded = false;
        self.windows[w].start(buffer[0].size(), next_window_position - (self.window_size >> 1), self.window_size, f2u32(self.next_pitch_ratio * 65536.0) as i32);
        let mut pitch_error = self.pitch - self.smoothed_pitch;
        let pitch_error_sign = if pitch_error < 0.0 { -1.0 } else { 1.0 };
        pitch_error *= pitch_error_sign;
        if pitch_error >= 12.0 {
            pitch_error = 12.0;
        }
        self.smoothed_pitch += pitch_error * pitch_error_sign;
        let pitch_ratio = semitones_to_ratio(self.smoothed_pitch);
        let inv_pitch_ratio = semitones_to_ratio(-self.smoothed_pitch);
        self.next_pitch_ratio = pitch_ratio;
        let size_factor = semitones_to_ratio((self.size_factor - 1.0) * 60.0);
        let mut new_window_size = (size_factor * MAX_WSOLA_SIZE as f32) as i32;
        if (new_window_size - self.window_size).abs() > 64 {
            let error = (new_window_size - self.window_size) >> 5;
            new_window_size = self.window_size + error;
            self.window_size = new_window_size - (new_window_size % 4);
        }
        let mut limit = buffer[0].size();
        limit -= (2.0 * self.window_size as f32 * inv_pitch_ratio) as i32;
        limit -= 2 * self.window_size;
        if limit < 0 {
            limit = 0;
        }
        let mut position = limit as f32 * self.position;
        if self.synchronized {
            position = mult_div(self.position, self.tap_delay, limit as f32);
            position -= (self.window_size * 2) as f32;
            if position < 0.0 {
                position = 0.0;
            }
        }
        let mut target_position = buffer[0].head();
        target_position -= position as i32;
        target_position -= self.window_size;
        self.search_source = next_window_position;
        self.search_target = target_position;
    }
}

// ---------------------------------------------------------------------------------------------
// Looping delay

const CROSSFADE_DURATION: f32 = 64.0;

#[derive(Default)]
pub struct LoopingSamplePlayer {
    phase: f32,
    current_delay: f32,
    loop_point: f32,
    loop_duration: f32,
    tail_start: f32,
    tail_duration: f32,
    loop_reset: f32,
    synchronized: bool,
    num_channels: i32,
    tap_delay: i32,
    tap_delay_counter: i32,
    smoothed_tap_delay: i32,
}

#[inline]
fn hermite_at(b: &AudioBuffer, pos: i32) -> f32 {
    b.read_hermite(pos >> 12, pos.wrapping_shl(4) as u16)
}

impl LoopingSamplePlayer {
    pub fn init(&mut self, num_channels: i32) {
        self.num_channels = num_channels;
        self.phase = 0.0;
        self.current_delay = 0.0;
        self.loop_point = 0.0;
        self.loop_duration = 0.0;
        self.tap_delay = 0;
        self.tap_delay_counter = 0;
        self.synchronized = false;
        self.tail_duration = 1.0;
    }
    pub fn synchronized(&self) -> bool {
        self.synchronized
    }
    pub fn play(&mut self, buffer: &[AudioBuffer; 2], p: &Parameters, out: &mut [f32]) {
        let mut size = out.len() / 2;
        let max_delay = (buffer[0].size() as f32 - CROSSFADE_DURATION) as i32;
        self.tap_delay_counter += size as i32;
        if self.tap_delay_counter > max_delay {
            self.tap_delay = 0;
            self.tap_delay_counter = 0;
            self.synchronized = false;
        }
        if p.trigger {
            if self.tap_delay_counter > 128 {
                self.synchronized = true;
                self.tap_delay = self.tap_delay_counter;
                self.loop_reset = self.phase;
                self.phase = 0.0;
            }
            self.tap_delay_counter = 0;
        }
        if self.synchronized {
            // int32 += float, as upstream.
            self.smoothed_tap_delay =
                (self.smoothed_tap_delay as f32 + 0.01 * (self.tap_delay - self.smoothed_tap_delay) as f32) as i32;
        }
        let mut target_delay = p.position * p.position * max_delay as f32;
        if self.synchronized {
            target_delay = mult_div(p.position, self.smoothed_tap_delay, max_delay as f32);
        }
        let swap = p.stereo_spread;
        let mut o = 0;
        if !p.freeze {
            while size > 0 {
                size -= 1;
                let error = target_delay - self.current_delay;
                let delay = self.current_delay + 0.0005 * error;
                self.current_delay = delay;
                let mut delay_int = (buffer[0].head().wrapping_sub(4).wrapping_sub(size as i32).wrapping_add(buffer[0].size())).wrapping_shl(12);
                delay_int = delay_int.wrapping_sub((delay * 4096.0) as i32);
                let l = hermite_at(&buffer[0], delay_int);
                if self.num_channels == 1 {
                    out[o] = l;
                    out[o + 1] = l;
                } else if self.num_channels == 2 {
                    let r = hermite_at(&buffer[1], delay_int);
                    out[o] = l + (r - l) * swap;
                    out[o + 1] = r + (l - r) * swap;
                }
                o += 2;
            }
            self.phase = 0.0;
        } else {
            let mut loop_point = p.position * max_delay as f32 * 15.0 / 16.0;
            loop_point += CROSSFADE_DURATION;
            let d = p.size;
            let mut loop_duration = (0.01 + 0.99 * d * d) * max_delay as f32;
            if self.synchronized {
                loop_duration = mult_div(d, self.smoothed_tap_delay, max_delay as f32);
            }
            if loop_point + loop_duration >= max_delay as f32 {
                loop_point = max_delay as f32 - loop_duration;
            }
            let phase_increment = if self.synchronized { 1.0 } else { semitones_to_ratio(p.pitch) };
            while size > 0 {
                size -= 1;
                self.smoothed_tap_delay =
                    (self.smoothed_tap_delay as f32 + 0.00001 * (self.tap_delay - self.smoothed_tap_delay) as f32) as i32;
                if self.phase >= self.loop_duration || self.phase == 0.0 {
                    if self.phase >= self.loop_duration {
                        self.loop_reset = self.loop_duration;
                    }
                    if self.loop_reset >= self.loop_duration {
                        self.loop_reset = self.loop_duration;
                    }
                    self.tail_start = self.loop_duration - self.loop_reset + self.loop_point;
                    self.phase = 0.0;
                    self.tail_duration = CROSSFADE_DURATION.min(CROSSFADE_DURATION * phase_increment);
                    self.loop_point = loop_point;
                    self.loop_duration = loop_duration;
                }
                self.phase += phase_increment;
                let mut gain = 1.0f32;
                if self.tail_duration != 0.0 {
                    gain = constrain(self.phase / self.tail_duration, 0.0, 1.0);
                }
                let delay_int = (buffer[0].head().wrapping_sub(4).wrapping_add(buffer[0].size())).wrapping_shl(12);
                let ph = if p.granular.reverse { self.loop_duration - self.phase } else { self.phase };
                let position = delay_int.wrapping_sub(((self.loop_duration - ph + self.loop_point) * 4096.0) as i32);
                let l = hermite_at(&buffer[0], position);
                if self.num_channels == 1 {
                    out[o] = l * gain;
                    out[o + 1] = l * gain;
                } else if self.num_channels == 2 {
                    let r = hermite_at(&buffer[1], position);
                    out[o] = (l + (r - l) * swap) * gain;
                    out[o + 1] = (r + (l - r) * swap) * gain;
                }
                if gain != 1.0 {
                    gain = 1.0 - gain;
                    let position = delay_int.wrapping_sub(((-self.phase + self.tail_start) * 4096.0) as i32);
                    let l = hermite_at(&buffer[0], position);
                    if self.num_channels == 1 {
                        out[o] += l * gain;
                        out[o + 1] += l * gain;
                    } else if self.num_channels == 2 {
                        let r = hermite_at(&buffer[1], position);
                        out[o] += (l + (r - l) * swap) * gain;
                        out[o + 1] += (r + (l - r) * swap) * gain;
                    }
                }
                o += 2;
            }
        }
    }
}

pub const MULT_DIV_STEPS: i32 = 16;
pub const MULT_DIVS: [f32; 16] = [
    1.0 / 16.0, 3.0 / 32.0, 1.0 / 8.0, 3.0 / 16.0,
    1.0 / 4.0, 3.0 / 8.0, 1.0 / 2.0, 3.0 / 4.0,
    1.0,
    3.0 / 2.0, 2.0 / 1.0, 3.0 / 1.0, 4.0 / 1.0,
    6.0 / 1.0, 8.0 / 1.0, 12.0 / 1.0,
];

/// Tap-tempo multiple/division picked by `amount`, halved down until it fits `limit`
/// (the `do { ... } while (x > limit && index >= 0)` loops of the parasites players).
#[inline]
pub fn mult_div(amount: f32, tap: i32, limit: f32) -> f32 {
    let mut index = libm::roundf(amount * MULT_DIV_STEPS as f32) as i32;
    index = index.clamp(0, MULT_DIV_STEPS - 1);
    loop {
        let x = MULT_DIVS[index as usize] * tap as f32;
        index -= 1;
        if !(x > limit && index >= 0) {
            return x;
        }
    }
}
