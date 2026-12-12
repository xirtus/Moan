// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian dynamics: port of Bogaudio Pressor
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::base::{BgImpl, Ctx};
use super::dsp::{self, powf, Amplifier, CrossFader, RootMeanSquare, SlewLimiter};
use super::{origin, SQUARE_ROOT_ONE_TENTH};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

pub static PRESSOR_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.pressor",
    name: "Meridian Compressor",
    family: "Meridian",
    description: "Stereo compressor / noise gate with sidechain, peak or RMS detection and soft knee",
    tags: &["dynamics", "compressor", "gate", "stereo", "poly"],
    hp: 15,
    params: &[
        ParamSpec::knob("Threshold", 0.0, 1.0, 0.8),
        ParamSpec::knob("Ratio", 0.0, 1.0, 0.55159),
        ParamSpec::knob("Attack", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::knob("Release", 0.0, 1.0, SQUARE_ROOT_ONE_TENTH),
        ParamSpec::knob("Output gain", 0.0, 1.0, 0.0).unit(" dB", 0.0, 24.0, 0.0),
        ParamSpec::knob("Input gain", -1.0, 1.0, 0.0).unit(" dB", 0.0, 12.0, 0.0),
        ParamSpec::knob("Detector mix", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Mode", 0.0, 1.0, 1.0, &["Noise gate", "Compressor"]),
        ParamSpec::switch("Dectector mode", 0.0, 1.0, 1.0, &["Peak", "RMS"]),
        ParamSpec::switch("Knee", 0.0, 1.0, 1.0, &["Hard", "Soft"]),
    ],
    inputs: &["Left", "Sidechain", "Threshold", "Ratio", "Right", "Attack", "Release", "Input gain", "Output gain"],
    outputs: &["Envelope", "Left", "Right"],
    lights: 0,
    origin: origin("Bogaudio-Pressor"),
};

struct PressorEngine {
    threshold_db: f32,
    ratio: f32,
    ratio_knob: f32,
    in_gain: f32,
    in_level: f32,
    out_gain: f32,
    out_level: f32,
    last_env: f32,
    attack_sl: SlewLimiter,
    release_sl: SlewLimiter,
    detector_mix: CrossFader,
    detector_rms: RootMeanSquare,
    amplifier: Amplifier,
}

impl PressorEngine {
    fn new(sr: f32) -> Self {
        let mut rms = RootMeanSquare::new(1000.0, 1.0, 50.0);
        rms.avg.set_sample_rate(sr);
        PressorEngine {
            threshold_db: 0.0,
            ratio: 0.0,
            ratio_knob: -1.0,
            in_gain: -1.0,
            in_level: 0.0,
            out_gain: -1.0,
            out_level: 0.0,
            last_env: 0.0,
            attack_sl: SlewLimiter::default(),
            release_sl: SlewLimiter::default(),
            detector_mix: CrossFader::default(),
            detector_rms: rms,
            amplifier: Amplifier::default(),
        }
    }
}

pub struct PressorM {
    engines: Vec<Option<Box<PressorEngine>>>,
    /// Gain reduction of channel 0, for the panel meter.
    pub compression_db: f32,
    compressor_mode: bool,
    rms_detector: bool,
    soft_knee: bool,
    pub threshold_range: f32,
}

impl Default for PressorM {
    fn default() -> Self {
        PressorM { engines: Vec::new(), compression_db: 0.0, compressor_mode: true, rms_detector: true, soft_knee: true, threshold_range: 1.0 }
    }
}

impl PressorM {
    fn e(&mut self, c: usize) -> &mut PressorEngine {
        self.engines[c].as_mut().unwrap()
    }
}

impl BgImpl for PressorM {
    fn spec(&self) -> &'static ModuleSpec {
        &PRESSOR_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 1), (4, 2)]
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            self.e(c).detector_rms.avg.set_sample_rate(ctx.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        // The original also tests outputs[LEFT_INPUT / RIGHT_INPUT / SIDECHAIN_INPUT], i.e. output
        // indices 0, 4 (out of range) and 1.
        io.outputs.iter().take(3).any(|o| o.is_connected())
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[0].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        if self.engines.len() <= c {
            self.engines.resize_with(c + 1, || None);
        }
        self.engines[c] = Some(Box::new(PressorEngine::new(ctx.sample_rate)));
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.compressor_mode = io.params[7] > 0.5;
        self.rms_detector = io.params[8] > 0.5;
        self.soft_knee = io.params[9] > 0.5;
    }
    fn modulate_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let range = self.threshold_range;
        let e = self.e(c);
        e.threshold_db = io.params[0];
        if io.inputs[2].is_connected() {
            e.threshold_db *= dsp::clamp(io.inputs[2].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        e.threshold_db *= 30.0;
        e.threshold_db -= 24.0;
        e.threshold_db *= range;

        let mut ratio = io.params[1];
        if io.inputs[3].is_connected() {
            ratio *= dsp::clamp(io.inputs[3].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        if e.ratio_knob != ratio {
            e.ratio_knob = ratio;
            ratio = powf(ratio, 1.5);
            ratio = 1.0 - ratio;
            ratio = (ratio as f64 * core::f64::consts::PI) as f32;
            ratio *= 0.25;
            ratio = libm::tan(ratio as f64) as f32;
            ratio = 1.0 / ratio;
            e.ratio = ratio;
        }

        let sr = ctx.sample_rate;
        let mut attack = io.params[2];
        if io.inputs[5].is_connected() {
            attack *= dsp::clamp(io.inputs[5].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        attack *= attack;
        e.attack_sl.set_params(sr, attack * 500.0, 10.0);
        let mut release = io.params[3];
        if io.inputs[6].is_connected() {
            release *= dsp::clamp(io.inputs[6].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        release *= release;
        e.release_sl.set_params(sr, release * 2000.0, 10.0);

        let mut in_gain = io.params[5];
        if io.inputs[7].is_connected() {
            in_gain = dsp::clamp(in_gain + io.inputs[7].poly_voltage(c) / 5.0, -1.0, 1.0);
        }
        in_gain *= 12.0;
        if e.in_gain != in_gain {
            e.in_gain = in_gain;
            e.in_level = dsp::decibels_to_amplitude(in_gain);
        }
        let mut out_gain = io.params[4];
        if io.inputs[8].is_connected() {
            out_gain = dsp::clamp(out_gain + io.inputs[8].poly_voltage(c) / 5.0, 0.0, 1.0);
        }
        out_gain *= 24.0;
        if e.out_gain != out_gain {
            e.out_gain = out_gain;
            e.out_level = dsp::decibels_to_amplitude(out_gain);
        }
        e.detector_mix.set_params(io.params[6], 0.0, true);
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let (rms_mode, comp_mode, soft) = (self.rms_detector, self.compressor_mode, self.soft_knee);
        let e = self.e(c);
        let left = io.inputs[0].poly_voltage(c) * e.in_level;
        let right = io.inputs[4].poly_voltage(c) * e.in_level;
        let mut env = left + right;
        if io.inputs[1].is_connected() {
            env = e.detector_mix.next(env, io.inputs[1].poly_voltage(c));
        }
        env = if rms_mode { e.detector_rms.next(env) } else { env.abs() };
        env = if env > e.last_env { e.attack_sl.next_from(env, e.last_env) } else { e.release_sl.next_from(env, e.last_env) };
        e.last_env = env;
        let detector_db = dsp::amplitude_to_decibels(env / 5.0);
        let compression_db = if comp_mode {
            dsp::compressor_db(detector_db, e.threshold_db, e.ratio, soft)
        } else {
            dsp::noise_gate_db(detector_db, e.threshold_db, e.ratio, soft)
        };
        e.amplifier.set_level(-compression_db);
        let l_out = dsp::saturate(e.amplifier.next(left) * e.out_level);
        let r_out = dsp::saturate(e.amplifier.next(right) * e.out_level);
        if c == 0 {
            self.compression_db = compression_db;
            for k in 0..3 {
                io.outputs[k].set_channels(ctx.channels);
            }
        }
        io.outputs[0].set_voltage(env, c);
        if io.outputs[1].is_connected() {
            io.outputs[1].set_voltage(l_out, c);
        }
        if io.outputs[2].is_connected() {
            io.outputs[2].set_voltage(r_out, c);
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("threshold_range".into(), (self.threshold_range as f64).into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("threshold_range") {
            self.threshold_range = dsp::fmax(0.0, dsp::json::real(v));
        }
    }
}
