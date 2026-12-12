// SPDX-License-Identifier: GPL-3.0-or-later
//! Relic utilities: ports of MockbaModular `Filtah` (4-pole LP/HP/BP), `Shapah` (ADSR),
//! `Mixah`, `Mixah3`, `Feidah`, `FeidahS`, `Pannah`, `Holdah`, `ReVoltah`, `Selectah`,
//! `PSelectah`, `Comparator`, the dual logic gates, `Countah` and `Dividah`.

use super::{mm_cos1, mm_sin1, origin};
use crate::dsp::simdmath;
use crate::dsp::{clamp, crossfade, powf_std, ClockDivider, Random};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

macro_rules! spec {
    ($name:ident, $id:literal, $title:literal, $desc:literal, $model:literal, [$($tag:literal),*], $hp:literal, $p:expr, $i:expr, $o:expr) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Relic",
            description: $desc,
            tags: &[$($tag),*],
            hp: $hp,
            params: $p,
            inputs: $i,
            outputs: $o,
            lights: 0,
            origin: Origin { model: $model, ..origin("") },
        };
    };
}

// ---------------------------------------------------------------------------------------------
// Filtah

spec!(FILTER_SPEC, "europa.relic.filter", "Relic Filter", "Four-pole resonant low-, high- and band-pass with cutoff and resonance CV",
    "Filtah", ["filter", "vcf", "polyphonic"], 3,
    &[
        ParamSpec::switch("Mode", 0.0, 2.0, 0.0, &["Low pass", "High pass", "Band pass"]),
        ParamSpec::knob("Cutoff", 0.0, 100.0, 100.0).unit("%", 0.0, 1.0, 0.0),
        ParamSpec::knob("Resonance", 0.0, 0.85, 0.0),
        ParamSpec::knob("Output", -25.0, 25.0, 0.0).unit(" dB", 0.0, 1.0, 0.0),
    ],
    &["Cutoff CV", "Resonance CV", "Audio"], &["Audio"]);

#[derive(Clone, Copy, Default)]
struct FiltahLane {
    src_k: f32,
    src_p: f32,
    src_r: f32,
    y1: f32,
    y2: f32,
    y3: f32,
    y4: f32,
    oldx: f32,
    oldy1: f32,
    oldy2: f32,
    oldy3: f32,
}

#[derive(Default)]
pub struct Filter {
    lanes: [FiltahLane; 16],
}

impl RackModule for Filter {
    fn spec(&self) -> &'static ModuleSpec {
        &FILTER_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let ftype = io.params[0] as i32;
        let sx = 16.0 + io.params[1] * 1.20103;
        let res = io.params[2];
        let outgain = powf_std(10.0, io.params[3] / 20.0);
        let ln1059 = libm::log(1.059f32 as f64) as f32;
        let ln_e = libm::log(core::f64::consts::E as f32 as f64) as f32;
        let channels = io.inputs[2].channels().max(1);
        let modc = io.inputs[0].is_connected();
        let modr = io.inputs[1].is_connected();
        let rate = args.sample_rate;
        let blocks = (channels + 3) / 4 * 4;
        for ch in 0..blocks {
            let mut sxv = sx;
            if modc {
                sxv *= io.inputs[0].voltages[ch] / 10.0;
            }
            let cutoff = libm::floorf(simdmath::exp(sxv * ln1059) * 8.17742);
            let mut resv = res;
            if modr {
                resv *= io.inputs[1].voltages[ch] / 10.0;
            }
            let input = io.inputs[2].voltages[ch];
            let l = &mut self.lanes[ch];
            let f = 2.0 * cutoff / rate;
            let tgt_k = 3.6 * f - 1.6 * f * f - 1.0;
            let tgt_p = (tgt_k + 1.0) * 0.5;
            let scale = simdmath::exp((1.0 - tgt_p) * 1.386249 * ln_e);
            let tgt_r = resv * scale;
            let d_p = tgt_p - l.src_p;
            let mut tp = l.src_p;
            l.src_p = tgt_p;
            let d_k = tgt_k - l.src_k;
            let mut tk = l.src_k;
            l.src_k = tgt_k;
            let d_r = tgt_r - l.src_r;
            let mut tr = l.src_r;
            l.src_r = tgt_r;
            tk += d_k;
            tp += d_p;
            tr += d_r;
            let x = input - tr * l.y4;
            l.y1 = x * tp + l.oldx * tp - tk * l.y1;
            l.y2 = l.y1 * tp + l.oldy1 * tp - tk * l.y2;
            l.y3 = l.y2 * tp + l.oldy2 * tp - tk * l.y3;
            l.y4 = l.y3 * tp + l.oldy3 * tp - tk * l.y4;
            l.oldx = x;
            l.oldy1 = l.y1;
            l.oldy2 = l.y2;
            l.oldy3 = l.y3;
            let out = match ftype {
                0 => l.y4,
                1 => input - l.y4,
                _ => 6.0 * (l.y3 - l.y4),
            };
            io.outputs[0].voltages[ch] = out * outgain;
        }
        io.outputs[0].set_channels(channels);
    }
}

