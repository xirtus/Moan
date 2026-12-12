// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian slew, flip-flop, delayed gate and sample & hold: ports of Bogaudio Slew, FlipFlop,
//! DGate and SampleHold (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::boxed::Box;

use super::base::{BgImpl, Ctx, Trigger, MAX_CHANNELS};
use super::dsp::{self, NoiseGen, PositiveZeroCrossing, ShapedSlewLimiter, SlewLimiter};
use super::{origin, SQUARE_ROOT_ONE_TENTH};
use crate::dsp::digital::PulseGenerator;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, Port, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

// ------------------------------------------------------------------------------------------------
// RiseFallShapedSlewLimiter (slew_common)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShapeCvMode {
    Off,
    On,
    Inverted,
}

#[derive(Clone, Copy)]
pub struct RiseFallSlew {
    rising: bool,
    last: f32,
    rise: ShapedSlewLimiter,
    fall: ShapedSlewLimiter,
}

impl Default for RiseFallSlew {
    fn default() -> Self {
        RiseFallSlew { rising: true, last: 0.0, rise: ShapedSlewLimiter::default(), fall: ShapedSlewLimiter::default() }
    }
}

impl RiseFallSlew {
    pub fn time_ms(c: usize, param: f32, input: Option<&Port>, max_ms: f32) -> f32 {
        let mut t = dsp::clamp(param, 0.0, 1.0);
        if let Some(i) = input {
            if i.is_connected() {
                t *= dsp::clamp(i.poly_voltage(c) / 10.0, 0.0, 1.0);
            }
        }
        t * t * max_ms
    }
    pub fn shape(c: usize, param: f32, invert: bool, cv: Option<&Port>, mode: ShapeCvMode) -> f32 {
        let mut s = param;
        if invert {
            s *= -1.0;
        }
        if let Some(cv) = cv {
            if mode != ShapeCvMode::Off {
                let mut v = cv.poly_voltage(c) / 5.0;
                if mode == ShapeCvMode::Inverted {
                    v = -v;
                }
                s = dsp::clamp(s + v, -1.0, 1.0);
            }
        }
        if (s as f64) < 0.0 {
            s += 1.0;
            s = 0.1 + s * (1.0 - 0.1);
        } else {
            s += 1.0;
        }
        s
    }
    #[allow(clippy::too_many_arguments)]
    pub fn modulate(&mut self, sr: f32, c: usize, rise: f32, rise_in: Option<&Port>, rise_max: f32, rise_shape: f32, fall: f32, fall_in: Option<&Port>, fall_max: f32, fall_shape: f32, invert_rise: bool, shape_cv: Option<&Port>, rise_mode: ShapeCvMode, fall_mode: ShapeCvMode) {
        self.rise.set_params(sr, Self::time_ms(c, rise, rise_in, rise_max), Self::shape(c, rise_shape, invert_rise, shape_cv, rise_mode));
        self.fall.set_params(sr, Self::time_ms(c, fall, fall_in, fall_max), Self::shape(c, fall_shape, false, shape_cv, fall_mode));
    }
    pub fn next(&mut self, sample: f32) -> f32 {
        if sample > self.last {
            if !self.rising {
                self.rising = true;
                self.rise.last = self.last as f64;
            }
            self.last = self.rise.next(sample);
            return self.last;
        }
        if self.rising {
            self.rising = false;
            self.fall.last = self.last as f64;
        }
        self.last = self.fall.next(sample);
        self.last
    }
}

// ------------------------------------------------------------------------------------------------
// Slew

pub static SLEW_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.slew",
    name: "Meridian Slew",
    family: "Meridian",
    description: "Slew limiter with separate rise and fall times and curves",
    tags: &["slew", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Rise", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::knob("Rise shape", -1.0, 1.0, 0.0),
        ParamSpec::knob("Fall", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::knob("Fall shape", -1.0, 1.0, 0.0),
        ParamSpec::switch("Slow mode", 0.0, 1.0, 0.0, &["Disabled", "Enabled"]),
    ],
    inputs: &["Rise CV", "Fall CV", "Signal"],
    outputs: &["Signal"],
    lights: 0,
    origin: origin("Bogaudio-Slew"),
};

pub struct SlewM {
    slew: [RiseFallSlew; MAX_CHANNELS],
    time_scale: f32,
}

impl Default for SlewM {
    fn default() -> Self {
        SlewM { slew: [RiseFallSlew::default(); MAX_CHANNELS], time_scale: 1.0 }
    }
}

