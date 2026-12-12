// SPDX-License-Identifier: GPL-3.0-or-later
//! Core gate and voltage processors: ports of VCV Fundamental `Gates`, `Process` and `Rescale`
//! 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).

use alloc::collections::VecDeque;

use crate::dsp::{clamp, exp2_taylor5, BooleanTrigger, ClockDivider, PulseGenerator, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

#[inline]
fn gate(b: bool) -> f32 {
    if b {
        10.0
    } else {
        0.0
    }
}

// ---------------------------------------------------------------- Gates
pub static GATES_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.gates",
    name: "Core Gates",
    family: "Core",
    description: "Rise/fall triggers, flip-flop, fixed-length gate and delayed gate from any gate",
    tags: &["logic", "gate", "trigger", "delay", "poly"],
    hp: 6,
    params: &[
        // log2(1 ms) .. log2(10 s), default log2(100 ms)
        ParamSpec::knob("Gate length", -9.965_784, 3.321_928, -3.321_928).unit(" ms", 2.0, 1000.0, 0.0),
        ParamSpec::button("Reset flip/flop"),
    ],
    inputs: &["Gate length", "Gate", "Reset flip/flop"],
    outputs: &["Rising edge trigger", "Falling edge trigger", "Flip", "Flop", "Gate", "Delayed gate"],
    lights: 13,
    origin: Origin { model: "Gates", ..FUNDAMENTAL },
};

const MAX_EVENTS: usize = (1 << 10) - 1;

struct GateEngine {
    state: bool,
    reset_trigger: SchmittTrigger,
    rise: PulseGenerator,
    fall: PulseGenerator,
    flop: bool,
    gate_time: f32,
    /// (time, state) in increasing time order (upstream: std::map<double, bool>).
    events: VecDeque<(f64, bool)>,
}

impl Default for GateEngine {
    fn default() -> Self {
        GateEngine {
            state: false,
            reset_trigger: SchmittTrigger::default(),
            rise: PulseGenerator::default(),
            fall: PulseGenerator::default(),
            flop: false,
            gate_time: f32::INFINITY,
            events: VecDeque::with_capacity(MAX_EVENTS + 1),
        }
    }
}

pub struct Gates {
    time: f64,
    reset_button: BooleanTrigger,
    light_div: ClockDivider,
    engines: [GateEngine; 16],
}

impl Default for Gates {
    fn default() -> Self {
        Gates {
            time: 0.0,
            reset_button: BooleanTrigger::default(),
            light_div: ClockDivider::new(32),
            engines: core::array::from_fn(|_| GateEngine::default()),
        }
    }
}

impl RackModule for Gates {
    fn spec(&self) -> &'static ModuleSpec {
        &GATES_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[1].channels().max(1);
        let mut any = [false; 6];
        let reset_button = self.reset_button.process(io.params[1] > 0.0);
        let delay_on = io.outputs[5].is_connected();
        for c in 0..channels {
            let e = &mut self.engines[c];
            let input = io.inputs[1].voltages[c];
            let mut new_state = false;
            if e.state {
                if input <= 0.1 {
                    e.state = false;
                    e.fall.trigger(1e-3);
                    new_state = true;
                }
            } else if input >= 2.0 {
                e.state = true;
                e.rise.trigger(1e-3);
                e.flop ^= true;
                e.gate_time = 0.0;
                new_state = true;
            }
            let mut reset = reset_button;
            if e.reset_trigger.process_th(io.inputs[2].voltages[c], 0.1, 2.0) {
                reset = true;
            }
            if reset {
                e.flop = false;
                e.events.clear();
            }
            let rise = e.rise.process(args.sample_time);
            let fall = e.fall.process(args.sample_time);
            let o = &mut io.outputs;
            o[0].voltages[c] = gate(rise);
            o[1].voltages[c] = gate(fall);
            o[2].voltages[c] = gate(!e.flop);
            o[3].voltages[c] = gate(e.flop);
            any[0] |= rise;
            any[1] |= fall;
            any[2] |= !e.flop;
            any[3] |= e.flop;

            let pitch = io.params[0] + io.inputs[0].poly_voltage(c);
            let length = exp2_taylor5(pitch + 30.0) / 1_073_741_824.0;
            if e.gate_time.is_finite() {
                e.gate_time += args.sample_time;
                if reset || e.gate_time >= length {
                    e.gate_time = f32::INFINITY;
                }
            }
            let g = e.gate_time.is_finite();
            io.outputs[4].voltages[c] = gate(g);
            any[4] |= g;

            if delay_on {
                let delay_time = self.time - length as f64;
                // last event with time <= delay_time
                let n = e.events.partition_point(|&(t, _)| t <= delay_time);
                let delay_gate = if n > 0 { e.events[n - 1].1 } else { false };
                if new_state {
                    if e.events.len() >= MAX_EVENTS {
                        e.events.pop_front();
                    }
                    e.events.push_back((self.time, e.state));
                }
                io.outputs[5].voltages[c] = gate(delay_gate);
                any[5] |= delay_gate;
            }
        }
        self.time += args.sample_time as f64;
        for o in io.outputs.iter_mut() {
            o.set_channels(channels);
        }
        if self.light_div.process() {
            let t = args.sample_time * self.light_div.division as f32;
            io.lights[0] = (io.params[1] > 0.0) as u8 as f32;
            for k in 0..6 {
                io.set_smooth_light(1 + 2 * k, (any[k] && channels <= 1) as u8 as f32, t);
                io.set_smooth_light(2 + 2 * k, (any[k] && channels > 1) as u8 as f32, t);
            }
        }
    }
}

