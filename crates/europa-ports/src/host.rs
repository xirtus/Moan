// SPDX-License-Identifier: GPL-3.0-or-later
//! Host terminal modules: the patch's link to Moan (audio, parameters, transport) plus patch notes.
//!
//! Ported from Cardinal's host modules (plugins/Cardinal/src, Copyright (C) 2021-2024 Filipe Coelho
//! <falktx@falktx.com>, GPL-3.0-or-later). Renamed for EuropaRack; upstream slugs are kept only
//! for importing patches.

use alloc::string::String;
use alloc::vec::Vec;

use crate::dsp::digital::PulseGenerator;
use crate::dsp::filter::{RcFilter, SlewLimiter};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

/// Number of automatable host parameters (Cardinal's `CARDINAL_NUM_PARAMETERS`).
pub const HOST_PARAMETERS: usize = 24;
/// Host CV ports each way (Cardinal main).
pub const HOST_CV_PORTS: usize = 10;

#[derive(Clone, Copy, Debug, Default)]
pub struct Transport {
    pub playing: bool,
    pub bbt_valid: bool,
    /// Set by the host on a relocation; HostTime fires its reset pulse once.
    pub reset: bool,
    pub bar: i32,
    pub beat: i32,
    pub tick: f64,
    pub tick_clock: f64,
    pub ticks_per_beat: f64,
    pub ticks_per_clock: f64,
    pub ticks_per_frame: f64,
    pub beats_per_bar: f32,
    pub beats_per_minute: f64,
    /// Host frame position at the start of the block.
    pub frame: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    pub frame: u32,
    pub data: [u8; 3],
    pub len: u8,
}

/// One block of host I/O. Fill `audio_in`, zero `audio_out`, set `frames`, run
/// [`crate::engine::Engine::process_block`]; terminal modules add into `audio_out`.
#[derive(Clone, Debug)]
pub struct HostBlock {
    pub frames: usize,
    pub sample_rate: f32,
    pub process_counter: u32,
    /// The whole patch is bypassed by the host.
    pub bypassed: bool,
    pub audio_in: Vec<Vec<f32>>,
    pub audio_out: Vec<Vec<f32>>,
    pub parameters: [f32; HOST_PARAMETERS],
    pub transport: Transport,
    pub midi_in: Vec<MidiEvent>,
    pub midi_out: Vec<MidiEvent>,
    /// Host CV ports (Cardinal main variant: 10 in, 10 out), volts.
    pub cv_in: Vec<Vec<f32>>,
    pub cv_out: Vec<Vec<f32>>,
}

impl HostBlock {
    pub fn new(channels: usize, frames: usize, sample_rate: f32) -> Self {
        HostBlock {
            frames,
            sample_rate,
            process_counter: 0,
            bypassed: false,
            audio_in: alloc::vec![alloc::vec![0.0; frames]; channels],
            audio_out: alloc::vec![alloc::vec![0.0; frames]; channels],
            parameters: [0.0; HOST_PARAMETERS],
            transport: Transport { beats_per_bar: 4.0, beats_per_minute: 120.0, ticks_per_beat: 1920.0, ticks_per_clock: 480.0, ..Default::default() },
            midi_in: Vec::new(),
            midi_out: Vec::new(),
            cv_in: alloc::vec![alloc::vec![0.0; frames]; HOST_CV_PORTS],
            cv_out: alloc::vec![alloc::vec![0.0; frames]; HOST_CV_PORTS],
        }
    }
    pub(crate) fn begin_block(&mut self) {
        self.process_counter = self.process_counter.wrapping_add(1);
    }
    pub(crate) fn advance_frame(&mut self) {}
    fn ins(&self, i: usize, k: usize) -> f32 {
        self.audio_in.get(i).and_then(|c| c.get(k)).copied().unwrap_or(0.0)
    }
    fn add_out(&mut self, i: usize, k: usize, v: f32) {
        if let Some(s) = self.audio_out.get_mut(i).and_then(|c| c.get_mut(k)) {
            *s += v;
        }
    }
}

const CARDINAL: Origin = Origin {
    plugin: "Cardinal",
    model: "",
    license: "GPL-3.0-or-later",
    copyright: "Copyright (C) 2021-2024 Filipe Coelho",
};

// ------------------------------------------------------------------------------------------------
// Audio

pub static AUDIO2_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.audio2",
    name: "Host Audio",
    family: "Host",
    description: "Stereo audio to and from Moan, with level and DC blocker",
    tags: &["host", "audio"],
    hp: 8,
    params: &[ParamSpec::knob("Level", 0.0, 2.0, 1.0).unit(" dB", -10.0, 40.0, 0.0)],
    inputs: &["Left/mono", "Right"],
    outputs: &["Left", "Right"],
    lights: 0,
    origin: Origin { model: "HostAudio2", ..CARDINAL },
};