// ---------------------------------------------------------------------------------------------
// Shapah

const MIN_TIME: f32 = 1e-3;
const MAX_TIME: f32 = 10.0;
const LAMBDA_BASE: f32 = MAX_TIME / MIN_TIME;

spec!(ENVELOPE_SPEC, "europa.relic.envelope", "Relic Envelope", "Polyphonic ADSR with retrigger input",
    "Shapah", ["envelope", "adsr", "polyphonic"], 3,
    &[
        ParamSpec::knob("Attack", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
        ParamSpec::knob("Decay", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
        ParamSpec::knob("Sustain", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Release", 0.0, 1.0, 0.5).unit(" ms", LAMBDA_BASE, MIN_TIME * 1000.0, 0.0),
    ],
    &["Gate", "Retrigger"], &["Envelope"]);

pub struct Envelope {
    attacking: [bool; 16],
    env: [f32; 16],
    trigger_high: [bool; 16],
    div: ClockDivider,
    attack_lambda: [f32; 16],
    decay_lambda: [f32; 16],
    release_lambda: [f32; 16],
    sustain: [f32; 16],
}

impl Default for Envelope {
    fn default() -> Self {
        Envelope {
            attacking: [false; 16],
            env: [0.0; 16],
            // TSchmittTrigger<float_4> starts high
            trigger_high: [true; 16],
            div: ClockDivider::new(16),
            attack_lambda: [0.0; 16],
            decay_lambda: [0.0; 16],
            release_lambda: [0.0; 16],
            sustain: [0.0; 16],
        }
    }
}

impl RackModule for Envelope {
    fn spec(&self) -> &'static ModuleSpec {
        &ENVELOPE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels();
        let blocks = (channels + 3) / 4 * 4;
        if self.div.process() {
            let a = clamp(io.params[0], 0.0, 1.0);
            let d = clamp(io.params[1], 0.0, 1.0);
            let s = clamp(io.params[2], 0.0, 1.0);
            let r = clamp(io.params[3], 0.0, 1.0);
            for ch in 0..blocks {
                self.attack_lambda[ch] = simdmath::pow_scalar_base(LAMBDA_BASE, -a) / MIN_TIME;
                self.decay_lambda[ch] = simdmath::pow_scalar_base(LAMBDA_BASE, -d) / MIN_TIME;
                self.release_lambda[ch] = simdmath::pow_scalar_base(LAMBDA_BASE, -r) / MIN_TIME;
                self.sustain[ch] = s;
            }
        }
        for ch in 0..blocks {
            let gate = io.inputs[0].voltages[ch] >= 1.0;
            let rt = if io.inputs[1].channels == 1 { io.inputs[1].voltages[0] } else { io.inputs[1].voltages[ch] };
            let on = rt >= 1.0;
            let off = rt <= 0.0;
            let triggered = !self.trigger_high[ch] && on;
            self.trigger_high[ch] = on || (self.trigger_high[ch] && !off);
            if triggered {
                self.attacking[ch] = true;
            }
            let target = if gate { if self.attacking[ch] { 1.2 } else { self.sustain[ch] } } else { 0.0 };
            let lambda = if gate {
                if self.attacking[ch] { self.attack_lambda[ch] } else { self.decay_lambda[ch] }
            } else {
                self.release_lambda[ch]
            };
            self.env[ch] += (target - self.env[ch]) * lambda * args.sample_time;
            if self.env[ch] >= 1.0 {
                self.attacking[ch] = false;
            }
            if !gate {
                self.attacking[ch] = true;
            }
            io.outputs[0].voltages[ch] = 10.0 * self.env[ch];
        }
        io.outputs[0].set_channels(channels);
    }
}

// ---------------------------------------------------------------------------------------------
// Mixah / Mixah3 / Feidah / FeidahS / Pannah

spec!(CROSSFADE_SPEC, "europa.relic.crossfade", "Relic Crossfade", "A/B crossfader with CV, VCA input and B phase flip; a voltage source when A is empty",
    "Mixah", ["mixer", "crossfade", "polyphonic"], 3,
    &[ParamSpec::knob("Mix", 0.0, 1.0, 0.5), ParamSpec::switch("B phase", 0.0, 1.0, 0.0, &["Normal", "Inverted"])],
    &["Mix CV", "VCA", "A", "B"], &["Mix"]);

#[derive(Default)]
pub struct Crossfade;

impl RackModule for Crossfade {
    fn spec(&self) -> &'static ModuleSpec {
        &CROSSFADE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mix = if io.inputs[0].is_connected() {
            (5.0 + clamp(io.inputs[0].voltage(0), -5.0, 5.0)) / 10.0
        } else {
            io.params[0]
        };
        let channels = io.inputs[2].channels().max(io.inputs[3].channels()).max(1);
        for c in 0..channels {
            let out = if io.inputs[2].is_connected() {
                let a = io.inputs[2].poly_voltage(c);
                let mut b = io.inputs[3].poly_voltage(c);
                if io.params[1] == 1.0 {
                    b = -b;
                }
                let mut o = crossfade(a, b, mix);
                if io.inputs[1].is_connected() {
                    o *= io.inputs[1].poly_voltage(c) / 10.0;
                }
                o
            } else {
                io.params[0] * 10.0 - 5.0
            };
            io.outputs[0].set_voltage(out, c);
        }
        io.outputs[0].set_channels(channels);
    }
}

spec!(MIX3_SPEC, "europa.relic.mix3", "Relic Mix 3", "Three-input polyphonic mixer with squared-law gains, averaging or additive",
    "Mixah3", ["mixer", "polyphonic"], 3,
    &[ParamSpec::knob("A level", 0.0, 1.0, 0.5), ParamSpec::knob("B level", 0.0, 1.0, 0.5), ParamSpec::knob("C level", 0.0, 1.0, 0.5)],
    &["A", "B", "C"], &["Mix"]);

#[derive(Default)]
pub struct Mix3 {
    /// Additive instead of averaging (menu option).
    pub additive: bool,
}

impl RackModule for Mix3 {
    fn spec(&self) -> &'static ModuleSpec {
        &MIX3_SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "additiveMix": self.additive as i64 }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = super::json_int_flag(j, "additiveMix") {
            self.additive = v;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut mix = [0.0f32; 16];
        let mut max_channels = 1;
        let mut sum = 0.0f32;
        for i in 0..3 {
            if io.inputs[i].is_connected() {
                let channels = io.inputs[i].channels();
                max_channels = max_channels.max(channels);
                let gain = powf_std(io.params[i], 2.0);
                sum += gain;
                for c in 0..channels {
                    mix[c] += io.inputs[i].voltages[c] * gain;
                }
            }
        }
        if !self.additive {
            let d = if 1.0 > sum { 1.0 } else { sum };
            for m in mix.iter_mut() {
                *m /= d;
            }
        }
        if io.outputs[0].is_connected() {
            io.outputs[0].set_channels(max_channels);
            io.outputs[0].voltages = mix;
        }
    }
}

