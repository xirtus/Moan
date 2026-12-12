// SPDX-License-Identifier: GPL-3.0-or-later
//! Core utilities: ports of VCV Fundamental `Mult`, `CVMix`, `Split`, `Merge` and `8vert` 2.6
//! (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

const N8: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];

// ---------------------------------------------------------------- Mult
pub static MULT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.mult",
    name: "Core Mult",
    family: "Core",
    description: "One input copied to eight outputs, polyphony preserved",
    tags: &["utility", "multiple", "poly"],
    hp: 3,
    params: &[],
    inputs: &["Mult"],
    outputs: &N8,
    lights: 0,
    origin: Origin { model: "Mult", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Mult;

impl RackModule for Mult {
    fn spec(&self) -> &'static ModuleSpec {
        &MULT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(1);
        let v = io.inputs[0].voltages;
        for o in io.outputs.iter_mut() {
            o.set_channels(channels);
            o.voltages[..channels].copy_from_slice(&v[..channels]);
        }
    }
}

// ---------------------------------------------------------------- CVMix
pub static CVMIX_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.cvmix",
    name: "Core CV Mix",
    family: "Core",
    description: "Three attenuverted CVs summed; unpatched inputs give 10 V offsets",
    tags: &["utility", "mixer", "attenuverter", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Level 1", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Level 2", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Level 3", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["CV 1", "CV 2", "CV 3"],
    outputs: &["Mix"],
    lights: 0,
    origin: Origin { model: "CVMix", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct CvMix;

impl RackModule for CvMix {
    fn spec(&self) -> &'static ModuleSpec {
        &CVMIX_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if !io.outputs[0].is_connected() {
            return;
        }
        let channels = (0..3).map(|i| io.inputs[i].channels()).max().unwrap_or(0).max(1);
        for c in 0..channels.div_ceil(4) * 4 {
            let mut mix = 0.0f32;
            for i in 0..3 {
                let cv = io.inputs[i].normal_poly_voltage(10.0, c) * io.params[i];
                mix += cv;
            }
            io.outputs[0].voltages[c] = mix;
        }
        io.outputs[0].set_channels(channels);
    }
}

// ---------------------------------------------------------------- Split
const CH16: [&str; 16] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];

pub static SPLIT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.split",
    name: "Core Split",
    family: "Core",
    description: "Polyphonic cable split into 16 mono outputs",
    tags: &["utility", "poly", "split"],
    hp: 4,
    params: &[],
    inputs: &["Polyphonic"],
    outputs: &CH16,
    lights: 16,
    origin: Origin { model: "Split", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Split {
    pub last_channels: usize,
}

impl RackModule for Split {
    fn spec(&self) -> &'static ModuleSpec {
        &SPLIT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for c in 0..16 {
            io.outputs[c].voltages[0] = io.inputs[0].voltages[c];
        }
        self.last_channels = io.inputs[0].channels();
        for c in 0..16 {
            io.lights[c] = (c < self.last_channels) as u8 as f32;
        }
    }
}

// ---------------------------------------------------------------- Merge
pub static MERGE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.merge",
    name: "Core Merge",
    family: "Core",
    description: "Up to 16 mono cables merged into one polyphonic cable",
    tags: &["utility", "poly", "merge"],
    hp: 4,
    params: &[],
    inputs: &CH16,
    outputs: &["Polyphonic"],
    lights: 16,
    origin: Origin { model: "Merge", ..FUNDAMENTAL },
};

pub struct Merge {
    /// -1 = automatic (highest patched input).
    pub channels: i32,
    pub automatic_channels: i32,
}

impl Default for Merge {
    fn default() -> Self {
        Merge { channels: -1, automatic_channels: 0 }
    }
}

impl RackModule for Merge {
    fn spec(&self) -> &'static ModuleSpec {
        &MERGE_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.channels = -1;
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut last = -1i32;
        for c in 0..16 {
            let mut v = 0.0;
            if io.inputs[c].is_connected() {
                last = c as i32;
                v = io.inputs[c].voltages[0];
            }
            io.outputs[0].voltages[c] = v;
        }
        self.automatic_channels = last + 1;
        let n = if self.channels >= 0 { self.channels } else { self.automatic_channels };
        io.outputs[0].channels = n.clamp(0, 16) as u8;
        for c in 0..16 {
            io.lights[c] = ((c as i32) < n) as u8 as f32;
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(n) = j.get("channels").and_then(|v| v.as_i64()) {
            self.channels = n as i32;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "channels": self.channels }))
    }
}

// ---------------------------------------------------------------- 8vert
pub static EIGHTVERT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.octovert",
    name: "Core Octovert",
    family: "Core",
    description: "Eight cascading attenuverters; an unpatched row inherits the row above (first row: 10 V)",
    tags: &["utility", "attenuverter", "poly"],
    hp: 8,
    params: &[
        ParamSpec::knob("Row 1 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 2 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 3 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 4 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 5 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 6 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 7 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Row 8 gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &N8,
    outputs: &N8,
    lights: 0,
    origin: Origin { model: "8vert", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct EightVert;

impl RackModule for EightVert {
    fn spec(&self) -> &'static ModuleSpec {
        &EIGHTVERT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut input = [0.0f32; 16];
        input[0] = 10.0;
        let mut channels = 1;
        for i in 0..8 {
            if io.inputs[i].is_connected() {
                channels = io.inputs[i].channels();
                input[..channels].copy_from_slice(&io.inputs[i].voltages[..channels]);
            }
            if io.outputs[i].is_connected() {
                let gain = io.params[i];
                io.outputs[i].set_channels(channels);
                for c in 0..channels {
                    io.outputs[i].voltages[c] = gain * input[c];
                }
            }
        }
    }
}
