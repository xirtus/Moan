// SPDX-License-Identifier: MIT
//! Plaits speech synthesis (Copyright 2016 Emilie Gillet, MIT): naive formant
//! synth, SAM-style formant synth, and a TI LPC-10 style synth with word banks.

pub mod words;

use alloc::vec;
use alloc::vec::Vec;

use crate::lumen::plaits::engines::fm::f2u32;
use crate::lumen::plaits::osc::{Oscillator, Shape};
use crate::lumen::plaits::resources::{LUT_LPC_EXCITATION_PULSE, LUT_SINE};
use crate::lumen::plaits::{A0, CORRECTED_SAMPLE_RATE, SAMPLE_RATE};
use crate::lumen::stmlib::*;

// ---------------------------------------------------------------------------------------------
// Naive formant synth

const NAIVE_NUM_FORMANTS: usize = 5;
const NAIVE_NUM_PHONEMES: usize = 5;
const NAIVE_NUM_REGISTERS: usize = 5;

type NaivePhoneme = [(u8, u8); NAIVE_NUM_FORMANTS];

static NAIVE_PHONEMES: [[NaivePhoneme; NAIVE_NUM_REGISTERS]; NAIVE_NUM_PHONEMES] = [
    [
        [(74, 255), (83, 114), (97, 90), (98, 90), (100, 25)],
        [(75, 255), (84, 128), (100, 114), (101, 101), (103, 20)],
        [(76, 255), (85, 128), (100, 18), (102, 16), (104, 3)],
        [(79, 255), (85, 161), (101, 25), (104, 4), (110, 0)],
        [(79, 255), (85, 128), (101, 6), (106, 25), (110, 0)],
    ],
    [
        [(67, 255), (91, 64), (98, 90), (101, 64), (102, 32)],
        [(67, 255), (92, 51), (99, 64), (103, 51), (105, 25)],
        [(69, 255), (93, 51), (100, 32), (102, 25), (103, 25)],
        [(67, 255), (91, 16), (100, 8), (103, 4), (110, 0)],
        [(65, 255), (95, 25), (101, 45), (105, 2), (110, 0)],
    ],
    [
        [(59, 255), (92, 8), (99, 40), (102, 20), (104, 10)],
        [(61, 255), (94, 45), (101, 32), (103, 25), (105, 8)],
        [(60, 255), (93, 16), (101, 16), (104, 4), (105, 4)],
        [(65, 255), (92, 25), (100, 8), (105, 4), (110, 0)],
        [(60, 255), (96, 64), (101, 12), (106, 12), (110, 1)],
    ],
    [
        [(67, 255), (78, 72), (98, 22), (99, 25), (101, 2)],
        [(67, 255), (79, 80), (99, 64), (101, 64), (102, 12)],
        [(68, 255), (79, 80), (100, 12), (102, 20), (103, 5)],
        [(69, 255), (79, 90), (101, 40), (104, 10), (110, 0)],
        [(69, 255), (79, 72), (101, 20), (106, 20), (110, 0)],
    ],
    [
        [(65, 255), (74, 25), (98, 6), (100, 10), (101, 4)],
        [(65, 255), (74, 25), (100, 36), (101, 51), (103, 12)],
        [(66, 255), (75, 25), (100, 18), (102, 8), (104, 5)],
        [(63, 255), (77, 64), (99, 8), (104, 2), (110, 0)],
        [(63, 255), (77, 40), (100, 4), (106, 2), (110, 0)],
    ],
];

#[derive(Default)]
pub struct NaiveSpeechSynth {
    pulse: Oscillator,
    frequency: f32,
    click_duration: usize,
    filter: [Svf; NAIVE_NUM_FORMANTS],
    pulse_coloration: Svf,
}

