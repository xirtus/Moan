// SPDX-License-Identifier: GPL-3.0-or-later
//! Core logic and gate tools: ports of VCV Fundamental `Compare`, `Logic`, `Push` and `Pulses`
//! 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::dsp::{BooleanTrigger, ClockDivider, PulseGenerator, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

#[inline]
fn gate(b: bool) -> f32 {
    if b {
        10.0
    } else {
        0.0
    }
}

// ---------------------------------------------------------------- Compare
pub static COMPARE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.compare",
    name: "Core Compare",
    family: "Core",
    description: "Max/min, window clip and limit, and greater/less gates for two signals",
    tags: &["logic", "comparator", "utility", "poly"],
    hp: 6,
    params: &[ParamSpec::knob("B offset", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0)],
    inputs: &["A", "B"],
    outputs: &["Maximum", "Minimum", "Clip", "Limit", "Clip gate", "Limit gate", "A > B", "A < B"],
    lights: 8,
    origin: Origin { model: "Compare", ..FUNDAMENTAL },
};

pub struct Compare {
    light_div: ClockDivider,
}

impl Default for Compare {
    fn default() -> Self {
        Compare { light_div: ClockDivider::new(32) }
    }
}

impl RackModule for Compare {
    fn spec(&self) -> &'static ModuleSpec {
        &COMPARE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(io.inputs[1].channels()).max(1);
        let b_off = io.params[0];
        let mut any = [false; 4]; // clipped, limited, greater, less
        for c in 0..channels {
            let a = io.inputs[0].voltages[c];
            let b = io.inputs[1].voltages[c] + b_off;
            let b_abs = b.abs();
            let o = &mut io.outputs;
            o[0].voltages[c] = if a < b { b } else { a }; // std::max(a, b)
            o[1].voltages[c] = if b < a { b } else { a }; // std::min(a, b)
            let (clip, clipped) = if b_abs < a {
                (b_abs, true)
            } else if a < -b_abs {
                (-b_abs, true)
            } else {
                (a, false)
            };
            o[2].voltages[c] = clip;
            o[3].voltages[c] = a - clip;
            o[4].voltages[c] = gate(clipped);
            o[5].voltages[c] = gate(!clipped);
            o[6].voltages[c] = gate(a > b);
            o[7].voltages[c] = gate(a < b);
            any[0] |= clipped;
            any[1] |= !clipped;
            any[2] |= a > b;
            any[3] |= a < b;
        }
        for o in io.outputs.iter_mut() {
            o.set_channels(channels);
        }
        if self.light_div.process() {
            let t = args.sample_time * self.light_div.division as f32;
            for k in 0..4 {
                io.set_smooth_light(2 * k, (any[k] && channels <= 1) as u8 as f32, t);
                io.set_smooth_light(2 * k + 1, (any[k] && channels > 1) as u8 as f32, t);
            }
        }
    }
}

// ---------------------------------------------------------------- Logic
pub static LOGIC_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.logic",
    name: "Core Logic",
    family: "Core",
    description: "NOT, OR, NOR, AND, NAND, XOR and XNOR of two gates, with a push button for B",
    tags: &["logic", "gate", "poly"],
    hp: 6,
    params: &[ParamSpec::button("B")],
    inputs: &["A", "B"],
    outputs: &["NOT A", "NOT B", "OR", "NOR", "AND", "NAND", "XOR", "XNOR"],
    lights: 17,
    origin: Origin { model: "Logic", ..FUNDAMENTAL },
};

pub struct Logic {
    light_div: ClockDivider,
}

impl Default for Logic {
    fn default() -> Self {
        Logic { light_div: ClockDivider::new(32) }
    }
}

impl RackModule for Logic {
    fn spec(&self) -> &'static ModuleSpec {
        &LOGIC_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(io.inputs[1].channels()).max(1);
        let b_push = io.params[0] > 0.0;
        let mut any = [false; 8];
        for c in 0..channels {
            let a = io.inputs[0].poly_voltage(c) >= 1.0;
            let b = b_push || io.inputs[1].poly_voltage(c) >= 1.0;
            let s = [!a, !b, a || b, !(a || b), a && b, !(a && b), a != b, a == b];
            for i in 0..8 {
                io.outputs[i].voltages[c] = gate(s[i]);
                any[i] |= s[i];
            }
        }
        for o in io.outputs.iter_mut() {
            o.set_channels(channels);
        }
        if self.light_div.process() {
            let t = args.sample_time * self.light_div.division as f32;
            io.lights[0] = b_push as u8 as f32;
            for i in 0..8 {
                io.set_smooth_light(1 + 2 * i, (any[i] && channels == 1) as u8 as f32, t);
                io.set_smooth_light(2 + 2 * i, (any[i] && channels > 1) as u8 as f32, t);
            }
        }
    }
}

