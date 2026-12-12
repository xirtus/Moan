// SPDX-License-Identifier: GPL-3.0-or-later
//! Lumen Shroud: port of VCV AudibleInstruments `Veils` (GPL-3.0-or-later, (C) 2016-2023 VCV),
//! after the Mutable Instruments Veils quad VCA. Four VCAs with linear-to-exponential
//! response; an unpatched output sums its channel into the next one.

use crate::dsp::{clamp, crossfade, powf_std, rescale};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.lumen.shroud",
    name: "Lumen Shroud",
    family: "Lumen",
    description: "Quad VCA with variable response curve and cascading mix",
    tags: &["vca", "mixer", "quad"],
    hp: 12,
    params: &[
        ParamSpec::knob("Channel 1 gain", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Channel 2 gain", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Channel 3 gain", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Channel 4 gain", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Channel 1 response", 0.0, 1.0, 0.0),
        ParamSpec::knob("Channel 2 response", 0.0, 1.0, 0.0),
        ParamSpec::knob("Channel 3 response", 0.0, 1.0, 0.0),
        ParamSpec::knob("Channel 4 response", 0.0, 1.0, 0.0),
    ],
    inputs: &["Channel 1", "Channel 2", "Channel 3", "Channel 4", "Channel 1 CV", "Channel 2 CV", "Channel 3 CV", "Channel 4 CV"],
    outputs: &["Channel 1", "Channel 2", "Channel 3", "Channel 4"],
    lights: 8,
    origin: Origin { model: "Veils", ..super::origin("") },
};

#[derive(Default)]
pub struct Veils;

impl RackModule for Veils {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let mut out = 0.0f32;
        for i in 0..4 {
            let mut inp = io.inputs[i].voltage(0) * io.params[i];
            if io.inputs[4 + i].is_connected() {
                // fmaxf(v / 5.0, 0.0): the division is done in double, then rounded.
                let mut linear = ((io.inputs[4 + i].voltage(0) as f64 / 5.0) as f32).max(0.0);
                linear = clamp(linear, 0.0, 2.0);
                const BASE: f32 = 200.0;
                let exponential = rescale(powf_std(BASE, linear / 2.0), 1.0, BASE, 0.0, 10.0);
                inp *= crossfade(exponential, linear, io.params[4 + i]);
            }
            out += inp;
            let pos = ((out as f64 / 5.0) as f32).max(0.0);
            let neg = ((-out as f64 / 5.0) as f32).max(0.0);
            io.set_smooth_light(2 * i, pos, args.sample_time);
            io.set_smooth_light(2 * i + 1, neg, args.sample_time);
            if io.outputs[i].is_connected() {
                io.outputs[i].set_voltage(out, 0);
                out = 0.0;
            }
        }
    }
}
