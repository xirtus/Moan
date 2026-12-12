// SPDX-License-Identifier: MIT
//! Rings `Part`: polyphony, model selection and voice rendering
//! (Copyright 2015 Emilie Gillet, MIT).

use alloc::boxed::Box;

use crate::lumen::stmlib::*;

use super::fx::Reverb;
use super::*;

pub const MAX_POLYPHONY: usize = 4;
pub const NUM_STRINGS: usize = MAX_POLYPHONY * 2;

pub const MODEL_MODAL: i32 = 0;
pub const MODEL_SYMPATHETIC_STRING: i32 = 1;
pub const MODEL_STRING: i32 = 2;
pub const MODEL_FM_VOICE: i32 = 3;
pub const MODEL_SYMPATHETIC_STRING_QUANTIZED: i32 = 4;
pub const MODEL_STRING_AND_REVERB: i32 = 5;

const fn ch8(v: [f32; 8]) -> [f32; 8] {
    v
}
const fn ch4(v: [f32; 4]) -> [f32; 8] {
    [v[0], v[1], v[2], v[3], 0.0, 0.0, 0.0, 0.0]
}
const fn ch2(a: f32, b: f32) -> [f32; 8] {
    [a, b, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
}
const DUO: [[f32; 8]; 11] = [
    ch2(0.0, -12.0),
    ch2(0.0, 2.0),
    ch2(0.0, 3.0),
    ch2(0.0, 4.0),
    ch2(0.0, 5.0),
    ch2(0.0, 7.0),
    ch2(0.0, 9.0),
    ch2(0.0, 10.0),
    ch2(0.0, 11.0),
    ch2(0.0, 12.0),
    ch2(-12.0, 12.0),
];

/// Chord table by Bryan Noll (BRYAN_CHORDS is defined in rings/dsp/dsp.h).
pub static CHORDS: [[[f32; 8]; 11]; MAX_POLYPHONY] = [
    [
        ch8([-12.0, -0.01, 0.0, 0.01, 0.02, 11.98, 11.99, 12.0]),
        ch8([-12.0, -5.0, 0.0, 6.99, 7.0, 11.99, 12.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 5.0, 7.0, 11.99, 12.0, 17.0]),
        ch8([-12.0, -5.0, 0.0, 3.0, 7.0, 3.01, 12.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 3.0, 7.0, 3.01, 10.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 3.0, 14.0, 3.01, 10.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 3.0, 7.0, 3.01, 10.0, 17.0]),
        ch8([-12.0, -5.0, 0.0, 2.0, 7.0, 9.0, 16.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 4.0, 7.0, 11.0, 14.0, 19.0]),
        ch8([-12.0, -5.0, 0.0, 4.0, 7.0, 11.0, 10.99, 19.0]),
        ch8([-12.0, -5.0, 0.0, 4.0, 7.0, 11.99, 12.0, 19.0]),
    ],
    [
        ch4([-12.0, 0.0, 0.01, 12.0]),
        ch4([-12.0, 6.99, 7.0, 12.0]),
        ch4([-12.0, 5.0, 7.0, 12.0]),
        ch4([-12.0, 3.0, 11.99, 12.0]),
        ch4([-12.0, 3.0, 10.0, 12.0]),
        ch4([-12.0, 3.0, 10.0, 14.0]),
        ch4([-12.0, 3.0, 10.0, 17.0]),
        ch4([-12.0, 2.0, 9.0, 16.0]),
        ch4([-12.0, 4.0, 11.0, 14.0]),
        ch4([-12.0, 4.0, 7.0, 11.0]),
        ch4([-12.0, 4.0, 7.0, 12.0]),
    ],
    DUO,
    DUO,
];

const MODEL_GAINS: [f32; 6] = [1.4, 1.0, 1.4, 0.7, 1.0, 1.4];
const PING_PATTERN: [i32; 8] = [1, 0, 2, 1, 0, 2, 1, 0];

#[inline]
fn squash(mut x: f32) -> f32 {
    if x < 0.5 {
        x *= 2.0;
        x *= x;
        x *= x;
        x *= x;
        x *= x;
        x *= 0.5;
    } else {
        x = 2.0 - 2.0 * x;
        x *= x;
        x *= x;
        x *= x;
        x *= x;
        x = 1.0 - 0.5 * x;
    }
    x
}

pub struct Part {
    bypass: bool,
    dirty: bool,
    model: i32,
    active_voice: i32,
    step_counter: u32,
    polyphony: i32,
    resonator: Box<[Resonator; MAX_POLYPHONY]>,
    string: Box<[RString; NUM_STRINGS]>,
    lfo: [CosineOscillator; NUM_STRINGS],
    fm_voice: [FmVoice; MAX_POLYPHONY],
    excitation_filter: [Svf; MAX_POLYPHONY],
    dc_blocker: [DcBlocker; MAX_POLYPHONY],
    plucker: [Plucker; MAX_POLYPHONY],
    note: [f32; MAX_POLYPHONY],
    note_filter: NoteFilter,
    resonator_input: [f32; MAX_BLOCK_SIZE],
    sympathetic_resonator_input: [f32; MAX_BLOCK_SIZE],
    noise_burst_buffer: [f32; MAX_BLOCK_SIZE],
    out_buffer: [f32; MAX_BLOCK_SIZE],
    aux_buffer: [f32; MAX_BLOCK_SIZE],
    reverb: Reverb,
    limiter: RLimiter,
}

impl Default for Part {
    fn default() -> Self {
        Self {
            bypass: false,
            dirty: true,
            model: 0,
            active_voice: 0,
            step_counter: 0,
            polyphony: 1,
            resonator: Box::new(core::array::from_fn(|_| Resonator::default())),
            string: Box::new(core::array::from_fn(|_| RString::default())),
            lfo: Default::default(),
            fm_voice: Default::default(),
            excitation_filter: Default::default(),
            dc_blocker: Default::default(),
            plucker: Default::default(),
            note: [0.0; MAX_POLYPHONY],
            note_filter: NoteFilter::default(),
            resonator_input: [0.0; MAX_BLOCK_SIZE],
            sympathetic_resonator_input: [0.0; MAX_BLOCK_SIZE],
            noise_burst_buffer: [0.0; MAX_BLOCK_SIZE],
            out_buffer: [0.0; MAX_BLOCK_SIZE],
            aux_buffer: [0.0; MAX_BLOCK_SIZE],
            reverb: Reverb::default(),
            limiter: RLimiter::default(),
        }
    }
}

impl Part {
    pub fn init(&mut self, reverb_buffer: &mut [u16]) {
        self.active_voice = 0;
        self.note = [0.0; MAX_POLYPHONY];
        self.bypass = false;
        self.polyphony = 1;
        self.model = MODEL_MODAL;
        self.dirty = true;
        for i in 0..MAX_POLYPHONY {
            self.excitation_filter[i].init();
            self.plucker[i].init();
            self.dc_blocker[i].init(1.0 - 10.0 / SAMPLE_RATE);
        }
        self.reverb.init(reverb_buffer);
        self.limiter.init();
        self.note_filter.init(SAMPLE_RATE / MAX_BLOCK_SIZE as f32, 0.001, 0.010, 0.050, 0.004);
    }

    pub fn bypass(&self) -> bool {
        self.bypass
    }
    pub fn set_bypass(&mut self, b: bool) {
        self.bypass = b;
    }
    pub fn polyphony(&self) -> i32 {
        self.polyphony
    }
    pub fn set_polyphony(&mut self, polyphony: i32) {
        let old = self.polyphony;
        self.polyphony = polyphony.min(MAX_POLYPHONY as i32);
        for i in old..self.polyphony {
            self.note[i as usize] = self.note[0] + i as f32 * 0.05;
        }
        self.dirty = true;
    }
    pub fn model(&self) -> i32 {
        self.model
    }
    pub fn set_model(&mut self, model: i32) {
        if model != self.model {
            self.model = model;
            self.dirty = true;
        }
    }

    fn configure_resonators(&mut self) {
        if !self.dirty {
            return;
        }
        match self.model {
            MODEL_MODAL => {
                let resolution = 64 / self.polyphony - 4;
                for i in 0..self.polyphony as usize {
                    self.resonator[i].init();
                    self.resonator[i].set_resolution(resolution);
                }
            }
            MODEL_SYMPATHETIC_STRING | MODEL_STRING | MODEL_SYMPATHETIC_STRING_QUANTIZED | MODEL_STRING_AND_REVERB => {
                const LFO_FREQUENCIES: [f32; NUM_STRINGS] = [0.5, 0.4, 0.35, 0.23, 0.211, 0.2, 0.171, 0.0];
                for i in 0..NUM_STRINGS {
                    let has_dispersion = self.model == MODEL_STRING || self.model == MODEL_STRING_AND_REVERB;
                    self.string[i].init(has_dispersion);
                    let mut f_lfo = MAX_BLOCK_SIZE as f32 / SAMPLE_RATE;
                    f_lfo *= LFO_FREQUENCIES[i];
                    self.lfo[i].init_approximate(f_lfo);
                }
                for i in 0..self.polyphony as usize {
                    self.plucker[i].init();
                }
            }
            MODEL_FM_VOICE => {
                for i in 0..self.polyphony as usize {
                    self.fm_voice[i].init();
                }
            }
            _ => {}
        }
        if self.active_voice >= self.polyphony {
            self.active_voice = 0;
        }
        self.dirty = false;
    }

    fn compute_sympathetic_strings_notes(&self, tonic: f32, note: f32, mut parameter: f32, destination: &mut [f32], num_strings: usize) {
        let notes = [
            tonic,
            note - 12.0,
            note - 7.01955,
            note,
            note + 7.01955,
            note + 12.0,
            note + 19.01955,
            note + 24.0,
            note + 24.0,
        ];
        const DETUNINGS: [f32; 4] = [0.013, 0.011, 0.007, 0.017];
        if parameter >= 2.0 {
            let chord_index = (parameter - 2.0) as i32 as usize;
            let chord = &CHORDS[(self.polyphony - 1) as usize][chord_index];
            for i in 0..num_strings {
                destination[i] = chord[i] + note;
            }
            return;
        }
        let num_detuned_strings = (num_strings - 1) >> 1;
        let first_detuned_string = num_strings - num_detuned_strings;
        for i in 0..first_detuned_string {
            let mut n = 3.0f32;
            if i != 0 {
                n = parameter * 7.0;
                parameter += (1.0 - parameter) * 0.2;
            }
            let (ni, nf) = integral_fractional(n);
            let nf = squash(nf);
            let a = notes[ni as usize];
            let b = notes[ni as usize + 1];
            let n = a + (b - a) * nf;
            destination[i] = n;
            if i + first_detuned_string < num_strings {
                destination[i + first_detuned_string] = destination[i] + DETUNINGS[i & 3];
            }
        }
    }

    fn render_modal_voice(&mut self, voice: usize, ps: &PerformanceState, patch: &Patch, frequency: f32, filter_cutoff: f32, size: usize) {
        if ps.internal_exciter && voice as i32 == self.active_voice && ps.strum {
            self.resonator_input[0] += 0.25 * semitones_to_ratio(filter_cutoff * filter_cutoff * 24.0) / filter_cutoff;
        }
        self.excitation_filter[voice].process_in_place(FilterMode::LowPass, &mut self.resonator_input[..size]);
        let r = &mut self.resonator[voice];
        r.set_frequency(frequency);
        r.set_structure(patch.structure);
        r.set_brightness(patch.brightness * patch.brightness);
        r.set_position(patch.position);
        r.set_damping(patch.damping);
        r.process(&self.resonator_input[..size], &mut self.out_buffer[..size], &mut self.aux_buffer[..size]);
    }

    fn render_fm_voice(&mut self, voice: usize, ps: &PerformanceState, patch: &Patch, frequency: f32, size: usize) {
        let v = &mut self.fm_voice[voice];
        if ps.internal_exciter && voice as i32 == self.active_voice && ps.strum {
            v.trigger_internal_envelope();
        }
        v.set_frequency(frequency);
        v.set_ratio(patch.structure);
        v.set_brightness(patch.brightness);
        v.set_feedback_amount(patch.position);
        v.set_position(0.0);
        v.set_damping(patch.damping);
        v.process(&self.resonator_input[..size], &mut self.out_buffer[..size], &mut self.aux_buffer[..size]);
    }

    fn render_string_voice(&mut self, voice: usize, ps: &PerformanceState, patch: &Patch, frequency: f32, filter_cutoff: f32, size: usize) {
        let mut num_strings = 1usize;
        let mut frequencies = [0.0f32; NUM_STRINGS];
        if self.model == MODEL_SYMPATHETIC_STRING || self.model == MODEL_SYMPATHETIC_STRING_QUANTIZED {
            num_strings = 2 * MAX_POLYPHONY / self.polyphony as usize;
            let parameter =
                if self.model == MODEL_SYMPATHETIC_STRING { patch.structure } else { 2.0 + ps.chord as f32 };
            self.compute_sympathetic_strings_notes(
                ps.tonic + ps.fm,
                ps.tonic + self.note[voice] + ps.fm,
                parameter,
                &mut frequencies,
                num_strings,
            );
            for f in frequencies[..num_strings].iter_mut() {
                *f = semitones_to_ratio(*f - 69.0) * A3;
            }
        } else {
            frequencies[0] = frequency;
        }

        if voice as i32 == self.active_voice {
            let gain = 1.0 / libm::sqrtf(num_strings as f32 * 2.0);
            for x in self.resonator_input[..size].iter_mut() {
                *x *= gain;
            }
        }
        self.excitation_filter[voice].process_in_place(FilterMode::LowPass, &mut self.resonator_input[..size]);

        if ps.internal_exciter {
            if voice as i32 == self.active_voice && ps.strum {
                self.plucker[voice].trigger(frequency, filter_cutoff * 8.0, patch.position);
            }
            self.plucker[voice].process(&mut self.noise_burst_buffer[..size]);
            for i in 0..size {
                self.resonator_input[i] += self.noise_burst_buffer[i];
            }
        }
        self.dc_blocker[voice].process(&mut self.resonator_input[..size]);

        self.out_buffer[..size].fill(0.0);
        self.aux_buffer[..size].fill(0.0);

        let structure = patch.structure;
        let dispersion = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.35135
        } else {
            0.0
        };

        for string in 0..num_strings {
            let i = voice + string * self.polyphony as usize;
            let lfo_value = self.lfo[i].next();
            let mut brightness = patch.brightness;
            let mut damping = patch.damping;
            let mut position = patch.position;
            let mut glide = 1.0;
            let string_index = string as f32 / num_strings as f32;
            let mut sympathetic = false;
            if self.model == MODEL_STRING_AND_REVERB {
                damping *= 2.0 - damping;
            }
            if string > 0 && ps.internal_exciter {
                brightness *= 2.0 - brightness;
                brightness *= 2.0 - brightness;
                damping = 0.7 + patch.damping * 0.27;
                let amount = (0.5 - libm::fabsf(0.5 - patch.position)) * 0.9;
                position = patch.position + lfo_value * amount;
                glide = semitones_to_ratio((brightness - 1.0) * 36.0);
                sympathetic = true;
            }
            let s = &mut self.string[i];
            s.set_dispersion(dispersion);
            s.set_frequency_glide(frequencies[string], glide);
            s.set_brightness(brightness);
            s.set_position(position);
            s.set_damping(damping + string_index * (0.95 - damping));
            let input = if sympathetic { &self.sympathetic_resonator_input } else { &self.resonator_input };
            s.process(&input[..size], &mut self.out_buffer[..size], &mut self.aux_buffer[..size]);
            if string == 0 {
                let gain = 0.2 / num_strings as f32;
                for k in 0..size {
                    let sum = self.out_buffer[k] - self.aux_buffer[k];
                    self.sympathetic_resonator_input[k] = gain * sum;
                }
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
        if self.bypass {
            out[..size].copy_from_slice(input);
            aux[..size].copy_from_slice(input);
            return;
        }
        self.configure_resonators();
        self.note_filter.process(ps.note, ps.strum);
        if ps.strum {
            self.note[self.active_voice as usize] = self.note_filter.stable_note();
            if self.polyphony > 1 && self.polyphony & 1 != 0 {
                self.active_voice = PING_PATTERN[(self.step_counter % 8) as usize];
                self.step_counter = (self.step_counter + 1) % 8;
            } else {
                self.active_voice = (self.active_voice + 1) % self.polyphony;
            }
        }
        self.note[self.active_voice as usize] = self.note_filter.note();

        out[..size].fill(0.0);
        aux[..size].fill(0.0);
        for voice in 0..self.polyphony as usize {
            let cutoff = patch.brightness * (2.0 - patch.brightness);
            let note = self.note[voice] + ps.tonic + ps.fm;
            let frequency = semitones_to_ratio(note - 69.0) * A3;
            let filter_cutoff_range = if ps.internal_exciter {
                frequency * semitones_to_ratio((cutoff - 0.5) * 96.0)
            } else {
                0.4 * semitones_to_ratio((cutoff - 1.0) * 108.0)
            };
            let filter_cutoff =
                (if voice as i32 == self.active_voice { filter_cutoff_range } else { 10.0 / SAMPLE_RATE }).min(0.499);
            let filter_q = if ps.internal_exciter { 1.5 } else { 0.8 };
            self.excitation_filter[voice].set_f_q(FreqApprox::Dirty, filter_cutoff, filter_q);
            if voice as i32 == self.active_voice {
                self.resonator_input[..size].copy_from_slice(input);
            } else {
                self.resonator_input[..size].fill(0.0);
            }
            match self.model {
                MODEL_MODAL => self.render_modal_voice(voice, ps, patch, frequency, filter_cutoff, size),
                MODEL_FM_VOICE => self.render_fm_voice(voice, ps, patch, frequency, size),
                _ => self.render_string_voice(voice, ps, patch, frequency, filter_cutoff, size),
            }
            if self.polyphony == 1 {
                for i in 0..size {
                    out[i] += self.out_buffer[i];
                    aux[i] += self.aux_buffer[i];
                }
            } else {
                let dest: &mut [f32] = if voice & 1 != 0 { aux } else { out };
                for i in 0..size {
                    dest[i] += self.out_buffer[i] - self.aux_buffer[i];
                }
            }
        }

        if self.model == MODEL_STRING_AND_REVERB {
            for i in 0..size {
                let l = out[i];
                let r = aux[i];
                out[i] = l * patch.position + (1.0 - patch.position) * r;
                aux[i] = r * patch.position + (1.0 - patch.position) * l;
            }
            self.reverb.set_amount(0.1 + patch.damping * 0.5);
            self.reverb.set_diffusion(0.625);
            self.reverb.set_time(0.35 + 0.63 * patch.damping);
            self.reverb.set_input_gain(0.2);
            self.reverb.set_lp(0.3 + patch.brightness * 0.6);
            self.reverb.process(reverb_buffer, &mut out[..size], &mut aux[..size]);
            for x in aux[..size].iter_mut() {
                *x = -*x;
            }
        }
        self.limiter.process(&mut out[..size], &mut aux[..size], MODEL_GAINS[self.model as usize]);
    }
}
