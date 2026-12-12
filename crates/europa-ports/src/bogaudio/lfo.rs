// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian LFOs: ports of Bogaudio LFO and 8FO (with lfo_base)
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::base::{BgImpl, Ctx};
use super::dsp::{self, f2i32, f2i64, Phasor, PositiveZeroCrossing, ShapedSlewLimiter, Wave, CYCLE_F, TWO_PI_F};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, Port};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

const AMPLITUDE: f32 = 5.0;
const MIN_PULSE_WIDTH: f32 = 0.03;

// ------------------------------------------------------------------------------------------------
// LFOBase

/// `LFOBase::Smoother`.
#[derive(Clone, Copy, Default)]
pub struct Smoother {
    sample_rate: f32,
    frequency: f32,
    amount: f32,
    sl: ShapedSlewLimiter,
}

impl Smoother {
    pub fn set_params(&mut self, sample_rate: f32, frequency: f32, amount: f32) {
        if self.sample_rate != sample_rate || self.frequency != frequency || self.amount != amount {
            self.sample_rate = sample_rate;
            self.frequency = frequency;
            self.amount = amount;
            let mut millis = 1.0 / frequency;
            millis /= 2.0;
            millis *= 1000.0;
            millis *= amount * amount * 10.0;
            self.sl.set_params(sample_rate, millis, 0.5);
        }
    }
    #[inline]
    pub fn next(&mut self, s: f32) -> f32 {
        self.sl.next(s)
    }
}

/// Shared `LFOBase` state.
#[derive(Clone, Copy)]
pub struct LfoBase {
    pub slow_mode: bool,
    pub offset_scale: f32,
}

impl Default for LfoBase {
    fn default() -> Self {
        LfoBase { slow_mode: false, offset_scale: 1.0 }
    }
}

impl LfoBase {
    pub fn pitch_offset(&self) -> f32 {
        let mut o = -3.0;
        if self.slow_mode {
            o -= 8.0;
        } else {
            o -= 4.0;
        }
        o
    }
    pub fn set_frequency(&self, frequency: f32, pitch: &Port, phasor: &mut Phasor, c: usize) {
        let mut f = frequency;
        if pitch.is_connected() {
            f += pitch.voltage(c);
        }
        f += self.pitch_offset();
        f = dsp::cv_to_frequency(f);
        if f > 2000.0 {
            f = 2000.0;
        }
        phasor.set_frequency(f);
    }
    #[cfg(feature = "std")]
    pub fn save(&self, root: &mut JMap) {
        root.insert("offset_scale".into(), (self.offset_scale as f64).into());
    }
    #[cfg(feature = "std")]
    pub fn load(&mut self, root: &serde_json::Value) {
        if let Some(v) = root.get("offset_scale") {
            self.offset_scale = dsp::clamp(dsp::json::real(v), 1.0, 2.0);
        }
    }
}

/// Rack's `clamp(int, int, int)`.
#[inline]
fn clampi(x: i32, lo: i32, hi: i32) -> i32 {
    x.min(hi).max(lo)
}

/// The oscillators every Bogaudio LFO engine owns, in member (and so seeding) order.
struct Oscs {
    phasor: Phasor,
    sine: Phasor,
    triangle: Phasor,
    ramp: Phasor,
    square: Phasor,
    stepped: Phasor,
}

impl Oscs {
    fn new() -> Self {
        Oscs {
            phasor: Phasor::new(Wave::Raw, 1000.0, 100.0),
            sine: Phasor::new(Wave::Sine, 1000.0, 100.0),
            triangle: Phasor::new(Wave::Triangle, 1000.0, 100.0),
            ramp: Phasor::new(Wave::Saw, 1000.0, 100.0),
            square: Phasor::new(Wave::Square, 1000.0, 100.0),
            stepped: Phasor::new(Wave::SteppedRandom, 1000.0, 100.0),
        }
    }
    fn set_pw(&mut self, mut pw: f32) {
        pw *= 1.0 - 2.0 * MIN_PULSE_WIDTH;
        pw *= 0.5;
        pw += 0.5;
        self.square.set_pulse_width(pw);
    }
    fn sample_steps(&self, sample: f32) -> i32 {
        let max = (self.phasor.sample_rate / self.phasor.frequency) / 4.0;
        clampi(f2i32(sample * max), 1, f2i32(max))
    }
}

