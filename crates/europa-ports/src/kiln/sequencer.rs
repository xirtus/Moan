// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln Pattern: port of WSTD-Drums / DrumKit `Sequencer` (CC0-1.0). An 8-track, 16-step drum
//! trigger sequencer with 16 stored patterns, an 8-slot pattern chain that cycles, copy/paste,
//! run/cycle toggles, gate width and CV pattern selection.

use super::{cvtt, Cv, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const TRACKS: usize = 8;
const BEATS: usize = 16;
const PLAY_SLOTS: usize = 8;
const NUM_PATTERNS: usize = 16;

mod id {
    pub const PAD: usize = 0;
    pub const PLAY: usize = 128;
    pub const MAIN_UP: usize = 129;
    pub const MAIN_DOWN: usize = 130;
    pub const PULSE_WIDTH: usize = 131;
    pub const PATTERN_UP: usize = 132;
    pub const PATTERN_DOWN: usize = 140;
    pub const CYCLE: usize = 148;
    pub const COPY: usize = 149;
    pub const PASTE: usize = 150;
    pub const NUM_PARAMS: usize = 151;
    pub const IN_CLOCK: usize = 0;
    pub const IN_RUN: usize = 1;
    pub const IN_CYCLE: usize = 2;
    pub const IN_RESET: usize = 3;
    pub const IN_PW: usize = 4;
    pub const IN_MAIN_SELECT: usize = 5;
    pub const IN_TRACK_SELECT: usize = 6;
    pub const RUN_LIGHT: usize = 0;
    pub const CYCLE_LIGHT: usize = 1;
    pub const QTR_LED: usize = 2;
    pub const BEAT_LED: usize = 6;
    pub const PLAY_LED: usize = 22;
    pub const COPY_LIGHT: usize = 30;
    pub const PASTE_LIGHT: usize = 31;
}

const PARAMS: [ParamSpec; id::NUM_PARAMS] = {
    let mut a = [ParamSpec::switch("Pad", 0.0, 1.0, 0.0, &["Off", "On"]); id::NUM_PARAMS];
    a[id::PLAY] = ParamSpec::button("Run");
    a[id::MAIN_UP] = ParamSpec::button("Pattern up");
    a[id::MAIN_DOWN] = ParamSpec::button("Pattern down");
    a[id::PULSE_WIDTH] = ParamSpec::knob("Gate width", 0.1, 10.0, 5.05).unit("%", 0.0, 10.0, 0.0);
    let mut i = 0;
    while i < PLAY_SLOTS {
        a[id::PATTERN_UP + i] = ParamSpec::button("Chain slot up");
        a[id::PATTERN_DOWN + i] = ParamSpec::button("Chain slot down");
        i += 1;
    }
    a[id::CYCLE] = ParamSpec::button("Cycle");
    a[id::COPY] = ParamSpec::button("Copy");
    a[id::PASTE] = ParamSpec::button("Paste");
    a
};

const INPUTS: [&str; 14] = ["Clock", "Run", "Cycle", "Reset", "Gate width CV", "Pattern select", "Slot 1", "Slot 2", "Slot 3", "Slot 4", "Slot 5", "Slot 6", "Slot 7", "Slot 8"];

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.kiln.pattern",
    name: "Kiln Pattern",
    family: "Kiln",
    description: "8-track, 16-step drum sequencer with 16 patterns, an 8-slot pattern chain, copy/paste and CV selection",
    tags: &["sequencer", "drum"],
    hp: 40,
    params: &PARAMS,
    inputs: &INPUTS,
    outputs: &["Track 1", "Track 2", "Track 3", "Track 4", "Track 5", "Track 6", "Track 7", "Track 8"],
    lights: 32,
    origin: Origin { model: "Sequencer", ..WSTD },
};

