// SPDX-License-Identifier: GPL-3.0-or-later
//! Breeze Chorus: port of Rackwindows `chorus` (Airwindows Chorus / ChorusEnsemble).
//! Swept, interpolated delay with "air" high-frequency compensation; ensemble mode uses four
//! taps. Polyphonic, stereo.
//!
//! Kept from upstream: the left and right sides write into the same per-voice delay buffer,
//! and the ensemble switch takes effect one sample late.

use alloc::vec::Vec;

use super::{origin, GAIN_BOOST, GAIN_CUT};
use crate::dsp::clamp;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, Port, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.breeze.chorus",
    name: "Breeze Chorus",
    family: "Breeze",
    description: "Airy swept chorus with an ensemble mode; stereo and polyphonic",
    tags: &["chorus", "effect", "stereo", "polyphonic"],
    hp: 6,
    params: &[
        ParamSpec::knob("Speed", 0.0, 1.0, 0.5),
        ParamSpec::knob("Range", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 1.0),
        ParamSpec::switch("Ensemble", 0.0, 1.0, 0.0, &["Off", "On"]),
    ],
    inputs: &["Speed CV", "Range CV", "Signal L", "Signal R"],
    outputs: &["Signal L", "Signal R"],
    lights: 1,
    origin: Origin { model: "chorus", ..origin("") },
};

const TOTAL: usize = 16386;

#[derive(Clone, Copy)]
struct Side {
    sweep: [f64; 16],
    gcount: [i32; 16],
    air_prev: [f64; 16],
    air_even: [f64; 16],
    air_odd: [f64; 16],
    air_factor: [f64; 16],
    fp_flip: [bool; 16],
}

impl Default for Side {
    fn default() -> Self {
        Side {
            sweep: [3.141592653589793238 / 2.0; 16],
            gcount: [0; 16],
            air_prev: [0.0; 16],
            air_even: [0.0; 16],
            air_odd: [0.0; 16],
            air_factor: [0.0; 16],
            fp_flip: [true; 16],
        }
    }
}

pub struct Chorus {
    d: Vec<f32>,
    sides: [Side; 2],
    is_ensemble: bool,
    overallscale: f64,
}

impl Default for Chorus {
    fn default() -> Self {
        Chorus { d: alloc::vec![0.0; 16 * TOTAL], sides: [Side::default(); 2], is_ensemble: false, overallscale: 1.0 }
    }
}

struct Ctl {
    speed: f64,
    range: f64,
    start: [f64; 4],
    loop_limit: i32,
    wet: f64,
    modulation: f64,
    dry: f64,
}

impl Chorus {
    fn ctl(&self, io: &ModuleIo) -> Ctl {
        let mut sp = io.params[0] + io.inputs[0].voltage(0) / 5.0;
        sp = clamp(sp, 0.01, 0.99);
        let mut rp = io.params[1] + io.inputs[1].voltage(0) / 5.0;
        rp = clamp(rp, 0.01, 0.99);
        let dw = io.params[2];
        let loop_limit = (TOTAL as f64 * 0.499) as i32;
        let (speed, range, start) = if self.is_ensemble {
            let range = libm::pow(rp as f64, 3.0) * loop_limit as f64 * 0.12;
            (libm::pow(sp as f64, 3.0) * 0.001, range, [range, range * 2.0, range * 3.0, range * 4.0])
        } else {
            (libm::pow(sp as f64, 4.0) * 0.001, libm::pow(rp as f64, 4.0) * loop_limit as f64 * 0.499, [0.0; 4])
        };
        let wet = dw as f64;
        Ctl { speed: speed * self.overallscale, range, start, loop_limit, wet, modulation: range * wet, dry: 1.0 - wet }
    }

    fn process_side(&mut self, side: usize, input: &Port, output: &mut Port, k: &Ctl) {
        let s = &mut self.sides[side];
        let n = input.channels().max(1);
        let tupi = 3.141592653589793238 * 2.0;
        for i in 0..n {
            let d = &mut self.d[i * TOTAL..(i + 1) * TOTAL];
            let mut x = input.poly_voltage(i) as f64 * GAIN_CUT;
            let dry = x;
            s.air_factor[i] = s.air_prev[i] - x;
            if s.fp_flip[i] {
                s.air_even[i] += s.air_factor[i];
                s.air_odd[i] -= s.air_factor[i];
                s.air_factor[i] = s.air_even[i];
            } else {
                s.air_odd[i] += s.air_factor[i];
                s.air_even[i] -= s.air_factor[i];
                s.air_factor[i] = s.air_odd[i];
            }
            s.air_odd[i] = (s.air_odd[i] - ((s.air_odd[i] - s.air_even[i]) / 256.0)) / 1.0001;
            s.air_even[i] = (s.air_even[i] - ((s.air_even[i] - s.air_odd[i]) / 256.0)) / 1.0001;
            s.air_prev[i] = x;
            x += s.air_factor[i] * k.wet;
            if s.gcount[i] < 1 || s.gcount[i] > k.loop_limit {
                s.gcount[i] = k.loop_limit;
            }
            let count = s.gcount[i];
            d[(count + k.loop_limit) as usize] = x as f32;
            d[count as usize] = x as f32;
            s.gcount[i] -= 1;
            let tap = |d: &[f32], offset: f64, base: i32| -> f64 {
                let fl = libm::floor(offset);
                let c = (base + fl as i32) as usize;
                let frac = offset - fl;
                let (d0, d1, d2) = (d[c] as f64, d[c + 1] as f64, d[c + 2] as f64);
                let mut y = d0 * (1.0 - frac);
                y += d1;
                y += d2 * frac;
                y -= ((d0 - d1) - (d1 - d2)) / 50.0;
                y
            };
            if self.is_ensemble {
                let g = s.gcount[i];
                let mut y = tap(d, k.start[0] + k.modulation * libm::sin(s.sweep[i]), g);
                y += tap(d, k.start[1] + k.modulation * libm::sin(s.sweep[i] + 1.0), g);
                y += tap(d, k.start[2] + k.modulation * libm::sin(s.sweep[i] + 2.0), g);
                y += tap(d, k.start[3] + k.modulation * libm::sin(s.sweep[i] + 3.0), g);
                x = y * 0.25;
            } else {
                let offset = k.range + k.modulation * libm::sin(s.sweep[i]);
                x = tap(d, offset, count) * 0.5;
            }
            s.sweep[i] += k.speed;
            if s.sweep[i] > tupi {
                s.sweep[i] -= tupi;
            }
            if k.wet != 1.0 {
                x = (x * k.wet) + (dry * k.dry);
            }
            s.fp_flip[i] = !s.fp_flip[i];
            x *= GAIN_BOOST;
            output.set_channels(n);
            output.set_voltage(x as f32, i);
        }
    }
}

impl RackModule for Chorus {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(2, 0), (3, 1)]
    }
    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        self.overallscale = 1.0 / 44100.0 * sample_rate as f64;
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        // Upstream clears all but the last sample of each voice's buffer.
        for i in 0..16 {
            self.d[i * TOTAL..(i + 1) * TOTAL - 1].fill(0.0);
        }
        self.sides = [Side::default(); 2];
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for side in 0..2 {
            if io.outputs[side].is_connected() {
                let k = self.ctl(io);
                let input = io.inputs[2 + side];
                let mut out = io.outputs[side];
                self.process_side(side, &input, &mut out, &k);
                io.outputs[side] = out;
            }
        }
        self.is_ensemble = io.params[3] != 0.0;
        io.lights[0] = self.is_ensemble as u8 as f32;
    }
}