pub static AUDIO8_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.audio8",
    name: "Host Audio 8",
    family: "Host",
    description: "Eight audio channels to and from Moan",
    tags: &["host", "audio"],
    hp: 8,
    params: &[],
    inputs: &["1", "2", "3", "4", "5", "6", "7", "8"],
    outputs: &["1", "2", "3", "4", "5", "6", "7", "8"],
    lights: 0,
    origin: Origin { model: "HostAudio8", ..CARDINAL },
};

/// Cardinal `HostAudio<numIO>` (main variant: `numIO` inputs and outputs).
pub struct HostAudio<const N: usize> {
    bypassed: bool,
    in1: bool,
    in2: bool,
    last_counter: u32,
    dc: [RcFilter; N],
    dc_enabled: bool,
}

pub type HostAudio2 = HostAudio<2>;
pub type HostAudio8 = HostAudio<8>;

impl<const N: usize> Default for HostAudio<N> {
    fn default() -> Self {
        HostAudio { bypassed: false, in1: false, in2: false, last_counter: 0, dc: [RcFilter::default(); N], dc_enabled: N == 2 }
    }
}

impl<const N: usize> RackModule for HostAudio<N> {
    fn spec(&self) -> &'static ModuleSpec {
        if N == 2 { &AUDIO2_SPEC } else { &AUDIO8_SPEC }
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.dc_enabled = N == 2;
    }
    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        for f in &mut self.dc {
            f.set_cutoff_freq(10.0 * (1.0 / sample_rate));
        }
    }
    fn process_terminal_input(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, host: &mut HostBlock, k: usize, bypassed: bool) {
        if self.last_counter != host.process_counter {
            self.bypassed = bypassed;
            self.last_counter = host.process_counter;
            if N == 2 {
                self.in1 = io.inputs[0].is_connected();
                self.in2 = io.inputs[1].is_connected();
            }
        }
        for i in 0..N {
            let v = if self.bypassed { 0.0 } else { host.ins(i, k) * 10.0 };
            io.outputs[i].set_voltage(v, 0);
        }
    }
    fn process_terminal_output(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, host: &mut HostBlock, k: usize, _bypassed: bool) {
        if N == 2 {
            if host.bypassed || (!self.in1 && !self.in2) || self.bypassed {
                return;
            }
            let gain = crate::dsp::powf_std(io.params[0], 2.0);
            let mut l = 0.0;
            if self.in1 {
                l = io.inputs[0].voltage_sum() * 0.1;
                if self.dc_enabled {
                    self.dc[0].process(l);
                    l = self.dc[0].highpass();
                }
                l = crate::dsp::clamp(l * gain, -1.0, 1.0);
                host.add_out(0, k, l);
            }
            if self.in2 {
                let mut r = io.inputs[1].voltage_sum() * 0.1;
                if self.dc_enabled {
                    self.dc[1].process(r);
                    r = self.dc[1].highpass();
                }
                r = crate::dsp::clamp(r * gain, -1.0, 1.0);
                host.add_out(1, k, r);
            } else if self.in1 {
                host.add_out(1, k, l);
            }
        } else {
            if host.bypassed || self.bypassed {
                return;
            }
            for i in 0..N {
                let mut v = io.inputs[i].voltage_sum() * 0.1;
                if self.dc_enabled {
                    self.dc[i].process(v);
                    v = self.dc[i].highpass();
                }
                host.add_out(i, k, crate::dsp::clamp(v, -1.0, 1.0));
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(b) = j.get("dcFilter").and_then(|v| v.as_bool()) {
            self.dc_enabled = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "dcFilter": self.dc_enabled }))
    }
}

// ------------------------------------------------------------------------------------------------
// Parameters

const PARAM_NAMES: [&str; HOST_PARAMETERS] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24",
];

pub static PARAMETERS_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.parameters",
    name: "Host Macros",
    family: "Host",
    description: "Moan's 24 automatable macros as 0..10 V CV",
    tags: &["host", "automation"],
    hp: 9,
    params: &[],
    inputs: &[],
    outputs: &PARAM_NAMES,
    lights: 0,
    origin: Origin { model: "HostParameters", ..CARDINAL },
};

