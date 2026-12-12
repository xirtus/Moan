// SPDX-License-Identifier: GPL-3.0-or-later
//! Core LFO: port of VCV Fundamental `LFO` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Sine / triangle / saw / pulse LFO with FM, PWM, reset and clock sync (the clock sets the
//! base rate; the frequency knob then multiplies it).

use crate::dsp::{exp2_taylor5, simdmath, ClockDivider, SchmittTrigger, SchmittTriggerLane, Timer};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

mod id {
    pub const OFFSET: usize = 0;
    pub const INVERT: usize = 1;
    pub const FREQ: usize = 2;
    pub const FM: usize = 3;
    pub const PW: usize = 5;
    pub const PWM: usize = 6;
    pub const IN_FM: usize = 0;
    pub const IN_RESET: usize = 2;
    pub const IN_PW: usize = 3;
    pub const IN_CLOCK: usize = 4;
    pub const SIN: usize = 0;
    pub const TRI: usize = 1;
    pub const SAW: usize = 2;
    pub const SQR: usize = 3;
    pub const L_PHASE: usize = 0;
    pub const L_INVERT: usize = 3;
    pub const L_OFFSET: usize = 4;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.lfo",
    name: "Core LFO",
    family: "Core",
    description: "Four-shape LFO with FM, pulse width, reset and clock sync",
    tags: &["lfo", "modulation", "clock", "poly"],
    hp: 9,
    params: &[
        ParamSpec::switch("Offset", 0.0, 1.0, 1.0, &["Bipolar", "Unipolar"]),
        ParamSpec::switch("Invert", 0.0, 1.0, 0.0, &[]),
        ParamSpec::knob("Frequency", -8.0, 10.0, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Frequency modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("(removed)", -1.0, 1.0, 0.0),
        ParamSpec::knob("Pulse width", 0.01, 0.99, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pulse width modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Frequency modulation", "(removed)", "Reset", "Pulse width modulation", "Clock"],
    outputs: &["Sine", "Triangle", "Sawtooth", "Square"],
    lights: 5,
    origin: Origin { model: "LFO", ..FUNDAMENTAL },
};

pub struct Lfo {
    phases: [f32; 16],
    reset_triggers: [SchmittTriggerLane; 16],
    clock_trigger: SchmittTrigger,
    /// Base rate from the clock input (2 = free running, frequency knob reads in Hz).
    pub clock_freq: f32,
    clock_timer: Timer,
    light_divider: ClockDivider,
}

impl Default for Lfo {
    fn default() -> Self {
        Lfo {
            phases: [0.0; 16],
            reset_triggers: [SchmittTriggerLane::default(); 16],
            clock_trigger: SchmittTrigger::default(),
            clock_freq: 1.0,
            clock_timer: Timer::default(),
            light_divider: ClockDivider::new(16),
        }
    }
}

const TWO_PI: f32 = (2.0 * core::f64::consts::PI) as f32;

impl RackModule for Lfo {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.phases = [0.0; 16];
        self.clock_freq = 1.0;
        self.clock_timer.reset();
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let freq_p = io.params[id::FREQ];
        let fm_p = io.params[id::FM];
        let pw_p = io.params[id::PW];
        let pwm_p = io.params[id::PWM];
        let offset = io.params[id::OFFSET] > 0.0;
        let invert = io.params[id::INVERT] > 0.0;

        if io.inputs[id::IN_CLOCK].is_connected() {
            self.clock_timer.process(args.sample_time);
            if self.clock_trigger.process_th(io.inputs[id::IN_CLOCK].voltages[0], 0.1, 2.0) {
                let f = 1.0 / self.clock_timer.time;
                self.clock_timer.reset();
                if (0.001..=1000.0).contains(&f) {
                    self.clock_freq = f;
                }
            }
        } else {
            self.clock_freq = 2.0;
        }

        let channels = io.inputs[id::IN_FM].channels().max(1);
        let outs_on: [bool; 4] = core::array::from_fn(|k| io.outputs[k].is_connected());
        let sign = if invert { -1.0 } else { 1.0 };
        for c in 0..channels.div_ceil(4) * 4 {
            let pitch = freq_p + io.inputs[id::IN_FM].voltages[c] * fm_p;
            let freq = self.clock_freq / 2.0 * exp2_taylor5(pitch);
            let pw = (pw_p + io.inputs[id::IN_PW].poly_voltage(c) / 10.0 * pwm_p).clamp(0.01, 0.99);
            let dp = {
                let d = freq * args.sample_time;
                if d < 0.5 { d } else { 0.5 }
            };
            let mut ph = self.phases[c] + dp;
            ph -= libm::truncf(ph);
            if self.reset_triggers[c].process_th(io.inputs[id::IN_RESET].poly_voltage(c), 0.1, 2.0) {
                ph = 0.0;
            }
            self.phases[c] = ph;

            let finish = |mut v: f32| {
                if invert {
                    v *= sign;
                }
                if offset {
                    v += 1.0;
                }
                5.0 * v
            };
            if outs_on[id::SIN] {
                let p = if offset { ph - 0.25 } else { ph };
                io.outputs[id::SIN].voltages[c] = finish(simdmath::sin(TWO_PI * p));
            }
            if outs_on[id::TRI] {
                let p = if offset { ph } else { ph + 0.25 };
                io.outputs[id::TRI].voltages[c] = finish(4.0 * (p - libm::rintf(p)).abs() - 1.0);
            }
            if outs_on[id::SAW] {
                let p = if offset { ph - 0.5 } else { ph };
                io.outputs[id::SAW].voltages[c] = finish(2.0 * (p - libm::rintf(p)));
            }
            if outs_on[id::SQR] {
                io.outputs[id::SQR].voltages[c] = finish(if ph < pw { 1.0 } else { -1.0 });
            }
        }
        for k in 0..4 {
            io.outputs[k].set_channels(channels);
        }

        if self.light_divider.process() {
            let dt = args.sample_time * self.light_divider.division as f32;
            if channels == 1 {
                let b = 1.0 - self.phases[0];
                io.set_smooth_light(id::L_PHASE, b, dt);
                io.set_smooth_light(id::L_PHASE + 1, b, dt);
                io.lights[id::L_PHASE + 2] = 0.0;
            } else {
                io.lights[id::L_PHASE] = 0.0;
                io.lights[id::L_PHASE + 1] = 0.0;
                io.lights[id::L_PHASE + 2] = 1.0;
            }
            io.lights[id::L_OFFSET] = offset as u8 as f32;
            io.lights[id::L_INVERT] = invert as u8 as f32;
        }
    }
}
