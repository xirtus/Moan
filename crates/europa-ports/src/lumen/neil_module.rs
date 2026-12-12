// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Parasite: port of Parable Instruments `Neil` (Cardinal's build of adbrant's
//! ArableInstruments Clouds with the "parasites" firmware, GPL-3.0-or-later) around the
//! Clouds parasites DSP (MIT). Adds Oliverb and Resonestor modes, reverse grains, tap-synced
//! delays and a larger mono buffer to the texture synthesizer.
//!
//! Faithful quirks kept from upstream: the input and output resamplers have their rates
//! swapped (the DSP effectively runs at the host rate), and the freeze/reverse buttons are
//! only polled once per 32-frame block.

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::neil::processor::{GranularProcessor, PlaybackMode};
use super::neil::ShortFrame;
use crate::dsp::digital::SchmittTrigger;
use crate::dsp::speex::SampleRateConverter;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const POSITION: usize = 0;
    pub const SIZE: usize = 1;
    pub const PITCH: usize = 2;
    pub const IN_GAIN: usize = 3;
    pub const DENSITY: usize = 4;
    pub const TEXTURE: usize = 5;
    pub const BLEND: usize = 6;
    pub const SPREAD: usize = 7;
    pub const FEEDBACK: usize = 8;
    pub const REVERB: usize = 9;
    pub const FREEZE: usize = 10;
    pub const REVERSE: usize = 11;

    pub const IN_FREEZE: usize = 0;
    pub const IN_TRIG: usize = 1;
    pub const IN_POSITION: usize = 2;
    pub const IN_SIZE: usize = 3;
    pub const IN_PITCH: usize = 4;
    pub const IN_BLEND: usize = 5;
    pub const IN_SPREAD: usize = 6;
    pub const IN_FEEDBACK: usize = 7;
    pub const IN_REVERB: usize = 8;
    pub const IN_L: usize = 9;
    pub const IN_R: usize = 10;
    pub const IN_DENSITY: usize = 11;
    pub const IN_TEXTURE: usize = 12;

    pub const L_FREEZE: usize = 0;
    pub const L_REVERSE: usize = 1;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.parasite",
    name: "Lumen Parasite",
    family: "Lumen",
    description: "Texture synthesizer with alternate firmware: granular, stretch, tap-synced looping delay, spectral, shimmer reverb and comb resonator modes, reverse grains",
    tags: &["granular", "effect", "reverb", "delay", "resonator", "stereo"],
    hp: 18,
    params: &[
        ParamSpec::knob("Position", 0.0, 1.0, 0.5),
        ParamSpec::knob("Size", 0.0, 1.0, 0.5),
        ParamSpec::knob("Pitch", -2.0, 2.0, 0.0),
        ParamSpec::knob("Input gain", 0.0, 1.0, 0.5),
        ParamSpec::knob("Density", 0.0, 1.0, 0.5),
        ParamSpec::knob("Texture", 0.0, 1.0, 0.5),
        ParamSpec::knob("Blend", 0.0, 1.0, 0.5),
        ParamSpec::knob("Spread", 0.0, 1.0, 0.5),
        ParamSpec::knob("Feedback", 0.0, 1.0, 0.5),
        ParamSpec::knob("Reverb", 0.0, 1.0, 0.5),
        ParamSpec::button("Freeze"),
        ParamSpec::button("Reverse"),
    ],
    inputs: &[
        "Freeze", "Trigger", "Position", "Size", "Pitch (1V/oct)", "Blend", "Spread", "Feedback", "Reverb", "Left",
        "Right", "Density", "Texture",
    ],
    outputs: &["Left", "Right"],
    lights: 2,
    origin: Origin {
        plugin: "ParableInstruments",
        model: "Neil",
        license: "GPL-3.0-or-later (module), MIT (Mutable Instruments Clouds + parasites DSP)",
        copyright: "Copyright (C) adbrant / Cardinal; DSP Copyright (C) 2014 Emilie Gillet, parasites (C) Matthias Puech",
    },
};

pub const MODES: [&str; 6] = ["Granular", "Pitch shifter/time stretcher", "Looping delay", "Spectral madness", "Oliverb", "Resonestor"];

const MEM_LEN: usize = 118784;
const CCM_LEN: usize = 65536 - 128;
const RING: usize = 256;

pub struct Neil {
    input_src: SampleRateConverter,
    output_src: SampleRateConverter,
    input_buffer: Vec<[f32; 2]>,
    output_ring: Vec<[f32; 2]>,
    out_start: usize,
    out_end: usize,
    processor: Box<GranularProcessor>,
    pub playback_mode: PlaybackMode,
    pub buffer_size: i32,
    current_buffer_size: i32,
    pub lofi: bool,
    pub mono: bool,
    triggered: bool,
    pub freeze: bool,
    pub reverse: bool,
    reverse_trigger: SchmittTrigger,
    freeze_trigger: SchmittTrigger,
}

impl Default for Neil {
    fn default() -> Self {
        Neil {
            input_src: SampleRateConverter::new(2),
            output_src: SampleRateConverter::new(2),
            input_buffer: Vec::with_capacity(RING),
            output_ring: alloc::vec![[0.0; 2]; RING],
            out_start: 0,
            out_end: 0,
            processor: Box::new(GranularProcessor::new(MEM_LEN, CCM_LEN)),
            playback_mode: PlaybackMode::Granular,
            buffer_size: 1,
            current_buffer_size: 1,
            lofi: false,
            mono: false,
            triggered: false,
            freeze: false,
            reverse: false,
            reverse_trigger: SchmittTrigger::default(),
            freeze_trigger: SchmittTrigger::default(),
        }
    }
}

