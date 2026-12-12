// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Resonator: port of Audible Instruments `Rings` (VCV, GPL-3.0-or-later) around the
//! Mutable Instruments Rings DSP (MIT). Modal / sympathetic-string / Karplus-string /
//! FM / chord / string-reverb resonator at 48 kHz in 24-sample blocks, plus the hidden
//! "Disastrous Peace" string synth, resampled like upstream.

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::origin;
use super::rings::part::Part;
use super::rings::string_synth::StringSynthPart;
use super::rings::{new_reverb_buffer, Patch, PerformanceState, Strummer, NUM_CHORDS};
use crate::dsp::digital::SchmittTrigger;
use crate::dsp::speex::SampleRateConverter;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const POLYPHONY: usize = 0;
    pub const RESONATOR: usize = 1;
    pub const FREQUENCY: usize = 2;
    pub const STRUCTURE: usize = 3;
    pub const BRIGHTNESS: usize = 4;
    pub const DAMPING: usize = 5;
    pub const POSITION: usize = 6;
    pub const BRIGHTNESS_MOD: usize = 7;
    pub const FREQUENCY_MOD: usize = 8;
    pub const DAMPING_MOD: usize = 9;
    pub const STRUCTURE_MOD: usize = 10;
    pub const POSITION_MOD: usize = 11;

    pub const IN_BRIGHTNESS: usize = 0;
    pub const IN_FREQUENCY: usize = 1;
    pub const IN_DAMPING: usize = 2;
    pub const IN_STRUCTURE: usize = 3;
    pub const IN_POSITION: usize = 4;
    pub const IN_STRUM: usize = 5;
    pub const IN_PITCH: usize = 6;
    pub const IN_IN: usize = 7;

    pub const OUT_ODD: usize = 0;
    pub const OUT_EVEN: usize = 1;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.resonator",
    name: "Lumen Resonator",
    family: "Lumen",
    description: "Resonator: modal bodies, sympathetic and plucked strings, FM voice, chords and string reverb",
    tags: &["physical modeling", "resonator", "oscillator", "polyphonic", "stereo"],
    hp: 14,
    params: &[
        ParamSpec::button("Polyphony"),
        ParamSpec::button("Resonator type"),
        ParamSpec::knob("Frequency", 0.0, 60.0, 30.0),
        ParamSpec::knob("Structure", 0.0, 1.0, 0.5),
        ParamSpec::knob("Brightness", 0.0, 1.0, 0.5),
        ParamSpec::knob("Damping", 0.0, 1.0, 0.5),
        ParamSpec::knob("Position", 0.0, 1.0, 0.5),
        ParamSpec::knob("Brightness CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Frequency CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Damping CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Structure CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Position CV", -1.0, 1.0, 0.0),
    ],
    inputs: &["Brightness", "Frequency", "Damping", "Structure", "Position", "Strum", "Pitch (1V/oct)", "Audio"],
    outputs: &["Odd", "Even"],
    lights: 4,
    origin: origin("Rings"),
};

pub const MODELS: [&str; 6] =
    ["Modal resonator", "Sympathetic strings", "Modulated/inharmonic string", "FM voice", "Quantized sympathetic strings", "String and reverb"];
pub const FX: [&str; 6] = ["Formant filter", "Chorus", "Reverb", "Formant filter (less)", "Ensemble", "Reverb (short)"];

const RING: usize = 256;

#[inline]
fn quadratic_bipolar(x: f32) -> f32 {
    let x2 = x * x;
    if x >= 0.0 { x2 } else { -x2 }
}
#[inline]
fn quartic_bipolar(x: f32) -> f32 {
    let y = x * x * x * x;
    if x >= 0.0 { y } else { -y }
}

pub struct Rings {
    input_src: SampleRateConverter,
    output_src: SampleRateConverter,
    input_buffer: Vec<[f32; 1]>,
    output_ring: Vec<[f32; 2]>,
    out_start: usize,
    out_end: usize,
    reverb_buffer: Vec<u16>,
    part: Box<Part>,
    string_synth: Box<StringSynthPart>,
    strummer: Strummer,
    strum: bool,
    last_strum: bool,
    polyphony_trigger: SchmittTrigger,
    model_trigger: SchmittTrigger,
    pub polyphony_mode: i32,
    pub resonator_model: i32,
    pub easter_egg: bool,
}

impl Default for Rings {
    fn default() -> Self {
        let mut r = Rings {
            input_src: SampleRateConverter::new(1),
            output_src: SampleRateConverter::new(2),
            input_buffer: Vec::with_capacity(RING),
            output_ring: alloc::vec![[0.0; 2]; RING],
            out_start: 0,
            out_end: 0,
            reverb_buffer: new_reverb_buffer(),
            part: Box::default(),
            string_synth: Box::default(),
            strummer: Strummer::default(),
            strum: false,
            last_strum: false,
            polyphony_trigger: SchmittTrigger::default(),
            model_trigger: SchmittTrigger::default(),
            polyphony_mode: 0,
            resonator_model: 0,
            easter_egg: false,
        };
        r.strummer.init(0.01, (44100.0f64 / 24.0) as f32);
        r.part.init(&mut r.reverb_buffer);
        r.string_synth.init(&mut r.reverb_buffer);
        r
    }
}

