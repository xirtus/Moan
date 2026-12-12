// SPDX-License-Identifier: GPL-3.0-or-later
//! Augur Quad Quantizer: four chained quantiser columns with scaling, offset, transpose
//! (octaves, semitones or scale degrees), sample/track & hold and 16 scale scenes.
//! Port of Aria Salvatrice's Qqqq, which also ships as the Quack and Q< panels
//! (GPL-3.0-or-later). The neighbour-expander scale link, chord/lead-sheet import and LCD
//! are UI matters and are not part of the engine.

use super::quantizer::{quantize, quantize_sd, valid_notes_in_scale_key, KEY_NAMES, SCALE_NAMES};
use crate::dsp::{rescale, ClockDivider, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const PROCESS_DIVIDER: u32 = 32;

pub mod p {
    pub const NOTE: usize = 0;
    pub const SCALING: usize = 12;
    pub const OFFSET: usize = 16;
    pub const TRANSPOSE: usize = 20;
    pub const TRANSPOSE_MODE: usize = 24;
    pub const SH_MODE: usize = 28;
    pub const VISUALIZE: usize = 32;
    pub const SCENE_BUTTON: usize = 36;
    pub const KEY: usize = 52;
    pub const SCALE: usize = 53;
    pub const KEYBOARD_INPUT: usize = 54;
    pub const COUNT: usize = 55;
}

const CV_IN: usize = 0;
const SH_IN: usize = 4;
const EXT_SCALE_IN: usize = 8;
const SCENE_IN: usize = 9;
const EXT_SCALE_OUT: usize = 4;

const fn params() -> [ParamSpec; p::COUNT] {
    const NOTES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    const MINOR: [f32; 12] = [1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0];
    let mut a = [ParamSpec::button(""); p::COUNT];
    let mut k = 0;
    while k < 12 {
        a[p::NOTE + k] = ParamSpec::switch(NOTES[k], 0.0, 1.0, MINOR[k], &["Off", "On"]);
        k += 1;
    }
    k = 0;
    while k < 4 {
        a[p::SCALING + k] = ParamSpec::knob("Scaling", -100.0, 300.0, 100.0).unit("%", 0.0, 1.0, 0.0);
        a[p::OFFSET + k] = ParamSpec::knob("Offset", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0);
        a[p::TRANSPOSE + k] = ParamSpec::knob("Transpose", -12.0, 12.0, 0.0).snapped();
        a[p::TRANSPOSE_MODE + k] = ParamSpec::switch("Transpose mode", 0.0, 2.0, 0.0, &["Octaves", "Semitones", "Scale degrees"]);
        a[p::SH_MODE + k] = ParamSpec::switch("S&H / T&H", 0.0, 1.0, 0.0, &["Sample & hold", "Track & hold"]);
        // Upstream turns on the first column's piano visualisation by default.
        a[p::VISUALIZE + k] = ParamSpec::switch("Visualise on piano", 0.0, 1.0, if k == 0 { 1.0 } else { 0.0 }, &["Off", "On"]);
        k += 1;
    }
    k = 0;
    while k < 16 {
        a[p::SCENE_BUTTON + k] = ParamSpec::button("Scene");
        k += 1;
    }
    a[p::KEY] = ParamSpec::switch("Key", 0.0, 11.0, 0.0, &KEY_NAMES);
    a[p::SCALE] = ParamSpec::switch("Scale", 0.0, 16.0, 2.0, &SCALE_NAMES);
    a
}

const PARAMS: [ParamSpec; p::COUNT] = params();
const INPUTS: [&str; 10] = ["CV 1", "CV 2", "CV 3", "CV 4", "S&H 1", "S&H 2", "S&H 3", "S&H 4", "External scale", "Scene"];
const OUTPUTS: [&str; 9] = ["CV 1", "CV 2", "CV 3", "CV 4", "External scale", "Debug 1", "Debug 2", "Debug 3", "Debug 4"];

const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "AriaSalvatrice", model, license: "GPL-3.0-or-later", copyright: "Copyright (C) 2019-2020 Aria Salvatrice" }
}

