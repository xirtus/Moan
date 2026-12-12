// SPDX-License-Identifier: GPL-3.0-or-later
//! Augur Delta: port of Aria Salvatrice `Darius` (Copyright (C) 2020 Aria Salvatrice,
//! GPL-3.0-or-later, https://github.com/AriaSalvatrice/AriaModules): an 8-step branching
//! sequencer. Each step walks one level down a 36-node triangle, choosing up or down by a
//! per-node probability, with seedable randomness, quantizer, slide and per-node gates.
//!
//! Upstream runs its logic every 32 samples (slide and the 1 ms reset delay advance by one
//! sample time per tick, so they run 32x longer than labelled); kept as is. The LCD and the
//! clipboard "portable sequence" are panel features and live in our UI instead.

use core::sync::atomic::{AtomicU64, Ordering};

use super::quantizer;
use crate::dsp::{crossfade, rescale, PulseGenerator, Random, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const STEP_STARTS: [usize; 9] = [0, 1, 3, 6, 10, 15, 21, 28, 36];

mod p {
    pub const CV: usize = 0;
    pub const ROUTE: usize = 36;
    pub const STEP: usize = 72;
    pub const RUN: usize = 73;
    pub const RESET: usize = 74;
    pub const STEPCOUNT: usize = 75;
    pub const RANDCV: usize = 76;
    pub const RANDROUTE: usize = 77;
    pub const RANGE: usize = 78;
    pub const SEED_MODE: usize = 79;
    pub const STEPFIRST: usize = 80;
    pub const MIN: usize = 81;
    pub const MAX: usize = 82;
    pub const SLIDE: usize = 83;
    pub const QUANTIZE: usize = 84;
    pub const KEY: usize = 85;
    pub const SCALE: usize = 86;
}

mod i {
    pub const RUN: usize = 0;
    pub const RESET: usize = 1;
    pub const STEP: usize = 2;
    pub const STEP_BACK: usize = 3;
    pub const STEP_UP: usize = 4;
    pub const STEP_DOWN: usize = 5;
    pub const SEED: usize = 6;
    pub const EXT_SCALE: usize = 7;
}

const OUT_CV: usize = 36;
const OUT_GLOBAL_GATE: usize = 37;
const CV_LIGHT: usize = 0;
const GATE_LIGHT: usize = 36;
const SEED_LIGHT: usize = 72;

const PARAMS: [ParamSpec; 87] = {
    let mut a = [ParamSpec::knob("", 0.0, 1.0, 0.0); 87];
    let mut k = 0;
    while k < 36 {
        a[p::CV + k] = ParamSpec::knob("CV", 0.0, 10.0, 5.0);
        a[p::ROUTE + k] = ParamSpec::knob("Random route", 0.0, 1.0, 0.5);
        k += 1;
    }
    a[p::STEP] = ParamSpec::button("Step");
    a[p::RUN] = ParamSpec::switch("Run", 0.0, 1.0, 1.0, &["Stopped", "Running"]);
    a[p::RESET] = ParamSpec::button("Reset");
    a[p::STEPCOUNT] = ParamSpec::knob("Last step", 1.0, 8.0, 8.0).snapped();
    a[p::RANDCV] = ParamSpec::button("Randomize CV knobs");
    a[p::RANDROUTE] = ParamSpec::button("Randomize route knobs");
    a[p::RANGE] = ParamSpec::switch("Voltage range", 0.0, 1.0, 0.0, &["0..10 V", "-5..5 V"]);
    a[p::SEED_MODE] = ParamSpec::switch("New seed on", 0.0, 1.0, 0.0, &["First node", "All nodes"]);
    a[p::STEPFIRST] = ParamSpec::knob("First step", 1.0, 8.0, 1.0).snapped();
    a[p::MIN] = ParamSpec::knob("Minimum CV/note", 0.0, 10.0, 3.0);
    a[p::MAX] = ParamSpec::knob("Maximum CV/note", 0.0, 10.0, 5.0);
    a[p::SLIDE] = ParamSpec::knob("Slide", 0.0, 10.0, 0.0);
    a[p::QUANTIZE] = ParamSpec::switch("Output", 0.0, 1.0, 1.0, &["Precise CV", "Quantized V/oct"]);
    a[p::KEY] = ParamSpec::switch("Key", 0.0, 11.0, 0.0, &quantizer::KEY_NAMES);
    a[p::SCALE] = ParamSpec::switch("Scale", 0.0, 16.0, 2.0, &quantizer::SCALE_NAMES);
    a
};

const GATE_NAMES: [&str; 38] = [
    "Gate 1", "Gate 2.1", "Gate 2.2", "Gate 3.1", "Gate 3.2", "Gate 3.3", "Gate 4.1", "Gate 4.2", "Gate 4.3", "Gate 4.4", "Gate 5.1",
    "Gate 5.2", "Gate 5.3", "Gate 5.4", "Gate 5.5", "Gate 6.1", "Gate 6.2", "Gate 6.3", "Gate 6.4", "Gate 6.5", "Gate 6.6", "Gate 7.1",
    "Gate 7.2", "Gate 7.3", "Gate 7.4", "Gate 7.5", "Gate 7.6", "Gate 7.7", "Gate 8.1", "Gate 8.2", "Gate 8.3", "Gate 8.4", "Gate 8.5",
    "Gate 8.6", "Gate 8.7", "Gate 8.8", "CV", "Global gate",
];

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.augur.delta",
    name: "Augur Delta",
    family: "Augur",
    description: "8-step branching sequencer: each step walks down a 36-node triangle by per-node odds, with seed, quantizer, slide and a gate per node",
    tags: &["sequencer", "random", "quantizer"],
    hp: 32,
    params: &PARAMS,
    inputs: &["Run", "Reset", "Step", "Step back", "Step up", "Step down", "Random seed", "External scale"],
    outputs: &GATE_NAMES,
    lights: 73,
    origin: Origin { plugin: "AriaSalvatrice", model: "Darius", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2020 Aria Salvatrice" },
};

use super::prng::Prng;

static INSTANCE: AtomicU64 = AtomicU64::new(0);

pub struct Darius {
    rng: Random,
    running: bool,
    stepped_forward: bool,
    stepped_back: bool,
    force_up: bool,
    force_down: bool,
    lights_reset: bool,
    scale: [bool; 12],
    step_first: i32,
    step_last: i32,
    step: i32,
    node: i32,
    last_node: i32,
    last_gate: i32,
    path: [i32; 8],
    random_seed: f32,
    slide_duration: f32,
    slide_counter: f32,
    last_output: f32,
    probabilities: [f32; 36],
    reset_delay: f32,
    step_up_trig: SchmittTrigger,
    step_down_trig: SchmittTrigger,
    step_back_trig: SchmittTrigger,
    step_fwd_trig: SchmittTrigger,
    step_button_trig: SchmittTrigger,
    run_trig: SchmittTrigger,
    reset_cv_trig: SchmittTrigger,
    reset_button_trig: SchmittTrigger,
    rand_cv_trig: SchmittTrigger,
    rand_route_trig: SchmittTrigger,
    manual_step: PulseGenerator,
    display_div: u32,
    process_div: u32,
    prng: Prng,
}

impl Default for Darius {
    fn default() -> Self {
        let n = INSTANCE.fetch_add(1, Ordering::Relaxed);
        let mut rng = Random::new(0x5EED_0000 ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15), 0xDA21_0500 ^ n);
        for _ in 0..100 {
            rng.uniform();
        }
        Darius {
            rng,
            running: true,
            stepped_forward: false,
            stepped_back: false,
            force_up: false,
            force_down: false,
            lights_reset: false,
            scale: [false; 12],
            step_first: 1,
            step_last: 8,
            step: 0,
            node: 0,
            last_node: 0,
            last_gate: 0,
            path: [0, -1, -1, -1, -1, -1, -1, -1],
            random_seed: 0.0,
            slide_duration: 0.0,
            slide_counter: 0.0,
            last_output: 0.0,
            probabilities: [0.0; 36],
            reset_delay: -1.0,
            step_up_trig: SchmittTrigger::default(),
            step_down_trig: SchmittTrigger::default(),
            step_back_trig: SchmittTrigger::default(),
            step_fwd_trig: SchmittTrigger::default(),
            step_button_trig: SchmittTrigger::default(),
            run_trig: SchmittTrigger::default(),
            reset_cv_trig: SchmittTrigger::default(),
            reset_button_trig: SchmittTrigger::default(),
            rand_cv_trig: SchmittTrigger::default(),
            rand_route_trig: SchmittTrigger::default(),
            manual_step: PulseGenerator::default(),
            display_div: 0,
            process_div: 0,
            prng: Prng::default(),
        }
    }
}

