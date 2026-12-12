// SPDX-License-Identifier: GPL-3.0-or-later
//! Core Scope: port of VCV Fundamental `Scope` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Two-channel polyphonic oscilloscope (time or X-Y), with thru outputs. The engine side fills
//! `points` (min/max per pixel column); the panel draws them.

use alloc::boxed::Box;

use crate::dsp::{exp2_taylor5, rescale, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

pub const BUFFER_SIZE: usize = 256;

mod id {
    pub const TIME: usize = 4;
    pub const LISSAJOUS: usize = 5;
    pub const THRESH: usize = 6;
    pub const TRIG: usize = 7;
    pub const IN_X: usize = 0;
    pub const IN_Y: usize = 1;
    pub const IN_TRIG: usize = 2;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.scope",
    name: "Core Scope",
    family: "Core",
    description: "Two-channel polyphonic oscilloscope with X-Y mode and trigger",
    tags: &["visual", "scope", "poly"],
    hp: 14,
    params: &[
        ParamSpec::knob("Gain 1", 0.0, 8.0, 0.0).unit(" V/screen", 0.5, 20.0, 0.0),
        ParamSpec::knob("Offset 1", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Gain 2", 0.0, 8.0, 0.0).unit(" V/screen", 0.5, 20.0, 0.0),
        ParamSpec::knob("Offset 2", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        // -log2(50) .. -log2(5 ms), default -log2(0.5)
        ParamSpec::knob("Time", -5.643_856, 7.643_856, 1.0).unit(" ms/screen", 0.5, 1000.0, 0.0),
        ParamSpec::switch("Scope mode", 0.0, 1.0, 0.0, &["1 & 2", "1 x 2"]),
        ParamSpec::knob("Trigger threshold", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::switch("Trigger", 0.0, 1.0, 1.0, &["Enabled", "Disabled"]),
    ],
    inputs: &["Ch 1", "Ch 2", "External trigger"],
    outputs: &["Ch 1", "Ch 2"],
    lights: 2,
    origin: Origin { model: "Scope", ..FUNDAMENTAL },
};

/// Min/max of the samples in one display column.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub min: f32,
    pub max: f32,
}

impl Default for Point {
    fn default() -> Self {
        Point { min: f32::INFINITY, max: f32::NEG_INFINITY }
    }
}

pub struct Scope {
    /// `[column][wave 0 = ch 1, 1 = ch 2][channel]`
    pub points: Box<[[[Point; 16]; 2]; BUFFER_SIZE]>,
    current: [[Point; 16]; 2],
    pub channels_x: usize,
    pub channels_y: usize,
    pub buffer_index: usize,
    frame_index: i32,
    triggers: [SchmittTrigger; 16],
}

impl Default for Scope {
    fn default() -> Self {
        Scope {
            points: Box::new([[[Point::default(); 16]; 2]; BUFFER_SIZE]),
            current: [[Point::default(); 16]; 2],
            channels_x: 0,
            channels_y: 0,
            buffer_index: 0,
            frame_index: 0,
            triggers: [SchmittTrigger::default(); 16],
        }
    }
}

impl RackModule for Scope {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        for col in self.points.iter_mut() {
            *col = [[Point::default(); 16]; 2];
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let lissajous = io.params[id::LISSAJOUS] != 0.0;
        io.lights[0] = lissajous as u8 as f32;
        let trig = io.params[id::TRIG] == 0.0;
        io.lights[1] = trig as u8 as f32;

        if self.buffer_index >= BUFFER_SIZE {
            let mut triggered = lissajous || !trig;
            if !triggered {
                let th = io.params[id::THRESH];
                let src = if io.inputs[id::IN_TRIG].is_connected() { id::IN_TRIG } else { id::IN_X };
                for c in 0..io.inputs[src].channels() {
                    let v = io.inputs[src].voltages[c];
                    if self.triggers[c].process(rescale(v, th, th + 0.001, 0.0, 1.0)) {
                        triggered = true;
                    }
                }
            }
            if triggered {
                for t in self.triggers.iter_mut() {
                    t.reset();
                }
                self.buffer_index = 0;
                self.frame_index = 0;
            }
        }

        self.channels_x = io.inputs[id::IN_X].channels();
        self.channels_y = io.inputs[id::IN_Y].channels();
        for (k, n) in [(0, self.channels_x), (1, self.channels_y)] {
            io.outputs[k].set_channels(n);
            let m = io.outputs[k].channels();
            let v = io.inputs[k].voltages;
            io.outputs[k].voltages[..m].copy_from_slice(&v[..m]);
        }

        if self.buffer_index < BUFFER_SIZE {
            let dt = exp2_taylor5(-io.params[id::TIME]) / BUFFER_SIZE as f32;
            let frame_count = libm::ceilf(dt * args.sample_rate) as i32;
            for (w, n) in [(0, self.channels_x), (1, self.channels_y)] {
                for c in 0..n {
                    let x = io.inputs[w].voltages[c];
                    let p = &mut self.current[w][c];
                    p.min = if x < p.min { x } else { p.min };
                    p.max = if p.max < x { x } else { p.max };
                }
            }
            self.frame_index += 1;
            if self.frame_index >= frame_count {
                self.frame_index = 0;
                self.points[self.buffer_index] = self.current;
                self.current = [[Point::default(); 16]; 2];
                self.buffer_index += 1;
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        // Before 2.0 these were module variables.
        if j.get("lissajous").and_then(|v| v.as_i64()).unwrap_or(0) != 0 {
            io.params[id::LISSAJOUS] = 1.0;
        }
        if j.get("external").and_then(|v| v.as_i64()).unwrap_or(0) != 0 {
            io.params[id::TRIG] = 1.0;
        }
    }
}