impl NaiveSpeechSynth {
    pub fn init(&mut self) {
        self.pulse.init();
        self.frequency = 0.0;
        self.click_duration = 0;
        for f in self.filter.iter_mut() {
            f.init();
        }
        self.pulse_coloration.init();
        self.pulse_coloration.set_f_q(FreqApprox::Dirty, 800.0 / SAMPLE_RATE, 0.5);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, click: bool, mut frequency: f32, phoneme: f32, vocal_register: f32, _temp: &mut [f32], excitation: &mut [f32], output: &mut [f32]) {
        let size = output.len();
        if click {
            self.click_duration = (SAMPLE_RATE * 0.05) as usize;
        }
        self.click_duration -= self.click_duration.min(size);
        if self.click_duration != 0 {
            frequency *= 0.5;
        }
        self.pulse.render(Shape::ImpulseTrain, frequency, 0.5, None, excitation);
        self.pulse_coloration.process_in_place(FilterMode::BandPass, excitation);
        for e in excitation.iter_mut() {
            *e *= 4.0;
        }
        let p = phoneme * (NAIVE_NUM_PHONEMES as f32 - 1.001);
        let r = vocal_register * (NAIVE_NUM_REGISTERS as f32 - 1.001);
        let (pi, pf) = integral_fractional(p);
        let (ri, rf) = integral_fractional(r);
        let (pi, ri) = (pi as usize, ri as usize);
        output.iter_mut().for_each(|x| *x = 0.0);
        for i in 0..NAIVE_NUM_FORMANTS {
            let p0r0 = NAIVE_PHONEMES[pi][ri][i];
            let p0r1 = NAIVE_PHONEMES[pi][ri + 1][i];
            let p1r0 = NAIVE_PHONEMES[pi + 1][ri][i];
            let p1r1 = NAIVE_PHONEMES[pi + 1][ri + 1][i];
            let d = |a: u8, b: u8| (b as i32 - a as i32) as f32;
            let p0r_f = p0r0.0 as f32 + d(p0r0.0, p0r1.0) * rf;
            let p1r_f = p1r0.0 as f32 + d(p1r0.0, p1r1.0) * rf;
            let mut f = p0r_f + (p1r_f - p0r_f) * pf;
            let p0r_a = p0r0.1 as f32 + d(p0r0.1, p0r1.1) * rf;
            let p1r_a = p1r0.1 as f32 + d(p1r0.1, p1r1.1) * rf;
            let a = (p0r_a + (p1r_a - p0r_a) * pf) / 256.0;
            if f >= 160.0 {
                f = 160.0;
            }
            f = A0 * semitones_to_ratio(f - 33.0);
            if self.click_duration != 0 && i == 0 {
                f *= 0.5;
            }
            self.filter[i].set_f_q(FreqApprox::Dirty, f, 20.0);
            self.filter[i].process_add(FilterMode::BandPass, excitation, output, a);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// SAM formant synth

const SAM_NUM_FORMANTS: usize = 3;
const SAM_NUM_VOWELS: usize = 9;
const SAM_NUM_CONSONANTS: i32 = 8;

static SAM_PHONEMES: [[(u8, u8); SAM_NUM_FORMANTS]; 17] = [
    [(60, 15), (90, 13), (200, 1)],
    [(40, 13), (114, 12), (139, 6)],
    [(33, 14), (155, 12), (209, 7)],
    [(22, 13), (189, 10), (247, 8)],
    [(51, 15), (99, 12), (195, 1)],
    [(29, 13), (65, 8), (180, 0)],
    [(13, 12), (103, 3), (182, 0)],
    [(20, 15), (114, 3), (213, 0)],
    [(13, 7), (164, 3), (222, 14)],
    [(13, 9), (121, 9), (254, 0)],
    [(40, 12), (112, 10), (114, 5)],
    [(24, 13), (54, 8), (157, 0)],
    [(33, 14), (155, 12), (166, 7)],
    [(36, 14), (83, 8), (249, 1)],
    [(40, 14), (114, 12), (139, 6)],
    [(13, 5), (58, 5), (182, 5)],
    [(13, 7), (164, 10), (222, 14)],
];

static SAM_FORMANT_AMPLITUDE_LUT: [f32; 16] = [
    0.03125000, 0.03756299, 0.04515131, 0.05427259, 0.06523652, 0.07841532, 0.09425646, 0.11329776,
    0.13618570, 0.16369736, 0.19676682, 0.23651683, 0.28429697, 0.34172946, 0.41076422, 0.49374509,
];

#[derive(Default)]
pub struct SamSpeechSynth {
    phase: f32,
    frequency: f32,
    pulse_next_sample: f32,
    pulse_lp: f32,
    formant_phase: [u32; 3],
    consonant_samples: usize,
    consonant_index: f32,
}

impl SamSpeechSynth {
    pub fn init(&mut self) {
        *self = Self::default();
    }
    fn interpolate_phoneme_data(phoneme: f32, formant_shift: f32, ff: &mut [u32; 3], fa: &mut [f32; 3]) {
        let (pi, pf) = integral_fractional(phoneme);
        let p1 = &SAM_PHONEMES[pi as usize];
        let p2 = &SAM_PHONEMES[pi as usize + 1];
        let formant_shift = 1.0 + formant_shift * 2.5;
        for i in 0..SAM_NUM_FORMANTS {
            let f1 = p1[i].0 as f32;
            let f2 = p2[i].0 as f32;
            let mut f = f1 + (f2 - f1) * pf;
            f *= 8.0 * formant_shift * 4294967296.0 / SAMPLE_RATE;
            ff[i] = f2u32(f);
            let a1 = SAM_FORMANT_AMPLITUDE_LUT[p1[i].1 as usize];
            let a2 = SAM_FORMANT_AMPLITUDE_LUT[p2[i].1 as usize];
            fa[i] = a1 + (a2 - a1) * pf;
        }
    }
    pub fn render(&mut self, consonant: bool, mut frequency: f32, vowel: f32, formant_shift: f32, excitation: &mut [f32], output: &mut [f32]) {
        let size = output.len();
        if frequency >= 0.0625 {
            frequency = 0.0625;
        }
        if consonant {
            self.consonant_samples = (SAMPLE_RATE * 0.05) as usize;
            let r = ((vowel + 3.0 * frequency + 7.0 * formant_shift) * 8.0) as i32;
            self.consonant_index = (r % SAM_NUM_CONSONANTS) as f32;
        }
        self.consonant_samples -= self.consonant_samples.min(size);
        let phoneme = if self.consonant_samples != 0 {
            self.consonant_index + SAM_NUM_VOWELS as f32
        } else {
            vowel * (SAM_NUM_VOWELS as f32 - 1.0001)
        };
        let mut ff = [0u32; 3];
        let mut fa = [0.0f32; 3];
        Self::interpolate_phoneme_data(phoneme, formant_shift, &mut ff, &mut fa);
        let mut fm = ParameterInterpolator::new(self.frequency, frequency, size);
        let mut pulse_next_sample = self.pulse_next_sample;
        for i in 0..size {
            let mut pulse_this_sample = pulse_next_sample;
            pulse_next_sample = 0.0;
            let frequency = fm.next();
            self.phase += frequency;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let t = self.phase / frequency;
                for k in 0..3 {
                    self.formant_phase[k] = f2u32(t * ff[k] as f32);
                }
                pulse_this_sample -= this_blep_sample(t);
                pulse_next_sample -= next_blep_sample(t);
            } else {
                for k in 0..3 {
                    self.formant_phase[k] = self.formant_phase[k].wrapping_add(ff[k]);
                }
            }
            pulse_next_sample += self.phase;
            let d = pulse_this_sample - 0.5 - self.pulse_lp;
            self.pulse_lp += (16.0 * frequency).min(1.0) * d;
            excitation[i] = d;
            let mut s = 0.0f32;
            s += LUT_SINE[(self.formant_phase[0] >> 22) as usize] * fa[0];
            s += LUT_SINE[(self.formant_phase[1] >> 22) as usize] * fa[1];
            s += LUT_SINE[(self.formant_phase[2] >> 22) as usize] * fa[2];
            s *= 1.0 - self.phase;
            output[i] = s;
        }
        self.pulse_next_sample = pulse_next_sample;
        fm.done(&mut self.frequency);
    }
}

// ---------------------------------------------------------------------------------------------
// LPC synth

const LPC_ORDER: usize = 10;
const LPC_DEFAULT_F0: f32 = 100.0;

#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub energy: u8,
    pub period: u8,
    pub k0: i16,
    pub k1: i16,
    pub k: [i8; 8],
}

const fn fr(energy: u8, period: u8, k0: i16, k1: i16, k: [i8; 8]) -> Frame {
    Frame { energy, period, k0, k1, k }
}

#[derive(Default)]
pub struct LpcSpeechSynth {
    phase: f32,
    frequency: f32,
    noise_energy: f32,
    pulse_energy: f32,
    next_sample: f32,
    excitation_pulse_sample_index: i32,
    k: [f32; LPC_ORDER],
    s: [f32; LPC_ORDER + 1],
}

impl LpcSpeechSynth {
    pub fn init(&mut self) {
        *self = Self::default();
        self.frequency = 0.0125;
    }
    #[inline]
    fn pulse(index: i32) -> f32 {
        LUT_LPC_EXCITATION_PULSE.get(index as usize).copied().unwrap_or(0) as f32
    }
    /// Renders one sample.
    pub fn render1(&mut self, prosody_amount: f32, pitch_shift: f32) -> (f32, f32) {
        let pulse_size = LUT_LPC_EXCITATION_PULSE.len() as i32;
        let base_f0 = LPC_DEFAULT_F0 / 8000.0;
        let d = self.frequency - base_f0;
        let f = constrain((base_f0 + d * prosody_amount) * pitch_shift, 0.0, 0.5);
        let mut next_sample = self.next_sample;
        self.phase += f;
        let mut this_sample = next_sample;
        next_sample = 0.0;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let reset_time = self.phase / f;
            let reset_sample = (32.0 * reset_time) as i32;
            let mut discontinuity = 0.0;
            if self.excitation_pulse_sample_index < pulse_size {
                self.excitation_pulse_sample_index -= reset_sample;
                let s = Self::pulse(self.excitation_pulse_sample_index);
                discontinuity = s / 128.0 * self.pulse_energy;
            }
            this_sample += -discontinuity * this_blep_sample(reset_time);
            next_sample += -discontinuity * next_blep_sample(reset_time);
            self.excitation_pulse_sample_index = reset_sample;
        }
        let mut e = [0.0f32; 11];
        e[10] = if Random::get_sample() > 0 { self.noise_energy } else { -self.noise_energy };
        if self.excitation_pulse_sample_index < pulse_size {
            let s = Self::pulse(self.excitation_pulse_sample_index);
            next_sample += s / 128.0 * self.pulse_energy;
            self.excitation_pulse_sample_index += 32;
        }
        e[10] += this_sample;
        e[10] *= 1.5;
        for i in (0..10).rev() {
            e[i] = e[i + 1] - self.k[i] * self.s[i];
        }
        e[0] = constrain(e[0], -2.0, 2.0);
        for i in (1..10).rev() {
            self.s[i] = self.s[i - 1] + self.k[i - 1] * e[i - 1];
        }
        self.s[0] = e[0];
        self.next_sample = next_sample;
        (e[10], e[0])
    }
    pub fn play_frame_at(&mut self, frames: &[Frame], frame: f32, interpolate: bool) {
        let (fi, mut ff) = integral_fractional(frame);
        if !interpolate {
            ff = 0.0;
        }
        let f1 = frames[fi as usize];
        let f2 = frames.get(fi as usize + 1).copied().unwrap_or_default();
        self.play_frame(&f1, &f2, ff);
    }
    fn play_frame(&mut self, f1: &Frame, f2: &Frame, blend: f32) {
        let frequency_1 = if f1.period == 0 { self.frequency } else { 1.0 / f1.period as f32 };
        let frequency_2 = if f2.period == 0 { self.frequency } else { 1.0 / f2.period as f32 };
        self.frequency = frequency_1 + (frequency_2 - frequency_1) * blend;
        let energy_1 = f1.energy as f32 / 256.0;
        let energy_2 = f2.energy as f32 / 256.0;
        let noise_energy_1 = if f1.period == 0 { energy_1 } else { 0.0 };
        let noise_energy_2 = if f2.period == 0 { energy_2 } else { 0.0 };
        self.noise_energy = noise_energy_1 + (noise_energy_2 - noise_energy_1) * blend;
        let pulse_energy_1 = if f1.period != 0 { energy_1 } else { 0.0 };
        let pulse_energy_2 = if f2.period != 0 { energy_2 } else { 0.0 };
        self.pulse_energy = pulse_energy_1 + (pulse_energy_2 - pulse_energy_1) * blend;
        let bc = |a: f32, b: f32, scale: f32| {
            let a_f = a / scale;
            let b_f = b / scale;
            a_f + (b_f - a_f) * blend
        };
        self.k[0] = bc(f1.k0 as f32, f2.k0 as f32, 32768.0);
        self.k[1] = bc(f1.k1 as f32, f2.k1 as f32, 32768.0);
        for i in 0..8 {
            self.k[i + 2] = bc(f1.k[i] as f32, f2.k[i] as f32, 128.0);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// LPC word bank and controller

struct BitStream<'a> {
    data: &'a [u8],
    p: usize,
    available: i32,
    bits: u16,
}

impl<'a> BitStream<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, p: 0, available: 0, bits: 0 }
    }
    fn flush(&mut self) {
        while self.available != 0 {
            self.get_bits(1);
        }
    }
    fn get_bits(&mut self, num_bits: i32) -> u8 {
        let mut shift = num_bits;
        if num_bits > self.available {
            self.bits <<= self.available as u32;
            shift -= self.available;
            let b = self.data.get(self.p).copied().unwrap_or(0);
            self.p += 1;
            self.bits |= b.reverse_bits() as u16;
            self.available += 8;
        }
        self.bits <<= shift as u32;
        let result = (self.bits >> 8) as u8;
        self.bits &= 0xff;
        self.available -= num_bits;
        result
    }
}

