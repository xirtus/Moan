// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Fork: port of VCV AudibleInstruments `Branches` (GPL-3.0-or-later, (C) 2016-2023 VCV),
//! after the Mutable Instruments Branches Bernoulli gate. Two channels; each rising gate is
//! routed to A or B by a weighted coin toss (latch or toggle mode). Polyphonic.

use crate::dsp::{BooleanTrigger, Random};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.fork",
    name: "Lumen Fork",
    family: "Lumen",
    description: "Dual Bernoulli gate: each trigger goes to A or B by a weighted coin toss",
    tags: &["random", "logic", "dual", "polyphonic"],
    hp: 6,
    params: &[
        ParamSpec::knob("Channel 1 probability", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Channel 2 probability", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::button("Channel 1 mode"),
        ParamSpec::button("Channel 2 mode"),
    ],
    inputs: &["Channel 1", "Channel 2", "Channel 1 probability", "Channel 2 probability"],
    outputs: &["Channel 1 A", "Channel 2 A", "Channel 1 B", "Channel 2 B"],
    lights: 4,
    origin: Origin { model: "Branches", ..super::origin("") },
};

#[derive(Default)]
pub struct Branches {
    gate_triggers: [[BooleanTrigger; 16]; 2],
    mode_triggers: [BooleanTrigger; 2],
    /// false = latch, true = toggle.
    pub modes: [bool; 2],
    outcomes: [[bool; 16]; 2],
    rng: Random,
}

impl RackModule for Branches {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.modes = [false; 2];
        self.outcomes = [[false; 16]; 2];
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "modes": [self.modes[0], self.modes[1]] }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(a) = j.get("modes").and_then(|v| v.as_array()) {
            for i in 0..2 {
                if let Some(m) = a.get(i) {
                    // jansson json_boolean_value: true only for `true`.
                    self.modes[i] = m.as_bool() == Some(true);
                }
            }
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        for i in 0..2 {
            // 2nd input is normalled to the 1st.
            let inp = if i == 1 && !io.inputs[1].is_connected() { 0 } else { i };
            let channels = io.inputs[inp].channels().max(1);
            if self.mode_triggers[i].process(io.params[2 + i] > 0.0) {
                self.modes[i] ^= true;
            }
            let mut light_a = false;
            let mut light_b = false;
            for c in 0..channels {
                let gate = io.inputs[inp].voltage(c) >= 2.0;
                if self.gate_triggers[i][c].process(gate) {
                    let threshold = io.params[i] + io.inputs[2 + i].poly_voltage(c) / 10.0;
                    let toss = self.rng.uniform() < threshold;
                    if !self.modes[i] {
                        self.outcomes[i][c] = toss;
                    } else if toss {
                        self.outcomes[i][c] ^= true;
                    }
                }
                let held = self.modes[i] || gate;
                let gate_a = !self.outcomes[i][c] && held;
                let gate_b = self.outcomes[i][c] && held;
                light_a |= gate_a;
                light_b |= gate_b;
                io.outputs[i].set_voltage(if gate_a { 10.0 } else { 0.0 }, c);
                io.outputs[2 + i].set_voltage(if gate_b { 10.0 } else { 0.0 }, c);
            }
            io.outputs[i].set_channels(channels);
            io.outputs[2 + i].set_channels(channels);
            io.set_smooth_light(i * 2 + 1, light_a as u8 as f32, args.sample_time);
            io.set_smooth_light(i * 2, light_b as u8 as f32, args.sample_time);
        }
    }
}
