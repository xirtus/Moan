// SPDX-License-Identifier: GPL-3.0-or-later
//! Core mixers and VCAs: ports of VCV Fundamental `Mixer`, `VCMixer`, `VCA`, `VCA-1`, `Sum`,
//! `Unity` and `Mutes` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::dsp::{powf_std, rescale, simdmath, ClockDivider, VuMeter2};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, Port, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

const PCT: (&str, f32, f32, f32) = ("%", 0.0, 100.0, 0.0);
const fn pct(p: ParamSpec) -> ParamSpec {
    p.unit(PCT.0, PCT.1, PCT.2, PCT.3)
}

#[cfg(feature = "std")]
fn jbool(j: &serde_json::Value, k: &str) -> Option<bool> {
    j.get(k).and_then(|v| v.as_bool())
}

// ---------------------------------------------------------------- Mixer
pub static MIXER_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.mixer",
    name: "Core Mixer",
    family: "Core",
    description: "Six-input polyphonic mixer with master level (invert / average options)",
    tags: &["mixer", "utility", "poly"],
    hp: 5,
    params: &[pct(ParamSpec::knob("Level", 0.0, 1.0, 1.0))],
    inputs: &["Channel 1", "Channel 2", "Channel 3", "Channel 4", "Channel 5", "Channel 6"],
    outputs: &["Mix"],
    lights: 0,
    origin: Origin { model: "Mixer", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Mixer {
    pub invert: bool,
    pub average: bool,
}

impl RackModule for Mixer {
    fn spec(&self) -> &'static ModuleSpec {
        &MIXER_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        // Upstream keeps the menu options on reset.
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut channels = 1;
        let mut connected = 0;
        for p in &io.inputs[..6] {
            channels = channels.max(p.channels());
            connected += p.is_connected() as i32;
        }
        let mut gain = io.params[0];
        if self.invert {
            gain *= -1.0;
        }
        if self.average {
            gain /= connected.max(1) as f32;
        }
        for c in 0..channels.div_ceil(4) * 4 {
            let mut out = 0.0f32;
            for p in &io.inputs[..6] {
                out += p.voltages[c];
            }
            io.outputs[0].voltages[c] = out * gain;
        }
        io.outputs[0].set_channels(channels);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(b) = jbool(j, "average") {
            self.average = b;
        }
        if let Some(b) = jbool(j, "invert") {
            self.invert = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "average": self.average, "invert": self.invert }))
    }
}

// ---------------------------------------------------------------- VCA (dual)
pub static VCA_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.vca2",
    name: "Core Dual VCA",
    family: "Core",
    description: "Two VCAs, each with linear and exponential CV inputs",
    tags: &["vca", "amplifier", "poly"],
    hp: 6,
    params: &[
        pct(ParamSpec::knob("Channel 1 level", 0.0, 1.0, 1.0)),
        pct(ParamSpec::knob("Channel 2 level", 0.0, 1.0, 1.0)),
    ],
    inputs: &["Channel 1 exponential CV", "Channel 1 linear CV", "Channel 1", "Channel 2 exponential CV", "Channel 2 linear CV", "Channel 2"],
    outputs: &["Channel 1", "Channel 2"],
    lights: 0,
    origin: Origin { model: "VCA", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Vca;

fn vca_channel(input: &Port, level: f32, lin: &Port, exp: &Port, out: &mut Port) {
    let channels = input.channels().max(1);
    let lanes = channels.div_ceil(4) * 4;
    let mut v = input.voltages;
    for x in v[..lanes].iter_mut() {
        *x *= level;
    }
    if lin.is_connected() {
        if lin.is_polyphonic() {
            for c in 0..lanes {
                v[c] *= (lin.voltages[c] / 10.0).clamp(0.0, 1.0);
            }
        } else {
            let cv = (lin.voltages[0] / 10.0).clamp(0.0, 1.0);
            for x in v[..lanes].iter_mut() {
                *x *= cv;
            }
        }
    }
    const EXP_BASE: f32 = 50.0;
    if exp.is_connected() {
        if exp.is_polyphonic() {
            for c in 0..lanes {
                let cv = (exp.voltages[c] / 10.0).clamp(0.0, 1.0);
                v[c] *= rescale(simdmath::pow_scalar_base(EXP_BASE, cv), 1.0, EXP_BASE, 0.0, 1.0);
            }
        } else {
            let cv = (exp.voltages[0] / 10.0).clamp(0.0, 1.0);
            let cv = rescale(powf_std(EXP_BASE, cv), 1.0, EXP_BASE, 0.0, 1.0);
            for x in v[..lanes].iter_mut() {
                *x *= cv;
            }
        }
    }
    out.set_channels(channels);
    out.voltages[..lanes].copy_from_slice(&v[..lanes]);
}

impl RackModule for Vca {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(2, 0), (5, 1)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &VCA_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for k in 0..2 {
            let (i, o) = (&io.inputs, &mut io.outputs[k]);
            vca_channel(&i[3 * k + 2], io.params[k], &i[3 * k + 1], &i[3 * k], o);
        }
    }
}

