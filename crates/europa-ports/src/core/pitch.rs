// SPDX-License-Identifier: GPL-3.0-or-later
//! Core pitch tools: ports of VCV Fundamental `Quantizer` and `Octave` 2.6
//! (GPL-3.0-or-later, (c) 2016-2023 VCV).

use crate::dsp::euc_mod;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

/// Rack `math::eucDiv` for ints.
#[inline]
pub fn euc_div(a: i32, b: i32) -> i32 {
    let d = a / b;
    let m = a % b;
    if m < 0 {
        d - 1
    } else {
        d
    }
}

// ---------------------------------------------------------------- Quantizer
pub static QUANTIZER_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.quantizer",
    name: "Core Quantizer",
    family: "Core",
    description: "Snaps 1 V/oct pitch to the notes you light up on its keyboard",
    tags: &["quantizer", "pitch", "poly"],
    hp: 4,
    params: &[ParamSpec::knob("Pre-offset", -1.0, 1.0, 0.0).unit(" semitones", 0.0, 12.0, 0.0)],
    inputs: &["1V/octave pitch"],
    outputs: &["Pitch"],
    lights: 0,
    origin: Origin { model: "Quantizer", ..FUNDAMENTAL },
};

pub struct Quantizer {
    /// Allowed notes, C = 0.
    pub enabled_notes: [bool; 12],
    ranges: [i32; 24],
    /// Notes currently being output (keyboard display).
    pub playing_notes: [bool; 12],
}

impl Default for Quantizer {
    fn default() -> Self {
        let mut q = Quantizer { enabled_notes: [true; 12], ranges: [0; 24], playing_notes: [false; 12] };
        q.update_ranges();
        q
    }
}

impl Quantizer {
    /// Call after changing `enabled_notes`.
    pub fn update_ranges(&mut self) {
        let any = self.enabled_notes.iter().any(|&e| e);
        for i in 0..24 {
            let mut closest_note = 0;
            let mut closest_dist = i32::MAX;
            for note in -12..=24 {
                let dist = ((i as i32 + 1) / 2 - note).abs();
                if any && !self.enabled_notes[euc_mod(note, 12) as usize] {
                    continue;
                }
                if dist < closest_dist {
                    closest_note = note;
                    closest_dist = dist;
                } else {
                    break;
                }
            }
            self.ranges[i] = closest_note;
        }
    }
    /// Transpose the scale by `delta` semitones.
    pub fn rotate_notes(&mut self, delta: i32) {
        let d = euc_mod(-delta, 12) as usize;
        self.enabled_notes.rotate_left(d);
        self.update_ranges();
    }
}

impl RackModule for Quantizer {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &QUANTIZER_SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.enabled_notes = [true; 12];
        self.update_ranges();
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let mut playing = [false; 12];
        let channels = io.inputs[0].channels().max(1);
        let offset = io.params[0];
        for c in 0..channels {
            let pitch = io.inputs[0].voltages[c] + offset;
            let mut range = libm::floorf(pitch * 24.0) as i32;
            let octave = euc_div(range, 24);
            range -= octave * 24;
            let note = self.ranges[range as usize] + octave * 12;
            playing[euc_mod(note, 12) as usize] = true;
            io.outputs[0].voltages[c] = note as f32 / 12.0;
        }
        io.outputs[0].set_channels(channels);
        self.playing_notes = playing;
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(a) = j.get("enabledNotes").and_then(|v| v.as_array()) {
            for (i, v) in a.iter().take(12).enumerate() {
                self.enabled_notes[i] = v.as_bool().unwrap_or(false);
            }
        }
        self.update_ranges();
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "enabledNotes": self.enabled_notes.to_vec() }))
    }
}

// ---------------------------------------------------------------- Octave
pub static OCTAVE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.octave",
    name: "Core Octave",
    family: "Core",
    description: "Shifts pitch by whole octaves, by hand or by CV",
    tags: &["pitch", "utility", "poly"],
    hp: 3,
    params: &[ParamSpec::knob("Shift", -4.0, 4.0, 0.0).unit(" oct", 0.0, 1.0, 0.0).snapped()],
    inputs: &["1V/octave pitch", "Octave shift CV"],
    outputs: &["1V/octave pitch"],
    lights: 0,
    origin: Origin { model: "Octave", ..FUNDAMENTAL },
};

#[derive(Default)]
pub struct Octave {
    pub last_octave: i32,
}

impl RackModule for Octave {
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }
    fn spec(&self) -> &'static ModuleSpec {
        &OCTAVE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(1);
        let octave_p = libm::roundf(io.params[0]) as i32;
        for c in 0..channels {
            let octave = (octave_p as f32 + libm::roundf(io.inputs[1].poly_voltage(c))) as i32;
            io.outputs[0].voltages[c] = io.inputs[0].voltages[c] + octave as f32;
            if c == 0 {
                self.last_octave = octave;
            }
        }
        io.outputs[0].set_channels(channels);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(o) = j.get("octave").and_then(|v| v.as_i64()) {
            io.params[0] = o as f32;
        }
    }
}
