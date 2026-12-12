// SPDX-License-Identifier: GPL-3.0-or-later
//! Core Random: port of VCV Fundamental `Random` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Random voltages on an internal or external clock with stepped / linear / smooth /
//! exponential glides, trigger probability, spread, and sample-and-hold of an external input.

use crate::dsp::{crossfade, exp2_taylor5, powf_std, rescale, PulseGenerator, Random as Rng, SchmittTrigger, Timer};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

mod id {
    pub const RATE: usize = 0;
    pub const SHAPE: usize = 1;
    pub const OFFSET: usize = 2;
    pub const MODE: usize = 3;
    pub const PROB: usize = 4;
    pub const RAND: usize = 5;
    pub const RATE_CV: usize = 6;
    pub const SHAPE_CV: usize = 7;
    pub const PROB_CV: usize = 8;
    pub const RAND_CV: usize = 9;
    pub const IN_RATE: usize = 0;
    pub const IN_SHAPE: usize = 1;
    pub const IN_TRIG: usize = 2;
    pub const IN_EXT: usize = 3;
    pub const IN_PROB: usize = 4;
    pub const IN_RAND: usize = 5;
    pub const STEPPED: usize = 0;
    pub const LINEAR: usize = 1;
    pub const SMOOTH: usize = 2;
    pub const EXPO: usize = 3;
    pub const TRIG: usize = 4;
    pub const L_RATE: usize = 0;
    pub const L_SHAPE: usize = 1;
    pub const L_PROB: usize = 2;
    pub const L_RAND: usize = 3;
    pub const L_OFFSET: usize = 4;
}

