// SPDX-License-Identifier: GPL-3.0-or-later
//! Core sample & hold and switching: ports of VCV Fundamental `RandomValues`, `SHASR` and
//! `SequentialSwitch` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::dsp::{rescale, BooleanTrigger, ClockDivider, Random, SchmittTrigger, SchmittTriggerLane, SlewLimiter};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

#[cfg(feature = "std")]
fn jf32(j: &serde_json::Value, k: &str) -> Option<f32> {
    j.get(k).and_then(|v| v.as_f64()).map(|v| v as f32)
}

// ---------------------------------------------------------------- RandomValues
pub static RANDOM_VALUES_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.randomvalues",
    name: "Core Random Values",
    family: "Core",
    description: "Seven fresh random voltages on every trigger or push",
    tags: &["random", "sample and hold", "poly"],
    hp: 3,
    params: &[ParamSpec::button("Push")],
    inputs: &["Trigger"],
    outputs: &["Random 1", "Random 2", "Random 3", "Random 4", "Random 5", "Random 6", "Random 7"],
    lights: 1,
    origin: Origin { model: "RandomValues", ..FUNDAMENTAL },
};

pub struct RandomValues {
    push: BooleanTrigger,
    triggers: [SchmittTriggerLane; 16],
    pub values: [[f32; 16]; 7],
    pub random_gain: f32,
    pub random_offset: f32,
    rng: Random,
}

impl Default for RandomValues {
    fn default() -> Self {
        let mut m = RandomValues {
            push: BooleanTrigger::default(),
            triggers: [SchmittTriggerLane::default(); 16],
            values: [[0.0; 16]; 7],
            random_gain: 10.0,
            random_offset: 0.0,
            rng: Random::default(),
        };
        for c in 0..16 {
            m.randomize(c);
        }
        m
    }
}

impl RandomValues {
    fn randomize(&mut self, c: usize) {
        for i in 0..7 {
            self.values[i][c] = self.rng.uniform() * self.random_gain + self.random_offset;
        }
    }
}

impl RackModule for RandomValues {
    fn spec(&self) -> &'static ModuleSpec {
        &RANDOM_VALUES_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.random_gain = 10.0;
        self.random_offset = 0.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(1);
        let pushed = self.push.process(io.params[0] != 0.0);
        let mut light = false;
        for g in 0..channels.div_ceil(4) {
            let mut mask = 0u8;
            for l in 0..4 {
                let c = 4 * g + l;
                if self.triggers[c].process_th(io.inputs[0].voltages[c], 0.1, 1.0) {
                    mask |= 1 << l;
                }
            }
            if pushed || mask != 0 {
                light = true;
                for l in 0..4.min(channels - 4 * g) {
                    if pushed || mask & (1 << l) != 0 {
                        self.randomize(4 * g + l);
                    }
                }
            }
        }
        for i in 0..7 {
            io.outputs[i].set_channels(channels);
            let n = io.outputs[i].channels();
            io.outputs[i].voltages[..n].copy_from_slice(&self.values[i][..n]);
        }
        io.set_smooth_light(0, light as u8 as f32, args.sample_time);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(rows) = j.get("values").and_then(|v| v.as_array()) {
            for (i, row) in rows.iter().take(7).enumerate() {
                if let Some(row) = row.as_array() {
                    for (c, v) in row.iter().take(16).enumerate() {
                        if let Some(v) = v.as_f64() {
                            self.values[i][c] = v as f32;
                        }
                    }
                }
            }
        }
        if let Some(v) = jf32(j, "randomGain") {
            self.random_gain = v;
        }
        if let Some(v) = jf32(j, "randomOffset") {
            self.random_offset = v;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let values: alloc::vec::Vec<alloc::vec::Vec<f32>> = self.values.iter().map(|r| r.to_vec()).collect();
        Some(serde_json::json!({ "values": values, "randomGain": self.random_gain, "randomOffset": self.random_offset }))
    }
}

