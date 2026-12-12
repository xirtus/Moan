// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Texture: port of Audible Instruments `Clouds` (VCV, GPL-3.0-or-later) around the
//! Mutable Instruments Clouds DSP (MIT). Granular / stretch / looping delay / spectral
//! texture synthesizer running at 32 kHz in 32-sample blocks, resampled like upstream.

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::clouds::processor::{GranularProcessor, PlaybackMode};
use super::clouds::ShortFrame;
use super::origin;
use crate::dsp::digital::SchmittTrigger;
use crate::dsp::speex::SampleRateConverter;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const FREEZE: usize = 0;
    pub const MODE: usize = 1;
    #[allow(dead_code)]
    pub const LOAD: usize = 2;
    pub const POSITION: usize = 3;
    pub const SIZE: usize = 4;
    pub const PITCH: usize = 5;
    pub const IN_GAIN: usize = 6;
    pub const DENSITY: usize = 7;
    pub const TEXTURE: usize = 8;
    pub const BLEND: usize = 9;
    pub const SPREAD: usize = 10;
    pub const FEEDBACK: usize = 11;
    pub const REVERB: usize = 12;

    pub const IN_FREEZE: usize = 0;
    pub const IN_TRIG: usize = 1;
    pub const IN_POSITION: usize = 2;
    pub const IN_SIZE: usize = 3;
    pub const IN_PITCH: usize = 4;
    pub const IN_BLEND: usize = 5;
    pub const IN_L: usize = 6;
    pub const IN_R: usize = 7;
    pub const IN_DENSITY: usize = 8;
    pub const IN_TEXTURE: usize = 9;

    pub const L_FREEZE: usize = 0;
    pub const L_MIX_G: usize = 1;
    pub const L_MIX_R: usize = 2;
    pub const L_PAN_G: usize = 3;
    pub const L_PAN_R: usize = 4;
    pub const L_FB_G: usize = 5;
    pub const L_FB_R: usize = 6;
    pub const L_REV_G: usize = 7;
    pub const L_REV_R: usize = 8;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.texture",
    name: "Lumen Texture",
    family: "Lumen",
    description: "Texture synthesizer: granular cloud, time stretch, looping delay and spectral freeze with reverb",
    tags: &["granular", "effect", "reverb", "delay", "stereo"],
    hp: 18,
    params: &[
        ParamSpec::button("Freeze"),
        ParamSpec::button("Mode"),
        ParamSpec::button("Load/save"),
        ParamSpec::knob("Grain position", 0.0, 1.0, 0.5),
        ParamSpec::knob("Grain size", 0.0, 1.0, 0.5),
        ParamSpec::knob("Grain pitch", -2.0, 2.0, 0.0),
        ParamSpec::knob("Audio input gain", 0.0, 1.0, 0.5),
        ParamSpec::knob("Grain density", 0.0, 1.0, 0.5),
        ParamSpec::knob("Grain texture", 0.0, 1.0, 0.5),
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 0.5),
        ParamSpec::knob("Stereo spread", 0.0, 1.0, 0.0),
        ParamSpec::knob("Feedback amount", 0.0, 1.0, 0.0),
        ParamSpec::knob("Reverb amount", 0.0, 1.0, 0.0),
    ],
    inputs: &["Freeze", "Trigger", "Position", "Size", "Pitch (1V/oct)", "Blend", "Left", "Right", "Density", "Texture"],
    outputs: &["Left", "Right"],
    lights: 9,
    origin: origin("Clouds"),
};

const MEM_LEN: usize = 118784;
const CCM_LEN: usize = 65536 - 128;
const RING: usize = 256;

/// Rack v1 `dsp::VuMeter` (deprecated API used by upstream).
fn vu_brightness(db_scaled: f32, i: i32) -> f32 {
    if i == 0 {
        if db_scaled >= 0.0 { 1.0 } else { 0.0 }
    } else {
        (db_scaled + i as f32).clamp(0.0, 1.0)
    }
}

pub struct Clouds {
    input_src: SampleRateConverter,
    output_src: SampleRateConverter,
    input_buffer: Vec<[f32; 2]>,
    output_ring: Vec<[f32; 2]>,
    out_start: usize,
    out_end: usize,
    processor: Box<GranularProcessor>,
    triggered: bool,
    freeze_trigger: SchmittTrigger,
    freeze: bool,
    blend_trigger: SchmittTrigger,
    blend_mode: i32,
    playback: PlaybackMode,
    quality: i32,
}

impl Default for Clouds {
    fn default() -> Self {
        let mut c = Clouds {
            input_src: SampleRateConverter::new(2),
            output_src: SampleRateConverter::new(2),
            input_buffer: Vec::with_capacity(RING),
            output_ring: alloc::vec![[0.0; 2]; RING],
            out_start: 0,
            out_end: 0,
            processor: Box::new(GranularProcessor::new(MEM_LEN, CCM_LEN)),
            triggered: false,
            freeze_trigger: SchmittTrigger::default(),
            freeze: false,
            blend_trigger: SchmittTrigger::default(),
            blend_mode: 0,
            playback: PlaybackMode::Granular,
            quality: 0,
        };
        c.reset_state();
        c
    }
}

impl Clouds {
    fn reset_state(&mut self) {
        self.freeze = false;
        self.blend_mode = 0;
        self.playback = PlaybackMode::Granular;
        self.quality = 0;
    }
}

