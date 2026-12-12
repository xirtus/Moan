// SPDX-License-Identifier: GPL-3.0-or-later
//! Tempo Chord Keys: port of Impromptu Modular `ChordKey` (Copyright (C) 2018-2024 Marc Boulé,
//! GPL-3.0-or-later, https://github.com/MarcBoule/ImpromptuModular): 25 stored four-note chords
//! selected by knob + CV index, per-note octave buttons, transpose, external (poly) gate or
//! forced gate, and optional merging of the outputs into the top polyphonic jack.
//!
//! The on-panel piano is UI input: call [`ChordKey::piano_press`] / [`ChordKey::piano_release`].
//! Copy/paste interop with other sequencers lives in our UI. The control-rate counter starts at 0
//! (upstream staggers it randomly per instance). The expander message to FourView is not ported.

use super::clocked::Trig;
use crate::dsp::BooleanTrigger;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub const NUM_CHORDS: usize = 25;
const WARNING_TIME: f32 = 0.7;
const DISPLAY_SKIPS: u32 = 256;
const INPUTS_MASK: u32 = 0xF;

mod p {
    pub const OCTINC: usize = 0;
    pub const OCTDEC: usize = 4;
    pub const INDEX: usize = 8;
    pub const FORCE: usize = 9;
    pub const TRANSPOSE_UP: usize = 10;
    pub const TRANSPOSE_DOWN: usize = 11;
}

const PARAMS: [ParamSpec; 12] = {
    let mut a = [ParamSpec::button(""); 12];
    a[p::OCTINC] = ParamSpec::button("Oct up 1");
    a[p::OCTINC + 1] = ParamSpec::button("Oct up 2");
    a[p::OCTINC + 2] = ParamSpec::button("Oct up 3");
    a[p::OCTINC + 3] = ParamSpec::button("Oct up 4");
    a[p::OCTDEC] = ParamSpec::button("Oct down 1");
    a[p::OCTDEC + 1] = ParamSpec::button("Oct down 2");
    a[p::OCTDEC + 2] = ParamSpec::button("Oct down 3");
    a[p::OCTDEC + 3] = ParamSpec::button("Oct down 4");
    a[p::INDEX] = ParamSpec::knob("Index", 0.0, 24.0, 0.0).unit("", 0.0, 1.0, 1.0).snapped();
    a[p::FORCE] = ParamSpec::switch("Force gate on", 0.0, 1.0, 0.0, &["No", "Yes"]);
    a[p::TRANSPOSE_UP] = ParamSpec::button("Transpose up");
    a[p::TRANSPOSE_DOWN] = ParamSpec::button("Transpose down");
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tempo.chord_keys",
    name: "Tempo Chord Keys",
    family: "Tempo",
    description: "25 stored four-note chords chosen by knob and CV, played from a piano keyboard or gate input",
    tags: &["controller", "polyphonic", "sequencer"],
    hp: 13,
    params: &PARAMS,
    inputs: &["Index", "Gate"],
    outputs: &["CV 1", "CV 2", "CV 3", "CV 4", "Gate 1", "Gate 2", "Gate 3", "Gate 4"],
    lights: 48,
    origin: Origin {
        plugin: "ImpromptuModular",
        model: "ChordKey",
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2018-2024 Marc Boulé",
    },
};

/// State of the on-panel piano (upstream `PianoKeyInfo`).
#[derive(Clone, Copy, Default)]
pub struct PianoKey {
    pub gate: bool,
    pub is_right_click: bool,
    pub key: i32,
    pub vel: f32,
}

pub struct ChordKey {
    pub panel_theme: i64,
    pub panel_contrast: f64,
    pub octs: [[i32; 4]; NUM_CHORDS],
    pub keys: [[i32; 4]; NUM_CHORDS],
    pub merge_outputs: i64,
    pub keypress_emit_gate: i64,
    pub autostep_paste: i64,
    pub off_warning: i64,
    pub off_warning_chan: usize,
    pub piano: PianoKey,
    refresh: u32,
    oct_inc: [Trig; 4],
    oct_dec: [Trig; 4],
    transpose_up: Trig,
    transpose_down: Trig,
    key_trigger: BooleanTrigger,
}

