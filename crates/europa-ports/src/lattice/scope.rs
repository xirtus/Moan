// SPDX-License-Identifier: GPL-3.0-or-later
//! Lattice Scope: X/Y and Lissajous oscilloscope, port of JW-Modules FullScope.
//! It has no outputs; the capture buffers are public so the rack UI can draw them.

use crate::dsp::{powf_std, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

pub const BUFFER_SIZE: usize = 512;
pub const X_SCALE: usize = 0;
pub const X_POS: usize = 1;
pub const Y_SCALE: usize = 2;
pub const Y_POS: usize = 3;
pub const TIME: usize = 4;
pub const LISSAJOUS: usize = 5;
pub const TRIG: usize = 6;
pub const EXTERNAL: usize = 7;
pub const ROTATION: usize = 8;

pub const IN_X: usize = 0;
pub const IN_Y: usize = 1;
pub const IN_TRIG: usize = 2;
pub const IN_COLOR: usize = 3;
pub const IN_TIME: usize = 4;
pub const IN_ROTATION: usize = 5;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lattice.scope",
    name: "Lattice Scope",
    family: "Lattice",
    description: "Resizable X/Y and Lissajous scope with rotation, colour and time inputs",
    tags: &["visual", "utility"],
    hp: 17,
    params: &[
        ParamSpec::knob("X Scale", -2.0, 8.0, 1.0),
        ParamSpec::knob("X Offset", -10.0, 10.0, 0.0),
        ParamSpec::knob("Y Scale", -2.0, 8.0, 1.0),
        ParamSpec::knob("Y Offset", -10.0, 10.0, 0.0),
        ParamSpec::knob("Speed", -6.0, -16.0, -14.0),
        ParamSpec::button("Lissajous"),
        ParamSpec::knob("Trigger", -10.0, 10.0, 0.0),
        ParamSpec::button("External trigger"),
        ParamSpec::knob("Rotation", -10.0, 10.0, 0.0),
    ],
    inputs: &["X", "Y", "Trigger", "Colour", "Time", "Rotation"],
    outputs: &[],
    lights: 0,
    origin: super::origin("FullScope"),
};

pub struct Scope {
    pub buffer_x: [f32; BUFFER_SIZE],
    pub buffer_y: [f32; BUFFER_SIZE],
    buffer_index: usize,
    frame_index: f32,
    /// Panel width in px (Rack grid units * 15), saved in patches.
    pub width: f32,
    ext_trigger: SchmittTrigger,
    pub lissajous: bool,
    pub external: bool,
    /// Mode lamps: [time, lissajous, internal, external].
    pub lamps: [f32; 4],
    reset_trigger: SchmittTrigger,
}

impl Default for Scope {
    fn default() -> Self {
        Scope {
            buffer_x: [0.0; BUFFER_SIZE],
            buffer_y: [0.0; BUFFER_SIZE],
            buffer_index: 0,
            frame_index: 0.0,
            width: 15.0 * 17.0,
            ext_trigger: SchmittTrigger::default(),
            lissajous: true,
            external: false,
            lamps: [0.0; 4],
            reset_trigger: SchmittTrigger::default(),
        }
    }
}

impl RackModule for Scope {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        self.lamps[0] = if self.lissajous { 0.0 } else { 1.0 };
        self.lamps[1] = if self.lissajous { 1.0 } else { 0.0 };
        if self.ext_trigger.process(io.params[EXTERNAL]) {
            self.external = !self.external;
        }
        self.lamps[2] = if self.external { 0.0 } else { 1.0 };
        self.lamps[3] = if self.external { 1.0 } else { 0.0 };

        let delta_time = powf_std(2.0, io.params[TIME] + io.inputs[IN_TIME].voltage(0));
        let frame_count = libm::ceilf(delta_time * args.sample_rate) as i32;

        if self.buffer_index < BUFFER_SIZE {
            self.frame_index += 1.0;
            if self.frame_index > frame_count as f32 {
                self.frame_index = 0.0;
                self.buffer_x[self.buffer_index] = io.inputs[IN_X].voltage(0);
                self.buffer_y[self.buffer_index] = io.inputs[IN_Y].voltage(0);
                self.buffer_index += 1;
            }
        }

        if self.buffer_index >= BUFFER_SIZE {
            if self.lissajous || (self.external && !io.inputs[IN_TRIG].is_connected()) {
                self.buffer_index = 0;
                self.frame_index = 0.0;
                return;
            }
            if self.frame_index == 0.0 {
                self.reset_trigger.reset();
            }
            self.frame_index += 1.0;
            let gate = if self.external { io.inputs[IN_TRIG].voltage(0) } else { io.inputs[IN_X].voltage(0) };
            let hold_time = 0.1f32;
            if self.reset_trigger.process(gate) || self.frame_index >= args.sample_rate * hold_time {
                self.buffer_index = 0;
                self.frame_index = 0.0;
            }
        }
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.lissajous = true;
        self.external = false;
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "lissajous": self.lissajous as i64,
            "external": self.external as i64,
            "width": self.width,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // json_integer_value: 0 for anything that is not an integer.
        if let Some(v) = j.get("lissajous") {
            self.lissajous = v.as_i64().unwrap_or(0) != 0;
        }
        if let Some(v) = j.get("external") {
            self.external = v.as_i64().unwrap_or(0) != 0;
        }
        if let Some(v) = j.get("width").and_then(|v| v.as_f64()) {
            self.width = v as f32;
        }
    }
}
