// SPDX-License-Identifier: GPL-3.0-or-later
//! Lattice Grid Sequencer: port of JW-Modules `GridSeq`. A 4x4 grid of notes, gates and
//! probabilities walked by right/left/down/up/random/repeat triggers, with snake and
//! diagonal pattern modes, scale quantizing and a transposed (YX) second output.

use super::{closest_voltage_in_scale, origin, NOTE_NAMES, SCALE_NAMES};
use crate::dsp::{PulseGenerator, Random, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const RUN: usize = 0;
const RESET: usize = 2;
const CELL_NOTE: usize = 3;
const CELL_GATE: usize = 19;
const RND_NOTES: usize = 35;
const ROOT_NOTE: usize = 36;
const SCALE: usize = 37;
const RND_GATES: usize = 38;
const RIGHT_BTN: usize = 39;
const VOLT_MAX: usize = 45;
const OCTAVE: usize = 46;
const CELL_PROB: usize = 47;
const RND_PROBS: usize = 63;

const IN_RESET: usize = 2;
const IN_RIGHT: usize = 3;
const IN_REPEAT: usize = 7;
const IN_RND_DIR: usize = 8;
const IN_RND_NOTES: usize = 9;
const IN_RND_GATES: usize = 10;
const IN_VOLT_MAX: usize = 11;
const IN_ROOT: usize = 12;
const IN_SCALE: usize = 13;
const IN_OCTAVE: usize = 14;
const IN_RND_PROBS: usize = 15;

const L_RUNNING: usize = 0;
const L_RESET: usize = 1;
const L_GATES: usize = 2;
const L_STEPS: usize = 18;

macro_rules! cells {
    ($name:literal, $min:expr, $max:expr, $def:expr) => {
        [
            ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def),
            ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def),
            ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def),
            ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def), ParamSpec::knob($name, $min, $max, $def),
        ]
    };
}

const fn params() -> [ParamSpec; 64] {
    let mut p = [ParamSpec::button(""); 64];
    p[RUN] = ParamSpec::button("Run");
    p[1] = ParamSpec::button("");
    p[RESET] = ParamSpec::button("Reset");
    let notes: [ParamSpec; 16] = cells!("Voltage", 0.0, 10.0, 3.0);
    let probs: [ParamSpec; 16] = cells!("Probability", 0.0, 1.0, 1.0);
    let mut i = 0;
    while i < 16 {
        p[CELL_NOTE + i] = notes[i];
        p[CELL_GATE + i] = ParamSpec::button("Gate");
        p[CELL_PROB + i] = probs[i];
        i += 1;
    }
    p[RND_NOTES] = ParamSpec::button("Random notes");
    p[ROOT_NOTE] = ParamSpec::switch("Root note", 0.0, 11.0, 0.0, &NOTE_NAMES);
    p[SCALE] = ParamSpec::switch("Scale", 0.0, 17.0, 11.0, &SCALE_NAMES);
    p[RND_GATES] = ParamSpec::button("Random gates");
    p[RIGHT_BTN] = ParamSpec::button("Move right");
    p[RIGHT_BTN + 1] = ParamSpec::button("Move left");
    p[RIGHT_BTN + 2] = ParamSpec::button("Move down");
    p[RIGHT_BTN + 3] = ParamSpec::button("Move up");
    p[RIGHT_BTN + 4] = ParamSpec::button("Move random");
    p[RIGHT_BTN + 5] = ParamSpec::button("Repeat");
    p[VOLT_MAX] = ParamSpec::knob("Range", 0.0, 10.0, 2.0).snapped();
    p[OCTAVE] = ParamSpec::knob("Octave", -5.0, 7.0, -1.0).snapped();
    p[RND_PROBS] = ParamSpec::button("Random probabilities");
    p
}

static PARAMS: [ParamSpec; 64] = params();

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lattice.grid_sequencer",
    name: "Lattice Grid Sequencer",
    family: "Lattice",
    description: "4x4 note grid walked by direction triggers, with probabilities, snake patterns and scale quantizing",
    tags: &["sequencer", "quantizer", "random"],
    hp: 20,
    params: &PARAMS,
    inputs: &[
        "", "", "Reset", "Right", "Left", "Down", "Up", "Repeat", "Random", "Random notes", "Random gates", "Range",
        "Root note", "Scale", "Octave", "Random probabilities",
    ],
    outputs: &["Gate", "V/Oct", "Gate of YX", "V/Oct of YX"],
    lights: 34,
    origin: Origin { model: "GridSeq", ..origin("") },
};

