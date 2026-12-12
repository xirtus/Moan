// SPDX-License-Identifier: GPL-3.0-or-later
//! Pasture Chance Sequencer: 8-step, 3-row CV sequencer whose row values also set the odds
//! of each row's own gate firing (with a shaped random distribution). Port of Good Sheperd
//! SEQ3st.

use crate::dsp::{powf_std, Random, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const CLOCK: usize = 0;
const RUN: usize = 1;
const RESET: usize = 2;
const STEPS: usize = 3;
const ROW1: usize = 4;
const GATE: usize = 28;
const SHAPE: usize = 36;

const CLOCK_IN: usize = 0;
const EXT_CLOCK_IN: usize = 1;
const RESET_IN: usize = 2;
const STEPS_IN: usize = 3;
const SHAPE_IN: usize = 4;

const GATES_OUT: usize = 0;
const ROW_OUT: usize = 1;
const GATE_ROW_OUT: usize = 4;
const GATE_OUT: usize = 7;

const fn params() -> [ParamSpec; 37] {
    let mut a = [ParamSpec::button(""); 37];
    a[CLOCK] = ParamSpec::knob("Clock", -2.0, 6.0, 2.0);
    a[RUN] = ParamSpec::button("Run");
    a[RESET] = ParamSpec::button("Reset");
    a[STEPS] = ParamSpec::knob("Steps", 1.0, 8.0, 8.0).snapped();
    let mut k = 0;
    while k < 8 {
        a[ROW1 + k] = ParamSpec::knob("Row 1 value", 0.0, 10.0, 0.0);
        a[ROW1 + 8 + k] = ParamSpec::knob("Row 2 value", 0.0, 10.0, 0.0);
        a[ROW1 + 16 + k] = ParamSpec::knob("Row 3 value", 0.0, 10.0, 0.0);
        a[GATE + k] = ParamSpec::button("Gate");
        k += 1;
    }
    a[SHAPE] = ParamSpec::knob("Shape", -5.0, 5.0, 0.0);
    a
}

const fn outputs() -> [&'static str; 15] {
    let mut a = [""; 15];
    a[0] = "Gates";
    a[1] = "Row 1";
    a[2] = "Row 2";
    a[3] = "Row 3";
    a[4] = "Row 1 chance gate";
    a[5] = "Row 2 chance gate";
    a[6] = "Row 3 chance gate";
    let names = ["Gate 1", "Gate 2", "Gate 3", "Gate 4", "Gate 5", "Gate 6", "Gate 7", "Gate 8"];
    let mut k = 0;
    while k < 8 {
        a[7 + k] = names[k];
        k += 1;
    }
    a
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.pasture.chance_sequencer",
    name: "Pasture Chance Sequencer",
    family: "Pasture",
    description: "8-step 3-row sequencer; each row's level is also the chance its own gate fires",
    tags: &["sequencer", "random"],
    hp: 22,
    params: &params(),
    inputs: &["Clock rate", "External clock", "Reset", "Steps", "Shape"],
    outputs: &outputs(),
    lights: 17,
    origin: super::origin("SEQ3st"),
};

pub struct Seq3st {
    rng: Random,
    pub running: bool,
    clock_trigger: SchmittTrigger,
    running_trigger: SchmittTrigger,
    reset_trigger: SchmittTrigger,
    gate_triggers: [SchmittTrigger; 8],
    phase: f32,
    pub index: usize,
    pub gates: [bool; 8],
    row_open: [bool; 3],
}

impl Default for Seq3st {
    fn default() -> Self {
        Seq3st {
            rng: Random::default(),
            running: true,
            clock_trigger: SchmittTrigger::default(),
            running_trigger: SchmittTrigger::default(),
            reset_trigger: SchmittTrigger::default(),
            gate_triggers: [SchmittTrigger::default(); 8],
            phase: 0.0,
            index: 0,
            gates: [true; 8],
            row_open: [false; 3],
        }
    }
}

impl Seq3st {
    fn set_index(&mut self, io: &ModuleIo, index: usize) {
        let n = libm::roundf(io.params[STEPS] + io.inputs[STEPS_IN].voltage(0)).clamp(1.0, 8.0) as usize;
        self.phase = 0.0;
        self.index = if index >= n { 0 } else { index };
    }

    fn shaped_random(&mut self, shape_value: f32) -> f32 {
        let shape = libm::roundf(shape_value).clamp(-5.0, 5.0) * 0.2 * 0.99;
        let s = shape as f64;
        let pa = ((4.0 * s) / ((1.0 - s) * (1.0 + s))) as f32;
        let pb = ((1.0 - s) / (1.0 + s)) as f32;
        let raw = self.rng.uniform() * 2.0 - 1.0;
        let shaped = raw * (pa + pb) / ((raw.abs() * pa) + pb);
        (shaped + 1.0) * 5.0
    }

    fn step(&mut self, io: &ModuleIo, shape_value: f32, rows: &mut [bool; 3]) {
        self.set_index(io, self.index + 1);
        for r in 0..3 {
            if io.params[ROW1 + 8 * r + self.index] >= self.shaped_random(shape_value) {
                rows[r] = true;
            }
        }
    }
}

impl RackModule for Seq3st {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.running_trigger.process(io.params[RUN]) {
            self.running = !self.running;
        }
        let mut gate_in = false;
        let mut rows = self.row_open;
        if self.running {
            let shape_value = io.params[SHAPE] + io.inputs[SHAPE_IN].voltage(0);
            if io.inputs[EXT_CLOCK_IN].is_connected() {
                if self.clock_trigger.process(io.inputs[EXT_CLOCK_IN].voltage(0)) {
                    self.step(io, shape_value, &mut rows);
                }
                gate_in = self.clock_trigger.is_high();
            } else {
                let rate = powf_std(2.0, io.params[CLOCK] + io.inputs[CLOCK_IN].voltage(0));
                self.phase += rate * args.sample_time;
                if self.phase >= 1.0 {
                    self.step(io, shape_value, &mut rows);
                }
                gate_in = self.phase < 0.5;
            }
        }
        if !gate_in {
            rows = [false; 3];
        }
        self.row_open = rows;

        if self.reset_trigger.process(io.params[RESET] + io.inputs[RESET_IN].voltage(0)) {
            self.set_index(io, 0);
        }
        let dt = args.sample_time;
        for k in 0..8 {
            if self.gate_triggers[k].process(io.params[GATE + k]) {
                self.gates[k] = !self.gates[k];
            }
            let here = gate_in && k == self.index;
            let on = self.running && here && self.gates[k];
            io.outputs[GATE_OUT + k].set_voltage(if on { 10.0 } else { 0.0 }, 0);
            let b = if here { if self.gates[k] { 1.0 } else { 0.33 } } else if self.gates[k] { 0.66 } else { 0.0 };
            io.set_smooth_light(9 + k, b, dt);
        }
        for r in 0..3 {
            let v = io.params[ROW1 + 8 * r + self.index];
            io.outputs[ROW_OUT + r].set_voltage(v, 0);
            io.lights[6 + r] = v / 10.0;
            let g = if rows[r] { 10.0 } else { 0.0 };
            io.outputs[GATE_ROW_OUT + r].set_voltage(g, 0);
            io.lights[3 + r] = g / 10.0;
        }
        io.outputs[GATES_OUT].set_voltage(if gate_in && self.gates[self.index] { 10.0 } else { 0.0 }, 0);
        io.lights[0] = if self.running { 1.0 } else { 0.0 };
        io.set_smooth_light(1, if self.reset_trigger.is_high() { 1.0 } else { 0.0 }, dt);
        io.set_smooth_light(2, if gate_in { 1.0 } else { 0.0 }, dt);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.gates = [true; 8];
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let gates: alloc::vec::Vec<i64> = self.gates.iter().map(|&g| g as i64).collect();
        Some(serde_json::json!({ "running": self.running, "gates": gates }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("running") {
            self.running = v.as_bool() == Some(true);
        }
        if let Some(g) = j.get("gates") {
            for k in 0..8 {
                if let Some(v) = g.get(k) {
                    self.gates[k] = v.as_i64().unwrap_or(0) != 0;
                }
            }
        }
    }
}
