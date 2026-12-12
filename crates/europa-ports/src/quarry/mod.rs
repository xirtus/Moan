// SPDX-License-Identifier: GPL-3.0-or-later
//! **Quarry** family: ports of Sonus Modular by Valerio Orlandini / Sonus Dept.
//! (GPL-3.0-or-later, Copyright 2017-2019). Panels and names are our own.

use crate::rack::{ModuleIo, ModuleSpec, Origin, ProcessArgs, RackModule};

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "SonusModular", model, license: "GPL-3.0-or-later", copyright: "Copyright 2017-2019 Valerio Orlandini / Sonus Dept." }
}

pub static DOUBLE_MULT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.quarry.double_mult",
    name: "Quarry Double Mult",
    family: "Quarry",
    description: "Two mixing multiples: each sums two inputs and copies the result to eight outputs",
    tags: &["utility", "multiple"],
    hp: 8,
    params: &[],
    inputs: &["A in 1", "A in 2", "B in 1", "B in 2"],
    outputs: &["A 1", "A 2", "A 3", "A 4", "A 5", "A 6", "A 7", "A 8", "B 1", "B 2", "B 3", "B 4", "B 5", "B 6", "B 7", "B 8"],
    lights: 0,
    origin: origin("Multimulti"),
};

#[derive(Default)]
pub struct DoubleMult;

impl RackModule for DoubleMult {
    fn spec(&self) -> &'static ModuleSpec {
        &DOUBLE_MULT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let a = io.inputs[0].voltage(0) + io.inputs[1].voltage(0);
        let b = io.inputs[2].voltage(0) + io.inputs[3].voltage(0);
        for k in 0..8 {
            io.outputs[k].set_voltage(a, 0);
            io.outputs[8 + k].set_voltage(b, 0);
        }
    }
}