pub const TRIGGER: i64 = 0;
pub const RETRIGGER: i64 = 1;
pub const CONTINUOUS: i64 = 2;
pub const ROW_MAJOR: i64 = 0;
pub const COL_MAJOR: i64 = 1;
pub const SNAKE_ROWS: i64 = 2;
pub const SNAKE_COLS: i64 = 3;
pub const SNAKE_DIAG_DR: i64 = 4;
pub const SNAKE_DIAG_UR: i64 = 5;
pub const ROW_WRAP_STAY: i64 = 6;

pub struct GridSeq {
    move_triggers: [SchmittTrigger; 6],
    running_trigger: SchmittTrigger,
    reset_trigger: SchmittTrigger,
    rnd_notes_trigger: SchmittTrigger,
    rnd_gates_trigger: SchmittTrigger,
    rnd_probs_trigger: SchmittTrigger,
    gate_triggers: [SchmittTrigger; 16],
    index: usize,
    index_yx: usize,
    pos_x: i32,
    pos_y: i32,
    pub gate_state: [bool; 16],
    pub running: bool,
    pub ignore_gate_on_pitch_out: bool,
    reset_mode: bool,
    rnd_at_step: f32,
    snake_right: bool,
    snake_down: bool,
    pub gate_mode: i64,
    pub pattern_mode: i64,
    gate_pulse: PulseGenerator,
    pub gate_pulse_len: f32,
    rng: Random,
}

impl Default for GridSeq {
    fn default() -> Self {
        let mut rng = Random::default();
        let rnd_at_step = rng.uniform();
        GridSeq {
            move_triggers: Default::default(),
            running_trigger: SchmittTrigger::default(),
            reset_trigger: SchmittTrigger::default(),
            rnd_notes_trigger: SchmittTrigger::default(),
            rnd_gates_trigger: SchmittTrigger::default(),
            rnd_probs_trigger: SchmittTrigger::default(),
            gate_triggers: Default::default(),
            index: 0,
            index_yx: 0,
            pos_x: 0,
            pos_y: 0,
            gate_state: [true; 16],
            running: true,
            ignore_gate_on_pitch_out: false,
            reset_mode: false,
            rnd_at_step,
            snake_right: true,
            snake_down: true,
            gate_mode: TRIGGER,
            pattern_mode: ROW_WRAP_STAY,
            gate_pulse: PulseGenerator::default(),
            gate_pulse_len: 0.005,
            rng,
        }
    }
}