macro_rules! q_spec {
    ($name:ident, $id:expr, $title:expr, $model:expr, $hp:expr) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Augur",
            description: "Four chained poly quantisers with scaling, offset, transpose, S&H and 16 scale scenes",
            tags: &["quantizer", "polyphonic", "sample and hold"],
            hp: $hp,
            params: &PARAMS,
            inputs: &INPUTS,
            outputs: &OUTPUTS,
            lights: 2,
            origin: origin($model),
        };
    };
}

q_spec!(QUAD_SPEC, "europa.augur.quad_quantizer", "Augur Quad Quantizer", "Qqqq", 15);
q_spec!(COMPACT_SPEC, "europa.augur.quad_quantizer_compact", "Augur Quad Quantizer Compact", "Quack", 10);
q_spec!(MINI_SPEC, "europa.augur.quad_quantizer_mini", "Augur Quad Quantizer Mini", "Q", 5);

/// `K` picks the panel: 0 = full, 1 = compact (Quack), 2 = mini (Q<). The engine is shared.
pub struct Qqqq<const K: usize> {
    last_ext_in_connected: bool,
    scene_changed: bool,
    pub scene_trig_selection: bool,
    initialized: bool,
    pub scene: usize,
    last_scene: usize,
    init_counter: usize,
    last_key_knob: f32,
    last_scale_knob: f32,
    /// The 16 scenes' scales.
    pub scales: [[bool; 12]; 16],
    last_external_scale: [bool; 12],
    /// Piano keys lit by the visualised columns.
    pub lit_keys: [bool; 12],
    input_voltage: [[f32; 16]; 4],
    sh_voltage: [[f32; 16]; 4],
    input_channels: [usize; 4],
    sh_channels: [usize; 4],
    divider: ClockDivider,
    sh_triggers: [SchmittTrigger; 4],
    scene_trigger: SchmittTrigger,
}

pub type QuadQuantizer = Qqqq<0>;
pub type QuadQuantizerCompact = Qqqq<1>;
pub type QuadQuantizerMini = Qqqq<2>;

fn c_minor() -> [bool; 12] {
    let mut s = [false; 12];
    for n in [0, 2, 3, 5, 7, 8, 10] {
        s[n] = true;
    }
    s
}

impl<const K: usize> Default for Qqqq<K> {
    fn default() -> Self {
        let mut scales = [[false; 12]; 16];
        scales[0] = c_minor();
        Qqqq {
            last_ext_in_connected: false,
            scene_changed: false,
            scene_trig_selection: false,
            initialized: false,
            scene: 0,
            last_scene: 0,
            init_counter: 0,
            last_key_knob: 0.0,
            last_scale_knob: 2.0,
            scales,
            last_external_scale: [false; 12],
            lit_keys: [false; 12],
            // Upstream leaves these uninitialised.
            input_voltage: [[0.0; 16]; 4],
            sh_voltage: [[0.0; 16]; 4],
            input_channels: [0; 4],
            sh_channels: [0; 4],
            divider: ClockDivider::new(PROCESS_DIVIDER),
            sh_triggers: [SchmittTrigger::default(); 4],
            scene_trigger: SchmittTrigger::default(),
        }
    }
}

impl<const K: usize> Qqqq<K> {
    fn last_used_scene(&self) -> usize {
        (0..16).rev().find(|&i| self.scales[i].iter().any(|&b| b)).unwrap_or(0)
    }

    fn scale_to_piano(&self, io: &mut ModuleIo) {
        for k in 0..12 {
            io.params[p::NOTE + k] = if self.scales[self.scene][k] { 1.0 } else { 0.0 };
        }
    }