fn up_child(parent: i32) -> i32 {
    match parent {
        0 => 1,
        1 => 3,
        2 => 4,
        3..=5 => parent + 3,
        6..=9 => parent + 4,
        10..=14 => parent + 5,
        15..=20 => parent + 6,
        21..=27 => parent + 7,
        _ => 0,
    }
}

impl Darius {
    fn reset_path(&mut self) {
        self.path = [0, -1, -1, -1, -1, -1, -1, -1];
    }

    fn refresh_seed(&mut self, io: &ModuleIo) {
        let seed_in = &io.inputs[i::SEED];
        if seed_in.is_connected() && seed_in.voltage(0) != 0.0 {
            self.random_seed = seed_in.voltage(0);
        } else {
            self.random_seed = self.rng.uniform();
        }
    }

    fn reset(&mut self, io: &mut ModuleIo) {
        self.step = 0;
        self.node = 0;
        self.last_node = 0;
        self.lights_reset = true;
        self.reset_path();
        for k in 0..36 {
            io.outputs[k].set_voltage(0.0, 0);
        }
        self.reset_delay = 0.0;
    }

    fn set_step_status(&mut self, io: &mut ModuleIo) {
        self.step_first = libm::roundf(io.params[p::STEPFIRST]) as i32;
        self.step_last = libm::roundf(io.params[p::STEPCOUNT]) as i32;
        if self.step_first > self.step_last {
            self.step_first = self.step_last;
        }
        let cv_out = io.outputs[OUT_CV].voltage(0);
        if self.running {
            let mut accepted = false;
            if self.step_fwd_trig.process(io.inputs[i::STEP].voltage_sum()) {
                self.step += 1;
                self.stepped_forward = true;
                accepted = true;
                self.slide_counter = 0.0;
                self.last_output = cv_out;
            }
            if self.step_up_trig.process(io.inputs[i::STEP_UP].voltage_sum()) && !accepted {
                self.step += 1;
                self.force_up = true;
                self.stepped_forward = true;
                accepted = true;
                self.slide_counter = 0.0;
                self.last_output = cv_out;
            }
            if self.step_down_trig.process(io.inputs[i::STEP_DOWN].voltage_sum()) && !accepted {
                self.step += 1;
                self.force_down = true;
                self.stepped_forward = true;
                accepted = true;
                self.slide_counter = 0.0;
                self.last_output = cv_out;
            }
            if self.step_back_trig.process(io.inputs[i::STEP_BACK].voltage_sum()) && self.step > 0 && !accepted {
                self.step -= 1;
                self.stepped_back = true;
                self.slide_counter = 0.0;
                self.last_output = cv_out;
            }
        }
        if self.step_button_trig.process(io.params[p::STEP]) {
            self.step += 1;
            self.stepped_forward = true;
            self.slide_counter = 0.0;
            self.last_output = cv_out;
            self.manual_step.trigger(1e-3);
        }
        self.last_gate = self.node;
        if self.step >= self.step_last || self.step < self.step_first - 1 {
            self.step = 0;
            self.node = 0;
            self.last_node = 0;
            self.reset_path();
            self.lights_reset = true;
            self.slide_counter = 0.0;
            self.last_output = cv_out;
            for _ in 0..self.step_first - 1 {
                self.step += 1;
                self.node_forward(io);
            }
        }
    }