impl GridSeq {
    fn move_right(&mut self) {
        match self.pattern_mode {
            SNAKE_ROWS => {
                if self.snake_right {
                    if self.pos_x == 3 {
                        self.snake_right = false;
                        self.pos_y = (self.pos_y + 1) % 4;
                    } else {
                        self.pos_x += 1;
                    }
                } else if self.pos_x == 0 {
                    self.snake_right = true;
                    self.pos_y = (self.pos_y + 1) % 4;
                } else {
                    self.pos_x -= 1;
                }
            }
            SNAKE_DIAG_DR | SNAKE_DIAG_UR => {
                let dx = if self.snake_right { 1 } else { -1 };
                let dy = if self.snake_down == (self.pattern_mode == SNAKE_DIAG_DR) { 1 } else { -1 };
                let mut nx = self.pos_x + dx;
                let mut ny = self.pos_y + dy;
                if !(0..=3).contains(&nx) {
                    self.snake_right = !self.snake_right;
                    nx = nx.clamp(0, 3);
                }
                if !(0..=3).contains(&ny) {
                    self.snake_down = !self.snake_down;
                    ny = ny.clamp(0, 3);
                }
                self.pos_x = nx;
                self.pos_y = ny;
            }
            _ => {
                self.pos_x = (self.pos_x + 1) % 4;
                if self.pattern_mode == ROW_MAJOR && self.pos_x == 0 {
                    self.pos_y = (self.pos_y + 1) % 4;
                }
            }
        }
    }
    fn move_left(&mut self) {
        match self.pattern_mode {
            SNAKE_ROWS => self.move_right(),
            SNAKE_DIAG_DR | SNAKE_DIAG_UR => {
                self.snake_right = !self.snake_right;
                self.move_right();
            }
            _ => {
                self.pos_x = (self.pos_x + 3) % 4;
                if self.pattern_mode == ROW_MAJOR && self.pos_x == 3 {
                    self.pos_y = (self.pos_y + 3) % 4;
                }
            }
        }
    }
    fn move_down(&mut self) {
        match self.pattern_mode {
            SNAKE_COLS => {
                if self.snake_down {
                    if self.pos_y == 3 {
                        self.snake_down = false;
                        self.pos_x = (self.pos_x + 1) % 4;
                    } else {
                        self.pos_y += 1;
                    }
                } else if self.pos_y == 0 {
                    self.snake_down = true;
                    self.pos_x = (self.pos_x + 1) % 4;
                } else {
                    self.pos_y -= 1;
                }
            }
            SNAKE_DIAG_DR | SNAKE_DIAG_UR => self.move_right(),
            _ => {
                self.pos_y = (self.pos_y + 1) % 4;
                if self.pattern_mode == COL_MAJOR && self.pos_y == 0 {
                    self.pos_x = (self.pos_x + 1) % 4;
                }
            }
        }
    }
    fn move_up(&mut self) {
        match self.pattern_mode {
            SNAKE_COLS => self.move_down(),
            SNAKE_DIAG_DR | SNAKE_DIAG_UR => {
                self.snake_down = !self.snake_down;
                self.move_right();
            }
            _ => {
                self.pos_y = (self.pos_y + 3) % 4;
                if self.pattern_mode == COL_MAJOR && self.pos_y == 3 {
                    self.pos_x = (self.pos_x + 3) % 4;
                }
            }
        }
    }
    fn quantize(io: &ModuleIo, volts_in: f32) -> f32 {
        let oct_in = if io.inputs[IN_OCTAVE].is_connected() { io.inputs[IN_OCTAVE].voltage(0) as i32 } else { 0 };
        let octave = ((io.params[OCTAVE] + oct_in as f32) as i32).clamp(-5, 7);
        let rescale = |x: f32, y1: f32| 0.0 + (x - 0.0) / (10.0 - 0.0) * (y1 - 0.0);
        let root_in = if io.inputs[IN_ROOT].is_connected() { rescale(io.inputs[IN_ROOT].voltage(0), 11.0) as i32 } else { 0 };
        let root = ((io.params[ROOT_NOTE] + root_in as f32) as i32).clamp(0, 11);
        let scale_in = if io.inputs[IN_SCALE].is_connected() { rescale(io.inputs[IN_SCALE].voltage(0), 17.0) as i32 } else { 0 };
        let scale = ((io.params[SCALE] + scale_in as f32) as i32).clamp(0, 17);
        let total_max = (io.params[VOLT_MAX] + io.inputs[IN_VOLT_MAX].voltage(0)).max(0.0).min(10.0);
        let scaled = rescale(volts_in, total_max);
        closest_voltage_in_scale(octave as f32 + scaled, root, scale)
    }
}