impl BgImpl for SlewM {
    fn spec(&self) -> &'static ModuleSpec {
        &SLEW_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(2, 0)]
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.inputs[2].is_connected() && io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[2].channels()
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.time_scale = if io.params[4] > 0.5 { 10.0 } else { 1.0 };
    }
    fn modulate_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let ts = 10000.0 * self.time_scale;
        self.slew[c].modulate(ctx.sample_rate, c, io.params[0], Some(&io.inputs[0]), ts, io.params[1], io.params[2], Some(&io.inputs[1]), ts, io.params[3], false, None, ShapeCvMode::Off, ShapeCvMode::Off);
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        io.outputs[0].set_channels(ctx.channels);
        let v = self.slew[c].next(io.inputs[2].poly_voltage(c));
        io.outputs[0].set_voltage(v, c);
    }
}

// ------------------------------------------------------------------------------------------------
// FlipFlop

pub static FLIPFLOP_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.flipflop",
    name: "Meridian Flip-Flop",
    family: "Meridian",
    description: "Dual trigger flip-flop with reset",
    tags: &["logic", "dual", "poly"],
    hp: 3,
    params: &[],
    inputs: &["Trigger 1", "Reset 1", "Trigger 2", "Reset 2"],
    outputs: &["A1 gate", "B1 gate", "A2 gate", "B2 gate"],
    lights: 0,
    origin: origin("Bogaudio-FlipFlop"),
};

pub struct FlipFlopM {
    flipped: [[bool; MAX_CHANNELS]; 2],
    trigger: [[PositiveZeroCrossing; MAX_CHANNELS]; 2],
    reset: [[Trigger; MAX_CHANNELS]; 2],
}

impl Default for FlipFlopM {
    fn default() -> Self {
        FlipFlopM { flipped: [[false; MAX_CHANNELS]; 2], trigger: [[PositiveZeroCrossing::default(); MAX_CHANNELS]; 2], reset: [[Trigger::default(); MAX_CHANNELS]; 2] }
    }
}