const LPC_MAX_WORDS: usize = 32;
const LPC_MAX_FRAMES: usize = 1024;
const LPC_NUM_VOWELS: i32 = 5;
const LPC_NUM_CONSONANTS: i32 = 10;
pub const LPC_NUM_WORD_BANKS: i32 = 5;
const LPC_FPS: f32 = 40.0;

static ENERGY_LUT: [u8; 16] = [0x00, 0x02, 0x03, 0x04, 0x05, 0x07, 0x0a, 0x0f, 0x14, 0x20, 0x29, 0x39, 0x51, 0x72, 0xa1, 0xff];
static PERIOD_LUT: [u8; 64] = [
    0, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 45, 47, 49, 51, 53,
    54, 57, 59, 61, 63, 66, 69, 71, 73, 77, 79, 81, 85, 87, 92, 95, 99, 102, 106, 110, 115, 119, 123, 128, 133, 138, 143, 149, 154, 160,
];
static K0_LUT: [i16; 32] = [
    -32064, -31872, -31808, -31680, -31552, -31424, -31232, -30848, -30592, -30336, -30016, -29696, -29376, -28928, -28480, -27968,
    -26368, -24256, -21632, -18368, -14528, -10048, -5184, 0, 5184, 10048, 14528, 18368, 21632, 24256, 26368, 27968,
];
static K1_LUT: [i16; 32] = [
    -20992, -19328, -17536, -15552, -13440, -11200, -8768, -6272, -3712, -1088, 1536, 4160, 6720, 9216, 11584, 13824,
    15936, 17856, 19648, 21248, 22656, 24000, 25152, 26176, 27072, 27840, 28544, 29120, 29632, 30080, 30464, 32384,
];
static K2_LUT: [i8; 16] = [-110, -97, -83, -70, -56, -43, -29, -16, -2, 11, 25, 38, 52, 65, 79, 92];
static K3_LUT: [i8; 16] = [-82, -68, -54, -40, -26, -12, 1, 15, 29, 43, 57, 71, 85, 99, 113, 126];
static K4_LUT: [i8; 16] = [-82, -70, -59, -47, -35, -24, -12, -1, 11, 23, 34, 46, 57, 69, 81, 92];
static K5_LUT: [i8; 16] = [-64, -53, -42, -31, -20, -9, 3, 14, 25, 36, 47, 58, 69, 80, 91, 102];
static K6_LUT: [i8; 16] = [-77, -65, -53, -41, -29, -17, -5, 7, 19, 31, 43, 55, 67, 79, 90, 102];
static K7_LUT: [i8; 8] = [-64, -40, -16, 7, 31, 55, 79, 102];
static K8_LUT: [i8; 8] = [-64, -44, -24, -4, 16, 37, 57, 77];
static K9_LUT: [i8; 8] = [-51, -33, -15, 4, 22, 32, 59, 77];