    fn update_routes(&mut self, io: &ModuleIo) {
        let r = |k: usize| io.params[p::ROUTE + k];
        let pr = &mut self.probabilities;
        pr[0] = 1.0;
        pr[1] = 1.0 - r(0);
        pr[2] = r(0);
        // Rows 3..8: first = parent0 * (1 - r), middle = up + down, last = parentN * r.
        for row in 2..8 {
            let start = STEP_STARTS[row];
            let pstart = STEP_STARTS[row - 1];
            let n = row + 1;
            for k in 0..n {
                let node = start + k;
                pr[node] = if k == 0 {
                    pr[pstart] * (1.0 - r(pstart))
                } else if k == n - 1 {
                    pr[pstart + k - 1] * r(pstart + k - 1)
                } else {
                    (pr[pstart + k - 1] * r(pstart + k - 1)) + (pr[pstart + k] * (1.0 - r(pstart + k)))
                };
            }
        }
    }

    fn set_slide(&mut self, io: &ModuleIo) {
        self.slide_duration = io.params[p::SLIDE];
        if self.slide_duration > 0.00001 {
            self.slide_duration = rescale(self.slide_duration, 0.0, 10.0, -3.0, 1.0);
            self.slide_duration = libm::pow(10.0, self.slide_duration as f64) as f32;
        } else {
            self.slide_duration = 0.0;
        }
    }