const PCT: ParamSpec = ParamSpec::knob("", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0);
const fn cv(name: &'static str) -> ParamSpec {
    let mut p = PCT;
    p.name = name;
    p
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.random",
    name: "Core Random",
    family: "Core",
    description: "Random voltages with four glide shapes, probability and spread, or sample & hold",
    tags: &["random", "sample and hold", "clock", "poly"],
    hp: 9,
    params: &[
        // log2(0.002) .. log2(2000), default log2(2)
        ParamSpec::knob("Internal trigger rate", -8.965_784, 10.965_784, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Shape", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Offset", 0.0, 1.0, 0.0, &["Bipolar", "Unipolar"]),
        ParamSpec::knob("(removed mode)", 0.0, 1.0, 0.0),
        ParamSpec::knob("Trigger probability", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Random spread", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        cv("Internal trigger rate CV"),
        cv("Shape CV"),
        cv("Trigger probability CV"),
        cv("Random spread CV"),
    ],
    inputs: &["Rate", "Shape", "Trigger", "External", "Probability", "Randomness"],
    outputs: &["Stepped", "Linear", "Smooth", "Exponential", "Trigger"],
    lights: 5,
    origin: Origin { model: "Random", ..FUNDAMENTAL },
};

pub struct Random {
    last: [f32; 16],
    next: [f32; 16],
    /// Glide phase; waits at 1 until the next trigger.
    phase: f32,
    clock_freq: f32,
    clock_phase: f32,
    clock_timer: Timer,
    clock_trigger: SchmittTrigger,
    pulse: PulseGenerator,
    rng: Rng,
}

impl Default for Random {
    fn default() -> Self {
        Random {
            last: [0.0; 16],
            next: [0.0; 16],
            phase: 0.0,
            clock_freq: 0.0,
            clock_phase: 0.0,
            clock_timer: Timer::default(),
            clock_trigger: SchmittTrigger::default(),
            pulse: PulseGenerator::default(),
            rng: Rng::default(),
        }
    }
}

impl Random {
    fn trigger(&mut self, io: &mut ModuleIo, channels: usize, rand: f32, uni: bool) {
        let prob = (io.params[id::PROB] + io.inputs[id::IN_PROB].voltages[0] / 10.0 * io.params[id::PROB_CV]).clamp(0.0, 1.0);
        io.lights[id::L_RATE] = 3.0;
        if prob < 1.0 && self.rng.uniform() > prob {
            return;
        }
        self.last[..channels].copy_from_slice(&self.next[..channels]);
        if io.inputs[id::IN_EXT].is_connected() {
            let n = io.inputs[id::IN_EXT].channels();
            self.next[..n].copy_from_slice(&io.inputs[id::IN_EXT].voltages[..n]);
        } else {
            let mut v = 10.0 * self.rng.uniform();
            if !uni {
                v -= 5.0;
            }
            self.next[0] = crossfade(self.next[0], v, rand);
        }
        self.phase = 0.0;
        self.pulse.trigger(1e-3);
        io.lights[id::L_PROB] = 3.0;
    }
}

impl RackModule for Random {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let ext = io.inputs[id::IN_EXT].is_connected();
        let channels = io.inputs[id::IN_EXT].channels().max(1);
        let mut rand = 0.0;
        if !ext {
            rand = io.params[id::RAND] + io.inputs[id::IN_RAND].voltages[0] / 10.0 * io.params[id::RAND_CV];
            rand = rand.clamp(0.0, 1.0);
        }
        let uni = io.params[id::OFFSET] > 0.0;

        let dp;
        if io.inputs[id::IN_TRIG].is_connected() {
            self.clock_timer.process(args.sample_time);
            if self.clock_trigger.process_th(io.inputs[id::IN_TRIG].voltages[0], 0.1, 2.0) {
                self.clock_freq = 1.0 / self.clock_timer.time;
                self.clock_timer.reset();
                self.trigger(io, channels, rand, uni);
            }
            dp = (self.clock_freq * args.sample_time).min(0.5);
        } else {
            let rate = io.params[id::RATE] + io.inputs[id::IN_RATE].voltages[0] * io.params[id::RATE_CV];
            self.clock_freq = exp2_taylor5(rate);
            dp = (self.clock_freq * args.sample_time).min(0.5);
            self.clock_phase += dp;
            if self.clock_phase >= 1.0 {
                self.clock_phase -= 1.0;
                self.trigger(io, channels, rand, uni);
            }
        }
        self.phase = (self.phase + dp).min(1.0);

        let shape = (io.params[id::SHAPE] + io.inputs[id::IN_SHAPE].voltages[0] / 10.0 * io.params[id::SHAPE_CV]).clamp(0.0, 1.0);
        let phase = self.phase;
        let (last, next) = (&self.last, &self.next);
        let interp = |io: &mut ModuleIo, out: usize, v: f32| {
            for c in 0..channels {
                io.outputs[out].voltages[c] = rescale(v, 0.0, 1.0, last[c], next[c]);
            }
            io.outputs[out].set_channels(channels);
        };
        if io.outputs[id::STEPPED].is_connected() {
            // std::pow(float, int) is evaluated in double upstream
            let s = shape as f64;
            let steps = libm::ceil(s * s * 15.0 + 1.0) as f32;
            interp(io, id::STEPPED, libm::ceilf(phase * steps) / steps);
        }
        if io.outputs[id::LINEAR].is_connected() {
            let slope = 1.0 / shape;
            let v = if slope < 1e6 { (phase * slope).min(1.0) } else { 1.0 };
            interp(io, id::LINEAR, v);
        }
        if io.outputs[id::SMOOTH].is_connected() {
            let p = 1.0 / shape;
            let v = if p < 1e6 {
                let v = (phase * p).min(1.0);
                let v = libm::cos(core::f64::consts::PI * v as f64) as f32;
                (1.0 - v) / 2.0
            } else {
                1.0
            };
            interp(io, id::SMOOTH, v);
        }
        if io.outputs[id::EXPO].is_connected() {
            let b = libm::pow(shape as f64, 8.0) as f32;
            let v = if 0.999 < b {
                phase
            } else if 1e-20 < b {
                (powf_std(b, phase) - 1.0) / (b - 1.0)
            } else {
                1.0
            };
            interp(io, id::EXPO, v);
        }
        let pulse = self.pulse.process(args.sample_time);
        io.outputs[id::TRIG].voltages[0] = if pulse { 10.0 } else { 0.0 };

        io.set_smooth_light(id::L_RATE, 0.0, args.sample_time);
        io.set_smooth_light(id::L_PROB, 0.0, args.sample_time);
        io.lights[id::L_RAND] = rand;
        io.lights[id::L_SHAPE] = shape;
        io.lights[id::L_OFFSET] = uni as u8 as f32;
    }
    fn after_from_json(&mut self, io: &mut ModuleIo, rack_version: &str) {
        // Before 2.0 there were no CV attenuverters, and MODE picked relative (about 20%) or
        // absolute (100%) randomness.
        if major_version(rack_version) < 2 {
            for k in [id::RATE_CV, id::SHAPE_CV, id::PROB_CV, id::RAND_CV] {
                io.params[k] = 1.0;
            }
            let mode = io.params[id::MODE] as i32;
            io.params[id::RAND] = if mode == 0 { 0.2 } else { 1.0 };
            io.params[id::MODE] = 0.0;
        }
    }
}

/// Leading major number of a Rack version string ("" or unparsable = 0).
pub fn major_version(v: &str) -> u32 {
    v.split('.').next().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}