fn pattern_for_voltage(v: f32) -> u8 {
    let divisions = 10.0f32 / (NUM_PATTERNS + 1) as f32;
    let p = cvtt(v / divisions) as i8;
    if p < 0 {
        0
    } else if p as usize > NUM_PATTERNS {
        NUM_PATTERNS as u8
    } else {
        p as u8
    }
}

pub struct Sequencer {
    clock: Cv,
    run_cv: Cv,
    run_param: Cv,
    cycle_cv: Cv,
    cycle_param: Cv,
    reset_cv: Cv,
    main_up: Cv,
    main_down: Cv,
    copy: Cv,
    paste: Cv,
    pattern_up: [Cv; PLAY_SLOTS],
    pattern_down: [Cv; PLAY_SLOTS],
    current_count: i8,
    current_play: i8,
    current_pulse: u64,
    current_position: i8,
    running: bool,
    cycling: bool,
    programs: [i8; PLAY_SLOTS],
    tracks: [[[bool; TRACKS]; BEATS]; NUM_PATTERNS + 1],
    copied: [[bool; TRACKS]; BEATS],
    /// The pads as of the last frame, so `data_to_json` can save the current pattern.
    pads: [bool; 128],
}

impl Default for Sequencer {
    fn default() -> Self {
        let mut programs = [0i8; PLAY_SLOTS];
        programs[0] = 1;
        Sequencer {
            clock: Cv::new(0.5),
            run_cv: Cv::new(0.5),
            run_param: Cv::new(0.5),
            cycle_cv: Cv::new(0.5),
            cycle_param: Cv::new(0.5),
            reset_cv: Cv::new(0.5),
            main_up: Cv::new(0.5),
            main_down: Cv::new(0.5),
            copy: Cv::new(0.5),
            paste: Cv::new(0.5),
            pattern_up: [Cv::new(0.5); PLAY_SLOTS],
            pattern_down: [Cv::new(0.5); PLAY_SLOTS],
            current_count: -1,
            current_play: 1,
            current_pulse: 0,
            current_position: 0,
            running: true,
            cycling: true,
            programs,
            tracks: [[[false; TRACKS]; BEATS]; NUM_PATTERNS + 1],
            copied: [[false; TRACKS]; BEATS],
            pads: [false; 128],
        }
    }
}

impl Sequencer {
    fn set_play(&mut self, io: &mut ModuleIo, which: u8) {
        for i in 0..BEATS {
            for j in 0..TRACKS {
                io.params[id::PAD + TRACKS * i + j] = if self.tracks[which as usize][i][j] { 1.0 } else { 0.0 };
            }
        }
        self.current_play = which as i8;
    }
    fn save_pattern(&mut self, io: &ModuleIo, which: u8) {
        for i in 0..BEATS {
            for j in 0..TRACKS {
                self.tracks[which as usize][i][j] = io.params[id::PAD + TRACKS * i + j] != 0.0;
            }
        }
    }
    fn do_reset(&mut self, io: &mut ModuleIo) {
        self.current_count = -1;
        self.save_pattern(io, self.current_play as u8);
        self.set_play(io, self.programs[0] as u8);
        self.current_position = 0;
    }
    fn update_current_position(&mut self, io: &mut ModuleIo) {
        if !self.cycling {
            return;
        }
        self.save_pattern(io, self.current_play as u8);
        loop {
            self.current_position += 1;
            if !((self.current_position as usize) < PLAY_SLOTS && self.programs[self.current_position as usize] == 0) {
                break;
            }
        }
        if self.current_position as usize == PLAY_SLOTS {
            self.current_position = 0;
        }
        self.set_play(io, self.programs[self.current_position as usize] as u8);
    }
    fn alter_pattern(&mut self, which: usize, amount: i8) {
        let p = &mut self.programs[which];
        *p = p.wrapping_add(amount);
        if *p as i32 > NUM_PATTERNS as i32 {
            *p = NUM_PATTERNS as i8;
        } else if *p < 0 {
            *p = 0;
        }
        if which == 0 && *p == 0 {
            *p = 1;
        }
    }
}