    fn update_scene(&mut self, io: &mut ModuleIo) {
        let scene_in = io.inputs[SCENE_IN];
        if scene_in.is_connected() && !self.scene_trig_selection && scene_in.voltage_sum() >= 0.0 {
            // Upstream reads past the 16 scenes above 10 V; clamped here.
            self.scene = (rescale(scene_in.voltage_sum(), 0.0, 10.0, 0.0, 15.2) as usize).min(15);
            if self.scene != self.last_scene {
                self.scene_changed = true;
            }
        }
        if scene_in.is_connected() && self.scene_trig_selection && self.scene_trigger.process(scene_in.voltage_sum()) {
            self.scene += 1;
            if self.scene > self.last_used_scene() {
                self.scene = 0;
            }
            if self.scene != self.last_scene {
                self.scene_changed = true;
            }
        }
        if !scene_in.is_connected() {
            for k in 0..16 {
                if io.params[p::SCENE_BUTTON + k] == 1.0 && k != self.last_scene {
                    self.scene = k;
                    self.scene_changed = true;
                    for j in 0..16 {
                        if j != self.scene {
                            io.params[p::SCENE_BUTTON + j] = 0.0;
                        }
                    }
                }
            }
        }
        for k in 0..16 {
            io.params[p::SCENE_BUTTON + k] = if k == self.scene { 1.0 } else { 0.0 };
        }
        self.last_scene = self.scene;
    }

    fn update_scale(&mut self, io: &mut ModuleIo) {
        let ext = io.inputs[EXT_SCALE_IN];
        let ext_scale: [bool; 12] = core::array::from_fn(|k| ext.voltage(k) > 0.1);
        if !self.initialized {
            self.last_key_knob = io.params[p::KEY];
            self.last_scale_knob = io.params[p::SCALE];
            self.last_external_scale = ext_scale;
            self.init_counter += 1;
            if self.init_counter > 32 {
                self.initialized = true;
            }
        }
        if self.scene_changed {
            self.scale_to_piano(io);
            self.scene_changed = false;
        }
        // (Neighbour-expander scale link: not available in EuropaRack.)
        if !self.last_ext_in_connected && ext.is_connected() && self.initialized {
            self.scales[self.scene] = ext_scale;
            self.scale_to_piano(io);
        }
        if ext.is_connected() && self.initialized && ext_scale != self.last_external_scale {
            self.last_external_scale = ext_scale;
            self.scales[self.scene] = ext_scale;
            self.scale_to_piano(io);
        }
        self.last_ext_in_connected = ext.is_connected();
        if self.last_key_knob != io.params[p::KEY] || self.last_scale_knob != io.params[p::SCALE] {
            self.scales[self.scene] = valid_notes_in_scale_key(io.params[p::SCALE] as i32, io.params[p::KEY] as i32);
            self.scale_to_piano(io);
        }
        self.last_key_knob = io.params[p::KEY];
        self.last_scale_knob = io.params[p::SCALE];
        for k in 0..12 {
            self.scales[self.scene][k] = io.params[p::NOTE + k] == 1.0;
        }
    }

    fn process_inputs(&mut self, io: &ModuleIo) {
        self.input_channels[0] = io.inputs[CV_IN].channels();
        for c in 0..self.input_channels[0] {
            self.input_voltage[0][c] = io.inputs[CV_IN].voltage(c);
        }
        for col in 1..4 {
            self.input_channels[col] = io.inputs[CV_IN + col].channels();
            if self.input_channels[col] > 0 {
                for c in 0..self.input_channels[col] {
                    self.input_voltage[col][c] = io.inputs[CV_IN + col].voltage(c);
                }
            } else {
                self.input_channels[col] = self.input_channels[col - 1];
                self.input_voltage[col] = self.input_voltage[col - 1];
            }
        }
    }

