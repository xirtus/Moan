// SPDX-License-Identifier: GPL-3.0-or-later
//! Tide Twin: port of MSM `DualDelay` (Copyright (c) 2019 Michael Struggl, MIT licence,
//! https://github.com/netboy3/MSM-vcvrack-plugin; based on VCV Fundamental Delay by Andrew
//! Belt). Two tape-style delays with free time or clock-synced divisions, feedback,
//! cross-feed, low/high-pass on the repeats, clear, and soft limiting.

use crate::dsp::ringbuffer::DoubleRingBuffer;
use crate::dsp::speex::SampleRateConverter;
use crate::dsp::{crossfade, RcFilter, SchmittTrigger, Timer};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const HISTORY_SIZE: usize = 1 << 21;

mod p {
    pub const SYNC: usize = 0; // + side
    pub const TIME: usize = 2;
    pub const FEEDBACK: usize = 4;
    pub const LP_A: usize = 6;
    pub const HP_A: usize = 7;
    pub const LP_B: usize = 8;
    pub const HP_B: usize = 9;
    pub const MIX: usize = 10;
    pub const LEVEL: usize = 12;
    pub const CROSSFEED: usize = 14;
    pub const CLEAR: usize = 16;
}

mod i {
    pub const CLOCK: usize = 0;
    pub const TIME: usize = 1;
    pub const FEEDBACK: usize = 3;
    pub const LP_A: usize = 5;
    pub const HP_A: usize = 6;
    pub const LP_B: usize = 7;
    pub const HP_B: usize = 8;
    pub const MIX: usize = 9;
    pub const IN: usize = 11;
    pub const _LEVEL_CV: usize = 13;
    pub const CLEAR: usize = 15;
}

const DIVISIONS: [f32; 25] = [
    0.02083, 0.03125, 0.04688, 0.04166, 0.0625, 0.09375, 0.08333, 0.125, 0.1875, 0.16666, 0.25, 0.375, 0.33333, 0.5, 0.75, 0.66666, 1.0, 1.5,
    1.33332, 2.0, 3.0, 4.0, 8.0, 16.0, 32.0,
];

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tide.twin",
    name: "Tide Twin",
    family: "Tide",
    description: "Two tape-style delays with free or clock-synced time, feedback, cross-feed, low/high-pass on the repeats and clear",
    tags: &["delay", "effect", "stereo", "clock sync"],
    hp: 20,
    params: &[
        ParamSpec::switch("Sync A", 0.0, 1.0, 0.0, &["Free", "Clock"]),
        ParamSpec::switch("Sync B", 0.0, 1.0, 0.0, &["Free", "Clock"]),
        ParamSpec::knob("Time A", 0.0, 1.0, 0.6748).unit(" ms", 10.0 / 1e-3, 1.0, 0.0),
        ParamSpec::knob("Time B", 0.0, 1.0, 0.6748).unit(" ms", 10.0 / 1e-3, 1.0, 0.0),
        ParamSpec::knob("Feedback A", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Feedback B", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Low-pass A", 0.0, 1.0, 1.0).unit(" Hz", 10.0, 1e3, 0.0),
        ParamSpec::knob("High-pass A", 0.0, 1.0, 0.0).unit(" Hz", 10.0, 1e3, 0.0),
        ParamSpec::knob("Low-pass B", 0.0, 1.0, 1.0).unit(" Hz", 10.0, 1e3, 0.0),
        ParamSpec::knob("High-pass B", 0.0, 1.0, 0.0).unit(" Hz", 10.0, 1e3, 0.0),
        ParamSpec::knob("Dry/wet A", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Dry/wet B", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Level A", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Level B", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Cross-feed A", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Cross-feed B", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::button("Clear A"),
        ParamSpec::button("Clear B"),
    ],
    inputs: &[
        "Clock",
        "Time A",
        "Time B",
        "Feedback A",
        "Feedback B",
        "Low-pass A",
        "High-pass A",
        "Low-pass B",
        "High-pass B",
        "Dry/wet A",
        "Dry/wet B",
        "Audio A",
        "Audio B",
        "Level A CV",
        "Level B CV",
        "Clear A",
        "Clear B",
    ],
    outputs: &["Out A", "Out B", "Wet A", "Wet B"],
    lights: 6,
    origin: Origin { plugin: "MSM", model: "DualDelay", license: "MIT", copyright: "Copyright (c) 2019 Michael Struggl" },
};