pub struct LpcWordBank {
    loaded_bank: i32,
    num_frames: usize,
    num_words: usize,
    word_boundaries: [i32; LPC_MAX_WORDS + 1],
    frames: Vec<Frame>,
}

impl Default for LpcWordBank {
    fn default() -> Self {
        Self { loaded_bank: -1, num_frames: 0, num_words: 0, word_boundaries: [0; LPC_MAX_WORDS + 1], frames: vec![Frame::default(); LPC_MAX_FRAMES] }
    }
}

impl LpcWordBank {
    pub fn reset(&mut self) {
        self.loaded_bank = -1;
        self.num_frames = 0;
        self.num_words = 0;
        self.word_boundaries = [0; LPC_MAX_WORDS + 1];
    }
    fn load_next_word(&mut self, data: &[u8]) -> usize {
        let mut bs = BitStream::new(data);
        let mut frame = Frame::default();
        loop {
            let energy = bs.get_bits(4);
            if energy == 0 {
                frame.energy = 0;
            } else if energy == 0xf {
                bs.flush();
                break;
            } else {
                frame.energy = ENERGY_LUT[energy as usize];
                let repeat = bs.get_bits(1) != 0;
                frame.period = PERIOD_LUT[bs.get_bits(6) as usize];
                if !repeat {
                    frame.k0 = K0_LUT[bs.get_bits(5) as usize];
                    frame.k1 = K1_LUT[bs.get_bits(5) as usize];
                    frame.k[0] = K2_LUT[bs.get_bits(4) as usize];
                    frame.k[1] = K3_LUT[bs.get_bits(4) as usize];
                    if frame.period != 0 {
                        frame.k[2] = K4_LUT[bs.get_bits(4) as usize];
                        frame.k[3] = K5_LUT[bs.get_bits(4) as usize];
                        frame.k[4] = K6_LUT[bs.get_bits(4) as usize];
                        frame.k[5] = K7_LUT[bs.get_bits(3) as usize];
                        frame.k[6] = K8_LUT[bs.get_bits(3) as usize];
                        frame.k[7] = K9_LUT[bs.get_bits(3) as usize];
                    }
                }
            }
            if self.num_frames < LPC_MAX_FRAMES {
                self.frames[self.num_frames] = frame;
            }
            self.num_frames += 1;
        }
        bs.p
    }
    pub fn load(&mut self, bank: i32) -> bool {
        if bank == self.loaded_bank || bank >= LPC_NUM_WORD_BANKS {
            return false;
        }
        self.num_frames = 0;
        self.num_words = 0;
        let data = words::WORD_BANKS[bank as usize];
        let mut pos = 0;
        while pos < data.len() {
            self.word_boundaries[self.num_words] = self.num_frames as i32;
            pos += self.load_next_word(&data[pos..]);
            self.num_words += 1;
        }
        self.word_boundaries[self.num_words] = self.num_frames as i32;
        self.loaded_bank = bank;
        true
    }
    fn word_boundaries(&self, address: f32) -> (i32, i32) {
        if self.num_words == 0 {
            (-1, -1)
        } else {
            let mut word = (address * self.num_words as f32) as i32;
            if word >= self.num_words as i32 {
                word = self.num_words as i32 - 1;
            }
            (self.word_boundaries[word as usize], self.word_boundaries[word as usize + 1] - 1)
        }
    }
}