#[inline]
fn log_pot(lin: f32) -> f32 {
    lin / (1.0 + (1.0 - lin) * 6.0)
}

spec!(FADER_SPEC, "europa.relic.fader", "Relic Fader", "Attenuator with VCA input and linear or log taper; a voltage source when unpatched",
    "Feidah", ["attenuator", "vca", "polyphonic"], 3,
    &[ParamSpec::knob("Level", 0.0, 1.0, 1.0)], &["Input", "VCA"], &["Output"]);

#[derive(Default)]
pub struct Fader {
    /// Log taper (menu option).
    pub exponential: bool,
}

impl RackModule for Fader {
    fn spec(&self) -> &'static ModuleSpec {
        &FADER_SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "exponential": self.exponential as i64 }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = super::json_int_flag(j, "exponential") {
            self.exponential = v;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut atten = io.params[0];
        if self.exponential {
            atten = log_pot(atten);
        }
        let channels = io.inputs[0].channels().max(1);
        for c in 0..channels {
            let out = if io.inputs[0].is_connected() {
                if io.inputs[1].is_connected() {
                    io.inputs[0].poly_voltage(c) * atten * (io.inputs[1].poly_voltage(c) / 10.0)
                } else {
                    io.inputs[0].poly_voltage(c) * atten
                }
            } else {
                io.params[0] * 10.0
            };
            io.outputs[0].set_voltage(out, c);
        }
        io.outputs[0].set_channels(channels);
    }
}

