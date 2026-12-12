// SPDX-License-Identifier: GPL-3.0-or-later
//! Sierra Quad Atten: port of VCV Befaco `Atte`. Four polyphonic attenuators with an
//! inverting switch each; every empty input is normalled to the previous channel (the first
//! to +1, +5 or +10 V).

use super::origin;
use crate::dsp::ClockDivider;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const MODES: &[&str] = &["Inverse attenuation", "Attenuation"];

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.sierra.quad_atten",
    name: "Sierra Quad Atten",
    family: "Sierra",
    description: "Four chained polyphonic attenuators with invert switches; the first input is normalled to a fixed voltage",
    tags: &["attenuator", "polyphonic", "quad"],
    hp: 4,
    params: &[
        ParamSpec::knob("Gain A", 0.0, 1.0, 1.0),
        ParamSpec::knob("Gain B", 0.0, 1.0, 1.0),
        ParamSpec::knob("Gain C", 0.0, 1.0, 1.0),
        ParamSpec::knob("Gain D", 0.0, 1.0, 1.0),
        ParamSpec::switch("Mode A", 0.0, 1.0, 1.0, MODES),
        ParamSpec::switch("Mode B", 0.0, 1.0, 1.0, MODES),
        ParamSpec::switch("Mode C", 0.0, 1.0, 1.0, MODES),
        ParamSpec::switch("Mode D", 0.0, 1.0, 1.0, MODES),
    ],
    inputs: &["A", "B", "C", "D"],
    outputs: &["A", "B", "C", "D"],
    lights: 12,
    origin: Origin { model: "Atte", ..origin("") },
};

const NORMALLED: [f32; 3] = [1.0, 5.0, 10.0];

pub struct Atte {
    div: ClockDivider,
    /// 0: +1 V, 1: +5 V, 2: +10 V (menu option).
    pub normalled_voltage_idx: usize,
}

impl Default for Atte {
    fn default() -> Self {
        Atte { div: ClockDivider::new(32), normalled_voltage_idx: 2 }
    }
}

impl RackModule for Atte {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "normalledVoltageIdx": self.normalled_voltage_idx }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("normalledVoltageIdx") {
            // Out-of-range values (undefined upstream) fall back to +10 V.
            self.normalled_voltage_idx = v.as_i64().filter(|i| (0..3).contains(i)).unwrap_or(2) as usize;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let update_lights = self.div.process();
        let dt = args.sample_time * self.div.division as f32;
        let mut prev = [NORMALLED[self.normalled_voltage_idx]; 16];
        let mut prev_poly = 1usize;
        for ch in 0..4 {
            let inp = &io.inputs[ch];
            let n = (if inp.is_connected() { inp.channels() } else { prev_poly }).max(1);
            prev_poly = n;
            let mode = if io.params[4 + ch] != 0.0 { 1.0 } else { -1.0 };
            let gain = io.params[ch];
            let blocks = (n + 3) / 4 * 4;
            for c in 0..blocks {
                let x = if !inp.is_connected() {
                    prev[c]
                } else if inp.channels == 1 {
                    inp.voltages[0]
                } else {
                    inp.voltages[c]
                };
                io.outputs[ch].voltages[c] = x * mode * gain;
                prev[c] = x;
            }
            io.outputs[ch].set_channels(n);
            if update_lights {
                let l = ch * 3;
                if n > 1 {
                    io.lights[l] = 0.0;
                    io.lights[l + 1] = 0.0;
                    let mut sum = 0.0f32;
                    let mut c = 0;
                    while c < n {
                        let v = io.outputs[ch].voltages[c] as f64;
                        sum = (sum as f64 + v * v) as f32;
                        c += 4;
                    }
                    io.lights[l + 2] = libm::sqrtf(sum / n as f32) / 10.0;
                } else {
                    let v = io.outputs[ch].voltages[0];
                    io.set_smooth_light(l, if v < 0.0 { -v / 10.0 } else { 0.0 }, dt);
                    io.set_smooth_light(l + 1, if v > 0.0 { v / 10.0 } else { 0.0 }, dt);
                    io.lights[l + 2] = 0.0;
                }
            }
        }
    }
}
