// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln Envelope: port of WSTD-Drums / DrumKit `Baronial` (CC0-1.0). A triggered envelope with
//! attack, decay, timed sustain and release (up to 5 s each), each segment linear or curved.

use super::{param_value, Cv, Envelope, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

mod id {
    pub const ATTACK: usize = 0;
    pub const DECAY: usize = 1;
    pub const SUSTAIN_TIME: usize = 2;
    pub const SUSTAIN_LEVEL: usize = 3;
    pub const RELEASE: usize = 4;
    pub const ATTACK_CURVE: usize = 5;
    pub const DECAY_CURVE: usize = 6;
    pub const RELEASE_CURVE: usize = 7;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.kiln.envelope",
    name: "Kiln Envelope",
    family: "Kiln",
    description: "Triggered envelope: attack, decay, timed sustain and release, each linear or curved",
    tags: &["envelope"],
    hp: 6,
    params: &[
        ParamSpec::knob("Attack", 0.001, 4.999, 1.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Decay", 0.001, 4.999, 1.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Sustain time", 0.001, 4.999, 1.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Sustain level", 0.001, 4.999, 1.0),
        ParamSpec::knob("Release", 0.001, 4.999, 1.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::switch("Attack curve", 0.0, 1.0, 1.0, &["Linear", "Curved"]),
        ParamSpec::switch("Decay curve", 0.0, 1.0, 1.0, &["Linear", "Curved"]),
        ParamSpec::switch("Release curve", 0.0, 1.0, 1.0, &["Linear", "Curved"]),
        // upstream declares a direction param without a control
        ParamSpec::knob("", 0.0, 1.0, 0.0),
    ],
    inputs: &["Gate", "Attack CV", "Decay CV", "Sustain time CV", "Sustain level CV", "Release CV"],
    outputs: &["Out"],
    lights: 0,
    origin: Origin { model: "Baronial", ..WSTD },
};

pub struct Baronial {
    gate: Cv,
    envelope: Envelope,
}

impl Default for Baronial {
    fn default() -> Self {
        Baronial { gate: Cv::new(0.5), envelope: Envelope::default() }
    }
}

impl RackModule for Baronial {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if io.inputs[0].is_connected() {
            self.gate.update(io.inputs[0].voltages[0]);
        }
        if self.gate.new_trigger() {
            self.envelope.trigger();
        }
        let sr = args.sample_rate;
        let e = &mut self.envelope;
        e.set_attack_time(param_value(io, id::ATTACK, 1, 0.001, 4.999) * sr);
        e.set_decay_time(param_value(io, id::DECAY, 2, 0.001, 4.999) * sr);
        e.set_sustain_time(param_value(io, id::SUSTAIN_TIME, 3, 0.001, 4.999) * sr);
        e.set_release_time(param_value(io, id::RELEASE, 5, 0.001, 4.999) * sr);
        e.set_sustain_level(param_value(io, id::SUSTAIN_LEVEL, 4, 0.01, 0.99));
        e.attack_curved = io.params[id::ATTACK_CURVE] as i32 == 1;
        e.decay_curved = io.params[id::DECAY_CURVE] as i32 == 1;
        e.release_curved = io.params[id::RELEASE_CURVE] as i32 == 1;
        io.outputs[0].voltages[0] = e.step() * 5.0;
    }
}