impl RackModule for Rings {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.input_buffer.len() < RING {
            self.input_buffer.push([(io.inputs[IN_IN].voltage(0) as f64 / 5.0) as f32]);
        }
        if !self.strum {
            self.strum = io.inputs[IN_STRUM].voltage(0) >= 1.0;
        }
        if self.polyphony_trigger.process(io.params[POLYPHONY]) {
            self.polyphony_mode = (self.polyphony_mode + 1) % 3;
        }
        let pm = self.polyphony_mode;
        io.lights[0] = if pm == 0 || pm == 1 { 1.0 } else { 0.0 };
        io.lights[1] = if pm == 1 || pm == 2 { 1.0 } else { 0.0 };
        if self.model_trigger.process(io.params[RESONATOR]) {
            self.resonator_model = (self.resonator_model + 1) % 3;
        }
        let mc = self.resonator_model % 3;
        io.lights[2] = if mc == 0 || mc == 1 { 1.0 } else { 0.0 };
        io.lights[3] = if mc == 1 || mc == 2 { 1.0 } else { 0.0 };

        if self.out_start >= self.out_end {
            let mut input = [0.0f32; 24];
            {
                self.input_src.set_rates(args.sample_rate as i32, 48000);
                let mut frames = [[0.0f32; 1]; 24];
                let (in_len, out_len) = self.input_src.process_frames(&self.input_buffer, &mut frames);
                self.input_buffer.drain(..in_len);
                for i in 0..out_len {
                    input[i] = frames[i][0];
                }
            }
            let polyphony = 1 << self.polyphony_mode;
            if self.part.polyphony() != polyphony {
                self.part.set_polyphony(polyphony);
            }
            if self.easter_egg {
                self.string_synth.set_fx(self.resonator_model);
            } else {
                self.part.set_model(self.resonator_model);
            }

            // Upstream mixes in double precision (3.3 and 5.0 are double literals).
            let mix = |p: usize, m: usize, i: usize| -> f32 {
                (io.params[p] as f64 + 3.3 * quadratic_bipolar(io.params[m]) as f64 * io.inputs[i].voltage(0) as f64 / 5.0)
                    as f32
            };
            let structure = mix(STRUCTURE, STRUCTURE_MOD, IN_STRUCTURE);
            let patch = Patch {
                structure: structure.clamp(0.0, 0.9995),
                brightness: mix(BRIGHTNESS, BRIGHTNESS_MOD, IN_BRIGHTNESS).clamp(0.0, 1.0),
                damping: mix(DAMPING, DAMPING_MOD, IN_DAMPING).clamp(0.0, 0.9995),
                position: mix(POSITION, POSITION_MOD, IN_POSITION).clamp(0.0, 0.9995),
            };
            let mut ps = PerformanceState::default();
            ps.note = (12.0 * io.inputs[IN_PITCH].normal_voltage((1.0f64 / 12.0) as f32, 0) as f64) as f32;
            let mut transpose = io.params[FREQUENCY];
            if io.inputs[IN_PITCH].is_connected() {
                transpose = libm::roundf(transpose);
            }
            ps.tonic = 12.0 + transpose.clamp(0.0, 60.0);
            ps.fm = ((48.0 * 3.3 * quartic_bipolar(io.params[FREQUENCY_MOD]) as f64
                * io.inputs[IN_FREQUENCY].normal_voltage(1.0, 0) as f64
                / 5.0) as f32)
                .clamp(-48.0, 48.0);
            ps.internal_exciter = !io.inputs[IN_IN].is_connected();
            ps.internal_strum = !io.inputs[IN_STRUM].is_connected();
            ps.internal_note = !io.inputs[IN_PITCH].is_connected();
            ps.strum = self.strum && !self.last_strum;
            self.last_strum = self.strum;
            self.strum = false;
            ps.chord = (libm::roundf(structure * (NUM_CHORDS - 1) as f32) as i32).clamp(0, NUM_CHORDS - 1);

            let mut out = [0.0f32; 24];
            let mut aux = [0.0f32; 24];
            if self.easter_egg {
                self.strummer.process(None, &mut ps);
                self.string_synth.process(&ps, &patch, &mut self.reverb_buffer, &input, &mut out, &mut aux);
            } else {
                self.strummer.process(Some(&input), &mut ps);
                self.part.process(&ps, &patch, &mut self.reverb_buffer, &input, &mut out, &mut aux);
            }

            let mut frames = [[0.0f32; 2]; 24];
            for i in 0..24 {
                frames[i] = [out[i], aux[i]];
            }
            self.output_src.set_rates(48000, args.sample_rate as i32);
            self.out_start = 0;
            let (_, out_len) = self.output_src.process_frames(&frames, &mut self.output_ring[..]);
            self.out_end = out_len;
        }

        if self.out_start < self.out_end {
            let f = self.output_ring[self.out_start];
            self.out_start += 1;
            if io.outputs[OUT_ODD].is_connected() && io.outputs[OUT_EVEN].is_connected() {
                io.outputs[OUT_ODD].set_voltage(f[0].clamp(-1.0, 1.0) * 5.0, 0);
                io.outputs[OUT_EVEN].set_voltage(f[1].clamp(-1.0, 1.0) * 5.0, 0);
            } else {
                let v = (f[0] + f[1]).clamp(-1.0, 1.0) * 5.0;
                io.outputs[OUT_ODD].set_voltage(v, 0);
                io.outputs[OUT_EVEN].set_voltage(v, 0);
            }
        }
        io.outputs[OUT_ODD].set_channels(1);
        io.outputs[OUT_EVEN].set_channels(1);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.polyphony_mode = 0;
        self.resonator_model = 0;
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("polyphony").and_then(|v| v.as_i64()) {
            self.polyphony_mode = v as i32;
        }
        if let Some(v) = j.get("model").and_then(|v| v.as_i64()) {
            self.resonator_model = v as i32;
        }
        if let Some(v) = j.get("easterEgg").and_then(|v| v.as_bool()) {
            self.easter_egg = v;
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "polyphony": self.polyphony_mode,
            "model": self.resonator_model,
            "easterEgg": self.easter_egg
        }))
    }
}