// ---------------------------------------------------------------- VCA-1
pub static VCA1_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.vca",
    name: "Core VCA",
    family: "Core",
    description: "Single VCA with exponential or linear response",
    tags: &["vca", "amplifier", "poly"],
    hp: 3,
    params: &[
        pct(ParamSpec::knob("Level", 0.0, 1.0, 1.0)),
        ParamSpec::switch("Response mode", 0.0, 1.0, 1.0, &["Exponential", "Linear"]),
    ],
    inputs: &["CV", "Channel"],
    outputs: &["Channel"],
    lights: 0,
    origin: Origin { model: "VCA-1", ..FUNDAMENTAL },
};

pub struct Vca1 {
    pub last_channels: usize,
    pub last_gains: [f32; 16],
}

impl Default for Vca1 {
    fn default() -> Self {
        Vca1 { last_channels: 1, last_gains: [0.0; 16] }
    }
}

impl RackModule for Vca1 {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(1, 0)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &VCA1_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let (cv_in, input) = (&io.inputs[0], &io.inputs[1]);
        let channels = input.channels().max(cv_in.channels()).max(1);
        let level = io.params[0];
        let exp = io.params[1] as i32 == 0;
        for c in 0..channels {
            let mut gain = level;
            if cv_in.is_connected() {
                let mut cv = (cv_in.poly_voltage(c) / 10.0).clamp(0.0, 1.0);
                if exp {
                    cv = powf_std(cv, 4.0);
                }
                gain *= cv;
            }
            self.last_gains[c] = gain;
            io.outputs[0].voltages[c] = input.poly_voltage(c) * gain;
        }
        io.outputs[0].set_channels(channels);
        self.last_channels = channels;
    }
}

// ---------------------------------------------------------------- Sum
pub static SUM_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.sum",
    name: "Core Sum",
    family: "Core",
    description: "Sums every channel of a polyphonic cable to mono, with level and meter",
    tags: &["utility", "poly", "mixer"],
    hp: 3,
    params: &[pct(ParamSpec::knob("Level", 0.0, 1.0, 1.0))],
    inputs: &["Polyphonic"],
    outputs: &["Monophonic"],
    lights: 6,
    origin: Origin { model: "Sum", ..FUNDAMENTAL },
};

pub struct Sum {
    vu: VuMeter2,
    vu_div: ClockDivider,
    light_div: ClockDivider,
    pub last_channels: usize,
}

impl Default for Sum {
    fn default() -> Self {
        Sum {
            vu: VuMeter2 { lambda: 1.0 / 0.1, ..Default::default() },
            vu_div: ClockDivider::new(16),
            light_div: ClockDivider::new(512),
            last_channels: 0,
        }
    }
}

impl RackModule for Sum {
    fn spec(&self) -> &'static ModuleSpec {
        &SUM_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let sum = io.inputs[0].voltage_sum() * io.params[0];
        io.outputs[0].voltages[0] = sum;
        if self.vu_div.process() {
            self.vu.process(args.sample_time * self.vu_div.division as f32, sum / 10.0);
        }
        if self.light_div.process() {
            self.last_channels = io.inputs[0].channels();
            const R: [(f32, f32); 6] = [(0.0, 0.0), (-3.0, 0.0), (-6.0, -3.0), (-12.0, -6.0), (-24.0, -12.0), (-36.0, -24.0)];
            for (k, (lo, hi)) in R.iter().enumerate() {
                io.lights[k] = self.vu.brightness(*lo, *hi);
            }
        }
    }
}