    fn node_forward(&mut self, io: &ModuleIo) {
        self.stepped_forward = false;
        if self.step == 1 {
            self.refresh_seed(io);
            self.prng.init(self.random_seed, self.random_seed);
        } else if io.params[p::SEED_MODE] == 1.0 && io.inputs[i::SEED].is_connected() {
            self.refresh_seed(io);
            self.prng.init(self.random_seed, self.random_seed);
        }
        if self.step == 0 {
            self.node = 0;
            self.lights_reset = true;
        } else if self.force_up || self.force_down {
            if self.force_up {
                self.node = if self.step == 1 { 1 } else { self.node + self.step };
                self.force_up = false;
            }
            if self.force_down {
                self.node = if self.step == 1 { 2 } else { self.node + self.step + 1 };
                self.force_down = false;
            }
        } else if self.prng.uniform() < io.params[p::ROUTE + self.last_node as usize] {
            self.node = self.node + self.step + 1;
        } else {
            self.node = self.node + self.step;
        }
        self.path[self.step as usize] = self.node;
        self.last_node = self.node;
    }

    fn node_back(&mut self) {
        self.lights_reset = true;
        self.node = self.path[self.step as usize];
        if self.step < 7 {
            self.path[self.step as usize + 1] = -1;
        }
        self.last_node = self.node;
    }

    fn update_scale(&mut self, io: &ModuleIo) {
        let ext = &io.inputs[i::EXT_SCALE];
        if ext.is_connected() {
            for k in 0..12 {
                self.scale[k] = ext.voltage(k) > 0.1;
            }
        } else {
            self.scale = quantizer::valid_notes_in_scale_key(io.params[p::SCALE] as i32, io.params[p::KEY] as i32);
        }
    }

    fn send_gate_output(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let manual = self.manual_step.process(args.sample_time);
        let conn = |k: usize| io.inputs[k].is_connected();
        let node = self.node as usize;
        if conn(i::STEP) || conn(i::STEP_BACK) || conn(i::STEP_UP) || conn(i::STEP_DOWN) {
            let sum = |k: usize| io.inputs[k].voltage_sum();
            let mut out = sum(i::STEP);
            for k in [i::STEP_BACK, i::STEP_UP, i::STEP_DOWN] {
                if sum(k) > out {
                    out = sum(k);
                }
            }
            io.outputs[node].set_voltage(out, 0);
            io.outputs[OUT_GLOBAL_GATE].set_voltage(out, 0);
        } else {
            io.outputs[self.last_gate as usize].set_voltage(0.0, 0);
            io.outputs[node].set_voltage(10.0, 0);
            io.outputs[OUT_GLOBAL_GATE].set_voltage(if manual { 10.0 } else { 0.0 }, 0);
        }
    }

    fn set_voltage_output(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let prm = |k: usize| io.params[k];
        let mut out = prm(p::CV + self.node as usize);
        if prm(p::QUANTIZE) == 0.0 {
            out = if prm(p::RANGE) == 0.0 {
                rescale(out, 0.0, 10.0, prm(p::MIN), prm(p::MAX))
            } else {
                rescale(out, 0.0, 10.0, prm(p::MIN) - 5.0, prm(p::MAX) - 5.0)
            };
        } else {
            out = if prm(p::RANGE) == 0.0 {
                rescale(out, 0.0, 10.0, prm(p::MIN) - 4.0, prm(p::MAX) - 4.0)
            } else {
                rescale(out, 0.0, 10.0, prm(p::MIN) - 5.0, prm(p::MAX) - 5.0)
            };
            out = quantizer::quantize(out, &self.scale);
        }
        if self.slide_duration > 0.0 && self.slide_duration > self.slide_counter {
            out = crossfade(self.last_output, out, self.slide_counter / self.slide_duration);
            self.slide_counter += args.sample_time;
        }
        io.outputs[OUT_CV].set_voltage(out, 0);
    }