impl RackModule for GridSeq {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.gate_state = [true; 16];
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let gates: alloc::vec::Vec<i64> = self.gate_state.iter().map(|&g| g as i64).collect();
        Some(serde_json::json!({
            "running": self.running,
            "ignoreGateOnPitchOut": self.ignore_gate_on_pitch_out,
            "gates": gates,
            "gateMode": self.gate_mode,
            "gatePulseLenSec": self.gate_pulse_len,
            "patternMode": self.pattern_mode,
        }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("running") {
            self.running = v.as_bool() == Some(true);
        }
        if let Some(v) = j.get("ignoreGateOnPitchOut") {
            self.ignore_gate_on_pitch_out = v.as_bool() == Some(true);
        }
        if let Some(g) = j.get("gates").and_then(|g| g.as_array()) {
            for i in 0..16 {
                if let Some(v) = g.get(i) {
                    self.gate_state[i] = v.as_i64().unwrap_or(0) != 0;
                }
            }
        }
        if let Some(v) = j.get("gateMode") {
            self.gate_mode = v.as_i64().unwrap_or(0);
        }
        if let Some(v) = j.get("gatePulseLenSec") {
            self.gate_pulse_len = (v.as_f64().unwrap_or(0.0) as f32).max(0.001).min(10.0);
        }
        if let Some(v) = j.get("patternMode") {
            self.pattern_mode = v.as_i64().unwrap_or(0);
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let light_lambda: f32 = 0.10;
        if self.running_trigger.process(io.params[RUN]) {
            self.running = !self.running;
        }
        io.lights[L_RUNNING] = if self.running { 1.0 } else { 0.0 };
        let mut next = false;
        if self.reset_trigger.process(io.params[RESET] + io.inputs[IN_RESET].voltage(0)) {
            self.reset_mode = true;
        }
        if self.running {
            if self.rnd_notes_trigger.process(io.inputs[IN_RND_NOTES].voltage(0) + io.params[RND_NOTES]) {
                for i in 0..16 {
                    io.params[CELL_NOTE + i] = self.rng.uniform() * 10.0;
                }
                io.params[RND_NOTES] = 0.0;
            }
            if self.rnd_gates_trigger.process(io.inputs[IN_RND_GATES].voltage(0) + io.params[RND_GATES]) {
                for i in 0..16 {
                    self.gate_state[i] = self.rng.uniform() > 0.50;
                }
                io.params[RND_GATES] = 0.0;
            }
            if self.rnd_probs_trigger.process(io.inputs[IN_RND_PROBS].voltage(0) + io.params[RND_PROBS]) {
                for i in 0..16 {
                    io.params[CELL_PROB + i] = self.rng.uniform();
                }
                io.params[RND_PROBS] = 0.0;
            }
            // repeat (input 7, button 44)
            if self.move_triggers[5].process(io.inputs[IN_REPEAT].voltage(0) + io.params[RIGHT_BTN + 5]) {
                next = true;
            }
            // random (input 8, button 43)
            if self.move_triggers[4].process(io.inputs[IN_RND_DIR].voltage(0) + io.params[RIGHT_BTN + 4]) {
                next = true;
                match (4.0 * self.rng.uniform()) as i32 {
                    0 => self.move_right(),
                    1 => self.move_left(),
                    2 => self.move_down(),
                    3 => self.move_up(),
                    _ => {}
                }
            }
            for d in 0..4 {
                if self.move_triggers[d].process(io.inputs[IN_RIGHT + d].voltage(0) + io.params[RIGHT_BTN + d]) {
                    next = true;
                    match d {
                        0 => self.move_right(),
                        1 => self.move_left(),
                        2 => self.move_down(),
                        _ => self.move_up(),
                    }
                }
            }
        }
        if next {
            if self.reset_mode {
                self.reset_mode = false;
                self.pos_x = 0;
                self.pos_y = 0;
                self.index = 0;
                self.index_yx = 0;
                io.lights[L_RESET] = 1.0;
            }
            self.rnd_at_step = self.rng.uniform();
            self.index = (self.pos_x + self.pos_y * 4) as usize;
            self.index_yx = (self.pos_y + self.pos_x * 4) as usize;
            io.lights[L_STEPS + self.index] = 1.0;
            self.gate_pulse.trigger(self.gate_pulse_len);
        }
        let sr = args.sample_rate;
        io.lights[L_RESET] -= io.lights[L_RESET] / light_lambda / sr;
        let pulse = self.gate_pulse.process((1.0 / sr as f64) as f32);
        for i in 0..16 {
            if self.gate_triggers[i].process(io.params[CELL_GATE + i]) {
                self.gate_state[i] = !self.gate_state[i];
            }
            if io.lights[L_STEPS + i] > 0.0 {
                io.lights[L_STEPS + i] -= io.lights[L_STEPS + i] / light_lambda / sr;
            }
            io.lights[L_GATES + i] = if self.gate_state[i] { io.params[CELL_PROB + i] } else { io.lights[L_STEPS + i] };
        }
        let gate_mode = self.gate_mode;
        let shape = |on: bool| -> bool {
            if gate_mode == TRIGGER {
                on && pulse
            } else if gate_mode == RETRIGGER {
                on && !pulse
            } else {
                on
            }
        };
        for (idx, gate_out, cv_out) in [(self.index, 0usize, 1usize), (self.index_yx, 2, 3)] {
            let prob = io.params[CELL_PROB + idx] > self.rnd_at_step;
            let on = shape(self.running && self.gate_state[idx] && prob);
            if on || self.ignore_gate_on_pitch_out {
                let v = Self::quantize(io, io.params[CELL_NOTE + idx]);
                io.outputs[cv_out].set_voltage(v, 0);
            }
            io.outputs[gate_out].set_voltage(if on { 10.0 } else { 0.0 }, 0);
        }
    }
}