/// Engine `reset` + `sampleRateChange` (shared by LFO and 8FO).
fn engine_init(o: &mut Oscs, reset: &mut PositiveZeroCrossing, step: &mut i32, sr: f32) {
    reset.reset();
    *step = f2i32(o.phasor.sample_rate);
    o.phasor.set_sample_rate(sr);
    *step = f2i32(o.phasor.sample_rate);
}

/// The shared sample-step counter: returns `useSample`.
#[inline]
fn step_sample(steps: i32, step: &mut i32) -> bool {
    if steps > 1 {
        *step += 1;
        if *step >= steps {
            *step = 0;
            false
        } else {
            true
        }
    } else {
        false
    }
}

// ------------------------------------------------------------------------------------------------
// LFO

pub static LFO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.lfo",
    name: "Meridian LFO",
    family: "Meridian",
    description: "LFO with six simultaneous waves, sampling, smoothing, offset and scale",
    tags: &["lfo", "modulation", "poly"],
    hp: 10,
    params: &[
        ParamSpec::knob("Frequency", -5.0, 8.0, 0.0),
        ParamSpec::button("Slow"),
        ParamSpec::knob("Output sampling", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pulse width", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0 * 0.5 * (1.0 - 2.0 * 0.03), 50.0),
        ParamSpec::knob("Offset", -1.0, 1.0, 0.0).unit(" V", 0.0, 5.0, 0.0),
        ParamSpec::knob("Scale", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Smoothing", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Sample CV", "Pulse width CV", "Offset CV", "Scale CV", "Pitch (1V/octave)", "Reset"],
    outputs: &["Ramp up", "Ramp down", "Square", "Triangle", "Sine", "Stepped"],
    lights: 0,
    origin: origin("Bogaudio-LFO"),
};

mod lp {
    pub const FREQUENCY: usize = 0;
    pub const SLOW: usize = 1;
    pub const SAMPLE: usize = 2;
    pub const PW: usize = 3;
    pub const OFFSET: usize = 4;
    pub const SCALE: usize = 5;
    pub const SMOOTH: usize = 6;
    pub const SAMPLE_IN: usize = 0;
    pub const PW_IN: usize = 1;
    pub const OFFSET_IN: usize = 2;
    pub const SCALE_IN: usize = 3;
    pub const PITCH_IN: usize = 4;
    pub const RESET_IN: usize = 5;
    pub const RAMP_UP: usize = 0;
    pub const RAMP_DOWN: usize = 1;
    pub const SQUARE: usize = 2;
    pub const TRIANGLE: usize = 3;
    pub const SINE: usize = 4;
    pub const STEPPED: usize = 5;
}

struct LfoEngine {
    sample_steps: i32,
    sample_step: i32,
    offset: f32,
    scale: f32,
    reset_trigger: PositiveZeroCrossing,
    o: Oscs,
    // sine, triangle, ramp up, ramp down, square, stepped
    sample: [f32; 6],
    active: [bool; 6],
    smoother: [Smoother; 6],
}

impl LfoEngine {
    fn new() -> Self {
        LfoEngine {
            sample_steps: 1,
            sample_step: 0,
            offset: 0.0,
            scale: 0.0,
            reset_trigger: PositiveZeroCrossing::default(),
            o: Oscs::new(),
            sample: [0.0; 6],
            active: [false; 6],
            smoother: [Smoother::default(); 6],
        }
    }
}

#[derive(Default)]
pub struct LfoM {
    base: LfoBase,
    use_offset_cv_for_smooth: bool,
    engines: Vec<Option<Box<LfoEngine>>>,
}

impl LfoM {
    fn e(&mut self, c: usize) -> &mut LfoEngine {
        self.engines[c].as_mut().unwrap()
    }
}

impl BgImpl for LfoM {
    fn spec(&self) -> &'static ModuleSpec {
        &LFO_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            let e = self.e(c);
            e.reset_trigger.reset();
            e.sample_step = f2i32(e.o.phasor.sample_rate);
        }
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            let e = self.e(c);
            e.o.phasor.set_sample_rate(ctx.sample_rate);
            e.sample_step = f2i32(e.o.phasor.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs.iter().take(6).any(|o| o.is_connected())
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[lp::PITCH_IN].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        let mut e = Box::new(LfoEngine::new());
        engine_init(&mut e.o, &mut e.reset_trigger, &mut e.sample_step, ctx.sample_rate);
        if c > 0 {
            e.o.phasor.phase = self.engines[0].as_ref().unwrap().o.phasor.phase;
        }
        if self.engines.len() <= c {
            self.engines.resize_with(c + 1, || None);
        }
        self.engines[c] = Some(e);
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.base.slow_mode = io.params[lp::SLOW] > 0.5;
    }
    fn modulate_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let base = self.base;
        let use_ocv = self.use_offset_cv_for_smooth;
        let e = self.e(c);
        base.set_frequency(io.params[lp::FREQUENCY], &io.inputs[lp::PITCH_IN], &mut e.o.phasor, c);

        let mut pw = io.params[lp::PW];
        if io.inputs[lp::PW_IN].is_connected() {
            pw *= dsp::clamp(io.inputs[lp::PW_IN].poly_voltage(c) / 5.0, -1.0, 1.0);
        }
        e.o.set_pw(pw);

        let mut sample = io.params[lp::SAMPLE];
        if io.inputs[lp::SAMPLE_IN].is_connected() {
            sample *= dsp::clamp(io.inputs[lp::SAMPLE_IN].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        e.sample_steps = e.o.sample_steps(sample);

        let mut smooth = io.params[lp::SMOOTH];
        if use_ocv && io.inputs[lp::OFFSET_IN].is_connected() {
            smooth *= dsp::clamp(io.inputs[lp::OFFSET_IN].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        let f = e.o.phasor.frequency;
        for s in e.smoother.iter_mut() {
            s.set_params(ctx.sample_rate, f, smooth);
        }

        e.offset = io.params[lp::OFFSET];
        if !use_ocv && io.inputs[lp::OFFSET_IN].is_connected() {
            e.offset *= dsp::clamp(io.inputs[lp::OFFSET_IN].poly_voltage(c) / 5.0, -1.0, 1.0);
        }
        e.offset *= base.offset_scale;
        e.offset *= 5.0;
        e.scale = io.params[lp::SCALE];
        if io.inputs[lp::SCALE_IN].is_connected() {
            e.scale *= dsp::clamp(io.inputs[lp::SCALE_IN].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &crate::rack::ProcessArgs, c: usize) {
        let channels = ctx.channels;
        let e = self.e(c);
        if e.reset_trigger.next(io.inputs[lp::RESET_IN].poly_voltage(c)) {
            e.o.phasor.reset_phase();
        }
        e.o.phasor.advance();
        let use_sample = step_sample(e.sample_steps, &mut e.sample_step);
        // (slot, output, useSample, invert)
        const ORDER: [(usize, usize, bool, bool); 6] = [
            (0, lp::SINE, true, false),
            (1, lp::TRIANGLE, true, false),
            (2, lp::RAMP_UP, true, false),
            (3, lp::RAMP_DOWN, true, true),
            (4, lp::SQUARE, false, false),
            (5, lp::STEPPED, false, false),
        ];
        let ph = e.o.phasor.phase;
        for &(k, out, us, inv) in ORDER.iter() {
            let output = &mut io.outputs[out];
            if output.is_connected() {
                output.set_channels(channels);
                if !(us && use_sample) || !e.active[k] {
                    let w = match k {
                        0 => &mut e.o.sine,
                        1 => &mut e.o.triangle,
                        2 | 3 => &mut e.o.ramp,
                        4 => &mut e.o.square,
                        _ => &mut e.o.stepped,
                    };
                    let mut s = w.next_from_phasor(ph, 0) * AMPLITUDE * e.scale;
                    if inv {
                        s = -s;
                    }
                    s += e.offset;
                    e.sample[k] = s;
                }
                output.set_voltage(dsp::clamp(e.smoother[k].next(e.sample[k]), -12.0, 12.0), c);
                e.active[k] = true;
            } else {
                e.active[k] = false;
            }
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        self.base.save(root);
        root.insert("offset_cv_to_smoothing".into(), self.use_offset_cv_for_smooth.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        self.base.load(root);
        if let Some(v) = root.get("offset_cv_to_smoothing") {
            self.use_offset_cv_for_smooth = dsp::json::is_true(v);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// 8FO

pub static EIGHTFO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.eightfo",
    name: "Meridian 8-Phase LFO",
    family: "Meridian",
    description: "LFO with eight outputs at adjustable phase offsets",
    tags: &["lfo", "modulation", "poly", "phase"],
    hp: 10,
    params: &[
        ParamSpec::knob("Frequency", -5.0, 8.0, 0.0),
        ParamSpec::switch("Waveform", 1.0, 6.0, 3.0, &["Ramp up", "Ramp down", "Sine", "Triangle", "Square", "Stepped"]).snapped(),
        ParamSpec::knob("Width", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Phase 315", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 270", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 225", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 180", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 135", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 90", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 45", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::knob("Phase 0", -1.0, 1.0, 0.0).unit("º", 0.0, 180.0, 0.0),
        ParamSpec::button("Slow"),
        ParamSpec::knob("Offset", -1.0, 1.0, 0.0).unit(" V", 0.0, 5.0, 0.0),
        ParamSpec::knob("Scale", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Smoothing", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &[
        "Sample/PWM CV",
        "Phase 315 CV",
        "Phase 270 CV",
        "Phase 225 CV",
        "Phase 180 CV",
        "Phase 135 CV",
        "Phase 90 CV",
        "Phase 45 CV",
        "Phase 0 CV",
        "Pitch (1V/octave)",
        "Reset",
        "Offset CV",
        "Scale CV",
        "Smoothing CV",
    ],
    outputs: &["Phase 315", "Phase 270", "Phase 225", "Phase 180", "Phase 135", "Phase 90", "Phase 45", "Phase 0"],
    lights: 0,
    origin: origin("Bogaudio-EightFO"),
};

mod ep {
    pub const FREQUENCY: usize = 0;
    pub const WAVE: usize = 1;
    pub const SAMPLE_PWM: usize = 2;
    pub const PHASE7: usize = 3; // phases 7..0 are params 3..10
    pub const SLOW: usize = 11;
    pub const OFFSET: usize = 12;
    pub const SCALE: usize = 13;
    pub const SMOOTH: usize = 14;
    pub const SAMPLE_PWM_IN: usize = 0;
    pub const PHASE7_IN: usize = 1; // inputs 1..8
    pub const PITCH_IN: usize = 9;
    pub const RESET_IN: usize = 10;
    pub const OFFSET_IN: usize = 11;
    pub const SCALE_IN: usize = 12;
    pub const SMOOTH_IN: usize = 13;
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum EfWave {
    #[default]
    None,
    RampUp,
    RampDown,
    Sine,
    Triangle,
    Square,
    Stepped,
}

/// `Phasor::radiansToPhase`.
fn radians_to_phase(r: f32) -> i64 {
    f2i64((r / TWO_PI_F) * CYCLE_F)
}

fn base_offset(k: usize) -> i64 {
    // Output k (0 = phase 315) has base 1.75π - k·0.25π.
    let r: f64 = match k {
        0 => 1.75,
        1 => 1.5,
        2 => 1.25,
        3 => 1.0,
        4 => 0.75,
        5 => 0.5,
        6 => 0.25,
        _ => 0.0,
    };
    radians_to_phase((r * core::f64::consts::PI) as f32)
}

struct EfEngine {
    sample_steps: i32,
    sample_step: i32,
    offset: f32,
    scale: f32,
    reset_trigger: PositiveZeroCrossing,
    o: Oscs,
    phase_offset: [i64; 8],
    sample: [f32; 8],
    active: [bool; 8],
    smoother: [Smoother; 8],
}

#[derive(Default)]
pub struct EightFoM {
    base: LfoBase,
    wave: EfWave,
    engines: Vec<Option<Box<EfEngine>>>,
}

impl EightFoM {
    fn e(&mut self, c: usize) -> &mut EfEngine {
        self.engines[c].as_mut().unwrap()
    }
}

impl BgImpl for EightFoM {
    fn spec(&self) -> &'static ModuleSpec {
        &EIGHTFO_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            let e = self.e(c);
            e.reset_trigger.reset();
            e.sample_step = f2i32(e.o.phasor.sample_rate);
        }
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            let e = self.e(c);
            e.o.phasor.set_sample_rate(ctx.sample_rate);
            e.sample_step = f2i32(e.o.phasor.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs.iter().take(8).any(|o| o.is_connected())
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[ep::PITCH_IN].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        let mut e = Box::new(EfEngine {
            sample_steps: 1,
            sample_step: 0,
            offset: 0.0,
            scale: 0.0,
            reset_trigger: PositiveZeroCrossing::default(),
            o: Oscs::new(),
            phase_offset: [0; 8],
            sample: [0.0; 8],
            active: [false; 8],
            smoother: [Smoother::default(); 8],
        });
        engine_init(&mut e.o, &mut e.reset_trigger, &mut e.sample_step, ctx.sample_rate);
        if c > 0 {
            e.o.phasor.phase = self.engines[0].as_ref().unwrap().o.phasor.phase;
        }
        if self.engines.len() <= c {
            self.engines.resize_with(c + 1, || None);
        }
        self.engines[c] = Some(e);
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.wave = match libm::roundf(io.params[ep::WAVE]) as i32 {
            1 => EfWave::RampUp,
            2 => EfWave::RampDown,
            3 => EfWave::Sine,
            4 => EfWave::Triangle,
            5 => EfWave::Square,
            6 => EfWave::Stepped,
            _ => EfWave::None,
        };
        self.base.slow_mode = io.params[ep::SLOW] > 0.5;
    }
    fn modulate_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let base = self.base;
        let wave = self.wave;
        let e = self.e(c);
        base.set_frequency(io.params[ep::FREQUENCY], &io.inputs[ep::PITCH_IN], &mut e.o.phasor, c);
        match wave {
            EfWave::Square => {
                let mut pw = io.params[ep::SAMPLE_PWM];
                if io.inputs[ep::SAMPLE_PWM_IN].is_connected() {
                    pw *= dsp::clamp(io.inputs[ep::SAMPLE_PWM_IN].poly_voltage(c) / 5.0, -1.0, 1.0);
                }
                e.o.set_pw(pw);
                e.sample_steps = 1;
            }
            EfWave::Stepped => e.sample_steps = 1,
            _ => {
                let mut sample = io.params[ep::SAMPLE_PWM].abs();
                if io.inputs[ep::SAMPLE_PWM_IN].is_connected() {
                    sample *= dsp::clamp(io.inputs[ep::SAMPLE_PWM_IN].poly_voltage(c).abs() / 5.0, 0.0, 1.0);
                }
                e.sample_steps = e.o.sample_steps(sample);
            }
        }
        let mut smooth = io.params[ep::SMOOTH];
        if io.inputs[ep::SMOOTH_IN].is_connected() {
            smooth *= dsp::clamp(io.inputs[ep::SMOOTH_IN].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        let f = e.o.phasor.frequency;
        for s in e.smoother.iter_mut() {
            s.set_params(ctx.sample_rate, f, smooth);
        }
        e.offset = io.params[ep::OFFSET];
        if io.inputs[ep::OFFSET_IN].is_connected() {
            e.offset *= dsp::clamp(io.inputs[ep::OFFSET_IN].poly_voltage(c) / 5.0, -1.0, 1.0);
        }
        e.offset *= base.offset_scale;
        e.offset *= 5.0;
        e.scale = io.params[ep::SCALE];
        if io.inputs[ep::SCALE_IN].is_connected() {
            e.scale *= dsp::clamp(io.inputs[ep::SCALE_IN].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        for k in 0..8 {
            // float o = p * cyclePhase / 2.0f; return baseOffset - o  (computed in float)
            let mut o = io.params[ep::PHASE7 + k] * CYCLE_F / 2.0;
            let inp = &io.inputs[ep::PHASE7_IN + k];
            if inp.is_connected() {
                o *= dsp::clamp(inp.poly_voltage(c) / 5.0, -1.0, 1.0);
            }
            e.phase_offset[k] = f2i64(base_offset(k) as f32 - o);
        }
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &crate::rack::ProcessArgs, c: usize) {
        let channels = ctx.channels;
        let wave = self.wave;
        let e = self.e(c);
        if e.reset_trigger.next(io.inputs[ep::RESET_IN].poly_voltage(c)) {
            e.o.phasor.reset_phase();
        }
        e.o.phasor.advance();
        let use_sample = step_sample(e.sample_steps, &mut e.sample_step);
        let ph = e.o.phasor.phase;
        for k in 0..8 {
            let output = &mut io.outputs[k];
            if output.is_connected() {
                output.set_channels(channels);
                if !use_sample || !e.active[k] {
                    let off = e.phase_offset[k];
                    let v = match wave {
                        EfWave::None | EfWave::Sine => e.o.sine.next_from_phasor(ph, off),
                        EfWave::Triangle => e.o.triangle.next_from_phasor(ph, off),
                        EfWave::RampUp => e.o.ramp.next_from_phasor(ph, off),
                        EfWave::RampDown => -e.o.ramp.next_from_phasor(ph, off),
                        EfWave::Square => e.o.square.next_from_phasor(ph, off),
                        EfWave::Stepped => e.o.stepped.next_from_phasor(ph, off),
                    };
                    e.sample[k] = AMPLITUDE * e.scale * v + e.offset;
                }
                output.set_voltage(dsp::clamp(e.smoother[k].next(e.sample[k]), -12.0, 12.0), c);
                e.active[k] = true;
            } else {
                e.active[k] = false;
            }
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        self.base.save(root);
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        self.base.load(root);
    }
}