spec!(STEREO_FADER_SPEC, "europa.relic.stereo_fader", "Relic Stereo Fader", "Stereo attenuator with VCA input and linear or log taper",
    "FeidahS", ["attenuator", "vca", "stereo", "polyphonic"], 3,
    &[ParamSpec::knob("Level", 0.0, 1.0, 1.0)], &["VCA", "Left", "Right"], &["Left", "Right"]);

#[derive(Default)]
pub struct StereoFader {
    pub exponential: bool,
}

impl RackModule for StereoFader {
    fn spec(&self) -> &'static ModuleSpec {
        &STEREO_FADER_SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "exponential": self.exponential as i64 }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = super::json_int_flag(j, "exponential") {
            self.exponential = v;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut atten = io.params[0];
        if self.exponential {
            atten = log_pot(atten);
        }
        // Upstream counts the left input's channels only.
        let channels = io.inputs[1].channels().max(1);
        let right = io.inputs[2].is_connected();
        for c in 0..channels {
            let (l, r) = if io.inputs[0].is_connected() {
                let vca = io.inputs[0].poly_voltage(c) / 10.0;
                let l = io.inputs[1].poly_voltage(c) * atten * vca;
                (l, if right { io.inputs[2].poly_voltage(c) * atten * vca } else { l })
            } else {
                let l = io.inputs[1].poly_voltage(c) * atten;
                (l, if right { io.inputs[2].poly_voltage(c) * atten } else { l })
            };
            io.outputs[0].set_voltage(l, c);
            io.outputs[1].set_voltage(r, c);
        }
        io.outputs[0].set_channels(channels);
        io.outputs[1].set_channels(channels);
    }
}

spec!(PAN_SPEC, "europa.relic.pan", "Relic Pan", "Panner with linear or constant-power law and (poly) pan CV",
    "Pannah", ["panning", "stereo", "polyphonic"], 3,
    &[ParamSpec::knob("Pan", 0.0, 1.0, 0.5)], &["Pan CV", "Input"], &["Left", "Right"]);

#[derive(Default)]
pub struct Pan {
    /// Constant-power law (menu option).
    pub constant: bool,
}

