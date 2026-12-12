// SPDX-License-Identifier: GPL-3.0-or-later
//! Augur Quad Dial and Augur Slide: hand-played CV knobs (four dials or one fader) with
//! per-control voltage range and optional quantising to an external poly scale.
//! Port of Aria Salvatrice's Rotatoes4 and Grabby (GPL-3.0-or-later).

use super::quantizer::quantize;
use crate::dsp::{rescale, ClockDivider};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

/// Upstream runs the module every 32 samples (no audio-rate option, on purpose).
const PROCESS_DIVIDER: u32 = 32;

const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "AriaSalvatrice", model, license: "GPL-3.0-or-later", copyright: "Copyright (C) 2019-2020 Aria Salvatrice" }
}

pub static QUAD_DIAL_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.augur.quad_dial",
    name: "Augur Quad Dial",
    family: "Augur",
    description: "Four big performance dials with their own voltage ranges, quantised to an external scale when one is patched",
    tags: &["controller", "quantizer"],
    hp: 3,
    params: &[
        ParamSpec::knob("Dial 1", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dial 2", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dial 3", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dial 4", 0.0, 1.0, 0.0),
    ],
    inputs: &["External scale"],
    outputs: &["Dial 1", "Dial 2", "Dial 3", "Dial 4"],
    lights: 4,
    origin: origin("Rotatoes4"),
};

pub static SLIDE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.augur.slide",
    name: "Augur Slide",
    family: "Augur",
    description: "One long performance fader with its own voltage range, quantised to an external scale when one is patched",
    tags: &["controller", "quantizer"],
    hp: 3,
    params: &[ParamSpec::knob("Slide", 0.0, 1.0, 0.0)],
    inputs: &["External scale"],
    outputs: &["CV"],
    lights: 1,
    origin: origin("Grabby"),
};

pub struct Dials<const N: usize> {
    /// Output voltage at the bottom of each control's travel (menu setting, -10..10 V).
    pub min: [f32; N],
    /// Output voltage at the top of each control's travel.
    pub max: [f32; N],
    /// Quantise when an external scale is patched ("Auto").
    pub quantize: [bool; N],
    scale: [bool; 12],
    divider: ClockDivider,
}

pub type QuadDial = Dials<4>;
pub type Slide = Dials<1>;

impl<const N: usize> Default for Dials<N> {
    fn default() -> Self {
        Dials { min: [0.0; N], max: [10.0; N], quantize: [true; N], scale: [false; 12], divider: ClockDivider::new(PROCESS_DIVIDER) }
    }
}

impl<const N: usize> RackModule for Dials<N> {
    fn spec(&self) -> &'static ModuleSpec {
        if N == 1 {
            &SLIDE_SPEC
        } else {
            &QUAD_DIAL_SPEC
        }
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if !self.divider.process() {
            return;
        }
        if io.inputs[0].is_connected() {
            for i in 0..12 {
                self.scale[i] = io.inputs[0].voltage(i) > 0.1;
            }
            for i in 0..N {
                let v = rescale(io.params[i], 0.0, 1.0, self.min[i], self.max[i]);
                if self.quantize[i] {
                    io.outputs[i].set_voltage(quantize(v, &self.scale), 0);
                    io.lights[i] = 1.0;
                } else {
                    io.outputs[i].set_voltage(v, 0);
                    io.lights[i] = 0.0;
                }
            }
        } else {
            for i in 0..N {
                io.outputs[i].set_voltage(rescale(io.params[i], 0.0, 1.0, self.min[i], self.max[i]), 0);
                io.lights[i] = if self.quantize[i] { 0.25 } else { 0.0 };
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "min": self.min.to_vec(),
            "max": self.max.to_vec(),
            "quantize": self.quantize.to_vec(),
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // json_real_value is 0 for integers; json_boolean_value is false for non-booleans.
        let real = |v: &serde_json::Value| if v.is_f64() { v.as_f64().unwrap_or(0.0) as f32 } else { 0.0 };
        if let Some(a) = j.get("min") {
            for i in 0..N {
                if let Some(v) = a.get(i) {
                    self.min[i] = real(v);
                }
            }
        }
        if let Some(a) = j.get("max") {
            for i in 0..N {
                if let Some(v) = a.get(i) {
                    self.max[i] = real(v);
                }
            }
        }
        if let Some(a) = j.get("quantize") {
            for i in 0..N {
                if let Some(v) = a.get(i) {
                    self.quantize[i] = v.as_bool() == Some(true);
                }
            }
        }
    }
}
