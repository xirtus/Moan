// SPDX-License-Identifier: GPL-3.0-or-later
//! Atelier Neuron: weighted sum of three inputs compared against a threshold, a one-neuron
//! perceptron that outputs a gate. Port of Bidoo LoURdE.

use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.atelier.neuron",
    name: "Atelier Neuron",
    family: "Atelier",
    description: "Gate high when the weighted sum of three inputs reaches the threshold",
    tags: &["logic", "comparator"],
    hp: 5,
    params: &[
        ParamSpec::knob("Weight 1", -5.0, 5.0, 0.0),
        ParamSpec::knob("Weight 2", -5.0, 5.0, 0.0),
        ParamSpec::knob("Weight 3", -5.0, 5.0, 0.0),
        ParamSpec::knob("Threshold", -10.0, 10.0, 0.0),
    ],
    inputs: &["In 1", "In 2", "In 3", "Weight 1 CV", "Weight 2 CV", "Weight 3 CV", "Threshold CV"],
    outputs: &["Gate"],
    lights: 0,
    origin: super::origin("LoURdE"),
};

#[derive(Default)]
pub struct Lourde;

impl RackModule for Lourde {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let w = |k: usize| (io.params[k] + io.inputs[3 + k].voltage(0)).clamp(-5.0, 5.0);
        let sum = w(0) * io.inputs[0].voltage(0) + w(1) * io.inputs[1].voltage(0) + w(2) * io.inputs[2].voltage(0);
        let floor = (io.params[3] + io.inputs[6].voltage(0)).clamp(-10.0, 10.0);
        io.outputs[0].set_voltage(if sum >= floor { 10.0 } else { 0.0 }, 0);
    }
}
