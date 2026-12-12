// SPDX-License-Identifier: GPL-3.0-or-later
//! **Cipher** family: ports of HetrickCV by Michael Hetrick (CC0-1.0, public domain):
//! sum/difference matrix and hyperbolic waveshaper. Panels and names are our own.

use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "HetrickCV", model, license: "CC0-1.0", copyright: "Michael Hetrick (public domain dedication)" }
}

fn max_input_channels(io: &ModuleIo) -> usize {
    io.inputs.iter().map(|p| p.channels()).max().unwrap_or(0).max(1)
}

pub static SUM_DIFF_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.cipher.sum_diff",
    name: "Cipher Sum-Diff",
    family: "Cipher",
    description: "Two inputs to four outputs: A+B, -(A+B), B-A and A-B",
    tags: &["utility", "polyphonic"],
    hp: 3,
    params: &[],
    inputs: &["A", "B"],
    outputs: &["A + B", "-(A + B)", "B - A", "A - B"],
    lights: 8,
    origin: Origin { model: "2To4", ..origin("") },
};

#[derive(Default)]
pub struct SumDiff;

impl RackModule for SumDiff {
    fn spec(&self) -> &'static ModuleSpec {
        &SUM_DIFF_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = max_input_channels(io);
        for o in 0..4 {
            io.outputs[o].set_channels(channels);
        }
        let blocks = (channels + 3) / 4 * 4;
        for c in 0..blocks {
            let (a, b) = (io.inputs[0].voltages[c], io.inputs[1].voltages[c]);
            let s = a + b;
            let d = a - b;
            io.outputs[0].voltages[c] = s;
            io.outputs[1].voltages[c] = s * -1.0;
            io.outputs[2].voltages[c] = d * -1.0;
            io.outputs[3].voltages[c] = d;
        }
        for o in 0..4 {
            let v = io.outputs[o].voltages[0];
            io.set_smooth_light(2 * o, (v / 5.0).max(0.0), args.sample_time);
            io.set_smooth_light(2 * o + 1, (-v / 5.0).max(0.0), args.sample_time);
        }
    }
}

pub static SHAPER_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.cipher.shaper",
    name: "Cipher Shaper",
    family: "Cipher",
    description: "Hyperbolic waveshaper: bends any signal from logarithmic to exponential",
    tags: &["waveshaper", "distortion", "polyphonic"],
    hp: 6,
    params: &[
        ParamSpec::knob("Waveshape amount", -5.0, 5.0, 0.0),
        ParamSpec::knob("Waveshape CV depth", -1.0, 1.0, 1.0),
        ParamSpec::switch("Input voltage range", 0.0, 1.0, 0.0, &["5V", "10V"]),
    ],
    inputs: &["Main", "Waveshape CV"],
    outputs: &["Main"],
    lights: 0,
    origin: Origin { model: "Waveshaper", ..origin("") },
};

#[derive(Default)]
pub struct Shaper;

#[inline]
fn clamp4(x: f32, lo: f32, hi: f32) -> f32 {
    let x = if x > lo { x } else { lo };
    if x < hi { x } else { hi }
}

impl RackModule for Shaper {
    fn spec(&self) -> &'static ModuleSpec {
        &SHAPER_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let amount = io.params[0];
        let scale = io.params[1];
        let (up, down) = if io.params[2] == 0.0 { (5.0f32, 0.2f32) } else { (10.0, 0.1) };
        let channels = max_input_channels(io);
        io.outputs[0].set_channels(channels);
        let blocks = (channels + 3) / 4 * 4;
        for c in 0..blocks {
            let mut x = io.inputs[0].voltages[c];
            let mut s = io.inputs[1].voltages[c] * scale + amount;
            x = clamp4(x, -up, up) * down;
            s = clamp4(s, -5.0, 5.0) * 0.2;
            s *= 0.99;
            let b = (1.0 - s) / (1.0 + s);
            let a = (4.0 * s) / ((1.0 - s) * (1.0 + s));
            let mut y = x * (a + b);
            y = y / ((libm::fabsf(x) * a) + b);
            io.outputs[0].voltages[c] = y * up;
        }
    }
}
