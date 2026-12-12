// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln Clock: port of WSTD-Drums / DrumKit `Gnome` (CC0-1.0). A run/reset clock with whole
//! to 16th outputs and six swung outputs (50 % to 71 % swing on 8ths or 16ths).

use super::{cvtt, param_value, Cv, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const BPM: usize = 0;
    pub const WIDTH: usize = 1;
    pub const RUN: usize = 2;
    pub const SWING: usize = 3;
    pub const IN_RESET: usize = 0;
    pub const IN_BPM: usize = 1;
    pub const IN_WIDTH: usize = 2;
    pub const IN_RUN: usize = 3;
    pub const NOTE_1: usize = 0;
    pub const NOTE_2: usize = 1;
    pub const NOTE_4: usize = 2;
    pub const NOTE_8: usize = 3;
    pub const NOTE_16: usize = 4;
    pub const NOTE_A: usize = 5;
    pub const NOTE_F: usize = 10;
    pub const RUN_LIGHT: usize = 12;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.kiln.clock",
    name: "Kiln Clock",
    family: "Kiln",
    description: "Drum clock: whole to 16th gates plus six swung outputs from 50 % to 71 % swing",
    tags: &["clock", "swing"],
    hp: 8,
    params: &[
        ParamSpec::knob("Speed", 30.0, 200.0, 115.0).unit(" BPM", 0.0, 1.0, 0.0),
        ParamSpec::knob("Width", 0.1, 0.6, 0.35).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::button("Run"),
        ParamSpec::switch("Swing note", 0.0, 1.0, 0.0, &["1/8", "1/16"]),
    ],
    inputs: &["Reset", "Speed CV", "Width CV", "Run"],
    outputs: &["1/1", "1/2", "1/4", "1/8", "1/16", "Swing 50%", "Swing 54%", "Swing 58%", "Swing 62%", "Swing 66%", "Swing 71%"],
    lights: 13,
    origin: Origin { model: "Gnome", ..WSTD },
};

const SWING_TIMINGS: [f32; 6] = [0.0, 0.08, 0.16, 0.24, 0.32, 0.42];

pub struct Gnome {
    reset: Cv,
    run_cv: Cv,
    run_param: Cv,
    running: bool,
    count: u8,
    tick_count: u32,
}

impl Default for Gnome {
    fn default() -> Self {
        Gnome { reset: Cv::new(0.5), run_cv: Cv::new(0.5), run_param: Cv::new(0.5), running: true, count: 0, tick_count: 0 }
    }
}

/// `(uint32_t)` of a double as x86-64 compiles it (through a 64-bit truncation).
fn to_u32(x: f64) -> u32 {
    if x.is_nan() || !(-9.223372036854775808e18..9.223372036854775808e18).contains(&x) {
        0
    } else {
        x as i64 as u32
    }
}

fn toggle(io: &mut ModuleIo, which: usize, on: bool) {
    io.lights[which] = if on { 1.0 } else { 0.0 };
    io.outputs[which].voltages[0] = if on { 5.0 } else { 0.0 };
}

impl RackModule for Gnome {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "running": self.running }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(r) = j.get("running").and_then(|v| v.as_bool()) {
            self.running = r;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let mut bpm = cvtt(param_value(io, id::BPM, id::IN_BPM, 30.0, 200.0)) as u16 as f32;
        let mut width = param_value(io, id::WIDTH, id::IN_WIDTH, 0.1, 0.6);

        self.reset.update(io.inputs[id::IN_RESET].voltages[0]);
        if self.reset.new_trigger() {
            // doReset also zeroes this frame's bpm and width (so the frame's gates go low)
            bpm = 0.0;
            width = 0.0;
            self.count = 0;
            self.tick_count = 0;
            self.running = true;
        }
        if io.inputs[id::IN_RUN].is_connected() {
            self.run_cv.update(io.inputs[id::IN_RUN].voltages[0]);
            if self.run_cv.new_trigger() {
                self.running = !self.running;
            }
        }
        self.run_param.update(io.params[id::RUN]);
        if self.run_param.new_trigger() {
            self.running = !self.running;
        }
        io.lights[id::RUN_LIGHT] = if self.running { 1.0 } else { 0.0 };
        if !self.running {
            return;
        }

        // (uint32 sampleRate * 60) / (bpm / 4), in float
        let sr = args.sample_rate as u32;
        let ticks = (sr.wrapping_mul(60) as f32 / (bpm / 4.0)) as f64;
        let sixteenth = ticks / 16.0;
        let tick_width = sixteenth * width as f64;
        let swing_rate: u8 = if io.params[id::SWING] == 0.0 { 2 } else { 1 };

        if self.tick_count >= to_u32(tick_width) {
            for i in id::NOTE_1..=id::NOTE_16 {
                toggle(io, i, false);
            }
        } else {
            match self.count {
                0 => {
                    for i in id::NOTE_1..=id::NOTE_16 {
                        toggle(io, i, true);
                    }
                }
                1 | 3 | 5 | 7 | 9 | 11 | 13 | 15 => toggle(io, id::NOTE_16, true),
                2 | 6 | 10 | 14 => {
                    toggle(io, id::NOTE_8, true);
                    toggle(io, id::NOTE_16, true);
                }
                4 | 12 => {
                    toggle(io, id::NOTE_16, true);
                    toggle(io, id::NOTE_8, true);
                    toggle(io, id::NOTE_4, true);
                }
                8 => {
                    toggle(io, id::NOTE_16, true);
                    toggle(io, id::NOTE_8, true);
                    toggle(io, id::NOTE_4, true);
                    toggle(io, id::NOTE_2, true);
                }
                _ => {}
            }
        }

        if self.count % swing_rate == 0 {
            let tc = self.tick_count as f64;
            for (j, i) in (id::NOTE_A..=id::NOTE_F).enumerate() {
                let on = if self.count % (swing_rate * 2) != 0 {
                    let start = SWING_TIMINGS[j] as f64 * sixteenth;
                    tc >= start && tc <= start + tick_width
                } else {
                    tc < tick_width
                };
                toggle(io, i, on);
            }
        }

        self.tick_count = self.tick_count.wrapping_add(1);
        if self.tick_count as f64 >= sixteenth {
            self.tick_count = 0;
            self.count += 1;
            if self.count >= 16 {
                self.count = 0;
            }
        }
    }
}
