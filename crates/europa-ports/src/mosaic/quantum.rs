// SPDX-License-Identifier: GPL-3.0-or-later
//! Mosaic Quantizer: port of ML_modules `Quantum` (BSD-3-Clause, (c) 2017 Martin Lueders).
//! Twelve-note scale quantizer with transpose, note-set/toggle inputs (polyphonic chord input
//! can hold notes while gates are high), five snapping modes, trigger and gate outputs.
//!
//! The polyphonic note input can index past the scale upstream when the transpose is large;
//! here such notes wrap into the octave.

use super::origin;
use crate::dsp::{PulseGenerator, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.mosaic.quantizer",
    name: "Mosaic Quantizer",
    family: "Mosaic",
    description: "Twelve-note scale quantizer with transpose, chord-driven scale input, trigger and gate outputs",
    tags: &["quantizer", "polyphonic"],
    hp: 8,
    params: &[
        ParamSpec::button(NOTE_NAMES[0]), ParamSpec::button(NOTE_NAMES[1]), ParamSpec::button(NOTE_NAMES[2]),
        ParamSpec::button(NOTE_NAMES[3]), ParamSpec::button(NOTE_NAMES[4]), ParamSpec::button(NOTE_NAMES[5]),
        ParamSpec::button(NOTE_NAMES[6]), ParamSpec::button(NOTE_NAMES[7]), ParamSpec::button(NOTE_NAMES[8]),
        ParamSpec::button(NOTE_NAMES[9]), ParamSpec::button(NOTE_NAMES[10]), ParamSpec::button(NOTE_NAMES[11]),
    ],
    inputs: &["Pitch", "Transpose", "Note pitch", "Note toggle", "Reset"],
    outputs: &["Quantized pitch", "Trigger", "Gate"],
    lights: 12,
    origin: Origin { model: "Quantum", ..origin("") },
};

pub const LAST: i64 = 0;
pub const CLOSEST_UP: i64 = 1;
pub const CLOSEST_DOWN: i64 = 2;
pub const UP: i64 = 3;
pub const DOWN: i64 = 4;

#[derive(Clone, Copy, Default)]
struct MyTrigger {
    high: bool,
    up: bool,
    down: bool,
}

impl MyTrigger {
    fn process(&mut self, x: f32) -> bool {
        if x > 1.0 {
            self.up = !self.high;
            self.high = true;
            self.down = false;
        } else {
            self.down = self.high;
            self.high = false;
            self.up = false;
        }
        self.up
    }
}

pub struct Quantum {
    /// Snap mode: LAST, CLOSEST_UP, CLOSEST_DOWN, UP, DOWN (menu option).
    pub mode: i64,
    /// Transpose also shifts the note-set input (menu option, default on).
    pub transpose_select: bool,
    /// Polyphonic note input holds notes while their gates are high (menu option).
    pub toggle_mode: bool,
    /// The scale.
    pub semi_state: [bool; 12],
    pulse: [PulseGenerator; 16],
    last_octave: [i32; 16],
    last_semi: [i32; 16],
    note_memory: [i32; 16],
    semi_count: [i32; 12],
    semi_triggers: [SchmittTrigger; 12],
    reset_trigger: SchmittTrigger,
    set_trigger: [MyTrigger; 16],
}

impl Default for Quantum {
    fn default() -> Self {
        Quantum {
            mode: CLOSEST_UP,
            transpose_select: true,
            toggle_mode: false,
            semi_state: [false; 12],
            pulse: [PulseGenerator::default(); 16],
            last_octave: [0; 16],
            last_semi: [0; 16],
            note_memory: [0; 16],
            semi_count: [0; 12],
            semi_triggers: Default::default(),
            reset_trigger: SchmittTrigger::default(),
            set_trigger: [MyTrigger::default(); 16],
        }
    }
}

#[inline]
fn modulo(a: i32, b: i32) -> i32 {
    let r = a % b;
    if r < 0 { r + b } else { r }
}

#[inline]
fn round_i(x: f32) -> i32 {
    libm::roundf(x) as i32
}

impl Quantum {
    fn reset(&mut self) {
        self.semi_state = [false; 12];
        self.semi_count = [0; 12];
        self.mode = CLOSEST_UP;
        self.last_octave = [0; 16];
        self.last_semi = [0; 16];
        self.note_memory = [0; 16];
    }
}

