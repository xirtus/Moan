// SPDX-License-Identifier: GPL-3.0-or-later
//! Core VCF: port of VCV Fundamental `VCF` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! 2x-oversampled 4-pole transistor ladder (Huovilainen model, trapezoidal integrators) with
//! lowpass and binomial highpass outputs.

use crate::dsp::{exp2_taylor5, Random, FREQ_C4};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

#[inline]
fn tan_3_4(x: f32) -> f32 {
    let x2 = x * x;
    let num = 1.0 + x2 * -0.09776575533683811;
    let den = 1.0 + x2 * (-0.43119539396382 + x2 * 0.0105011966117302);
    x * num / den
}

#[inline]
fn tanh_x_dx_4_6(x: f32) -> f32 {
    let x2 = x * x;
    let num = 1.0 + x2 * (0.121953514066257 + x2 * 0.00204623480007919);
    let den = 1.0 + x2 * (0.455305674254515 + x2 * (0.0204552909446164 + x2 * 9.48027717633287e-05));
    num / den
}

#[inline]
fn allpass_cascade(mut x: f32, state: &mut [f32; 3], coef: &[f32; 3]) -> f32 {
    for i in 0..3 {
        let a = coef[i];
        let y = a * x + state[i];
        state[i] = x - a * y;
        x = y;
    }
    x
}

const HB_A: [f32; 3] = [0.062822416060049985, 0.4243808557204406, 0.7818614603969013];
const HB_B: [f32; 3] = [0.22380733034648345, 0.61653443504951111, 0.92747359487482584];

#[derive(Clone, Copy, Default)]
struct Down2x {
    a: [f32; 3],
    b: [f32; 3],
}

impl Down2x {
    #[inline]
    fn process(&mut self, x: [f32; 2]) -> f32 {
        let oa = allpass_cascade(x[1], &mut self.a, &HB_A);
        let ob = allpass_cascade(x[0], &mut self.b, &HB_B);
        0.5 * (oa + ob)
    }
}

/// One channel of Fundamental's `LadderFilter`.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    up_a: [f32; 3],
    up_b: [f32; 3],
    down_lp: Down2x,
    down_hp: Down2x,
    s: [f32; 4],
    y_prev: [f32; 4],
}

impl Ladder {
    /// `cutoff` = per-pole frequency / sample rate (0..0.499); self-oscillates near `resonance` 4.
    /// Returns (lowpass, highpass).
    pub fn process(&mut self, input: f32, cutoff: f32, resonance: f32, lp: bool, hp: bool) -> (f32, f32) {
        let g = tan_3_4(core::f32::consts::PI * (cutoff * 0.5));
        let xo = [allpass_cascade(input, &mut self.up_a, &HB_A), allpass_cascade(input, &mut self.up_b, &HB_B)];
        let mut lpo = [0.0f32; 2];
        let mut hpo = [0.0f32; 2];
        for n in 0..2 {
            let u0 = xo[n] - resonance * self.y_prev[3];
            let u0c = u0.clamp(-4.0, 4.0);
            let u0s = tanh_x_dx_4_6(u0c) * u0c;
            let t: [f32; 4] = core::array::from_fn(|i| tanh_x_dx_4_6(self.y_prev[i]).max(0.01));
            let y0 = (g * u0s + self.s[0]) / (1.0 + g * t[0]);
            let y1 = (g * t[0] * y0 + self.s[1]) / (1.0 + g * t[1]);
            let y2 = (g * t[1] * y1 + self.s[2]) / (1.0 + g * t[2]);
            let y3 = (g * t[2] * y2 + self.s[3]) / (1.0 + g * t[3]);
            self.s[0] = 2.0 * y0 - self.s[0];
            self.s[1] = 2.0 * y1 - self.s[1];
            self.s[2] = 2.0 * y2 - self.s[2];
            self.s[3] = 2.0 * y3 - self.s[3];
            self.y_prev = [y0, y1, y2, y3];
            if lp {
                lpo[n] = y3 * tanh_x_dx_4_6(y3 * 0.5);
            }
            if hp {
                let h = u0c - 4.0 * y0 + 6.0 * y1 - 4.0 * y2 + y3;
                hpo[n] = h * tanh_x_dx_4_6(h * 0.5);
            }
        }
        let l = if lp { self.down_lp.process(lpo) } else { 0.0 };
        let h = if hp { self.down_hp.process(hpo) } else { 0.0 };
        (l, h)
    }
}