impl BgImpl for FlipFlopM {
    fn spec(&self) -> &'static ModuleSpec {
        &FLIPFLOP_SPEC
    }
    fn reset(&mut self, _ctx: &Ctx, _io: &mut ModuleIo) {
        for k in 0..2 {
            for i in 0..MAX_CHANNELS {
                self.flipped[k][i] = false;
                self.trigger[k][i].reset();
                self.reset[k][i].reset();
            }
        }
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        for k in 0..2 {
            let (tin, rin, a, b) = (2 * k, 2 * k + 1, 2 * k, 2 * k + 1);
            let n = io.inputs[tin].channels().max(1);
            for c in 0..n {
                let triggered = self.trigger[k][c].next(io.inputs[tin].voltage(c));
                self.reset[k][c].process(io.inputs[rin].poly_voltage(c));
                if self.reset[k][c].is_high() {
                    self.flipped[k][c] = false;
                } else if triggered {
                    self.flipped[k][c] = !self.flipped[k][c];
                }
                let (va, vb) = if self.flipped[k][c] { (0.0, 5.0) } else { (5.0, 0.0) };
                io.outputs[a].set_channels(n);
                io.outputs[a].set_voltage(va, c);
                io.outputs[b].set_channels(n);
                io.outputs[b].set_voltage(vb, c);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// DGate

pub static DGATE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.dgate",
    name: "Meridian Delayed Gate",
    family: "Meridian",
    description: "Trigger-to-gate with delay, looping and end-of-cycle trigger",
    tags: &["gate", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Delay", 0.0, 1.0, 0.0),
        ParamSpec::knob("Gate", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::switch("Loop", 0.0, 1.0, 1.0, &["Loop", "Stop"]),
        ParamSpec::button("Trigger"),
    ],
    inputs: &["Trigger"],
    outputs: &["Gate", "End-of-cycle trigger"],
    lights: 2,
    origin: origin("Bogaudio-DGate"),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DStage {
    Stopped,
    Delay,
    Gate,
}

#[derive(Clone, Copy)]
struct DGateEngine {
    first_step: bool,
    trigger: Trigger,
    pulse: PulseGenerator,
    stage: DStage,
    progress: f32,
    delay_light: f32,
    gate_light: f32,
}

impl DGateEngine {
    fn reset(&mut self) {
        self.trigger.reset();
        self.pulse.process(10.0);
        self.stage = DStage::Stopped;
        self.progress = 0.0;
        self.delay_light = 0.0;
        self.gate_light = 0.0;
    }
}

pub struct DGateM {
    engines: [Option<Box<DGateEngine>>; MAX_CHANNELS],
    trigger_on_load: bool,
    should_trigger_on_load: bool,
}

impl Default for DGateM {
    fn default() -> Self {
        DGateM { engines: Default::default(), trigger_on_load: true, should_trigger_on_load: true }
    }
}

impl DGateM {
    fn step_stage(e: &mut DGateEngine, knob: f32, st: f32) -> bool {
        let mut t = knob * knob;
        t = (t as f64 * 10.0) as f32;
        e.progress += st;
        e.progress > t
    }
    fn should_trigger_on_next_load(&self) -> bool {
        self.engines.iter().flatten().any(|e| e.stage != DStage::Stopped)
    }
}

impl BgImpl for DGateM {
    fn spec(&self) -> &'static ModuleSpec {
        &DGATE_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for e in self.engines.iter_mut().take(ctx.channels).flatten() {
            e.reset();
        }
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[0].channels()
    }
    fn add_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        let mut e = DGateEngine { first_step: true, trigger: Trigger::default(), pulse: PulseGenerator::default(), stage: DStage::Stopped, progress: 0.0, delay_light: 0.0, gate_light: 0.0 };
        e.reset();
        self.engines[c] = Some(Box::new(e));
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let st = 1.0 / ctx.sample_rate;
        let (tol, stol) = (self.trigger_on_load, self.should_trigger_on_load);
        let e = self.engines[c].as_mut().unwrap();
        let mut envelope = 0.0f32;
        let mut complete = false;
        let trig = e.trigger.process(io.params[3] + io.inputs[0].poly_voltage(c));
        if trig || (e.first_step && tol && stol && io.params[2] as f64 <= 0.0) {
            e.stage = DStage::Delay;
            e.progress = 0.0;
        } else {
            match e.stage {
                DStage::Stopped => {}
                DStage::Delay => {
                    if Self::step_stage(e, io.params[0], st) {
                        e.stage = DStage::Gate;
                        e.progress = 0.0;
                    }
                }
                DStage::Gate => {
                    if Self::step_stage(e, io.params[1], st) {
                        complete = true;
                        if io.params[2] as f64 <= 0.0 || e.trigger.is_high() {
                            e.stage = DStage::Delay;
                            e.progress = 0.0;
                        } else {
                            e.stage = DStage::Stopped;
                        }
                    } else {
                        envelope = 1.0;
                    }
                }
            }
        }
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(envelope * 10.0, c);
        if complete {
            e.pulse.trigger(0.001);
        }
        io.outputs[1].set_channels(ctx.channels);
        io.outputs[1].set_voltage(if e.pulse.process(st) { 5.0 } else { 0.0 }, c);
        e.delay_light = (e.stage == DStage::Delay) as u8 as f32;
        e.gate_light = (e.stage == DStage::Gate) as u8 as f32;
        e.first_step = false;
    }
    fn post_process(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let (mut d, mut g) = (0.0f32, 0.0f32);
        for e in self.engines.iter().take(ctx.channels).flatten() {
            d += e.delay_light;
            g += e.gate_light;
        }
        io.lights[0] = d * ctx.inverse_channels;
        io.lights[1] = g * ctx.inverse_channels;
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("triggerOnLoad".into(), self.trigger_on_load.into());
        root.insert("shouldTriggerOnLoad".into(), self.should_trigger_on_next_load().into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("triggerOnLoad") {
            self.trigger_on_load = dsp::json::is_true(v);
        }
        if let Some(v) = root.get("shouldTriggerOnLoad") {
            self.should_trigger_on_load = dsp::json::is_true(v);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// SampleHold

pub static SAMPLEHOLD_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.samplehold",
    name: "Meridian Sample & Hold",
    family: "Meridian",
    description: "Dual sample & hold / track & hold with built-in noise",
    tags: &["sample-and-hold", "random", "dual", "poly"],
    hp: 3,
    params: &[
        ParamSpec::button("Trigger 1"),
        ParamSpec::button("Trigger 2"),
        ParamSpec::switch("Track 1", 0.0, 1.0, 0.0, &["Disabled", "Enabled"]),
        ParamSpec::switch("Track 2", 0.0, 1.0, 0.0, &["Disabled", "Enabled"]),
        ParamSpec::switch("Invert 1", 0.0, 1.0, 0.0, &["Disabled", "Enabled"]),
        ParamSpec::switch("Invert 2", 0.0, 1.0, 0.0, &["Disabled", "Enabled"]),
    ],
    inputs: &["Trigger 1", "Signal 1", "Trigger 2", "Signal 2"],
    outputs: &["Signal 1", "Signal 2"],
    lights: 0,
    origin: origin("Bogaudio-SampleHold"),
};

pub struct SampleHoldM {
    trigger: [[Trigger; MAX_CHANNELS]; 2],
    value: [[f32; MAX_CHANNELS]; 2],
    blue: dsp::BlueNoise,
    white: dsp::WhiteNoise,
    pink: dsp::PinkNoise,
    red: dsp::RedNoise,
    noise_type: i64,
    range_offset: f32,
    range_scale: f32,
    poly_input: i64,
    smooth_ms: f32,
    sl: [[SlewLimiter; MAX_CHANNELS]; 2],
}

impl Default for SampleHoldM {
    fn default() -> Self {
        let blue = dsp::BlueNoise::make();
        let white = dsp::WhiteNoise::new();
        let pink = dsp::PinkNoise::make();
        let red = dsp::RedNoise::make();
        SampleHoldM {
            trigger: [[Trigger::default(); MAX_CHANNELS]; 2],
            value: [[0.0; MAX_CHANNELS]; 2],
            blue,
            white,
            pink,
            red,
            noise_type: 0,
            range_offset: 1.0,
            range_scale: 5.0,
            poly_input: 0,
            smooth_ms: 0.0,
            sl: [[SlewLimiter::default(); MAX_CHANNELS]; 2],
        }
    }
}

impl SampleHoldM {
    fn section_channels(&self, io: &ModuleIo, k: usize) -> usize {
        let (tin, alt, inp) = if k == 0 { (0, None, 1) } else { (2, Some(0), 3) };
        let mut n = 0;
        if self.poly_input == 1 {
            n = io.inputs[inp].channels();
        } else if io.inputs[tin].is_connected() {
            n = io.inputs[tin].channels();
        } else if let Some(a) = alt {
            n = io.inputs[a].channels();
        }
        n.max(1)
    }
    fn noise(&mut self) -> f32 {
        match self.noise_type {
            1 => dsp::clamp(2.0 * self.blue.next(), -1.0, 1.0),
            2 => dsp::clamp(1.5 * self.pink.next(), -1.0, 1.0),
            3 => dsp::clamp(2.0 * self.red.next(), -1.0, 1.0),
            _ => dsp::clamp(self.white.next(), -1.0, 1.0),
        }
    }
}

impl BgImpl for SampleHoldM {
    fn spec(&self) -> &'static ModuleSpec {
        &SAMPLEHOLD_SPEC
    }
    fn reset(&mut self, _ctx: &Ctx, _io: &mut ModuleIo) {
        for k in 0..2 {
            for i in 0..MAX_CHANNELS {
                self.trigger[k][i].reset();
                self.value[k][i] = 0.0;
            }
        }
    }
    fn modulate(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
        for k in 0..2 {
            let n = self.section_channels(io, k);
            for i in 0..n {
                self.sl[k][i].set_params(ctx.sample_rate, self.smooth_ms, 10.0);
            }
        }
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        for k in 0..2 {
            let (track_p, inv_p, trig_p, tin, alt, inp, out) = if k == 0 { (2, 4, 0, 0, None, 1, 0) } else { (3, 5, 1, 2, Some(0), 3, 1) };
            let n = self.section_channels(io, k);
            io.outputs[out].set_channels(n);
            for i in 0..n {
                let trigger_in = if io.inputs[tin].is_connected() {
                    io.inputs[tin].poly_voltage(i)
                } else if let Some(a) = alt {
                    io.inputs[a].poly_voltage(i)
                } else {
                    0.0
                };
                let track = io.params[track_p] > 0.5;
                let triggered = self.trigger[k][i].process(io.params[trig_p] + trigger_in);
                if if track { self.trigger[k][i].is_high() } else { triggered } {
                    self.value[k][i] = if io.inputs[inp].is_connected() {
                        io.inputs[inp].poly_voltage(i)
                    } else {
                        (self.noise() + self.range_offset) * self.range_scale
                    };
                }
                let mut o = self.value[k][i];
                if io.params[inv_p] > 0.5 {
                    o = -o;
                }
                if !track {
                    o = self.sl[k][i].next(o);
                }
                io.outputs[out].set_voltage(o, i);
            }
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("poly_input".into(), self.poly_input.into());
        root.insert("noise_type".into(), self.noise_type.into());
        root.insert("range_offset".into(), (self.range_offset as f64).into());
        root.insert("range_scale".into(), (self.range_scale as f64).into());
        root.insert("smoothing_ms".into(), (self.smooth_ms as f64).into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        use dsp::json;
        if let Some(v) = root.get("poly_input") {
            self.poly_input = json::int(v);
        }
        if let Some(v) = root.get("noise_type") {
            self.noise_type = json::int(v);
        }
        if let Some(v) = root.get("range_offset") {
            self.range_offset = json::real(v);
        }
        if let Some(v) = root.get("range_scale") {
            self.range_scale = json::real(v);
        }
        if let Some(v) = root.get("smoothing_ms") {
            self.smooth_ms = json::real(v);
        }
    }
}
