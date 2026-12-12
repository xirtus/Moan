// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/voice.{h,cc}` (Copyright 2016 Emilie Gillet, MIT licence), Surge's
//! variant: no trigger delay (the trigger is used as it arrives), engines registered in the
//! 16-engine order of the first bank. Main entry point: [`Voice::render`].
use super::engine::additive_engine::AdditiveEngine;
use super::engine::bass_drum_engine::BassDrumEngine;
use super::engine::chord_engine::ChordEngine;
use super::engine::fm_engine::FmEngine;
use super::engine::grain_engine::GrainEngine;
use super::engine::hi_hat_engine::HiHatEngine;
use super::engine::modal_engine::ModalEngine;
use super::engine::noise_engine::NoiseEngine;
use super::engine::particle_engine::ParticleEngine;
use super::engine::snare_drum_engine::SnareDrumEngine;
use super::engine::speech_engine::SpeechEngine;
use super::engine::string_engine::StringEngine;
use super::engine::swarm_engine::SwarmEngine;
use super::engine::virtual_analog_engine::VirtualAnalogEngine;
use super::engine::waveshaping_engine::WaveshapingEngine;
use super::engine::wavetable_engine::WavetableEngine;
use super::engine::Engine;
use super::envelope::{DecayEnvelope, LpgEnvelope};
use super::fx::low_pass_gate::LowPassGate;
use super::stmlib::*;
use super::{
    note_to_frequency, EngineParameters, PostProcessingSettings, K_BLOCK_SIZE, K_MAX_BLOCK_SIZE,
    K_SAMPLE_RATE, TRIGGER_LOW, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

pub const K_MAX_ENGINES: usize = 16;

#[derive(Clone, Copy, Default)]
pub struct ChannelPostProcessor {
    limiter: Limiter,
    lpg: LowPassGate,
}

impl ChannelPostProcessor {
    pub fn init(&mut self) {
        self.lpg.init();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.limiter.init();
    }

    pub fn process(
        &mut self,
        gain: f32,
        bypass_lpg: bool,
        low_pass_gate_gain: f32,
        low_pass_gate_frequency: f32,
        low_pass_gate_hf_bleed: f32,
        input: &mut [f32],
        out: &mut [i16],
    ) {
        if gain < 0.0 {
            self.limiter.process(-gain, input);
        }
        let post_gain = (if gain < 0.0 { 1.0 } else { gain }) * -32767.0;
        if !bypass_lpg {
            self.lpg.process(
                post_gain * low_pass_gate_gain,
                low_pass_gate_frequency,
                low_pass_gate_hf_bleed,
                input,
                out,
            );
        } else {
            for (o, &x) in out.iter_mut().zip(input.iter()) {
                *o = clip16(((x * post_gain) as i32).saturating_add(1)) as i16;
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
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

#[derive(Clone, Copy, Default, Debug, PartialEq)]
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

/// `Voice::Frame`: one sample of the main and aux outputs, as 16-bit integers.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Frame {
    pub out: i16,
    pub aux: i16,
}

/// `(already_enveloped, out_gain, aux_gain)` in registration order.
const POST_PROCESSING: [PostProcessingSettings; K_MAX_ENGINES] = {
    const fn s(already_enveloped: bool, out_gain: f32, aux_gain: f32) -> PostProcessingSettings {
        PostProcessingSettings {
            out_gain,
            aux_gain,
            already_enveloped,
        }
    }
    [
        s(false, 0.8, 0.8),   // virtual analog
        s(false, 0.7, 0.6),   // waveshaping
        s(false, 0.6, 0.6),   // FM
        s(false, 0.7, 0.6),   // grain
        s(false, 0.8, 0.8),   // additive
        s(false, 0.6, 0.6),   // wavetable
        s(false, 0.8, 0.8),   // chord
        s(false, -0.7, 0.8),  // speech
        s(false, -3.0, 1.0),  // swarm
        s(false, -1.0, -1.0), // noise
        s(false, -2.0, 1.0),  // particle
        s(true, -1.0, 0.8),   // string
        s(true, -1.0, 0.8),   // modal
        s(true, 0.8, 0.8),    // bass drum
        s(true, 0.8, 0.8),    // snare drum
        s(true, 0.8, 0.8),    // hi-hat
    ]
};

#[inline]
fn apply_modulations(
    base_value: f32,
    modulation_amount: f32,
    use_external_modulation: bool,
    external_modulation: f32,
    use_internal_envelope: bool,
    envelope: f32,
    default_internal_modulation: f32,
    minimum_value: f32,
    maximum_value: f32,
) -> f32 {
    let mut value = base_value;
    let mut modulation_amount = modulation_amount;
    modulation_amount *= (modulation_amount.abs() - 0.05).max(0.05);
    modulation_amount *= 1.05;

    let modulation = if use_external_modulation {
        external_modulation
    } else if use_internal_envelope {
        envelope
    } else {
        default_internal_modulation
    };
    value += modulation_amount * modulation;
    constrain(value, minimum_value, maximum_value)
}

/// `plaits::Voice`, owning its 16 kB of engine scratch RAM (Surge's `sharedBuffer`).
pub struct Voice {
    additive_engine: AdditiveEngine,
    bass_drum_engine: BassDrumEngine,
    chord_engine: ChordEngine,
    fm_engine: FmEngine,
    grain_engine: GrainEngine,
    hi_hat_engine: HiHatEngine,
    modal_engine: ModalEngine,
    noise_engine: NoiseEngine,
    particle_engine: ParticleEngine,
    snare_drum_engine: SnareDrumEngine,
    speech_engine: SpeechEngine,
    string_engine: StringEngine,
    swarm_engine: SwarmEngine,
    virtual_analog_engine: VirtualAnalogEngine,
    waveshaping_engine: WaveshapingEngine,
    wavetable_engine: WavetableEngine,

    engine_quantizer: HysteresisQuantizer,

    previous_engine_index: i32,
    engine_cv: f32,

    previous_note: f32,
    trigger_state: bool,

    decay_envelope: DecayEnvelope,
    lpg_envelope: LpgEnvelope,

    out_post_processor: ChannelPostProcessor,
    aux_post_processor: ChannelPostProcessor,

    out_buffer: [f32; K_MAX_BLOCK_SIZE],
    aux_buffer: [f32; K_MAX_BLOCK_SIZE],

    ram: SharedRam,
}

impl Default for Voice {
    fn default() -> Self {
        Voice {
            additive_engine: Default::default(),
            bass_drum_engine: Default::default(),
            chord_engine: Default::default(),
            fm_engine: Default::default(),
            grain_engine: Default::default(),
            hi_hat_engine: Default::default(),
            modal_engine: Default::default(),
            noise_engine: Default::default(),
            particle_engine: Default::default(),
            snare_drum_engine: Default::default(),
            speech_engine: Default::default(),
            string_engine: Default::default(),
            swarm_engine: Default::default(),
            virtual_analog_engine: Default::default(),
            waveshaping_engine: Default::default(),
            wavetable_engine: Default::default(),
            engine_quantizer: Default::default(),
            previous_engine_index: -1,
            engine_cv: 0.0,
            previous_note: 0.0,
            trigger_state: false,
            decay_envelope: Default::default(),
            lpg_envelope: Default::default(),
            out_post_processor: Default::default(),
            aux_post_processor: Default::default(),
            out_buffer: [0.0; K_MAX_BLOCK_SIZE],
            aux_buffer: [0.0; K_MAX_BLOCK_SIZE],
            ram: SharedRam::default(),
        }
    }
}

impl Voice {
    fn engine(&mut self, index: usize) -> &mut dyn Engine {
        match index {
            0 => &mut self.virtual_analog_engine,
            1 => &mut self.waveshaping_engine,
            2 => &mut self.fm_engine,
            3 => &mut self.grain_engine,
            4 => &mut self.additive_engine,
            5 => &mut self.wavetable_engine,
            6 => &mut self.chord_engine,
            7 => &mut self.speech_engine,
            8 => &mut self.swarm_engine,
            9 => &mut self.noise_engine,
            10 => &mut self.particle_engine,
            11 => &mut self.string_engine,
            12 => &mut self.modal_engine,
            13 => &mut self.bass_drum_engine,
            14 => &mut self.snare_drum_engine,
            _ => &mut self.hi_hat_engine,
        }
    }

    /// `Voice::Init(allocator)` with the allocator spanning this voice's shared RAM. As in
    /// Surge, the RAM is not cleared here (it starts zeroed in `default`); each engine
    /// re-initialises what it uses in `reset`.
    pub fn init(&mut self) {
        let ram = self.ram.ptr();
        let mut allocator = BufferAllocator::new(SHARED_RAM_BYTES);
        for i in 0..K_MAX_ENGINES {
            allocator.free();
            self.engine(i).init(&mut allocator, ram);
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
        // The C++ also writes the trigger into a 5-sample delay line whose output Surge never
        // reads; it has no effect on the output and is omitted.
    }

    #[inline]
    pub fn active_engine(&self) -> i32 {
        self.previous_engine_index
    }

    /// Render `frames.len()` (at most `kMaxBlockSize` = 24) samples.
    pub fn render(&mut self, patch: &Patch, modulations: &Modulations, frames: &mut [Frame]) {
        let size = frames.len().min(K_MAX_BLOCK_SIZE);
        let frames = &mut frames[..size];
        let ram = self.ram.ptr();

        // Trigger, LPG, internal envelope.

        // Delay trigger by 1ms to deal with sequencers or MIDI interfaces whose
        // CV out lags behind the GATE out. (Not in Surge: the trigger is used directly.)
        let trigger_value = modulations.trigger;

        let previous_trigger_state = self.trigger_state;
        if !previous_trigger_state {
            if trigger_value > 0.3 {
                self.trigger_state = true;
                if !modulations.level_patched {
                    self.lpg_envelope.trigger();
                }
                self.decay_envelope.trigger();
                self.engine_cv = modulations.engine;
            }
        } else if trigger_value < 0.1 {
            self.trigger_state = false;
        }
        if !modulations.trigger_patched {
            self.engine_cv = modulations.engine;
        }

        // Engine selection.
        let engine_index = self.engine_quantizer.process_base(
            patch.engine,
            self.engine_cv,
            K_MAX_ENGINES as i32,
            0.25,
        );

        if engine_index != self.previous_engine_index {
            self.engine(engine_index as usize).reset(ram);
            self.out_post_processor.reset();
            self.previous_engine_index = engine_index;
        }
        let mut p = EngineParameters::default();

        let rising_edge = self.trigger_state && !previous_trigger_state;
        let note = (modulations.note + self.previous_note) * 0.5;
        self.previous_note = modulations.note;
        let pp_s = POST_PROCESSING[engine_index as usize];

        if modulations.trigger_patched {
            p.trigger = if rising_edge {
                TRIGGER_RISING_EDGE
            } else {
                TRIGGER_LOW
            };
        } else {
            p.trigger = TRIGGER_UNPATCHED;
        }

        let short_decay =
            (200.0 * K_BLOCK_SIZE as f32) / K_SAMPLE_RATE * semitones_to_ratio(-96.0 * patch.decay);

        self.decay_envelope.process(short_decay * 2.0);

        let compressed_level = (1.3 * modulations.level / (0.3 + modulations.level.abs())).max(0.0);
        p.accent = if modulations.level_patched {
            compressed_level
        } else {
            0.8
        };

        let use_internal_envelope = modulations.trigger_patched;

        // Actual synthesis parameters.

        p.harmonics = constrain(patch.harmonics + modulations.harmonics, 0.0, 1.0);

        let mut internal_envelope_amplitude = 1.0f32;
        if engine_index == 7 {
            internal_envelope_amplitude = constrain(2.0 - p.harmonics * 6.0, 0.0, 1.0);
            self.speech_engine.set_prosody_amount(
                if !modulations.trigger_patched || modulations.frequency_patched {
                    0.0
                } else {
                    patch.frequency_modulation_amount
                },
            );
            self.speech_engine.set_speed(
                if !modulations.trigger_patched || modulations.morph_patched {
                    0.0
                } else {
                    patch.morph_modulation_amount
                },
            );
        }

        let dv = self.decay_envelope.value();
        p.note = apply_modulations(
            patch.note + note,
            patch.frequency_modulation_amount,
            modulations.frequency_patched,
            modulations.frequency,
            use_internal_envelope,
            internal_envelope_amplitude * dv * dv * 48.0,
            1.0,
            -119.0,
            120.0,
        );

        p.timbre = apply_modulations(
            patch.timbre,
            patch.timbre_modulation_amount,
            modulations.timbre_patched,
            modulations.timbre,
            use_internal_envelope,
            dv,
            0.0,
            0.0,
            1.0,
        );

        p.morph = apply_modulations(
            patch.morph,
            patch.morph_modulation_amount,
            modulations.morph_patched,
            modulations.morph,
            use_internal_envelope,
            internal_envelope_amplitude * dv,
            0.0,
            0.0,
            1.0,
        );

        let mut already_enveloped = pp_s.already_enveloped;
        let mut out_buffer = self.out_buffer;
        let mut aux_buffer = self.aux_buffer;
        self.engine(engine_index as usize).render(
            &p,
            &mut out_buffer[..size],
            &mut aux_buffer[..size],
            &mut already_enveloped,
            ram,
        );

        let lpg_bypass =
            already_enveloped || (!modulations.level_patched && !modulations.trigger_patched);

        // Compute LPG parameters.
        if !lpg_bypass {
            let hf = patch.lpg_colour;
            let decay_tail = (20.0 * K_BLOCK_SIZE as f32) / K_SAMPLE_RATE
                * semitones_to_ratio(-72.0 * patch.decay + 12.0 * hf)
                - short_decay;

            if modulations.level_patched {
                self.lpg_envelope
                    .process_lp(compressed_level, short_decay, decay_tail, hf);
            } else {
                let attack = note_to_frequency(p.note) * K_BLOCK_SIZE as f32 * 2.0;
                self.lpg_envelope
                    .process_ping(attack, short_decay, decay_tail, hf);
            }
        }

        let mut out_i16 = [0i16; K_MAX_BLOCK_SIZE];
        let mut aux_i16 = [0i16; K_MAX_BLOCK_SIZE];
        let (g, f, h) = (
            self.lpg_envelope.gain(),
            self.lpg_envelope.frequency(),
            self.lpg_envelope.hf_bleed(),
        );
        self.out_post_processor.process(
            pp_s.out_gain,
            lpg_bypass,
            g,
            f,
            h,
            &mut out_buffer[..size],
            &mut out_i16[..size],
        );
        self.aux_post_processor.process(
            pp_s.aux_gain,
            lpg_bypass,
            g,
            f,
            h,
            &mut aux_buffer[..size],
            &mut aux_i16[..size],
        );
        self.out_buffer = out_buffer;
        self.aux_buffer = aux_buffer;
        for (i, fr) in frames.iter_mut().enumerate() {
            fr.out = out_i16[i];
            fr.aux = aux_i16[i];
        }
    }
}