impl RackModule for Sequencer {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        // upstream saves the live pads into the current pattern first
        let mut tracks = self.tracks;
        for i in 0..BEATS {
            for j in 0..TRACKS {
                tracks[self.current_play as usize][i][j] = self.pads[TRACKS * i + j];
            }
        }
        let t: std::vec::Vec<_> = tracks.iter().map(|b| b.iter().map(|tr| tr.to_vec()).collect::<std::vec::Vec<_>>()).collect();
        Some(serde_json::json!({
            "running": self.running,
            "cycling": self.cycling,
            "currentPlay": self.current_play,
            "tracks": t,
            "programs": self.programs.to_vec(),
        }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // jansson: missing booleans read as false, missing/real integers as 0
        let int = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_i64()).unwrap_or(0);
        self.running = j.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
        self.cycling = j.get("cycling").and_then(|v| v.as_bool()).unwrap_or(false);
        self.current_play = int(j.get("currentPlay")) as i8;
        if self.current_play as i32 > NUM_PATTERNS as i32 || self.current_play < 1 {
            self.current_play = 1;
        }
        self.current_position = int(j.get("currentPosition")) as i8;
        if self.current_position < 0 || self.current_position as usize >= TRACKS {
            self.current_position = 0;
        }
        if let Some(p) = j.get("programs").and_then(|v| v.as_array()) {
            for (i, v) in p.iter().take(PLAY_SLOTS).enumerate() {
                self.programs[i] = int(Some(v)) as i8;
            }
        }
        if let Some(pats) = j.get("tracks").and_then(|v| v.as_array()) {
            for (i, beats) in pats.iter().take(NUM_PATTERNS + 1).enumerate() {
                let Some(beats) = beats.as_array() else { continue };
                for (b, trs) in beats.iter().take(BEATS).enumerate() {
                    let Some(trs) = trs.as_array() else { continue };
                    for (k, v) in trs.iter().take(TRACKS).enumerate() {
                        self.tracks[i][b][k] = v.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        for i in 0..PLAY_SLOTS {
            self.pattern_up[i].update(io.params[id::PATTERN_UP + i]);
            self.pattern_down[i].update(io.params[id::PATTERN_DOWN + i]);
            if self.pattern_up[i].new_trigger() {
                self.alter_pattern(i, 1);
            }
            if self.pattern_down[i].new_trigger() {
                self.alter_pattern(i, -1);
            }
        }
        self.main_up.update(io.params[id::MAIN_UP]);
        self.main_down.update(io.params[id::MAIN_DOWN]);
        if self.main_down.new_trigger() && self.current_play > 1 {
            self.save_pattern(io, self.current_play as u8);
            self.set_play(io, (self.current_play - 1) as u8);
        }
        if self.main_up.new_trigger() && (self.current_play as usize) < NUM_PATTERNS {
            self.save_pattern(io, self.current_play as u8);
            self.set_play(io, (self.current_play + 1) as u8);
        }

        self.copy.update(io.params[id::COPY]);
        if self.copy.new_trigger() {
            for i in 0..BEATS {
                for j in 0..TRACKS {
                    self.copied[i][j] = io.params[id::PAD + TRACKS * i + j] != 0.0;
                }
            }
        }
        io.lights[id::COPY_LIGHT] = if io.params[id::COPY] != 0.0 { 1.0 } else { 0.0 };
        self.paste.update(io.params[id::PASTE]);
        if self.paste.new_trigger() {
            for i in 0..BEATS {
                for j in 0..TRACKS {
                    io.params[id::PAD + TRACKS * i + j] = if self.copied[i][j] { 1.0 } else { 0.0 };
                }
            }
            self.save_pattern(io, self.current_play as u8);
        }
        io.lights[id::PASTE_LIGHT] = if io.params[id::PASTE] != 0.0 { 1.0 } else { 0.0 };

        if io.inputs[id::IN_RESET].is_connected() {
            self.reset_cv.update(io.inputs[id::IN_RESET].voltages[0]);
            if self.reset_cv.new_trigger() {
                self.do_reset(io);
            }
        }
        if io.inputs[id::IN_RUN].is_connected() {
            self.run_cv.update(io.inputs[id::IN_RUN].voltages[0]);
            if self.run_cv.new_trigger() {
                self.running = !self.running;
            }
        }
        self.run_param.update(io.params[id::PLAY]);
        if self.run_param.new_trigger() {
            self.running = !self.running;
        }
        io.lights[id::RUN_LIGHT] = if self.running { 1.0 } else { 0.0 };
        if io.inputs[id::IN_CYCLE].is_connected() {
            self.cycle_cv.update(io.inputs[id::IN_CYCLE].voltages[0]);
            if self.cycle_cv.new_trigger() {
                self.cycling = !self.cycling;
            }
        }
        self.cycle_param.update(io.params[id::CYCLE]);
        if self.cycle_param.new_trigger() {
            self.cycling = !self.cycling;
        }
        io.lights[id::CYCLE_LIGHT] = if self.cycling { 1.0 } else { 0.0 };

        if self.running {
            let clk = if io.inputs[id::IN_CLOCK].is_connected() { io.inputs[id::IN_CLOCK].voltages[0] } else { 0.0 };
            self.clock.update(clk);
            if self.clock.new_trigger() {
                self.current_count += 1;
                self.current_pulse = 0;
                for i in 0..BEATS {
                    io.lights[id::BEAT_LED + i] = if i as i32 == self.current_count as i32 { 1.0 } else { 0.0 };
                }
                let qtr = self.current_count as i32 / 4;
                for i in 0..BEATS / 4 {
                    io.lights[id::QTR_LED + i] = if i as i32 == qtr { 1.0 } else { 0.0 };
                }
            }

            for i in 0..PLAY_SLOTS {
                if io.inputs[id::IN_TRACK_SELECT + i].is_connected() {
                    self.programs[i] = pattern_for_voltage(io.inputs[id::IN_TRACK_SELECT + i].voltages[0]) as i8;
                }
                if i == 0 && self.programs[0] == 0 {
                    self.programs[0] = 1;
                }
                io.lights[id::PLAY_LED + i] = if i as i32 == self.current_position as i32 { 1.0 } else { 0.0 };
            }

            if io.inputs[id::IN_MAIN_SELECT].is_connected() {
                self.save_pattern(io, self.current_play as u8);
                let mut pattern = pattern_for_voltage(io.inputs[id::IN_MAIN_SELECT].voltages[0]);
                if pattern == 0 {
                    pattern = 1;
                }
                self.set_play(io, pattern);
            }

            if self.current_count != -1 {
                let cv = if io.inputs[id::IN_PW].is_connected() { io.inputs[id::IN_PW].voltages[0] } else { 0.0 };
                let pw = cv + io.params[id::PULSE_WIDTH];
                let pw = cvtt(((pw * 1000.0) / 10.0).clamp(10.0, 1000.0)) as u16;
                for i in 0..TRACKS {
                    io.outputs[i].voltages[0] = 0.0;
                    if io.params[id::PAD + BEATS * i + self.current_count as usize] != 0.0 && self.current_pulse < pw as u64 {
                        io.outputs[i].voltages[0] = 5.0;
                    }
                }
            } else {
                for i in 0..TRACKS {
                    io.outputs[i].voltages[0] = 0.0;
                }
            }

            if self.current_count as usize == BEATS - 1 {
                self.current_count = -1;
                self.update_current_position(io);
            }
            self.current_pulse += 1;
        }

        for k in 0..128 {
            self.pads[k] = io.params[id::PAD + k] != 0.0;
        }
    }
}
