// SPDX-License-Identifier: GPL-3.0-or-later
//! Breeze Haze: port of Rackwindows `mv` (Airwindows MV): a dense, lo-fi reverb after late-80s
//! budget digital reverbs. Up to 26 cascaded allpass delays per side (depth), averaging
//! filters on the last stages (brightness) and stepped feedback through a sine/arcsine
//! soft clip. Stereo.

use alloc::vec::Vec;

use super::{origin, GAIN_BOOST, GAIN_CUT};
use crate::dsp::clamp;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.breeze.haze",
    name: "Breeze Haze",
    family: "Breeze",
    description: "Dense lo-fi allpass reverb with depth, regeneration and brightness; stereo",
    tags: &["reverb", "effect", "stereo"],
    hp: 10,
    params: &[
        ParamSpec::knob("Depth", 0.12, 1.0, 0.56),
        ParamSpec::knob("Regeneration", 0.0, 1.0, 0.5),
        ParamSpec::knob("Brightness", 0.0, 1.0, 0.5),
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 1.0),
        ParamSpec::knob("Depth CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Brightness CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Dry/wet CV", -1.0, 1.0, 0.0),
        ParamSpec::knob("Regeneration CV", -1.0, 1.0, 0.0),
    ],
    inputs: &["Depth CV", "Brightness CV", "Dry/wet CV", "Regeneration CV", "Signal L", "Signal R"],
    outputs: &["Signal L", "Signal R"],
    lights: 0,
    origin: Origin { model: "mv", ..origin("") },
};

/// Delay lengths of allpass stages A..Z (buffers hold delay + 1 samples in use).
const DELAYS: [i32; 26] = [
    7573, 7307, 7177, 6907, 6779, 6521, 5981, 5563, 5297, 4903, 4759, 4489, 4391, 4229, 4153, 3989, 3659, 3407,
    3251, 2999, 2917, 2749, 2503, 2423, 2146, 2088,
];

pub struct Mv {
    buf: [Vec<f64>; 2],
    offs: [usize; 26],
    avg: [[f64; 26]; 2],
    alp: [i32; 26],
    feedback: [f64; 2],
}

impl Default for Mv {
    fn default() -> Self {
        let mut offs = [0usize; 26];
        let mut total = 0;
        for (i, d) in DELAYS.iter().enumerate() {
            offs[i] = total;
            total += *d as usize + 1;
        }
        Mv { buf: [alloc::vec![0.0; total], alloc::vec![0.0; total]], offs, avg: [[0.0; 26]; 2], alp: [1; 26], feedback: [0.0; 2] }
    }
}

fn cv(io: &ModuleIo, input: usize, cv_param: usize, param: usize, lo: f32, hi: f32) -> f32 {
    let mut v = io.inputs[input].voltage(0) * io.params[cv_param] / 5.0;
    v += io.params[param];
    clamp(v, lo, hi)
}

impl RackModule for Mv {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(4, 0), (5, 1)]
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        *self = Mv::default();
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if !(io.outputs[0].is_connected() || io.outputs[1].is_connected()) {
            return;
        }
        let depth = cv(io, 0, 4, 0, 0.01, 0.99);
        let bright = cv(io, 1, 5, 2, 0.01, 0.99);
        let regen = cv(io, 3, 7, 1, 0.01, 0.99);
        let wet = cv(io, 2, 6, 3, 0.0, 1.0) as f64;
        let stage = (depth as f64 * 27.0) as i32;
        let damp = ((1.0 - bright as f64) * stage as f64) as i32;
        let r = regen as f64;
        let feedback_level = if r <= 0.0625 {
            0.0
        } else if r <= 0.125 {
            0.0625
        } else if r <= 0.25 {
            0.125
        } else if r <= 0.5 {
            0.25
        } else if r <= 0.99 {
            0.5
        } else {
            1.0
        };
        let mut x = [io.inputs[4].voltage(0) as f64 * GAIN_CUT, io.inputs[5].voltage(0) as f64 * GAIN_CUT];
        let dry = x;
        for s in 0..2 {
            x[s] = libm::sin(x[s] + self.feedback[s]);
        }
        // switch (stage) falls through from stage A (stage 26/27) down to Z (stage 1)
        let first = if stage >= 26 { 0 } else if stage >= 1 { (26 - stage) as usize } else { 26 };
        for f in first..26 {
            let delay = DELAYS[f];
            let n = 26 - f as i32;
            let o = self.offs[f];
            let mut tmp = self.alp[f] - 1;
            if tmp < 0 || tmp > delay {
                tmp = delay;
            }
            let alp = self.alp[f] as usize;
            for s in 0..2 {
                x[s] -= self.buf[s][o + tmp as usize] * 0.5;
                self.buf[s][o + alp] = x[s];
                x[s] *= 0.5;
            }
            let mut a = self.alp[f] - 1;
            if a < 0 || a > delay {
                a = delay;
            }
            self.alp[f] = a;
            for s in 0..2 {
                x[s] += self.buf[s][o + a as usize];
                if damp > n {
                    let t = x[s];
                    x[s] += self.avg[s][f];
                    x[s] *= 0.5;
                    self.avg[s][f] = t;
                }
            }
        }
        for s in 0..2 {
            self.feedback[s] = x[s] * feedback_level;
            x[s] = x[s].clamp(-1.0, 1.0);
            x[s] = libm::asin(x[s]);
            if wet != 1.0 {
                x[s] = (x[s] * wet) + (dry[s] * (1.0 - wet));
            }
            x[s] *= GAIN_BOOST;
            io.outputs[s].set_voltage(x[s] as f32, 0);
        }
    }
}
