// SPDX-License-Identifier: GPL-3.0-or-later
//! Glacier Lynx: port of Valley `Feline` (Copyright (C) Dale Johnson, GPL-3.0-or-later):
//! stereo OTA ladder filter with cutoff spacing between the channels and input drive.

use super::origin;
use super::ota::OtaFilter;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const CUTOFF: usize = 0;
const RESONANCE: usize = 1;
const POLES: usize = 2;
const TYPE: usize = 3;
const SPACING: usize = 4;
const SPACING_POLARITY: usize = 5;
const DRIVE: usize = 6;
const CV1: usize = 7;
const CV2: usize = 12;

const IN_L: usize = 0;
const IN_R: usize = 1;
const IN_CV1: usize = 2;
const IN_CV2: usize = 7;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.glacier.lynx",
    name: "Glacier Lynx",
    family: "Glacier",
    description: "Stereo OTA ladder filter: 2/4-pole low-pass or band-pass, cutoff spacing between channels, input drive",
    tags: &["filter", "stereo", "distortion"],
    hp: 8,
    params: &[
        ParamSpec::knob("Cutoff frequency", 0.0, 10.0, 10.0),
        ParamSpec::knob("Resonance", 0.0, 10.0, 0.0),
        ParamSpec::switch("Poles", 0.0, 1.0, 0.0, &["2-pole", "4-pole"]),
        ParamSpec::switch("Type", 0.0, 1.0, 0.0, &["Low-pass", "Band-pass"]),
        ParamSpec::knob("Cutoff spacing", -1.0, 1.0, 0.0),
        ParamSpec::switch("Spacing target", 0.0, 1.0, 0.0, &["Right", "Both"]),
        ParamSpec::knob("Input drive", 0.0, 1.0, 0.0),
        ParamSpec::knob("Cutoff CV 1", -1.0, 1.0, 0.0),
        ParamSpec::knob("Resonance CV 1", -1.0, 1.0, 0.0),
        ParamSpec::knob("Drive CV 1", -1.0, 1.0, 0.0),
        ParamSpec::knob("Spacing CV 1", -1.0, 1.0, 0.0),
        ParamSpec::knob("Spacing target CV 1", -1.0, 1.0, 0.0),
        ParamSpec::knob("Cutoff CV 2", -1.0, 1.0, 0.0),
        ParamSpec::knob("Resonance CV 2", -1.0, 1.0, 0.0),
        ParamSpec::knob("Drive CV 2", -1.0, 1.0, 0.0),
        ParamSpec::knob("Spacing CV 2", -1.0, 1.0, 0.0),
        ParamSpec::knob("Spacing target CV 2", -1.0, 1.0, 0.0),
    ],
    inputs: &[
        "Left",
        "Right",
        "Cutoff CV 1",
        "Resonance CV 1",
        "Drive CV 1",
        "Spacing CV 1",
        "Spacing target CV 1",
        "Cutoff CV 2",
        "Resonance CV 2",
        "Drive CV 2",
        "Spacing CV 2",
        "Spacing target CV 2",
    ],
    outputs: &["Left", "Right", "Left + right mix"],
    lights: 0,
    origin: origin("Feline"),
};

pub struct Feline {
    filter: [OtaFilter; 2],
    prev_left_cutoff: f32,
    prev_right_cutoff: f32,
    panel_style: i64,
}

impl Default for Feline {
    fn default() -> Self {
        let mut f = Feline { filter: [OtaFilter::default(); 2], prev_left_cutoff: 10.0, prev_right_cutoff: 10.0, panel_style: 0 };
        for fl in f.filter.iter_mut() {
            fl.set_sample_rate(44100.0);
            fl.set_cutoff(10.0);
            fl.set_q(0.0);
        }
        f
    }
}

impl RackModule for Feline {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        for f in self.filter.iter_mut() {
            f.set_sample_rate(sample_rate);
        }
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let p = |i: usize| io.params[i];
        let v = |i: usize| io.inputs[i].voltage(0);
        let mut cutoff = p(CUTOFF);
        cutoff += v(IN_CV1) * p(CV1);
        cutoff += v(IN_CV2) * p(CV2);
        let mut resonance = p(RESONANCE);
        resonance += v(IN_CV1 + 1) * p(CV1 + 1);
        resonance += v(IN_CV2 + 1) * p(CV2 + 1);
        let mut spacing = p(SPACING);
        spacing += v(IN_CV1 + 3) * p(CV1 + 3) * 0.1;
        spacing += v(IN_CV2 + 3) * p(CV2 + 3) * 0.1;
        spacing = spacing.clamp(-1.0, 1.0);
        // linterp(0, -spacing, polarity)
        let mut left_cutoff = 0.0 + p(SPACING_POLARITY) * (-spacing - 0.0);
        left_cutoff += cutoff;
        let right_cutoff = cutoff + spacing;

        let mode = (p(POLES) + p(TYPE) * 2.0) as i32;
        for f in self.filter.iter_mut() {
            f.set_mode(mode);
        }
        if left_cutoff != self.prev_left_cutoff || right_cutoff != self.prev_right_cutoff {
            self.prev_left_cutoff = left_cutoff;
            self.prev_right_cutoff = right_cutoff;
            self.filter[0].set_cutoff(left_cutoff);
            self.filter[1].set_cutoff(right_cutoff);
        }
        for f in self.filter.iter_mut() {
            f.set_q(resonance);
        }

        let mut drive = v(IN_CV1 + 2) * 0.1 * p(CV1 + 2);
        drive += v(IN_CV2 + 2) * 0.1 * p(CV2 + 2);
        drive += p(DRIVE);
        drive = drive.clamp(0.0, 1.0);
        drive *= drive;
        drive = drive * 9.25 + 0.75;

        let (l_conn, r_conn) = (io.inputs[IN_L].is_connected(), io.inputs[IN_R].is_connected());
        let mut input = [v(IN_L), v(IN_R)];
        if !l_conn && r_conn {
            input[0] = v(IN_R);
        } else if l_conn && !r_conn {
            input[1] = v(IN_L);
        }
        input[0] *= drive;
        input[1] *= drive;
        let o0 = self.filter[0].process(input[0] * 0.5);
        let o1 = self.filter[1].process(input[1] * 0.5);
        io.outputs[0].set_voltage(o0 * 5.0, 0);
        io.outputs[1].set_voltage(o1 * 5.0, 0);
        io.outputs[2].set_voltage((o0 + o1) * 2.5, 0);
        for o in io.outputs.iter_mut() {
            o.set_channels(1);
        }
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.panel_style = j.get("panelStyle").and_then(|v| v.as_i64()).unwrap_or(0);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "panelStyle": self.panel_style }))
    }
}
