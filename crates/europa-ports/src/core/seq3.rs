// SPDX-License-Identifier: GPL-3.0-or-later
//! Core SEQ-3: port of VCV Fundamental `SEQ3` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Eight-step, three-row CV sequencer with gate toggles, internal tempo or external clock,
//! run/reset, and per-step outputs.

use crate::dsp::{euc_mod, exp2_taylor5, BooleanTrigger, PulseGenerator, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

mod id {
    pub const TEMPO: usize = 0;
    pub const RUN: usize = 1;
    pub const RESET: usize = 2;
    pub const TRIG: usize = 3;
    pub const CV: usize = 4;
    pub const GATE: usize = 28;
    pub const TEMPO_CV: usize = 36;
    pub const STEPS_CV: usize = 37;
    pub const CLOCK: usize = 38;
    pub const IN_TEMPO: usize = 0;
    pub const IN_CLOCK: usize = 1;
    pub const IN_RESET: usize = 2;
    pub const IN_STEPS: usize = 3;
    pub const IN_RUN: usize = 4;
    pub const OUT_TRIG: usize = 0;
    pub const OUT_CV: usize = 1;
    pub const OUT_STEP: usize = 4;
    pub const OUT_STEPS: usize = 12;
    pub const OUT_CLOCK: usize = 13;
    pub const OUT_RUN: usize = 14;
    pub const OUT_RESET: usize = 15;
    pub const L_CLOCK: usize = 0;
    pub const L_RUN: usize = 1;
    pub const L_RESET: usize = 2;
    pub const L_GATE: usize = 3;
    pub const L_STEP: usize = 11;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.seq3",
    name: "Core SEQ-3",
    family: "Core",
    description: "Eight-step sequencer with three CV rows, gate toggles and clock/run/reset I/O",
    tags: &["sequencer", "clock"],
    hp: 22,
    params: &[
        ParamSpec::knob("Tempo", -2.0, 4.0, 1.0).unit(" bpm", 2.0, 60.0, 0.0),
        ParamSpec::button("Run"),
        ParamSpec::button("Reset"),
        ParamSpec::knob("Steps", 1.0, 8.0, 8.0).snapped(),
        ParamSpec::knob("CV 1 step 1", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 2", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 3", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 4", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 5", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 6", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 7", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 1 step 8", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 1", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 2", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 3", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 4", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 5", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 6", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 7", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 2 step 8", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 1", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 2", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 3", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 4", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 5", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 6", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 7", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::knob("CV 3 step 8", -10.0, 10.0, 0.0).unit(" V", 0.0, 1.0, 0.0),
        ParamSpec::button("Step 1 trigger"),
        ParamSpec::button("Step 2 trigger"),
        ParamSpec::button("Step 3 trigger"),
        ParamSpec::button("Step 4 trigger"),
        ParamSpec::button("Step 5 trigger"),
        ParamSpec::button("Step 6 trigger"),
        ParamSpec::button("Step 7 trigger"),
        ParamSpec::button("Step 8 trigger"),
        ParamSpec::knob("Tempo CV", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Steps CV", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::button("Clock"),
    ],
    inputs: &["Tempo", "Clock", "Reset", "Steps", "Run"],
    outputs: &[
        "Trigger", "CV 1", "CV 2", "CV 3",
        "Step 1", "Step 2", "Step 3", "Step 4", "Step 5", "Step 6", "Step 7", "Step 8",
        "Steps", "Clock", "Run", "Reset",
    ],
    lights: 3 + 8 + 16,
    origin: Origin { model: "SEQ3", ..FUNDAMENTAL },
};

pub struct Seq3 {
    pub running: bool,
    /// Pass the incoming clock through instead of 1 ms pulses (old patches).
    pub clock_passthrough: bool,
    clock_button: BooleanTrigger,
    run_button: BooleanTrigger,
    reset_button: BooleanTrigger,
    gate_buttons: [BooleanTrigger; 8],
    clock_trigger: SchmittTrigger,
    run_trigger: SchmittTrigger,
    reset_trigger: SchmittTrigger,
    run_pulse: PulseGenerator,
    clock_pulse: PulseGenerator,
    reset_pulse: PulseGenerator,
    phase: f32,
    /// Current step, 0..=7.
    pub index: usize,
    pub gates: [bool; 8],
}

impl Default for Seq3 {
    fn default() -> Self {
        Seq3 {
            running: true,
            clock_passthrough: false,
            clock_button: BooleanTrigger::default(),
            run_button: BooleanTrigger::default(),
            reset_button: BooleanTrigger::default(),
            gate_buttons: [BooleanTrigger::default(); 8],
            clock_trigger: SchmittTrigger::default(),
            run_trigger: SchmittTrigger::default(),
            reset_trigger: SchmittTrigger::default(),
            run_pulse: PulseGenerator::default(),
            clock_pulse: PulseGenerator::default(),
            reset_pulse: PulseGenerator::default(),
            phase: 0.0,
            index: 0,
            gates: [true; 8],
        }
    }
}

impl Seq3 {
    /// Shift every step (CVs and gates) by `delta`.
    pub fn rotate_states(&mut self, io: &mut ModuleIo, delta: i32) {
        for j in 0..3 {
            let cvs: [f32; 8] = core::array::from_fn(|i| io.params[id::CV + 8 * j + i]);
            for i in 0..8 {
                let k = euc_mod(i as i32 + delta, 8) as usize;
                io.params[id::CV + 8 * j + k] = cvs[i];
            }
        }
        let g = self.gates;
        for i in 0..8 {
            self.gates[euc_mod(i as i32 + delta, 8) as usize] = g[i];
        }
    }
}

impl RackModule for Seq3 {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.clock_passthrough = false;
        self.gates = [true; 8];
        self.index = 0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let run_btn = self.run_button.process(io.params[id::RUN] != 0.0);
        let run_trig = self.run_trigger.process_th(io.inputs[id::IN_RUN].voltages[0], 0.1, 2.0);
        if run_btn || run_trig {
            self.running ^= true;
            self.run_pulse.trigger(1e-3);
        }
        let run_gate = self.run_pulse.process(args.sample_time);

        let old_index = self.index;
        let reset_btn = self.reset_button.process(io.params[id::RESET] != 0.0);
        let reset_trig = self.reset_trigger.process_th(io.inputs[id::IN_RESET].voltages[0], 0.1, 2.0);
        if reset_btn || reset_trig {
            self.reset_pulse.trigger(1e-3);
            self.index = 0;
            self.phase = 0.0;
        }
        let reset_gate = self.reset_pulse.process(args.sample_time);

        let mut clock = false;
        let mut clock_gate = false;
        if self.running {
            let clock_btn = self.clock_button.process(io.params[id::CLOCK] != 0.0);
            if io.inputs[id::IN_CLOCK].is_connected() {
                let t = self.clock_trigger.process_th(io.inputs[id::IN_CLOCK].voltages[0], 0.1, 2.0);
                if t && !reset_gate {
                    clock = true;
                }
                if clock_btn {
                    clock = true;
                }
                clock_gate = self.clock_trigger.is_high() || self.clock_button.is_high();
            } else {
                let pitch = io.params[id::TEMPO] + io.inputs[id::IN_TEMPO].voltages[0] * io.params[id::TEMPO_CV];
                self.phase += exp2_taylor5(pitch) * args.sample_time;
                if self.phase >= 1.0 && !reset_gate {
                    clock = true;
                    self.phase -= libm::truncf(self.phase);
                }
                if clock_btn {
                    clock = true;
                    self.phase = 0.0;
                }
                clock_gate = self.phase < 0.5;
            }
        }

        let steps = io.params[id::TRIG] + io.inputs[id::IN_STEPS].voltages[0] * io.params[id::STEPS_CV];
        let num_steps = libm::roundf(steps).clamp(1.0, 8.0) as usize;
        if clock {
            self.index += 1;
            if self.index >= num_steps {
                self.index = 0;
            }
        }
        if self.index != old_index {
            self.clock_pulse.trigger(1e-3);
        }
        if !self.clock_passthrough {
            clock_gate = self.clock_pulse.process(args.sample_time);
        }

        for i in 0..8 {
            if self.gate_buttons[i].process(io.params[id::GATE + i] != 0.0) {
                self.gates[i] ^= true;
            }
            io.lights[id::L_GATE + i] = self.gates[i] as u8 as f32;
        }
        for i in 0..8 {
            io.outputs[id::OUT_STEP + i].voltages[0] = if self.index == i { 10.0 } else { 0.0 };
            io.set_smooth_light(id::L_STEP + 2 * i, (self.index == i) as u8 as f32, args.sample_time);
            io.lights[id::L_STEP + 2 * i + 1] = (i >= num_steps) as u8 as f32;
        }
        for j in 0..3 {
            io.outputs[id::OUT_CV + j].voltages[0] = io.params[id::CV + 8 * j + self.index];
        }
        let g = |b: bool| if b { 10.0 } else { 0.0 };
        io.outputs[id::OUT_TRIG].voltages[0] = g(clock_gate && self.gates[self.index]);
        io.outputs[id::OUT_STEPS].voltages[0] = (num_steps as i32 - 1) as f32;
        io.outputs[id::OUT_CLOCK].voltages[0] = g(clock_gate);
        io.outputs[id::OUT_RUN].voltages[0] = g(run_gate);
        io.outputs[id::OUT_RESET].voltages[0] = g(reset_gate);
        io.set_smooth_light(id::L_CLOCK, clock_gate as u8 as f32, args.sample_time);
        io.lights[id::L_RUN] = self.running as u8 as f32;
        io.set_smooth_light(id::L_RESET, reset_gate as u8 as f32, args.sample_time);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(r) = j.get("running") {
            self.running = r.as_bool() == Some(true);
        }
        if let Some(g) = j.get("gates").and_then(|v| v.as_array()) {
            for (i, v) in g.iter().take(8).enumerate() {
                self.gates[i] = v.as_i64().unwrap_or(0) != 0;
            }
        }
        // Patches from before the option existed passed the clock through.
        self.clock_passthrough = match j.get("clockPassthrough") {
            Some(v) => v.as_bool() == Some(true),
            None => true,
        };
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "running": self.running,
            "gates": self.gates.iter().map(|&g| g as i32).collect::<alloc::vec::Vec<_>>(),
            "clockPassthrough": self.clock_passthrough,
        }))
    }
}
