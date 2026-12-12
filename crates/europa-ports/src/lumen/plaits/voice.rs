// SPDX-License-Identifier: MIT
//! Plaits `Voice`: engine selection, internal decay envelope, LPG and output post-processing
//! (Copyright 2016 Emilie Gillet, MIT).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::engines;
use super::*;
use crate::bogaudio::dsp::f2i32;
use crate::lumen::stmlib::*;

pub const MAX_ENGINES: usize = 16;
const MAX_TRIGGER_DELAY: usize = 8;
const TRIGGER_DELAY: usize = 5;

#[derive(Clone, Copy, Default)]
pub struct LpgEnvelope {
    vactrol_state: f32,
    gain: f32,
    frequency: f32,
    hf_bleed: f32,
    ramp_up: bool,
}

impl LpgEnvelope {
    pub fn init(&mut self) {
        self.vactrol_state = 0.0;
        self.gain = 1.0;
        self.frequency = 0.5;
        self.hf_bleed = 0.0;
    }
    pub fn trigger(&mut self) {
        self.ramp_up = true;
    }
    pub fn process_ping(&mut self, attack: f32, short_decay: f32, decay_tail: f32, hf: f32) {
        if self.ramp_up {
            self.vactrol_state += attack;
            if self.vactrol_state >= 1.0 {
                self.vactrol_state = 1.0;
                self.ramp_up = false;
            }
        }
        let level = if self.ramp_up { self.vactrol_state } else { 0.0 };
        self.process_lp(level, short_decay, decay_tail, hf);
    }
    pub fn process_lp(&mut self, level: f32, short_decay: f32, decay_tail: f32, hf: f32) {
        let vactrol_error = level - self.vactrol_state;
        let s2 = self.vactrol_state * self.vactrol_state;
        let s4 = s2 * s2;
        let tail = 1.0 - self.vactrol_state;
        let tail_2 = tail * tail;
        let coefficient = if vactrol_error > 0.0 { 0.6 } else { short_decay + (1.0 - s4) * decay_tail };
        self.vactrol_state += coefficient * vactrol_error;
        self.gain = self.vactrol_state;
        self.frequency = 0.003 + 0.3 * s4 + hf * 0.04;
        self.hf_bleed = (tail_2 + (1.0 - tail_2) * hf) * hf * hf;
    }
}

#[derive(Clone, Copy, Default)]
pub struct DecayEnvelope {
    value: f32,
}

impl DecayEnvelope {
    pub fn init(&mut self) {
        self.value = 0.0;
    }
    pub fn trigger(&mut self) {
        self.value = 1.0;
    }
    pub fn process(&mut self, decay: f32) {
        self.value *= 1.0 - decay;
    }
    pub fn value(&self) -> f32 {
        self.value
    }
}

#[derive(Clone, Copy, Default)]
pub struct LowPassGate {
    previous_gain: f32,
    filter: Svf,
}

impl LowPassGate {
    pub fn init(&mut self) {
        self.previous_gain = 0.0;
        self.filter.init();
    }
    /// In-place version.
    pub fn process(&mut self, gain: f32, frequency: f32, hf_bleed: f32, in_out: &mut [f32]) {
        let mut gm = ParameterInterpolator::new(self.previous_gain, gain, in_out.len());
        self.filter.set_f_q(FreqApprox::Dirty, frequency, 0.4);
        for x in in_out.iter_mut() {
            let s = *x * gm.next();
            let lp = self.filter.process(FilterMode::LowPass, s);
            *x = lp + (s - lp) * hf_bleed;
        }
        gm.done(&mut self.previous_gain);
    }
    /// float -> short version.
    pub fn process_to_i16(&mut self, gain: f32, frequency: f32, hf_bleed: f32, input: &[f32], out: &mut [i16]) {
        let mut gm = ParameterInterpolator::new(self.previous_gain, gain, input.len());
        self.filter.set_f_q(FreqApprox::Dirty, frequency, 0.4);
        for (o, &x) in out.iter_mut().zip(input) {
            let s = x * gm.next();
            let lp = self.filter.process(FilterMode::LowPass, s);
            *o = clip16(1i32.wrapping_add(f2i32(lp + (s - lp) * hf_bleed))) as i16;
        }
        gm.done(&mut self.previous_gain);
    }
}

#[derive(Clone, Copy, Default)]
struct ChannelPostProcessor {
    limiter: Limiter,
    lpg: LowPassGate,
}

