// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Voice: port of Audible Instruments `Plaits` (VCV, GPL-3.0-or-later) around the
//! Mutable Instruments Plaits DSP (MIT). 16 synthesis models, polyphonic up to 16 voices, each
//! rendered at 48 kHz in 12-sample blocks and resampled to the engine rate like upstream.

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::origin;
use super::plaits::voice::{Modulations, Patch, Voice};
use crate::dsp::digital::BooleanTrigger;
use crate::dsp::speex::SampleRateConverter;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const MODEL1: usize = 0;
    pub const MODEL2: usize = 1;
    pub const FREQ: usize = 2;
    pub const HARMONICS: usize = 3;
    pub const TIMBRE: usize = 4;
    pub const MORPH: usize = 5;
    pub const TIMBRE_CV: usize = 6;
    pub const FREQ_CV: usize = 7;
    pub const MORPH_CV: usize = 8;
    pub const LPG_COLOR: usize = 9;
    pub const LPG_DECAY: usize = 10;

    pub const IN_ENGINE: usize = 0;
    pub const IN_TIMBRE: usize = 1;
    pub const IN_FREQ: usize = 2;
    pub const IN_MORPH: usize = 3;
    pub const IN_HARMONICS: usize = 4;
    pub const IN_TRIGGER: usize = 5;
    pub const IN_LEVEL: usize = 6;
    pub const IN_NOTE: usize = 7;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.voice",
    name: "Lumen Voice",
    family: "Lumen",
    description: "Macro oscillator with 16 models: analog, waveshaping, FM, formant, additive, wavetable, chords, speech, swarm, noise, particles, strings, modal, drums",
    tags: &["oscillator", "voice", "drum", "polyphonic"],
    hp: 12,
    params: &[
        ParamSpec::button("Pitched models"),
        ParamSpec::button("Noise/percussive models"),
        ParamSpec::knob("Frequency", -4.0, 4.0, 0.0).unit(" semitones", 0.0, 12.0, 0.0),
        ParamSpec::knob("Harmonics", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Timbre", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Morph", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Timbre CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Frequency CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Morph CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Lowpass gate response", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Lowpass gate decay", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Model", "Timbre", "FM", "Morph", "Harmonics", "Trigger", "Level", "Pitch (1V/oct)"],
    outputs: &["Main", "Auxiliary"],
    lights: 16,
    origin: origin("Plaits"),
};

pub const MODEL_LABELS: [&str; 16] = [
    "Pair of classic waveforms",
    "Waveshaping oscillator",
    "Two operator FM",
    "Granular formant oscillator",
    "Harmonic oscillator",
    "Wavetable oscillator",
    "Chords",
    "Vowel and speech synthesis",
    "Granular cloud",
    "Filtered noise",
    "Particle noise",
    "Inharmonic string modeling",
    "Modal resonator",
    "Analog bass drum",
    "Analog snare drum",
    "Analog hi-hat",
];

const BLOCK: usize = 12;
const FRAME: usize = 32;
const RING: usize = 256;

pub struct Plaits {
    voices: Vec<Box<Voice>>,
    patch: Patch,
    tri_phase: f32,
    output_src: SampleRateConverter,
    /// DoubleRingBuffer<Frame<32>, 256>, stored flat.
    ring: Vec<[f32; FRAME]>,
    ring_start: usize,
    ring_end: usize,
    low_cpu: bool,
    model1: BooleanTrigger,
    model2: BooleanTrigger,
}

impl Default for Plaits {
    fn default() -> Self {
        let voices = (0..16).map(|_| Box::new(Voice::default())).collect();
        let mut p = Plaits {
            voices,
            patch: Patch::default(),
            tri_phase: 0.0,
            output_src: SampleRateConverter::new(FRAME),
            ring: alloc::vec![[0.0; FRAME]; RING],
            ring_start: 0,
            ring_end: 0,
            low_cpu: false,
            model1: BooleanTrigger::default(),
            model2: BooleanTrigger::default(),
        };
        p.reset_patch();
        p
    }
}

impl Plaits {
    fn reset_patch(&mut self) {
        self.patch.engine = 0;
        self.patch.lpg_colour = 0.5;
        self.patch.decay = 0.5;
    }
    /// Current model (0..15).
    pub fn model(&self) -> i32 {
        self.patch.engine
    }
    pub fn set_model(&mut self, m: i32) {
        self.patch.engine = m.clamp(0, 15);
    }
}

impl RackModule for Plaits {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[IN_NOTE].channels().max(1);

        if self.ring_start == self.ring_end {
            if self.model1.process(io.params[MODEL1] != 0.0) {
                if self.patch.engine >= 8 {
                    self.patch.engine -= 8;
                } else {
                    self.patch.engine = (self.patch.engine + 1) % 8;
                }
            }
            if self.model2.process(io.params[MODEL2] != 0.0) {
                if self.patch.engine < 8 {
                    self.patch.engine += 8;
                } else {
                    self.patch.engine = (self.patch.engine + 1) % 8 + 8;
                }
            }

            self.tri_phase += 2.0 * args.sample_time * BLOCK as f32;
            if self.tri_phase >= 1.0 {
                self.tri_phase -= 1.0;
            }
            let tri = if self.tri_phase < 0.5 { self.tri_phase * 2.0 } else { (1.0 - self.tri_phase) * 2.0 };
            let mut active = [false; 16];
            let mut pulse = false;
            for c in 0..channels {
                let a = self.voices[c].active_engine();
                if a == -1 {
                    continue;
                }
                active[a as usize] = true;
                if a != self.patch.engine {
                    pulse = true;
                }
            }
            for i in 0..16 {
                let light = (i % 8) * 2 + (i / 8);
                let mut b = if active[i] { 1.0 } else { 0.0 };
                if self.patch.engine == i as i32 && pulse {
                    b = tri;
                }
                io.lights[light] = b;
            }

            let mut pitch = io.params[FREQ];
            if self.low_cpu {
                pitch += libm::log2f(48000.0 * args.sample_time);
            }
            self.patch.note = 60.0 + pitch * 12.0;
            self.patch.harmonics = io.params[HARMONICS];
            self.patch.timbre = io.params[TIMBRE];
            self.patch.morph = io.params[MORPH];
            self.patch.lpg_colour = io.params[LPG_COLOR];
            self.patch.decay = io.params[LPG_DECAY];
            self.patch.frequency_modulation_amount = io.params[FREQ_CV];
            self.patch.timbre_modulation_amount = io.params[TIMBRE_CV];
            self.patch.morph_modulation_amount = io.params[MORPH_CV];

            let mut frames = [[0.0f32; FRAME]; BLOCK];
            for c in 0..channels {
                let inp = &io.inputs;
                let m = Modulations {
                    engine: inp[IN_ENGINE].poly_voltage(c) / 5.0,
                    note: inp[IN_NOTE].voltage(c) * 12.0,
                    frequency: inp[IN_FREQ].poly_voltage(c) * 6.0,
                    harmonics: inp[IN_HARMONICS].poly_voltage(c) / 5.0,
                    timbre: inp[IN_TIMBRE].poly_voltage(c) / 8.0,
                    morph: inp[IN_MORPH].poly_voltage(c) / 8.0,
                    trigger: inp[IN_TRIGGER].poly_voltage(c) / 3.0,
                    level: inp[IN_LEVEL].poly_voltage(c) / 8.0,
                    frequency_patched: inp[IN_FREQ].is_connected(),
                    timbre_patched: inp[IN_TIMBRE].is_connected(),
                    morph_patched: inp[IN_MORPH].is_connected(),
                    trigger_patched: inp[IN_TRIGGER].is_connected(),
                    level_patched: inp[IN_LEVEL].is_connected(),
                };
                let mut out = [0i16; BLOCK];
                let mut aux = [0i16; BLOCK];
                self.voices[c].render(&self.patch, &m, &mut out, &mut aux);
                for i in 0..BLOCK {
                    frames[i][c * 2] = out[i] as f32 / 32768.0;
                    frames[i][c * 2 + 1] = aux[i] as f32 / 32768.0;
                }
            }

            // The ring is empty here, so it restarts at 0 (DoubleRingBuffer keeps a contiguous
            // write window of at least its capacity).
            self.ring_start = 0;
            self.ring_end = 0;
            let n = if self.low_cpu {
                let len = BLOCK.min(RING);
                self.ring[..len].copy_from_slice(&frames[..len]);
                len
            } else {
                self.output_src.set_rates(48000, args.sample_rate as i32);
                self.output_src.set_channels(channels * 2);
                let (_, out_len) = self.output_src.process_frames(&frames, &mut self.ring[..]);
                out_len
            };
            self.ring_end = n;
        }

        if self.ring_start != self.ring_end {
            let f = self.ring[self.ring_start];
            self.ring_start += 1;
            for c in 0..channels {
                io.outputs[0].set_voltage(-f[c * 2] * 5.0, c);
                io.outputs[1].set_voltage(-f[c * 2 + 1] * 5.0, c);
            }
        }
        io.outputs[0].set_channels(channels);
        io.outputs[1].set_channels(channels);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset_patch();
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("lowCpu").and_then(|v| v.as_bool()) {
            self.low_cpu = v;
        }
        if let Some(v) = j.get("model").and_then(|v| v.as_i64()) {
            self.patch.engine = v as i32;
        }
        // Legacy <= 1.0.2
        if let Some(v) = j.get("lpgColor").and_then(|v| v.as_f64()) {
            io.params[LPG_COLOR] = v as f32;
        }
        if let Some(v) = j.get("decay").and_then(|v| v.as_f64()) {
            io.params[LPG_DECAY] = v as f32;
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "lowCpu": self.low_cpu, "model": self.patch.engine }))
    }
}