impl RackModule for Pan {
    fn spec(&self) -> &'static ModuleSpec {
        &PAN_SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "constantPower": self.constant as i64 }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = super::json_int_flag(j, "constantPower") {
            self.constant = v;
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut pan = io.params[0];
        let mut poly_pan = false;
        if io.inputs[0].is_connected() {
            if io.inputs[0].channels() > 1 {
                poly_pan = true;
            } else {
                pan = clamp(io.inputs[0].voltage(0), -5.0, 5.0) / 10.0 + 0.5;
            }
        }
        let channels = io.inputs[1].channels().max(1);
        for c in 0..channels {
            if poly_pan {
                pan = clamp(io.inputs[0].voltage(c), -5.0, 5.0) / 10.0 + 0.5;
            }
            let position = pan + pan - 1.0;
            let angle = (((position + 1.0) / 2.0) as f64 * core::f64::consts::FRAC_PI_2) as f32;
            let (pl, pr) = if self.constant { (mm_cos1(angle), mm_sin1(angle)) } else { (1.0 - pan, pan) };
            let x = io.inputs[1].voltage(c);
            io.outputs[0].set_voltage(x * pl, c);
            io.outputs[1].set_voltage(x * pr, c);
        }
        io.outputs[0].set_channels(channels);
        io.outputs[1].set_channels(channels);
    }
}

// ---------------------------------------------------------------------------------------------
// Holdah / ReVoltah / Selectah / PSelectah / Comparator

spec!(HOLD_SPEC, "europa.relic.hold", "Relic Hold", "Dual sample and hold; samples gaussian noise when the input is empty",
    "Holdah", ["sample and hold", "random", "dual"], 3,
    &[], &["Trigger 1", "Input 1", "Trigger 2", "Input 2"], &["Output 1", "Output 2"]);

pub struct Hold {
    last: [f32; 2],
    was0: [bool; 2],
    rng: Random,
}

impl Default for Hold {
    fn default() -> Self {
        Hold { last: [0.0; 2], was0: [true; 2], rng: Random::default() }
    }
}

impl RackModule for Hold {
    fn spec(&self) -> &'static ModuleSpec {
        &HOLD_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for i in 0..2 {
            if io.inputs[2 * i].voltage(0) > 0.0 {
                if self.was0[i] {
                    self.was0[i] = false;
                    self.last[i] = if io.inputs[2 * i + 1].is_connected() {
                        io.inputs[2 * i + 1].voltage(0)
                    } else {
                        self.rng.normal() * 2.5
                    };
                }
            } else {
                self.was0[i] = true;
            }
        }
        io.outputs[0].set_voltage(self.last[0], 0);
        io.outputs[1].set_voltage(self.last[1], 0);
    }
}

spec!(RANGE_SPEC, "europa.relic.range", "Relic Range", "Maps an input voltage range onto an output range (clamped to +-12 V)",
    "ReVoltah", ["utility", "polyphonic"], 3,
    &[
        ParamSpec::knob("Input minimum", -10.0, 10.0, -10.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Input maximum", -10.0, 10.0, 10.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Output minimum", -10.0, 10.0, -10.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("Output maximum", -10.0, 10.0, 10.0).unit(" V", 0.0, 1.0, 0.0),
    ],
    &["Input"], &["Output"]);

#[derive(Default)]
pub struct Range;

impl RackModule for Range {
    fn spec(&self) -> &'static ModuleSpec {
        &RANGE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let (i0, i1, o0, o1) = (io.params[0], io.params[1], io.params[2], io.params[3]);
        let channels = io.inputs[0].channels().max(1);
        for c in 0..channels {
            let mut v = io.inputs[0].voltage(c);
            let d0 = i1 - i0;
            if d0 != 0.0 {
                v = ((v - i0) / d0) * (o1 - o0) + o0;
            }
            io.outputs[0].set_voltage(clamp(v, -12.0, 12.0), c);
        }
        io.outputs[0].set_channels(channels);
    }
}

spec!(SELECT_SPEC, "europa.relic.select", "Relic Select", "Four-to-one polyphonic selector by knob or CV (2.5 V per step)",
    "Selectah", ["switch", "polyphonic"], 3,
    &[ParamSpec::switch("Input", 0.0, 3.0, 0.0, &["A", "B", "C", "D"])],
    &["Select CV", "A", "B", "C", "D"], &["Selected"]);

#[derive(Default)]
pub struct Select;