/// Cardinal `HostParameters`. Host parameter values are 0..10.
pub struct HostParameters {
    slew: [SlewLimiter; HOST_PARAMETERS],
    connected: [bool; HOST_PARAMETERS],
    bypassed: bool,
    smooth: bool,
    last_counter: u32,
    last_frames: usize,
    sample_rate: f32,
}

impl Default for HostParameters {
    fn default() -> Self {
        HostParameters { slew: [SlewLimiter::default(); HOST_PARAMETERS], connected: [false; HOST_PARAMETERS], bypassed: false, smooth: true, last_counter: 0, last_frames: 0, sample_rate: 48000.0 }
    }
}

impl HostParameters {
    fn set_rates(&mut self, frames: usize) {
        // Upstream: fall = 1 / (bufferSize / sampleRate), in double.
        let fall = (1.0 / (frames.max(1) as f64 / self.sample_rate as f64)) as f32;
        for s in &mut self.slew {
            s.reset();
            s.set_rise_fall(fall, fall);
        }
    }
}

impl RackModule for HostParameters {
    fn spec(&self) -> &'static ModuleSpec {
        &PARAMETERS_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.last_frames = 0;
    }
    fn process_terminal_input(&mut self, io: &mut ModuleIo, args: &ProcessArgs, host: &mut HostBlock, _k: usize, bypassed: bool) {
        if self.last_frames != host.frames {
            self.last_frames = host.frames;
            self.set_rates(host.frames);
        }
        if self.last_counter != host.process_counter {
            self.bypassed = bypassed;
            self.last_counter = host.process_counter;
            for i in 0..HOST_PARAMETERS {
                let c = io.outputs[i].is_connected();
                if self.connected[i] != c {
                    self.connected[i] = c;
                    self.slew[i].reset();
                }
            }
        }
        if self.bypassed {
            return;
        }
        for i in 0..HOST_PARAMETERS {
            if self.connected[i] {
                let p = host.parameters[i];
                let v = if self.smooth { self.slew[i].process(args.sample_time, p) } else { p };
                io.outputs[i].set_voltage(v, 0);
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(b) = j.get("smooth").and_then(|v| v.as_bool()) {
            self.smooth = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "smooth": self.smooth }))
    }
}

// ------------------------------------------------------------------------------------------------
// Time

pub static TIME_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.time",
    name: "Host Clock",
    family: "Host",
    description: "Moan's transport: play, reset, bar, beat and step pulses, phases and tempo",
    tags: &["host", "clock"],
    hp: 8,
    params: &[],
    inputs: &[],
    outputs: &["Playing", "Reset", "Bar", "Beat", "Step", "Bar phase", "Beat phase", "Tempo"],
    lights: 8,
    origin: Origin { model: "HostTime", ..CARDINAL },
};

/// Cardinal `HostTime`.
pub struct HostTime {
    pulse_reset: PulseGenerator,
    pulse_bar: PulseGenerator,
    pulse_beat: PulseGenerator,
    pulse_clock: PulseGenerator,
    last_counter: u32,
    bar_division: i32,
    reset: bool,
    bar: i32,
    beat: i32,
    tick: f64,
    tick_clock: f64,
    pub seconds: u32,
}

impl Default for HostTime {
    fn default() -> Self {
        HostTime {
            pulse_reset: PulseGenerator::default(),
            pulse_bar: PulseGenerator::default(),
            pulse_beat: PulseGenerator::default(),
            pulse_clock: PulseGenerator::default(),
            last_counter: 0,
            bar_division: 1,
            reset: true,
            bar: 0,
            beat: 0,
            tick: 0.0,
            tick_clock: 0.0,
            seconds: 0,
        }
    }
}

fn light_smooth(l: &mut f32, b: f32, lambda_dt: f32) {
    // Rack Light::setBrightnessSmooth(brightness, deltaTime) with lambda 30 baked in by caller's dt.
    if b < *l {
        *l += (b - *l) * 30.0 * lambda_dt;
    } else {
        *l = b;
    }
}

