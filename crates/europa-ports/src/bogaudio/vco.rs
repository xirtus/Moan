// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian oscillators: ports of Bogaudio vco_base, VCO and LVCO
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::base::{BgImpl, Ctx};
use super::dsp::{self, f2i64, BandLimited, Phasor, PositiveZeroCrossing, SlewLimiter, Wave, CYCLE_F, TWO_PI_F};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

const OVERSAMPLE: usize = 8;
const AMPLITUDE: f32 = 5.0;
const SLOW_MODE_OFFSET: f32 = -7.0;

/// Bogaudio `CICDecimator` (4 stages, int64 fixed point).
#[derive(Clone, Copy)]
pub struct CicDecimator {
    integrators: [i64; 5],
    combs: [i64; 4],
    factor: usize,
    gain_correction: f32,
}

impl CicDecimator {
    pub fn new(factor: usize) -> Self {
        CicDecimator { integrators: [0; 5], combs: [0; 4], factor, gain_correction: 1.0 / libm::pow(factor as f64, 4.0) as f32 }
    }
    pub fn next(&mut self, buf: &[f32]) -> f32 {
        const SCALE: f32 = 4_294_967_296.0;
        for &b in buf.iter().take(self.factor) {
            self.integrators[0] = f2i64(b * SCALE);
            for j in 1..=4 {
                self.integrators[j] = self.integrators[j].wrapping_add(self.integrators[j - 1]);
            }
        }
        let mut s = self.integrators[4];
        for c in self.combs.iter_mut() {
            let t = s;
            s = s.wrapping_sub(*c);
            *c = t;
        }
        self.gain_correction * (s as f32 / SCALE)
    }
}

/// `VCOBase::Engine`.
struct VcoEngine {
    frequency: f32,
    base_voct: f32,
    base_hz: f32,
    phasor: Phasor,
    square: BandLimited,
    saw: BandLimited,
    triangle: Phasor,
    sine: Phasor,
    square_dec: CicDecimator,
    saw_dec: CicDecimator,
    triangle_dec: CicDecimator,
    square_buf: [f32; OVERSAMPLE],
    saw_buf: [f32; OVERSAMPLE],
    triangle_buf: [f32; OVERSAMPLE],
    sync_trigger: PositiveZeroCrossing,
    square_pw_sl: SlewLimiter,
    square_active: bool,
    saw_active: bool,
    triangle_active: bool,
    sine_active: bool,
    square_out: f32,
    saw_out: f32,
    triangle_out: f32,
    sine_out: f32,
    additional_phase_offset: i64,
}

impl VcoEngine {
    fn new() -> Self {
        let mut square = BandLimited::new(true, 1000.0, 100.0, 5);
        let mut saw = BandLimited::new(false, 1000.0, 100.0, 5);
        saw.set_quality(12);
        square.set_quality(12);
        VcoEngine {
            frequency: f32::INFINITY,
            base_voct: 0.0,
            base_hz: 0.0,
            phasor: Phasor::new(Wave::Raw, 1000.0, 100.0),
            square,
            saw,
            triangle: Phasor::new(Wave::Triangle, 1000.0, 100.0),
            sine: Phasor::new(Wave::Sine, 1000.0, 100.0),
            square_dec: CicDecimator::new(8),
            saw_dec: CicDecimator::new(8),
            triangle_dec: CicDecimator::new(8),
            square_buf: [0.0; OVERSAMPLE],
            saw_buf: [0.0; OVERSAMPLE],
            triangle_buf: [0.0; OVERSAMPLE],
            sync_trigger: PositiveZeroCrossing::default(),
            square_pw_sl: SlewLimiter::default(),
            square_active: false,
            saw_active: false,
            triangle_active: false,
            sine_active: false,
            square_out: 0.0,
            saw_out: 0.0,
            triangle_out: 0.0,
            sine_out: 0.0,
            additional_phase_offset: 0,
        }
    }
    fn sample_rate_change(&mut self, sr: f32) {
        self.phasor.set_sample_rate(sr);
        self.square.set_sample_rate(sr);
        self.saw.set_sample_rate(sr);
        self.square_pw_sl.set_params(sr, 0.1, 2.0);
    }
    fn set_frequency(&mut self, f: f32) {
        if self.frequency != f && f < 0.475 * self.phasor.sample_rate {
            self.frequency = f;
            self.phasor.set_frequency(f / OVERSAMPLE as f32);
            self.square.set_frequency(f);
            self.saw.set_frequency(f);
        }
    }
}