impl RackModule for Select {
    fn spec(&self) -> &'static ModuleSpec {
        &SELECT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let sel = if io.inputs[0].is_connected() {
            clamp(libm::floorf(io.inputs[0].voltage(0) / 2.5), 0.0, 3.0) as usize
        } else {
            (io.params[0] as i32).clamp(0, 3) as usize
        };
        let src = sel + 1;
        let channels = io.inputs[src].channels().max(1);
        for c in 0..channels {
            let v = io.inputs[src].voltage(c);
            io.outputs[0].set_voltage(v, c);
        }
        io.outputs[0].set_channels(channels);
    }
}

#[derive(Clone, Copy)]
enum Gate {
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
    Priority,
    Compare,
}

pub struct Logic<const K: usize>;

impl<const K: usize> Default for Logic<K> {
    fn default() -> Self {
        Logic
    }
}

static LOGIC: [Gate; 8] = [Gate::And, Gate::Nand, Gate::Or, Gate::Nor, Gate::Xor, Gate::Xnor, Gate::Priority, Gate::Compare];

static DUAL_IN: [&str; 4] = ["A1", "B1", "A2", "B2"];
static DUAL_OUT: [&str; 2] = ["Q1", "Q2"];

spec!(AND_SPEC, "europa.relic.and", "Relic AND", "Dual AND gate", "DualAND", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(NAND_SPEC, "europa.relic.nand", "Relic NAND", "Dual NAND gate", "DualNAND", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(OR_SPEC, "europa.relic.or", "Relic OR", "Dual OR gate", "DualOR", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(NOR_SPEC, "europa.relic.nor", "Relic NOR", "Dual NOR gate", "DualNOR", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(XOR_SPEC, "europa.relic.xor", "Relic XOR", "Dual XOR gate", "DualXOR", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(XNOR_SPEC, "europa.relic.xnor", "Relic XNOR", "Dual XNOR gate", "DualXNOR", ["logic", "dual"], 3, &[], &DUAL_IN, &DUAL_OUT);
spec!(PRIORITY_SPEC, "europa.relic.priority", "Relic Priority", "Gate priority: (low AND raise) OR high",
    "PSelectah", ["logic"], 3, &[], &["Low", "Raise", "High"], &["Q"]);
spec!(COMPARE_SPEC, "europa.relic.compare", "Relic Compare", "Compares A and B: less, equal, not equal, greater",
    "Comparator", ["logic", "comparator"], 3, &[], &["A", "B"], &["A < B", "A = B", "A != B", "A > B"]);

static LOGIC_SPECS: [&ModuleSpec; 8] = [&AND_SPEC, &NAND_SPEC, &OR_SPEC, &NOR_SPEC, &XOR_SPEC, &XNOR_SPEC, &PRIORITY_SPEC, &COMPARE_SPEC];

pub type And = Logic<0>;
pub type Nand = Logic<1>;
pub type Or = Logic<2>;
pub type Nor = Logic<3>;
pub type Xor = Logic<4>;
pub type Xnor = Logic<5>;
pub type Priority = Logic<6>;
pub type Compare = Logic<7>;

#[inline]
fn g(b: bool) -> f32 {
    if b { 10.0 } else { 0.0 }
}

impl<const K: usize> RackModule for Logic<K> {
    fn spec(&self) -> &'static ModuleSpec {
        LOGIC_SPECS[K]
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut vin = [0.0f32; 4];
        for (i, x) in vin.iter_mut().enumerate().take(io.inputs.len()) {
            *x = io.inputs[i].voltage(0);
        }
        let v = |i: usize| vin[i];
        match LOGIC[K] {
            Gate::Priority => {
                let q = (v(0) > 0.0 && v(1) > 0.0) || v(2) > 0.0;
                io.outputs[0].set_voltage(g(q), 0);
            }
            Gate::Compare => {
                let (a, b) = (v(0), v(1));
                let o = [a < b, a == b, a != b, a > b];
                for (i, x) in o.iter().enumerate() {
                    io.outputs[i].set_voltage(g(*x), 0);
                }
            }
            gate => {
                for i in 0..2 {
                    let a = v(2 * i) > 0.0;
                    let b = v(2 * i + 1) > 0.0;
                    let q = match gate {
                        Gate::And => a && b,
                        Gate::Nand => !(a && b),
                        Gate::Or => a || b,
                        Gate::Nor => !(a || b),
                        Gate::Xor => a != b,
                        _ => a == b,
                    };
                    io.outputs[i].set_voltage(g(q), 0);
                }
            }
        }
    }
}

static TRI_IN: [&str; 3] = ["A1", "A2", "A3"];
static TRI_OUT: [&str; 3] = ["Q1", "Q2", "Q3"];

spec!(NOT_SPEC, "europa.relic.not", "Relic NOT", "Triple inverter: logic NOT or voltage inversion",
    "DualNOT", ["logic"], 3, &[ParamSpec::switch("Mode", 0.0, 1.0, 0.0, &["Digital", "Analog"])], &TRI_IN, &TRI_OUT);

#[derive(Default)]
pub struct Not;

impl RackModule for Not {
    fn spec(&self) -> &'static ModuleSpec {
        &NOT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let analog = io.params[0] != 0.0;
        for i in 0..3 {
            let x = io.inputs[i].voltage(0);
            io.outputs[i].set_voltage(if analog { x * -1.0 } else { g(x <= 0.0) }, 0);
        }
    }
}

spec!(BUFFER_SPEC, "europa.relic.buffer", "Relic Buffer", "Triple logic buffer (any positive voltage gives 10 V)",
    "DualBUFFER", ["logic"], 3, &[], &TRI_IN, &TRI_OUT);

#[derive(Default)]
pub struct Buffer;

impl RackModule for Buffer {
    fn spec(&self) -> &'static ModuleSpec {
        &BUFFER_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for i in 0..3 {
            let x = io.inputs[i].voltage(0);
            io.outputs[i].set_voltage(g(x > 0.0), 0);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Countah / Dividah

static DIV_OUT: [&str; 5] = ["/2", "/4", "/8", "/16", "/32"];
spec!(COUNT_SPEC, "europa.relic.count", "Relic Count", "Five-bit binary up-counter: /2 to /32 clock outputs",
    "Countah", ["clock", "divider"], 3, &[], &["Clock", "Reset"], &DIV_OUT);
spec!(DIVIDE_SPEC, "europa.relic.divide", "Relic Divide", "Five-bit binary down-counter: /2 to /32 clock outputs",
    "Dividah", ["clock", "divider"], 3, &[], &["Clock", "Reset"], &DIV_OUT);

pub struct Counter<const DOWN: bool> {
    value: i8,
    clock_was0: bool,
    reset_was0: bool,
}

pub type Count = Counter<false>;
pub type Divide = Counter<true>;

impl<const DOWN: bool> Default for Counter<DOWN> {
    fn default() -> Self {
        // Upstream leaves reset_was0 uninitialised; it starts false here.
        Counter { value: 0, clock_was0: true, reset_was0: false }
    }
}

impl<const DOWN: bool> Counter<DOWN> {
    fn reset(&mut self, io: &mut ModuleIo) {
        self.clock_was0 = true;
        self.value = 0;
        for o in io.outputs.iter_mut() {
            o.set_voltage(0.0, 0);
        }
    }
}

impl<const DOWN: bool> RackModule for Counter<DOWN> {
    fn spec(&self) -> &'static ModuleSpec {
        if DOWN { &DIVIDE_SPEC } else { &COUNT_SPEC }
    }
    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.reset(io);
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if io.inputs[1].voltage(0) > 0.0 {
            if self.reset_was0 {
                self.reset_was0 = false;
                self.reset(io);
            }
        } else {
            self.reset_was0 = true;
        }
        if io.inputs[0].voltage(0) > 0.0 {
            if self.clock_was0 {
                self.clock_was0 = false;
                self.value = if DOWN { self.value.wrapping_sub(1) } else { self.value.wrapping_add(1) };
                for b in 0..5 {
                    io.outputs[b].set_voltage(g(self.value & (1 << b) != 0), 0);
                }
            }
        } else {
            self.clock_was0 = true;
        }
    }
}