    fn update_lights(&mut self, io: &mut ModuleIo) {
        io.lights[SEED_LIGHT] = if io.inputs[i::SEED].voltage(0) == 0.0 { 0.0 } else { 1.0 };
        if self.lights_reset {
            for k in 0..36 {
                io.lights[CV_LIGHT + k] = 0.0;
            }
            let first = (io.params[p::STEPFIRST] as i32).clamp(0, 8) as usize;
            for k in 0..8 {
                let n = self.path[k];
                if n >= 0 {
                    io.lights[CV_LIGHT + n as usize] = if (n as usize) < STEP_STARTS[first] { 0.3 } else { 1.0 };
                }
            }
            self.lights_reset = false;
        }
        let cur = self.path[self.step.clamp(0, 7) as usize];
        if cur >= 0 {
            io.lights[CV_LIGHT + cur as usize] = 1.0;
        }
        for row in 0..8 {
            let on = self.step_first <= row as i32 + 1 && self.step_last >= row as i32 + 1;
            for k in STEP_STARTS[row]..STEP_STARTS[row + 1] {
                let b = if on && self.probabilities[k] != 0.0 { 1.0 } else { 0.0 };
                io.lights[GATE_LIGHT + k] = b;
            }
        }
    }

    /// Node index of the child reached by going up from `parent` (for UI path drawing).
    pub fn up_child(parent: i32) -> i32 {
        up_child(parent)
    }
}

impl RackModule for Darius {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.step = 0;
        self.node = 0;
        self.last_node = 0;
        self.reset_path();
        self.lights_reset = true;
        self.reset_delay = 0.0;
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        self.process_div += 1;
        if self.process_div >= 32 {
            self.process_div = 0;
            if self.rand_cv_trig.process(io.params[p::RANDCV]) {
                for k in 0..36 {
                    io.params[p::CV + k] = self.rng.uniform() * 10.0;
                }
            }
            if self.rand_route_trig.process(io.params[p::RANDROUTE]) {
                for k in 0..36 {
                    io.params[p::ROUTE + k] = self.rng.uniform();
                }
            }
            let reset_cv = self.reset_cv_trig.process(io.inputs[i::RESET].voltage_sum());
            if reset_cv || self.reset_button_trig.process(io.params[p::RESET]) {
                self.reset(io);
            }
            if self.reset_delay >= 0.0 {
                self.reset_delay += args.sample_time;
                if self.reset_delay >= 0.001 {
                    self.reset_delay = -1.0;
                } else {
                    return;
                }
            }
            {
                if self.run_trig.process(io.inputs[i::RUN].voltage_sum()) {
                    self.running = !self.running;
                    io.params[p::RUN] = if self.running { 1.0 } else { 0.0 };
                }
                self.running = io.params[p::RUN] != 0.0;
                self.set_step_status(io);
                self.update_routes(io);
                self.set_slide(io);
                if self.stepped_forward {
                    self.node_forward(io);
                }
                if self.stepped_back {
                    // Upstream never clears steppedBack, so this re-runs every tick afterwards.
                    self.node_back();
                }
                self.update_scale(io);
                self.send_gate_output(io, args);
                self.set_voltage_output(io, args);
            }
        }
        self.display_div += 1;
        if self.display_div >= 512 {
            self.display_div = 0;
            self.update_lights(io);
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "step": self.step,
            "node": self.node,
            "lastNode": self.last_node,
            "lastGate": self.last_gate,
            "pathTraveled": self.path,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let int = |k: &str| j.get(k).and_then(|v| v.as_i64()).map(|v| v as i32);
        if let Some(v) = int("step") {
            self.step = v.clamp(0, 7);
        }
        if let Some(v) = int("node") {
            self.node = v.clamp(0, 35);
        }
        if let Some(v) = int("lastNode") {
            self.last_node = v.clamp(0, 35);
        }
        if let Some(v) = int("lastGate") {
            self.last_gate = v.clamp(0, 35);
        }
        if let Some(a) = j.get("pathTraveled").and_then(|v| v.as_array()) {
            for (k, v) in a.iter().take(8).enumerate() {
                if let Some(n) = v.as_i64() {
                    self.path[k] = (n as i32).clamp(-1, 35);
                }
            }
        }
        self.lights_reset = true;
    }
}