impl Default for ChordKey {
    fn default() -> Self {
        let mut m = ChordKey {
            panel_theme: 0,
            panel_contrast: 0.0,
            octs: [[0; 4]; NUM_CHORDS],
            keys: [[0; 4]; NUM_CHORDS],
            merge_outputs: 0,
            keypress_emit_gate: 1,
            autostep_paste: 0,
            off_warning: 0,
            off_warning_chan: 0,
            piano: PianoKey::default(),
            refresh: 0,
            oct_inc: [Trig::default(); 4],
            oct_dec: [Trig::default(); 4],
            transpose_up: Trig::default(),
            transpose_down: Trig::default(),
            key_trigger: BooleanTrigger::default(),
        };
        m.reset_data();
        m
    }
}

#[inline]
fn euc_mod(a: i32, b: i32) -> i32 {
    let m = a % b;
    if m < 0 { m + b } else { m }
}
#[inline]
fn euc_div(a: i32, b: i32) -> i32 {
    let d = a / b;
    let m = a % b;
    if m < 0 { d - 1 } else { d }
}

impl ChordKey {
    fn reset_data(&mut self) {
        for ci in 0..NUM_CHORDS {
            self.keys[ci] = [0, 4, 7, 0];
            self.octs[ci] = [4, 4, 4, -1];
        }
        self.merge_outputs = 0;
        self.keypress_emit_gate = 1;
        self.autostep_paste = 0;
        self.off_warning = 0;
    }

    /// Current chord index from the knob and the index CV.
    pub fn index(io: &ModuleIo) -> usize {
        let i = libm::roundf(io.params[p::INDEX] + io.inputs[0].voltage(0) * 12.0) as i32;
        i.clamp(0, NUM_CHORDS as i32 - 1) as usize
    }

    pub fn calc_cv(&self, index: usize, cni: usize) -> f32 {
        if self.octs[index][cni] >= 0 {
            (self.octs[index][cni] - 4) as f32 + self.keys[index][cni] as f32 / 12.0
        } else {
            0.0
        }
    }

    /// Set a chord note from a 1 V/oct CV (used by paste).
    pub fn set_cv(&mut self, index: usize, cni: usize, cv: f32) {
        let note = libm::roundf(cv * 12.0) as i32;
        self.octs[index][cni] = (euc_div(note, 12) + 4).clamp(0, 9);
        self.keys[index][cni] = euc_mod(note, 12);
    }

    fn apply_delta(&mut self, index: usize, cni: usize, delta: i32) {
        let new_key = self.keys[index][cni] + delta;
        self.keys[index][cni] = euc_mod(new_key, 12);
        self.octs[index][cni] = (self.octs[index][cni] + euc_div(new_key, 12)).clamp(0, 9);
    }

    /// Piano key pressed: `vel` 0..1 is the vertical position on the key, which picks the chord note.
    pub fn piano_press(&mut self, key: i32, vel: f32, right_click: bool) {
        self.piano = PianoKey { gate: true, is_right_click: right_click, key, vel };
    }
    pub fn piano_release(&mut self) {
        self.piano.gate = false;
    }
}

impl RackModule for ChordKey {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset_data();
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let index = Self::index(io);

        if (self.refresh & INPUTS_MASK) == 0 {
            for cni in 0..4 {
                if self.oct_inc[cni].process(io.params[p::OCTINC + cni]) {
                    self.octs[index][cni] = (self.octs[index][cni] + 1).clamp(-1, 9);
                }
                if self.oct_dec[cni].process(io.params[p::OCTDEC + cni]) {
                    self.octs[index][cni] = (self.octs[index][cni] - 1).clamp(-1, 9);
                }
            }
            let mut delta = 0;
            if self.transpose_up.process(io.params[p::TRANSPOSE_UP]) {
                delta = 1;
            }
            if self.transpose_down.process(io.params[p::TRANSPOSE_DOWN]) {
                delta = -1;
            }
            if delta != 0 {
                for cni in 0..4 {
                    if self.octs[index][cni] >= 0 {
                        self.apply_delta(index, cni, delta);
                    }
                }
            }
            if self.key_trigger.process(self.piano.gate) {
                let cni = ((self.piano.vel * 4.0) as i32).clamp(0, 3) as usize;
                if self.octs[index][cni] >= 0 {
                    self.keys[index][cni] = self.piano.key;
                } else {
                    self.off_warning = (WARNING_TIME * args.sample_rate / DISPLAY_SKIPS as f32) as i64;
                    self.off_warning_chan = cni;
                }
            }
            let n = match self.merge_outputs {
                0 => 1,
                1 => 2,
                2 => 3,
                _ => 4,
            };
            io.outputs[4].set_channels(n);
            io.outputs[0].set_channels(n);
        }