// ---------------------------------------------------------------- Unity
pub static UNITY_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.unity",
    name: "Core Unity",
    family: "Core",
    description: "Two six-input unity mixers with inverted outputs, sum or average",
    tags: &["mixer", "utility"],
    hp: 6,
    params: &[
        ParamSpec::switch("Channel 1 mode", 0.0, 1.0, 0.0, &["Sum", "Average"]),
        ParamSpec::switch("Channel 2 mode", 0.0, 1.0, 0.0, &["Sum", "Average"]),
    ],
    inputs: &[
        "Mix 1 #1", "Mix 1 #2", "Mix 1 #3", "Mix 1 #4", "Mix 1 #5", "Mix 1 #6",
        "Mix 2 #1", "Mix 2 #2", "Mix 2 #3", "Mix 2 #4", "Mix 2 #5", "Mix 2 #6",
    ],
    outputs: &["Mix 1", "Inverse mix 1", "Mix 2", "Inverse mix 2"],
    lights: 10,
    origin: Origin { model: "Unity", ..FUNDAMENTAL },
};

pub struct Unity {
    pub merge: bool,
    vu: [VuMeter2; 2],
    light_div: ClockDivider,
}

impl Default for Unity {
    fn default() -> Self {
        Unity { merge: false, vu: [VuMeter2::default(); 2], light_div: ClockDivider::new(256) }
    }
}

impl RackModule for Unity {
    fn spec(&self) -> &'static ModuleSpec {
        &UNITY_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.merge = false;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let mut mix = [0.0f32; 2];
        let mut count = [0i32; 2];
        for i in 0..2 {
            for j in 0..6 {
                let p = &io.inputs[6 * i + j];
                mix[i] += p.voltages[0];
                count[i] += p.is_connected() as i32;
            }
        }
        if self.merge {
            mix[0] += mix[1];
            mix[1] = mix[0];
            count[0] += count[1];
            count[1] = count[0];
        }
        for i in 0..2 {
            if count[i] > 0 && libm::roundf(io.params[i]) as i32 == 1 {
                mix[i] /= count[i] as f32;
            }
            io.outputs[2 * i].voltages[0] = mix[i];
            io.outputs[2 * i + 1].voltages[0] = -mix[i];
            self.vu[i].process(args.sample_time, mix[i] / 10.0);
        }
        if self.light_div.process() {
            for i in 0..2 {
                io.lights[5 * i] = self.vu[i].brightness(0.0, 0.0);
                for j in 1..5 {
                    io.lights[5 * i + j] = self.vu[i].brightness(-6.0 * (j + 1) as f32, -6.0 * j as f32);
                }
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(b) = jbool(j, "merge") {
            self.merge = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "merge": self.merge }))
    }
}

// ---------------------------------------------------------------- Mutes
const ROWS10: [&str; 10] = ["Row 1", "Row 2", "Row 3", "Row 4", "Row 5", "Row 6", "Row 7", "Row 8", "Row 9", "Row 10"];

pub static MUTES_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.mutes",
    name: "Core Mutes",
    family: "Core",
    description: "Ten mute switches; an unpatched row follows the row above",
    tags: &["utility", "switch", "poly"],
    hp: 8,
    params: &[
        ParamSpec::switch("Row 1 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 2 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 3 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 4 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 5 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 6 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 7 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 8 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 9 mute", 0.0, 1.0, 0.0, &[]),
        ParamSpec::switch("Row 10 mute", 0.0, 1.0, 0.0, &[]),
    ],
    inputs: &ROWS10,
    outputs: &ROWS10,
    lights: 10,
    origin: Origin { model: "Mutes", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Mutes;

impl RackModule for Mutes {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6), (7, 7), (8, 8), (9, 9)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &MUTES_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut out = [0.0f32; 16];
        for i in 0..10 {
            let mut channels = 1;
            let mute = io.params[i] > 0.0;
            if io.inputs[i].is_connected() {
                channels = io.inputs[i].channels();
                out[..channels].copy_from_slice(&io.inputs[i].voltages[..channels]);
            }
            if io.outputs[i].is_connected() {
                io.outputs[i].set_channels(channels);
                for c in 0..channels {
                    io.outputs[i].voltages[c] = if mute { 0.0 } else { out[c] };
                }
            }
            io.lights[i] = mute as u8 as f32;
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        // Pre-2.0 patches stored "states" (true = unmuted).
        if let Some(states) = j.get("states").and_then(|v| v.as_array()) {
            for (i, s) in states.iter().take(10).enumerate() {
                io.params[i] = if s.as_bool().unwrap_or(false) { 0.0 } else { 1.0 };
            }
        }
    }
}

