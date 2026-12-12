// SPDX-License-Identifier: GPL-3.0-or-later
//! Halo Oscillator: smooth-sounding VCO with polyBLEP saw/square, polyBLAMP triangle, sine
//! and a sub sine an octave down. Port of 21kHz Palm Loop (MIT). Upstream mixes float and
//! double arithmetic; that mix is reproduced so the output matches.

use crate::dsp::{powf_std, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.halo.oscillator",
    name: "Halo Oscillator",
    family: "Halo",
    description: "Band-limited VCO with saw, square, triangle, sine and sub outputs, exp and through-zero linear FM",
    tags: &["oscillator"],
    hp: 8,
    params: &[
        ParamSpec::knob("Octave", 4.0, 12.0, 8.0).unit("", 0.0, 1.0, -4.0).snapped(),
        ParamSpec::knob("Coarse offset", -7.0, 7.0, 0.0).unit(" step", 0.0, 0.5, 0.0).snapped(),
        ParamSpec::knob("Fine offset", -0.083333, 0.083333, 0.0).unit(" step", 0.0, 6.0, 0.0),
        ParamSpec::knob("Exp. FM", -1.0, 1.0, 0.0),
        ParamSpec::knob("Lin. FM", -11.7, 11.7, 0.0),
    ],
    inputs: &["Reset", "Master pitch", "Exponential FM", "Linear FM"],
    outputs: &["Sawtooth", "Square", "Triangle", "Sine", "Sub sine"],
    lights: 0,
    origin: super::origin("kHzPalmLoop"),
};

fn polyblep4(b: &mut [f32; 4], d: f32, u: f32) {
    let d = d.clamp(0.0, 1.0);
    let d2 = d * d;
    let d3 = d2 * d;
    let d4 = d3 * d;
    let (dd, ud) = (d as f64, u as f64);
    let dd3 = (0.16667 * (d + d3) as f64) as f32;
    let cd2 = (0.041667 + 0.25 * d2 as f64) as f32;
    let d4_1 = (0.041667 * d4 as f64) as f32;
    b[3] += u * d4_1;
    b[2] = (b[2] as f64 + ud * ((cd2 + dd3) as f64 - 0.125 * d4 as f64)) as f32;
    b[1] = (b[1] as f64 + ud * (-0.5 + 0.66667 * dd - 0.33333 * d3 as f64 + 0.125 * d4 as f64)) as f32;
    b[0] += u * (-cd2 + dd3 - d4_1);
}

fn polyblamp4(b: &mut [f32; 4], d: f32, u: f32) {
    let d = d.clamp(0.0, 1.0);
    let d2 = d * d;
    let d3 = d2 * d;
    let d4 = d3 * d;
    let d5 = d4 * d;
    let d5_1 = (0.0083333 * d5 as f64) as f32;
    let d5_2 = (0.025 * d5 as f64) as f32;
    let ud = u as f64;
    b[3] += u * d5_1;
    b[2] = (b[2] as f64
        + ud * (0.0083333 + 0.083333 * (d2 + d3) as f64 + 0.041667 * (d + d4) as f64 - d5_2 as f64)) as f32;
    b[1] = (b[1] as f64
        + ud * (0.23333 - 0.5 * d as f64 + 0.33333 * d2 as f64 - 0.083333 * d4 as f64 + d5_2 as f64)) as f32;
    b[0] = (b[0] as f64
        + ud * (0.0083333 + 0.041667 * (d4 - d) as f64 + 0.083333 * (d2 - d3) as f64 - d5_1 as f64)) as f32;
}

/// Reaktor-style fast sine over a 0..1 phase.
fn sin_01(t: f32) -> f32 {
    let mut t = t;
    if t > 1.0 {
        t = 1.0;
    } else if t > 0.5 {
        t = 1.0 - t;
    } else if t < 0.0 {
        t = 0.0;
    }
    t = 2.0 * t - 0.5;
    let t2 = (t * t) as f64;
    ((((-0.540347 * t2 + 2.53566) * t2 - 5.16651) * t2 + 3.14159) * t as f64) as f32
}

