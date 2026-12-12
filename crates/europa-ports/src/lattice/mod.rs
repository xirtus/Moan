// SPDX-License-Identifier: GPL-3.0-or-later
//! **Lattice** family: ports of JW-Modules by Jeremy Wentworth (BSD-3-Clause,
//! Copyright (c) 2017). Panels and names are our own.

pub mod gridseq;
pub mod scope;

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "JW-Modules", model, license: "BSD-3-Clause", copyright: "Copyright (c) 2017, Jeremy Wentworth" }
}

/// JW `QuantizeUtils` scales (index = scale enum; NONE = 17 passes through).
pub const SCALES: [&[i32]; 18] = [
    &[0, 2, 3, 5, 7, 8, 10, 12],
    &[0, 3, 5, 6, 7, 10, 12],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    &[0, 2, 3, 5, 7, 8, 10, 12],
    &[0, 2, 3, 5, 7, 9, 10, 12],
    &[0, 2, 3, 5, 7, 8, 11, 12],
    &[0, 1, 1, 4, 5, 8, 10, 12],
    &[0, 1, 3, 5, 6, 8, 10, 12],
    &[0, 2, 4, 6, 7, 9, 11, 12],
    &[0, 2, 4, 5, 7, 9, 11, 12],
    &[0, 2, 3, 5, 7, 8, 9, 10, 11, 12],
    &[0, 2, 3, 5, 7, 8, 10, 12],
    &[0, 2, 4, 5, 7, 9, 10, 12],
    &[0, 2, 3, 5, 7, 8, 10, 12],
    &[0, 2, 4, 7, 9, 12],
    &[0, 1, 3, 5, 7, 8, 10, 12],
    &[0, 1, 3, 5, 7, 10, 11, 12],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
];
pub const SCALE_NAMES: [&str; 18] = [
    "Aeolian", "Blues", "Chromatic", "Diatonic minor", "Dorian", "Harmonic minor", "Indian", "Locrian", "Lydian",
    "Major", "Melodic minor", "Minor", "Mixolydian", "Natural minor", "Pentatonic", "Phrygian", "Turkish", "None",
];
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const NONE: i32 = 17;

/// `QuantizeUtils::closestVoltageInScale` (noneIsChromatic = false).
pub fn closest_voltage_in_scale(volts: f32, root: i32, scale: i32) -> f32 {
    if scale == NONE {
        return volts;
    }
    let arr = SCALES[scale.clamp(0, 17) as usize];
    let mut closest_val = 10.0f32;
    let mut closest_dist = 10.0f32;
    let oct = libm::floorf(volts) as i32;
    let minus = volts - oct as f32;
    for &n in arr {
        let note = (n as f64 / 12.0) as f32;
        let d = libm::fabsf(minus - note);
        if d < closest_dist {
            closest_val = note;
            closest_dist = d;
        }
    }
    (oct as f64 + root as f64 / 12.0 + closest_val as f64) as f32
}
