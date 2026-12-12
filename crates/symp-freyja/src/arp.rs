// SPDX-License-Identifier: GPL-3.0-or-later
//! The 16-step arpeggiator/sequencer, ported from Odin 2 (`gui/OdinArpeggiator.cpp`).

use crate::math::{fast_exp, Rng};
use alloc::vec::Vec;

pub const STEPS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Up = 10,
    Down = 20,
    UpAndDown = 30,
    DownAndUp = 40,
    Random = 50,
    CrawlUp = 60,
    CrawlDown = 70,
    CrawlUpDown = 80,
    CrawlDownUp = 90,
}

impl Pattern {
    pub fn from_i32(v: i32) -> Self {
        match v {
            20 => Pattern::Down,
            30 => Pattern::UpAndDown,
            40 => Pattern::DownAndUp,
            50 => Pattern::Random,
            60 => Pattern::CrawlUp,
            70 => Pattern::CrawlDown,
            80 => Pattern::CrawlUpDown,
            90 => Pattern::CrawlDownUp,
            _ => Pattern::Up,
        }
    }
}

/// A note the arp wants started: (key, velocity, step mod 1, step mod 2).
pub type ArpNote = (i32, i32, f32, f32);

#[derive(Clone, Debug)]
pub struct Arpeggiator {
    sync_num: f32,
    sync_den: f32,
    sync_ratio: f32,
    pub steps_on: [bool; STEPS],
    pub transpose: [i32; STEPS],
    pub mod_1: [f32; STEPS],
    pub mod_2: [f32; STEPS],
    keys: Vec<(i32, i32)>,
    sustain_kill: Vec<i32>,
    one_over_sr: f64,
    bpm: f64,
    sustain: bool,
    start_pattern: bool,
    octaves: i32,
    max_steps: usize,
    arp_time: f32,
    gate: f32,
    pattern: Pattern,
    pub oneshot: bool,
    sequence: Vec<(i32, i32)>,
    playing: Vec<(i32, f32)>,
    arp_index: isize,
    seq_index: isize,
    time_since_last: f64,
    oneshot_end: bool,
    speed_factor: f32,
}

impl Default for Arpeggiator {
    fn default() -> Self {
        Arpeggiator {
            sync_num: 2.0,
            sync_den: 16.0,
            sync_ratio: 2.0 / 16.0,
            steps_on: [true; STEPS],
            transpose: [0; STEPS],
            mod_1: [0.0; STEPS],
            mod_2: [0.0; STEPS],
            keys: Vec::with_capacity(128),
            sustain_kill: Vec::with_capacity(128),
            one_over_sr: 1.0 / 48_000.0,
            bpm: 120.0,
            sustain: false,
            start_pattern: false,
            octaves: 2,
            max_steps: STEPS,
            arp_time: 0.2,
            gate: 0.5,
            pattern: Pattern::Up,
            oneshot: false,
            sequence: Vec::with_capacity(4096),
            playing: Vec::with_capacity(256),
            arp_index: -1,
            seq_index: -1,
            time_since_last: 0.0,
            oneshot_end: false,
            speed_factor: 1.0,
        }
    }
}