impl RackModule for HostTime {
    fn spec(&self) -> &'static ModuleSpec {
        &TIME_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn process_terminal_input(&mut self, io: &mut ModuleIo, args: &ProcessArgs, host: &mut HostBlock, _k: usize, bypassed: bool) {
        let t = host.transport;
        let (mut tick, mut tick_clock);
        if self.last_counter != host.process_counter {
            self.last_counter = host.process_counter;
            self.reset = t.reset;
            self.bar = t.bar;
            self.beat = t.beat;
            self.seconds = (t.frame as f64 / host.sample_rate as f64) as u32;
            tick = t.tick;
            tick_clock = t.tick_clock;
        } else {
            tick = self.tick;
            tick_clock = self.tick_clock;
        }
        let playing = t.playing;
        let bbt = playing && t.bbt_valid;
        if bbt {
            if tick == 0.0 {
                self.pulse_beat.trigger(1e-3);
                if self.beat == 1 {
                    self.pulse_bar.trigger(1e-3);
                }
            }
            if tick_clock == 0.0 {
                self.pulse_clock.trigger(1e-3);
            }
            if self.reset {
                self.reset = false;
                self.pulse_reset.trigger(1e-3);
            }
            tick += t.ticks_per_frame;
            if tick + 0.0001 >= t.ticks_per_beat {
                tick -= t.ticks_per_beat;
                self.pulse_beat.trigger(1e-3);
                self.beat += 1;
                if self.beat as f32 > t.beats_per_bar {
                    self.beat = 1;
                    self.bar += 1;
                    if self.bar % self.bar_division == 1 {
                        self.pulse_bar.trigger(1e-3);
                    }
                }
            }
            tick_clock += t.ticks_per_frame;
            if tick_clock >= t.ticks_per_clock {
                tick_clock -= t.ticks_per_clock;
                self.pulse_clock.trigger(1e-3);
            }
        }
        self.tick = tick;
        self.tick_clock = tick_clock;
        if bypassed {
            return;
        }
        let dt = args.sample_time;
        let has_reset = self.pulse_reset.process(dt);
        let has_bar = self.pulse_bar.process(dt);
        let has_beat = self.pulse_beat.process(dt);
        let has_clock = self.pulse_clock.process(dt);
        let beat_phase = if bbt && t.ticks_per_beat > 0.0 { (tick / t.ticks_per_beat) as f32 } else { 0.0 };
        let bar_phase = if bbt && t.beats_per_bar > 0.0 {
            (((self.bar - 1) % self.bar_division) as f32 + (self.beat - 1) as f32 + beat_phase) / (t.beats_per_bar * self.bar_division as f32)
        } else {
            0.0
        };
        io.lights[0] = if playing { 1.0 } else { 0.0 };
        light_smooth(&mut io.lights[1], if has_reset { 1.0 } else { 0.0 }, dt * 0.5);
        light_smooth(&mut io.lights[2], if has_bar { 1.0 } else { 0.0 }, dt * 0.5);
        light_smooth(&mut io.lights[3], if has_beat { 1.0 } else { 0.0 }, dt);
        light_smooth(&mut io.lights[4], if has_clock { 1.0 } else { 0.0 }, dt * 2.0);
        io.lights[5] = bar_phase;
        io.lights[6] = beat_phase;
        let g = |b: bool| if b { 10.0 } else { 0.0 };
        io.outputs[0].set_voltage(g(playing), 0);
        io.outputs[1].set_voltage(g(has_reset), 0);
        io.outputs[2].set_voltage(g(has_bar), 0);
        io.outputs[3].set_voltage(g(has_beat), 0);
        io.outputs[4].set_voltage(g(has_clock), 0);
        io.outputs[5].set_voltage(bar_phase * 10.0, 0);
        io.outputs[6].set_voltage(beat_phase * 10.0, 0);
        io.outputs[7].set_voltage(if bbt { libm::log2(t.beats_per_minute / 120.0) as f32 } else { 0.0 }, 0);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("barDivision").and_then(|v| v.as_i64()) {
            if v == 1 || v == 4 || v == 8 {
                self.bar_division = v as i32;
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "barDivision": self.bar_division }))
    }
}

// ------------------------------------------------------------------------------------------------
// Notes

pub static NOTES_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.notes",
    name: "Patch Notes",
    family: "Host",
    description: "Text notes saved with the patch",
    tags: &["notes"],
    hp: 16,
    params: &[],
    inputs: &[],
    outputs: &[],
    lights: 0,
    origin: Origin { model: "TextEditor", ..CARDINAL },
};

/// Cardinal `TextEditor` / Rack Core `Notes`: text only, no audio.
#[derive(Default)]
pub struct Notes {
    pub text: String,
    pub width: i64,
}

impl RackModule for Notes {
    fn spec(&self) -> &'static ModuleSpec {
        &NOTES_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(t) = j.get("text").and_then(|v| v.as_str()) {
            self.text = t.into();
            self.width = 16;
            return;
        }
        if let Some(w) = j.get("width").and_then(|v| v.as_i64()) {
            self.width = w;
        }
        if let Some(t) = j.get("etext").and_then(|v| v.as_str()) {
            self.text = t.into();
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "etext": self.text, "width": self.width, "lang": "None" }))
    }
}