    fn process_column(&mut self, io: &mut ModuleIo, col: usize) {
        let mut voltage = self.input_voltage[col];
        let channels = self.input_channels[col];
        if !io.outputs[col].is_connected() && io.params[p::VISUALIZE + col] == 0.0 {
            return;
        }
        let sh_in = io.inputs[SH_IN + col];
        let sh = if sh_in.is_connected() {
            // Upstream reads the first column's S&H mode switch for every column.
            if io.params[p::SH_MODE] == 0.0 {
                self.sh_triggers[col].process(sh_in.voltage_sum())
            } else {
                sh_in.voltage_sum() > 1.0
            }
        } else {
            true
        };
        if sh {
            self.sh_channels[col] = channels;
        }
        let scale = self.scales[self.scene];
        let (scaling, offset) = (io.params[p::SCALING + col], io.params[p::OFFSET + col]);
        let (transpose, mode) = (io.params[p::TRANSPOSE + col], io.params[p::TRANSPOSE_MODE + col]);
        for c in 0..channels {
            if sh {
                let mut v = voltage[c] * scaling / 100.0;
                v += offset;
                if mode == 0.0 {
                    v = quantize(v.clamp(-5.0, 5.0), &scale);
                    for _ in 0..(transpose as i32).unsigned_abs() {
                        if transpose > 0.0 && v <= 5.0 {
                            v += 1.0;
                        }
                        if transpose < 0.0 && v >= -5.0 {
                            v -= 1.0;
                        }
                    }
                }
                if mode == 1.0 {
                    v += transpose * 1.0 / 12.0;
                    v = quantize(v.clamp(-5.0, 5.0), &scale);
                }
                if mode == 2.0 {
                    v = quantize_sd(v.clamp(-5.0, 5.0), &scale, transpose as i32);
                }
                voltage[c] = v;
                self.sh_voltage[col][c] = v;
            } else {
                voltage[c] = self.sh_voltage[col][c];
            }
            if io.params[p::VISUALIZE + col] == 1.0 {
                // Upstream indexes with a possibly negative remainder; wrapped here.
                let n = ((voltage[c] * 12.0 + 60.01) as i32).rem_euclid(12) as usize;
                self.lit_keys[n] = true;
            }
            io.outputs[col].set_voltage(voltage[c], c);
        }
        io.outputs[col].set_channels(if sh { channels } else { self.sh_channels[col] });
    }
}

impl<const K: usize> RackModule for Qqqq<K> {
    fn spec(&self) -> &'static ModuleSpec {
        match K {
            0 => &QUAD_SPEC,
            1 => &COMPACT_SPEC,
            _ => &MINI_SPEC,
        }
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if self.divider.process() {
            io.lights[0] = 0.0;
            io.lights[1] = 0.0;
            self.update_scene(io);
            self.update_scale(io);
            self.lit_keys = [false; 12];
            self.process_inputs(io);
            for col in 0..4 {
                self.process_column(io, col);
            }
            if io.outputs[EXT_SCALE_OUT].is_connected() {
                for k in 0..12 {
                    io.outputs[EXT_SCALE_OUT].set_voltage(if self.scales[self.scene][k] { 8.0 } else { 0.0 }, k);
                }
                io.outputs[EXT_SCALE_OUT].set_channels(12);
            }
        }
        io.params[p::SCENE_BUTTON + self.scene] = 1.0;
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        for k in 1..16 {
            self.scales[k] = [false; 12];
            io.params[p::SCENE_BUTTON + k] = 0.0;
        }
        io.params[p::SCENE_BUTTON] = 1.0;
        self.scales[0] = c_minor();
        self.scene = 0;
        self.scale_to_piano(io);
        self.initialized = false;
        self.init_counter = 0;
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let scenes: alloc::vec::Vec<alloc::vec::Vec<bool>> = self.scales.iter().map(|s| s.to_vec()).collect();
        Some(serde_json::json!({
            "sceneTrigSelection": self.scene_trig_selection,
            "scene": self.scene,
            "scenes": scenes,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("sceneTrigSelection") {
            self.scene_trig_selection = v.as_bool() == Some(true);
        }
        if let Some(v) = j.get("scene") {
            // Out-of-range scenes are undefined upstream; kept in range here.
            self.scene = (v.as_i64().unwrap_or(0).max(0) as usize).min(15);
        }
        if let Some(scenes) = j.get("scenes") {
            for k in 0..16 {
                if let Some(s) = scenes.get(k) {
                    for n in 0..12 {
                        self.scales[k][n] = s.get(n).and_then(|b| b.as_bool()) == Some(true);
                    }
                }
            }
        }
        self.update_scene(io);
        self.scale_to_piano(io);
    }
}