static LPC_PHONEMES: [Frame; 15] = [
    fr(192, 80, -18368, 11584, [52, 29, 23, 14, -17, 79, 37, 4]),
    fr(192, 80, -14528, 1536, [38, 29, 11, 14, -41, 79, 57, 4]),
    fr(192, 80, 14528, 9216, [25, -54, -70, 36, 19, 79, 57, 22]),
    fr(192, 80, -14528, -13440, [38, 57, 57, 14, -53, 7, 37, 77]),
    fr(192, 80, -26368, 4160, [11, 15, -1, 36, -41, 31, 77, 22]),
    fr(15, 0, 5184, 9216, [-29, -12, 0, 0, 0, 0, 0, 0]),
    fr(10, 0, 27968, 17856, [25, 43, -24, -20, -53, 55, -4, -51]),
    fr(128, 160, 14528, -3712, [-43, -26, -24, -20, -53, 55, -4, -51]),
    fr(128, 160, 10048, 11584, [-16, 15, 0, 0, 0, 0, 0, 0]),
    fr(224, 100, 18368, -13440, [-97, -26, -12, -53, -41, 7, 57, 32]),
    fr(192, 80, -10048, 9216, [-70, 15, 34, -20, -17, 31, -24, 22]),
    fr(96, 160, -18368, 17856, [-29, -12, -35, 3, -5, 7, 37, 22]),
    fr(64, 80, -21632, -6272, [-83, 29, 57, 3, -5, 7, 16, 32]),
    fr(192, 80, 0, -1088, [11, -26, -24, -9, -5, 55, 37, 22]),
    fr(64, 80, 21632, -17536, [-97, 85, 57, -20, -17, 31, -4, 59]),
];