impl ChannelPostProcessor {
    fn init(&mut self) {
        self.lpg.init();
        self.reset();
    }
    fn reset(&mut self) {
        self.limiter.init();
    }
    #[allow(clippy::too_many_arguments)]
    fn process(&mut self, gain: f32, bypass_lpg: bool, lpg_gain: f32, lpg_frequency: f32, lpg_hf_bleed: f32, input: &mut [f32], out: &mut [i16]) {
        if gain < 0.0 {
            self.limiter.process(-gain, input);
        }
        let post_gain = (if gain < 0.0 { 1.0 } else { gain }) * -32767.0;
        if !bypass_lpg {
            self.lpg.process_to_i16(post_gain * lpg_gain, lpg_frequency, lpg_hf_bleed, input, out);
        } else {
            for (o, &x) in out.iter_mut().zip(input.iter()) {
                *o = clip16(1i32.wrapping_add(f2i32(x * post_gain))) as i16;
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Patch {
    pub note: f32,
    pub harmonics: f32,
    pub timbre: f32,
    pub morph: f32,
    pub frequency_modulation_amount: f32,
    pub timbre_modulation_amount: f32,
    pub morph_modulation_amount: f32,
    pub engine: i32,
    pub decay: f32,
    pub lpg_colour: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Modulations {
    pub engine: f32,
    pub note: f32,
    pub frequency: f32,
    pub harmonics: f32,
    pub timbre: f32,
    pub morph: f32,
    pub trigger: f32,
    pub level: f32,
    pub frequency_patched: bool,
    pub timbre_patched: bool,
    pub morph_patched: bool,
    pub trigger_patched: bool,
    pub level_patched: bool,
}

pub struct Voice {
    engines: Vec<(Box<dyn Engine>, PostProcessingSettings)>,
    engine_quantizer: HysteresisQuantizer,
    previous_engine_index: i32,
    engine_cv: f32,
    previous_note: f32,
    trigger_state: bool,
    decay_envelope: DecayEnvelope,
    lpg_envelope: LpgEnvelope,
    trigger_delay_line: [f32; MAX_TRIGGER_DELAY],
    trigger_write_ptr: usize,
    out_post_processor: ChannelPostProcessor,
    aux_post_processor: ChannelPostProcessor,
    out_buffer: [f32; MAX_BLOCK_SIZE],
    aux_buffer: [f32; MAX_BLOCK_SIZE],
}

fn pp(already_enveloped: bool, out_gain: f32, aux_gain: f32) -> PostProcessingSettings {
    PostProcessingSettings { out_gain, aux_gain, already_enveloped }
}

impl Default for Voice {
    fn default() -> Self {
        let mut v = Voice {
            engines: engines::make_all(),
            engine_quantizer: HysteresisQuantizer::default(),
            previous_engine_index: -1,
            engine_cv: 0.0,
            previous_note: 0.0,
            trigger_state: false,
            decay_envelope: DecayEnvelope::default(),
            lpg_envelope: LpgEnvelope::default(),
            trigger_delay_line: [0.0; MAX_TRIGGER_DELAY],
            trigger_write_ptr: 0,
            out_post_processor: ChannelPostProcessor::default(),
            aux_post_processor: ChannelPostProcessor::default(),
            out_buffer: [0.0; MAX_BLOCK_SIZE],
            aux_buffer: [0.0; MAX_BLOCK_SIZE],
        };
        v.init();
        v
    }
}

/// Registration order and post-processing settings (upstream `Voice::Init`).
pub(crate) const SETTINGS: [(bool, f32, f32); MAX_ENGINES] = [
    (false, 0.8, 0.8),
    (false, 0.7, 0.6),
    (false, 0.6, 0.6),
    (false, 0.7, 0.6),
    (false, 0.8, 0.8),
    (false, 0.6, 0.6),
    (false, 0.8, 0.8),
    (false, -0.7, 0.8),
    (false, -3.0, 1.0),
    (false, -1.0, -1.0),
    (false, -2.0, 1.0),
    (true, -1.0, 0.8),
    (true, -1.0, 0.8),
    (true, 0.8, 0.8),
    (true, 0.8, 0.8),
    (true, 0.8, 0.8),
];

impl Voice {
    fn init(&mut self) {
        for (i, (e, s)) in self.engines.iter_mut().enumerate() {
            let (a, o, x) = SETTINGS[i];
            *s = pp(a, o, x);
            e.init();
        }
        self.engine_quantizer.init();
        self.previous_engine_index = -1;
        self.engine_cv = 0.0;
        self.out_post_processor.init();
        self.aux_post_processor.init();
        self.decay_envelope.init();
        self.lpg_envelope.init();
        self.trigger_state = false;
        self.previous_note = 0.0;
        self.trigger_delay_line = [0.0; MAX_TRIGGER_DELAY];
        self.trigger_write_ptr = 0;
    }

    pub fn active_engine(&self) -> i32 {
        self.previous_engine_index
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn apply_modulations(base: f32, mut amount: f32, use_external: bool, external: f32, use_internal_envelope: bool, envelope: f32, default_internal: f32, min: f32, max: f32) -> f32 {
        let mut value = base;
        amount *= (amount.abs() - 0.05).max(0.05);
        amount *= 1.05;
        let modulation = if use_external { external } else if use_internal_envelope { envelope } else { default_internal };
        value += amount * modulation;
        constrain(value, min, max)
    }

    /// Renders `out.len()` frames; `out`/`aux` receive the 16-bit DAC values.
    pub fn render(&mut self, patch: &Patch, m: &Modulations, out: &mut [i16], aux: &mut [i16]) {
        let size = out.len();
        // DelayLine<float, 8>::Write / Read(5)
        self.trigger_delay_line[self.trigger_write_ptr] = m.trigger;
        self.trigger_write_ptr = (self.trigger_write_ptr + MAX_TRIGGER_DELAY - 1) % MAX_TRIGGER_DELAY;
        let ta = self.trigger_delay_line[(self.trigger_write_ptr + TRIGGER_DELAY) % MAX_TRIGGER_DELAY];
        let tb = self.trigger_delay_line[(self.trigger_write_ptr + TRIGGER_DELAY + 1) % MAX_TRIGGER_DELAY];
        let trigger_value = ta + (tb - ta) * 0.0;

        let previous_trigger_state = self.trigger_state;
        if !previous_trigger_state {
            if trigger_value > 0.3 {
                self.trigger_state = true;
                if !m.level_patched {
                    self.lpg_envelope.trigger();
                }
                self.decay_envelope.trigger();
                self.engine_cv = m.engine;
            }
        } else if trigger_value < 0.1 {
            self.trigger_state = false;
        }
        if !m.trigger_patched {
            self.engine_cv = m.engine;
        }

        let n = self.engines.len() as i32;
        let engine_index = self.engine_quantizer.process(patch.engine, self.engine_cv, n, 0.25);
        if engine_index != self.previous_engine_index {
            self.engines[engine_index as usize].0.reset();
            self.out_post_processor.reset();
            self.previous_engine_index = engine_index;
        }
        let rising_edge = self.trigger_state && !previous_trigger_state;
        let note = (m.note + self.previous_note) * 0.5;
        self.previous_note = m.note;
        let pp_s = self.engines[engine_index as usize].1;

        let trigger = if m.trigger_patched {
            if rising_edge { TriggerState::RisingEdge } else { TriggerState::Low }
        } else {
            TriggerState::Unpatched
        };

        let short_decay = (200.0 * BLOCK_SIZE as f32) / SAMPLE_RATE * semitones_to_ratio(-96.0 * patch.decay);
        self.decay_envelope.process(short_decay * 2.0);

        let compressed_level = (1.3 * m.level / (0.3 + m.level.abs())).max(0.0);
        let accent = if m.level_patched { compressed_level } else { 0.8 };
        let use_internal_envelope = m.trigger_patched;

        let harmonics = constrain(patch.harmonics + m.harmonics, 0.0, 1.0);

        let mut internal_envelope_amplitude = 1.0f32;
        if engine_index == 7 {
            internal_envelope_amplitude = constrain(2.0 - harmonics * 6.0, 0.0, 1.0);
            let e = &mut self.engines[7].0;
            e.set_prosody_amount(if !m.trigger_patched || m.frequency_patched { 0.0 } else { patch.frequency_modulation_amount });
            e.set_speed(if !m.trigger_patched || m.morph_patched { 0.0 } else { patch.morph_modulation_amount });
        }

        let dv = self.decay_envelope.value();
        let p = EngineParameters {
            trigger,
            note: Self::apply_modulations(patch.note + note, patch.frequency_modulation_amount, m.frequency_patched, m.frequency, use_internal_envelope, internal_envelope_amplitude * dv * dv * 48.0, 1.0, -119.0, 120.0),
            timbre: Self::apply_modulations(patch.timbre, patch.timbre_modulation_amount, m.timbre_patched, m.timbre, use_internal_envelope, dv, 0.0, 0.0, 1.0),
            morph: Self::apply_modulations(patch.morph, patch.morph_modulation_amount, m.morph_patched, m.morph, use_internal_envelope, internal_envelope_amplitude * dv, 0.0, 0.0, 1.0),
            harmonics,
            accent,
        };

        let mut already_enveloped = pp_s.already_enveloped;
        let (ob, ab) = (&mut self.out_buffer[..size], &mut self.aux_buffer[..size]);
        self.engines[engine_index as usize].0.render(&p, ob, ab, &mut already_enveloped);

        let lpg_bypass = already_enveloped || (!m.level_patched && !m.trigger_patched);
        if !lpg_bypass {
            let hf = patch.lpg_colour;
            let decay_tail = (20.0 * BLOCK_SIZE as f32) / SAMPLE_RATE * semitones_to_ratio(-72.0 * patch.decay + 12.0 * hf) - short_decay;
            if m.level_patched {
                self.lpg_envelope.process_lp(compressed_level, short_decay, decay_tail, hf);
            } else {
                let attack = note_to_frequency(p.note) * BLOCK_SIZE as f32 * 2.0;
                self.lpg_envelope.process_ping(attack, short_decay, decay_tail, hf);
            }
        }
        let (g, f, h) = (self.lpg_envelope.gain, self.lpg_envelope.frequency, self.lpg_envelope.hf_bleed);
        self.out_post_processor.process(pp_s.out_gain, lpg_bypass, g, f, h, &mut self.out_buffer[..size], out);
        self.aux_post_processor.process(pp_s.aux_gain, lpg_bypass, g, f, h, &mut self.aux_buffer[..size], aux);
    }
}
