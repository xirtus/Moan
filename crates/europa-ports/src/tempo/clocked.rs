// SPDX-License-Identifier: GPL-3.0-or-later
//! Tempo Quad: port of Impromptu Modular `Clocked` (Copyright (C) 2018-2024 Marc Boulé,
//! GPL-3.0-or-later, https://github.com/MarcBoule/ImpromptuModular): master clock with three
//! ratio sub-clocks, per-clock swing, pulse width and delay, BPM CV in/out, external clock
//! BPM detection (P2..P24), run/reset with start/stop reset options.
//!
//! Upstream staggers its control-rate counter randomly per instance; here it starts at 0.
//! The clock-master autopatch is a panel feature and lives in our UI.

use crate::dsp::PulseGenerator;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub(super) const NUM_RATIOS: usize = 35;
pub(super) const RATIO_VALUES: [f32; NUM_RATIOS] = [
    1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 19.0, 23.0, 24.0, 29.0, 31.0, 32.0,
    37.0, 41.0, 43.0, 47.0, 48.0, 53.0, 59.0, 61.0, 64.0, 96.0,
];
const BPM_MAX: i32 = 300;
const BPM_MIN: i32 = 30;
pub(super) const ON_STOP_INT_RST: u32 = 0x1;
pub(super) const ON_START_INT_RST: u32 = 0x2;
pub(super) const ON_STOP_EXT_RST: u32 = 0x4;
pub(super) const ON_START_EXT_RST: u32 = 0x8;

const DELAY_VALUES: [f32; 8] = [0.0, 0.0625, 0.125, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75];
const MASTER_LENGTH_MAX: f32 = 120.0 / BPM_MIN as f32;
const MASTER_LENGTH_MIN: f32 = 120.0 / BPM_MAX as f32;
const DISPLAY_SKIPS: u32 = 256;
const INPUTS_MASK: u32 = 0xF;

mod p {
    pub const RATIO: usize = 0;
    pub const SWING: usize = 4;
    pub const PW: usize = 8;
    pub const RESET: usize = 12;
    pub const RUN: usize = 13;
    pub const DELAY: usize = 14;
    pub const BPMMODE_DOWN: usize = 18;
    pub const BPMMODE_UP: usize = 19;
}
mod i {
    pub const RESET: usize = 4;
    pub const RUN: usize = 5;
    pub const BPM: usize = 6;
}
mod o {
    pub const RESET: usize = 4;
    pub const RUN: usize = 5;
    pub const BPM: usize = 6;
}
mod l {
    pub const RESET: usize = 0;
    pub const RUN: usize = 1;
    pub const CLK: usize = 2;
    pub const BPMSYNC: usize = 6;
}

const PARAMS: [ParamSpec; 20] = {
    let mut a = [ParamSpec::knob("", 0.0, 1.0, 0.0); 20];
    a[p::RATIO] = ParamSpec::knob("Master clock", BPM_MIN as f32, BPM_MAX as f32, 120.0).unit(" BPM", 0.0, 1.0, 0.0).snapped();
    a[p::SWING] = ParamSpec::knob("Swing clk", -1.0, 1.0, 0.0);
    a[p::PW] = ParamSpec::knob("Pulse width clk", 0.0, 1.0, 0.5);
    let mut k = 1;
    while k < 4 {
        a[p::RATIO + k] = ParamSpec::knob("Clock ratio", -(NUM_RATIOS as f32 - 1.0), NUM_RATIOS as f32 - 1.0, 0.0).snapped();
        a[p::SWING + k] = ParamSpec::knob("Swing", -1.0, 1.0, 0.0);
        a[p::PW + k] = ParamSpec::knob("Pulse width", 0.0, 1.0, 0.5);
        a[p::DELAY + k] = ParamSpec::knob("Delay", 0.0, 7.0, 0.0).snapped();
        k += 1;
    }
    a[p::DELAY] = ParamSpec::knob("Unused", 0.0, 7.0, 0.0);
    a[p::RESET] = ParamSpec::button("Reset");
    a[p::RUN] = ParamSpec::button("Run");
    a[p::BPMMODE_DOWN] = ParamSpec::button("BPM mode previous");
    a[p::BPMMODE_UP] = ParamSpec::button("BPM mode next");
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.tempo.quad",
    name: "Tempo Quad",
    family: "Tempo",
    description: "Master clock with three ratio clocks, swing, pulse width and delay per clock, BPM CV and external clock detection",
    tags: &["clock", "clock modulator", "utility"],
    hp: 14,
    params: &PARAMS,
    inputs: &["Unused 1", "Unused 2", "Unused 3", "Unused 4", "Reset", "Run", "BPM CV / external clock"],
    outputs: &["Master clock", "Clock 1", "Clock 2", "Clock 3", "Reset", "Run", "BPM CV / external clock thru"],
    lights: 8,
    origin: Origin {
        plugin: "ImpromptuModular",
        model: "Clocked",
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2018-2024 Marc Boulé",
    },
};