// ---------------------------------------------------------------- SHASR
pub static SHASR_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.shasr",
    name: "Core S&H Shift",
    family: "Core",
    description: "Eight sample & holds that cascade into an analog shift register",
    tags: &["sample and hold", "shift register", "random"],
    hp: 8,
    params: &[
        ParamSpec::switch("Randomize", 0.0, 1.0, 0.0, &[]),
        ParamSpec::button("Push"),
        ParamSpec::button("Clear"),
    ],
    inputs: &[
        "Sample 1", "Sample 2", "Sample 3", "Sample 4", "Sample 5", "Sample 6", "Sample 7", "Sample 8",
        "Trigger 1", "Trigger 2", "Trigger 3", "Trigger 4", "Trigger 5", "Trigger 6", "Trigger 7", "Trigger 8",
    ],
    outputs: &["Sample 1", "Sample 2", "Sample 3", "Sample 4", "Sample 5", "Sample 6", "Sample 7", "Sample 8"],
    lights: 3,
    origin: Origin { model: "SHASR", ..FUNDAMENTAL },
};

pub struct Shasr {
    push: BooleanTrigger,
    clear: BooleanTrigger,
    triggers: [SchmittTrigger; 8],
    pub values: [f32; 8],
    pub random_gain: f32,
    pub random_offset: f32,
    rng: Random,
}

impl Default for Shasr {
    fn default() -> Self {
        Shasr {
            push: BooleanTrigger::default(),
            clear: BooleanTrigger::default(),
            triggers: [SchmittTrigger::default(); 8],
            values: [0.0; 8],
            random_gain: 10.0,
            random_offset: 0.0,
            rng: Random::default(),
        }
    }
}

impl RackModule for Shasr {
    fn spec(&self) -> &'static ModuleSpec {
        &SHASR_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.values = [0.0; 8];
        self.random_gain = 10.0;
        self.random_offset = 0.0;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let randomize = io.params[0] != 0.0;
        let push = self.push.process(io.params[1] != 0.0);
        let clear = self.clear.process(io.params[2] != 0.0);
        let mut last_trig = false;
        let mut last_value = 0.0;
        for i in 0..8 {
            if io.inputs[8 + i].is_connected() {
                last_trig = self.triggers[i].process_th(io.inputs[8 + i].voltages[0], 0.1, 1.0);
            }
            if i == 0 && push {
                last_trig = true;
            }
            let mut sample = 0.0;
            if last_trig {
                if i == 0 {
                    if randomize {
                        sample = self.rng.uniform() * self.random_gain + self.random_offset;
                    }
                } else {
                    sample = last_value;
                }
            }
            last_value = self.values[i];
            if last_trig {
                self.values[i] = io.inputs[i].normal_voltage(sample, 0);
            }
            if clear {
                self.values[i] = 0.0;
            }
            io.outputs[i].voltages[0] = self.values[i];
        }
        io.lights[0] = randomize as u8 as f32;
        io.set_smooth_light(1, push as u8 as f32 * 2.0, args.sample_time);
        io.set_smooth_light(2, clear as u8 as f32 * 2.0, args.sample_time);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(a) = j.get("values").and_then(|v| v.as_array()) {
            for (i, v) in a.iter().take(8).enumerate() {
                if let Some(v) = v.as_f64() {
                    self.values[i] = v as f32;
                }
            }
        }
        if let Some(v) = jf32(j, "randomGain") {
            self.random_gain = v;
        }
        if let Some(v) = jf32(j, "randomOffset") {
            self.random_offset = v;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "values": self.values.to_vec(), "randomGain": self.random_gain, "randomOffset": self.random_offset }))
    }
}

// ---------------------------------------------------------------- SequentialSwitch
pub static SWITCH_1TO4_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.switch1to4",
    name: "Core Step Switch 1→4",
    family: "Core",
    description: "Routes one input to 2-4 outputs in turn on each clock, with optional declick",
    tags: &["switch", "sequencer", "poly"],
    hp: 3,
    params: &[ParamSpec::switch("Steps", 0.0, 2.0, 2.0, &["2", "3", "4"])],
    inputs: &["Clock", "Reset", "Main"],
    outputs: &["Channel 1", "Channel 2", "Channel 3", "Channel 4"],
    lights: 8,
    origin: Origin { model: "SequentialSwitch1", ..FUNDAMENTAL },
};