// ---------------------------------------------------------------- Process
pub static PROCESS_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.process",
    name: "Core Process",
    family: "Core",
    description: "Two-stage sample & hold, track & hold, hold & track, slew and glide",
    tags: &["sample and hold", "slew", "portamento", "poly"],
    hp: 6,
    params: &[
        // log2(1 ms) .. log2(10 s); minimum = no slew
        ParamSpec::knob("Slew", -9.965_784, 3.321_928, -9.965_784).unit(" ms/V", 2.0, 1000.0, 0.0),
        ParamSpec::button("Gate"),
    ],
    inputs: &["Slew", "Voltage", "Gate"],
    outputs: &["Sample & hold", "Sample & hold 2", "Track & hold", "Hold & track", "Slew", "Glide"],
    lights: 1,
    origin: Origin { model: "Process", ..FUNDAMENTAL },
};

#[derive(Clone, Copy, Default)]
struct Slew {
    value: f32,
}

impl Slew {
    #[inline]
    fn process(&mut self, input: f32, slew: f32) -> f32 {
        self.value += clamp(input - self.value, -slew, slew);
        self.value
    }
    #[inline]
    fn jump(&mut self, input: f32) {
        self.value = input;
    }
}

#[derive(Clone, Copy, Default)]
struct ProcEngine {
    state: bool,
    on_time: f32,
    sample1: f32,
    sample2: f32,
    sample1_f: Slew,
    sample2_f: Slew,
    hold: f32,
    slew_f: Slew,
    glide_f: Slew,
}

#[derive(Default)]
pub struct Process {
    engines: [ProcEngine; 16],
}

impl RackModule for Process {
    fn spec(&self) -> &'static ModuleSpec {
        &PROCESS_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[1].channels();
        let gate_button = io.params[1] > 0.0;
        let mut slew_p = io.params[0];
        if slew_p <= libm::log2f(1e-3) {
            slew_p = f32::NEG_INFINITY;
        }
        for c in 0..channels {
            let e = &mut self.engines[c];
            let input = io.inputs[1].voltages[c];
            let gv = io.inputs[2].poly_voltage(c);
            let mut slew = f32::INFINITY;
            if slew_p.is_finite() {
                let pitch = slew_p + io.inputs[0].poly_voltage(c);
                slew = exp2_taylor5(-pitch + 30.0) / 1_073_741_824.0;
            }
            let d = slew * args.sample_time;
            if !e.state {
                if gv >= 2.0 || gate_button {
                    e.state = true;
                    e.on_time = 0.0;
                    e.hold = input;
                    e.sample2 = e.sample1;
                    e.sample1 = input;
                }
            } else if gv <= 0.1 && !gate_button {
                e.state = false;
                e.hold = input;
            }
            let tr = if e.state { e.hold } else { input };
            let ht = if e.state { input } else { e.hold };
            if e.state {
                e.slew_f.jump(input);
                e.on_time += args.sample_time;
            } else {
                e.slew_f.process(input, d);
            }
            if e.state && e.on_time > 1e-3 {
                e.glide_f.process(input, d);
            } else {
                e.glide_f.jump(input);
            }
            let o = &mut io.outputs;
            o[0].voltages[c] = e.sample1_f.process(e.sample1, d);
            o[1].voltages[c] = e.sample2_f.process(e.sample2, d);
            o[2].voltages[c] = tr;
            o[3].voltages[c] = ht;
            o[4].voltages[c] = e.slew_f.value;
            o[5].voltages[c] = e.glide_f.value;
        }
        for o in io.outputs.iter_mut() {
            o.set_channels(channels);
        }
        io.lights[0] = gate_button as u8 as f32;
    }
}

