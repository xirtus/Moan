// SPDX-License-Identifier: MIT
//! Rings "easter egg" string synth part with its formant/chorus/reverb/ensemble
//! effects (Copyright 2015 Emilie Gillet, MIT).

use crate::lumen::stmlib::*;

use super::fx::{Chorus, Ensemble, Reverb};
use super::*;

pub const MAX_STRING_SYNTH_POLYPHONY: usize = 4;
pub const STRING_SYNTH_VOICES: usize = 12;
pub const MAX_CHORD_SIZE: usize = 8;
pub const NUM_HARMONICS: usize = 3;
pub const NUM_FORMANTS: usize = 3;

pub const FX_FORMANT: i32 = 0;
pub const FX_CHORUS: i32 = 1;
pub const FX_REVERB: i32 = 2;
pub const FX_FORMANT_2: i32 = 3;
pub const FX_ENSEMBLE: i32 = 4;
pub const FX_REVERB_2: i32 = 5;

const FLAG_RISING_EDGE: u8 = 1;
const FLAG_FALLING_EDGE: u8 = 2;
const FLAG_GATE: u8 = 4;

// ------------------------------------------------------------------ envelope

#[derive(Default, Clone, Copy)]
struct Envelope {
    level: [f32; 4],
    rate: [f32; 4],
    quartic: [bool; 4],
    segment: i16,
    start_value: f32,
    value: f32,
    phase: f32,
    num_segments: u16,
    sustain_point: u16,
}

impl Envelope {
    fn init(&mut self) {
        self.set_ad(0.1, 0.001);
        self.segment = self.num_segments as i16;
        self.phase = 0.0;
        self.start_value = 0.0;
        self.value = 0.0;
    }
    fn process(&mut self, flags: u8) -> f32 {
        if flags & FLAG_RISING_EDGE != 0 {
            self.start_value = if self.segment as i32 == self.num_segments as i32 { self.level[0] } else { self.value };
            self.segment = 0;
            self.phase = 0.0;
        } else if flags & FLAG_FALLING_EDGE != 0 && self.sustain_point != 0 {
            self.start_value = self.value;
            self.segment = self.sustain_point as i16;
            self.phase = 0.0;
        } else if self.phase >= 1.0 {
            self.start_value = self.level[self.segment as usize + 1];
            self.segment += 1;
            self.phase = 0.0;
        }
        let done = self.segment as i32 == self.num_segments as i32;
        let sustained =
            self.sustain_point != 0 && self.segment as i32 == self.sustain_point as i32 && flags & FLAG_GATE != 0;
        let mut phase_increment = 0.0;
        if !sustained && !done {
            phase_increment = self.rate[self.segment as usize];
        }
        let mut t = self.phase;
        if self.quartic[self.segment as usize] {
            t = 1.0 - t;
            t *= t;
            t *= t;
            t = 1.0 - t;
        }
        self.phase += phase_increment;
        self.value = self.start_value + (self.level[self.segment as usize + 1] - self.start_value) * t;
        self.value
    }
    fn set_ad(&mut self, attack: f32, decay: f32) {
        self.num_segments = 2;
        self.sustain_point = 0;
        self.level[0] = 0.0;
        self.level[1] = 1.0;
        self.level[2] = 0.0;
        self.rate[0] = attack;
        self.rate[1] = decay;
        self.quartic[0] = false;
        self.quartic[1] = true;
    }
}

// ---------------------------------------------------------------- oscillator

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    BrightSquare,
    DarkSquare,
}

#[derive(Default, Clone, Copy)]
struct Oscillator {
    high: bool,
    phase: f32,
    phase_increment: f32,
    next_sample: f32,
    next_sample_saw: f32,
    filter_state: f32,
    gain: f32,
    gain_saw: f32,
}

#[inline]
fn this_blep(t: f32) -> f32 {
    0.5 * t * t
}
#[inline]
fn next_blep(t: f32) -> f32 {
    let t = 1.0 - t;
    -0.5 * t * t
}

impl Oscillator {
    fn init(&mut self) {
        self.phase = 0.0;
        self.phase_increment = 0.01;
        self.filter_state = 0.0;
        self.high = false;
        self.next_sample = 0.0;
        self.next_sample_saw = 0.0;
        self.gain = 0.0;
        self.gain_saw = 0.0;
    }

