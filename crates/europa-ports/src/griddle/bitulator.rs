// SPDX-License-Identifier: GPL-3.0-or-later
//! Griddle Bitcrusher: quantises the signal to a few steps, then overdrives and hard-clips
//! it, with wet/dry mix. Polyphonic. Port of BaconPlugs Bitulator.

use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.griddle.bitcrusher",
    name: "Griddle Bitcrusher",
    family: "Griddle",
    description: "Step quantiser and clipper for lo-fi crunch, polyphonic",
    tags: &["distortion", "effect", "polyphonic"],
    hp: 6,
    params: &[
        ParamSpec::knob("Wet/dry mix", 0.0, 1.0, 1.0),
        ParamSpec::knob("Number of steps", 2.0, 16.0, 6.0),
        ParamSpec::knob("Amplification level", 1.0, 11.0, 1.0),
        ParamSpec::switch("Bittiness", 0.0, 1.0, 1.0, &["Off", "On"]),
        ParamSpec::switch("Clipping", 0.0, 1.0, 1.0, &["Off", "On"]),
    ],
    inputs: &["Signal", "Bittiness CV", "Amplification CV", "Mix CV"],
    outputs: &["Output"],
    lights: 2,
    origin: super::origin("Bitulator"),
};

#[derive(Default)]
pub struct Bitulator;

impl RackModule for Bitulator {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let n = io.inputs[0].channels();
        io.outputs[0].set_channels(n);
        let (mix, steps, amp, bit, clip) = (io.params[0], io.params[1], io.params[2], io.params[3], io.params[4]);
        for c in 0..n {
            let vin = io.inputs[0].voltage(c);
            // Upstream mixes float and double arithmetic; reproduced for identical output.
            let wd = ((mix as f64 + io.inputs[3].poly_voltage(c) as f64 / 10.0) as f32).clamp(0.0, 1.0);
            let mut res = if bit > 0.0 {
                let qi = ((steps / 2.0) as f64 + io.inputs[1].poly_voltage(c) as f64 / 10.0 * 14.0) as f32;
                let stepped = ((vin as f64 / 5.0) * qi as f64) as i32;
                io.lights[0] = 1.0;
                ((stepped as f32 / qi) as f64 * 5.0) as f32
            } else {
                io.lights[0] = 0.0;
                vin
            };
            if clip > 0.0 {
                let al = amp + io.inputs[2].poly_voltage(c);
                res = (res * al).clamp(-5.0, 5.0);
                io.lights[1] = 1.0;
            } else {
                io.lights[1] = 0.0;
            }
            io.outputs[0].set_voltage(((wd * res) as f64 + (1.0 - wd as f64) * vin as f64) as f32, c);
        }
    }
}
