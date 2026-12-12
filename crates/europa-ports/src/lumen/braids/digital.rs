// SPDX-License-Identifier: MIT
//! Braids `DigitalOscillator` (MIT, Copyright 2012 Emilie Gillet): 34 digital models.
//! The state union of upstream is split into one struct per model (each model only ever reads
//! its own member and everything is zeroed on a model change); the delay-line union is kept as
//! raw shared memory so int8/int16 views alias exactly like upstream.

use alloc::boxed::Box;

use super::analog::udiv;
use super::resources::*;
use super::*;
use crate::lumen::stmlib::Random;

pub const OSC_SHAPE_TRIPLE_RING_MOD: u8 = 0;
pub const OSC_SHAPE_SAW_SWARM: u8 = 1;
pub const OSC_SHAPE_COMB_FILTER: u8 = 2;
pub const OSC_SHAPE_TOY: u8 = 3;
pub const OSC_SHAPE_DIGITAL_FILTER_LP: u8 = 4;
pub const OSC_SHAPE_FM: u8 = 12;
pub const OSC_SHAPE_CHAOTIC_FEEDBACK_FM: u8 = 14;

const HIGHEST_NOTE: i32 = 140 * 128;
const PITCH_TABLE_START: i32 = 128 * 128;
const OCTAVE: i32 = 12 * 128;
const FIR4_COEFFICIENTS: [u32; 4] = [10530, 14751, 16384, 14751];
const FIR4_DC_OFFSET: u32 = 28208;

const WG_BRIDGE_LENGTH: usize = 1024;
const WG_NECK_LENGTH: usize = 4096;
const WG_BORE_LENGTH: usize = 2048;
const WG_JET_LENGTH: usize = 1024;
const WG_FBORE_LENGTH: usize = 4096;
const COMB_DELAY_LENGTH: usize = 8192;
const NUM_FORMANTS: usize = 5;
const NUM_PLUCK_VOICES: usize = 3;
const NUM_BELL_PARTIALS: usize = 11;
const NUM_DRUM_PARTIALS: usize = 6;
const NUM_ADDITIVE_HARMONICS: usize = 12;

#[derive(Default, Clone, Copy)]
struct ResoSquareState {
    modulator_phase_increment: u32,
    modulator_phase: u32,
    square_modulator_phase: u32,
    integrator: i32,
    polarity: bool,
}
#[derive(Default, Clone, Copy)]
struct VowelSynthesizerState {
    formant_increment: [u32; 3],
    formant_phase: [u32; 3],
    formant_amplitude: [u32; 3],
    consonant_frames: u16,
    noise: u16,
}
#[derive(Default, Clone, Copy)]
struct SawSwarmState {
    phase: [u32; 6],
    lp: i32,
    bp: i32,
}
#[derive(Default, Clone, Copy)]
struct AdditiveState {
    partial_phase: [u32; NUM_BELL_PARTIALS],
    partial_phase_increment: [u32; NUM_BELL_PARTIALS],
    partial_amplitude: [i32; NUM_BELL_PARTIALS],
    target_partial_amplitude: [i32; NUM_BELL_PARTIALS],
    previous_sample: i16,
    current_partial: usize,
    lp_noise: [i32; 3],
}
#[derive(Default, Clone, Copy)]
struct PluckState {
    size: usize,
    write_ptr: usize,
    shift: usize,
    mask: usize,
    initialization_ptr: usize,
    phase: u32,
    phase_increment: u32,
    max_phase_increment: u32,
    previous_sample: i16,
}
#[derive(Default, Clone, Copy)]
struct FeedbackFmState {
    modulator_phase: u32,
    previous_sample: i16,
}
#[derive(Default, Clone, Copy)]
struct ParticleNoiseState {
    amplitude: u16,
    filter_state: [[i32; 2]; 3],
    filter_scale: [i32; 3],
    filter_coefficient: [i32; 3],
}
#[derive(Default, Clone, Copy)]
struct PhysicalModellingState {
    delay_ptr: u16,
    excitation_ptr: u16,
    lp_state: i32,
    filter_state: [i32; 2],
    previous_sample: i16,
}
#[derive(Default, Clone, Copy)]
struct Grain {
    phase: u32,
    phase_increment: u32,
    envelope_phase: u32,
    envelope_phase_increment: u32,
}
#[derive(Default, Clone, Copy)]
struct FofState {
    next_saw_sample: i32,
    previous_sample: i16,
    svf_lp: [i32; NUM_FORMANTS],
    svf_bp: [i32; NUM_FORMANTS],
}
#[derive(Default, Clone, Copy)]
struct ToyState {
    held_sample: u8,
    decimation_counter: u16,
}
#[derive(Default, Clone, Copy)]
struct SvfState {
    bp: i32,
    lp: i32,
}
#[derive(Default, Clone, Copy)]
struct DigitalModulationState {
    symbol_phase: u32,
    symbol_count: u16,
    filter_state: i32,
    data_byte: u8,
}
#[derive(Default, Clone, Copy)]
struct ClockedNoiseState {
    cycle_phase: u32,
    cycle_phase_increment: u32,
    rng_state: u32,
    seed: i32,
    sample: i16,
}
#[derive(Default, Clone, Copy)]
struct HatState {
    phase: [u32; 6],
    rng_state: u32,
}

#[derive(Default, Clone, Copy)]
struct State {
    res: ResoSquareState,
    vow: VowelSynthesizerState,
    saw: SawSwarmState,
    plk: [PluckState; 4],
    ffm: FeedbackFmState,
    pno: ParticleNoiseState,
    phy: PhysicalModellingState,
    grain: [Grain; 4],
    fof: FofState,
    toy: ToyState,
    svf: SvfState,
    add: AdditiveState,
    hrm: [i32; NUM_ADDITIVE_HARMONICS],
    dmd: DigitalModulationState,
    clk: ClockedNoiseState,
    hat: HatState,
    modulator_phase: u32,
}

/// The `delay_lines_` union: 16384 bytes viewed as int16 or int8.
struct DelayLines(Box<[i16; COMB_DELAY_LENGTH]>);

impl DelayLines {
    #[inline(always)]
    fn i8_at(&self, byte: isize) -> i8 {
        let w = self.0[byte as usize >> 1] as u16;
        (if byte & 1 == 0 { w & 0xff } else { w >> 8 }) as u8 as i8
    }
    #[inline(always)]
    fn set_i8(&mut self, byte: usize, v: i8) {
        let w = &mut self.0[byte >> 1];
        let u = *w as u16;
        *w = if byte & 1 == 0 { (u & 0xff00) | v as u8 as u16 } else { (u & 0x00ff) | ((v as u8 as u16) << 8) } as i16;
    }
    fn clear_bytes(&mut self, from: usize, len: usize) {
        for b in from..from + len {
            self.set_i8(b, 0);
        }
    }
}

const BRIDGE: usize = 0;
const NECK: usize = WG_BRIDGE_LENGTH;
const JET: usize = 0;
const FBORE: usize = WG_JET_LENGTH;

pub struct DigitalOscillator {
    phase: u32,
    phase_increment: u32,
    delay: u32,
    parameter: [i16; 2],
    previous_parameter: [i16; 2],
    smoothed_parameter: i32,
    pitch: i16,
    active_voice: u8,
    init: bool,
    strike: bool,
    shape: u8,
    previous_shape: u8,
    state: State,
    pulse: [Excitation; 4],
    svf: [Svf; 3],
    dl: DelayLines,
}

impl Default for DigitalOscillator {
    fn default() -> Self {
        DigitalOscillator {
            phase: 0,
            phase_increment: 0,
            delay: 0,
            parameter: [0; 2],
            previous_parameter: [0; 2],
            smoothed_parameter: 0,
            pitch: 0,
            active_voice: 0,
            init: false,
            strike: false,
            shape: 0,
            previous_shape: 0,
            state: State::default(),
            pulse: Default::default(),
            svf: Default::default(),
            dl: DelayLines(Box::new([0; COMB_DELAY_LENGTH])),
        }
    }
}

pub fn compute_phase_increment(midi_pitch: i16) -> u32 {
    let mut midi_pitch = midi_pitch as i32;
    if midi_pitch >= PITCH_TABLE_START {
        midi_pitch = PITCH_TABLE_START - 1;
    }
    let mut ref_pitch = midi_pitch - PITCH_TABLE_START;
    let mut num_shifts = 0u32;
    while ref_pitch < 0 {
        ref_pitch += OCTAVE;
        num_shifts += 1;
    }
    let a = LUT_OSCILLATOR_INCREMENTS[(ref_pitch >> 4) as usize];
    let b = LUT_OSCILLATOR_INCREMENTS[(ref_pitch >> 4) as usize + 1];
    let pi = a.wrapping_add(((b.wrapping_sub(a) as i32).wrapping_mul(ref_pitch & 0xf) >> 4) as u32);
    pi.wrapping_shr(num_shifts)
}

fn compute_delay(midi_pitch: i16) -> u32 {
    let mut midi_pitch = midi_pitch as i32;
    if midi_pitch >= HIGHEST_NOTE - OCTAVE {
        midi_pitch = HIGHEST_NOTE - OCTAVE;
    }
    let mut ref_pitch = midi_pitch - PITCH_TABLE_START;
    let mut num_shifts = 0u32;
    while ref_pitch < 0 {
        ref_pitch += OCTAVE;
        num_shifts += 1;
    }
    let a = LUT_OSCILLATOR_DELAYS[(ref_pitch >> 4) as usize];
    let b = LUT_OSCILLATOR_DELAYS[(ref_pitch >> 4) as usize + 1];
    let delay = a.wrapping_add(((b.wrapping_sub(a) as i32).wrapping_mul(ref_pitch & 0xf) >> 4) as u32);
    delay.wrapping_shr(12u32.wrapping_sub(num_shifts))
}

#[inline(always)]
fn cpi(p: i32) -> u32 {
    compute_phase_increment(p as i16)
}

#[inline(always)]
fn sine(phase: u32) -> i32 {
    interp824_i16(&WAV_SINE, phase) as i32
}

#[inline(always)]
fn overdrive(x: i32) -> i16 {
    interp88_i16(&WS_MODERATE_OVERDRIVE, (x + 32768) as u16)
}

#[inline(always)]
fn rnd_sample() -> i32 {
    Random::get_sample() as i32
}

static PHASE_RESET: [u32; 4] = [0, 0x8000_0000, 0x4000_0000, 0x8000_0000];

struct Phoneme {
    formant_frequency: [u8; 3],
    formant_amplitude: [u8; 3],
}
const fn ph(f: [u8; 3], a: [u8; 3]) -> Phoneme {
    Phoneme { formant_frequency: f, formant_amplitude: a }
}
static VOWELS_DATA: [Phoneme; 9] = [
    ph([27, 40, 89], [15, 13, 1]),
    ph([18, 51, 62], [13, 12, 6]),
    ph([15, 69, 93], [14, 12, 7]),
    ph([10, 84, 110], [13, 10, 8]),
    ph([23, 44, 87], [15, 12, 1]),
    ph([13, 29, 80], [13, 8, 0]),
    ph([6, 46, 81], [12, 3, 0]),
    ph([9, 51, 95], [15, 3, 0]),
    ph([6, 73, 99], [7, 3, 14]),
];
static CONSONANT_DATA: [Phoneme; 8] = [
    ph([6, 54, 121], [9, 9, 0]),
    ph([18, 50, 51], [12, 10, 5]),
    ph([11, 24, 70], [13, 8, 0]),
    ph([15, 69, 74], [14, 12, 7]),
    ph([16, 37, 111], [14, 8, 1]),
    ph([18, 51, 62], [14, 12, 6]),
    ph([6, 26, 81], [5, 5, 5]),
    ph([6, 73, 99], [7, 10, 14]),
];

type FormantTable = [[[i16; NUM_FORMANTS]; NUM_FORMANTS]; NUM_FORMANTS];