// ---------------------------------------------------------------- VCMixer
pub static VCMIXER_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.vcmixer",
    name: "Core VC Mixer",
    family: "Core",
    description: "Four-channel voltage-controlled mixer with per-channel outputs and meters",
    tags: &["mixer", "vca", "poly"],
    hp: 10,
    params: &[
        ParamSpec::knob("Mix level", 0.0, 2.0, 1.0).unit(" dB", -10.0, 20.0, 0.0),
        ParamSpec::knob("Channel 1 level", 0.0, core::f32::consts::SQRT_2, 1.0).unit(" dB", -10.0, 40.0, 0.0),
        ParamSpec::knob("Channel 2 level", 0.0, core::f32::consts::SQRT_2, 1.0).unit(" dB", -10.0, 40.0, 0.0),
        ParamSpec::knob("Channel 3 level", 0.0, core::f32::consts::SQRT_2, 1.0).unit(" dB", -10.0, 40.0, 0.0),
        ParamSpec::knob("Channel 4 level", 0.0, core::f32::consts::SQRT_2, 1.0).unit(" dB", -10.0, 40.0, 0.0),
    ],
    inputs: &["Mix CV", "Channel 1", "Channel 2", "Channel 3", "Channel 4", "Channel 1 CV", "Channel 2 CV", "Channel 3 CV", "Channel 4 CV"],
    outputs: &["Mix", "Channel 1", "Channel 2", "Channel 3", "Channel 4"],
    lights: 4,
    origin: Origin { model: "VCMixer", ..FUNDAMENTAL },
};

pub struct VcMixer {
    meters: [VuMeter2; 4],
    light_div: ClockDivider,
    pub ch_exp: bool,
    pub mix_exp: bool,
}

impl Default for VcMixer {
    fn default() -> Self {
        VcMixer { meters: [VuMeter2::default(); 4], light_div: ClockDivider::new(512), ch_exp: false, mix_exp: false }
    }
}

impl RackModule for VcMixer {
    fn spec(&self) -> &'static ModuleSpec {
        &VCMIXER_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.ch_exp = false;
        self.mix_exp = false;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = (1..5).map(|i| io.inputs[i].channels()).max().unwrap_or(0).max(1);
        let mut ch_sum = [0.0f32; 4];
        let mix_on = io.outputs[0].is_connected();
        for g in 0..channels.div_ceil(4) {
            let mut mix = [0.0f32; 4];
            for i in 0..4 {
                let mut out = [0.0f32; 4];
                if io.inputs[1 + i].is_connected() {
                    let gain = powf_std(io.params[1 + i], 2.0);
                    for l in 0..4 {
                        out[l] = io.inputs[1 + i].poly_voltage(4 * g + l) * gain;
                    }
                    if io.inputs[5 + i].is_connected() {
                        for l in 0..4 {
                            let mut cv = (io.inputs[5 + i].poly_voltage(4 * g + l) / 10.0).max(0.0);
                            if self.ch_exp {
                                cv = (cv * cv) * (cv * cv);
                            }
                            out[l] *= cv;
                        }
                    }
                    for l in 0..4 {
                        ch_sum[i] += out[l];
                        mix[l] += out[l];
                    }
                }
                io.outputs[1 + i].voltages[4 * g..4 * g + 4].copy_from_slice(&out);
            }
            if mix_on {
                let gain = io.params[0];
                for l in 0..4 {
                    mix[l] *= gain;
                }
                if io.inputs[0].is_connected() {
                    for l in 0..4 {
                        let mut cv = (io.inputs[0].poly_voltage(4 * g + l) / 10.0).max(0.0);
                        if self.mix_exp {
                            cv = (cv * cv) * (cv * cv);
                        }
                        mix[l] *= cv;
                    }
                }
                io.outputs[0].voltages[4 * g..4 * g + 4].copy_from_slice(&mix);
            }
        }
        for i in 0..5 {
            io.outputs[i].set_channels(channels);
        }
        for i in 0..4 {
            self.meters[i].process(args.sample_time, ch_sum[i] / 5.0);
        }
        if self.light_div.process() {
            for i in 0..4 {
                io.lights[i] = self.meters[i].brightness(-24.0, 0.0);
            }
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(b) = jbool(j, "chExp") {
            self.ch_exp = b;
        }
        if let Some(b) = jbool(j, "mixExp") {
            self.mix_exp = b;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "chExp": self.ch_exp, "mixExp": self.mix_exp }))
    }
}