impl RackModule for Clouds {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let mut input_frame = [0.0f32; 2];
        if self.input_buffer.len() < RING {
            let gain = io.params[IN_GAIN];
            input_frame[0] = ((io.inputs[IN_L].voltage(0) * gain) as f64 / 5.0) as f32;
            input_frame[1] = if io.inputs[IN_R].is_connected() {
                ((io.inputs[IN_R].voltage(0) * gain) as f64 / 5.0) as f32
            } else {
                input_frame[0]
            };
            self.input_buffer.push(input_frame);
        }
        if self.freeze_trigger.process(io.params[FREEZE]) {
            self.freeze ^= true;
        }
        if self.blend_trigger.process(io.params[MODE]) {
            self.blend_mode = (self.blend_mode + 1) % 4;
        }
        if io.inputs[IN_TRIG].voltage(0) >= 1.0 {
            self.triggered = true;
        }

        if self.out_start >= self.out_end {
            let mut input = [ShortFrame::default(); 32];
            {
                self.input_src.set_rates(args.sample_rate as i32, 32000);
                let mut input_frames = [[0.0f32; 2]; 32];
                let (in_len, out_len) = self.input_src.process_frames(&self.input_buffer, &mut input_frames);
                self.input_buffer.drain(..in_len);
                for i in 0..out_len {
                    input[i].l = (input_frames[i][0] * 32767.0).clamp(-32768.0, 32767.0) as i16;
                    input[i].r = (input_frames[i][1] * 32767.0).clamp(-32768.0, 32767.0) as i16;
                }
            }
            let pr = &mut self.processor;
            pr.set_playback_mode(self.playback);
            pr.set_quality(self.quality);
            pr.prepare();
            let freeze_in = io.inputs[IN_FREEZE].voltage(0) >= 1.0;
            let v = |i: usize| io.inputs[i].voltage(0);
            let p = pr.mutable_parameters();
            p.trigger = self.triggered;
            p.gate = self.triggered;
            p.freeze = self.freeze || freeze_in;
            p.position = (io.params[POSITION] + v(IN_POSITION) / 5.0).clamp(0.0, 1.0);
            p.size = (io.params[SIZE] + v(IN_SIZE) / 5.0).clamp(0.0, 1.0);
            p.pitch = ((io.params[PITCH] + v(IN_PITCH)) * 12.0).clamp(-48.0, 48.0);
            p.density = (io.params[DENSITY] + v(IN_DENSITY) / 5.0).clamp(0.0, 1.0);
            p.texture = (io.params[TEXTURE] + v(IN_TEXTURE) / 5.0).clamp(0.0, 1.0);
            p.dry_wet = io.params[BLEND];
            p.stereo_spread = io.params[SPREAD];
            p.feedback = io.params[FEEDBACK];
            p.reverb = io.params[REVERB];
            let blend = v(IN_BLEND) / 5.0;
            match self.blend_mode {
                0 => p.dry_wet = (p.dry_wet + blend).clamp(0.0, 1.0),
                1 => p.stereo_spread = (p.stereo_spread + blend).clamp(0.0, 1.0),
                2 => p.feedback = (p.feedback + blend).clamp(0.0, 1.0),
                3 => p.reverb = (p.reverb + blend).clamp(0.0, 1.0),
                _ => {}
            }
            let mut output = [ShortFrame::default(); 32];
            pr.process(&input, &mut output);
            let mut output_frames = [[0.0f32; 2]; 32];
            for i in 0..32 {
                output_frames[i][0] = output[i].l as f32 / 32768.0;
                output_frames[i][1] = output[i].r as f32 / 32768.0;
            }
            self.output_src.set_rates(32000, args.sample_rate as i32);
            self.out_start = 0;
            let (_, out_len) = self.output_src.process_frames(&output_frames, &mut self.output_ring[..]);
            self.out_end = out_len;
            self.triggered = false;
        }

        let mut output_frame = [0.0f32; 2];
        if self.out_start < self.out_end {
            output_frame = self.output_ring[self.out_start];
            self.out_start += 1;
            io.outputs[0].set_voltage(5.0 * output_frame[0], 0);
            io.outputs[1].set_voltage(5.0 * output_frame[1], 0);
        }
        io.outputs[0].set_channels(1);
        io.outputs[1].set_channels(1);

        let frozen = self.processor.parameters().freeze;
        let lf = if frozen { output_frame } else { input_frame };
        let db_scaled = libm::log10f(lf[0].abs().max(lf[1].abs())) * 20.0 / 6.0;
        let dt = args.sample_time;
        io.lights[L_FREEZE] = if frozen { 0.75 } else { 0.0 };
        io.set_smooth_light(L_MIX_G, vu_brightness(db_scaled, 3), dt);
        io.set_smooth_light(L_PAN_G, vu_brightness(db_scaled, 2), dt);
        io.set_smooth_light(L_FB_G, vu_brightness(db_scaled, 1), dt);
        io.lights[L_REV_G] = 0.0;
        io.lights[L_MIX_R] = 0.0;
        io.lights[L_PAN_R] = 0.0;
        io.set_smooth_light(L_FB_R, vu_brightness(db_scaled, 1), dt);
        io.set_smooth_light(L_REV_R, vu_brightness(db_scaled, 0), dt);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset_state();
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("playback").and_then(|v| v.as_i64()) {
            self.playback = PlaybackMode::from_i64(v);
        }
        if let Some(v) = j.get("quality").and_then(|v| v.as_i64()) {
            self.quality = v as i32;
        }
        if let Some(v) = j.get("blendMode").and_then(|v| v.as_i64()) {
            self.blend_mode = v as i32;
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "playback": self.playback as i32, "quality": self.quality, "blendMode": self.blend_mode }))
    }
}
