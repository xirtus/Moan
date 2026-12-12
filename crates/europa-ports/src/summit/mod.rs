// SPDX-License-Identifier: GPL-3.0-or-later
//! **Summit** family: ports of GrandeModular by David Grande (GPL-3.0-or-later).
//! Panels and names are our own.

use crate::dsp::{exp2_taylor5, simdmath};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "GrandeModular", model, license: "GPL-3.0-or-later", copyright: "Copyright (C) David Grande" }
}

pub static TRIPLE_LFO_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.summit.triple_lfo",
    name: "Summit Triple LFO",
    family: "Summit",
    description: "Three sine LFOs from 1/256 Hz to 1 kHz with exponential FM; polyphonic by FM input",
    tags: &["lfo", "polyphonic"],
    hp: 4,
    params: &[
        ParamSpec::knob("Frequency A", -8.0, 10.0, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Frequency B", -8.0, 10.0, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Frequency C", -8.0, 10.0, 1.0).unit(" Hz", 2.0, 1.0, 0.0),
        ParamSpec::knob("Frequency modulation A", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Frequency modulation B", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Frequency modulation C", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
    ],
    inputs: &["Frequency modulation A", "Frequency modulation B", "Frequency modulation C"],
    outputs: &["Sine A", "Sine B", "Sine C"],
    lights: 0,
    origin: Origin { model: "LFO3", ..origin("") },
};

pub struct TripleLfo {
    phase: [[f32; 16]; 3],
}

impl Default for TripleLfo {
    fn default() -> Self {
        TripleLfo { phase: [[0.0; 16]; 3] }
    }
}

impl RackModule for TripleLfo {
    fn spec(&self) -> &'static ModuleSpec {
        &TRIPLE_LFO_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let two_pi = (2.0 * core::f64::consts::PI) as f32;
        for k in 0..3 {
            let freq_p = io.params[k];
            let fm_p = io.params[3 + k];
            let channels = io.inputs[k].channels().max(1);
            let connected = io.outputs[k].is_connected();
            let blocks = (channels + 3) / 4 * 4;
            for c in 0..blocks {
                let pitch = (freq_p + io.inputs[k].voltages[c] * fm_p).min(10.0);
                let freq = exp2_taylor5(pitch + 30.0) / 1073741824.0;
                let dp = (freq * args.sample_time).min(0.5);
                let mut ph = self.phase[k][c] + dp;
                if ph >= 1.0 {
                    ph -= 1.0;
                }
                self.phase[k][c] = ph;
                if connected {
                    io.outputs[k].voltages[c] = 5.0 * simdmath::sin(two_pi * ph);
                }
            }
            io.outputs[k].set_channels(channels);
        }
    }
}

pub static MERGE8_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.summit.merge8",
    name: "Summit Merge 8",
    family: "Summit",
    description: "Merges eight mono inputs into one polyphonic cable (automatic or fixed channel count)",
    tags: &["polyphonic", "utility"],
    hp: 3,
    params: &[],
    inputs: &["Channel 1", "Channel 2", "Channel 3", "Channel 4", "Channel 5", "Channel 6", "Channel 7", "Channel 8"],
    outputs: &["Polyphonic"],
    lights: 0,
    origin: Origin { model: "Merge8", ..origin("") },
};

pub struct Merge8 {
    /// Fixed channel count, or -1 for automatic (menu option).
    pub channels: i32,
}

impl Default for Merge8 {
    fn default() -> Self {
        Merge8 { channels: -1 }
    }
}

impl RackModule for Merge8 {
    fn spec(&self) -> &'static ModuleSpec {
        &MERGE8_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.channels = -1;
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "channels_merge": self.channels }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("channels_merge") {
            // Out-of-range counts (not settable from the menu) are clamped.
            self.channels = (v.as_i64().unwrap_or(0) as i32).clamp(-1, 16);
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut last = -1i32;
        for c in 0..8 {
            let mut v = 0.0;
            if io.inputs[c].is_connected() {
                last = c as i32;
                v = io.inputs[c].voltage(0);
            }
            io.outputs[0].set_voltage(v, c);
        }
        // Upstream writes the channel count directly (0 when nothing is patched).
        let n = if self.channels >= 0 { self.channels } else { last + 1 };
        io.outputs[0].channels = n as u8;
    }
}
