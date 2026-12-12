// SPDX-License-Identifier: GPL-3.0-or-later
//! Core ADSR: port of VCV Fundamental `ADSR` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Exponential-segment envelope (attack aims at 1.2 so it reaches 1 quickly) with CV over every
//! stage, retrigger input and a push button. Times run 1 ms to 10 s.

use crate::dsp::{simdmath, ClockDivider, SchmittTriggerLane};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

mod id {
    pub const ATTACK: usize = 0;
    pub const ATTACK_CV: usize = 4;
    pub const PUSH: usize = 8;
    pub const IN_ATTACK: usize = 0;
    pub const IN_GATE: usize = 4;
    pub const IN_RETRIG: usize = 5;
    pub const OUT_ENV: usize = 0;
    pub const L_ATTACK: usize = 0;
    pub const L_PUSH: usize = 4;
}

const MIN_TIME: f32 = 1e-3;
const MAX_TIME: f32 = 10.0;
const LAMBDA_BASE: f32 = MAX_TIME / MIN_TIME;
const ATT_TARGET: f32 = 1.2;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.adsr",
    name: "Core ADSR",
    family: "Core",
    description: "Snappy exponential envelope with CV over every stage and retrigger",
    tags: &["envelope", "adsr", "poly"],
    hp: 9,
    params: &[
        ParamSpec::knob("Attack", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
        ParamSpec::knob("Decay", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
        ParamSpec::knob("Sustain", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Release", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
        ParamSpec::knob("Attack CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Decay CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sustain CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Release CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::button("Push"),
    ],
    inputs: &["Attack", "Decay", "Sustain", "Release", "Gate", "Retrigger"],
    outputs: &["Envelope"],
    lights: 5,
    origin: Origin { model: "ADSR", ..FUNDAMENTAL },
};

pub struct Adsr {
    gate: [bool; 16],
    attacking: [bool; 16],
    env: [f32; 16],
    trigger: [SchmittTriggerLane; 16],
    cv_divider: ClockDivider,
    attack_lambda: [f32; 16],
    decay_lambda: [f32; 16],
    release_lambda: [f32; 16],
    sustain: [f32; 16],
    light_divider: ClockDivider,
}

impl Default for Adsr {
    fn default() -> Self {
        Adsr {
            gate: [false; 16],
            attacking: [false; 16],
            env: [0.0; 16],
            trigger: [SchmittTriggerLane::default(); 16],
            cv_divider: ClockDivider::new(16),
            attack_lambda: [0.0; 16],
            decay_lambda: [0.0; 16],
            release_lambda: [0.0; 16],
            sustain: [0.0; 16],
            light_divider: ClockDivider::new(128),
        }
    }
}

#[inline]
fn lambda(stage: f32) -> f32 {
    simdmath::pow_scalar_base(LAMBDA_BASE, -stage) / MIN_TIME
}

impl RackModule for Adsr {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        // Patches saved before the CV attenuators existed get them at 100%.
        io.params[id::ATTACK_CV..id::ATTACK_CV + 4].fill(1.0);
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[id::IN_GATE].channels().max(1);
        // Upstream works in SIMD groups of 4, so the unused lanes of the last group run too.
        let lanes = channels.div_ceil(4) * 4;

        if self.cv_divider.process() {
            let p: [f32; 4] = core::array::from_fn(|k| io.param(id::ATTACK + k));
            let cv: [f32; 4] = core::array::from_fn(|k| io.param(id::ATTACK_CV + k));
            for c in 0..lanes {
                let v: [f32; 4] = core::array::from_fn(|k| {
                    (p[k] + io.inputs[id::IN_ATTACK + k].poly_voltage(c) / 10.0 * cv[k]).clamp(0.0, 1.0)
                });
                self.attack_lambda[c] = lambda(v[0]);
                self.decay_lambda[c] = lambda(v[1]);
                self.release_lambda[c] = lambda(v[3]);
                self.sustain[c] = v[2];
            }
        }

        let push = io.param(id::PUSH) > 0.0;
        for c in 0..lanes {
            let old_gate = self.gate[c];
            self.gate[c] = push || io.inputs[id::IN_GATE].voltage(c) >= 1.0;
            self.attacking[c] |= self.gate[c] && !old_gate;
            self.attacking[c] |= self.trigger[c].process(io.inputs[id::IN_RETRIG].poly_voltage(c));
            self.attacking[c] &= self.gate[c];

            let (target, lambda) = if self.attacking[c] {
                (ATT_TARGET, self.attack_lambda[c])
            } else if self.gate[c] {
                (self.sustain[c], self.decay_lambda[c])
            } else {
                (0.0, self.release_lambda[c])
            };
            self.env[c] += (target - self.env[c]) * lambda * args.sample_time;
            self.attacking[c] &= self.env[c] < 1.0;
            io.outputs[id::OUT_ENV].voltages[c] = 10.0 * self.env[c];
        }
        io.outputs[id::OUT_ENV].set_channels(channels);

        if self.light_divider.process() {
            let mut l = [false; 4];
            let mut any_gate = false;
            for c in 0..lanes {
                const EPS: f32 = 0.01;
                let (g, a, e, s) = (self.gate[c], self.attacking[c], self.env[c], self.sustain[c]);
                let sustaining = s <= e && e < s + EPS;
                let resting = e < EPS;
                l[0] |= g && a;
                l[1] |= g && !a && !sustaining;
                l[2] |= g && !a && sustaining;
                l[3] |= !g && !resting;
                any_gate |= g;
            }
            for (k, on) in l.into_iter().enumerate() {
                io.lights[id::L_ATTACK + k] = on as u8 as f32;
            }
            io.lights[id::L_PUSH] = any_gate as u8 as f32;
        }
    }
}
