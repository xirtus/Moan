// SPDX-License-Identifier: GPL-3.0-or-later
//! Tempo Trio: port of Impromptu Modular `Clkd` (Copyright (C) 2018-2024 Marc Boulé,
//! GPL-3.0-or-later, https://github.com/MarcBoule/ImpromptuModular): half-size Clocked with a
//! BPM master and three ratio sub-clocks (no swing, pulse width or delay), per-output
//! trigger mode, BPM CV in/out and external clock BPM detection (P2..P24).
//!
//! Upstream staggers its control-rate counter randomly per instance; here it starts at 0.

use super::clocked::{pow2f, warning_flash, Trig, TrigRiseFall, NUM_RATIOS, ON_START_EXT_RST, ON_START_INT_RST, ON_STOP_EXT_RST, ON_STOP_INT_RST, RATIO_VALUES};
use crate::dsp::PulseGenerator;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const MASTER_LENGTH_MAX: f32 = 60.0 / 30.0;
const MASTER_LENGTH_MIN: f32 = 60.0 / 300.0;
const DISPLAY_SKIPS: u32 = 256;
const INPUTS_MASK: u32 = 0xF;
const GUARD: f64 = 0.0005;

mod p {
    pub const RATIO: usize = 0; // 0..2, BPM is 3 (contiguous)
    #[allow(dead_code)]
    pub const BPM: usize = 3;
    pub const RESET: usize = 4;
    pub const RUN: usize = 5;
    pub const BPMMODE_DOWN: usize = 6;
    pub const BPMMODE_UP: usize = 7;
    pub const DISPLAY_DOWN: usize = 8;
    pub const DISPLAY_UP: usize = 9;
}
mod i {
    pub const RESET: usize = 0;
    pub const RUN: usize = 1;
    pub const BPM: usize = 2;
}
mod o {
    pub const CLK: usize = 0;
    pub const RESET: usize = 4;
    pub const RUN: usize = 5;
    pub const BPM: usize = 6;
}
mod l {
    pub const RESET: usize = 0;
    pub const RUN: usize = 1;
    pub const CLK: usize = 2;
    pub const BPMSYNC: usize = 10;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tempo.trio",
    name: "Tempo Trio",
    family: "Tempo",
    description: "Compact master clock: BPM plus three ratio sub-clocks, trigger or gate outputs, BPM CV and external clock detection",
    tags: &["clock", "utility"],
    hp: 10,
    params: &[
        ParamSpec::knob("Clock 1 ratio", -34.0, 34.0, 0.0).snapped(),
        ParamSpec::knob("Clock 2 ratio", -34.0, 34.0, 0.0).snapped(),
        ParamSpec::knob("Clock 3 ratio", -34.0, 34.0, 0.0).snapped(),
        ParamSpec::knob("Master clock", 30.0, 300.0, 120.0).snapped().unit(" BPM", 0.0, 1.0, 0.0),
        ParamSpec::button("Reset"),
        ParamSpec::button("Run"),
        ParamSpec::button("BPM mode previous"),
        ParamSpec::button("BPM mode next"),
        ParamSpec::button("Display previous"),
        ParamSpec::button("Display next"),
    ],
    inputs: &["Reset", "Run", "BPM CV / external clock"],
    outputs: &["Master clock", "Clock 1", "Clock 2", "Clock 3", "Reset", "Run", "BPM CV / external clock thru"],
    lights: 12,
    origin: Origin {
        plugin: "ImpromptuModular",
        model: "Clocked-Clkd",
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2018-2024 Marc Boulé",
    },
};

#[derive(Clone, Copy, Default)]
struct Clock {
    step: f64,
    remainder: f64,
    length: f64,
    sample_time: f64,
    iterations: i32,
}

