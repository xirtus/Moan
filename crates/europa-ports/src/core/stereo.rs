// SPDX-License-Identifier: GPL-3.0-or-later
//! Core stereo and display helpers: ports of VCV Fundamental `MidSide`, `Fade` and `Viz` 2.6
//! (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::dsp::ClockDivider;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

// ---------------------------------------------------------------- MidSide
pub static MIDSIDE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.midside",
    name: "Core Mid/Side",
    family: "Core",
    description: "Mid/side encoder and decoder with stereo width control",
    tags: &["stereo", "utility", "poly"],
    hp: 6,
    params: &[
        ParamSpec::knob("Encoder width", 0.0, 2.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Decoder width", 0.0, 2.0, 1.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Encoder width", "Left", "Right", "Decoder width", "Mid", "Side"],
    outputs: &["Mid", "Side", "Left", "Right"],
    lights: 0,
    origin: Origin { model: "MidSide", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct MidSide;

impl RackModule for MidSide {
    fn spec(&self) -> &'static ModuleSpec {
        &MIDSIDE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut channels = io.inputs[1].channels().max(io.inputs[2].channels());
        io.outputs[0].set_channels(channels);
        io.outputs[1].set_channels(channels);
        for c in 0..channels.div_ceil(4) * 4 {
            let width = (io.params[0] + io.inputs[0].poly_voltage(c) / 10.0 * 2.0).max(0.0);
            let (l, r) = (io.inputs[1].voltages[c], io.inputs[2].voltages[c]);
            io.outputs[0].voltages[c] = (l + r) / 2.0;
            io.outputs[1].voltages[c] = (l - r) / 2.0 * width;
        }
        if io.inputs[4].is_connected() || io.inputs[5].is_connected() {
            channels = io.inputs[4].channels().max(io.inputs[5].channels());
        }
        io.outputs[2].set_channels(channels);
        io.outputs[3].set_channels(channels);
        for c in 0..channels.div_ceil(4) * 4 {
            let width = (io.params[1] + io.inputs[3].poly_voltage(c) / 10.0 * 2.0).max(0.0);
            let mid = io.inputs[4].normal_voltage(io.outputs[0].voltages[c], c);
            let side = io.inputs[5].normal_voltage(io.outputs[1].voltages[c], c);
            io.outputs[2].voltages[c] = mid + side * width;
            io.outputs[3].voltages[c] = mid - side * width;
        }
    }
}

// ---------------------------------------------------------------- Fade
pub static FADE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.fade",
    name: "Core Fade",
    family: "Core",
    description: "Voltage-controlled crossfader with linear or equal-power law",
    tags: &["mixer", "crossfader", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Crossfade", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Crossfade CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Crossfade", "In 1", "In 2"],
    outputs: &["Out 1", "Out 2"],
    lights: 0,
    origin: Origin { model: "Fade", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Fade {
    /// 0 = linear, 1 = -3 dB (equal power).
    pub pan_law: i32,
}

impl RackModule for Fade {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(1, 0), (2, 1)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &FADE_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.pan_law = 0;
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if !io.outputs[0].is_connected() && !io.outputs[1].is_connected() {
            return;
        }
        let channels = io.inputs[1].channels().max(io.inputs[2].channels()).max(1);
        for c in 0..channels.div_ceil(4) * 4 {
            let mut x = (io.params[0] + io.inputs[0].poly_voltage(c) / 10.0 * io.params[1]).clamp(0.0, 1.0);
            let mut x1 = 1.0 - x;
            if self.pan_law == 1 {
                x = libm::sqrtf(x);
                x1 = libm::sqrtf(x1);
            }
            let (a, b) = (io.inputs[1].poly_voltage(c), io.inputs[2].poly_voltage(c));
            io.outputs[0].voltages[c] = x1 * a + x * b;
            io.outputs[1].voltages[c] = x * a + x1 * b;
        }
        io.outputs[0].set_channels(channels);
        io.outputs[1].set_channels(channels);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(p) = j.get("panLaw").and_then(|v| v.as_i64()) {
            self.pan_law = p as i32;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "panLaw": self.pan_law }))
    }
}

// ---------------------------------------------------------------- Viz
pub static VIZ_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.viz",
    name: "Core Viz",
    family: "Core",
    description: "Sixteen bipolar lights showing every channel of a polyphonic cable",
    tags: &["visual", "poly", "utility"],
    hp: 3,
    params: &[],
    inputs: &["Polyphonic"],
    outputs: &[],
    lights: 32,
    origin: Origin { model: "Viz", ..FUNDAMENTAL },
};

pub struct Viz {
    pub last_channel: usize,
    light_div: ClockDivider,
}

impl Default for Viz {
    fn default() -> Self {
        Viz { last_channel: 0, light_div: ClockDivider::new(16) }
    }
}

impl RackModule for Viz {
    fn spec(&self) -> &'static ModuleSpec {
        &VIZ_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.light_div.process() {
            self.last_channel = io.inputs[0].channels();
            let dt = args.sample_time * self.light_div.division as f32;
            for c in 0..16 {
                let v = io.inputs[0].voltages[c] / 10.0;
                io.set_smooth_light(2 * c, v, dt);
                io.set_smooth_light(2 * c + 1, -v, dt);
            }
        }
    }
}
