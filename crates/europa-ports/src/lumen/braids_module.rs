// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Weave: port of Audible Instruments `Braids` (VCV, GPL-3.0-or-later) around the
//! Mutable Instruments Braids macro oscillator (MIT). 47 models, rendered at 96 kHz in
//! 24-sample blocks and resampled to the engine rate like upstream.

use alloc::vec::Vec;

use super::braids::macro_osc::{MacroOscillator, MACRO_OSC_SHAPE_LAST_ACCESSIBLE_FROM_META as LAST};
use super::braids::{mix, SignatureWaveshaper, VcoJitterSource};
use super::origin;
use crate::dsp::speex::SampleRateConverter;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const FINE: usize = 0;
    pub const COARSE: usize = 1;
    pub const FM: usize = 2;
    pub const TIMBRE: usize = 3;
    pub const MODULATION: usize = 4;
    pub const COLOR: usize = 5;
    pub const SHAPE: usize = 6;

    pub const IN_TRIG: usize = 0;
    pub const IN_PITCH: usize = 1;
    pub const IN_FM: usize = 2;
    pub const IN_TIMBRE: usize = 3;
    pub const IN_COLOR: usize = 4;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.weave",
    name: "Lumen Weave",
    family: "Lumen",
    description: "Macro oscillator with 47 models: classic and sync waveforms, swarms, formants, FM, physical models, drums, wavetables, noise",
    tags: &["oscillator", "voice", "drum"],
    hp: 16,
    params: &[
        ParamSpec::knob("Fine frequency", -1.0, 1.0, 0.0).unit(" semitones", 0.0, 1.0, 0.0),
        ParamSpec::knob("Coarse frequency", -5.0, 3.0, -1.0).unit(" semitones", 0.0, 12.0, 12.0),
        ParamSpec::knob("FM", -1.0, 1.0, 0.0),
        ParamSpec::knob("Timbre", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Modulation", -1.0, 1.0, 0.0),
        ParamSpec::knob("Color", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Model", 0.0, 1.0, 0.0).unit("", 0.0, 46.0, 0.0),
    ],
    inputs: &["Trigger", "Pitch (1V/oct)", "FM", "Timbre", "Color"],
    outputs: &["Audio"],
    lights: 0,
    origin: origin("Braids"),
};

/// Four-letter display codes and descriptions of the 47 models (MI's own labels).
pub const MODELS: [(&str, &str); 47] = [
    ("CSAW", "Quirky sawtooth"),
    ("/\\-_", "Triangle to saw"),
    ("//-_", "Sawtooth wave with dephasing"),
    ("FOLD", "Wavefolded sine/triangle"),
    ("uuuu", "Buzz"),
    ("SUB-", "Square sub"),
    ("SUB/", "Saw sub"),
    ("SYN-", "Square sync"),
    ("SYN/", "Saw sync"),
    ("//x3", "Triple saw"),
    ("-_x3", "Triple square"),
    ("/\\x3", "Triple triangle"),
    ("SIx3", "Triple sine"),
    ("RING", "Triple ring mod"),
    ("////", "Saw swarm"),
    ("//uu", "Saw comb"),
    ("TOY*", "Circuit-bent toy"),
    ("ZLPF", "Low-pass filtered waveform"),
    ("ZPKF", "Peak filtered waveform"),
    ("ZBPF", "Band-pass filtered waveform"),
    ("ZHPF", "High-pass filtered waveform"),
    ("VOSM", "VOSIM formant"),
    ("VOWL", "Speech synthesis"),
    ("VFOF", "FOF speech synthesis"),
    ("HARM", "12 sine harmonics"),
    ("FM  ", "2-operator phase-modulation"),
    ("FBFM", "2-operator phase-modulation with feedback"),
    ("WTFM", "2-operator phase-modulation with chaotic feedback"),
    ("PLUK", "Plucked string"),
    ("BOWD", "Bowed string"),
    ("BLOW", "Blown reed"),
    ("FLUT", "Flute"),
    ("BELL", "Bell"),
    ("DRUM", "Drum"),
    ("KICK", "Kick drum circuit simulation"),
    ("CYMB", "Cymbal"),
    ("SNAR", "Snare"),
    ("WTBL", "Wavetable"),
    ("WMAP", "2D wavetable"),
    ("WLIN", "1D wavetable"),
    ("WTx4", "4-voice paraphonic 1D wavetable"),
    ("NOIS", "Filtered noise"),
    ("TWNQ", "Twin peaks noise"),
    ("CLKN", "Clocked noise"),
    ("CLOU", "Granular cloud"),
    ("PRTC", "Particle noise"),
    ("QPSK", "Digital modulation"),
];

const BLOCK: usize = 24;
const RING: usize = 256;

// SettingsData byte offsets used by the module.
const S_SHAPE: usize = 0;
const S_META_MODULATION: usize = 6;
const S_VCO_DRIFT: usize = 11;
const S_SIGNATURE: usize = 12;

pub struct Braids {
    osc: MacroOscillator,
    settings: [u8; 20],
    jitter_source: VcoJitterSource,
    ws: SignatureWaveshaper,
    src: SampleRateConverter,
    ring: Vec<[f32; 1]>,
    ring_start: usize,
    ring_end: usize,
    last_trig: bool,
    low_cpu: bool,
}

impl Default for Braids {
    fn default() -> Self {
        let mut b = Braids {
            osc: MacroOscillator::default(),
            settings: [0; 20],
            jitter_source: VcoJitterSource::default(),
            ws: SignatureWaveshaper::default(),
            src: SampleRateConverter::new(1),
            ring: alloc::vec![[0.0]; RING],
            ring_start: 0,
            ring_end: 0,
            last_trig: false,
            low_cpu: false,
        };
        b.osc.init();
        b.jitter_source.init();
        b.ws.init(0x0000);
        b
    }
}

impl Braids {
    pub fn model(&self) -> u8 {
        self.settings[S_SHAPE]
    }
}

impl RackModule for Braids {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let trig = io.inputs[IN_TRIG].voltage(0) >= 1.0;
        if !self.last_trig && trig {
            self.osc.strike();
        }
        self.last_trig = trig;

        if self.ring_start == self.ring_end {
            let fm = io.params[FM] * io.inputs[IN_FM].voltage(0);
            let mut shape = libm::roundf(io.params[SHAPE] * LAST as f32) as i32;
            if self.settings[S_META_MODULATION] != 0 {
                shape += libm::round(fm as f64 / 10.0 * LAST as f64) as i32;
            }
            self.settings[S_SHAPE] = shape.clamp(0, LAST as i32) as u8;
            self.osc.set_shape(self.settings[S_SHAPE]);

            let timbre = (io.params[TIMBRE] as f64 + io.params[MODULATION] as f64 * io.inputs[IN_TIMBRE].voltage(0) as f64 / 5.0) as f32;
            let modulation = (io.params[COLOR] as f64 + io.inputs[IN_COLOR].voltage(0) as f64 / 5.0) as f32;
            let param1 = (timbre.clamp(0.0, 1.0) / 1.0 * 32767.0) as i32 as i16;
            let param2 = (modulation.clamp(0.0, 1.0) / 1.0 * 32767.0) as i32 as i16;
            self.osc.set_parameters(param1, param2);

            let mut pitch_v =
                ((io.inputs[IN_PITCH].voltage(0) + io.params[COARSE]) as f64 + io.params[FINE] as f64 / 12.0) as f32;
            if self.settings[S_META_MODULATION] == 0 {
                pitch_v += fm;
            }
            if self.low_cpu {
                pitch_v += libm::log2f(96000.0 * args.sample_time);
            }
            let mut pitch = ((pitch_v as f64 * 12.0 + 60.0) * 128.0) as i32;
            pitch += self.jitter_source.render(self.settings[S_VCO_DRIFT] as i32) as i32;
            pitch = pitch.clamp(0, 16383);
            self.osc.set_pitch(pitch as i16);

            let sync_buffer = [0u8; BLOCK];
            let mut render_buffer = [0i16; BLOCK];
            self.osc.render(&sync_buffer, &mut render_buffer);

            let sig = self.settings[S_SIGNATURE] as u32;
            let signature = (sig * sig * 4095) as u16;
            for s in render_buffer.iter_mut() {
                let sample = *s;
                let warped = self.ws.transform(sample) as i16;
                *s = mix(sample, warped, signature);
            }

            self.ring_start = 0;
            let n = if self.low_cpu {
                for i in 0..BLOCK {
                    self.ring[i] = [render_buffer[i] as f32 / 32768.0];
                }
                BLOCK
            } else {
                let mut frames = [[0.0f32; 1]; BLOCK];
                for i in 0..BLOCK {
                    frames[i] = [render_buffer[i] as f32 / 32768.0];
                }
                self.src.set_rates(96000, args.sample_rate as i32);
                let (_, out_len) = self.src.process_frames(&frames, &mut self.ring[..]);
                out_len
            };
            self.ring_end = n;
        }

        if self.ring_start != self.ring_end {
            let f = self.ring[self.ring_start];
            self.ring_start += 1;
            io.outputs[0].set_voltage(5.0 * f[0], 0);
        }
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(arr) = j.get("settings").and_then(|v| v.as_array()) {
            for i in 0..20 {
                if let Some(v) = arr.get(i).and_then(|v| v.as_i64()) {
                    self.settings[i] = v as u8;
                }
            }
        }
        if let Some(v) = j.get("lowCpu").and_then(|v| v.as_bool()) {
            self.low_cpu = v;
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "settings": self.settings.to_vec(), "lowCpu": self.low_cpu }))
    }
}