// ---------------------------------------------------------------- Rescale
pub static RESCALE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.rescale",
    name: "Core Rescale",
    family: "Core",
    description: "Gain, offset and min/max limits with clip or fold (reflect) at each bound",
    tags: &["utility", "attenuverter", "limiter", "wavefolder", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Gain", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Offset", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Maximum", -10.0, 10.0, 10.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Minimum", -10.0, 10.0, -10.0).unit(" V", 0.0, 1.0, 0.0),
    ],
    inputs: &["Signal"],
    outputs: &["Signal"],
    lights: 4,
    origin: Origin { model: "Rescale", ..FUNDAMENTAL },
};

pub struct Rescale {
    /// Gain range multiplier (menu: 1x, 10x, 100x...).
    pub multiplier: f32,
    pub reflect_min: bool,
    pub reflect_max: bool,
    light_div: ClockDivider,
}

impl Default for Rescale {
    fn default() -> Self {
        Rescale { multiplier: 1.0, reflect_min: false, reflect_max: false, light_div: ClockDivider::new(16) }
    }
}

#[inline]
fn fmin_ps(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
#[inline]
fn fmax_ps(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

impl RackModule for Rescale {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &RESCALE_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.multiplier = 1.0;
        self.reflect_min = false;
        self.reflect_max = false;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(1);
        let gain = io.params[0] * self.multiplier;
        let offset = io.params[1];
        let max = io.params[2];
        let min = io.params[3];
        let (mut max_light, mut min_light) = (false, false);
        let light = self.light_div.process();
        for c in 0..channels.div_ceil(4) * 4 {
            let mut x = io.inputs[0].voltages[c];
            x *= gain;
            x += offset;
            if light && c < channels {
                min_light |= x <= min;
                max_light |= x >= max;
            }
            if max <= min {
                x = min;
            } else if self.reflect_min && self.reflect_max {
                let range = max - min;
                x = (x - min) / range;
                let a = x + 1.0;
                x = a - libm::floorf(a / 2.0) * 2.0 - 1.0;
                x = x.abs();
                x = x * range + min;
            } else if self.reflect_min {
                x = (x - min).abs() + min;
                x = fmin_ps(x, max);
            } else if self.reflect_max {
                x = max - (max - x).abs();
                x = fmax_ps(x, min);
            } else {
                x = fmin_ps(x, max);
                x = fmax_ps(x, min);
            }
            io.outputs[0].voltages[c] = x;
        }
        io.outputs[0].set_channels(channels);
        if light {
            let t = args.sample_time * self.light_div.division as f32;
            io.set_smooth_light(0, (max_light && channels <= 1) as u8 as f32, t);
            io.set_smooth_light(1, (max_light && channels > 1) as u8 as f32, t);
            io.set_smooth_light(2, (min_light && channels <= 1) as u8 as f32, t);
            io.set_smooth_light(3, (min_light && channels > 1) as u8 as f32, t);
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(m) = j.get("multiplier").and_then(|v| v.as_f64()) {
            self.multiplier = m as f32;
        }
        if let Some(b) = j.get("reflectMin").and_then(|v| v.as_bool()) {
            self.reflect_min = b;
        }
        if let Some(b) = j.get("reflectMax").and_then(|v| v.as_bool()) {
            self.reflect_max = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "multiplier": self.multiplier, "reflectMin": self.reflect_min, "reflectMax": self.reflect_max }))
    }
}