#[inline]
fn saturate(x: f32) -> f32 {
    let x1 = (x + 10.0).abs();
    let x2 = (x - 10.0).abs();
    0.5 * (x1 - x2)
}

#[inline]
fn powf(a: f32, b: f32) -> f32 {
    libm::pow(a as f64, b as f64) as f32
}

/// `OP` one-pole smoother.
struct Smoother {
    a0: f32,
    b1: f32,
    z1: f32,
}

impl Smoother {
    fn set_fc(&mut self, fc: f32) {
        self.b1 = libm::exp(-2.0 * core::f64::consts::PI * fc as f64) as f32;
        self.a0 = (1.0 - self.b1 as f64) as f32;
    }
    fn process(&mut self, x: f32) -> f32 {
        self.z1 = x * self.a0 + self.z1 * self.b1;
        self.z1
    }
}

struct Side {
    smoother: Smoother,
    history: DoubleRingBuffer,
    out_buffer: DoubleRingBuffer,
    src: SampleRateConverter,
    delay: f32,
    wet_filt: f32,
    last_wet: f32,
    lowpass: RcFilter,
    highpass: RcFilter,
    clock_trigger: SchmittTrigger,
    clear_trigger: SchmittTrigger,
    light_div: u32,
    clear_timer: Timer,
    time: f32,
    duration: f32,
    clock_seen: bool,
    display: i32,
}

impl Side {
    fn new() -> Self {
        Side {
            smoother: Smoother { a0: 1.0, b1: 0.0, z1: 0.0 },
            history: DoubleRingBuffer::new(HISTORY_SIZE, 16),
            out_buffer: DoubleRingBuffer::new(16, 16),
            src: SampleRateConverter::new(1),
            delay: 0.0,
            wet_filt: 0.0,
            last_wet: 0.0,
            lowpass: RcFilter::default(),
            highpass: RcFilter::default(),
            clock_trigger: SchmittTrigger::default(),
            clear_trigger: SchmittTrigger::default(),
            light_div: 0,
            clear_timer: Timer::default(),
            time: 0.0,
            duration: 0.0,
            clock_seen: false,
            display: 0,
        }
    }