    fn render(&mut self, shape: Shape, interpolate_pitch: bool, target_increment: f32, mut target_gain: f32, target_gain_saw: f32, out: &mut [f32]) {
        if target_increment >= 0.17 {
            target_gain *= 1.0 - (target_increment - 0.17) * 12.5;
            if target_increment >= 0.25 {
                return;
            }
        }
        let size = out.len() as f32;
        let mut phase = self.phase;
        let mut pi_value = self.phase_increment;
        let pi_inc = (target_increment - self.phase_increment) / size;
        let mut g_value = self.gain;
        let g_inc = (target_gain - self.gain) / size;
        let mut gs_value = self.gain_saw;
        let gs_inc = (target_gain_saw - self.gain_saw) / size;
        let mut next_sample = self.next_sample;
        let mut next_sample_saw = self.next_sample_saw;
        let mut filter_state = self.filter_state;
        let mut high = self.high;
        for o in out.iter_mut() {
            let mut this_sample = next_sample;
            let mut this_sample_saw = next_sample_saw;
            next_sample = 0.0;
            next_sample_saw = 0.0;
            let increment = if interpolate_pitch {
                pi_value += pi_inc;
                pi_value
            } else {
                target_increment
            };
            phase += increment;
            const PW: f32 = 0.5;
            if !high && phase >= PW {
                let t = (phase - PW) / increment;
                this_sample += this_blep(t);
                next_sample += next_blep(t);
                high = true;
            }
            if phase >= 1.0 {
                phase -= 1.0;
                let t = phase / increment;
                let a = this_blep(t);
                let b = next_blep(t);
                this_sample -= a;
                next_sample -= b;
                this_sample_saw -= a;
                next_sample_saw -= b;
                high = false;
            }
            next_sample += if phase < PW { 0.0 } else { 1.0 };
            next_sample_saw += phase;
            let sample;
            if shape == Shape::DarkSquare {
                let c = increment * 2.0;
                this_sample = 4.0 * (this_sample - 0.5);
                filter_state += c * (this_sample - filter_state);
                sample = filter_state;
            } else {
                let c = increment * 2.0;
                this_sample = 2.0 * this_sample - 1.0;
                filter_state += c * (this_sample - filter_state);
                sample = (this_sample - filter_state) * 0.5;
            }
            this_sample_saw = 2.0 * this_sample_saw - 1.0;
            g_value += g_inc;
            gs_value += gs_inc;
            *o += sample * g_value + this_sample_saw * gs_value;
        }
        self.phase_increment = pi_value;
        self.gain = g_value;
        self.gain_saw = gs_value;
        self.high = high;
        self.phase = phase;
        self.next_sample = next_sample;
        self.next_sample_saw = next_sample_saw;
        self.filter_state = filter_state;
    }
}

#[derive(Default, Clone, Copy)]
struct Voice {
    oscillator: [Oscillator; NUM_HARMONICS],
}

impl Voice {
    fn init(&mut self) {
        for o in self.oscillator.iter_mut() {
            o.init();
        }
    }
    fn render(&mut self, mut frequency: f32, amplitudes: &[f32], summed_harmonics: usize, out: &mut [f32]) {
        self.oscillator[0].render(Shape::DarkSquare, true, frequency, amplitudes[0], amplitudes[1], out);
        for i in 1..summed_harmonics {
            frequency *= 2.0;
            self.oscillator[i].render(Shape::BrightSquare, false, frequency, amplitudes[2 * i], amplitudes[2 * i + 1], out);
        }
    }
}

// ---------------------------------------------------------------------- part

#[derive(Default, Clone, Copy)]
struct VoiceGroup {
    tonic: f32,
    envelope: Envelope,
    chord: i32,
    structure: f32,
}

