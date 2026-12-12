// SPDX-License-Identifier: GPL-3.0-or-later
//! Hive Junction: follows one of four signals and jumps to another only where the two meet,
//! so switching never makes a step. Jumps are random (per-input arrival and departure odds)
//! or always; an optional mode only jumps when both signals move the same way.
//! Port of Extratone Ichneumonid.

use crate::dsp::{PulseGenerator, Random, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const ALWAYS: usize = 0;
const UUDD: usize = 1;
const PROBABILITY: usize = 2;
const SELECT: usize = 3;
const SELECTION: usize = 7;
const DEPARTURE: usize = 8;
const ARRIVAL: usize = 12;

const ENABLE_IN: usize = 0;
const SELECT_IN: usize = 4;
const INCOMING_IN: usize = 8;

const SWITCHED_OUT: usize = 0;
const TRUE_OUT: usize = 1;
const GATE_OUT: usize = 2;

const TOLERANCE: f32 = 0.01;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.hive.junction",
    name: "Hive Junction",
    family: "Hive",
    description: "Switches between four signals only where they cross, so the output never jumps",
    tags: &["switch", "random", "utility"],
    hp: 12,
    params: &[
        ParamSpec::switch("Always jump", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Only jump when moving the same way", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::knob("Probability", 0.0, 1.0, 0.1),
        ParamSpec::button("Select 1"),
        ParamSpec::button("Select 2"),
        ParamSpec::button("Select 3"),
        ParamSpec::button("Select 4"),
        ParamSpec::switch("Selection", 0.0, 3.0, 0.0, &["1", "2", "3", "4"]),
        ParamSpec::knob("Departure 1", 0.0, 1.0, 1.0),
        ParamSpec::knob("Departure 2", 0.0, 1.0, 1.0),
        ParamSpec::knob("Departure 3", 0.0, 1.0, 1.0),
        ParamSpec::knob("Departure 4", 0.0, 1.0, 1.0),
        ParamSpec::knob("Arrival 1", 0.0, 1.0, 1.0),
        ParamSpec::knob("Arrival 2", 0.0, 1.0, 1.0),
        ParamSpec::knob("Arrival 3", 0.0, 1.0, 1.0),
        ParamSpec::knob("Arrival 4", 0.0, 1.0, 1.0),
    ],
    inputs: &["Enable 1", "Enable 2", "Enable 3", "Enable 4", "Select 1", "Select 2", "Select 3", "Select 4", "Signal 1", "Signal 2", "Signal 3", "Signal 4"],
    outputs: &["Switched", "Output", "Selected 1", "Selected 2", "Selected 3", "Selected 4"],
    lights: 10,
    origin: super::origin("Ichneumonid"),
};

pub struct Ichneumonid {
    rng: Random,
    switch_pulse: PulseGenerator,
    select_triggers: [SchmittTrigger; 4],
    bans: [bool; 4],
    prevs: [f32; 4],
    uudd: bool,
    always: bool,
}

impl Default for Ichneumonid {
    fn default() -> Self {
        Ichneumonid {
            rng: Random::default(),
            switch_pulse: PulseGenerator::default(),
            select_triggers: [SchmittTrigger::default(); 4],
            bans: [false; 4],
            prevs: [0.0; 4],
            uudd: false,
            always: false,
        }
    }
}

fn in_range(x: f32, y: f32, tol: f64) -> bool {
    ((x - y).abs() as f64) <= tol
}

impl Ichneumonid {
    fn jumpable(&self, io: &ModuleIo, from: usize, to: usize) -> bool {
        let fv = io.inputs[INCOMING_IN + from].voltage(0);
        let tv = io.inputs[INCOMING_IN + to].voltage(0);
        if !in_range(tv, fv, TOLERANCE as f64) {
            return false;
        }
        if self.uudd && (tv > self.prevs[to]) != (fv > self.prevs[from]) {
            return false;
        }
        true
    }

    fn test(&mut self, io: &ModuleIo, from: usize, to: usize) -> bool {
        if self.always {
            return true;
        }
        let p = io.params[PROBABILITY] * io.params[ARRIVAL + to] * io.params[DEPARTURE + from];
        (self.rng.uniform() as f64) < p as f64
    }
}

impl RackModule for Ichneumonid {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        for k in 0..4 {
            let on = k as f32 == io.params[SELECTION];
            io.lights[6 + k] = if on { 1.0 } else { 0.0 };
            io.outputs[GATE_OUT + k].set_voltage(if on { 10.0 } else { 0.0 }, 0);
            if self.select_triggers[k].process(io.params[SELECT + k] + io.inputs[SELECT_IN + k].voltage(0)) {
                io.params[SELECTION] = k as f32;
            }
        }
        self.always = io.params[ALWAYS] > 0.0;
        self.uudd = io.params[UUDD] > 0.0;
        // Upstream indexes the inputs with whatever the stored selection is; kept in range here.
        let selection = (io.params[SELECTION] as i32).clamp(0, 3) as usize;
        let current = io.inputs[INCOMING_IN + selection].voltage(0);

        let mut enabled = [false; 4];
        for k in 0..4 {
            let en = &io.inputs[ENABLE_IN + k];
            enabled[k] = io.inputs[INCOMING_IN + k].is_connected() && (en.voltage(0) >= 5.0 || !en.is_connected());
            io.lights[2 + k] = if enabled[k] { 1.0 } else { 0.0 };
        }
        io.outputs[TRUE_OUT].set_voltage(current, 0);

        for j in 0..4 {
            let k = (j + selection) % 4;
            if k == selection {
                continue;
            }
            let other = io.inputs[INCOMING_IN + k].voltage(0);
            if !in_range(other, current, TOLERANCE as f64 * 1.1) && self.bans[k] {
                self.bans[k] = false;
            }
            if self.jumpable(io, selection, k) && !self.bans[k] && enabled[k] {
                if self.test(io, selection, k) {
                    self.switch_pulse.trigger(1e-3);
                    io.params[SELECTION] = k as f32;
                    self.bans[selection] = true;
                } else {
                    self.bans[k] = true;
                }
            }
        }
        io.lights[1] = if self.uudd { 1.0 } else { 0.0 };
        io.lights[0] = if self.always { 1.0 } else { 0.0 };
        let pulse = self.switch_pulse.process(args.sample_time);
        io.outputs[SWITCHED_OUT].set_voltage(if pulse { 10.0 } else { 0.0 }, 0);
        for k in 0..4 {
            self.prevs[k] = io.inputs[INCOMING_IN + k].voltage(0);
        }
    }
}
