// SPDX-License-Identifier: GPL-3.0-or-later
//! Aria Salvatrice's scale quantizer (`quantizer.hpp`, WTFPL, (C) Aria Salvatrice).

pub const NUM_SCALES: usize = 17;

pub const SCALE_NAMES: [&str; NUM_SCALES] = [
    "Chromatic", "Major", "Natural minor", "Melodic minor", "Harmonic minor", "Pentatonic major", "Pentatonic minor", "Whole tone",
    "Blues major", "Blues minor", "Dominant diminished", "Bebop major", "Bebop minor", "Double harmonic", "Eight tone Spanish",
    "Hirajōshi", "In sen",
];

pub const KEY_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const fn s(bits: [u8; 12]) -> [bool; 12] {
    let mut o = [false; 12];
    let mut i = 0;
    while i < 12 {
        o[i] = bits[i] != 0;
        i += 1;
    }
    o
}

const SCALES: [[bool; 12]; NUM_SCALES] = [
    s([1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
    s([1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1]),
    s([1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0]),
    s([1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1]),
    s([1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 0, 1]),
    s([1, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0]),
    s([1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 0]),
    s([1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0]),
    s([1, 0, 1, 1, 1, 0, 0, 1, 0, 1, 0, 0]),
    s([1, 0, 0, 1, 0, 1, 1, 1, 0, 0, 1, 0]),
    s([1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0]),
    s([1, 0, 1, 0, 1, 1, 0, 1, 1, 1, 0, 1]),
    s([1, 0, 1, 1, 1, 1, 0, 1, 0, 1, 1, 0]),
    s([1, 1, 0, 0, 1, 1, 0, 1, 1, 0, 0, 1]),
    s([1, 1, 0, 1, 1, 1, 1, 0, 1, 0, 1, 0]),
    s([1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0]),
    s([1, 1, 0, 0, 0, 1, 0, 1, 0, 0, 1, 0]),
];

pub fn valid_notes_in_scale(scale: i32) -> [bool; 12] {
    if (0..NUM_SCALES as i32).contains(&scale) {
        SCALES[scale as usize]
    } else {
        [false; 12]
    }
}

/// `validNotesInScaleKey`: the scale rotated up by `key` semitones.
pub fn valid_notes_in_scale_key(scale: i32, key: i32) -> [bool; 12] {
    let notes = valid_notes_in_scale(scale);
    let k = key.rem_euclid(12) as usize;
    let mut o = [false; 12];
    for i in 0..12 {
        o[(i + k) % 12] = notes[i];
    }
    o
}

const FUDGE: f32 = 0.001;

/// `Quantizer::quantize` (no scale-degree transpose).
pub fn quantize(voltage: f32, valid: &[bool; 12]) -> f32 {
    quantize_sd(voltage, valid, 0)
}

/// `Quantizer::quantize(voltage, validNotes, transposeSd)`: quantise, then move by scale degrees.
pub fn quantize_sd(voltage: f32, valid: &[bool; 12], transpose_sd: i32) -> f32 {
    let mut voltage = voltage + FUDGE;
    let octave = libm::floorf(voltage);
    let on_first = voltage - octave;
    let mut closest = 10.0f32;
    let mut closest_dist = 10.0f32;
    let mut closest_num = 0i32;
    for note in 0..12 {
        if valid[note] {
            let cmp = note as f32 / 12.0;
            let d = (on_first - cmp).abs();
            if d < closest_dist {
                closest = cmp;
                closest_num = note as i32;
                closest_dist = d;
            }
        }
    }
    for note in 0..12 {
        if valid[note] {
            let cmp = note as f32 / 12.0 + 1.0;
            let d = (on_first - cmp).abs();
            if d < closest_dist {
                closest = cmp;
                closest_num = note as i32;
                closest_dist = d;
            }
            break;
        }
    }
    if closest_dist < 10.0 {
        voltage = octave + closest;
        let sd = transpose_sd.clamp(-120, 120);
        if sd > 0 {
            let mut i = 0;
            while i < sd {
                voltage += 1.0 / 12.0;
                closest_num += 1;
                if closest_num == 12 {
                    closest_num = 0;
                }
                if valid[closest_num as usize] {
                    i += 1;
                }
            }
        } else if sd < 0 {
            let mut i = 0;
            while i < -sd {
                voltage -= 1.0 / 12.0;
                closest_num -= 1;
                if closest_num == -1 {
                    closest_num = 11;
                }
                if valid[closest_num as usize] {
                    i += 1;
                }
            }
        }
    }
    voltage.clamp(-10.0, 10.0)
}