static FORMANT_F_DATA: FormantTable = [
    [[9519, 10738, 12448, 12636, 12892], [8620, 11720, 12591, 12932, 13158], [7579, 11891, 12768, 13122, 13323], [8620, 10013, 12591, 12768, 13010], [8324, 9519, 12591, 12831, 13048]],
    [[9696, 10821, 12810, 13010, 13263], [8620, 11827, 12768, 13228, 13477], [7908, 12038, 12932, 13263, 13452], [8620, 10156, 12768, 12932, 13085], [8324, 9519, 12852, 13010, 13296]],
    [[9730, 10902, 12892, 13085, 13330], [8832, 11953, 12852, 13085, 13296], [7749, 12014, 13010, 13330, 13483], [8781, 10211, 12852, 13085, 13296], [8448, 9627, 12892, 13085, 13363]],
    [[10156, 10960, 12932, 13427, 14195], [8620, 11692, 12852, 13296, 14195], [8324, 11827, 12852, 13550, 14195], [8881, 10156, 12956, 13427, 14195], [8160, 9860, 12708, 13427, 14195]],
    [[10156, 10960, 13010, 13667, 14195], [8324, 12187, 12932, 13489, 14195], [7749, 12337, 13048, 13667, 14195], [8881, 10156, 12956, 13609, 14195], [8160, 9860, 12852, 13609, 14195]],
];
static FORMANT_A_DATA: FormantTable = [
    [[16384, 7318, 5813, 5813, 1638], [16384, 4115, 5813, 4115, 2062], [16384, 518, 2596, 1301, 652], [16384, 4617, 1460, 1638, 163], [16384, 1638, 411, 652, 259]],
    [[16384, 8211, 7318, 6522, 1301], [16384, 3269, 4115, 3269, 1638], [16384, 2913, 2062, 1638, 518], [16384, 5181, 4115, 4115, 821], [16384, 1638, 2314, 3269, 821]],
    [[16384, 8211, 1159, 1033, 206], [16384, 3269, 2062, 1638, 1638], [16384, 1033, 1033, 259, 259], [16384, 5181, 821, 1301, 326], [16384, 1638, 1159, 518, 326]],
    [[16384, 10337, 1638, 259, 16], [16384, 1033, 518, 291, 16], [16384, 1638, 518, 259, 16], [16384, 5813, 2596, 652, 29], [16384, 4115, 518, 163, 10]],
    [[16384, 8211, 411, 1638, 51], [16384, 1638, 2913, 163, 25], [16384, 4115, 821, 821, 103], [16384, 4617, 1301, 1301, 51], [16384, 2596, 291, 163, 16]],
];

static BELL_PARTIALS: [i16; 11] = [-1284, -1283, -184, -183, 385, 1175, 1536, 2233, 2434, 2934, 3110];
static BELL_PARTIAL_AMPLITUDES: [i16; 11] = [8192, 5488, 8192, 14745, 21872, 13680, 11960, 10895, 10895, 6144, 10895];
static BELL_PARTIAL_DECAY_LONG: [u16; 11] = [65533, 65533, 65533, 65532, 65531, 65531, 65530, 65529, 65527, 65523, 65519];
static BELL_PARTIAL_DECAY_SHORT: [u16; 11] = [65308, 65283, 65186, 65123, 64839, 64889, 64632, 64409, 64038, 63302, 62575];
static DRUM_PARTIALS: [i16; 6] = [0, 0, 1041, 1747, 1846, 3072];
static DRUM_PARTIAL_AMPLITUDE: [i16; 6] = [16986, 2654, 3981, 5308, 3981, 2985];
static DRUM_PARTIAL_DECAY_LONG: [u16; 6] = [65533, 65531, 65531, 65531, 65531, 65516];
static DRUM_PARTIAL_DECAY_SHORT: [u16; 6] = [65083, 64715, 64715, 64715, 64715, 62312];

const BRIDGE_LP_GAIN: i32 = 14008;
const BRIDGE_LP_POLE1: i32 = 18022;
const BIQUAD_GAIN: i32 = 6553;
const BIQUAD_POLE1: i32 = 6948;
const BIQUAD_POLE2: i32 = -2959;

const BREATH_PRESSURE: i32 = 26214;
const REFLECTION_COEFFICIENT: i32 = -3891;
const REED_SLOPE: i32 = -1229;
const REED_OFFSET: i32 = 22938;
const DC_BLOCKING_POLE: i32 = 4055; // 0.99 * 4096 truncated

struct WavetableDefinition {
    num_steps: u8,
    wave_index: [u8; 17],
}
const fn wt(num_steps: u8, w: &[u8]) -> WavetableDefinition {
    let mut wave_index = [0u8; 17];
    let mut i = 0;
    while i < w.len() {
        wave_index[i] = w[i];
        i += 1;
    }
    WavetableDefinition { num_steps, wave_index }
}
static WAVETABLE_DEFINITIONS: [WavetableDefinition; 20] = [
    wt(16, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15]),
    wt(16, &[16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 31]),
    wt(16, &[32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 47]),
    wt(16, &[48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 63]),
    wt(16, &[64, 65, 66, 67, 68, 68, 69, 70, 71, 72, 73, 73, 74, 75, 75, 76, 76]),
    wt(16, &[77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 92]),
    wt(16, &[93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 108]),
    wt(16, &[109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 124]),
    wt(16, &[125, 126, 127, 128, 129, 130, 131, 132, 132, 132, 132, 132, 132, 132, 132, 132, 132]),
    wt(16, &[133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 144, 144, 145, 145, 145]),
    wt(16, &[146, 147, 148, 149, 150, 151, 151, 151, 152, 152, 152, 152, 153, 153, 153, 153, 153]),
    wt(8, &[154, 154, 154, 154, 154, 154, 155, 156, 156]),
    wt(16, &[176, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 171]),
    wt(16, &[172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 187]),
    wt(16, &[176, 188, 189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 202]),
    wt(16, &[203, 205, 204, 205, 212, 206, 207, 208, 208, 209, 210, 210, 211, 211, 212, 212, 212]),
    wt(8, &[213, 213, 213, 214, 215, 216, 217, 218, 219]),
    wt(16, &[220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 230, 231, 232, 233, 234, 235, 235]),
    wt(16, &[236, 237, 238, 239, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 251]),
    wt(4, &[252, 253, 254, 255, 254]),
];

static WAVE_LINE: [u8; 64] = [
    187, 179, 154, 155, 135, 134, 137, 19, 24, 3, 8, 66, 79, 25, 180, 174, 64,
    127, 198, 15, 10, 7, 11, 0, 191, 192, 115, 238, 237, 236, 241, 47, 70, 76,
    235, 26, 133, 208, 34, 175, 183, 146, 147, 148, 150, 151, 152, 153, 117,
    138, 32, 33, 35, 125, 199, 201, 30, 31, 193, 27, 29, 21, 18, 182,
];
/// `wave_line[64]` is read past the end at full timbre; in the reference build the next byte
/// in .rodata is `wavetable_definitions[0].num_steps`.
#[inline(always)]
fn wave_line(i: usize) -> u8 {
    if i < 64 { WAVE_LINE[i] } else { 16 }
}
static MINI_WAVE_LINE: [u8; 33] = [
    157, 161, 171, 188, 189, 191, 192, 193, 196, 198, 201, 234, 232,
    229, 226, 224, 1, 2, 3, 4, 5, 8, 12, 32, 36, 42, 47, 252, 254, 141, 139,
    135, 174,
];

static CHORDS: [[u16; 3]; 17] = [
    [2, 4, 6],
    [16, 32, 48],
    [2 * 128, 7 * 128, 12 * 128],
    [3 * 128, 7 * 128, 10 * 128],
    [3 * 128, 7 * 128, 12 * 128],
    [3 * 128, 7 * 128, 14 * 128],
    [3 * 128, 7 * 128, 17 * 128],
    [7 * 128, 12 * 128, 19 * 128],
    [7 * 128, 3 + 12 * 128, 5 + 19 * 128],
    [4 * 128, 7 * 128, 17 * 128],
    [4 * 128, 7 * 128, 14 * 128],
    [4 * 128, 7 * 128, 12 * 128],
    [4 * 128, 7 * 128, 11 * 128],
    [5 * 128, 7 * 128, 12 * 128],
    [4, 7 * 128, 12 * 128],
    [4, 4 + 12 * 128, 12 * 128],
    [4, 4 + 12 * 128, 12 * 128],
];

const PARTICLE_NOISE_DECAY: i32 = 64763;
const RESONANCE_SQUARED: i32 = 32506; // 32768 * 0.996 * 0.996
const RESONANCE_FACTOR: i32 = 32636; // 32768 * 0.996

static CONSTELLATION_Q: [i32; 4] = [23100, -23100, -23100, 23100];
static CONSTELLATION_I: [i32; 4] = [23100, 23100, -23100, -23100];

fn interpolate_formant_parameter(table: &FormantTable, x: i16, y: i16, formant: usize) -> i16 {
    let x_index = (x >> 13) as u16 as usize;
    let x_mix = (x as i32) << 3 & 0xffff;
    let y_index = (y >> 13) as u16 as usize;
    let y_mix = (y as i32) << 3 & 0xffff;
    let mut a = table[x_index][y_index][formant];
    let b = table[x_index + 1][y_index][formant];
    let mut c = table[x_index][y_index + 1][formant];
    let d = table[x_index + 1][y_index + 1][formant];
    a = (a as i32 + ((b as i32 - a as i32) * x_mix >> 16)) as i16;
    c = (c as i32 + ((d as i32 - c as i32) * x_mix >> 16)) as i16;
    (a as i32 + ((c as i32 - a as i32) * y_mix >> 16)) as i16
}

impl DigitalOscillator {
    pub fn init(&mut self) {
        self.state = State::default();
        for p in self.pulse.iter_mut() {
            p.init();
        }
        for s in self.svf.iter_mut() {
            s.init();
        }
        self.phase = 0;
        self.strike = true;
        self.init = true;
    }
    pub fn set_shape(&mut self, shape: u8) {
        self.shape = shape;
    }
    pub fn set_pitch(&mut self, pitch: i16) {
        if self.pitch > (90 << 7) && pitch > (90 << 7) {
            self.pitch = ((self.pitch as i32 + pitch as i32) >> 1) as i16;
        } else {
            self.pitch = pitch;
        }
    }
    pub fn set_parameters(&mut self, p1: i16, p2: i16) {
        self.parameter = [p1, p2];
    }
    pub fn strike(&mut self) {
        self.strike = true;
    }

    pub fn render(&mut self, sync: &[u8], buffer: &mut [i16]) {
        if self.shape >= OSC_SHAPE_FM && self.shape <= OSC_SHAPE_CHAOTIC_FEEDBACK_FM {
            let integral = (self.parameter[1] >> 8) as u16 as usize;
            let fractional = (self.parameter[1] & 255) as i32;
            let a = LUT_FM_FREQUENCY_QUANTIZER[integral] as i16 as i32;
            let b = LUT_FM_FREQUENCY_QUANTIZER[integral + 1] as i16 as i32;
            self.parameter[1] = (a + ((b - a) * fractional >> 8)) as i16;
        }
        if self.shape != self.previous_shape {
            self.init();
            self.previous_shape = self.shape;
            self.init = true;
        }
        self.phase_increment = compute_phase_increment(self.pitch);
        self.delay = compute_delay(self.pitch);
        if self.pitch as i32 > HIGHEST_NOTE {
            self.pitch = HIGHEST_NOTE as i16;
        } else if self.pitch < 0 {
            self.pitch = 0;
        }
        match self.shape {
            0 => self.render_triple_ring_mod(sync, buffer),
            1 => self.render_saw_swarm(sync, buffer),
            2 => self.render_comb(sync, buffer),
            3 => self.render_toy(sync, buffer),
            4..=7 => self.render_digital_filter(sync, buffer),
            8 => self.render_vosim(sync, buffer),
            9 => self.render_vowel(sync, buffer),
            10 => self.render_vowel_fof(sync, buffer),
            11 => self.render_harmonics(sync, buffer),
            12 => self.render_fm(sync, buffer),
            13 => self.render_feedback_fm(sync, buffer),
            14 => self.render_chaotic_feedback_fm(sync, buffer),
            15 => self.render_plucked(sync, buffer),
            16 => self.render_bowed(sync, buffer),
            17 => self.render_blown(sync, buffer),
            18 => self.render_fluted(sync, buffer),
            19 => self.render_struck_bell(sync, buffer),
            20 => self.render_struck_drum(sync, buffer),
            21 => self.render_kick(sync, buffer),
            22 => self.render_cymbal(sync, buffer),
            23 => self.render_snare(sync, buffer),
            24 => self.render_wavetables(sync, buffer),
            25 => self.render_wave_map(sync, buffer),
            26 => self.render_wave_line(sync, buffer),
            27 => self.render_wave_paraphonic(sync, buffer),
            28 => self.render_filtered_noise(sync, buffer),
            29 => self.render_twin_peaks_noise(sync, buffer),
            30 => self.render_clocked_noise(sync, buffer),
            31 => self.render_granular_cloud(sync, buffer),
            32 => self.render_particle_noise(sync, buffer),
            33 => self.render_digital_modulation(sync, buffer),
            _ => self.render_question_mark(sync, buffer),
        }
    }

    fn render_triple_ring_mod(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let mut phase = self.phase.wrapping_add(1 << 30);
        let increment = self.phase_increment;
        let mut mp = self.state.vow.formant_phase[0];
        let mut mp2 = self.state.vow.formant_phase[1];
        let mpi = cpi(self.pitch as i32 + ((self.parameter[0] as i32 - 16384) >> 2));
        let mpi2 = cpi(self.pitch as i32 + ((self.parameter[1] as i32 - 16384) >> 2));
        for n in 0..buffer.len() {
            phase = phase.wrapping_add(increment);
            if sync[n] != 0 {
                phase = 0;
                mp = 0;
                mp2 = 0;
            }
            mp = mp.wrapping_add(mpi);
            mp2 = mp2.wrapping_add(mpi2);
            let mut result = sine(phase) as i16;
            result = ((result as i32 * sine(mp)) >> 16) as i16;
            result = ((result as i32 * sine(mp2)) >> 16) as i16;
            buffer[n] = overdrive(result as i32);
        }
        self.phase = phase.wrapping_sub(1 << 30);
        self.state.vow.formant_phase[0] = mp;
        self.state.vow.formant_phase[1] = mp2;
    }