impl Clock {
    fn reset(&mut self, rem: f64) {
        self.step = -1.0;
        self.remainder = rem;
    }
    fn is_reset(&self) -> bool {
        self.step == -1.0
    }
    fn start(&mut self) {
        self.step = self.remainder;
    }
    fn setup(&mut self, length: f64, iterations: i32, st: f64) {
        self.length = length;
        self.iterations = iterations;
        self.sample_time = st;
    }
    /// `master_reset`: `Some(master.is_reset())` for sub-clocks.
    fn step_clock(&mut self, master_reset: Option<bool>) {
        if self.step >= 0.0 {
            self.step += self.sample_time;
            if master_reset.is_some() && self.iterations == 1 && self.step > (self.length - GUARD) {
                if master_reset == Some(true) {
                    self.reset(0.0);
                }
            } else if self.step >= self.length {
                self.iterations -= 1;
                self.step -= self.length;
                if self.iterations <= 0 {
                    let rem = if master_reset.is_none() { self.step } else { 0.0 };
                    self.reset(rem);
                }
            }
        }
    }
    fn apply_new_length(&mut self, f: f64) {
        if self.step != -1.0 {
            self.step *= f;
        }
        self.length *= f;
    }
    fn is_high(&self, trig_out: bool, reset_high: bool) -> bool {
        if self.step >= 0.0 {
            if trig_out {
                return self.step <= 0.001f32 as f64;
            }
            return self.step < self.length * 0.5;
        }
        reset_high
    }
}

pub struct Clkd {
    panel_theme: i64,
    panel_contrast: f64,
    running: bool,
    bpm_detection_mode: bool,
    reset_on_start_stop: u32,
    ppqn: i32,
    reset_clock_outputs_high: bool,
    momentary_run_input: bool,
    force_cv_on_bpm_out: bool,
    display_index: i32,
    trig_outs: [bool; 4],
    bpm_input_scale: f32,
    bpm_input_offset: f32,
    clock_master: i64,

    editing_bpm_mode: i64,
    sample_rate: f64,
    sample_time: f64,
    clk: [Clock; 4],
    buffered_knobs: [f32; 4],
    sync_ratios: [bool; 3],
    ratios_doubled: [i32; 3],
    ext_pulse_number: i32,
    ext_interval_time: f64,
    timeout_time: f64,
    new_master_length: f32,
    master_length: f32,
    clk_outputs: [f32; 4],

    scheduled_reset: bool,
    rate_reset: bool,
    cant_run_warning: i64,
    refresh: u32,
    reset_light: f32,
    reset_trigger: Trig,
    run_button_trigger: Trig,
    run_input_trigger: TrigRiseFall,
    bpm_detect_trigger: Trig,
    bpm_up_trigger: Trig,
    bpm_down_trigger: Trig,
    display_up_trigger: Trig,
    display_down_trigger: Trig,
    reset_pulse: PulseGenerator,
    run_pulse: PulseGenerator,
}

impl Default for Clkd {
    fn default() -> Self {
        let mut c = Clkd {
            panel_theme: 0,
            panel_contrast: 0.0,
            running: true,
            bpm_detection_mode: false,
            reset_on_start_stop: 0,
            ppqn: 4,
            reset_clock_outputs_high: true,
            momentary_run_input: true,
            force_cv_on_bpm_out: false,
            display_index: 0,
            trig_outs: [false; 4],
            bpm_input_scale: 1.0,
            bpm_input_offset: 0.0,
            clock_master: -1,
            editing_bpm_mode: 0,
            sample_rate: 44100.0,
            sample_time: 1.0 / 44100.0,
            clk: [Clock::default(); 4],
            buffered_knobs: [0.0, 0.0, 0.0, 120.0],
            sync_ratios: [false; 3],
            ratios_doubled: [2; 3],
            ext_pulse_number: -1,
            ext_interval_time: 0.0,
            timeout_time: 0.0,
            new_master_length: 0.5,
            master_length: 0.5,
            clk_outputs: [10.0; 4],
            scheduled_reset: false,
            rate_reset: true,
            cant_run_warning: 0,
            refresh: 0,
            reset_light: 0.0,
            reset_trigger: Trig::default(),
            run_button_trigger: Trig::default(),
            run_input_trigger: TrigRiseFall::default(),
            bpm_detect_trigger: Trig::default(),
            bpm_up_trigger: Trig::default(),
            bpm_down_trigger: Trig::default(),
            display_up_trigger: Trig::default(),
            display_down_trigger: Trig::default(),
            reset_pulse: PulseGenerator::default(),
            run_pulse: PulseGenerator::default(),
        };
        for k in &mut c.clk {
            k.reset(0.0);
        }
        c
    }
}