    /// One side of upstream `process`; `s` is 0 for A and 1 for B.
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs, s: usize, input: f32) {
        let prm = |k: usize| io.params[k];
        let v = |k: usize| io.inputs[k].voltage(0);
        let feedback = (prm(p::FEEDBACK + s) + v(i::FEEDBACK + s) / 10.0).clamp(-1.0, 1.0);
        let dry = input + self.last_wet * feedback;

        if (prm(p::SYNC + s) as i32) as f32 == 1.0 {
            self.display = 1;
            self.time += 1.0 / args.sample_rate;
            if io.inputs[i::CLOCK].is_connected() && self.clock_trigger.process(v(i::CLOCK)) {
                if self.clock_seen {
                    self.duration = self.time;
                }
                self.time = 0.0;
                self.clock_seen = true;
            }
            let mut f = (prm(p::TIME + s) + v(i::TIME + s) / 10.0).clamp(0.0, 1.0);
            f *= 25.0;
            f = f.clamp(0.0, 24.0);
            let division = f as i32 as usize;
            if self.duration != 0.0 {
                self.delay = self.duration * DIVISIONS[division];
            }
        } else {
            let t = (prm(p::TIME + s) + (v(i::TIME + s) / 10.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            self.delay = (1e-3 * powf((10.0f64 / 1e-3) as f32, t) as f64) as f32;
            self.display = 0;
        }

        self.smoother.set_fc(0.003);
        let index = self.smoother.process(self.delay) * args.sample_rate;
        if !self.history.full() {
            self.history.push(dry);
        }
        let consume = index - self.history.size() as f32;
        if self.out_buffer.empty() {
            let mut ratio = 1.0f32;
            if consume <= -16.0 {
                ratio = 0.5;
            } else if consume >= 16.0 {
                ratio = 2.0;
            }
            let in_sr = args.sample_rate;
            let out_sr = ratio * in_sr;
            let in_frames = self.history.size().min(16);
            let out_frames = self.out_buffer.capacity();
            self.src.set_rates(in_sr as i32, out_sr as i32);
            let (used, made) = self.src.process(self.history.start_data(), in_frames, self.out_buffer.end_data(), out_frames);
            self.history.start_incr(used);
            self.out_buffer.end_incr(made);
        }

        let clear_light = [0usize, 1][s];
        if self.clear_trigger.process((prm(p::CLEAR + s) + v(i::CLEAR + s) / 10.0).clamp(0.0, 1.0)) {
            self.history.clear();
            self.clear_timer.reset();
            io.lights[clear_light] = 1.0;
        }
        self.light_div += 1;
        if self.light_div >= 128 {
            self.light_div = 0;
            if io.lights[clear_light] > 0.5 {
                self.clear_timer.process(args.sample_time);
            }
            if self.clear_timer.time > 0.002 {
                io.lights[clear_light] = 0.0;
            }
        }

        let mut wet = 0.0f32;
        if !self.out_buffer.empty() {
            wet = self.out_buffer.shift();
            self.wet_filt = wet;
        }
        let (lp_p, hp_p, lp_i, hp_i) = if s == 0 { (p::LP_A, p::HP_A, i::LP_A, i::HP_A) } else { (p::LP_B, p::HP_B, i::LP_B, i::HP_B) };
        let (lp_light, hp_light) = (2 + 2 * s, 3 + 2 * s);
        if prm(lp_p) < 0.99 || io.inputs[lp_i].is_connected() {
            io.lights[lp_light] = 1.0;
            let lp = (prm(lp_p) + v(lp_i) / 10.0).clamp(0.0, 1.0);
            let freq = 1000.0 * powf(10.0, lp.clamp(0.0, 1.0));
            self.lowpass.set_cutoff(freq / args.sample_rate);
            self.lowpass.process(self.wet_filt);
            self.wet_filt = self.lowpass.lowpass();
        } else {
            io.lights[lp_light] = 0.0;
        }
        if prm(hp_p) > 0.01 || io.inputs[hp_i].is_connected() {
            io.lights[hp_light] = 1.0;
            let hp = (prm(hp_p) + v(hp_i) / 10.0).clamp(0.0, 1.0);
            let freq = 1000.0 * powf(10.0, hp.clamp(0.0, 1.0));
            self.highpass.set_cutoff(freq / args.sample_rate);
            self.highpass.process(self.wet_filt);
            self.wet_filt = self.highpass.highpass();
        } else {
            io.lights[hp_light] = 0.0;
        }
        self.last_wet = wet;
        io.outputs[2 + s].set_voltage(saturate(self.wet_filt), 0);
        let mix = (prm(p::MIX + s) + v(i::MIX + s) / 10.0).clamp(0.0, 1.0);
        let out = crossfade(input, self.wet_filt, mix);
        io.outputs[s].set_voltage(saturate(out), 0);
    }
}

pub struct MsmDelay {
    sides: [Side; 2],
    theme: i64,
}

impl Default for MsmDelay {
    fn default() -> Self {
        MsmDelay { sides: [Side::new(), Side::new()], theme: 0 }
    }
}

impl RackModule for MsmDelay {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let in_a_v = io.inputs[i::IN].voltage(0);
        let in_b_v = io.inputs[i::IN + 1].voltage(0);
        let in_a = in_a_v * io.params[p::CROSSFEED + 1];
        let in_b = in_b_v * io.params[p::CROSSFEED];
        let ia = (if io.inputs[i::IN].is_connected() { in_a_v } else { 0.0 }) * io.params[p::LEVEL] + in_b;
        let [a, b] = &mut self.sides;
        a.process(io, args, 0, ia);
        let ib = (if io.inputs[i::IN + 1].is_connected() { in_b_v } else { 0.0 }) * io.params[p::LEVEL + 1] + in_a;
        b.process(io, args, 1, ib);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "Theme": self.theme, "DISPLAYA": self.sides[0].display, "DISPLAYB": self.sides[1].display }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(t) = j.get("Theme").and_then(|v| v.as_i64()) {
            self.theme = t;
        }
    }
}