/// Impromptu `Trigger` (starts high, low at <= 0.1 V, high at >= 1 V).
#[derive(Clone, Copy)]
pub(crate) struct Trig(bool);
impl Default for Trig {
    fn default() -> Self {
        Trig(true)
    }
}
impl Trig {
    pub(crate) fn process(&mut self, x: f32) -> bool {
        if self.0 {
            if x <= 0.1 {
                self.0 = false;
            }
        } else if x >= 1.0 {
            self.0 = true;
            return true;
        }
        false
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct TrigRiseFall(bool);
impl TrigRiseFall {
    pub(super) fn process(&mut self, x: f32) -> i32 {
        if self.0 {
            if x <= 0.1 {
                self.0 = false;
                return -1;
            }
        } else if x >= 1.0 {
            self.0 = true;
            return 1;
        }
        0
    }
}

#[derive(Clone, Copy)]
struct Clock {
    step: f64,
    remainder: f64,
    length: f64,
    sample_time: f64,
    iterations: i32,
    is_sub: bool,
}

const GUARD: f64 = 0.0005;

impl Clock {
    fn new(is_sub: bool) -> Self {
        Clock { step: -1.0, remainder: 0.0, length: 0.0, sample_time: 0.0, iterations: 0, is_sub }
    }
    fn reset(&mut self, remainder: f64) {
        self.step = -1.0;
        self.remainder = remainder;
    }
    fn is_reset(&self) -> bool {
        self.step == -1.0
    }
    fn start(&mut self) {
        self.step = self.remainder;
    }
    fn setup(&mut self, length: f64, iterations: i32, sample_time: f64) {
        self.length = length;
        self.iterations = iterations;
        self.sample_time = sample_time;
    }
    /// `master_reset` = whether the master clock is in its reset state (sub-clocks only).
    fn step_clock(&mut self, master_reset: bool) {
        if self.step >= 0.0 {
            self.step += self.sample_time;
            if self.is_sub && self.iterations == 1 && self.step > (self.length - GUARD) {
                if master_reset {
                    self.reset(0.0);
                }
            } else if self.step >= self.length {
                self.iterations -= 1;
                self.step -= self.length;
                if self.iterations <= 0 {
                    let r = if self.is_sub { 0.0 } else { self.step };
                    self.reset(r);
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
    fn is_high(&self, swing_param: f32, pulse_width: f32, reset_high: bool) -> i32 {
        let mut high = 0;
        if self.step >= 0.0 {
            let onems = 0.001f32;
            let period = self.length as f32 / 2.0;
            let swing = (period - 2.0 * onems) * swing_param;
            let p2min = onems;
            let mut p2max = period - onems - swing.abs();
            if p2max < p2min {
                p2max = p2min;
            }
            let p2 = ((p2max - p2min) * pulse_width + p2min) as f64;
            let p3 = (period + swing) as f64;
            let p4 = ((period + swing) as f64) + p2;
            if self.step <= p2 {
                high = 1;
            } else if self.step >= p3 && self.step <= p4 {
                high = 2;
            }
        } else if reset_high {
            high = 1;
        }
        high
    }
}

#[derive(Clone, Copy)]
struct ClockDelay {
    counter: i64,
    last_write: i32,
    read_state: bool,
    rise1: i64,
    fall1: i64,
    rise2: i64,
    fall2: i64,
}

impl ClockDelay {
    fn new() -> Self {
        let mut d = ClockDelay { counter: 0, last_write: 0, read_state: false, rise1: 0, fall1: 0, rise2: 0, fall2: 0 };
        d.reset(true);
        d
    }
    fn reset(&mut self, high: bool) {
        *self = ClockDelay { counter: 0, last_write: 0, read_state: high, rise1: 0, fall1: 0, rise2: 0, fall2: 0 };
    }
    fn write(&mut self, v: i32) {
        if v == 1 {
            if self.last_write == 0 {
                self.rise1 = self.counter;
            }
        } else if v == 2 {
            if self.last_write == 0 {
                self.rise2 = self.counter;
            }
        } else if self.last_write == 1 {
            self.fall1 = self.counter;
        } else if self.last_write == 2 {
            self.fall2 = self.counter;
        }
        self.last_write = v;
    }
    fn read(&mut self, delay: i64) -> bool {
        let d = self.counter - delay;
        if d == self.rise1 || d == self.rise2 {
            self.read_state = true;
        } else if d == self.fall1 || d == self.fall2 {
            self.read_state = false;
        }
        self.counter += 1;
        if self.counter > 100_000_000 {
            self.counter -= 100_000_000;
            self.rise1 -= 100_000_000;
            self.fall1 -= 100_000_000;
            self.rise2 -= 100_000_000;
            self.fall2 -= 100_000_000;
        }
        self.read_state
    }
}

pub struct Clocked {
    panel_theme: i64,
    panel_contrast: f64,
    clock_master: bool,
    running: bool,
    display_delay_note_mode: bool,
    bpm_detection_mode: bool,
    reset_on_start_stop: u32,
    ppqn: i32,
    reset_clock_outputs_high: bool,
    momentary_run_input: bool,
    force_cv_on_bpm_out: bool,
    bpm_input_scale: f32,
    bpm_input_offset: f32,

    editing_bpm_mode: i64,
    sample_rate: f64,
    sample_time: f64,
    clk: [Clock; 4],
    delay: [ClockDelay; 3],
    buffered_ratio_knobs: [f32; 4],
    sync_ratios: [bool; 4],
    ratios_doubled: [i32; 4],
    ext_pulse_number: i32,
    ext_interval_time: f64,
    timeout_time: f64,
    pulse_width: [f32; 4],
    swing_amount: [f32; 4],
    delay_samples: [i64; 4],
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
    reset_pulse: PulseGenerator,
    run_pulse: PulseGenerator,
}

impl Default for Clocked {
    fn default() -> Self {
        let mut c = Clocked {
            panel_theme: 0,
            panel_contrast: 0.0,
            clock_master: false,
            running: true,
            display_delay_note_mode: true,
            bpm_detection_mode: false,
            reset_on_start_stop: 0,
            ppqn: 4,
            reset_clock_outputs_high: true,
            momentary_run_input: true,
            force_cv_on_bpm_out: false,
            bpm_input_scale: 1.0,
            bpm_input_offset: 0.0,
            editing_bpm_mode: 0,
            sample_rate: 44100.0,
            sample_time: 1.0 / 44100.0,
            clk: [Clock::new(false), Clock::new(true), Clock::new(true), Clock::new(true)],
            delay: [ClockDelay::new(); 3],
            buffered_ratio_knobs: [120.0, 0.0, 0.0, 0.0],
            sync_ratios: [false; 4],
            ratios_doubled: [1, 2, 2, 2],
            ext_pulse_number: -1,
            ext_interval_time: 0.0,
            timeout_time: 0.6,
            pulse_width: [0.5; 4],
            swing_amount: [0.0; 4],
            delay_samples: [0; 4],
            new_master_length: 1.0,
            master_length: 1.0,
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
            reset_pulse: PulseGenerator::default(),
            run_pulse: PulseGenerator::default(),
        };
        c.reset_options();
        c
    }
}

impl Clocked {
    fn reset_options(&mut self) {
        self.running = true;
        self.display_delay_note_mode = true;
        self.bpm_detection_mode = false;
        self.reset_on_start_stop = 0;
        self.ppqn = 4;
        self.reset_clock_outputs_high = true;
        self.momentary_run_input = true;
        self.force_cv_on_bpm_out = false;
        self.bpm_input_scale = 1.0;
        self.bpm_input_offset = 0.0;
        self.editing_bpm_mode = 0;
    }

    fn ratio_doubled(&self, k: usize) -> i32 {
        let mut idx = libm::roundf(self.buffered_ratio_knobs[k]) as i32;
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

    fn update_pulse_swing_delay(&mut self, io: &ModuleIo) {
        for k in 0..4 {
            self.pulse_width[k] = io.params[p::PW + k];
            self.swing_amount[k] = io.params[p::SWING + k];
        }
        self.delay_samples[0] = 0;
        for k in 1..4 {
            let idx = ((io.params[p::DELAY + k] + 0.5) as i32).clamp(0, 7) as usize;
            let frac = DELAY_VALUES[idx];
            let mut ratio = self.ratios_doubled[k] as f32 / 2.0;
            if ratio < 0.0 {
                ratio = 1.0 / (-1.0 * ratio);
            }
            self.delay_samples[k] = (((self.master_length * frac) as f64 * self.sample_rate) / (ratio as f64 * 2.0)) as i64;
        }
    }

    fn reset_clocked(&mut self, io: &ModuleIo, hard: bool, bpm_connected: bool) {
        self.sample_time = 1.0 / self.sample_rate;
        for k in 0..4 {
            self.clk[k].reset(0.0);
            if k < 3 {
                self.delay[k].reset(self.reset_clock_outputs_high);
            }
            self.buffered_ratio_knobs[k] = io.params[p::RATIO + k];
            self.sync_ratios[k] = false;
            self.ratios_doubled[k] = if k == 0 { 1 } else { self.ratio_doubled(k) };
            self.clk_outputs[k] = if self.reset_clock_outputs_high { 10.0 } else { 0.0 };
        }
        self.update_pulse_swing_delay(io);
        self.ext_pulse_number = -1;
        self.ext_interval_time = 0.0;
        self.timeout_time = 2.0 / self.ppqn as f64 + 0.1;
        if bpm_connected {
            if self.bpm_detection_mode {
                if hard {
                    self.new_master_length = 1.0;
                }
            } else {
                self.new_master_length = 1.0 / pow2f(io.inputs[i::BPM].voltage(0));
            }
        } else {
            self.new_master_length = 120.0 / self.buffered_ratio_knobs[0];
        }
        self.new_master_length = self.new_master_length.clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
        self.master_length = self.new_master_length;
    }

    fn toggle_run(&mut self, io: &ModuleIo) {
        if !(self.bpm_detection_mode && io.inputs[i::BPM].is_connected()) || self.running {
            self.running = !self.running;
            self.run_pulse.trigger(0.001);
            let (int_mask, ext_mask) = if self.running { (ON_START_INT_RST, ON_START_EXT_RST) } else { (ON_STOP_INT_RST, ON_STOP_EXT_RST) };
            if self.reset_on_start_stop & int_mask != 0 {
                let c = io.inputs[i::BPM].is_connected();
                self.reset_clocked(io, false, c);
            }
            if self.reset_on_start_stop & ext_mask != 0 {
                self.reset_pulse.trigger(0.001);
                self.reset_light = 1.0;
            }
        } else {
            self.cant_run_warning = (0.7 * self.sample_rate / DISPLAY_SKIPS as f64) as i64;
        }
    }
}

#[inline]
pub(super) fn pow2f(x: f32) -> f32 {
    libm::pow(2.0, x as f64) as f32
}

pub(super) fn warning_flash(count: i64, init: i64) -> bool {
    !((count > (init * 2 / 4) && count < (init * 3 / 4)) || (count < (init / 4)))
}

impl RackModule for Clocked {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(i::RESET, o::RESET), (i::RUN, o::RUN), (i::BPM, o::BPM)]
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        self.sample_rate = sr as f64;
        // Upstream resets here (reading params, with cables not yet considered): done at the
        // start of the next process() where params are available.
        self.rate_reset = true;
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.reset_options();
        let c = io.inputs[i::BPM].is_connected();
        self.reset_clocked(io, true, c);
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if self.rate_reset {
            self.rate_reset = false;
            self.reset_clocked(io, false, false);
        }
        if self.scheduled_reset {
            let c = io.inputs[i::BPM].is_connected();
            self.reset_clocked(io, false, c);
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
            self.reset_clocked(io, false, bpm_connected);
        }

        if (self.refresh & INPUTS_MASK) == 0 {
            self.update_pulse_swing_delay(io);
            for k in 0..4 {
                if self.buffered_ratio_knobs[k] != io.params[p::RATIO + k] {
                    self.buffered_ratio_knobs[k] = io.params[p::RATIO + k];
                    if k > 0 {
                        self.sync_ratios[k] = true;
                    }
                }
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
            let bpm_v = io.inputs[i::BPM].voltage(0);
            let trig = self.bpm_detect_trigger.process(bpm_v);
            if self.bpm_detection_mode {
                if trig {
                    if !self.running {
                        self.running = true;
                        self.run_pulse.trigger(0.001);
                        self.reset_clocked(io, false, true);
                        if self.reset_on_start_stop & ON_START_EXT_RST != 0 {
                            self.reset_pulse.trigger(0.001);
                            self.reset_light = 1.0;
                        }
                    }
                    if self.running {
                        self.ext_pulse_number += 1;
                        if self.ext_pulse_number >= self.ppqn * 2 {
                            self.ext_pulse_number = 0;
                        }
                        if self.ext_pulse_number == 0 {
                            self.ext_interval_time = 0.0;
                        } else {
                            let n = self.ext_pulse_number as f64;
                            let time_left = self.ext_interval_time * (self.ppqn * 2 - self.ext_pulse_number) as f64 / n;
                            self.new_master_length =
                                ((self.clk[0].step + time_left) as f32).clamp(MASTER_LENGTH_MIN / 1.5, MASTER_LENGTH_MAX * 1.5);
                            self.timeout_time = self.ext_interval_time * ((1.0 + n) / n) + 0.1;
                        }
                    }
                }
                if self.running {
                    self.ext_interval_time += self.sample_time;
                    if self.ext_interval_time > self.timeout_time {
                        self.running = false;
                        self.run_pulse.trigger(0.001);
                        if self.reset_on_start_stop & ON_STOP_INT_RST != 0 {
                            self.reset_clocked(io, false, true);
                        }
                        if self.reset_on_start_stop & ON_STOP_EXT_RST != 0 {
                            self.reset_pulse.trigger(0.001);
                            self.reset_light = 1.0;
                        }
                    }
                }
            } else {
                let cv = bpm_v * self.bpm_input_scale + self.bpm_input_offset;
                self.new_master_length = (1.0 / pow2f(cv)).clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
                if self.ext_interval_time != 0.0 {
                    self.ext_interval_time += self.sample_time;
                }
                if trig {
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
            self.new_master_length = (120.0 / self.buffered_ratio_knobs[0]).clamp(MASTER_LENGTH_MIN, MASTER_LENGTH_MAX);
        }
        if self.new_master_length != self.master_length {
            let f = self.new_master_length as f64 / self.master_length as f64;
            for c in self.clk.iter_mut() {
                c.apply_new_length(f);
            }
            self.master_length = self.new_master_length;
        }

        if self.running {
            let rh = self.reset_clock_outputs_high;
            if self.clk[0].is_reset() {
                for k in 1..4 {
                    if self.sync_ratios[k] {
                        self.clk[k].reset(0.0);
                        self.ratios_doubled[k] = self.ratio_doubled(k);
                        self.sync_ratios[k] = false;
                    }
                }
                let ml = self.master_length as f64;
                let st = self.sample_time;
                self.clk[0].setup(ml, 1, st);
                self.clk[0].start();
            }
            self.clk_outputs[0] = if self.clk[0].is_high(self.swing_amount[0], self.pulse_width[0], rh) != 0 { 10.0 } else { 0.0 };
            for k in 1..4 {
                if self.clk[k].is_reset() {
                    let mut rd = self.ratios_doubled[k];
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
                let h = self.clk[k].is_high(self.swing_amount[k], self.pulse_width[k], rh);
                self.delay[k - 1].write(h);
                self.clk_outputs[k] = if self.delay[k - 1].read(self.delay_samples[k]) { 10.0 } else { 0.0 };
            }
            self.clk[0].step_clock(false);
            let master_reset = self.clk[0].is_reset();
            for k in 1..4 {
                self.clk[k].step_clock(master_reset);
            }
        }

        for k in 0..4 {
            io.outputs[k].set_voltage(self.clk_outputs[k], 0);
        }
        let st = self.sample_time as f32;
        io.outputs[o::RESET].set_voltage(if self.reset_pulse.process(st) { 10.0 } else { 0.0 }, 0);
        io.outputs[o::RUN].set_voltage(if self.run_pulse.process(st) { 10.0 } else { 0.0 }, 0);
        let bpm_out = if bpm_connected && !self.force_cv_on_bpm_out {
            io.inputs[i::BPM].voltage(0)
        } else {
            libm::log2((1.0 / self.master_length) as f64) as f32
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
            for k in 1..4 {
                io.lights[l::CLK + k] = if self.sync_ratios[k] && self.running { 1.0 } else { 0.0 };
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
            "displayDelayNoteMode": self.display_delay_note_mode,
            "bpmDetectionMode": self.bpm_detection_mode,
            "resetOnStartStop": self.reset_on_start_stop,
            "ppqn": self.ppqn,
            "resetClockOutputsHigh": self.reset_clock_outputs_high,
            "momentaryRunInput": self.momentary_run_input,
            "forceCvOnBpmOut": self.force_cv_on_bpm_out,
            "bpmInputScale": self.bpm_input_scale,
            "bpmInputOffset": self.bpm_input_offset,
            "clockMaster": self.clock_master,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let b = |k: &str| j.get(k).map(|v| v.as_bool() == Some(true));
        let n = |k: &str| j.get(k).and_then(|v| v.as_f64());
        if let Some(v) = j.get("panelTheme").and_then(|v| v.as_i64()) {
            self.panel_theme = v;
        }
        if let Some(v) = n("panelContrast") {
            self.panel_contrast = v;
        }
        if let Some(v) = b("running") {
            self.running = v;
        }
        if let Some(v) = b("displayDelayNoteMode") {
            self.display_delay_note_mode = v;
        }
        if let Some(v) = b("bpmDetectionMode") {
            self.bpm_detection_mode = v;
        }
        if let Some(v) = j.get("resetOnStartStop").and_then(|v| v.as_i64()) {
            self.reset_on_start_stop = v as u32;
        } else {
            let mut restart = 0i64;
            if let Some(v) = j.get("restartOnStopStartRun").and_then(|v| v.as_i64()) {
                restart = v;
            } else if let Some(v) = b("emitResetOnStopRun") {
                restart = if v { 1 } else { 0 };
            }
            let send = b("sendResetOnRestart").unwrap_or(restart == 1);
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
        if let Some(v) = j.get("ppqn").and_then(|v| v.as_i64()) {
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
        if let Some(v) = n("bpmInputScale") {
            self.bpm_input_scale = v as f32;
        }
        if let Some(v) = n("bpmInputOffset") {
            self.bpm_input_offset = v as f32;
        }
        self.editing_bpm_mode = 0;
        self.scheduled_reset = true;
        self.clock_master = b("clockMaster").unwrap_or(false);
    }
}