impl Clkd {
    fn ratio_doubled(&self, k: usize) -> i32 {
        let mut idx = libm::roundf(self.buffered_knobs[k]) as i32;
        let div = idx < 0;
        if div {
            idx = -idx;
        }
        if idx >= NUM_RATIOS as i32 {
            idx = NUM_RATIOS as i32 - 1;
        }
        let r = (RATIO_VALUES[idx as usize] * 2.0 + 0.5) as i32;
        if div {
            -r
        } else {
            r
        }
    }

    fn reset_clkd(&mut self, io: &ModuleIo, hard: bool, bpm_connected: bool) {
        self.sample_time = 1.0 / self.sample_rate;
        for k in 0..4 {
            self.clk[k].reset(0.0);
            self.clk_outputs[k] = if self.reset_clock_outputs_high { 10.0 } else { 0.0 };
            self.buffered_knobs[k] = io.params[p::RATIO + k];
        }
        for k in 0..3 {
            self.sync_ratios[k] = false;
            self.ratios_doubled[k] = self.ratio_doubled(k);
        }
        self.ext_pulse_number = -1;
        self.ext_interval_time = 0.0;
        self.timeout_time = 2.0 / self.ppqn as f64 + 0.1;
        if bpm_connected {
            if self.bpm_detection_mode {
                if hard {
                    self.new_master_length = 0.5;
                }
            } else {
                self.new_master_length = 0.5 / pow2f(io.inputs[i::BPM].voltage(0));
            }
        } else {
            self.new_master_length = 60.0 / self.buffered_knobs[3];
        }
        self.new_master_length = self.new_master_length.clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
        self.master_length = self.new_master_length;
    }

    fn start_stop_resets(&mut self, io: &ModuleIo, starting: bool) {
        let (int_mask, ext_mask) = if starting { (ON_START_INT_RST, ON_START_EXT_RST) } else { (ON_STOP_INT_RST, ON_STOP_EXT_RST) };
        if self.reset_on_start_stop & int_mask != 0 {
            let c = io.inputs[i::BPM].is_connected();
            self.reset_clkd(io, false, c);
        }
        if self.reset_on_start_stop & ext_mask != 0 {
            self.reset_pulse.trigger(0.001);
            self.reset_light = 1.0;
        }
    }

    fn toggle_run(&mut self, io: &ModuleIo) {
        if !(self.bpm_detection_mode && io.inputs[i::BPM].is_connected()) || self.running {
            self.running = !self.running;
            self.run_pulse.trigger(0.001);
            let r = self.running;
            self.start_stop_resets(io, r);
        } else {
            self.cant_run_warning = (0.7 * self.sample_rate / DISPLAY_SKIPS as f64) as i64;
        }
    }
}