pub static SWITCH_4TO1_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.switch4to1",
    name: "Core Step Switch 4→1",
    family: "Core",
    description: "Picks one of 2-4 inputs in turn on each clock, with optional declick",
    tags: &["switch", "sequencer", "poly"],
    hp: 3,
    params: &[ParamSpec::switch("Steps", 0.0, 2.0, 2.0, &["2", "3", "4"])],
    inputs: &["Clock", "Reset", "Channel 1", "Channel 2", "Channel 3", "Channel 4"],
    outputs: &["Main"],
    lights: 8,
    origin: Origin { model: "SequentialSwitch2", ..FUNDAMENTAL },
};

pub struct SequentialSwitch<const INPUTS: usize, const OUTPUTS: usize> {
    clock: SchmittTrigger,
    reset: SchmittTrigger,
    pub index: usize,
    light_div: ClockDivider,
    click: [SlewLimiter; 4],
    /// Short crossfades instead of hard switching.
    pub declick: bool,
}

pub type Switch1To4 = SequentialSwitch<1, 4>;
pub type Switch4To1 = SequentialSwitch<4, 1>;

impl<const I: usize, const O: usize> Default for SequentialSwitch<I, O> {
    fn default() -> Self {
        SequentialSwitch {
            clock: SchmittTrigger::default(),
            reset: SchmittTrigger::default(),
            index: 0,
            light_div: ClockDivider::new(512),
            click: [SlewLimiter { out: 0.0, rise: 400.0, fall: 400.0 }; 4],
            declick: false,
        }
    }
}

impl<const I: usize, const O: usize> RackModule for SequentialSwitch<I, O> {
    fn spec(&self) -> &'static ModuleSpec {
        if I == 1 {
            &SWITCH_1TO4_SPEC
        } else {
            &SWITCH_4TO1_SPEC
        }
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.declick = false;
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let length = 2 + io.params[0] as i32 as usize;
        if self.clock.process(rescale(io.inputs[0].voltages[0], 0.1, 2.0, 0.0, 1.0)) {
            self.index += 1;
        }
        if self.reset.process(rescale(io.inputs[1].voltages[0], 0.1, 2.0, 0.0, 1.0)) {
            self.index = 0;
        }
        if self.index >= length {
            self.index = 0;
        }
        let mut channels = 1;
        for i in 0..I {
            channels = channels.max(io.inputs[2 + i].channels());
        }
        if I == 1 {
            let input = io.inputs[2].voltages;
            for i in 0..O {
                let out = &mut io.outputs[i];
                out.set_channels(channels);
                let n = out.channels();
                if self.declick {
                    let gain = self.click[i].process(args.sample_time, (i == self.index) as u8 as f32);
                    if gain != 0.0 {
                        for c in 0..channels.div_ceil(4) * 4 {
                            out.voltages[c] = input[c] * gain;
                        }
                    } else {
                        out.voltages[..n].fill(0.0);
                    }
                } else if i == self.index {
                    out.voltages[..n].copy_from_slice(&input[..n]);
                } else {
                    out.voltages[..n].fill(0.0);
                }
            }
        } else {
            io.outputs[0].set_channels(channels);
            if self.declick {
                let mut out = [0.0f32; 16];
                for i in 0..I {
                    let gain = self.click[i].process(args.sample_time, (i == self.index) as u8 as f32);
                    if gain != 0.0 {
                        for c in 0..channels.div_ceil(4) * 4 {
                            out[c] += io.inputs[2 + i].poly_voltage(c) * gain;
                        }
                    }
                }
                let lanes = channels.div_ceil(4) * 4;
                io.outputs[0].voltages[..lanes].copy_from_slice(&out[..lanes]);
            } else {
                let n = io.outputs[0].channels();
                let src = io.inputs[2 + self.index].voltages;
                io.outputs[0].voltages[..n].copy_from_slice(&src[..n]);
            }
        }
        if self.light_div.process() {
            for i in 0..4 {
                io.lights[2 * i] = (self.index == i) as u8 as f32;
                io.lights[2 * i + 1] = (i >= length) as u8 as f32;
            }
        }
    }
    fn after_from_json(&mut self, io: &mut ModuleIo, rack_version: &str) {
        // Before 2.0 the steps switch ran the other way.
        if !rack_version.is_empty() && super::random::major_version(rack_version) < 2 {
            io.params[0] = 2.0 - io.params[0];
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // Patches from before the option existed were declicked.
        self.declick = j.get("declick").map(|v| v.as_bool() == Some(true)).unwrap_or(true);
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "declick": self.declick }))
    }
}