    fn render_saw_swarm(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let mut detune = self.parameter[0] as i32 + 1024;
        detune = (detune * detune) >> 9;
        let mut increments = [0u32; 7];
        for i in 0..7i32 {
            let saw_detune = detune.wrapping_mul(i - 3);
            let detune_integral = saw_detune >> 16;
            let detune_fractional = saw_detune & 0xffff;
            let increment_a = cpi(self.pitch as i32 + detune_integral) as i32;
            let increment_b = cpi(self.pitch as i32 + detune_integral + 1) as i32;
            increments[i as usize] =
                increment_a.wrapping_add((increment_b.wrapping_sub(increment_a)).wrapping_mul(detune_fractional) >> 16) as u32;
        }
        if self.strike {
            for i in 0..6 {
                self.state.saw.phase[i] = Random::get_word();
            }
            self.strike = false;
        }
        let p1 = self.parameter[1] as i32;
        let mut hp_cutoff = self.pitch as i32;
        if p1 < 10922 {
            hp_cutoff += ((p1 - 10922) * 24) >> 5;
        } else {
            hp_cutoff += ((p1 - 10922) * 12) >> 5;
        }
        let hp_cutoff = hp_cutoff.clamp(0, 32767);
        let f = interp824_u16(&LUT_SVF_CUTOFF, (hp_cutoff << 17) as u32) as i32;
        let damp = LUT_SVF_DAMP[0] as i32;
        let mut bp = self.state.saw.bp;
        let mut lp = self.state.saw.lp;
        let s = &mut self.state.saw;
        for n in 0..buffer.len() {
            if sync[n] != 0 {
                s.phase = [0; 6];
            }
            self.phase = self.phase.wrapping_add(increments[0]);
            for k in 0..6 {
                s.phase[k] = s.phase[k].wrapping_add(increments[k + 1]);
            }
            let mut sample: i32 = -28672;
            sample += (self.phase >> 19) as i32;
            for k in 0..6 {
                sample += (s.phase[k] >> 19) as i32;
            }
            let sample = overdrive(sample) as i32;
            let notch = sample.wrapping_sub(bp.wrapping_mul(damp) >> 15);
            lp = clip(lp.wrapping_add(f.wrapping_mul(bp) >> 15));
            let hp = notch.wrapping_sub(lp);
            bp = bp.wrapping_add(f.wrapping_mul(hp) >> 15);
            buffer[n] = clip(hp) as i16;
        }
        s.lp = lp;
        s.bp = bp;
    }

    fn render_comb(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let pitch = self.pitch as i32 + ((self.parameter[0] as i32 - 16384) >> 1);
        let mut filtered_pitch = self.state.ffm.previous_sample as i32;
        filtered_pitch = (15 * filtered_pitch + pitch) >> 4;
        self.state.ffm.previous_sample = filtered_pitch as i16;
        let mut delay = compute_delay(filtered_pitch as i16);
        if delay > (COMB_DELAY_LENGTH as u32) << 16 {
            delay = (COMB_DELAY_LENGTH as u32) << 16;
        }
        let delay_integral = delay >> 16;
        let delay_fractional = (delay & 0xffff) as i32;
        let mut resonance = ((self.parameter[1] as i32) << 1) as i16 as i32 - 32768;
        resonance = overdrive(resonance as i16 as i32) as i32;
        let mut delay_ptr = self.phase % COMB_DELAY_LENGTH as u32;
        let dl = &mut self.dl.0;
        for n in 0..buffer.len() {
            let input = buffer[n] as i32;
            let offset = delay_ptr + 2 * COMB_DELAY_LENGTH as u32 - delay_integral;
            let a = dl[(offset % COMB_DELAY_LENGTH as u32) as usize] as i32;
            let b = dl[(offset.wrapping_sub(1) % COMB_DELAY_LENGTH as u32) as usize] as i32;
            let delayed_sample = a + (((b - a) * (delay_fractional >> 1)) >> 15);
            let feedback = clip((delayed_sample * resonance >> 15) + (input >> 1));
            dl[delay_ptr as usize] = feedback as i16;
            let out = clip((input + (delayed_sample << 1)) >> 1);
            buffer[n] = out as i16;
            delay_ptr = (delay_ptr + 1) % COMB_DELAY_LENGTH as u32;
        }
        self.phase = delay_ptr;
    }

    fn render_toy(&mut self, sync: &[u8], buffer: &mut [i16]) {
        self.phase_increment >>= 2;
        let phase_increment = self.phase_increment;
        let mut phase = self.phase;
        let mut decimation_counter = self.state.toy.decimation_counter;
        let decimation_count = (512 - (self.parameter[0] as i32 >> 6)) as u16;
        let mut held_sample = self.state.toy.held_sample;
        for n in 0..buffer.len() {
            let mut filtered_sample: i32 = 0;
            if sync[n] != 0 {
                phase = 0;
            }
            for tap in 0..4 {
                phase = phase.wrapping_add(phase_increment);
                if decimation_counter >= decimation_count {
                    let x = (self.parameter[1] >> 8) as u8 as i32;
                    held_sample = ((((phase >> 24) as i32 ^ (x << 1)) & !x) + (x >> 1)) as u8;
                    decimation_counter = 0;
                }
                filtered_sample = filtered_sample.wrapping_add(FIR4_COEFFICIENTS[tap].wrapping_mul(held_sample as u32) as i32);
                decimation_counter = decimation_counter.wrapping_add(1);
            }
            buffer[n] = ((filtered_sample >> 8) as u32).wrapping_sub(FIR4_DC_OFFSET) as i16;
        }
        self.state.toy.held_sample = held_sample;
        self.state.toy.decimation_counter = decimation_counter;
        self.phase = phase;
    }

    fn render_digital_filter(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut shifted_pitch = (self.pitch as i32 + ((self.parameter[0] as i32 - 2048) >> 1)) as i16;
        if shifted_pitch > 16383 {
            shifted_pitch = 16383;
        }
        let r = &mut self.state.res;
        let mut modulator_phase = r.modulator_phase;
        let mut square_modulator_phase = r.square_modulator_phase;
        let mut square_integrator = r.integrator;
        let filter_type = self.shape.wrapping_sub(OSC_SHAPE_DIGITAL_FILTER_LP);
        let mut mpi = r.modulator_phase_increment;
        let target_increment = compute_phase_increment(shifted_pitch);
        let mpii = if mpi < target_increment {
            (target_increment - mpi) / size as u32
        } else {
            !((mpi - target_increment) / size as u32)
        };
        let p1 = self.parameter[1] as i32;
        for n in 0..size {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            mpi = mpi.wrapping_add(mpii);
            modulator_phase = modulator_phase.wrapping_add(mpi);
            let integrator_gain = (mpi >> 14) as u16 as i32;
            if sync[n] != 0 {
                r.polarity = true;
                self.phase = 0;
                modulator_phase = 0;
                square_modulator_phase = 0;
                square_integrator = 0;
            }
            square_modulator_phase = square_modulator_phase.wrapping_add(mpi);
            if self.phase < self.phase_increment {
                modulator_phase = PHASE_RESET[filter_type as usize];
            }
            if (self.phase << 1) < (self.phase_increment << 1) {
                r.polarity = !r.polarity;
                square_modulator_phase = PHASE_RESET[(filter_type as usize & 1) + 2];
            }
            let carrier = sine(modulator_phase);
            let square_carrier = sine(square_modulator_phase);
            let saw = !(self.phase >> 16) as u16;
            let double_saw = !(self.phase >> 15) as u16;
            let triangle = ((self.phase >> 15) ^ (if self.phase & 0x8000_0000 != 0 { 0xffff } else { 0 })) as u16;
            let window = if p1 < 16384 { saw } else { triangle } as i32;
            let mut pulse = square_carrier.wrapping_mul(double_saw as i32) >> 16;
            if r.polarity {
                pulse = -pulse;
            }
            square_integrator = clip(square_integrator.wrapping_add(pulse.wrapping_mul(integrator_gain) >> 16));
            let saw_tri_signal: i16;
            let mut square_signal: i16;
            if filter_type & 2 != 0 {
                saw_tri_signal = (carrier.wrapping_mul(window) >> 16) as i16;
                square_signal = pulse as i16;
            } else {
                saw_tri_signal = ((window.wrapping_mul(carrier + 32768) >> 16) - 32768) as i16;
                square_signal = square_integrator as i16;
                if filter_type == 1 {
                    square_signal = ((pulse + square_integrator) >> 1) as i16;
                }
            }
            let balance = ((if p1 < 16384 { p1 } else { !p1 }) << 2) as u16;
            buffer[n] = mix(saw_tri_signal, square_signal, balance);
        }
        r.modulator_phase = modulator_phase;
        r.square_modulator_phase = square_modulator_phase;
        r.integrator = square_integrator;
        r.modulator_phase_increment = mpi;
    }