        let forced = io.params[p::FORCE] >= 0.5;
        let mut gate_outs = [0.0f32; 4];
        let mut cv_outs = [0.0f32; 4];
        for cni in 0..4 {
            let mut ext = forced;
            if !forced && io.inputs[1].is_connected() {
                let n = io.inputs[1].channels();
                ext |= io.inputs[1].voltage((n - 1).min(cni)) >= 1.0;
            }
            let mut key_gate = false;
            if self.piano.gate && self.keypress_emit_gate != 0 {
                let kp = ((self.piano.vel * 4.0) as i32).clamp(0, 3) as usize;
                key_gate = if self.piano.is_right_click {
                    self.octs[index][kp] >= 0 && kp == cni
                } else {
                    self.octs[index][kp] >= 0
                };
            }
            gate_outs[cni] = if self.octs[index][cni] >= 0 && (ext || key_gate) { 10.0 } else { 0.0 };
            cv_outs[cni] = self.calc_cv(index, cni);
        }
        let merged = match self.merge_outputs {
            0 => 1,
            1 => 2,
            2 => 3,
            _ => 4,
        };
        if merged == 1 {
            for cni in 0..4 {
                io.outputs[4 + cni].set_voltage(gate_outs[cni], 0);
                io.outputs[cni].set_voltage(cv_outs[cni], 0);
            }
        } else {
            for cni in 1..merged {
                io.outputs[4 + cni].set_voltage(0.0, 0);
                io.outputs[cni].set_voltage(0.0, 0);
            }
            for cni in 0..merged {
                io.outputs[4].set_voltage(gate_outs[cni], cni);
                io.outputs[0].set_voltage(cv_outs[cni], cni);
            }
            for cni in merged..4 {
                io.outputs[4 + cni].set_voltage(gate_outs[cni], 0);
                io.outputs[cni].set_voltage(cv_outs[cni], 0);
            }
        }

        self.refresh += 1;
        if self.refresh >= DISPLAY_SKIPS {
            self.refresh = 0;
            for ki in 0..12 {
                for cni in 0..4 {
                    let on = ki as i32 == self.keys[index][cni] && self.octs[index][cni] >= 0;
                    io.lights[ki * 4 + cni] = if on { 1.0 } else { 0.0 };
                }
            }
            if self.off_warning > 0 {
                self.off_warning -= 1;
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let octs: Vec<i32> = self.octs.iter().flatten().copied().collect();
        let keys: Vec<i32> = self.keys.iter().flatten().copied().collect();
        Some(serde_json::json!({
            "panelTheme": self.panel_theme,
            "panelContrast": self.panel_contrast,
            "octs": octs,
            "keys": keys,
            "mergeOutputs": self.merge_outputs,
            "keypressEmitGate": self.keypress_emit_gate,
            "autostepPaste": self.autostep_paste,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // json_integer_value: 0 for non-integers; json_number_value: any number, truncated to int.
        let int = |k: &str| j.get(k).map(|v| v.as_i64().unwrap_or(0));
        let num = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as i32;
        if let Some(v) = int("panelTheme") {
            self.panel_theme = v;
        }
        if let Some(v) = j.get("panelContrast") {
            self.panel_contrast = v.as_f64().unwrap_or(0.0);
        }
        for (key, dst) in [("octs", &mut self.octs), ("keys", &mut self.keys)] {
            if let Some(arr) = j.get(key).and_then(|v| v.as_array()) {
                for ci in 0..NUM_CHORDS {
                    for cni in 0..4 {
                        if let Some(v) = arr.get(cni + ci * 4) {
                            dst[ci][cni] = num(v);
                        }
                    }
                }
            }
        }
        if let Some(v) = int("mergeOutputs") {
            self.merge_outputs = v;
        }
        if let Some(v) = int("keypressEmitGate") {
            self.keypress_emit_gate = v;
        }
        if let Some(v) = int("autostepPaste") {
            self.autostep_paste = v;
        }
        self.off_warning = 0;
    }
}