/// `VCOBase`.
pub struct VcoBase {
    engines: Vec<Option<Box<VcoEngine>>>,
    oversample_threshold: f32,
    pub slow_mode: bool,
    pub linear_mode: bool,
    pub fm_depth: f32,
    pub fm_linear_mode: bool,
    frequency_param: usize,
    fine_param: Option<usize>,
    pitch_input: usize,
    sync_input: usize,
    fm_input: usize,
    pub poly_input: i64,
    pub dc_correction: bool,
}

impl VcoBase {
    fn new(fp: usize, ffp: Option<usize>, pi: usize, si: usize, fi: usize) -> Self {
        VcoBase {
            engines: Vec::new(),
            oversample_threshold: 0.0,
            slow_mode: false,
            linear_mode: false,
            fm_depth: 0.0,
            fm_linear_mode: false,
            frequency_param: fp,
            fine_param: ffp,
            pitch_input: pi,
            sync_input: si,
            fm_input: fi,
            poly_input: pi as i64,
            dc_correction: true,
        }
    }
    #[inline]
    fn linear_volts_to_hz(&self, v: f32) -> f32 {
        if self.slow_mode {
            v
        } else {
            1000.0 * v
        }
    }
    fn e(&mut self, c: usize) -> &mut VcoEngine {
        self.engines[c].as_mut().unwrap()
    }
    fn reset(&mut self, ctx: &Ctx) {
        for c in 0..ctx.channels {
            self.e(c).sync_trigger.reset();
        }
    }
    fn sample_rate_change(&mut self, ctx: &Ctx) {
        self.oversample_threshold = 0.06 * ctx.sample_rate;
        for c in 0..ctx.channels {
            self.e(c).sample_rate_change(ctx.sample_rate);
        }
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        if self.poly_input == self.fm_input as i64 {
            io.inputs[self.fm_input].channels()
        } else {
            io.inputs[self.pitch_input].channels()
        }
    }
    fn add_channel(&mut self, ctx: &Ctx, c: usize) {
        let mut e = Box::new(VcoEngine::new());
        e.sync_trigger.reset();
        e.sample_rate_change(ctx.sample_rate);
        if c > 0 {
            e.phasor.phase = self.engines[0].as_ref().unwrap().phasor.phase;
        }
        if self.engines.len() <= c {
            self.engines.resize_with(c + 1, || None);
        }
        self.engines[c] = Some(e);
    }
    fn modulate_channel(&mut self, io: &ModuleIo, c: usize) {
        let (fp, ffp, pi) = (self.frequency_param, self.fine_param, self.pitch_input);
        let (linear, slow) = (self.linear_mode, self.slow_mode);
        let mut voct = io.params[fp];
        if let Some(f) = ffp {
            voct += io.params[f] / 12.0;
        }
        if io.inputs[pi].is_connected() {
            voct += dsp::clamp(io.inputs[pi].voltage(c), -5.0, 5.0);
        }
        let hz = if linear {
            self.linear_volts_to_hz(voct)
        } else {
            if slow {
                voct += SLOW_MODE_OFFSET;
            }
            dsp::cv_to_frequency(voct)
        };
        let e = self.e(c);
        e.base_voct = voct;
        e.base_hz = hz;
    }
    fn process_channel(&mut self, io: &ModuleIo, c: usize) {
        let threshold = self.oversample_threshold;
        let fm_on = io.inputs[self.fm_input].is_connected() && self.fm_depth > 0.01;
        let fm = if fm_on { io.inputs[self.fm_input].poly_voltage(c) * self.fm_depth } else { 0.0 };
        let (fm_lin, lin) = (self.fm_linear_mode, self.linear_mode);
        let lin_fm_hz = self.linear_volts_to_hz(fm);
        let sync = io.inputs[self.sync_input].poly_voltage(c);
        let e = self.e(c);
        if e.sync_trigger.next(sync) {
            e.phasor.reset_phase();
        }
        let mut frequency = e.base_hz;
        let mut phase_offset: i64 = 0;
        if fm_on {
            if fm_lin {
                phase_offset = f2i64(((2.0 * fm) / TWO_PI_F) * CYCLE_F);
            } else if lin {
                frequency += lin_fm_hz;
            } else {
                frequency = dsp::cv_to_frequency(e.base_voct + fm);
            }
        }
        e.set_frequency(frequency);

        const OVERSAMPLE_WIDTH: f32 = 100.0;
        let (mix, o_mix) = if frequency > threshold {
            if frequency > threshold + OVERSAMPLE_WIDTH {
                (0.0, 1.0)
            } else {
                let o = (frequency - threshold) / OVERSAMPLE_WIDTH;
                (1.0 - o, o)
            }
        } else {
            (1.0, 0.0)
        };
        e.square_out = 0.0;
        e.saw_out = 0.0;
        e.triangle_out = 0.0;
        let off = phase_offset.wrapping_add(e.additional_phase_offset) as u64;
        if o_mix > 0.0 {
            for i in 0..OVERSAMPLE {
                e.phasor.advance();
                let ph = off.wrapping_add(e.phasor.phase);
                if e.square_active {
                    e.square_buf[i] = e.square.next_for_phase(ph);
                }
                if e.saw_active {
                    e.saw_buf[i] = e.saw.next_for_phase(ph);
                }
                if e.triangle_active {
                    e.triangle_buf[i] = e.triangle.next_from_phasor(e.phasor.phase, off as i64);
                }
            }
            if e.square_active {
                e.square_out += o_mix * AMPLITUDE * e.square_dec.next(&e.square_buf);
            }
            if e.saw_active {
                e.saw_out += o_mix * AMPLITUDE * e.saw_dec.next(&e.saw_buf);
            }
            if e.triangle_active {
                e.triangle_out += o_mix * AMPLITUDE * e.triangle_dec.next(&e.triangle_buf);
            }
        } else {
            e.phasor.phase = e.phasor.phase.wrapping_add((OVERSAMPLE as i64).wrapping_mul(e.phasor.delta) as u64);
        }
        let ph = off.wrapping_add(e.phasor.phase);
        if mix > 0.0 {
            if e.square_active {
                e.square_out += mix * AMPLITUDE * e.square.next_for_phase(ph);
            }
            if e.saw_active {
                e.saw_out += mix * AMPLITUDE * e.saw.next_for_phase(ph);
            }
            if e.triangle_active {
                e.triangle_out += mix * AMPLITUDE * e.triangle.next_from_phasor(e.phasor.phase, off as i64);
            }
        }
        e.sine_out = if e.sine_active { AMPLITUDE * e.sine.next_from_phasor(e.phasor.phase, off as i64) } else { 0.0 };
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("poly_input".into(), self.poly_input.into());
        root.insert("dc_correction".into(), self.dc_correction.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, root: &serde_json::Value) {
        if let Some(v) = root.get("poly_input") {
            self.poly_input = dsp::json::int(v);
        }
        if let Some(v) = root.get("dc_correction") {
            self.dc_correction = v.as_bool() == Some(true);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// VCO

pub static VCO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.vco",
    name: "Meridian VCO",
    family: "Meridian",
    description: "Band-limited oscillator: square, saw, triangle and sine, with sync, PWM and FM",
    tags: &["oscillator", "vco", "poly"],
    hp: 10,
    params: &[
        ParamSpec::knob("Frequency", -3.0, 6.0, 0.0),
        ParamSpec::knob("Fine tune", -1.0, 1.0, 0.0).unit(" cents", 0.0, 100.0, 0.0),
        ParamSpec::button("Slow mode"),
        ParamSpec::knob("Pulse width", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0 * 0.5 * (1.0 - 2.0 * 0.03), 50.0),
        ParamSpec::knob("FM depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("FM mode", 0.0, 1.0, 1.0, &["Linear FM", "Exponential FM"]),
        ParamSpec::button("Linear frequency"),
    ],
    inputs: &["Pitch (1V/octave)", "Sync", "Pulse width CV", "Frequency modulation"],
    outputs: &["Square", "Saw", "Triangle", "Sine"],
    lights: 0,
    origin: origin("Bogaudio-VCO"),
};

pub struct VcoM(VcoBase);

impl Default for VcoM {
    fn default() -> Self {
        VcoM(VcoBase::new(0, Some(1), 0, 1, 3))
    }
}

impl BgImpl for VcoM {
    fn spec(&self) -> &'static ModuleSpec {
        &VCO_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.0.reset(ctx);
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.0.sample_rate_change(ctx);
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs.iter().take(4).any(|o| o.is_connected())
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        self.0.channels(io)
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.0.add_channel(ctx, c);
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.0.engines[c] = None;
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.0.slow_mode = io.params[2] > 0.5;
        self.0.linear_mode = io.params[6] > 0.5;
        self.0.fm_linear_mode = io.params[5] < 0.5;
        self.0.fm_depth = io.params[4];
    }
    fn modulate_channel(&mut self, _ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        self.0.modulate_channel(io, c);
        let dc = self.0.dc_correction;
        let e = self.0.e(c);
        e.square_active = io.outputs[0].is_connected();
        e.saw_active = io.outputs[1].is_connected();
        e.triangle_active = io.outputs[2].is_connected();
        e.sine_active = io.outputs[3].is_connected();
        if e.square_active {
            let mut pw = io.params[3];
            if io.inputs[2].is_connected() {
                pw *= dsp::clamp(io.inputs[2].poly_voltage(c) / 5.0, -1.0, 1.0);
            }
            pw *= 1.0 - 2.0 * 0.03;
            pw *= 0.5;
            pw += 0.5;
            let p = e.square_pw_sl.next(pw);
            e.square.set_pulse_width(p, dc);
        }
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        self.0.process_channel(io, c);
        let e = self.0.engines[c].as_ref().unwrap();
        let outs = [e.square_out, e.saw_out, e.triangle_out, e.sine_out];
        for (k, v) in outs.iter().enumerate() {
            io.outputs[k].set_channels(ctx.channels);
            io.outputs[k].set_voltage(*v, c);
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        self.0.save(root);
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        self.0.load(root);
    }
}

// ------------------------------------------------------------------------------------------------
// LVCO

pub static LVCO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.lvco",
    name: "Meridian Compact VCO",
    family: "Meridian",
    description: "Compact band-limited oscillator with a selectable waveform",
    tags: &["oscillator", "vco", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Frequency", -3.0, 6.0, 0.0),
        ParamSpec::button("Slow mode"),
        ParamSpec::switch("Waveform", 0.0, 5.0, 0.0, &["Sine", "Triangle", "Saw", "Square", "25% Pulse", "10% Pulse"]),
        ParamSpec::knob("FM depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Pitch (1V/octave)", "Frequency modulation", "Sync"],
    outputs: &["Signal"],
    lights: 6,
    origin: origin("Bogaudio-LVCO"),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LWave {
    Uninitialized,
    Sine,
    Triangle,
    Saw,
    Square,
    Pulse25,
    Pulse10,
}

pub struct LvcoM {
    b: VcoBase,
    wave: LWave,
    pub reset_on_wave_change: bool,
}

impl Default for LvcoM {
    fn default() -> Self {
        LvcoM { b: VcoBase::new(0, None, 0, 2, 1), wave: LWave::Uninitialized, reset_on_wave_change: false }
    }
}

impl BgImpl for LvcoM {
    fn spec(&self) -> &'static ModuleSpec {
        &LVCO_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.b.reset(ctx);
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.b.sample_rate_change(ctx);
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        self.b.channels(io)
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.b.add_channel(ctx, c);
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.b.engines[c] = None;
    }
    fn modulate_always(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
        let wave = match 1 + dsp::f2i32(io.params[2]) {
            1 => LWave::Sine,
            2 => LWave::Triangle,
            3 => LWave::Saw,
            4 => LWave::Square,
            5 => LWave::Pulse25,
            6 => LWave::Pulse10,
            _ => LWave::Uninitialized,
        };
        if self.wave != wave {
            self.wave = wave;
            if self.reset_on_wave_change {
                for c in 0..ctx.channels {
                    self.b.e(c).phasor.set_phase(0.0);
                }
            }
        }
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.b.slow_mode = io.params[1] > 0.5;
        self.b.fm_depth = io.params[3];
    }
    fn modulate_channel(&mut self, _ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        self.b.modulate_channel(io, c);
        let dc = self.b.dc_correction;
        let wave = self.wave;
        let e = self.b.e(c);
        e.square_active = false;
        let pw = match wave {
            LWave::Square => Some(0.5),
            LWave::Pulse25 => Some(0.25),
            LWave::Pulse10 => Some(0.1),
            _ => None,
        };
        if let Some(pw) = pw {
            e.square_active = true;
            let p = e.square_pw_sl.next(pw);
            e.square.set_pulse_width(p, dc);
        }
        e.saw_active = wave == LWave::Saw;
        e.triangle_active = wave == LWave::Triangle;
        e.sine_active = wave == LWave::Sine;
    }
    fn process_always(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let w = self.wave;
        io.lights[0] = (w == LWave::Sine) as u8 as f32;
        io.lights[1] = (w == LWave::Saw) as u8 as f32;
        io.lights[2] = (w == LWave::Pulse25) as u8 as f32;
        io.lights[3] = (w == LWave::Triangle) as u8 as f32;
        io.lights[4] = (w == LWave::Square) as u8 as f32;
        io.lights[5] = (w == LWave::Pulse10) as u8 as f32;
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        self.b.process_channel(io, c);
        let e = self.b.engines[c].as_ref().unwrap();
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(e.square_out + e.saw_out + e.triangle_out + e.sine_out, c);
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        self.b.save(root);
        root.insert("fm_mode".into(), self.b.fm_linear_mode.into());
        root.insert("linear_mode".into(), self.b.linear_mode.into());
        root.insert("reset_on_wave_change".into(), self.reset_on_wave_change.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        self.b.load(root);
        if let Some(v) = root.get("fm_mode") {
            self.b.fm_linear_mode = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("linear_mode") {
            self.b.linear_mode = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("reset_on_wave_change") {
            self.reset_on_wave_change = v.as_bool() == Some(true);
        }
    }
}
