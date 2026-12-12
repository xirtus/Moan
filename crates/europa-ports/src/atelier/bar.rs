// SPDX-License-Identifier: GPL-3.0-or-later
//! Atelier Compressor: stereo soft-knee compressor with sidechain, look-ahead, make-up gain,
//! dry/wet mix and level meters. Port of Bidoo baR.

use alloc::vec;
use alloc::vec::Vec;

use crate::dsp::{powf_std, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const THRESHOLD: usize = 0;
const RATIO: usize = 1;
const ATTACK: usize = 2;
const RELEASE: usize = 3;
const KNEE: usize = 4;
const MAKEUP: usize = 5;
const MIX: usize = 6;
const LOOKAHEAD: usize = 7;
const BYPASS: usize = 8;

const VU_LEN: usize = 16384;
const RMS_LEN: usize = 512;
const LOOKAHEAD_LEN: usize = 20000;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.atelier.compressor",
    name: "Atelier Compressor",
    family: "Atelier",
    description: "Stereo soft-knee compressor with sidechain, look-ahead and VU/RMS/peak meters",
    tags: &["dynamics", "compressor", "effect"],
    hp: 9,
    params: &[
        ParamSpec::knob("Threshold", -93.6, 0.0, 0.0).unit(" dB", 0.0, 1.0, 0.0),
        ParamSpec::knob("Ratio", 1.0, 20.0, 1.0),
        ParamSpec::knob("Attack", 1.0, 100.0, 10.0).unit(" ms", 0.0, 1.0, 0.0),
        ParamSpec::knob("Release", 1.0, 300.0, 10.0).unit(" ms", 0.0, 1.0, 0.0),
        ParamSpec::knob("Knee", 0.0, 24.0, 6.0).unit(" dB", 0.0, 1.0, 0.0),
        ParamSpec::knob("Make up", 0.0, 60.0, 0.0).unit(" dB", 0.0, 1.0, 0.0),
        ParamSpec::knob("Mix", 0.0, 1.0, 1.0),
        ParamSpec::knob("Lookahead", 0.0, 200.0, 0.0),
        ParamSpec::button("Bypass"),
    ],
    inputs: &["Left", "Right", "Sidechain left", "Sidechain right"],
    outputs: &["Left", "Right"],
    lights: 1,
    origin: super::origin("baR"),
};

/// Sliding-window mean of squared dB levels, as the upstream VU/RMS meters compute it.
struct Meter {
    buf: Vec<f32>,
    pos: usize,
    count: usize,
    sum: f32,
    /// Displayed level in dB (-96.3..0).
    pub level: f32,
}

impl Meter {
    fn new(len: usize) -> Self {
        Meter { buf: vec![0.0; len], pos: 0, count: 0, sum: 1e-6, level: -96.3 }
    }
    fn push(&mut self, v: f32) {
        let len = self.buf.len();
        if self.count >= len {
            self.sum -= self.buf[self.pos];
            self.count -= 1;
        }
        self.buf[self.pos] = v;
        self.pos = (self.pos + 1) % len;
        self.count += 1;
        self.sum += v;
        self.level = (-1.0 * libm::sqrtf(self.sum / len as f32)).clamp(-96.3, 0.0);
    }
}

/// One channel's meters: input level, VU, RMS and falling peak.
struct Meters {
    vu: Meter,
    rms: Meter,
    pub peak: f32,
}

impl Meters {
    fn new() -> Self {
        Meters { vu: Meter::new(VU_LEN), rms: Meter::new(RMS_LEN), peak: -96.3 }
    }
    fn update(&mut self, db: f32, sample_rate: f32) {
        let data = db * db;
        self.vu.push(data);
        self.rms.push(data);
        if db > self.peak {
            self.peak = db;
        } else {
            self.peak -= 50.0 / sample_rate;
        }
    }
}