impl RackModule for Neil {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.input_buffer.len() < RING {
            let gain = io.params[IN_GAIN];
            let l = ((io.inputs[IN_L].voltage(0) * gain) as f64 / 5.0) as f32;
            let r = if io.inputs[IN_R].is_connected() {
                ((io.inputs[IN_R].voltage(0) * gain) as f64 / 5.0) as f32
            } else {
                l
            };
            self.input_buffer.push([l, r]);
        }
        if io.inputs[IN_TRIG].voltage(0) >= 1.0 {
            self.triggered = true;
        }

        if self.out_start >= self.out_end {
            let mut input = [ShortFrame::default(); 32];
            {
                // Upstream passes (32000, sampleRate): the rates are swapped.
                self.input_src.set_rates(32000, args.sample_rate as i32);
                let mut frames = [[0.0f32; 2]; 32];
                let (in_len, out_len) = self.input_src.process_frames(&self.input_buffer, &mut frames);
                self.input_buffer.drain(..in_len);
                for i in 0..out_len {
                    input[i].l = (frames[i][0] * 32767.0).clamp(-32768.0, 32767.0) as i16;
                    input[i].r = (frames[i][1] * 32767.0).clamp(-32768.0, 32767.0) as i16;
                }
            }
            if self.current_buffer_size != self.buffer_size {
                let mem_len = (MEM_LEN as i64 * self.buffer_size as i64).max(0) as usize;
                self.processor = Box::new(GranularProcessor::new(mem_len, CCM_LEN));
                self.current_buffer_size = self.buffer_size;
            }
            let pr = &mut self.processor;
            pr.set_num_channels(if self.mono { 1 } else { 2 });
            pr.set_low_fidelity(self.lofi);
            pr.set_playback_mode(self.playback_mode);
            pr.prepare();

            if self.freeze_trigger.process(io.params[FREEZE]) {
                self.freeze = !self.freeze;
            }
            let v = |i: usize| io.inputs[i].voltage(0);
            let unit = |p: usize, i: usize| (io.params[p] + v(i) / 5.0).clamp(0.0, 1.0);
            let p = pr.mutable_parameters();
            p.trigger = self.triggered;
            p.gate = self.triggered;
            p.freeze = v(IN_FREEZE) >= 1.0 || self.freeze;
            p.position = unit(POSITION, IN_POSITION);
            p.size = unit(SIZE, IN_SIZE);
            p.pitch = ((io.params[PITCH] + v(IN_PITCH)) * 12.0).clamp(-48.0, 48.0);
            p.density = unit(DENSITY, IN_DENSITY);
            p.texture = unit(TEXTURE, IN_TEXTURE);
            p.dry_wet = unit(BLEND, IN_BLEND);
            p.stereo_spread = unit(SPREAD, IN_SPREAD);
            p.feedback = unit(FEEDBACK, IN_FEEDBACK);
            p.reverb = unit(REVERB, IN_REVERB);
            if self.reverse_trigger.process(io.params[REVERSE]) {
                self.reverse = !self.reverse;
            }
            p.granular.reverse = self.reverse;
            io.lights[L_REVERSE] = if self.reverse { 1.0 } else { 0.0 };

            let mut output = [ShortFrame::default(); 32];
            pr.process(&input, &mut output);
            io.lights[L_FREEZE] = if pr.parameters().freeze { 1.0 } else { 0.0 };

            let mut frames = [[0.0f32; 2]; 32];
            for i in 0..32 {
                frames[i][0] = output[i].l as f32 / 32768.0;
                frames[i][1] = output[i].r as f32 / 32768.0;
            }
            // Upstream passes (sampleRate, 32000): swapped as well.
            self.output_src.set_rates(args.sample_rate as i32, 32000);
            self.out_start = 0;
            let (_, out_len) = self.output_src.process_frames(&frames, &mut self.output_ring[..]);
            self.out_end = out_len;
            self.triggered = false;
        }

        if self.out_start < self.out_end {
            let f = self.output_ring[self.out_start];
            self.out_start += 1;
            io.outputs[0].set_voltage(5.0 * f[0], 0);
            io.outputs[1].set_voltage(5.0 * f[1], 0);
        }
        io.outputs[0].set_channels(1);
        io.outputs[1].set_channels(1);
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("playbackmode").and_then(|v| v.as_i64()) {
            self.playback_mode = PlaybackMode::from_i64(v);
        }
        if let Some(v) = j.get("lofi").and_then(|v| v.as_bool()) {
            self.lofi = v;
        }
        if let Some(v) = j.get("mono").and_then(|v| v.as_bool()) {
            self.mono = v;
        }
        if let Some(v) = j.get("freeze").and_then(|v| v.as_bool()) {
            self.freeze = v;
        }
        if let Some(v) = j.get("buffersize").and_then(|v| v.as_i64()) {
            self.buffer_size = v as i32;
        }
        if let Some(v) = j.get("reverse").and_then(|v| v.as_i64()) {
            self.reverse = v != 0;
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "playbackmode": self.playback_mode as i32,
            "lofi": self.lofi,
            "mono": self.mono,
            "freeze": self.freeze,
            "buffersize": self.buffer_size,
            "reverse": self.reverse as i32,
        }))
    }
}