impl RackModule for Clkd {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(i::RESET, o::RESET), (i::RUN, o::RUN), (i::BPM, o::BPM)]
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        self.sample_rate = sr as f64;
        self.rate_reset = true;
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.running = true;
        self.bpm_detection_mode = false;
        self.reset_on_start_stop = 0;
        self.ppqn = 4;
        self.reset_clock_outputs_high = true;
        self.momentary_run_input = true;
        self.force_cv_on_bpm_out = false;
        self.display_index = 0;
        self.trig_outs = [false; 4];
        self.bpm_input_scale = 1.0;
        self.bpm_input_offset = 0.0;
        self.editing_bpm_mode = 0;
        let c = io.inputs[i::BPM].is_connected();
        self.reset_clkd(io, true, c);
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if self.rate_reset {
            self.rate_reset = false;
            self.reset_clkd(io, false, false);
        }
        if self.scheduled_reset {
            let c = io.inputs[i::BPM].is_connected();
            self.reset_clkd(io, false, c);
            self.scheduled_reset = false;
        }
        if self.run_button_trigger.process(io.params[p::RUN]) {
            self.toggle_run(io);
        }
        if io.inputs[i::RUN].is_connected() {
            let state = self.run_input_trigger.process(io.inputs[i::RUN].voltage(0));
            if state != 0 {
                if self.momentary_run_input {
                    if state == 1 {
                        self.toggle_run(io);
                    }
                } else if (self.running && state == -1) || (!self.running && state == 1) {
                    self.toggle_run(io);
                }
            }
        }
        let bpm_connected = io.inputs[i::BPM].is_connected();
        if self.reset_trigger.process(io.inputs[i::RESET].voltage(0) + io.params[p::RESET]) {
            self.reset_light = 1.0;
            self.reset_pulse.trigger(0.001);
            self.reset_clkd(io, false, bpm_connected);
        }

        if (self.refresh & INPUTS_MASK) == 0 {
            for k in 0..4 {
                if self.buffered_knobs[k] != io.params[p::RATIO + k] {
                    self.buffered_knobs[k] = io.params[p::RATIO + k];
                    if k < 3 {
                        self.sync_ratios[k] = true;
                    }
                    self.display_index = ((k + 1) % 4) as i32;
                }
            }
            if self.display_up_trigger.process(io.params[p::DISPLAY_UP]) {
                self.display_index = if self.display_index < 3 { self.display_index + 1 } else { 0 };
            }
            if self.display_down_trigger.process(io.params[p::DISPLAY_DOWN]) {
                self.display_index = if self.display_index > 0 { self.display_index - 1 } else { 3 };
            }
            let up = self.bpm_up_trigger.process(io.params[p::BPMMODE_UP]);
            let down = self.bpm_down_trigger.process(io.params[p::BPMMODE_DOWN]);
            if up || down {
                if self.editing_bpm_mode != 0 {
                    if !self.bpm_detection_mode {
                        self.bpm_detection_mode = true;
                        self.ppqn = if up { 2 } else { 24 };
                    } else {
                        match self.ppqn {
                            2 => {
                                if up {
                                    self.ppqn = 4
                                } else {
                                    self.bpm_detection_mode = false
                                }
                            }
                            4 => self.ppqn = if up { 8 } else { 2 },
                            8 => self.ppqn = if up { 12 } else { 4 },
                            12 => self.ppqn = if up { 16 } else { 8 },
                            16 => self.ppqn = if up { 24 } else { 12 },
                            _ => {
                                if up {
                                    self.bpm_detection_mode = false
                                } else {
                                    self.ppqn = 16
                                }
                            }
                        }
                    }
                    self.ext_interval_time = 0.0;
                }
                self.editing_bpm_mode = (3.0 * self.sample_rate / DISPLAY_SKIPS as f64) as i64;
            }
        }

        self.new_master_length = self.master_length;
        if bpm_connected {
            let trig_bpm = self.bpm_detect_trigger.process(io.inputs[i::BPM].voltage(0));
            if self.bpm_detection_mode {
                if trig_bpm {
                    if !self.running {
                        self.running = true;
                        self.run_pulse.trigger(0.001);
                        self.reset_clkd(io, false, bpm_connected);
                        if self.reset_on_start_stop & ON_START_EXT_RST != 0 {
                            self.reset_pulse.trigger(0.001);
                            self.reset_light = 1.0;
                        }
                    }
                    if self.running {
                        self.ext_pulse_number += 1;
                        if self.ext_pulse_number >= self.ppqn {
                            self.ext_pulse_number = 0;
                        }
                        if self.ext_pulse_number == 0 {
                            self.ext_interval_time = 0.0;
                        } else {
                            let n = self.ext_pulse_number as f64;
                            let time_left = self.ext_interval_time * (self.ppqn as f64 - n) / n;
                            self.new_master_length = ((self.clk[0].step + time_left) as f32).clamp(MASTER_LENGTH_MIN / 1.5, MASTER_LENGTH_MAX * 1.5);
                            self.timeout_time = self.ext_interval_time * ((1.0 + n) / n) + 0.1;
                        }
                    }
                }
                if self.running {
                    self.ext_interval_time += self.sample_time;
                    if self.ext_interval_time > self.timeout_time {
                        self.running = false;
                        self.run_pulse.trigger(0.001);
                        self.start_stop_resets(io, false);
                    }
                }
            } else {
                let cv = io.inputs[i::BPM].voltage(0) * self.bpm_input_scale + self.bpm_input_offset;
                self.new_master_length = (0.5 / pow2f(cv)).clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
                if self.ext_interval_time != 0.0 {
                    self.ext_interval_time += self.sample_time;
                }
                if trig_bpm {
                    if self.ext_interval_time == 0.0 {
                        self.ext_interval_time = self.sample_time;
                    } else if self.ext_interval_time > ((60.0 / 300.0) / 24.0) && self.ext_interval_time < ((60.0 / 30.0) / 4.0) {
                        self.ext_interval_time = 0.0;
                        self.bpm_detection_mode = true;
                        self.ppqn = 24;
                    } else {
                        self.ext_interval_time = self.sample_time;
                    }
                }
            }
        } else {
            self.new_master_length = (60.0 / self.buffered_knobs[3]).clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
        }
        if self.new_master_length != self.master_length {
            let f = self.new_master_length as f64 / self.master_length as f64;
            for c in &mut self.clk {
                c.apply_new_length(f);
            }
            self.master_length = self.new_master_length;
        }

        if self.running {
            if self.clk[0].is_reset() {
                for k in 0..3 {
                    if self.sync_ratios[k] {
                        self.clk[k + 1].reset(0.0);
                        self.ratios_doubled[k] = self.ratio_doubled(k);
                        self.sync_ratios[k] = false;
                    }
                }
                let st = self.sample_time;
                self.clk[0].setup(self.master_length as f64, 1, st);
                self.clk[0].start();
            }
            let rh = self.reset_clock_outputs_high;
            self.clk_outputs[0] = if self.clk[0].is_high(self.trig_outs[0], rh) { 10.0 } else { 0.0 };
            for k in 1..4 {
                if self.clk[k].is_reset() {
                    let mut rd = self.ratios_doubled[k - 1];
                    let (length, iterations);
                    if rd < 0 {
                        rd = -rd;
                        length = self.master_length as f64 * rd as f64 / 2.0;
                        iterations = 1 + (rd % 2);
                    } else {
                        length = (2.0f32 * self.master_length) as f64 / rd as f64;
                        iterations = rd / (2 - (rd % 2));
                    }
                    let st = self.sample_time;
                    self.clk[k].setup(length, iterations, st);
                    self.clk[k].start();
                }
                self.clk_outputs[k] = if self.clk[k].is_high(self.trig_outs[k], rh) { 10.0 } else { 0.0 };
            }
            self.clk[0].step_clock(None);
            let master_reset = self.clk[0].is_reset();
            for k in 1..4 {
                self.clk[k].step_clock(Some(master_reset));
            }
        }
        for k in 0..4 {
            io.outputs[o::CLK + k].set_voltage(self.clk_outputs[k], 0);
        }
        let st = self.sample_time as f32;
        io.outputs[o::RESET].set_voltage(if self.reset_pulse.process(st) { 10.0 } else { 0.0 }, 0);
        io.outputs[o::RUN].set_voltage(if self.run_pulse.process(st) { 10.0 } else { 0.0 }, 0);
        let bpm_out = if bpm_connected && !self.force_cv_on_bpm_out {
            io.inputs[i::BPM].voltage(0)
        } else {
            libm::log2((0.5f32 / self.master_length) as f64) as f32
        };
        io.outputs[o::BPM].set_voltage(bpm_out, 0);

        self.refresh += 1;
        if self.refresh >= DISPLAY_SKIPS {
            self.refresh = 0;
            io.set_smooth_light(l::RESET, self.reset_light, st * (DISPLAY_SKIPS >> 2) as f32);
            self.reset_light = 0.0;
            io.lights[l::RUN] = if self.running { 1.0 } else { 0.0 };
            let mut flash = true;
            if self.cant_run_warning > 0 {
                flash = warning_flash(self.cant_run_warning, (0.7 * self.sample_rate / DISPLAY_SKIPS as f64) as i64);
            }
            let det = self.bpm_detection_mode && flash;
            io.lights[l::BPMSYNC] = if det { 1.0 } else { 0.0 };
            io.lights[l::BPMSYNC + 1] = if det { ((self.ppqn - 2) * (self.ppqn - 2)) as f32 / 440.0 } else { 0.0 };
            for k in 0..4 {
                let (g, r) = if k > 0 && self.running && self.sync_ratios[k - 1] {
                    (0.0, 1.0)
                } else if k as i32 == self.display_index {
                    (1.0, 0.0)
                } else {
                    (0.0, 0.0)
                };
                io.lights[l::CLK + k * 2] = g;
                io.lights[l::CLK + k * 2 + 1] = r;
            }
            if self.cant_run_warning > 0 {
                self.cant_run_warning -= 1;
            }
            self.editing_bpm_mode -= 1;
            if self.editing_bpm_mode < 0 {
                self.editing_bpm_mode = 0;
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "panelTheme": self.panel_theme,
            "panelContrast": self.panel_contrast,
            "running": self.running,
            "bpmDetectionMode": self.bpm_detection_mode,
            "resetOnStartStop": self.reset_on_start_stop,
            "ppqn": self.ppqn,
            "resetClockOutputsHigh": self.reset_clock_outputs_high,
            "momentaryRunInput": self.momentary_run_input,
            "forceCvOnBpmOut": self.force_cv_on_bpm_out,
            "displayIndex": self.display_index,
            "trigOuts": self.trig_outs,
            "bpmInputScale": self.bpm_input_scale,
            "bpmInputOffset": self.bpm_input_offset,
            "clockMaster": self.clock_master,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let b = |k: &str| j.get(k).map(|v| v.as_bool() == Some(true));
        let n = |k: &str| j.get(k).and_then(|v| v.as_f64());
        let int = |k: &str| j.get(k).and_then(|v| v.as_i64());
        if let Some(v) = int("panelTheme") {
            self.panel_theme = v;
        }
        if let Some(v) = n("panelContrast") {
            self.panel_contrast = v;
        }
        if let Some(v) = b("running") {
            self.running = v;
        }
        if let Some(v) = b("bpmDetectionMode") {
            self.bpm_detection_mode = v;
        }
        if let Some(v) = int("resetOnStartStop") {
            self.reset_on_start_stop = v as u32;
        } else {
            let restart = int("restartOnStopStartRun").unwrap_or(0);
            let send = b("sendResetOnRestart").unwrap_or(false);
            self.reset_on_start_stop = 0;
            if restart == 1 {
                self.reset_on_start_stop |= ON_STOP_INT_RST;
            } else if restart == 2 {
                self.reset_on_start_stop |= ON_START_INT_RST;
            }
            if send {
                self.reset_on_start_stop |= ON_START_EXT_RST | ON_STOP_EXT_RST;
            }
        }
        if let Some(v) = int("ppqn") {
            self.ppqn = v as i32;
        }
        if let Some(v) = b("resetClockOutputsHigh") {
            self.reset_clock_outputs_high = v;
        }
        if let Some(v) = b("momentaryRunInput") {
            self.momentary_run_input = v;
        }
        if let Some(v) = b("forceCvOnBpmOut") {
            self.force_cv_on_bpm_out = v;
        }
        if let Some(v) = int("displayIndex") {
            self.display_index = v as i32;
        }
        if let Some(a) = j.get("trigOuts").and_then(|v| v.as_array()) {
            for k in 0..4 {
                if let Some(v) = a.get(k) {
                    self.trig_outs[k] = v.as_bool() == Some(true);
                }
            }
        }
        if let Some(v) = n("bpmInputScale") {
            self.bpm_input_scale = v as f32;
        }
        if let Some(v) = n("bpmInputOffset") {
            self.bpm_input_offset = v as f32;
        }
        self.editing_bpm_mode = 0;
        self.scheduled_reset = true;
        if let Some(v) = int("clockMaster") {
            self.clock_master = v;
        }
    }
}