pub struct Bar {
    bypass_trigger: SchmittTrigger,
    pub bypass: bool,
    previous_post_gain: f32,
    /// Current gain change in dB (for the gain-reduction display).
    pub gain_db: f32,
    look_ahead_write: usize,
    buff: [Vec<f32>; 2],
    /// Input L, R, sidechain L, R.
    meters: [Meters; 4],
}

impl Default for Bar {
    fn default() -> Self {
        Bar {
            bypass_trigger: SchmittTrigger::default(),
            bypass: false,
            previous_post_gain: 1.0,
            gain_db: 1.0,
            look_ahead_write: 0,
            buff: [vec![0.0; LOOKAHEAD_LEN], vec![0.0; LOOKAHEAD_LEN]],
            meters: [Meters::new(), Meters::new(), Meters::new(), Meters::new()],
        }
    }
}

fn dbfs(io: &ModuleIo, port: usize) -> f32 {
    let p = &io.inputs[port];
    if p.is_connected() {
        (20.0 * libm::log10f((p.voltage(0).abs() + 1e-6) * 0.2)).max(-96.3)
    } else {
        -96.3
    }
}

impl RackModule for Bar {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.bypass_trigger.process(io.params[BYPASS]) {
            self.bypass = !self.bypass;
        }
        io.lights[0] = if self.bypass { 1.0 } else { 0.0 };

        let w = self.look_ahead_write;
        self.buff[0][w] = io.inputs[0].voltage(0);
        self.buff[1][w] = io.inputs[1].voltage(0);

        let db = [dbfs(io, 0), dbfs(io, 1), dbfs(io, 2), dbfs(io, 3)];
        for k in 0..4 {
            self.meters[k].update(db[k], args.sample_rate);
        }

        let threshold = io.params[THRESHOLD];
        let attack = io.params[ATTACK];
        let release = io.params[RELEASE];
        let ratio = io.params[RATIO];
        let knee = io.params[KNEE];
        let makeup = io.params[MAKEUP];

        let slope = 1.0 / ratio - 1.0;
        let max_in = if io.inputs[2].is_connected() || io.inputs[3].is_connected() { db[2].max(db[3]) } else { db[0].max(db[1]) };
        let dist = max_in - threshold;
        let gcurve = if dist < -1.0 * knee / 2.0 {
            max_in
        } else if dist > -1.0 * knee * 0.5 && dist < knee * 0.5 {
            let x = dist + knee * 0.5;
            max_in + slope * (x * x) / (2.0 * knee)
        } else {
            max_in + slope * dist
        };
        let pre_gain = gcurve - max_in;
        let c_att = libm::expf(-1.0 / (attack * args.sample_rate * 0.001));
        let c_rel = libm::expf(-1.0 / (release * args.sample_rate * 0.001));
        let post_gain = if pre_gain < self.previous_post_gain {
            c_att * self.previous_post_gain + (1.0 - c_att) * pre_gain
        } else {
            c_rel * self.previous_post_gain + (1.0 - c_rel) * pre_gain
        };
        self.previous_post_gain = post_gain;
        self.gain_db = makeup + post_gain;
        let gain = powf_std(10.0, self.gain_db / 20.0);

        let mix = io.params[MIX];
        // Upstream truncates the look-ahead knob to an integer.
        let look_ahead = io.params[LOOKAHEAD] as i32;
        let n = libm::floorf(look_ahead as f32 * attack * args.sample_rate * 0.000001).clamp(0.0, 19999.0) as i32;
        let wi = w as i32;
        let read = if wi - n >= 0 { ((wi - n) % LOOKAHEAD_LEN as i32) as usize } else { (LOOKAHEAD_LEN as i32 - (wi - n).abs()) as usize };
        let g = if self.bypass { 1.0 } else { gain * mix + (1.0 - mix) };
        io.outputs[0].set_voltage(self.buff[0][read] * g, 0);
        io.outputs[1].set_voltage(self.buff[1][read] * g, 0);
        self.look_ahead_write = (w + 1) % LOOKAHEAD_LEN;
    }
}