// ---------------------------------------------------------------- Push
pub static PUSH_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.push",
    name: "Core Push",
    family: "Core",
    description: "Big push button with hold latch: gate and trigger out",
    tags: &["utility", "gate", "trigger"],
    hp: 3,
    params: &[ParamSpec::button("Push"), ParamSpec::button("Hold")],
    inputs: &["Hold", "Push"],
    outputs: &["Trigger", "Gate"],
    lights: 2,
    origin: Origin { model: "Push", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Push {
    hold_bool: BooleanTrigger,
    hold_schmitt: SchmittTrigger,
    push_bool: BooleanTrigger,
    push_schmitt: SchmittTrigger,
    trig: PulseGenerator,
    pub hold: bool,
}

impl RackModule for Push {
    fn spec(&self) -> &'static ModuleSpec {
        &PUSH_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.hold = false;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.hold_bool.process(io.params[1] != 0.0) {
            self.hold ^= true;
        }
        if self.hold_schmitt.process_th(io.inputs[0].voltages[0], 0.1, 1.0) {
            self.hold ^= true;
        }
        let push = io.params[0] > 0.0;
        self.push_schmitt.process_th(io.inputs[1].voltages[0], 0.1, 1.0);
        let g = (push || self.push_schmitt.is_high()) ^ self.hold;
        if self.push_bool.process(g) {
            self.trig.trigger(1e-3);
        }
        io.outputs[0].voltages[0] = gate(self.trig.process(args.sample_time));
        io.outputs[1].voltages[0] = gate(g);
        io.set_smooth_light(1, self.hold as u8 as f32, args.sample_time);
        io.set_smooth_light(0, g as u8 as f32, args.sample_time);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(h) = j.get("hold").and_then(|v| v.as_bool()) {
            self.hold = h;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "hold": self.hold }))
    }
}

// ---------------------------------------------------------------- Pulses
pub static PULSES_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.pulses",
    name: "Core Pulses",
    family: "Core",
    description: "Ten push buttons, each with trigger and gate outputs",
    tags: &["utility", "gate", "trigger"],
    hp: 6,
    params: &[
        ParamSpec::button("Row 1 push"),
        ParamSpec::button("Row 2 push"),
        ParamSpec::button("Row 3 push"),
        ParamSpec::button("Row 4 push"),
        ParamSpec::button("Row 5 push"),
        ParamSpec::button("Row 6 push"),
        ParamSpec::button("Row 7 push"),
        ParamSpec::button("Row 8 push"),
        ParamSpec::button("Row 9 push"),
        ParamSpec::button("Row 10 push"),
    ],
    inputs: &[],
    outputs: &[
        "Row 1 trigger", "Row 2 trigger", "Row 3 trigger", "Row 4 trigger", "Row 5 trigger",
        "Row 6 trigger", "Row 7 trigger", "Row 8 trigger", "Row 9 trigger", "Row 10 trigger",
        "Row 1 gate", "Row 2 gate", "Row 3 gate", "Row 4 gate", "Row 5 gate",
        "Row 6 gate", "Row 7 gate", "Row 8 gate", "Row 9 gate", "Row 10 gate",
    ],
    lights: 10,
    origin: Origin { model: "Pulses", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Pulses {
    taps: [BooleanTrigger; 10],
    pulses: [PulseGenerator; 10],
}

impl RackModule for Pulses {
    fn spec(&self) -> &'static ModuleSpec {
        &PULSES_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        for i in 0..10 {
            let tap = io.params[i] > 0.0;
            if self.taps[i].process(tap) {
                self.pulses[i].trigger(1e-3);
            }
            let p = self.pulses[i].process(args.sample_time);
            io.outputs[i].voltages[0] = gate(p);
            io.outputs[10 + i].voltages[0] = gate(tap);
            io.lights[i] = tap as u8 as f32;
        }
    }
}