const REGISTRATIONS: [[f32; NUM_HARMONICS * 2]; 11] = [
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    [1.0, 0.1, 0.0, 0.0, 1.0, 0.0],
    [1.0, 0.5, 1.0, 0.0, 1.0, 0.0],
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    [0.0, 1.0, 1.0, 1.0, 1.0, 0.0],
    [0.0, 0.5, 1.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
];

const fn c8(v: [f32; 8]) -> [f32; 8] {
    v
}
const fn c6(v: [f32; 6]) -> [f32; 8] {
    [v[0], v[1], v[2], v[3], v[4], v[5], 0.0, 0.0]
}
const fn c4(v: [f32; 4]) -> [f32; 8] {
    [v[0], v[1], v[2], v[3], 0.0, 0.0, 0.0, 0.0]
}
const fn c3(v: [f32; 3]) -> [f32; 8] {
    [v[0], v[1], v[2], 0.0, 0.0, 0.0, 0.0, 0.0]
}

/// Chord table by Bryan Noll (BRYAN_CHORDS is defined in rings/dsp/dsp.h).
static CHORDS: [[[f32; MAX_CHORD_SIZE]; NUM_CHORDS as usize]; MAX_STRING_SYNTH_POLYPHONY] = [
    [
        c8([-12.0, -0.01, 0.0, 0.01, 0.02, 11.99, 12.0, 24.0]),
        c8([-12.0, -5.01, -5.0, 0.0, 7.0, 12.0, 19.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 5.0, 7.0, 12.0, 17.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 0.01, 3.0, 12.0, 19.0, 24.0]),
        c8([-12.0, -5.01, -5.0, 0.0, 3.0, 10.0, 19.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 3.0, 10.0, 14.0, 19.0, 24.0]),
        c8([-12.0, -5.01, -5.0, 0.0, 3.0, 10.0, 17.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 2.0, 9.0, 16.0, 19.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 4.0, 11.0, 14.0, 19.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 4.0, 7.0, 11.0, 19.0, 24.0]),
        c8([-12.0, -5.0, 0.0, 4.0, 7.0, 12.0, 19.0, 24.0]),
    ],
    [
        c6([-12.0, -0.01, 0.0, 0.01, 12.0, 12.01]),
        c6([-12.0, -5.01, -5.0, 0.0, 7.0, 12.0]),
        c6([-12.0, -5.0, 0.0, 5.0, 7.0, 12.0]),
        c6([-12.0, -5.0, 0.0, 0.01, 3.0, 12.0]),
        c6([-12.0, -5.01, -5.0, 0.0, 3.0, 10.0]),
        c6([-12.0, -5.0, 0.0, 3.0, 10.0, 14.0]),
        c6([-12.0, -5.0, 0.0, 3.0, 10.0, 17.0]),
        c6([-12.0, -5.0, 0.0, 2.0, 9.0, 16.0]),
        c6([-12.0, -5.0, 0.0, 4.0, 11.0, 14.0]),
        c6([-12.0, -5.0, 0.0, 4.0, 7.0, 11.0]),
        c6([-12.0, -5.0, 0.0, 4.0, 7.0, 12.0]),
    ],
    [
        c4([-12.0, 0.0, 0.01, 12.0]),
        c4([-12.0, 6.99, 7.0, 12.0]),
        c4([-12.0, 5.0, 7.0, 12.0]),
        c4([-12.0, 3.0, 11.99, 12.0]),
        c4([-12.0, 3.0, 9.99, 10.0]),
        c4([-12.0, 3.0, 10.0, 14.0]),
        c4([-12.0, 3.0, 10.0, 17.0]),
        c4([-12.0, 2.0, 9.0, 16.0]),
        c4([-12.0, 4.0, 11.0, 14.0]),
        c4([-12.0, 4.0, 7.0, 11.0]),
        c4([-12.0, 4.0, 7.0, 12.0]),
    ],
    [
        c3([0.0, 0.01, 12.0]),
        c3([0.0, 7.0, 12.0]),
        c3([5.0, 7.0, 12.0]),
        c3([0.0, 3.0, 12.0]),
        c3([0.0, 3.0, 10.0]),
        c3([3.0, 10.0, 14.0]),
        c3([3.0, 10.0, 17.0]),
        c3([2.0, 9.0, 16.0]),
        c3([4.0, 11.0, 14.0]),
        c3([4.0, 7.0, 11.0]),
        c3([4.0, 7.0, 12.0]),
    ],
];

const FORMANTS: [[f32; NUM_FORMANTS]; 5] =
    [[700.0, 1100.0, 2400.0], [500.0, 1300.0, 1700.0], [400.0, 2000.0, 2500.0], [600.0, 800.0, 2400.0], [300.0, 900.0, 2200.0]];

pub struct StringSynthPart {
    voice: [Voice; STRING_SYNTH_VOICES],
    group: [VoiceGroup; MAX_STRING_SYNTH_POLYPHONY],
    formant_filter: [Svf; NUM_FORMANTS],
    ensemble: Ensemble,
    reverb: Reverb,
    chorus: Chorus,
    limiter: RLimiter,
    active_group: i32,
    polyphony: i32,
    acquisition_delay: i32,
    fx_type: i32,
    note_filter: NoteFilter,
    filter_in_buffer: [f32; MAX_BLOCK_SIZE],
    filter_out_buffer: [f32; MAX_BLOCK_SIZE],
    clear_fx: bool,
}

impl Default for StringSynthPart {
    fn default() -> Self {
        Self {
            voice: Default::default(),
            group: Default::default(),
            formant_filter: Default::default(),
            ensemble: Ensemble::default(),
            reverb: Reverb::default(),
            chorus: Chorus::default(),
            limiter: RLimiter::default(),
            active_group: 0,
            polyphony: 1,
            acquisition_delay: 0,
            fx_type: FX_ENSEMBLE,
            note_filter: NoteFilter::default(),
            filter_in_buffer: [0.0; MAX_BLOCK_SIZE],
            filter_out_buffer: [0.0; MAX_BLOCK_SIZE],
            clear_fx: false,
        }
    }
}

impl StringSynthPart {
    pub fn init(&mut self, reverb_buffer: &mut [u16]) {
        self.active_group = 0;
        self.acquisition_delay = 0;
        self.polyphony = 1;
        self.fx_type = FX_ENSEMBLE;
        for v in self.voice.iter_mut() {
            v.init();
        }
        for g in self.group.iter_mut() {
            g.tonic = 0.0;
            g.envelope.init();
        }
        for f in self.formant_filter.iter_mut() {
            f.init();
        }
        self.limiter.init();
        self.reverb.init(reverb_buffer);
        self.chorus.init(reverb_buffer);
        self.ensemble.init(reverb_buffer);
        self.note_filter.init(SAMPLE_RATE / MAX_BLOCK_SIZE as f32, 0.001, 0.005, 0.050, 0.004);
    }

    pub fn set_polyphony(&mut self, polyphony: i32) {
        let old = self.polyphony;
        self.polyphony = polyphony.min(MAX_STRING_SYNTH_POLYPHONY as i32);
        for i in old..self.polyphony {
            self.group[i as usize].tonic = self.group[0].tonic + i as f32 * 0.01;
        }
        if self.active_group >= self.polyphony {
            self.active_group = 0;
        }
    }

    pub fn set_fx(&mut self, fx_type: i32) {
        if fx_type % 3 != self.fx_type % 3 {
            self.clear_fx = true;
        }
        self.fx_type = fx_type;
    }

    fn process_envelopes(&mut self, shape: f32, flags: &[u8], values: &mut [f32]) {
        let decay = shape;
        let attack = if shape < 0.5 { 0.0 } else { (shape - 0.5) * 2.0 };
        let period = SAMPLE_RATE / MAX_BLOCK_SIZE as f32;
        let attack_time = semitones_to_ratio(attack * 96.0) * 0.005 * period;
        let decay_time = semitones_to_ratio(decay * 84.0) * 0.180 * period;
        let attack_rate = 1.0 / attack_time;
        let decay_rate = 1.0 / decay_time;
        for i in 0..self.polyphony as usize {
            let mut drone = if shape < 0.98 { 0.0 } else { (shape - 0.98) * 55.0 };
            if drone >= 1.0 {
                drone = 1.0;
            }
            self.group[i].envelope.set_ad(attack_rate, decay_rate);
            let value = self.group[i].envelope.process(flags[i]);
            values[i] = value + (1.0 - value) * drone;
        }
    }

    fn compute_registration(gain: f32, mut registration: f32, amplitudes: &mut [f32; NUM_HARMONICS * 2]) {
        registration *= 11.0 - 1.001;
        let (ri, rf) = integral_fractional(registration);
        let mut total = 0.0;
        for i in 0..NUM_HARMONICS * 2 {
            let a = REGISTRATIONS[ri as usize][i];
            let b = REGISTRATIONS[ri as usize + 1][i];
            amplitudes[i] = a + (b - a) * rf;
            total += amplitudes[i];
        }
        for a in amplitudes.iter_mut() {
            *a = gain * *a / total;
        }
    }

    fn process_formant_filter(&mut self, mut vowel: f32, shift: f32, resonance: f32, out: &mut [f32], aux: &mut [f32]) {
        let size = out.len();
        for i in 0..size {
            self.filter_in_buffer[i] = out[i] + aux[i];
        }
        out.fill(0.0);
        aux.fill(0.0);
        vowel *= 5.0 - 1.001;
        let (vi, vf) = integral_fractional(vowel);
        for i in 0..NUM_FORMANTS {
            let a = FORMANTS[vi as usize][i];
            let b = FORMANTS[vi as usize + 1][i];
            let mut f = a + (b - a) * vf;
            f *= shift;
            self.formant_filter[i].set_f_q(FreqApprox::Dirty, f / SAMPLE_RATE, resonance);
            self.formant_filter[i].process_buf(
                FilterMode::BandPass,
                &self.filter_in_buffer[..size],
                &mut self.filter_out_buffer[..size],
            );
            let pan = i as f32 * 0.3 + 0.2;
            for j in 0..size {
                out[j] += self.filter_out_buffer[j] * pan * 0.5;
                aux[j] += self.filter_out_buffer[j] * (1.0 - pan) * 0.5;
            }
        }
    }

    pub fn process(
        &mut self,
        ps: &PerformanceState,
        patch: &Patch,
        reverb_buffer: &mut [u16],
        input: &[f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let size = input.len();
        let out = &mut out[..size];
        let aux = &mut aux[..size];
        let mut envelope_flags = [0u8; MAX_STRING_SYNTH_POLYPHONY];
        self.note_filter.process(ps.note, ps.strum);
        if ps.strum {
            self.group[self.active_group as usize].tonic = self.note_filter.stable_note();
            envelope_flags[self.active_group as usize] = FLAG_FALLING_EDGE;
            self.active_group = (self.active_group + 1) % self.polyphony;
            envelope_flags[self.active_group as usize] = FLAG_RISING_EDGE;
            self.acquisition_delay = 3;
        }
        if self.acquisition_delay != 0 {
            self.acquisition_delay -= 1;
        } else {
            let g = &mut self.group[self.active_group as usize];
            g.tonic = self.note_filter.note();
            g.chord = ps.chord;
            g.structure = patch.structure;
            envelope_flags[self.active_group as usize] |= FLAG_GATE;
        }
        let mut envelope_values = [0.0f32; MAX_STRING_SYNTH_POLYPHONY];
        self.process_envelopes(patch.damping, &envelope_flags, &mut envelope_values);

        aux.copy_from_slice(input);
        out.copy_from_slice(input);
        let polyphony = self.polyphony as usize;
        let chord_size = (STRING_SYNTH_VOICES / polyphony).min(MAX_CHORD_SIZE);
        for group in 0..polyphony {
            let mut harmonics = [0.0f32; NUM_HARMONICS * 2];
            Self::compute_registration(envelope_values[group] * 0.25, patch.brightness, &mut harmonics);
            let chord = &CHORDS[polyphony - 1][self.group[group].chord as usize];
            for chord_note in 0..chord_size {
                let n = chord[chord_note];
                let amp = if (0.0..=17.0).contains(&n) { 1.0 } else { 0.7 };
                let mut note = 0.0;
                note += self.group[group].tonic;
                note += ps.tonic;
                note += ps.fm;
                note += n;
                let mut amplitudes = [0.0f32; NUM_HARMONICS * 2];
                for i in 0..NUM_HARMONICS * 2 {
                    amplitudes[i] = amp * harmonics[i];
                }
                let num_harmonics =
                    if polyphony >= 2 && chord_note < 2 { NUM_HARMONICS - 1 } else { NUM_HARMONICS };
                for i in num_harmonics..NUM_HARMONICS {
                    amplitudes[2 * (num_harmonics - 1)] += amplitudes[2 * i];
                    amplitudes[2 * (num_harmonics - 1) + 1] += amplitudes[2 * i + 1];
                }
                let frequency = semitones_to_ratio(note - 69.0) * A3;
                let dest: &mut [f32] = if (group + chord_note) & 1 != 0 { &mut *out } else { &mut *aux };
                self.voice[group * chord_size + chord_note].render(frequency, &amplitudes, num_harmonics, dest);
            }
        }

        if self.clear_fx {
            self.reverb.clear(reverb_buffer);
            self.clear_fx = false;
        }

        match self.fx_type {
            FX_FORMANT | FX_FORMANT_2 => {
                let f1 = self.fx_type == FX_FORMANT;
                self.process_formant_filter(patch.position, if f1 { 1.0 } else { 1.1 }, if f1 { 25.0 } else { 10.0 }, out, aux);
            }
            FX_CHORUS => {
                self.chorus.set_amount(patch.position);
                self.chorus.set_depth(0.15 + 0.5 * patch.position);
                self.chorus.process(reverb_buffer, out, aux);
            }
            FX_ENSEMBLE => {
                self.ensemble.set_amount(patch.position * (2.0 - patch.position));
                self.ensemble.set_depth(0.2 + 0.8 * patch.position * patch.position);
                self.ensemble.process(reverb_buffer, out, aux);
            }
            FX_REVERB | FX_REVERB_2 => {
                self.reverb.set_amount(patch.position * 0.5);
                self.reverb.set_diffusion(0.625);
                self.reverb.set_time(if self.fx_type == FX_REVERB {
                    0.5 + 0.49 * patch.position
                } else {
                    0.3 + 0.6 * patch.position
                });
                self.reverb.set_input_gain(0.2);
                self.reverb.set_lp(if self.fx_type == FX_REVERB { 0.3 } else { 0.6 });
                self.reverb.process(reverb_buffer, out, aux);
            }
            _ => {}
        }
        for x in aux.iter_mut() {
            *x = -*x;
        }
        self.limiter.process(out, aux, 1.0);
    }
}
