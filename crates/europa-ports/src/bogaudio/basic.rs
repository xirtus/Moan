// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian envelopes, utilities and amplifiers: ports of Bogaudio ADSR, Mult, PolyMult, Offset,
//! Mix1, VCA and VCAmp (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::boxed::Box;

use super::base::{BgImpl, Ctx, Trigger, MAX_CHANNELS};
use super::dsp::{self, Adsr, Amplifier, RootMeanSquare, SlewLimiter, Stage};
use super::{origin, SQUARE_ROOT_ONE_TENTH};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

// ------------------------------------------------------------------------------------------------
// ADSR

pub static ADSR_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.adsr",
    name: "Meridian ADSR",
    family: "Meridian",
    description: "Compact ADSR envelope with linear or curved segments",
    tags: &["envelope", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Attack", 0.0, 1.0, 0.141421),
        ParamSpec::knob("Decay", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::knob("Sustain", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Release", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::switch("Linear", 0.0, 1.0, 0.0, &["Disabled (logarithmic)", "Enabled"]),
    ],
    inputs: &["Gate"],
    outputs: &["Envelope"],
    lights: 4,
    origin: origin("Bogaudio-ADSR"),
};

#[derive(Clone, Copy)]
struct AdsrEngine {
    trigger: Trigger,
    env: Adsr,
}

impl AdsrEngine {
    fn new(sr: f32) -> Self {
        let mut e = AdsrEngine { trigger: Trigger::default(), env: Adsr::new(false, 1000.0) };
        e.trigger.reset();
        e.env.reset();
        e.env.set_sample_rate(sr);
        e.env.set_sustain(0.0);
        e.env.set_release(0.0);
        e.trigger.reset();
        e.env.reset();
        e.env.set_sample_rate(sr);
        e
    }
}

pub struct AdsrM {
    engines: [Option<Box<AdsrEngine>>; MAX_CHANNELS],
    linear: bool,
    light_sums: [i32; 4],
    invert: f32,
}

impl Default for AdsrM {
    fn default() -> Self {
        AdsrM { engines: Default::default(), linear: false, light_sums: [0; 4], invert: 1.0 }
    }
}

impl BgImpl for AdsrM {
    fn spec(&self) -> &'static ModuleSpec {
        &ADSR_SPEC
    }
    fn reset(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for e in self.engines.iter_mut().take(ctx.channels).flatten() {
            e.trigger.reset();
            e.env.reset();
        }
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for e in self.engines.iter_mut().take(ctx.channels).flatten() {
            e.env.set_sample_rate(ctx.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.inputs[0].is_connected() || io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[0].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = Some(Box::new(AdsrEngine::new(ctx.sample_rate)));
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.linear = io.params[4] > 0.5;
    }
    fn modulate_channel(&mut self, _ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let e = self.engines[c].as_mut().unwrap();
        e.env.set_attack(dsp::powf(io.params[0], 2.0) * 10.0);
        e.env.set_decay(dsp::powf(io.params[1], 2.0) * 10.0);
        e.env.set_sustain(io.params[2]);
        e.env.set_release(dsp::powf(io.params[3], 2.0) * 10.0);
        e.env.set_linear_shape(self.linear);
    }
    fn process_always(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, _args: &ProcessArgs) {
        self.light_sums = [0; 4];
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let e = self.engines[c].as_mut().unwrap();
        e.trigger.process(io.inputs[0].voltage(c));
        e.env.set_gate(e.trigger.is_high());
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(e.env.next() * 10.0 * self.invert, c);
        for (k, st) in [Stage::Attack, Stage::Decay, Stage::Sustain, Stage::Release].iter().enumerate() {
            self.light_sums[k] += e.env.is_stage(*st) as i32;
        }
    }
    fn post_process_always(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        for k in 0..4 {
            io.lights[k] = self.light_sums[k] as f32 * ctx.inverse_channels;
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("invert".into(), (self.invert as f64).into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("invert").and_then(|v| v.as_f64()) {
            self.invert = v as f32;
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Mult

pub static MULT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.mult",
    name: "Meridian Mult",
    family: "Meridian",
    description: "1:6 or dual 1:3 multiple",
    tags: &["multiple", "poly"],
    hp: 3,
    params: &[],
    inputs: &["Signal A", "Signal B"],
    outputs: &["Signal A", "Signal A", "Signal A", "Signal B", "Signal B", "Signal B"],
    lights: 0,
    origin: origin("Bogaudio-Mult"),
};

#[derive(Default)]
pub struct MultM;

fn write_voltages(io: &mut ModuleIo, out: usize, src: &[f32; 16], n: usize) {
    let o = &mut io.outputs[out];
    o.set_channels(n);
    let ch = o.channels();
    o.voltages[..ch].copy_from_slice(&src[..ch]);
}

impl BgImpl for MultM {
    fn spec(&self) -> &'static ModuleSpec {
        &MULT_SPEC
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut n = io.inputs[0].channels();
        let mut src = io.inputs[0].voltages;
        for o in 0..3 {
            write_voltages(io, o, &src, n);
        }
        if io.inputs[1].is_connected() {
            n = io.inputs[1].channels();
            src = io.inputs[1].voltages;
        }
        for o in 3..6 {
            write_voltages(io, o, &src, n);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// PolyMult

pub static POLYMULT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.polymult",
    name: "Meridian Poly Mult",
    family: "Meridian",
    description: "Copies a mono signal to every channel of a poly cable",
    tags: &["multiple", "poly"],
    hp: 3,
    params: &[ParamSpec::knob("Polyphony channels", 1.0, 16.0, 1.0).snapped()],
    inputs: &["Channels CV", "Signal"],
    outputs: &["Signal", "Signal", "Signal", "Signal"],
    lights: 0,
    origin: origin("Bogaudio-PolyMult"),
};

#[derive(Default)]
pub struct PolyMultM;

impl BgImpl for PolyMultM {
    fn spec(&self) -> &'static ModuleSpec {
        &POLYMULT_SPEC
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut cn = dsp::f2i32(dsp::clamp(io.params[0], 1.0, 16.0));
        if io.inputs[0].is_connected() {
            let ch = io.inputs[0].channels();
            cn = if ch == 1 { dsp::f2i32(dsp::clamp(libm::roundf(io.inputs[0].voltage(0) / 10.0 * cn as f32), 1.0, 16.0)) } else { ch as i32 };
        }
        let v = io.inputs[1].voltage(0);
        for o in 0..4 {
            io.outputs[o].set_channels(cn as usize);
        }
        for c in 0..cn as usize {
            for o in 0..4 {
                io.outputs[o].set_voltage(v, c);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Offset

pub static OFFSET_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.offset",
    name: "Meridian Offset",
    family: "Meridian",
    description: "CV offset and scaler",
    tags: &["attenuator", "poly"],
    hp: 3,
    params: &[ParamSpec::knob("Offset", -1.0, 1.0, 0.0).unit(" V", 0.0, 10.0, 0.0), ParamSpec::knob("Scale", -1.0, 1.0, SQUARE_ROOT_ONE_TENTH)],
    inputs: &["Offset CV", "Scale CV", "Signal"],
    outputs: &["Signal"],
    lights: 0,
    origin: origin("Bogaudio-Offset"),
};

#[derive(Default)]
pub struct OffsetM {
    pub disable_output_limit: bool,
    offset_first: bool,
}

fn knob_value(io: &ModuleIo, knob: usize, cv: usize, c: usize) -> f32 {
    let mut v = io.params[knob];
    if io.inputs[cv].is_connected() {
        v *= dsp::clamp(io.inputs[cv].poly_voltage(c) / 10.0, -1.0, 1.0);
    }
    v
}

impl BgImpl for OffsetM {
    fn spec(&self) -> &'static ModuleSpec {
        &OFFSET_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(2, 0)]
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[2].channels()
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let offset = knob_value(io, 0, 0, c) * 10.0;
        let mut scale = knob_value(io, 1, 1, c);
        scale = if scale < 0.0 { -(scale * scale) } else { scale * scale };
        scale *= 10.0;
        let mut out = io.inputs[2].voltage(c);
        if self.offset_first {
            out += offset;
            out *= scale;
        } else {
            out *= scale;
            out += offset;
        }
        if !self.disable_output_limit {
            out = dsp::clamp(out, -12.0, 12.0);
        }
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(out, c);
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("disableOutputLimit".into(), self.disable_output_limit.into());
        root.insert("offset_first".into(), self.offset_first.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("disableOutputLimit") {
            self.disable_output_limit = v == &serde_json::Value::Bool(true);
        }
        if let Some(v) = root.get("offset_first").and_then(|v| v.as_bool()) {
            self.offset_first = v;
        }
    }
}

// ------------------------------------------------------------------------------------------------
// MixerChannel + Mix1

pub const MIXER_MAX_DB: f32 = 6.0;
pub const MIXER_MIN_DB: f32 = dsp::AMP_MIN_DB;
pub const MIXER_SLEW_MS: f32 = 5.0;

/// Bogaudio `MixerChannel`.
#[derive(Clone, Debug)]
pub struct MixerChannel {
    amp: Amplifier,
    level_sl: SlewLimiter,
    level_cv_sl: SlewLimiter,
    rms_f: RootMeanSquare,
    pub out: f32,
    pub rms: f32,
}

impl MixerChannel {
    pub fn new(sample_rate: f32) -> Self {
        let mut m = MixerChannel { amp: Amplifier::default(), level_sl: SlewLimiter::default(), level_cv_sl: SlewLimiter::default(), rms_f: RootMeanSquare::new(1000.0, 1.0, 300.0), out: 0.0, rms: 0.0 };
        m.set_sample_rate(sample_rate);
        m.rms_f.avg.set_sensitivity(0.05);
        m
    }
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.level_sl.set_params(sr, MIXER_SLEW_MS, MIXER_MAX_DB - MIXER_MIN_DB);
        self.level_cv_sl.set_params(sr, MIXER_SLEW_MS, 1.0);
        self.rms_f.avg.set_sample_rate(sr);
    }
    pub fn reset(&mut self) {
        self.out = 0.0;
        self.rms = 0.0;
    }
    /// `level`/`mute` are param values, `level_cv`/`mute_cv` the inputs (None if absent).
    #[allow(clippy::too_many_arguments)]
    pub fn next(&mut self, sample: f32, solo: bool, c: usize, linear_cv: bool, level: f32, mute_param: f32, level_cv: &crate::rack::Port, mute_cv: Option<&crate::rack::Port>) {
        let cv = if level_cv.is_connected() { dsp::clamp(level_cv.poly_voltage(c) / 10.0, 0.0, 1.0) } else { 1.0 };
        let mut mute = mute_param;
        if let Some(m) = mute_cv {
            mute += dsp::clamp(m.poly_voltage(c), 0.0, 10.0);
        }
        let muted = if solo { mute < 2.0 } else { mute > 0.5 };
        if muted {
            let l = self.level_sl.next(MIXER_MIN_DB);
            self.amp.set_level(l);
        } else {
            let mut l = dsp::clamp(level, 0.0, 1.0);
            if !linear_cv {
                l *= cv;
            }
            l *= MIXER_MAX_DB - MIXER_MIN_DB;
            l += MIXER_MIN_DB;
            let l = self.level_sl.next(l);
            self.amp.set_level(l);
        }
        self.out = self.amp.next(sample);
        if linear_cv {
            self.out *= self.level_cv_sl.next(cv);
        }
        self.rms = self.rms_f.next(self.out / 5.0);
    }
}

pub static MIX1_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.mix1",
    name: "Meridian Fader",
    family: "Meridian",
    description: "Fader/amplifier with CV-controllable mute",
    tags: &["vca", "poly"],
    hp: 3,
    params: &[
        ParamSpec::knob("Level", 0.0, 1.0, 60.0 / 66.0).unit("dB", 0.0, 66.0, -60.0),
        ParamSpec::switch("Mute", 0.0, 1.0, 0.0, &["Unmuted", "Muted"]),
    ],
    inputs: &["Mute CV", "Level CV", "Signal"],
    outputs: &["Signal"],
    lights: 0,
    origin: origin("Bogaudio-Mix1"),
};

#[derive(Default)]
pub struct Mix1M {
    engines: [Option<Box<MixerChannel>>; MAX_CHANNELS],
    linear_cv: bool,
    rms_sum: f32,
    pub rms: f32,
}

impl BgImpl for Mix1M {
    fn spec(&self) -> &'static ModuleSpec {
        &MIX1_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(2, 0)]
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for e in self.engines.iter_mut().take(ctx.channels).flatten() {
            e.set_sample_rate(ctx.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[2].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        let mut e = MixerChannel::new(1000.0);
        e.set_sample_rate(ctx.sample_rate);
        self.engines[c] = Some(Box::new(e));
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn process_always(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, _args: &ProcessArgs) {
        self.rms_sum = 0.0;
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let e = self.engines[c].as_mut().unwrap();
        let (lp, mp) = (io.params[0], io.params[1]);
        let input = io.inputs[2].voltage(c);
        e.next(input, false, c, self.linear_cv, lp, mp, &io.inputs[1], Some(&io.inputs[0]));
        self.rms_sum += e.rms;
        io.outputs[0].set_channels(ctx.channels);
        io.outputs[0].set_voltage(e.out, c);
    }
    fn post_process_always(&mut self, ctx: &Ctx, _io: &mut ModuleIo, _args: &ProcessArgs) {
        self.rms = self.rms_sum * ctx.inverse_channels;
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("linear_cv".into(), self.linear_cv.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("linear_cv").and_then(|v| v.as_bool()) {
            self.linear_cv = v;
        }
    }
}

// ------------------------------------------------------------------------------------------------
// VCA

pub static VCA_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.vca",
    name: "Meridian Dual VCA",
    family: "Meridian",
    description: "Dual voltage-controlled attenuator, decibel or linear",
    tags: &["vca", "dual", "poly"],
    hp: 3,
    params: &[ParamSpec::knob("Level 1", 0.0, 1.0, 0.8), ParamSpec::knob("Level 2", 0.0, 1.0, 0.8), ParamSpec::switch("Linear", 0.0, 1.0, 0.0, &["Disabled", "Enabled"])],
    inputs: &["Level 1 CV", "Signal 1", "Level 2 CV", "Signal 2"],
    outputs: &["Signal 1", "Signal 2"],
    lights: 0,
    origin: origin("Bogaudio-VCA"),
};

pub struct VcaM {
    amp: [[Amplifier; MAX_CHANNELS]; 2],
    sl: [[SlewLimiter; MAX_CHANNELS]; 2],
}

impl Default for VcaM {
    fn default() -> Self {
        let mut v = VcaM { amp: [[Amplifier::default(); MAX_CHANNELS]; 2], sl: [[SlewLimiter::default(); MAX_CHANNELS]; 2] };
        // Constructor calls sampleRateChange() with the engine's current rate.
        v.set_rates(48000.0);
        v
    }
}

impl VcaM {
    fn set_rates(&mut self, sr: f32) {
        for k in 0..2 {
            for s in &mut self.sl[k] {
                s.set_params(sr, 5.0, 1.0);
            }
        }
    }
    fn step(&mut self, io: &mut ModuleIo, k: usize, linear: bool) {
        let (inp, out, knob, cv) = if k == 0 { (1, 0, 0, 0) } else { (3, 1, 1, 2) };
        if !(io.inputs[inp].is_connected() && io.outputs[out].is_connected()) {
            return;
        }
        let n = io.inputs[inp].channels();
        io.outputs[out].set_channels(n);
        for c in 0..n {
            let mut level = io.params[knob];
            if io.inputs[cv].is_connected() {
                level *= dsp::clamp(io.inputs[cv].poly_voltage(c) / 10.0, 0.0, 1.0);
            }
            level = self.sl[k][c].next(level);
            let x = io.inputs[inp].voltage(c);
            if linear {
                io.outputs[out].set_voltage(level * x, c);
            } else {
                level = 1.0 - level;
                level *= dsp::AMP_MIN_DB;
                self.amp[k][c].set_level(level);
                io.outputs[out].set_voltage(self.amp[k][c].next(x), c);
            }
        }
    }
}

impl BgImpl for VcaM {
    fn spec(&self) -> &'static ModuleSpec {
        &VCA_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(1, 0), (3, 1)]
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.set_rates(ctx.sample_rate);
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let linear = io.params[2] > 0.5;
        self.step(io, 0, linear);
        self.step(io, 1, linear);
    }
}

// ------------------------------------------------------------------------------------------------
// VCAmp

pub static VCAMP_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.vcamp",
    name: "Meridian Boost VCA",
    family: "Meridian",
    description: "Voltage-controlled amplifier with 12 dB of gain and soft saturation",
    tags: &["vca", "poly"],
    hp: 3,
    params: &[ParamSpec::knob("Level", 0.0, 1.0, 60.0 / 72.0).unit(" dB", 0.0, 72.0, -60.0)],
    inputs: &["Level CV", "Signal"],
    outputs: &["Signal"],
    lights: 0,
    origin: origin("Bogaudio-VCAmp"),
};

const VCAMP_MAX_DB: f32 = 12.0;

pub struct VcAmpM {
    amp: [Amplifier; MAX_CHANNELS],
    sl: [SlewLimiter; MAX_CHANNELS],
    rms: alloc::vec::Vec<RootMeanSquare>,
    pub rms_level: f32,
}

impl Default for VcAmpM {
    fn default() -> Self {
        let mut v = VcAmpM { amp: [Amplifier::default(); MAX_CHANNELS], sl: [SlewLimiter::default(); MAX_CHANNELS], rms: (0..MAX_CHANNELS).map(|_| RootMeanSquare::new(1000.0, 1.0, 300.0)).collect(), rms_level: 0.0 };
        v.set_rates(48000.0);
        for r in &mut v.rms {
            r.avg.set_sensitivity(0.05);
        }
        v
    }
}

impl VcAmpM {
    fn set_rates(&mut self, sr: f32) {
        for c in 0..MAX_CHANNELS {
            self.sl[c].set_params(sr, MIXER_SLEW_MS, VCAMP_MAX_DB - dsp::AMP_MIN_DB);
            self.rms[c].avg.set_sample_rate(sr);
        }
    }
}

impl BgImpl for VcAmpM {
    fn spec(&self) -> &'static ModuleSpec {
        &VCAMP_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(1, 0)]
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.set_rates(ctx.sample_rate);
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        if io.inputs[1].is_connected() {
            let n = io.inputs[1].channels();
            io.outputs[0].set_channels(n);
            let mut sum = 0.0f32;
            for c in 0..n {
                let mut level = io.params[0];
                if io.inputs[0].is_connected() {
                    level *= dsp::clamp(io.inputs[0].poly_voltage(c), 0.0, 10.0) / 10.0;
                }
                level *= VCAMP_MAX_DB - dsp::AMP_MIN_DB;
                level += dsp::AMP_MIN_DB;
                let l = self.sl[c].next(level);
                self.amp[c].set_level(l);
                let out = dsp::saturate(self.amp[c].next(io.inputs[1].voltage(c)));
                io.outputs[0].set_voltage(out, c);
                sum += self.rms[c].next(out / 5.0);
            }
            self.rms_level = sum / n as f32;
        } else {
            self.rms_level = 0.0;
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Unison

pub static UNISON_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.unison",
    name: "Meridian Unison",
    family: "Meridian",
    description: "Spreads a mono pitch/gate into detuned polyphonic unison voices",
    tags: &["poly", "utility", "unison"],
    hp: 3,
    params: &[ParamSpec::knob("Channels", 1.0, 16.0, 1.0).snapped(), ParamSpec::knob("Detune", 0.0, 50.0, 0.0)],
    inputs: &["Detune CV", "Pitch (1V/octave)", "Gate"],
    outputs: &["Pitch (1V/octave)", "Gate"],
    lights: 0,
    origin: origin("Bogaudio-Unison"),
};

#[derive(Default)]
pub struct UnisonM {
    channels: i32,
    cents: f32,
}

impl BgImpl for UnisonM {
    fn spec(&self) -> &'static ModuleSpec {
        &UNISON_SPEC
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.channels = dsp::f2i32(io.params[0]).min(16).max(1);
        self.cents = dsp::clamp(io.params[1], 0.0, 50.0);
        if io.inputs[0].is_connected() {
            self.cents *= dsp::clamp(io.inputs[0].voltage(0) / 10.0, 0.0, 1.0);
        }
        self.cents /= 100.0;
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        let pitch = io.inputs[1].voltage(0);
        let gate = io.inputs[2].voltage(0);
        let n = self.channels.max(0) as usize;
        io.outputs[0].set_channels(n);
        io.outputs[1].set_channels(n);
        if self.cents < 0.001 {
            for c in 0..n {
                io.outputs[0].set_voltage(pitch, c);
                io.outputs[1].set_voltage(gate, c);
            }
        } else {
            let mut offset = 0usize;
            if self.channels % 2 == 1 {
                offset = 1;
                io.outputs[0].set_voltage(pitch, 0);
                io.outputs[1].set_voltage(gate, 0);
            }
            let divisions = 1.0 / ((n - offset) / 2) as f32;
            for c in 0..n - offset {
                let cents = self.cents * divisions * (1 + c / 2) as f32;
                let p = pitch + (if c % 2 == 0 { 1.0 } else { -1.0 }) * cents * (1.0 / 12.0);
                io.outputs[0].set_voltage(p, c + offset);
                io.outputs[1].set_voltage(gate, c + offset);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// VCM

pub static VCM_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.vcm",
    name: "Meridian VC Mixer",
    family: "Meridian",
    description: "4-channel voltage-controlled mixer with exponential or linear levels",
    tags: &["mixer", "vca", "poly"],
    hp: 10,
    params: &[
        ParamSpec::knob("Level 1", 0.0, 1.0, 0.8),
        ParamSpec::knob("Level 2", 0.0, 1.0, 0.8),
        ParamSpec::knob("Level 3", 0.0, 1.0, 0.8),
        ParamSpec::knob("Level 4", 0.0, 1.0, 0.8),
        ParamSpec::knob("Mix level", 0.0, 1.0, 0.8),
        ParamSpec::switch("Linear", 0.0, 1.0, 0.0, &["Off", "On"]),
    ],
    inputs: &["Signal 1", "Level 1 CV", "Signal 2", "Level 2 CV", "Signal 3", "Level 3 CV", "Signal 4", "Level 4 CV", "Mix level CV"],
    outputs: &["Mix"],
    lights: 0,
    origin: origin("Bogaudio-VCM"),
};

pub struct VcmM {
    amp: [[Amplifier; MAX_CHANNELS]; 4],
    pub disable_output_limit: bool,
}

impl Default for VcmM {
    fn default() -> Self {
        VcmM { amp: [[Amplifier::default(); MAX_CHANNELS]; 4], disable_output_limit: false }
    }
}

impl BgImpl for VcmM {
    fn spec(&self) -> &'static ModuleSpec {
        &VCM_SPEC
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[0].channels()
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let linear = io.params[5] > 0.5;
        let mut out = 0.0f32;
        for k in 0..4 {
            let input = &io.inputs[k * 2];
            let s = if !input.is_connected() {
                0.0
            } else {
                let mut level = io.params[k];
                let cv = &io.inputs[k * 2 + 1];
                if cv.is_connected() {
                    level *= dsp::clamp(cv.poly_voltage(c) / 10.0, 0.0, 1.0);
                }
                if linear {
                    level * input.poly_voltage(c)
                } else {
                    level = 1.0 - level;
                    level *= dsp::AMP_MIN_DB;
                    self.amp[k][c].set_level(level);
                    self.amp[k][c].next(input.poly_voltage(c))
                }
            };
            if k == 0 {
                out = s;
            } else {
                out += s;
            }
        }
        let mut level = io.params[4];
        if io.inputs[8].is_connected() {
            level *= dsp::clamp(io.inputs[8].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        out *= level;
        if !self.disable_output_limit {
            out = dsp::clamp(out, -12.0, 12.0);
        }
        io.outputs[0].set_channels(ctx.channels);
        // The original multiplies by the mix level a second time here.
        io.outputs[0].set_voltage(level * out, c);
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut serde_json::Map<alloc::string::String, serde_json::Value>) {
        root.insert("disableOutputLimit".into(), self.disable_output_limit.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("disableOutputLimit") {
            self.disable_output_limit = v == &serde_json::Value::Bool(true);
        }
    }
}