impl RackModule for Quantum {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset();
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let scale: alloc::vec::Vec<i64> = self.semi_state.iter().map(|&s| s as i64).collect();
        Some(serde_json::json!({
            "scale": scale,
            "mode": self.mode,
            "transpose_select": self.transpose_select as i64,
            "toggle_mode": self.toggle_mode as i64,
        }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let scale = j.get("scale").and_then(|s| s.as_array());
        for i in 0..12 {
            self.semi_state[i] = scale.and_then(|s| s.get(i)).and_then(|v| v.as_i64()).unwrap_or(0) != 0;
        }
        if let Some(v) = j.get("mode") {
            self.mode = v.as_i64().unwrap_or(0);
        }
        if let Some(v) = j.get("transpose_select") {
            self.transpose_select = v.as_i64().unwrap_or(0) != 0;
        }
        if let Some(v) = j.get("toggle_mode") {
            self.toggle_mode = v.as_i64().unwrap_or(0) != 0;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels();
        for o in 0..3 {
            io.outputs[o].set_channels(channels);
        }
        for i in 0..12 {
            if self.semi_triggers[i].process(io.params[i]) {
                self.semi_state[i] = !self.semi_state[i];
            }
            io.lights[i] = if self.semi_state[i] { 1.0 } else { 0.0 };
        }
        if io.inputs[4].is_connected() && self.reset_trigger.process(io.inputs[4].voltage(0)) {
            self.reset();
        }
        let t = if io.inputs[1].is_connected() { io.inputs[1].voltage(0) } else { 0.0 };
        let semi_t = round_i(12.0 * t);
        let shift = if self.transpose_select { semi_t } else { 0 };
        if io.inputs[3].is_connected() {
            let set_channels = io.inputs[3].channels();
            let note = |io: &ModuleIo, c: usize| -> f32 {
                let p = &io.inputs[2];
                if !p.is_connected() {
                    0.0
                } else if p.channels == 1 {
                    p.voltages[0]
                } else {
                    p.voltages[c]
                }
            };
            if set_channels == 1 {
                if self.set_trigger[0].process(io.inputs[3].voltage(0)) {
                    let n = note(io, 0);
                    let semi_n = modulo(round_i(12.0 * (n - 1.0 * libm::roundf(n))) - shift, 12) as usize;
                    self.semi_state[semi_n] = !self.semi_state[semi_n];
                }
            } else {
                for c in 0..set_channels {
                    let tr = &mut self.set_trigger[c];
                    tr.process(io.inputs[3].voltage(c));
                    if tr.up {
                        let n = note(io, c);
                        let mut semi_n = round_i(12.0 * (n - 1.0 * libm::roundf(n))) - shift;
                        if semi_n < 0 {
                            semi_n += 12;
                        }
                        let semi_n = modulo(semi_n, 12);
                        self.note_memory[c] = semi_n;
                        if self.toggle_mode {
                            self.semi_count[semi_n as usize] += 1;
                        } else {
                            self.semi_state[semi_n as usize] = !self.semi_state[semi_n as usize];
                        }
                    }
                    if self.set_trigger[c].down && self.toggle_mode {
                        self.semi_count[self.note_memory[c] as usize] -= 1;
                    }
                }
            }
            for i in 0..12 {
                if self.semi_count[i] < 0 {
                    self.semi_count[i] = 0;
                }
                if self.toggle_mode {
                    self.semi_state[i] = self.semi_count[i] > 0;
                }
            }
        }
        for c in 0..channels {
            let v = io.inputs[0].voltage(c);
            let mut gate: f32 = if self.mode == LAST { 0.0 } else { 10.0 };
            let semi_full = round_i(12.0 * v);
            let mut octave = semi_full / 12;
            let mut semi = semi_full % 12;
            if semi < 0 {
                semi += 12;
                octave -= 1;
            }
            let tmp = modulo(semi - semi_t, 12);
            let quantized;
            if self.semi_state[tmp as usize] {
                let changed = !(octave == self.last_octave[c] && semi == self.last_semi[c]);
                gate = 10.0;
                quantized = 1.0 * octave as f32 + semi as f32 / 12.0;
                if changed {
                    self.pulse[c].trigger(0.001);
                }
                self.last_octave[c] = octave;
                self.last_semi[c] = semi;
            } else if self.mode == LAST {
                quantized = 1.0 * self.last_octave[c] as f32 + self.last_semi[c] as f32 / 12.0;
            } else {
                let mut up = 0;
                while !self.semi_state[modulo(tmp + up, 12) as usize] && up < 12 {
                    up += 1;
                }
                let mut down = 0;
                while !self.semi_state[modulo(tmp - down, 12) as usize] && down < 12 {
                    down += 1;
                }
                let found = up < 12 && down < 12;
                let mut hold = || {
                    semi = self.last_semi[c];
                    octave = self.last_octave[c];
                    gate = 0.0;
                };
                match self.mode {
                    UP => {
                        if up < 12 { semi += up } else { hold() }
                    }
                    DOWN => {
                        if down < 12 { semi -= down } else { hold() }
                    }
                    CLOSEST_UP => {
                        if found { semi = if up > down { semi - down } else { semi + up } } else { hold() }
                    }
                    CLOSEST_DOWN => {
                        if found { semi = if down > up { semi + up } else { semi - down } } else { hold() }
                    }
                    _ => {}
                }
                if semi > 11 {
                    semi -= 12;
                    octave += 1;
                }
                if semi < 0 {
                    semi += 12;
                    octave -= 1;
                }
                let changed = !(octave == self.last_octave[c] && semi == self.last_semi[c]);
                quantized = 1.0 * octave as f32 + semi as f32 / 12.0;
                if changed {
                    self.pulse[c].trigger(0.001);
                }
                self.last_octave[c] = octave;
                self.last_semi[c] = semi;
            }
            let trigger = if self.pulse[c].process(args.sample_time) { 10.0 } else { 0.0 };
            io.outputs[0].set_voltage(quantized, c);
            io.outputs[2].set_voltage(gate - trigger, c);
            io.outputs[1].set_voltage(trigger, c);
        }
    }
}