impl Arpeggiator {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.one_over_sr = 1.0 / sr as f64;
    }

    fn note_for(&mut self) -> Option<ArpNote> {
        let s = self.seq_index as usize;
        if self.steps_on[s] {
            let (k, v) = self.sequence[self.arp_index as usize];
            self.playing.push((k + self.transpose[s], 0.0));
            return Some((k + self.transpose[s], v, self.mod_1[s], self.mod_2[s]));
        }
        None
    }

    /// Odin `getNoteOns`: advance the clock one sample. Returns the note to start (if any) and the
    /// active step for the LEDs (-1 when idle).
    pub fn note_on(&mut self, speed_mod: f32, rng: &mut Rng) -> (Option<ArpNote>, i32) {
        if self.oneshot_end || self.sequence.is_empty() {
            return (None, -1);
        }
        if speed_mod != 0.0 {
            self.speed_factor = fast_exp(0.693_147 * speed_mod as f64) as f32;
            self.time_since_last += self.one_over_sr * self.speed_factor as f64;
        } else {
            self.time_since_last += self.one_over_sr;
            self.speed_factor = 1.0;
        }
        if self.start_pattern {
            self.start_pattern = false;
            self.arp_index = 0;
            self.seq_index = 0;
            self.time_since_last = 0.0;
            return (self.note_for(), 0);
        }
        if self.time_since_last > self.arp_time as f64 {
            self.arp_index += 1;
            if self.arp_index as usize >= self.sequence.len() {
                if matches!(self.pattern, Pattern::UpAndDown | Pattern::DownAndUp) && self.sequence.len() > 1 {
                    self.arp_index = 1;
                } else if self.pattern == Pattern::Random {
                    self.generate(rng);
                    self.arp_index = 0;
                } else {
                    self.arp_index = 0;
                }
            }
            self.seq_index += 1;
            if self.seq_index as usize >= self.max_steps {
                self.seq_index = 0;
                if self.oneshot {
                    self.oneshot_end = true;
                    return (None, -1);
                }
            }
            self.time_since_last = 0.0;
            let step = self.seq_index as i32;
            return (self.note_for(), step);
        }
        (None, self.seq_index as i32)
    }

    /// Odin `getNoteOffs`.
    pub fn note_offs(&mut self, gate_mod: f32, out: &mut Vec<i32>) {
        let mut gate = self.gate;
        if gate_mod > 0.0 {
            gate += gate_mod;
        } else if gate_mod < 0.0 {
            gate = (gate + gate_mod * self.gate).max(0.0);
        }
        let limit = self.arp_time * gate;
        let inc = (self.one_over_sr * self.speed_factor as f64) as f32;
        let mut i = 0;
        while i < self.playing.len() {
            self.playing[i].1 += inc;
            if self.playing[i].1 > limit {
                out.push(self.playing[i].0);
                self.playing.remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub fn reset(&mut self) {
        self.all_notes_off();
        self.arp_index = -1;
    }

    pub fn midi_note_on(&mut self, note: i32, vel: i32, rng: &mut Rng) {
        if self.sustain && self.keys.iter().any(|k| k.0 == note) {
            if let Some(p) = self.sustain_kill.iter().position(|&k| k == note) {
                self.sustain_kill.remove(p);
            }
            return;
        }
        self.keys.push((note, vel));
        if self.keys.len() == 1 {
            self.start_pattern = true;
        }
        self.generate(rng);
        self.oneshot_end = false;
    }

    pub fn midi_note_off(&mut self, note: i32, rng: &mut Rng) {
        let mut k = 0;
        while k < self.keys.len() {
            if self.keys[k].0 == note {
                if self.sustain {
                    self.sustain_kill.push(note);
                } else {
                    self.keys.remove(k);
                    self.generate(rng);
                    continue;
                }
            }
            k += 1;
        }
        self.generate(rng);
    }

    /// Release every sounding arp note on the next `note_offs`.
    pub fn end_playing_notes(&mut self) {
        for p in &mut self.playing {
            p.1 = f32::MAX;
        }
    }

    pub fn all_notes_off(&mut self) {
        self.end_playing_notes();
        self.keys.clear();
        self.sustain_kill.clear();
        self.sequence.clear();
        self.arp_index = -1;
    }

    pub fn set_sustain(&mut self, on: bool, rng: &mut Rng) {
        self.sustain = on;
        if !on {
            let kill = core::mem::take(&mut self.sustain_kill);
            for k in kill {
                self.midi_note_off(k, rng);
            }
            self.generate(rng);
        }
    }

    /// Sort the held keys in place (Odin sorts `m_active_keys_and_velocities` itself).
    fn sort_keys(&mut self, up: bool) {
        if up {
            self.keys.sort_unstable_by_key(|k| k.0);
        } else {
            self.keys.sort_unstable_by_key(|k| core::cmp::Reverse(k.0));
        }
    }

    /// Append every held key for each octave (ascending octaves if `up`), skipping the first
    /// `skip` notes. Keys must already be sorted. Allocation-free once capacity is reserved.
    fn push_octave_run(&mut self, up: bool, skip: usize) {
        let n = self.keys.len();
        let mut i = 0;
        for oi in 0..self.octaves.max(0) {
            let o = if up { oi } else { self.octaves - 1 - oi };
            for k in 0..n {
                if i >= skip {
                    let (key, vel) = self.keys[k];
                    self.sequence.push((key + 12 * o, vel));
                }
                i += 1;
            }
        }
    }

    fn generate(&mut self, rng: &mut Rng) {
        self.sequence.clear();
        match self.pattern {
            Pattern::Up | Pattern::Down => {
                let up = self.pattern == Pattern::Up;
                self.sort_keys(up);
                self.push_octave_run(up, 0);
            }
            Pattern::UpAndDown | Pattern::DownAndUp => {
                let first_up = self.pattern == Pattern::UpAndDown;
                self.sort_keys(first_up);
                self.push_octave_run(first_up, 0);
                self.sort_keys(!first_up);
                self.push_octave_run(!first_up, 1);
            }
            Pattern::Random => {
                self.sort_keys(true);
                self.push_octave_run(true, 0);
                let seq = &mut self.sequence;
                for i in (1..seq.len()).rev() {
                    let j = (rng.next_u32() as usize) % (i + 1);
                    seq.swap(i, j);
                }
            }
            Pattern::CrawlUp | Pattern::CrawlDown => {
                let up = self.pattern == Pattern::CrawlUp;
                self.sort_keys(up);
                let n = self.keys.len();
                let total = n * self.octaves.max(0) as usize;
                let crawls = total as isize - n as isize + 1;
                for c in 0..crawls.max(0) as usize {
                    for sub in 0..n {
                        // Index into the virtual octave run without materialising it.
                        let idx = c + sub;
                        let (oi, k) = (idx / n, idx % n);
                        let o = if up { oi as i32 } else { self.octaves - 1 - oi as i32 };
                        let (key, vel) = self.keys[k];
                        self.sequence.push((key + 12 * o, vel));
                    }
                }
                if self.sequence.is_empty() && !self.keys.is_empty() {
                    let first = self.keys[0];
                    self.sequence.push(first);
                }
            }
            // Odin lists these in the UI but generates nothing for them.
            Pattern::CrawlUpDown | Pattern::CrawlDownUp => {}
        }
        if self.sequence.is_empty() {
            self.end_playing_notes();
        }
    }

    pub fn set_bpm(&mut self, bpm: f32) {
        self.bpm = bpm as f64;
        self.calc_time();
    }
    pub fn set_sync_numerator(&mut self, v: f32) {
        self.sync_num = v;
        self.sync_ratio = v / self.sync_den;
        self.calc_time();
    }
    pub fn set_sync_denominator(&mut self, v: f32) {
        self.sync_den = v;
        self.sync_ratio = self.sync_num / v;
        self.calc_time();
    }
    pub fn set_octaves(&mut self, o: i32, rng: &mut Rng) {
        self.octaves = o;
        self.generate(rng);
    }
    pub fn set_direction(&mut self, d: i32, rng: &mut Rng) {
        self.pattern = Pattern::from_i32(d);
        self.generate(rng);
    }
    pub fn set_steps(&mut self, s: i32) {
        self.max_steps = s.clamp(1, STEPS as i32) as usize;
    }
    pub fn set_gate_percent(&mut self, g: i32) {
        self.gate = g as f32 / 100.0;
    }
    fn calc_time(&mut self) {
        self.arp_time = (self.sync_ratio as f64 * 240.0 / self.bpm) as f32;
    }
}