mod id {
    pub const FREQ: usize = 0;
    pub const RES: usize = 2;
    pub const FREQ_CV: usize = 3;
    pub const DRIVE: usize = 4;
    pub const RES_CV: usize = 5;
    pub const DRIVE_CV: usize = 6;
    pub const IN_FREQ: usize = 0;
    pub const IN_RES: usize = 1;
    pub const IN_DRIVE: usize = 2;
    pub const IN_AUDIO: usize = 3;
    pub const OUT_LP: usize = 0;
    pub const OUT_HP: usize = 1;
}

// (log2(8 / C4) + 5) / 10 and (log2(22000 / C4) + 5) / 10
const FREQ_MIN: f32 = -0.003_135_990_5;
const FREQ_MAX: f32 = 1.139_385_6;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.vcf",
    name: "Core VCF",
    family: "Core",
    description: "Warm 24 dB transistor-ladder filter with drive, lowpass and highpass outputs",
    tags: &["filter", "vcf", "ladder", "poly"],
    hp: 12,
    params: &[
        ParamSpec::knob("Cutoff frequency", FREQ_MIN, FREQ_MAX, 0.5).unit(" Hz", 1024.0, FREQ_C4 / 32.0, 0.0),
        ParamSpec::knob("Fine (unused)", 0.0, 1.0, 0.5),
        ParamSpec::knob("Resonance", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Cutoff frequency CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Drive", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 100.0),
        ParamSpec::knob("Resonance CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Drive CV", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Frequency", "Resonance", "Drive", "Audio"],
    outputs: &["Lowpass filter", "Highpass filter"],
    lights: 0,
    origin: Origin { model: "VCF", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Vcf {
    filters: [Ladder; 16],
    rng: Random,
}

impl RackModule for Vcf {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(3, 0), (3, 1)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.filters = [Ladder::default(); 16];
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        io.params[id::RES_CV] = 1.0;
        io.params[id::DRIVE_CV] = 1.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let (lp_on, hp_on) = (io.outputs[id::OUT_LP].is_connected(), io.outputs[id::OUT_HP].is_connected());
        if !lp_on && !hp_on {
            return;
        }
        let drive_p = io.param(id::DRIVE);
        let drive_cv = io.param(id::DRIVE_CV);
        let res_p = io.param(id::RES);
        let res_cv = io.param(id::RES_CV);
        let freq_p = io.param(id::FREQ) * 10.0 - 5.0;
        let freq_cv = io.param(id::FREQ_CV);
        let channels = io.inputs[id::IN_AUDIO].channels().max(1);
        let mut noise = 0.0;
        for c in 0..channels {
            // Upstream draws one bootstrap-noise value per group of 4 channels.
            if c % 4 == 0 {
                noise = 1e-6 * (2.0 * self.rng.uniform() - 1.0);
            }
            let mut input = io.inputs[id::IN_AUDIO].voltage(c) / 5.0;
            let drive = (drive_p + io.inputs[id::IN_DRIVE].poly_voltage(c) / 10.0 * drive_cv).clamp(-1.0, 1.0);
            input *= libm::powf(1.0 + drive, 5.0);
            input += noise;
            let res = (res_p + io.inputs[id::IN_RES].poly_voltage(c) / 10.0 * res_cv).clamp(0.0, 1.0);
            let resonance = res * res * 10.0;
            let pitch = freq_p + io.inputs[id::IN_FREQ].poly_voltage(c) * freq_cv;
            let cutoff = (FREQ_C4 * exp2_taylor5(pitch) * args.sample_time).clamp(0.0, 0.499);
            let (l, h) = self.filters[c].process(input, cutoff, resonance, lp_on, hp_on);
            io.outputs[id::OUT_LP].voltages[c] = l * 5.0;
            io.outputs[id::OUT_HP].voltages[c] = h * 5.0;
        }
        io.outputs[id::OUT_LP].set_channels(channels);
        io.outputs[id::OUT_HP].set_channels(channels);
    }
}