#[derive(Default)]
pub struct LpcSpeechSynthController {
    clock_phase: f32,
    sample: [f32; 2],
    next_sample: [f32; 2],
    gain: f32,
    synth: LpcSpeechSynth,
    playback_frame: i32,
    last_playback_frame: i32,
    remaining_frame_samples: usize,
}

impl LpcSpeechSynthController {
    pub fn init(&mut self) {
        self.clock_phase = 0.0;
        self.playback_frame = -1;
        self.last_playback_frame = -1;
        self.remaining_frame_samples = 0;
        self.sample = [0.0; 2];
        self.next_sample = [0.0; 2];
        self.gain = 0.0;
        self.synth.init();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        word_bank: &mut LpcWordBank,
        free_running: bool,
        trigger: bool,
        bank: i32,
        frequency: f32,
        prosody_amount: f32,
        speed: f32,
        address: f32,
        formant_shift: f32,
        gain: f32,
        excitation: &mut [f32],
        output: &mut [f32],
    ) {
        let size = output.len();
        let rate_ratio = semitones_to_ratio((formant_shift - 0.5) * 36.0);
        let rate = rate_ratio / 6.0;
        let pitch_shift = frequency / (rate_ratio * LPC_DEFAULT_F0 / CORRECTED_SAMPLE_RATE);
        let time_stretch = semitones_to_ratio(
            -speed * 24.0
                + if formant_shift < 0.4 {
                    (formant_shift - 0.4) * -45.0
                } else if formant_shift > 0.6 {
                    (formant_shift - 0.6) * -45.0
                } else {
                    0.0
                },
        );
        if bank != -1 && word_bank.load(bank) {
            self.playback_frame = -1;
            self.last_playback_frame = -1;
        }
        let num_frames = if bank == -1 { LPC_NUM_VOWELS as usize } else { word_bank.num_frames };
        let frames: &[Frame] = if bank == -1 { &LPC_PHONEMES } else { &word_bank.frames };
        if trigger {
            if bank == -1 {
                let r = ((address + 3.0 * formant_shift + 7.0 * frequency) * 8.0) as i32;
                self.playback_frame = r % LPC_NUM_CONSONANTS;
                self.playback_frame += LPC_NUM_VOWELS;
                self.last_playback_frame = self.playback_frame + 1;
            } else {
                let (s, e) = word_bank.word_boundaries(address);
                self.playback_frame = s;
                self.last_playback_frame = e;
            }
            self.remaining_frame_samples = 0;
        }
        if self.playback_frame == -1 && self.remaining_frame_samples == 0 {
            self.synth.play_frame_at(frames, address * (num_frames as f32 - 1.0001), true);
        } else {
            if self.remaining_frame_samples == 0 {
                self.synth.play_frame_at(frames, self.playback_frame as f32, false);
                self.remaining_frame_samples = (SAMPLE_RATE / LPC_FPS * time_stretch) as usize;
                self.playback_frame += 1;
                if self.playback_frame >= self.last_playback_frame {
                    let back_to_scan_mode = bank == -1 || free_running;
                    self.playback_frame = if back_to_scan_mode { -1 } else { self.last_playback_frame };
                }
            }
            self.remaining_frame_samples -= size.min(self.remaining_frame_samples);
        }
        let mut gain_modulation = ParameterInterpolator::new(self.gain, gain, size);
        for i in 0..size {
            let mut this_sample = self.next_sample;
            self.next_sample = [0.0; 2];
            self.clock_phase += rate;
            if self.clock_phase >= 1.0 {
                self.clock_phase -= 1.0;
                let reset_time = self.clock_phase / rate;
                let (n0, n1) = self.synth.render1(prosody_amount, pitch_shift);
                let new_sample = [n0, n1];
                let discontinuity = [new_sample[0] - self.sample[0], new_sample[1] - self.sample[1]];
                this_sample[0] += discontinuity[0] * this_blep_sample(reset_time);
                self.next_sample[0] += discontinuity[0] * next_blep_sample(reset_time);
                this_sample[1] += discontinuity[1] * this_blep_sample(reset_time);
                self.next_sample[1] += discontinuity[1] * next_blep_sample(reset_time);
                self.sample = new_sample;
            }
            self.next_sample[0] += self.sample[0];
            self.next_sample[1] += self.sample[1];
            let g = gain_modulation.next();
            excitation[i] = this_sample[0] * g;
            output[i] = this_sample[1] * g;
        }
        gain_modulation.done(&mut self.gain);
    }
}