    fn render_vosim(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let v = &mut self.state.vow;
        for i in 0..2 {
            v.formant_increment[i] = cpi(self.parameter[i] as i32 >> 1);
        }
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
            }
            let mut sample: i32 = 16384 + 8192;
            v.formant_phase[0] = v.formant_phase[0].wrapping_add(v.formant_increment[0]);
            sample += sine(v.formant_phase[0]) >> 1;
            v.formant_phase[1] = v.formant_phase[1].wrapping_add(v.formant_increment[1]);
            sample += sine(v.formant_phase[1]) >> 2;
            sample = sample.wrapping_mul((interp824_u16(&LUT_BELL, self.phase) >> 1) as i32) >> 15;
            if self.phase < self.phase_increment {
                v.formant_phase[0] = 0;
                v.formant_phase[1] = 0;
                sample = 0;
            }
            sample -= 16384 + 8192;
            buffer[n] = sample as i16;
        }
    }

    fn render_vowel(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let p0 = self.parameter[0] as i32;
        let vowel_index = (p0 >> 12) as usize;
        let balance = (p0 & 0x0fff) as i32;
        let formant_shift = (200 + (self.parameter[1] as i32 >> 6)) as u16;
        let v = &mut self.state.vow;
        if self.strike {
            self.strike = false;
            v.consonant_frames = 160;
            let index = ((rnd_sample() + 1) & 7) as usize;
            for i in 0..3 {
                v.formant_increment[i] = (CONSONANT_DATA[index].formant_frequency[i] as u32)
                    .wrapping_mul(0x1000)
                    .wrapping_mul(formant_shift as u32);
                v.formant_amplitude[i] = CONSONANT_DATA[index].formant_amplitude[i] as u32;
            }
            v.noise = if index >= 6 { 4095 } else { 0 };
        }
        if v.consonant_frames != 0 {
            v.consonant_frames -= 1;
        } else {
            for i in 0..3 {
                v.formant_increment[i] = ((VOWELS_DATA[vowel_index].formant_frequency[i] as i32 * (0x1000 - balance)
                    + VOWELS_DATA[vowel_index + 1].formant_frequency[i] as i32 * balance)
                    .wrapping_mul(formant_shift as i32)) as u32;
                v.formant_amplitude[i] = ((VOWELS_DATA[vowel_index].formant_amplitude[i] as i32 * (0x1000 - balance)
                    + VOWELS_DATA[vowel_index + 1].formant_amplitude[i] as i32 * balance)
                    >> 12) as u32;
            }
            v.noise = 0;
        }
        let noise = v.noise as i32;
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            let mut sample: i16 = 0;
            v.formant_phase[0] = v.formant_phase[0].wrapping_add(v.formant_increment[0]);
            let phaselet = ((v.formant_phase[0] >> 24) & 0xf0) as usize;
            sample = sample.wrapping_add(WAV_FORMANT_SINE[phaselet | v.formant_amplitude[0] as usize]);
            v.formant_phase[1] = v.formant_phase[1].wrapping_add(v.formant_increment[1]);
            let phaselet = ((v.formant_phase[1] >> 24) & 0xf0) as usize;
            sample = sample.wrapping_add(WAV_FORMANT_SINE[phaselet | v.formant_amplitude[1] as usize]);
            v.formant_phase[2] = v.formant_phase[2].wrapping_add(v.formant_increment[2]);
            let phaselet = ((v.formant_phase[2] >> 24) & 0xf0) as usize;
            sample = sample.wrapping_add(WAV_FORMANT_SQUARE[phaselet | v.formant_amplitude[2] as usize]);
            sample = (sample as i32 as u32).wrapping_mul(255 - (self.phase >> 24)) as i16;
            let phase_noise = rnd_sample().wrapping_mul(noise);
            if self.phase.wrapping_add(phase_noise as u32) < self.phase_increment {
                v.formant_phase = [0; 3];
                sample = 0;
            }
            buffer[n] = overdrive(sample as i32);
        }
    }

    fn render_vowel_fof(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let mut amplitudes = [0i16; NUM_FORMANTS];
        let mut svf_lp = [0i32; NUM_FORMANTS];
        let mut svf_bp = [0i32; NUM_FORMANTS];
        let mut svf_f = [0i16; NUM_FORMANTS];
        for i in 0..NUM_FORMANTS {
            let frequency = interpolate_formant_parameter(&FORMANT_F_DATA, self.parameter[1], self.parameter[0], i) as i32 + (12 << 7);
            svf_f[i] = interp824_u16(&LUT_SVF_CUTOFF, frequency.wrapping_shl(17) as u32) as i16;
            amplitudes[i] = interpolate_formant_parameter(&FORMANT_A_DATA, self.parameter[1], self.parameter[0], i);
            if self.init {
                svf_lp[i] = 0;
                svf_bp[i] = 0;
            } else {
                svf_lp[i] = self.state.fof.svf_lp[i];
                svf_bp[i] = self.state.fof.svf_bp[i];
            }
        }
        if self.init {
            self.init = false;
        }
        let mut phase = self.phase;
        let mut previous_sample = self.state.fof.previous_sample as i32;
        let mut next_saw_sample = self.state.fof.next_saw_sample;
        let increment = self.phase_increment << 1;
        let mut n = 0;
        while n < buffer.len() {
            let mut this_saw_sample = next_saw_sample;
            next_saw_sample = 0;
            phase = phase.wrapping_add(increment);
            if phase < increment {
                let mut t = udiv(phase, increment >> 16);
                if t > 65535 {
                    t = 65535;
                }
                this_saw_sample -= (t * t >> 18) as i32;
                t = 65535 - t;
                next_saw_sample -= -((t * t >> 18) as i32);
            }
            next_saw_sample += (phase >> 17) as i32;
            let input = this_saw_sample;
            let mut out: i32 = 0;
            for i in 0..5 {
                let f = svf_f[i] as i32;
                let notch = input - (svf_bp[i] >> 6);
                svf_lp[i] = clip(svf_lp[i].wrapping_add(f.wrapping_mul(svf_bp[i]) >> 15));
                let hp = notch - svf_lp[i];
                svf_bp[i] = clip(svf_bp[i].wrapping_add(f.wrapping_mul(hp) >> 15));
                out += svf_bp[i] * amplitudes[0] as i32 >> 17;
            }
            let out = clip(out);
            buffer[n] = ((out + previous_sample) >> 1) as i16;
            buffer[n + 1] = out as i16;
            previous_sample = out;
            n += 2;
        }
        self.phase = phase;
        self.state.fof.next_saw_sample = next_saw_sample;
        self.state.fof.previous_sample = previous_sample as i16;
        self.state.fof.svf_lp = svf_lp;
        self.state.fof.svf_bp = svf_bp;
    }

    fn render_fm(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut modulator_phase = self.state.modulator_phase;
        let mpi = cpi((12 << 7) + self.pitch as i32 + ((self.parameter[1] as i32 - 16384) >> 1)) >> 1;
        let mut pi = ParamInterp::new(self.previous_parameter[0], self.parameter[0], size);
        for n in 0..size {
            let parameter_0 = pi.next();
            self.phase = self.phase.wrapping_add(self.phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
                modulator_phase = 0;
            }
            modulator_phase = modulator_phase.wrapping_add(mpi);
            let pm = (sine(modulator_phase).wrapping_mul(parameter_0)).wrapping_shl(2) as u32;
            buffer[n] = sine(self.phase.wrapping_add(pm)) as i16;
        }
        self.previous_parameter[0] = self.parameter[0];
        self.state.modulator_phase = modulator_phase;
    }

    fn render_feedback_fm(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mut previous_sample = self.state.ffm.previous_sample;
        let mut modulator_phase = self.state.ffm.modulator_phase;
        let mut attenuation = self.pitch as i32 - (72 << 7) + ((self.parameter[1] as i32 - 16384) >> 1);
        attenuation = (32767 - attenuation * 4).clamp(0, 32767);
        let mpi = cpi((12 << 7) + self.pitch as i32 + ((self.parameter[1] as i32 - 16384) >> 1)) >> 1;
        let mut pi = ParamInterp::new(self.previous_parameter[0], self.parameter[0], size);
        for n in 0..size {
            let parameter_0 = pi.next();
            self.phase = self.phase.wrapping_add(self.phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
                modulator_phase = 0;
            }
            modulator_phase = modulator_phase.wrapping_add(mpi);
            let p = parameter_0.wrapping_mul(attenuation) >> 15;
            let mut pm = (previous_sample as i32) << 14;
            pm = sine(modulator_phase.wrapping_add(pm as u32)).wrapping_mul(p).wrapping_shl(1);
            previous_sample = sine(self.phase.wrapping_add(pm as u32)) as i16;
            buffer[n] = previous_sample;
        }
        self.previous_parameter[0] = self.parameter[0];
        self.state.ffm.previous_sample = previous_sample;
        self.state.ffm.modulator_phase = modulator_phase;
    }

    fn render_chaotic_feedback_fm(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let mpi = cpi((12 << 7) + self.pitch as i32 + ((self.parameter[1] as i32 - 16384) >> 1)) >> 1;
        let mut previous_sample = self.state.ffm.previous_sample;
        let mut modulator_phase = self.state.ffm.modulator_phase;
        let mut pi = ParamInterp::new(self.previous_parameter[0], self.parameter[0], size);
        for n in 0..size {
            let parameter_0 = pi.next();
            self.phase = self.phase.wrapping_add(self.phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
                modulator_phase = 0;
            }
            let pm = sine(modulator_phase).wrapping_mul(parameter_0).wrapping_shl(1);
            previous_sample = sine(self.phase.wrapping_add(pm as u32)) as i16;
            buffer[n] = previous_sample;
            modulator_phase = modulator_phase
                .wrapping_add((mpi >> 8).wrapping_mul((129 + (previous_sample as i32 >> 9)) as u32));
        }
        self.previous_parameter[0] = self.parameter[0];
        self.state.ffm.previous_sample = previous_sample;
        self.state.ffm.modulator_phase = modulator_phase;
    }

    fn render_struck_bell(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let a = &mut self.state.add;
        let mut first_partial = a.current_partial;
        let mut last_partial = (a.current_partial + 3).min(NUM_BELL_PARTIALS);
        a.current_partial = (first_partial + 3) % NUM_BELL_PARTIALS;
        if self.strike {
            for i in 0..NUM_BELL_PARTIALS {
                a.partial_amplitude[i] = BELL_PARTIAL_AMPLITUDES[i] as i32;
                a.partial_phase[i] = 1 << 30;
            }
            self.strike = false;
            first_partial = 0;
            last_partial = NUM_BELL_PARTIALS;
        }
        let p1 = self.parameter[1] as i32;
        for i in first_partial..last_partial {
            let mut partial_pitch = (self.pitch as i32 + BELL_PARTIALS[i] as i32) as i16;
            if i & 1 != 0 {
                partial_pitch = (partial_pitch as i32 + (p1 >> 7)) as i16;
            } else {
                partial_pitch = (partial_pitch as i32 - (p1 >> 7)) as i16;
            }
            a.partial_phase_increment[i] = compute_phase_increment(partial_pitch) << 1;
        }
        if self.parameter[0] < 32000 {
            for i in 0..NUM_BELL_PARTIALS {
                let decay_long = BELL_PARTIAL_DECAY_LONG[i] as i32;
                let decay_short = BELL_PARTIAL_DECAY_SHORT[i] as i32;
                let mut balance = ((32767 - self.parameter[0] as i32) >> 8) as i16 as i32;
                balance = (balance * balance >> 7) as i16 as i32;
                let decay = decay_long - ((decay_long - decay_short) * balance >> 7);
                a.partial_amplitude[i] = a.partial_amplitude[i].wrapping_mul(decay) >> 16;
            }
        }
        let mut previous_sample = a.previous_sample as i32;
        let mut n = 0;
        while n < buffer.len() {
            let mut out: i32 = 0;
            for i in 0..NUM_BELL_PARTIALS {
                a.partial_phase[i] = a.partial_phase[i].wrapping_add(a.partial_phase_increment[i]);
                let partial = sine(a.partial_phase[i]);
                out = out.wrapping_add(partial.wrapping_mul(a.partial_amplitude[i]) >> 17);
            }
            let out = clip(out);
            buffer[n] = ((out + previous_sample) >> 1) as i16;
            buffer[n + 1] = out as i16;
            previous_sample = out;
            n += 2;
        }
        a.previous_sample = previous_sample as i16;
    }

    fn render_harmonics(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let mut phase = self.phase;
        let mut previous_sample = self.state.add.previous_sample as i32;
        let phase_increment = self.phase_increment << 1;
        let mut target_amplitude = [0i32; NUM_ADDITIVE_HARMONICS];
        let mut amplitude = [0i32; NUM_ADDITIVE_HARMONICS];
        let p0 = self.parameter[0] as i32;
        let p1 = self.parameter[1] as i32;
        let peak = (NUM_ADDITIVE_HARMONICS as i32 * p0) >> 7;
        let second_peak = (peak >> 1) + NUM_ADDITIVE_HARMONICS as i32 * 128;
        let second_peak_amount = p1 * p1 >> 15;
        let sqrtsqrt_width = if p1 < 16384 { p1 >> 6 } else { 511 - (p1 >> 6) };
        let sqrt_width = sqrtsqrt_width * sqrtsqrt_width >> 10;
        let width = sqrt_width * sqrt_width + 4;
        let mut total: i32 = 0;
        for i in 0..NUM_ADDITIVE_HARMONICS {
            let x = (i as i32) << 8;
            let mut d = x - peak;
            let mut g = 32768 * 128 / (128 + d * d / width);
            d = x - second_peak;
            g += second_peak_amount * 128 / (128 + d * d / width);
            total += g;
            target_amplitude[i] = g;
        }
        let attenuation = 2147483647 / total;
        for i in 0..NUM_ADDITIVE_HARMONICS {
            if ((phase_increment >> 16) as u64) * (i as u64 + 1) > 0x4000 {
                target_amplitude[i] = 0;
            } else {
                target_amplitude[i] = target_amplitude[i].wrapping_mul(attenuation) >> 16;
            }
            amplitude[i] = self.state.hrm[i];
        }
        let mut s = 0usize;
        let mut n = 0;
        while n < buffer.len() {
            phase = phase.wrapping_add(phase_increment);
            // `if (*sync++ || *sync++)`: the second read only happens when the first is zero.
            let first = sync[s] != 0;
            s += 1;
            let hit = if first {
                true
            } else {
                let second = sync.get(s).copied().unwrap_or(0) != 0;
                s += 1;
                second
            };
            if hit {
                phase = 0;
            }
            let mut out: i32 = 0;
            for i in 0..NUM_ADDITIVE_HARMONICS {
                out = out.wrapping_add(sine(phase.wrapping_mul(i as u32 + 1)).wrapping_mul(amplitude[i]) >> 15);
                amplitude[i] += (target_amplitude[i] - amplitude[i]) >> 8;
            }
            let out = clip(out);
            buffer[n] = ((out + previous_sample) >> 1) as i16;
            buffer[n + 1] = out as i16;
            previous_sample = out;
            n += 2;
        }
        self.state.add.previous_sample = previous_sample as i16;
        self.phase = phase;
        self.state.hrm = amplitude;
    }

    fn render_struck_drum(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        let a = &mut self.state.add;
        if self.strike {
            let reset_phase = a.partial_amplitude[0] < 1024;
            for i in 0..NUM_DRUM_PARTIALS {
                a.target_partial_amplitude[i] = DRUM_PARTIAL_AMPLITUDE[i] as i32;
                if reset_phase {
                    a.partial_phase[i] = 1 << 30;
                }
            }
            self.strike = false;
        } else if self.parameter[0] < 32000 {
            for i in 0..NUM_DRUM_PARTIALS {
                let decay_long = DRUM_PARTIAL_DECAY_LONG[i] as i32;
                let decay_short = DRUM_PARTIAL_DECAY_SHORT[i] as i32;
                let mut balance = ((32767 - self.parameter[0] as i32) >> 8) as i16 as i32;
                balance = (balance * balance >> 7) as i16 as i32;
                let decay = decay_long - ((decay_long - decay_short) * balance >> 7);
                a.target_partial_amplitude[i] = a.partial_amplitude[i].wrapping_mul(decay) >> 16;
            }
        }
        for i in 0..NUM_DRUM_PARTIALS {
            let partial_pitch = (self.pitch as i32 + DRUM_PARTIALS[i] as i32) as i16;
            a.partial_phase_increment[i] = compute_phase_increment(partial_pitch) << 1;
        }
        let mut previous_sample = a.previous_sample as i32;
        let p1 = self.parameter[1] as i32;
        let cutoff = ((self.pitch as i32 - 12 * 128) + (p1 >> 2)).clamp(0, 32767);
        let f = interp824_u16(&LUT_SVF_CUTOFF, (cutoff << 16) as u32) as i32;
        let mut lp_state_0 = a.lp_noise[0];
        let mut lp_state_1 = a.lp_noise[1];
        let mut lp_state_2 = a.lp_noise[2];
        let harmonics_gain = if p1 < 12888 { p1 + 4096 } else { 16384 };
        let mut noise_mode_gain = if p1 < 16384 { 0 } else { p1 - 16384 };
        noise_mode_gain = noise_mode_gain * 12888 >> 14;
        let fade_increment = 65536 / size as i32;
        let mut fade = 0i32;
        let mut n = 0;
        while n < size {
            fade += fade_increment;
            let mut harmonics: i32 = 0;
            let noise = rnd_sample().clamp(-16384, 16384);
            lp_state_0 = lp_state_0.wrapping_add((noise - lp_state_0).wrapping_mul(f) >> 15);
            lp_state_1 = lp_state_1.wrapping_add((lp_state_0 - lp_state_1).wrapping_mul(f) >> 15);
            lp_state_2 = lp_state_2.wrapping_add((lp_state_1 - lp_state_2).wrapping_mul(f) >> 15);
            let mut partials = [0i32; NUM_DRUM_PARTIALS];
            for i in 0..NUM_DRUM_PARTIALS {
                a.partial_phase[i] = a.partial_phase[i].wrapping_add(a.partial_phase_increment[i]);
                let mut partial = sine(a.partial_phase[i]);
                let amplitude = a.partial_amplitude[i]
                    .wrapping_add((a.target_partial_amplitude[i] - a.partial_amplitude[i]).wrapping_mul(fade) >> 15);
                partial = partial.wrapping_mul(amplitude) >> 16;
                harmonics = harmonics.wrapping_add(partial);
                partials[i] = partial;
            }
            let mut sample = partials[0];
            let noise_mode_1 = partials[1].wrapping_mul(lp_state_2) >> 8;
            let noise_mode_2 = partials[3].wrapping_mul(lp_state_2) >> 9;
            sample = sample.wrapping_add(noise_mode_1.wrapping_mul(12288 - noise_mode_gain) >> 14);
            sample = sample.wrapping_add(noise_mode_2.wrapping_mul(noise_mode_gain) >> 14);
            sample = sample.wrapping_add(harmonics.wrapping_mul(harmonics_gain) >> 14);
            let sample = clip(sample);
            buffer[n] = ((sample + previous_sample) >> 1) as i16;
            buffer[n + 1] = sample as i16;
            previous_sample = sample;
            n += 2;
        }
        a.previous_sample = previous_sample as i16;
        a.lp_noise = [lp_state_0, lp_state_1, lp_state_2];
        for i in 0..NUM_BELL_PARTIALS {
            a.partial_amplitude[i] = a.target_partial_amplitude[i];
        }
    }

    fn render_plucked(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        self.phase_increment <<= 1;
        if self.strike {
            self.active_voice = self.active_voice.wrapping_add(1);
            if self.active_voice as usize >= NUM_PLUCK_VOICES {
                self.active_voice = 0;
            }
            let p = &mut self.state.plk[self.active_voice as usize];
            let mut increment = self.phase_increment as i32;
            p.shift = 0;
            while increment > (2 << 22) {
                increment >>= 1;
                p.shift += 1;
            }
            p.size = 1024 >> p.shift;
            p.mask = p.size - 1;
            p.write_ptr = 0;
            p.max_phase_increment = self.phase_increment << 1;
            p.phase_increment = self.phase_increment;
            let mut width = self.parameter[1] as i32;
            width = (3 * width) >> 1;
            p.initialization_ptr = p.size.wrapping_mul((8192 + width) as isize as usize) >> 16;
            self.strike = false;
        }
        {
            let cs = &mut self.state.plk[self.active_voice as usize];
            cs.phase_increment = self.phase_increment.min(cs.max_phase_increment);
        }
        let p0 = self.parameter[0] as i32;
        let update_probability: u32 = if p0 < 16384 { 65535 } else { (131072 - (p0 >> 3) * 31) as u32 };
        let mut loss = (4096u32.wrapping_sub(self.phase_increment >> 14)) as i16 as i32;
        if loss < 256 {
            loss = 256;
        }
        if p0 < 16384 {
            loss = (loss * (16384 - p0) >> 14) as i16 as i32;
        } else {
            loss = 0;
        }
        let mut previous_sample = self.state.plk[0].previous_sample as i32;
        let dlm = &mut self.dl.0;
        let mut n = 0;
        while n < buffer.len() {
            let mut sample: i32 = 0;
            for i in 0..NUM_PLUCK_VOICES {
                let p = &mut self.state.plk[i];
                let base = i * 1025;
                if p.initialization_ptr != 0 {
                    p.initialization_ptr -= 1;
                    let excitation_sample = (dlm[base + p.initialization_ptr] as i32 + 3 * rnd_sample()) >> 2;
                    dlm[base + p.initialization_ptr] = excitation_sample as i16;
                    sample += excitation_sample;
                } else {
                    p.phase = p.phase.wrapping_add(p.phase_increment);
                    let read_ptr = (((p.phase >> (22 + p.shift)) + 2) as usize) & p.mask;
                    let mut write_ptr = p.write_ptr;
                    while write_ptr != read_ptr {
                        let next = (write_ptr + 1) & p.mask;
                        let a = dlm[base + write_ptr] as i32;
                        let b = dlm[base + next] as i32;
                        let probability = Random::get_word();
                        if (probability & 0xffff) <= update_probability {
                            let mut sum = a + b;
                            sum = if sum < 0 { -(-sum >> 1) } else { sum >> 1 };
                            if loss != 0 {
                                sum = sum * (32768 - loss) >> 15;
                            }
                            dlm[base + write_ptr] = sum as i16;
                        }
                        if write_ptr == 0 {
                            dlm[base + p.size] = dlm[base];
                        }
                        write_ptr = next;
                    }
                    p.write_ptr = write_ptr;
                    sample += interp1022(&dlm[base..], p.phase >> p.shift) as i32;
                }
            }
            let sample = clip(sample);
            buffer[n] = ((previous_sample + sample) >> 1) as i16;
            buffer[n + 1] = sample as i16;
            previous_sample = sample;
            n += 2;
        }
        self.state.plk[0].previous_sample = previous_sample as i16;
    }

    fn render_bowed(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        if self.strike {
            self.dl.clear_bytes(BRIDGE, WG_BRIDGE_LENGTH);
            self.dl.clear_bytes(NECK, WG_NECK_LENGTH);
            self.state = State::default();
            self.strike = false;
        }
        let parameter_0 = (172 - (self.parameter[0] as i32 >> 8)) as i16 as i32;
        let parameter_1 = (6 + (self.parameter[1] as i32 >> 9)) as i16 as i32;
        let phy = &mut self.state.phy;
        let mut delay_ptr = phy.delay_ptr;
        let mut excitation_ptr = phy.excitation_ptr;
        let mut lp_state = phy.lp_state;
        let mut biquad_y0 = phy.filter_state[0];
        let mut biquad_y1 = phy.filter_state[1];
        let mut delay = (self.delay >> 1).wrapping_sub(2 << 16);
        let mut bridge_delay = (delay >> 8).wrapping_mul(parameter_1 as u32);
        while delay.wrapping_sub(bridge_delay) > (((WG_NECK_LENGTH - 1) as u32) << 16)
            || bridge_delay > (((WG_BRIDGE_LENGTH - 1) as u32) << 16)
        {
            delay >>= 1;
            bridge_delay >>= 1;
        }
        let bridge_delay_integral = (bridge_delay >> 16) as u16;
        let bridge_delay_fractional = (bridge_delay & 0xffff) as u16;
        let neck_delay = delay.wrapping_sub(bridge_delay);
        let neck_delay_integral = neck_delay >> 16;
        let neck_delay_fractional = (neck_delay & 0xffff) as u16;
        let mut previous_sample = phy.previous_sample as i32;
        let dl = &mut self.dl;
        let mut n = 0;
        while n < buffer.len() {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            let bridge_delay_ptr = (delay_ptr as u32 + 2 * WG_BRIDGE_LENGTH as u32).wrapping_sub(bridge_delay_integral as u32) as u16 as i32;
            let neck_delay_ptr = (delay_ptr as u32 + 2 * WG_NECK_LENGTH as u32).wrapping_sub(neck_delay_integral) as u16 as i32;
            let bridge_dl_a = dl.i8_at((BRIDGE as i32 + bridge_delay_ptr % WG_BRIDGE_LENGTH as i32) as isize) as i16;
            let bridge_dl_b = dl.i8_at((BRIDGE as i32 + (bridge_delay_ptr - 1).rem_euclid(WG_BRIDGE_LENGTH as i32)) as isize) as i16;
            let nut_dl_a = dl.i8_at((NECK as i32 + neck_delay_ptr % WG_NECK_LENGTH as i32) as isize) as i16;
            let nut_dl_b = dl.i8_at((NECK as i32 + (neck_delay_ptr - 1).rem_euclid(WG_NECK_LENGTH as i32)) as isize) as i16;
            let bridge_value = (mix(bridge_dl_a, bridge_dl_b, bridge_delay_fractional) as i32) << 8;
            let nut_value = (mix(nut_dl_a, nut_dl_b, neck_delay_fractional) as i32) << 8;
            lp_state = (bridge_value * BRIDGE_LP_GAIN).wrapping_add(lp_state.wrapping_mul(BRIDGE_LP_POLE1)) >> 15;
            let bridge_reflection = -lp_state;
            let nut_reflection = -nut_value;
            let string_velocity = bridge_reflection + nut_reflection;
            let mut bow_velocity = LUT_BOWING_ENVELOPE[(excitation_ptr >> 1) as usize] as i32;
            bow_velocity += LUT_BOWING_ENVELOPE[((excitation_ptr as u32 + 1) >> 1) as usize] as i32;
            bow_velocity >>= 1;
            let velocity_delta = bow_velocity - string_velocity;
            let mut friction = velocity_delta.wrapping_mul(parameter_0) >> 5;
            if friction < 0 {
                friction = friction.wrapping_neg();
            }
            if friction >= (1 << 17) {
                friction = (1 << 17) - 1;
            }
            friction = LUT_BOWING_FRICTION[(friction >> 9) as usize] as i32;
            let new_velocity = friction.wrapping_mul(velocity_delta) >> 15;
            dl.set_i8(NECK + delay_ptr as usize % WG_NECK_LENGTH, ((bridge_reflection + new_velocity) >> 8) as i8);
            dl.set_i8(BRIDGE + delay_ptr as usize % WG_BRIDGE_LENGTH, ((nut_reflection + new_velocity) >> 8) as i8);
            delay_ptr = delay_ptr.wrapping_add(1);
            let mut temp = bridge_value * BIQUAD_GAIN >> 15;
            temp = temp.wrapping_add(biquad_y0.wrapping_mul(BIQUAD_POLE1) >> 12);
            temp = temp.wrapping_add(biquad_y1.wrapping_mul(BIQUAD_POLE2) >> 12);
            let out = clip(temp.wrapping_sub(biquad_y1));
            biquad_y1 = biquad_y0;
            biquad_y0 = temp;
            buffer[n] = ((out + previous_sample) >> 1) as i16;
            buffer[n + 1] = out as i16;
            previous_sample = out;
            excitation_ptr = excitation_ptr.wrapping_add(1);
            n += 2;
        }
        if (excitation_ptr >> 1) as usize >= LUT_BOWING_ENVELOPE.len() - 32 {
            excitation_ptr = ((LUT_BOWING_ENVELOPE.len() - 32) << 1) as u16;
        }
        let phy = &mut self.state.phy;
        phy.delay_ptr = delay_ptr % WG_NECK_LENGTH as u16;
        phy.excitation_ptr = excitation_ptr;
        phy.lp_state = lp_state;
        phy.filter_state = [biquad_y0, biquad_y1];
        phy.previous_sample = previous_sample as i16;
    }

    fn render_blown(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let mut delay_ptr = self.state.phy.delay_ptr;
        let mut lp_state = self.state.phy.lp_state;
        if self.strike {
            self.dl.0[..WG_BORE_LENGTH].fill(0);
            self.strike = false;
        }
        let mut delay = (self.delay >> 1).wrapping_sub(1 << 16);
        while delay > (((WG_BORE_LENGTH - 1) as u32) << 16) {
            delay >>= 1;
        }
        let bore_delay_integral = (delay >> 16) as u16;
        let bore_delay_fractional = (delay & 0xffff) as u16;
        let parameter = (28000 - (self.parameter[0] as i32 >> 1)) as u16 as i32;
        let mut filter_state = self.state.phy.filter_state[0] as i16;
        let normalized_pitch = (((self.pitch as i32 - 8192 + (self.parameter[1] as i32 >> 1)) >> 7) as i16).clamp(0, 127);
        let filter_coefficient = LUT_FLUTE_BODY_FILTER[normalized_pitch as usize] as i32;
        let dl = &mut self.dl.0;
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(self.phase_increment);
            let mut breath_pressure = rnd_sample() * parameter >> 15;
            breath_pressure = breath_pressure * BREATH_PRESSURE >> 15;
            breath_pressure += BREATH_PRESSURE;
            let bore_delay_ptr = (delay_ptr as u32 + 2 * WG_BORE_LENGTH as u32).wrapping_sub(bore_delay_integral as u32) as u16 as i32;
            let dl_a = dl[(bore_delay_ptr % WG_BORE_LENGTH as i32) as usize];
            let dl_b = dl[((bore_delay_ptr - 1).rem_euclid(WG_BORE_LENGTH as i32)) as usize];
            let dl_value = mix(dl_a, dl_b, bore_delay_fractional) as i32;
            let mut pressure_delta = (dl_value >> 1) + lp_state;
            lp_state = dl_value >> 1;
            pressure_delta = REFLECTION_COEFFICIENT * pressure_delta >> 12;
            pressure_delta -= breath_pressure;
            let reed = clip((pressure_delta * REED_SLOPE >> 12) + REED_OFFSET);
            let mut out = pressure_delta.wrapping_mul(reed) >> 15;
            out += breath_pressure;
            let out = clip(out);
            dl[delay_ptr as usize % WG_BORE_LENGTH] = out as i16;
            delay_ptr = delay_ptr.wrapping_add(1);
            filter_state = ((filter_coefficient * out + (4096 - filter_coefficient) * filter_state as i32) >> 12) as i16;
            buffer[n] = filter_state;
        }
        self.state.phy.filter_state[0] = filter_state as i32;
        self.state.phy.delay_ptr = delay_ptr % WG_BORE_LENGTH as u16;
        self.state.phy.lp_state = lp_state;
    }

    fn render_fluted(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let phy = self.state.phy;
        let mut delay_ptr = phy.delay_ptr;
        let mut excitation_ptr = phy.excitation_ptr;
        let mut lp_state = phy.lp_state;
        let mut dc_blocking_x0 = phy.filter_state[0];
        let mut dc_blocking_y0 = phy.filter_state[1];
        if self.strike {
            excitation_ptr = 0;
            self.dl.clear_bytes(FBORE, WG_FBORE_LENGTH);
            self.dl.clear_bytes(JET, WG_JET_LENGTH);
            lp_state = 0;
            self.strike = false;
        }
        let mut bore_delay = (self.delay << 1).wrapping_sub(2 << 16);
        let mut jet_delay = (bore_delay >> 8).wrapping_mul((48 + (self.parameter[1] as i32 >> 10)) as u32);
        bore_delay = bore_delay.wrapping_sub(jet_delay);
        while bore_delay > (((WG_FBORE_LENGTH - 1) as u32) << 16) || jet_delay > (((WG_JET_LENGTH - 1) as u32) << 16) {
            bore_delay >>= 1;
            jet_delay >>= 1;
        }
        let bore_delay_integral = (bore_delay >> 16) as u16;
        let bore_delay_fractional = (bore_delay & 0xffff) as u16;
        let jet_delay_integral = jet_delay >> 16;
        let jet_delay_fractional = (jet_delay & 0xffff) as u16;
        let breath_intensity = (2100 - (self.parameter[0] as i32 >> 4)) as u16 as i32;
        let fc_index = (self.pitch >> 7) as usize;
        let filter_coefficient = *LUT_FLUTE_BODY_FILTER.get(fc_index).unwrap_or(&LUT_FLUTE_BODY_FILTER[127]) as i32;
        let size = buffer.len();
        let dl = &mut self.dl;
        for n in 0..size {
            let remaining = size - 1 - n;
            self.phase = self.phase.wrapping_add(self.phase_increment);
            let bore_delay_ptr = (delay_ptr as u32 + 2 * WG_FBORE_LENGTH as u32).wrapping_sub(bore_delay_integral as u32) as u16 as i32;
            let jet_delay_ptr = (delay_ptr as u32 + 2 * WG_JET_LENGTH as u32).wrapping_sub(jet_delay_integral) as u16 as i32;
            let bore_dl_a = dl.i8_at((FBORE as i32 + bore_delay_ptr % WG_FBORE_LENGTH as i32) as isize) as i16;
            let bore_dl_b = dl.i8_at((FBORE as i32 + (bore_delay_ptr - 1).rem_euclid(WG_FBORE_LENGTH as i32)) as isize) as i16;
            let jet_dl_a = dl.i8_at((JET as i32 + jet_delay_ptr % WG_JET_LENGTH as i32) as isize) as i16;
            let jet_dl_b = dl.i8_at((JET as i32 + (jet_delay_ptr - 1).rem_euclid(WG_JET_LENGTH as i32)) as isize) as i16;
            let bore_value = (mix(bore_dl_a, bore_dl_b, bore_delay_fractional) as i32) << 9;
            let jet_value = (mix(jet_dl_a, jet_dl_b, jet_delay_fractional) as i32) << 9;
            let mut breath_pressure = LUT_BLOWING_ENVELOPE[excitation_ptr as usize] as i32;
            breath_pressure <<= 1;
            let mut random_pressure = rnd_sample() * breath_intensity >> 12;
            random_pressure = random_pressure.wrapping_mul(breath_pressure) >> 15;
            breath_pressure += random_pressure;
            lp_state = ((-filter_coefficient).wrapping_mul(bore_value)).wrapping_add((4096 - filter_coefficient).wrapping_mul(lp_state)) >> 12;
            let mut reflection = lp_state;
            dc_blocking_y0 = DC_BLOCKING_POLE.wrapping_mul(dc_blocking_y0) >> 12;
            dc_blocking_y0 = dc_blocking_y0.wrapping_add(reflection.wrapping_sub(dc_blocking_x0));
            dc_blocking_x0 = reflection;
            reflection = dc_blocking_y0;
            let mut pressure_delta = breath_pressure.wrapping_sub(reflection >> 1);
            dl.set_i8(JET + delay_ptr as usize % WG_JET_LENGTH, (pressure_delta >> 9) as i8);
            pressure_delta = jet_value;
            let jet_table_index = pressure_delta.clamp(0, 65535);
            pressure_delta = (LUT_BLOWING_JET[(jet_table_index >> 8) as usize] as i32).wrapping_add(reflection >> 1);
            dl.set_i8(FBORE + delay_ptr as usize % WG_FBORE_LENGTH, (pressure_delta >> 9) as i8);
            delay_ptr = delay_ptr.wrapping_add(1);
            let out = clip(bore_value >> 1);
            buffer[n] = out as i16;
            if remaining & 3 != 0 {
                excitation_ptr = excitation_ptr.wrapping_add(1);
            }
        }
        if excitation_ptr as usize >= LUT_BLOWING_ENVELOPE.len() - 32 {
            excitation_ptr = (LUT_BLOWING_ENVELOPE.len() - 32) as u16;
        }
        let phy = &mut self.state.phy;
        phy.delay_ptr = delay_ptr;
        phy.excitation_ptr = excitation_ptr;
        phy.lp_state = lp_state;
        phy.filter_state = [dc_blocking_x0, dc_blocking_y0];
    }

    fn render_wavetables(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let p1 = self.parameter[1] as i32;
        let pp1 = self.previous_parameter[1] as i32;
        if p1 > pp1 + 64 || p1 < pp1 - 64 {
            self.previous_parameter[1] = self.parameter[1];
        }
        let wavetable_index = ((self.previous_parameter[1] as i32 as u32).wrapping_mul(20) >> 15) as usize;
        let wt = &WAVETABLE_DEFINITIONS[wavetable_index];
        let wave_pointer = ((self.parameter[0] as i32) << 1).wrapping_mul(wt.num_steps as i32) as u32;
        let w0 = wt_wave(wt.wave_index[(wave_pointer >> 16) as usize] as usize);
        let w1 = wt_wave(wt.wave_index[(wave_pointer >> 16) as usize + 1] as usize);
        let phase_increment = self.phase_increment >> 1;
        let xf = wave_pointer as u16;
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
            }
            let mut sample = crossfade_u8(w0, w1, self.phase >> 1, xf) >> 1;
            self.phase = self.phase.wrapping_add(phase_increment);
            sample = sample.wrapping_add(crossfade_u8(w0, w1, self.phase >> 1, xf) >> 1);
            buffer[n] = sample;
        }
    }

    fn render_wave_map(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let p = [(self.parameter[0] as i32 * 15 >> 4) as u16, (self.parameter[1] as i32 * 15 >> 4) as u16];
        let wave_xfade = [p[0] << 5, p[1] << 5];
        let wave_coordinate = [p[0] >> 11, p[1] >> 11];
        let mut wave: [[&[u8]; 2]; 2] = [[&[]; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                let wave_index = ((wave_coordinate[0] as usize + i) * 16 + (wave_coordinate[1] as usize + j)) as u16 as usize;
                wave[i][j] = wt_wave(WT_MAP[wave_index] as usize);
            }
        }
        let phase_increment = self.phase_increment >> 1;
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(phase_increment);
            if sync[n] != 0 {
                self.phase = 0;
            }
            let ph = self.phase >> 1;
            let mut sample = mix(
                crossfade_u8(wave[0][0], wave[0][1], ph, wave_xfade[1]),
                crossfade_u8(wave[1][0], wave[1][1], ph, wave_xfade[1]),
                wave_xfade[0],
            ) >> 1;
            self.phase = self.phase.wrapping_add(phase_increment);
            let ph = self.phase >> 1;
            sample = sample.wrapping_add(
                mix(
                    crossfade_u8(wave[0][0], wave[0][1], ph, wave_xfade[1]),
                    crossfade_u8(wave[1][0], wave[1][1], ph, wave_xfade[1]),
                    wave_xfade[0],
                ) >> 1,
            );
            buffer[n] = sample;
        }
    }

    fn render_wave_line(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let size = buffer.len();
        self.smoothed_parameter = (3 * self.smoothed_parameter + ((self.parameter[0] as i32) << 1)) >> 2;
        let scan = self.smoothed_parameter as u16;
        let wave_0 = wt_wave(wave_line((self.previous_parameter[0] >> 9) as usize) as usize);
        let wave_1 = wt_wave(wave_line((scan >> 10) as usize) as usize);
        let wave_2 = wt_wave(wave_line((scan >> 10) as usize + 1) as usize);
        let smooth_xfade = scan << 6;
        let mut rough_xfade: u16 = 0;
        let rough_xfade_increment = (32768 / size) as u16;
        let balance = ((self.parameter[1] as i32) << 3) as u16;
        let mut phase = self.phase;
        let phase_increment = self.phase_increment >> 1;
        let p1 = self.parameter[1];
        for n in 0..size {
            if sync[n] != 0 {
                phase = 0;
            }
            let mut sample: i32 = 0;
            for _ in 0..2 {
                let (a, b) = if p1 < 8192 {
                    let rough = crossfade_u8(wave_0, wave_1, (phase >> 1) & 0xfe00_0000, rough_xfade);
                    let smooth = crossfade_u8(wave_0, wave_1, phase >> 1, rough_xfade);
                    (rough, smooth)
                } else if p1 < 16384 {
                    let rough = crossfade_u8(wave_0, wave_1, phase >> 1, rough_xfade);
                    let smooth = crossfade_u8(wave_1, wave_2, phase >> 1, smooth_xfade);
                    (rough, smooth)
                } else if p1 < 24576 {
                    let smooth = crossfade_u8(wave_1, wave_2, phase >> 1, smooth_xfade);
                    let rough = crossfade_u8(wave_1, wave_2, (phase >> 1) & 0xfe00_0000, smooth_xfade);
                    (smooth, rough)
                } else {
                    let smooth = crossfade_u8(wave_1, wave_2, (phase >> 1) & 0xfe00_0000, smooth_xfade);
                    let rough = crossfade_u8(wave_1, wave_2, (phase >> 1) & 0xf800_0000, smooth_xfade);
                    (smooth, rough)
                };
                sample += mix(a, b, balance) as i32;
                phase = phase.wrapping_add(phase_increment);
                if p1 < 16384 {
                    rough_xfade = rough_xfade.wrapping_add(rough_xfade_increment);
                }
            }
            buffer[n] = (sample >> 1) as i16;
        }
        self.phase = phase;
        self.previous_parameter[0] = (self.smoothed_parameter >> 1) as i16;
    }

    fn render_wave_paraphonic(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        if self.strike {
            for i in 0..4 {
                self.state.saw.phase[i] = Random::get_word();
            }
            self.strike = false;
        }
        let phase_increment_0 = self.phase_increment;
        let mut phase_0 = self.state.saw.phase[0];
        let mut phase_1 = self.state.saw.phase[1];
        let mut phase_2 = self.state.saw.phase[2];
        let mut phase_3 = self.state.saw.phase[3];
        let p1 = self.parameter[1] as i32;
        let chord_integral = (p1 >> 11) as u16 as usize;
        let mut chord_fractional = (p1 << 5) as u16;
        if chord_fractional < 30720 {
            chord_fractional = 0;
        } else if chord_fractional >= 34816 {
            chord_fractional = 65535;
        } else {
            chord_fractional = ((chord_fractional as i32 - 30720) * 16) as u16;
        }
        let mut phase_increment = [0u32; 3];
        for i in 0..3 {
            let detune_1 = CHORDS[chord_integral][i] as i32;
            let detune_2 = CHORDS[chord_integral + 1][i] as i32;
            let detune = (detune_1 + ((detune_2 - detune_1) * chord_fractional as i32 >> 16)) as u16;
            phase_increment[i] = cpi(self.pitch as i32 + detune as i32);
        }
        let p0 = self.parameter[0] as i32;
        let wave_1 = wt_wave(MINI_WAVE_LINE[(p0 >> 10) as usize] as usize);
        let wave_2 = wt_wave(MINI_WAVE_LINE[(p0 >> 10) as usize + 1] as usize);
        let wave_xfade = (p0 << 6) as u16;
        let mut n = 0;
        while n < buffer.len() {
            for k in 0..2 {
                phase_0 = phase_0.wrapping_add(phase_increment_0);
                phase_1 = phase_1.wrapping_add(phase_increment[0]);
                phase_2 = phase_2.wrapping_add(phase_increment[1]);
                phase_3 = phase_3.wrapping_add(phase_increment[2]);
                let mut sample: i32 = 0;
                sample += crossfade_u8(wave_1, wave_2, phase_0 >> 1, wave_xfade) as i32;
                sample += crossfade_u8(wave_1, wave_2, phase_1 >> 1, wave_xfade) as i32;
                sample += crossfade_u8(wave_1, wave_2, phase_2 >> 1, wave_xfade) as i32;
                sample += crossfade_u8(wave_1, wave_2, phase_3 >> 1, wave_xfade) as i32;
                buffer[n + k] = (sample >> 2) as i16;
            }
            n += 2;
        }
        self.state.saw.phase[0] = phase_0;
        self.state.saw.phase[1] = phase_1;
        self.state.saw.phase[2] = phase_2;
        self.state.saw.phase[3] = phase_3;
    }

    fn render_filtered_noise(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let f = interp824_u16(&LUT_SVF_CUTOFF, (self.pitch as i32).wrapping_shl(17) as u32) as i32;
        let p0s = (self.parameter[0] as i32).wrapping_shl(17) as u32;
        let damp = interp824_u16(&LUT_SVF_DAMP, p0s) as i32;
        let scale = interp824_u16(&LUT_SVF_SCALE, p0s) as i32;
        let mut bp = self.state.svf.bp;
        let mut lp = self.state.svf.lp;
        let p1 = self.parameter[1] as i32;
        let (bp_gain, lp_gain, hp_gain);
        if p1 < 16384 {
            bp_gain = p1;
            lp_gain = 16384 - bp_gain;
            hp_gain = 0;
        } else {
            bp_gain = 32767 - p1;
            hp_gain = p1 - 16384;
            lp_gain = 0;
        }
        let gain_correction = if f > scale { scale * 32767 / f } else { 32767 };
        for n in 0..buffer.len() {
            let input = rnd_sample() >> 1;
            let notch = input.wrapping_sub(bp.wrapping_mul(damp) >> 15);
            lp = clip(lp.wrapping_add(f.wrapping_mul(bp) >> 15));
            let hp = notch.wrapping_sub(lp);
            bp = bp.wrapping_add(f.wrapping_mul(hp) >> 15);
            let mut result: i32 = 0;
            result = result.wrapping_add(lp_gain.wrapping_mul(lp) >> 14);
            result = result.wrapping_add(bp_gain.wrapping_mul(bp) >> 14);
            result = result.wrapping_add(hp_gain.wrapping_mul(hp) >> 14);
            let mut result = clip(result);
            result = result * gain_correction >> 15;
            buffer[n] = overdrive(result);
        }
        self.state.svf.lp = lp;
        self.state.svf.bp = bp;
    }

    fn render_twin_peaks_noise(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let pno = &mut self.state.pno;
        let mut y11 = pno.filter_state[0][0];
        let mut y12 = pno.filter_state[0][1];
        let mut y21 = pno.filter_state[1][0];
        let mut y22 = pno.filter_state[1][1];
        let q = (65240 + (self.parameter[0] as i32 >> 7)) as u32;
        let q_squared = (q.wrapping_mul(q) >> 17) as i32;
        let p1 = self.pitch.clamp(0, 16383);
        let mut c1 = interp824_u16(&LUT_RESONATOR_COEFFICIENT, (p1 as u32) << 17) as i32;
        let s1 = interp824_u16(&LUT_RESONATOR_SCALE, (p1 as u32) << 17) as i32;
        let p2 = ((self.pitch as i32 + ((self.parameter[1] as i32 - 16384) >> 1)) as i16).clamp(0, 16383);
        let mut c2 = interp824_u16(&LUT_RESONATOR_COEFFICIENT, (p2 as u32) << 17) as i32;
        let s2 = interp824_u16(&LUT_RESONATOR_SCALE, (p2 as u32) << 17) as i32;
        c1 = ((c1 as u32).wrapping_mul(q) >> 16) as i32;
        c2 = ((c2 as u32).wrapping_mul(q) >> 16) as i32;
        let makeup_gain = 8191 - (self.parameter[0] as i32 >> 2);
        let mut n = 0;
        while n < buffer.len() {
            let sample = rnd_sample() >> 1;
            let (mut y10, mut y20);
            if sample > 0 {
                y10 = sample * s1 >> 16;
                y20 = sample * s2 >> 16;
            } else {
                y10 = -((-sample) * s1 >> 16);
                y20 = -((-sample) * s2 >> 16);
            }
            y10 = y10.wrapping_add(y11.wrapping_mul(c1) >> 15);
            y10 = y10.wrapping_sub(y12.wrapping_mul(q_squared) >> 15);
            y10 = clip(y10);
            y12 = y11;
            y11 = y10;
            y20 = y20.wrapping_add(y21.wrapping_mul(c2) >> 15);
            y20 = y20.wrapping_sub(y22.wrapping_mul(q_squared) >> 15);
            y20 = clip(y20);
            y22 = y21;
            y21 = y20;
            y10 += y20;
            y10 = y10.wrapping_add(y10.wrapping_mul(makeup_gain) >> 13);
            let y10 = clip(y10);
            let s = overdrive(y10);
            buffer[n] = s;
            buffer[n + 1] = s;
            n += 2;
        }
        pno.filter_state[0] = [y11, y12];
        pno.filter_state[1] = [y21, y22];
    }

    fn render_clocked_noise(&mut self, sync: &[u8], buffer: &mut [i16]) {
        let p1 = self.parameter[1] as i32;
        let pp1 = self.previous_parameter[1] as i32;
        if p1 > pp1 + 64 || p1 < pp1 - 64 {
            self.previous_parameter[1] = self.parameter[1];
        }
        let p0 = self.parameter[0] as i32;
        let pp0 = self.previous_parameter[0] as i32;
        if p0 > pp0 + 16 || p0 < pp0 - 16 {
            self.previous_parameter[0] = self.parameter[0];
        }
        let state = &mut self.state.clk;
        if self.strike {
            state.seed = Random::get_word() as i32;
            self.strike = false;
        }
        let mut phase = self.phase;
        let mut phase_increment = self.phase_increment;
        for _ in 0..3 {
            if phase_increment < (1u32 << 31) {
                phase_increment <<= 1;
            }
        }
        state.cycle_phase_increment = cpi(self.previous_parameter[0] as i32 - 16384) << 1;
        let mut num_steps = (1 + (self.previous_parameter[1] as i32 >> 10)) as u32;
        if num_steps == 1 {
            num_steps = 2;
        }
        let quantizer_divider = 65536 / num_steps;
        for n in 0..buffer.len() {
            phase = phase.wrapping_add(phase_increment);
            if sync[n] != 0 {
                phase = 0;
            }
            if phase < phase_increment {
                state.rng_state = state.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
                state.cycle_phase = state.cycle_phase.wrapping_add(state.cycle_phase_increment);
                if state.cycle_phase < state.cycle_phase_increment {
                    state.rng_state = state.seed as u32;
                    state.cycle_phase = state.cycle_phase_increment;
                }
                let mut sample = state.rng_state as u16 as u32;
                sample = sample.wrapping_sub(sample % quantizer_divider) as u16 as u32;
                sample = sample.wrapping_add(quantizer_divider >> 1) as u16 as u32;
                state.sample = sample as u16 as i16;
                phase = phase_increment;
            }
            buffer[n] = state.sample;
        }
        self.phase = phase;
    }

    fn render_granular_cloud(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        for i in 0..4 {
            let g = &mut self.state.grain[i];
            if g.envelope_phase > (1 << 24) || g.envelope_phase_increment == 0 {
                g.envelope_phase_increment = 0;
                if (Random::get_word() & 0xffff) < 0x4000 {
                    g.envelope_phase_increment = (LUT_GRANULAR_ENVELOPE_RATE[(self.parameter[0] >> 7) as usize] as u32) << 3;
                    g.envelope_phase = 0;
                    g.phase_increment = self.phase_increment;
                    let pitch_mod = rnd_sample() * self.parameter[1] as i32 >> 16;
                    let phi = (self.phase_increment >> 8) as i32;
                    if pitch_mod < 0 {
                        g.phase_increment = g.phase_increment.wrapping_add(phi.wrapping_mul(pitch_mod >> 8) as u32);
                    } else {
                        g.phase_increment = g.phase_increment.wrapping_add(phi.wrapping_mul(pitch_mod >> 7) as u32);
                    }
                }
            }
        }
        for n in 0..buffer.len() {
            let mut sample: i32 = 0;
            for g in self.state.grain.iter_mut() {
                g.phase = g.phase.wrapping_add(g.phase_increment);
                g.envelope_phase = g.envelope_phase.wrapping_add(g.envelope_phase_increment);
                sample += sine(g.phase) * LUT_GRANULAR_ENVELOPE[(g.envelope_phase >> 16) as usize] as i32 >> 17;
            }
            buffer[n] = sample.clamp(-32768, 32767) as i16;
        }
    }

    fn render_particle_noise(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let pno = &mut self.state.pno;
        let mut amplitude = pno.amplitude;
        let density = (1024 + self.parameter[0] as i32) as u32;
        let [mut y11, mut y12] = pno.filter_state[0];
        let mut s1 = pno.filter_scale[0];
        let mut c1 = pno.filter_coefficient[0];
        let [mut y21, mut y22] = pno.filter_state[1];
        let mut s2 = pno.filter_scale[1];
        let mut c2 = pno.filter_coefficient[1];
        let [mut y31, mut y32] = pno.filter_state[2];
        let mut s3 = pno.filter_scale[2];
        let mut c3 = pno.filter_coefficient[2];
        let pitch = self.pitch as i32;
        let p1 = self.parameter[1] as i32;
        let mut n = 0;
        while n < buffer.len() {
            let noise = Random::get_word();
            if (noise & 0x7fffff) < density {
                amplitude = 65535;
                let noise_a = ((noise & 0x0fff) as i32 - 0x800) as i16 as i32;
                let noise_b = (((noise >> 15) & 0x1fff) as i32 - 0x1000) as i16 as i32;
                let pp1 = ((pitch + (3 * noise_a * p1 >> 17) + 0x600) as i16).clamp(0, 16383);
                c1 = interp824_u16(&LUT_RESONATOR_COEFFICIENT, (pp1 as u32) << 17) as i32;
                s1 = interp824_u16(&LUT_RESONATOR_SCALE, (pp1 as u32) << 17) as i32;
                let pp2 = ((pitch + (noise_a * p1 >> 15) + 0x980) as i16).clamp(0, 16383);
                c2 = interp824_u16(&LUT_RESONATOR_COEFFICIENT, (pp2 as u32) << 17) as i32;
                s2 = interp824_u16(&LUT_RESONATOR_SCALE, (pp2 as u32) << 17) as i32;
                let pp3 = ((pitch + (noise_b * p1 >> 16) + 0x790) as i16).clamp(0, 16383);
                c3 = interp824_u16(&LUT_RESONATOR_COEFFICIENT, (pp3 as u32) << 17) as i32;
                s3 = interp824_u16(&LUT_RESONATOR_SCALE, (pp3 as u32) << 17) as i32;
                c1 = c1 * RESONANCE_FACTOR >> 15;
                c2 = c2 * RESONANCE_FACTOR >> 15;
                c3 = c3 * RESONANCE_FACTOR >> 15;
            }
            let sample = (noise as u16 as i16 as i32).wrapping_mul(amplitude as i32) >> 16;
            amplitude = ((amplitude as i32).wrapping_mul(PARTICLE_NOISE_DECAY) >> 16) as u16;
            let (mut y10, mut y20, mut y30);
            if sample > 0 {
                y10 = sample * s1 >> 16;
                y20 = sample * s2 >> 16;
                y30 = sample * s3 >> 16;
            } else {
                y10 = -((-sample) * s1 >> 16);
                y20 = -((-sample) * s2 >> 16);
                y30 = -((-sample) * s3 >> 16);
            }
            y10 = clip(y10.wrapping_add(y11.wrapping_mul(c1) >> 15).wrapping_sub(y12.wrapping_mul(RESONANCE_SQUARED) >> 15));
            y12 = y11;
            y11 = y10;
            y20 = clip(y20.wrapping_add(y21.wrapping_mul(c2) >> 15).wrapping_sub(y22.wrapping_mul(RESONANCE_SQUARED) >> 15));
            y22 = y21;
            y21 = y20;
            y30 = clip(y30.wrapping_add(y31.wrapping_mul(c3) >> 15).wrapping_sub(y32.wrapping_mul(RESONANCE_SQUARED) >> 15));
            y32 = y31;
            y31 = y30;
            y10 += y20 + y30;
            let y10 = clip(y10);
            buffer[n] = y10 as i16;
            buffer[n + 1] = y10 as i16;
            n += 2;
        }
        pno.amplitude = amplitude;
        pno.filter_state = [[y11, y12], [y21, y22], [y31, y32]];
        pno.filter_scale = [s1, s2, s3];
        pno.filter_coefficient = [c1, c2, c3];
    }

    fn render_digital_modulation(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let mut phase = self.phase;
        let increment = self.phase_increment;
        let d = &mut self.state.dmd;
        let mut symbol_stream_phase = d.symbol_phase;
        let sspi = cpi(self.pitch as i32 - 1536 + ((self.parameter[0] as i32 - 32767) >> 3));
        let mut data_byte = d.data_byte;
        if self.strike {
            d.symbol_count = 0;
            self.strike = false;
        }
        for n in 0..buffer.len() {
            phase = phase.wrapping_add(increment);
            symbol_stream_phase = symbol_stream_phase.wrapping_add(sspi);
            if symbol_stream_phase < sspi {
                d.symbol_count = d.symbol_count.wrapping_add(1);
                if d.symbol_count & 3 == 0 {
                    if d.symbol_count >= 64 + 4 * 256 {
                        d.symbol_count = 0;
                    }
                    if d.symbol_count < 32 {
                        data_byte = 0x00;
                    } else if d.symbol_count < 48 {
                        data_byte = 0x99;
                    } else if d.symbol_count < 64 {
                        data_byte = 0xcc;
                    } else {
                        d.filter_state = (d.filter_state * 3 + self.parameter[1] as i32) >> 2;
                        data_byte = (d.filter_state >> 7) as u8;
                    }
                } else {
                    data_byte >>= 2;
                }
            }
            let i = sine(phase) as i16 as i32;
            let q = sine(phase.wrapping_add(1 << 30)) as i16 as i32;
            let k = (data_byte & 3) as usize;
            buffer[n] = ((CONSTELLATION_Q[k] * q >> 15) + (CONSTELLATION_I[k] * i >> 15)) as i16;
        }
        self.phase = phase;
        d.symbol_phase = symbol_stream_phase;
        d.data_byte = data_byte;
    }

    fn render_question_mark(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        let state = &mut self.state.clk;
        if self.strike {
            state.rng_state = 0;
            state.cycle_phase = 0;
            state.sample = 10;
            state.cycle_phase_increment = u32::MAX;
            state.seed = 32767;
            self.strike = false;
        }
        let mut phase = self.phase;
        let increment = self.phase_increment;
        let dit_duration = (3600 + ((32767 - self.parameter[0] as i32) >> 2)) as u32;
        let noise_threshold = 1024 + (self.parameter[1] as i32 >> 3);
        let p1 = self.parameter[1] as i32;
        for n in 0..buffer.len() {
            phase = phase.wrapping_add(increment);
            let mut sample: i32 = if state.rng_state != 0 { (sine(phase) * 3) >> 2 } else { 0 };
            state.cycle_phase = state.cycle_phase.wrapping_add(1);
            if state.cycle_phase > dit_duration {
                state.sample = state.sample.wrapping_sub(1);
                if state.sample == 0 {
                    state.cycle_phase_increment = state.cycle_phase_increment.wrapping_add(1);
                    state.rng_state = (state.rng_state == 0) as u32;
                    let address = (state.cycle_phase_increment >> 2) as usize;
                    let shift = (state.cycle_phase_increment & 0x3) << 1;
                    let code = *WT_CODE.get(address).unwrap_or(&0xff) as u32;
                    state.sample = ((2u32 << ((code >> shift) & 3)) - 1) as i16;
                    if state.sample == 15 {
                        state.sample = 100;
                        state.rng_state = 0;
                        state.cycle_phase_increment = u32::MAX;
                    }
                    phase = 1 << 30;
                }
                state.cycle_phase = 0;
            }
            state.seed = state.seed.wrapping_add(rnd_sample() >> 2);
            let mut noise_intensity = state.seed >> 8;
            if noise_intensity < 0 {
                noise_intensity = -noise_intensity;
            }
            if noise_intensity < noise_threshold {
                noise_intensity = noise_threshold;
            }
            if noise_intensity > 16000 {
                noise_intensity = 16000;
            }
            let mut noise = rnd_sample() * noise_intensity >> 15;
            noise = noise * WAV_SINE[((phase >> 22) & 0xff) as usize] as i32 >> 15;
            sample += noise;
            sample = clip(sample);
            let distorted = sample * sample >> 14;
            sample += distorted * p1 >> 15;
            buffer[n] = clip(sample) as i16;
        }
        self.phase = phase;
    }

    fn render_kick(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        if self.init {
            self.pulse[0].init();
            self.pulse[0].set_delay(0);
            self.pulse[0].set_decay(3340);
            self.pulse[1].init();
            self.pulse[1].set_delay(48);
            self.pulse[1].set_decay(3072);
            self.pulse[2].init();
            self.pulse[2].set_delay(192);
            self.pulse[2].set_decay(4093);
            self.svf[0].init();
            self.svf[0].set_punch(32768);
            self.svf[0].set_mode(SvfMode::Bp);
            self.init = false;
        }
        if self.strike {
            self.strike = false;
            self.pulse[0].trigger(275251); // 12 * 32768 * 0.7
            self.pulse[1].trigger(-13763); // -19662 * 0.7
            self.pulse[2].trigger(18000);
            self.svf[0].set_punch(24000);
        }
        let decay = self.parameter[0] as i32 as u32;
        let mut scaled = 65535u32.wrapping_sub(decay << 1);
        let squared = scaled.wrapping_mul(scaled) >> 16;
        scaled = squared.wrapping_mul(scaled) >> 18;
        self.svf[0].set_resonance((32768u32 - 128).wrapping_sub(scaled) as i16);
        let mut coefficient = self.parameter[1] as i32 as u32;
        coefficient = coefficient.wrapping_mul(coefficient) >> 15;
        coefficient = coefficient.wrapping_mul(coefficient) >> 15;
        let lp_coefficient = (128 + (coefficient >> 1) * 3) as i32;
        let mut lp_state = self.state.svf.lp;
        let mut n = 0;
        while n < buffer.len() {
            let mut excitation: i32 = 0;
            excitation += self.pulse[0].process();
            excitation += if !self.pulse[1].done() { 16384 } else { 0 };
            excitation += self.pulse[1].process();
            self.pulse[2].process();
            let fr = self.pitch as i32 + if self.pulse[2].done() { 0 } else { 17 << 7 };
            self.svf[0].set_frequency(fr as i16);
            for j in 0..2 {
                let resonator_output = (excitation >> 4).wrapping_add(self.svf[0].process(excitation));
                lp_state = clip(lp_state.wrapping_add((resonator_output.wrapping_sub(lp_state)).wrapping_mul(lp_coefficient) >> 15));
                buffer[n + j] = lp_state as i16;
            }
            n += 2;
        }
        self.state.svf.lp = lp_state;
    }

    fn render_snare(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        if self.init {
            self.pulse[0].init();
            self.pulse[0].set_delay(0);
            self.pulse[0].set_decay(1536);
            self.pulse[1].init();
            self.pulse[1].set_delay(48);
            self.pulse[1].set_decay(3072);
            self.pulse[2].init();
            self.pulse[2].set_delay(48);
            self.pulse[2].set_decay(1200);
            self.pulse[3].init();
            self.pulse[3].set_delay(0);
            self.svf[0].init();
            self.svf[1].init();
            self.svf[2].init();
            self.svf[2].set_resonance(2000);
            self.svf[2].set_mode(SvfMode::Bp);
            self.init = false;
        }
        let p1 = self.parameter[1] as i32;
        if self.strike {
            let mut decay = 49152 - self.pitch as i32;
            decay += if p1 < 16384 { 0 } else { p1 - 16384 };
            if decay > 65535 {
                decay = 65535;
            }
            self.svf[0].set_resonance((29000 + (decay >> 5)) as i16);
            self.svf[1].set_resonance((26500 + (decay >> 5)) as i16);
            self.pulse[3].set_decay((4092 + (decay >> 14)) as u16);
            self.pulse[0].trigger(15 * 32768);
            self.pulse[1].trigger(-32768);
            self.pulse[2].trigger(13107);
            let snappy = p1.min(14336);
            self.pulse[3].trigger(512 + (snappy << 1));
            self.strike = false;
        }
        let pitch = self.pitch as i32;
        self.svf[0].set_frequency((pitch + (12 << 7)) as i16);
        self.svf[1].set_frequency((pitch + (24 << 7)) as i16);
        self.svf[2].set_frequency((pitch + (60 << 7)) as i16);
        let g_1 = 22000 - (self.parameter[0] as i32 >> 1);
        let g_2 = 22000 + (self.parameter[0] as i32 >> 1);
        let mut n = 0;
        while n < buffer.len() {
            let mut excitation_1: i32 = 0;
            excitation_1 += self.pulse[0].process();
            excitation_1 += self.pulse[1].process();
            excitation_1 += if !self.pulse[1].done() { 2621 } else { 0 };
            let mut excitation_2: i32 = 0;
            excitation_2 += self.pulse[2].process();
            excitation_2 += if !self.pulse[2].done() { 13107 } else { 0 };
            let r = rnd_sample();
            let noise_sample = r.wrapping_mul(self.pulse[3].process()) >> 15;
            let mut sd: i32 = 0;
            sd = sd.wrapping_add((self.svf[0].process(excitation_1).wrapping_add(excitation_1 >> 4)).wrapping_mul(g_1) >> 15);
            sd = sd.wrapping_add((self.svf[1].process(excitation_2).wrapping_add(excitation_2 >> 4)).wrapping_mul(g_2) >> 15);
            sd = sd.wrapping_add(self.svf[2].process(noise_sample));
            let sd = clip(sd);
            buffer[n] = sd as i16;
            buffer[n + 1] = sd as i16;
            n += 2;
        }
    }

    fn render_cymbal(&mut self, _sync: &[u8], buffer: &mut [i16]) {
        if self.init {
            self.svf[0].init();
            self.svf[0].set_mode(SvfMode::Bp);
            self.svf[0].set_resonance(12000);
            self.svf[1].init();
            self.svf[1].set_mode(SvfMode::Hp);
            self.svf[1].set_resonance(2000);
            self.init = false;
        }
        let mut increments = [0u32; 7];
        let note = (40 << 7) + (self.pitch as i32 >> 1);
        increments[0] = cpi(note);
        let root = increments[0] >> 10;
        increments[1] = root.wrapping_mul(24273) >> 4;
        increments[2] = root.wrapping_mul(12561) >> 4;
        increments[3] = root.wrapping_mul(18417) >> 4;
        increments[4] = root.wrapping_mul(22452) >> 4;
        increments[5] = root.wrapping_mul(31858) >> 4;
        increments[6] = increments[0].wrapping_mul(24);
        let xfade = self.parameter[1] as i32;
        self.svf[0].set_frequency(self.parameter[0] >> 1);
        self.svf[1].set_frequency(self.parameter[0] >> 1);
        let hat = &mut self.state.hat;
        for n in 0..buffer.len() {
            self.phase = self.phase.wrapping_add(increments[6]);
            if self.phase < increments[6] {
                hat.rng_state = hat.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
            }
            let mut hat_noise: i32 = 0;
            for k in 0..6 {
                hat.phase[k] = hat.phase[k].wrapping_add(increments[k]);
                hat_noise += (hat.phase[k] >> 31) as i32;
            }
            hat_noise -= 3;
            hat_noise *= 5461;
            let hat_noise = clip(self.svf[0].process(hat_noise));
            let mut noise = ((hat.rng_state >> 16) as i32) - 32768;
            noise = clip(self.svf[1].process(noise >> 1));
            buffer[n] = (hat_noise + ((noise - hat_noise) * xfade >> 15)) as i16;
        }
    }
}