pub struct PalmLoop {
    phase: f32,
    old_phase: f32,
    square: f32,
    discont: i32,
    old_discont: i32,
    saw: [f32; 4],
    sqr: [f32; 4],
    tri: [f32; 4],
    log2_sample_freq: f32,
    reset_trigger: SchmittTrigger,
}

impl Default for PalmLoop {
    fn default() -> Self {
        PalmLoop {
            phase: 0.0,
            old_phase: 0.0,
            square: 1.0,
            discont: 0,
            old_discont: 0,
            // Upstream leaves the buffers uninitialised.
            saw: [0.0; 4],
            sqr: [0.0; 4],
            tri: [0.0; 4],
            log2_sample_freq: 15.4284,
            reset_trigger: SchmittTrigger::default(),
        }
    }
}

impl RackModule for PalmLoop {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        let sample_time = 1.0 / sample_rate;
        self.log2_sample_freq = libm::log2f(1.0 / sample_time) - 0.00009;
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.reset_trigger.process(io.inputs[0].voltage(0)) {
            self.phase = 0.0;
        }
        for k in 0..3 {
            self.saw[k] = self.saw[k + 1];
            self.sqr[k] = self.sqr[k + 1];
            self.tri[k] = self.tri[k + 1];
        }
        let pr = &io.params;
        let mut freq = (pr[0] as f64 + 0.031360 + 0.083333 * pr[1] as f64 + pr[2] as f64 + io.inputs[1].voltage(0) as f64) as f32;
        freq += pr[3] * io.inputs[2].voltage(0);
        if freq >= self.log2_sample_freq {
            freq = self.log2_sample_freq;
        }
        freq = powf_std(2.0, freq);
        let incr = if io.inputs[3].is_connected() {
            freq += pr[4] * pr[4] * pr[4] * io.inputs[3].voltage(0);
            (args.sample_time * freq).clamp(-1.0, 1.0)
        } else {
            args.sample_time * freq
        };

        self.phase += incr;
        if (0.0..1.0).contains(&self.phase) {
            self.discont = 0;
        } else if self.phase >= 1.0 {
            self.discont = 1;
            self.phase -= 1.0;
            self.square *= -1.0;
        } else {
            self.discont = -1;
            self.phase += 1.0;
            self.square *= -1.0;
        }
        let (phase, square) = (self.phase, self.square);
        self.saw[3] = phase;
        self.sqr[3] = square;
        self.tri[3] = if square >= 0.0 { phase } else { 1.0 - phase };

        // Fractional position of last sample's discontinuity (only valid when old_discont != 0).
        let d = match self.old_discont {
            1 => 1.0 - self.old_phase / incr,
            -1 => 1.0 - (self.old_phase - 1.0) / incr,
            _ => 0.0,
        };
        let jumped = self.old_discont != 0;
        let sign = if self.discont == 0 { 1.0 } else { -1.0 };

        if io.outputs[0].is_connected() {
            if jumped {
                polyblep4(&mut self.saw, d, self.old_discont as f32);
            }
            io.outputs[0].set_voltage((10.0 * (self.saw[0] - 0.5)).clamp(-5.0, 5.0), 0);
        }
        if io.outputs[1].is_connected() {
            if jumped {
                polyblep4(&mut self.sqr, d, sign * -2.0 * square);
            }
            io.outputs[1].set_voltage((4.9999 * self.sqr[0]).clamp(-5.0, 5.0), 0);
        }
        if io.outputs[2].is_connected() {
            if jumped {
                polyblamp4(&mut self.tri, d, sign * 2.0 * square * incr);
            }
            io.outputs[2].set_voltage((10.0 * (self.tri[0] - 0.5)).clamp(-5.0, 5.0), 0);
        }
        if io.outputs[3].is_connected() {
            io.outputs[3].set_voltage(5.0 * sin_01(phase), 0);
        }
        if io.outputs[4].is_connected() {
            let s = if square >= 0.0 { sin_01(0.5 * phase) } else { sin_01(0.5 * (1.0 - phase)) };
            io.outputs[4].set_voltage(5.0 * s, 0);
        }
        self.old_phase = phase;
        self.old_discont = self.discont;
    }
}
