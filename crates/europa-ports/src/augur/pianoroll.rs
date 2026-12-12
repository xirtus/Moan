// SPDX-License-Identifier: GPL-3.0-or-later
//! Augur Roll: port of rcm `rcm-pianoroll` (Rcomian, https://github.com/Rcomian/rcm-modules;
//! LICENSE GPL-3.0, plugin.json GPL-2.0-or-later). A clocked piano-roll sequencer: 64
//! patterns of up to 16 measures, per-step pitch, velocity, tie/retrigger, live recording
//! from V/Oct + gate, pattern select by V/Oct, chaining outputs and a clock-delay buffer.
//! Like upstream it processes every 32nd frame. Note editing lives in [`PatternData`]'s
//! methods, which a roll editor calls directly (upstream does that from its widget).

use alloc::vec;
use alloc::vec::Vec;

use crate::dsp::{rescale, ClockDivider, PulseGenerator, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const MAX_PATTERNS: usize = 64;
const PLUGGED_GATE_DURATION: f32 = f32::MAX;
const UNPLUGGED_GATE_DURATION: f32 = 2.0;

mod id {
    pub const IN_CLOCK: usize = 0;
    pub const IN_RUN: usize = 1;
    pub const IN_RESET: usize = 2;
    pub const IN_PATTERN: usize = 3;
    pub const IN_RECORD: usize = 4;
    pub const IN_VOCT: usize = 5;
    pub const IN_GATE: usize = 6;
    pub const IN_RETRIGGER: usize = 7;
    pub const IN_VELOCITY: usize = 8;
    pub const OUT_CLOCK: usize = 0;
    pub const OUT_RUN: usize = 1;
    pub const OUT_RESET: usize = 2;
    pub const OUT_PATTERN: usize = 3;
    pub const OUT_RECORD: usize = 4;
    pub const OUT_VOCT: usize = 5;
    pub const OUT_GATE: usize = 6;
    pub const OUT_RETRIGGER: usize = 7;
    pub const OUT_VELOCITY: usize = 8;
    pub const OUT_EOP: usize = 9;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.augur.roll",
    name: "Augur Roll",
    family: "Augur",
    description: "Piano-roll sequencer: 64 patterns, ties and retriggers, velocity, live recording and chaining",
    tags: &["sequencer", "piano roll", "recording"],
    hp: 36,
    params: &[ParamSpec::button("Run"), ParamSpec::button("Reset")],
    inputs: &["Clock", "Run", "Reset", "Pattern", "Record", "V/Oct", "Gate", "Retrigger", "Velocity"],
    outputs: &["Clock", "Run", "Reset", "Pattern", "Record", "V/Oct", "Gate", "Retrigger", "Velocity", "End of pattern"],
    lights: 0,
    origin: Origin { plugin: "rcm", model: "rcm-pianoroll", license: "GPL-3.0-or-later", copyright: "Copyright (c) Rcomian" },
};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Step {
    pub pitch: i32,
    pub velocity: f32,
    pub retrigger: bool,
    pub active: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Measure {
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub measures: Vec<Measure>,
    pub number_of_measures: i32,
    pub beats_per_measure: i32,
    pub divisions_per_beat: i32,
}

impl Default for Pattern {
    fn default() -> Self {
        Pattern { measures: Vec::new(), number_of_measures: 1, beats_per_measure: 4, divisions_per_beat: 4 }
    }
}

/// Rack `clamp(int, int, int)`.
#[inline]
fn clampi(x: i64, a: i64, b: i64) -> i64 {
    x.min(b).max(a)
}

/// rcm `PatternData`.
#[derive(Clone)]
pub struct PatternData {
    pub patterns: Vec<Pattern>,
    copied_pattern: Pattern,
    copied_measure: Measure,
}

impl Default for PatternData {
    fn default() -> Self {
        let mut d = PatternData { patterns: vec![Pattern::default(); MAX_PATTERNS], copied_pattern: Pattern::default(), copied_measure: Measure::default() };
        d.reset();
        d
    }
}

impl PatternData {
    fn p(&self, pattern: i32) -> usize {
        clampi(pattern as i64, 0, self.patterns.len() as i64 - 1) as usize
    }
    fn pms(&self, pattern: i32, measure: i32, step: i32) -> (usize, usize, usize) {
        let p = self.p(pattern);
        let m = clampi(measure as i64, 0, self.patterns[p].measures.len() as i64 - 1).max(0) as usize;
        let s = clampi(step as i64, 0, self.patterns[p].measures[m].steps.len() as i64 - 1).max(0) as usize;
        (p, m, s)
    }
    pub fn steps_in_pattern(&self, pattern: i32) -> i32 {
        let p = self.p(pattern);
        self.steps_per_measure(pattern) * self.patterns[p].number_of_measures
    }
    pub fn steps_per_measure(&self, pattern: i32) -> i32 {
        let p = &self.patterns[self.p(pattern)];
        p.beats_per_measure * p.divisions_per_beat
    }
    pub fn set_measures(&mut self, pattern: i32, measures: i32) {
        let p = self.p(pattern);
        let spm = self.steps_per_measure(pattern).max(0) as usize;
        while (self.patterns[p].measures.len() as i64) <= measures as i64 {
            self.patterns[p].measures.push(Measure { steps: vec![Step::default(); spm] });
        }
        self.patterns[p].number_of_measures = measures;
    }
    pub fn measures(&self, pattern: i32) -> i32 {
        self.patterns[self.p(pattern)].number_of_measures
    }
    pub fn set_beats_per_measure(&mut self, pattern: i32, beats: i32) {
        let p = self.p(pattern);
        self.patterns[p].beats_per_measure = beats;
        let spm = self.steps_per_measure(pattern);
        for m in self.patterns[p].measures.iter_mut() {
            if (m.steps.len() as i64) < spm as i64 {
                m.steps.resize(spm as usize, Step::default());
            }
        }
    }
    pub fn set_divisions_per_beat(&mut self, pattern: i32, divisions: i32) {
        let p = self.p(pattern);
        let previous = self.steps_per_measure(pattern);
        if self.patterns[p].divisions_per_beat != divisions {
            self.patterns[p].divisions_per_beat = divisions;
            let to = self.steps_per_measure(pattern);
            self.reassign_steps(pattern, previous, to);
        }
    }
    pub fn beats_per_measure(&self, pattern: i32) -> i32 {
        self.patterns[self.p(pattern)].beats_per_measure
    }
    pub fn divisions_per_beat(&self, pattern: i32) -> i32 {
        self.patterns[self.p(pattern)].divisions_per_beat
    }
    pub fn copy_pattern(&mut self, pattern: i32) {
        self.copied_pattern = self.patterns[self.p(pattern)].clone();
    }
    pub fn copy_measure(&mut self, pattern: i32, measure: i32) {
        let (p, m, _) = self.pms(pattern, measure, 0);
        self.copied_measure = self.patterns[p].measures[m].clone();
    }
    pub fn paste_pattern(&mut self, pattern: i32) {
        let p = self.p(pattern);
        self.patterns[p] = self.copied_pattern.clone();
    }
    pub fn paste_measure(&mut self, pattern: i32, measure: i32) {
        let (p, m, _) = self.pms(pattern, measure, 0);
        self.patterns[p].measures[m] = self.copied_measure.clone();
    }
    pub fn clear_pattern_steps(&mut self, pattern: i32) {
        let p = self.p(pattern);
        for m in self.patterns[p].measures.iter_mut() {
            for s in m.steps.iter_mut() {
                s.active = false;
                s.retrigger = false;
            }
        }
    }
    pub fn reset(&mut self) {
        for i in 0..self.patterns.len() as i32 {
            self.set_measures(i, 1);
            self.set_beats_per_measure(i, 4);
            self.set_divisions_per_beat(i, 4);
            self.clear_pattern_steps(i);
        }
    }
    fn reassign_steps(&mut self, pattern: i32, from: i32, to: i32) {
        let p = self.p(pattern);
        let scale = to as f32 / from as f32;
        let smear = 1.max(libm::floor(scale as f64) as i32);
        for m in self.patterns[p].measures.iter_mut() {
            let mut scratch = vec![Step::default(); to.max(0) as usize];
            for i in 0..from {
                let new_pos = libm::floor((i as f32 * scale) as f64) as i32;
                if m.steps.len() as i64 <= i as i64 {
                    continue;
                }
                let st = m.steps[i as usize];
                if st.active {
                    for n in 0..smear {
                        let retrigger = scratch[new_pos as usize].retrigger || (st.active && st.retrigger);
                        let t = &mut scratch[(new_pos + n) as usize];
                        *t = st;
                        t.retrigger = if n > 0 { false } else { retrigger };
                    }
                }
            }
            m.steps.resize(to.max(0) as usize, Step::default());
            m.steps.copy_from_slice(&scratch);
        }
    }
    /// Velocity edit for a tied group of notes (the roll editor's drag), returns the new velocity.
    pub fn adjust_velocity(&mut self, pattern: i32, measure: i32, step: i32, delta: f32) -> f32 {
        let (p, m, s) = self.pms(pattern, measure, step);
        let steps = &mut self.patterns[p].measures[m].steps;
        let mut step = s;
        let pitch = steps[step].pitch;
        while step > 0 && steps[step - 1].active && steps[step - 1].pitch == pitch {
            if steps[step].retrigger {
                break;
            }
            step -= 1;
        }
        let velocity = (steps[step].velocity + delta).clamp(0.0, 1.0);
        while step < steps.len() && steps[step].active && steps[step].pitch == pitch {
            steps[step].velocity = velocity;
            step += 1;
            // upstream reads one past the end here; stopping is what it amounts to
            if step >= steps.len() || steps[step].retrigger {
                break;
            }
        }
        velocity
    }
    pub fn toggle_step_active(&mut self, pattern: i32, measure: i32, step: i32) {
        let (p, m, s) = self.pms(pattern, measure, step);
        let st = &mut self.patterns[p].measures[m].steps[s];
        if !st.active {
            st.active = true;
            st.velocity = 0.75;
        } else {
            st.active = false;
            st.retrigger = false;
        }
        self.adjust_velocity(pattern, measure, step, 0.0);
    }
    pub fn set_step_active(&mut self, pattern: i32, measure: i32, step: i32, active: bool) {
        let (p, m, s) = self.pms(pattern, measure, step);
        self.patterns[p].measures[m].steps[s].active = active;
        self.adjust_velocity(pattern, measure, step, 0.0);
    }
    pub fn toggle_step_retrigger(&mut self, pattern: i32, measure: i32, step: i32) {
        let (p, m, s) = self.pms(pattern, measure, step);
        let st = &mut self.patterns[p].measures[m].steps[s];
        if !st.active {
            return;
        }
        st.retrigger = !st.retrigger;
        self.adjust_velocity(pattern, measure, step, 0.0);
    }
    pub fn step(&self, pattern: i32, measure: i32, step: i32) -> Step {
        let (p, m, s) = self.pms(pattern, measure, step);
        self.patterns[p].measures[m].steps[s]
    }
    fn step_mut(&mut self, pattern: i32, measure: i32, step: i32) -> &mut Step {
        let (p, m, s) = self.pms(pattern, measure, step);
        &mut self.patterns[p].measures[m].steps[s]
    }
    pub fn set_step_retrigger(&mut self, pattern: i32, measure: i32, step: i32, r: bool) {
        self.step_mut(pattern, measure, step).retrigger = r;
    }
    pub fn set_step_velocity(&mut self, pattern: i32, measure: i32, step: i32, v: f32) {
        self.step_mut(pattern, measure, step).velocity = v;
    }
    pub fn increase_step_velocity_to(&mut self, pattern: i32, measure: i32, step: i32, v: f32) {
        let st = self.step_mut(pattern, measure, step);
        // std::max(a, b): b only if a < b
        if st.velocity < v {
            st.velocity = v;
        }
    }
    pub fn set_step_pitch(&mut self, pattern: i32, measure: i32, step: i32, pitch: i32) {
        self.step_mut(pattern, measure, step).pitch = pitch;
    }

    #[cfg(feature = "std")]
    fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        let mut max = 0;
        for (i, p) in self.patterns.iter().enumerate() {
            if p.measures.iter().any(|m| m.steps.iter().any(|s| s.active)) {
                max = i;
            }
        }
        let pats: std::vec::Vec<_> = self.patterns[..=max]
            .iter()
            .map(|p| {
                let measures: std::vec::Vec<_> = p
                    .measures
                    .iter()
                    .map(|m| {
                        let notes: std::vec::Vec<_> = m
                            .steps
                            .iter()
                            .map(|s| json!({"pitch": s.pitch, "velocity": s.velocity as f64, "retrigger": s.retrigger, "active": s.active}))
                            .collect();
                        json!({ "notes": notes })
                    })
                    .collect();
                json!({
                    "numberOfMeasures": p.number_of_measures,
                    "beatsPerMeasure": p.beats_per_measure,
                    "divisionsPerBeat": p.divisions_per_beat,
                    "measures": measures,
                })
            })
            .collect();
        serde_json::Value::Array(pats)
    }

    #[cfg(feature = "std")]
    fn from_json(&mut self, j: &serde_json::Value) {
        self.reset();
        let int = |v: &serde_json::Value| v.as_i64().unwrap_or(0) as i32;
        let Some(arr) = j.as_array() else { return };
        for (i, pj) in arr.iter().enumerate() {
            if i >= self.patterns.len() {
                continue;
            }
            let pi = i as i32;
            if let Some(v) = pj.get("numberOfMeasures") {
                self.set_measures(pi, int(v));
            }
            if let Some(v) = pj.get("beatsPerMeasure") {
                self.set_beats_per_measure(pi, int(v));
            }
            if let Some(v) = pj.get("divisionsPerBeat") {
                self.set_divisions_per_beat(pi, int(v));
            }
            let Some(ms) = pj.get("measures").and_then(|v| v.as_array()) else { continue };
            for (jm, mj) in ms.iter().enumerate() {
                let pat = &mut self.patterns[i];
                if pat.measures.len() <= jm {
                    pat.measures.resize(jm + 1, Measure::default());
                }
                let Some(notes) = mj.get("notes").and_then(|v| v.as_array()) else { continue };
                for (k, nj) in notes.iter().enumerate() {
                    let steps = &mut pat.measures[jm].steps;
                    if steps.len() <= k {
                        steps.resize(k + 1, Step::default());
                    }
                    let st = &mut steps[k];
                    if let Some(v) = nj.get("pitch") {
                        st.pitch = int(v);
                    }
                    if let Some(v) = nj.get("velocity") {
                        st.velocity = v.as_f64().unwrap_or(0.0) as f32;
                    }
                    if let Some(v) = nj.get("retrigger") {
                        st.retrigger = v.as_bool().unwrap_or(false);
                    }
                    if let Some(v) = nj.get("active") {
                        st.active = v.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
}

/// rcm `Transport`.
#[derive(Clone, Copy)]
pub struct Transport {
    pattern: i32,
    step_in_pattern: i32,
    locked: bool,
    running: bool,
    recording: bool,
    pending_recording: bool,
}

impl Default for Transport {
    fn default() -> Self {
        Transport { pattern: 0, step_in_pattern: -1, locked: false, running: true, recording: false, pending_recording: false }
    }
}

impl Transport {
    pub fn current_pattern(&self) -> i32 {
        self.pattern
    }
    pub fn current_measure(&self, d: &PatternData) -> i32 {
        self.step_in_pattern / d.steps_per_measure(self.pattern)
    }
    pub fn current_step_in_measure(&self, d: &PatternData) -> i32 {
        self.step_in_pattern % d.steps_per_measure(self.pattern)
    }
    pub fn current_step_in_pattern(&self) -> i32 {
        self.step_in_pattern
    }
    pub fn is_last_step_of_pattern(&self, d: &PatternData) -> bool {
        self.step_in_pattern == d.steps_in_pattern(self.pattern) - 1
    }
    pub fn set_pattern(&mut self, pattern: i32) {
        let pattern = pattern.clamp(0, 63);
        if pattern != self.pattern {
            self.pattern = pattern;
            if self.step_in_pattern != 0 {
                self.step_in_pattern = -1;
            }
        }
    }
    pub fn set_step_in_pattern(&mut self, step: i32) {
        self.step_in_pattern = step;
    }
    fn advance_step(&mut self, d: &PatternData) {
        if !self.running {
            return;
        }
        let mut first = 0;
        let measure = self.current_measure(d);
        self.step_in_pattern = (self.step_in_pattern + 1) % d.steps_in_pattern(self.pattern);
        let new_measure = self.current_measure(d);
        if self.locked {
            first = measure * d.steps_per_measure(self.pattern);
            if measure != new_measure {
                self.step_in_pattern = first;
            }
        }
        if self.recording && self.step_in_pattern == first {
            self.pending_recording = false;
            self.recording = false;
        }
        if self.pending_recording && self.step_in_pattern == first {
            self.pending_recording = false;
            self.recording = true;
        }
    }
    /// Loop the current measure (the roll editor's lock).
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }
    pub fn is_locked(&self) -> bool {
        self.locked
    }
    pub fn toggle_run(&mut self) {
        self.running = !self.running;
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    pub fn toggle_recording(&mut self) {
        if !self.recording {
            self.pending_recording = !self.pending_recording;
        } else {
            self.recording = false;
            self.pending_recording = false;
        }
    }
    pub fn is_recording(&self) -> bool {
        self.recording
    }
    pub fn is_pending_recording(&self) -> bool {
        self.pending_recording
    }
    pub fn reset(&mut self) {
        self.step_in_pattern = -1;
    }
}

/// Rack `dsp::RingBuffer<float, N>` (indices wrap with a mask; it never refuses a push).
struct Ring<const N: usize> {
    data: [f32; N],
    start: usize,
    end: usize,
}

impl<const N: usize> Ring<N> {
    const fn new() -> Self {
        Ring { data: [0.0; N], start: 0, end: 0 }
    }
    fn push(&mut self, v: f32) {
        self.data[self.end & (N - 1)] = v;
        self.end = self.end.wrapping_add(1);
    }
    fn shift(&mut self) -> f32 {
        let v = self.data[self.start & (N - 1)];
        self.start = self.start.wrapping_add(1);
        v
    }
    fn size(&self) -> usize {
        self.end.wrapping_sub(self.start)
    }
    fn full(&self) -> bool {
        self.size() >= N
    }
    fn clear(&mut self) {
        self.start = self.end;
    }
}

fn quantize_pitch(voct: f32) -> i32 {
    let oct = libm::floor(voct as f64) as i32;
    let mut note = (libm::roundf(voct * 12.0) as i32).abs() % 12;
    if voct < 0.0 && note > 0 {
        note = 12 - note;
    }
    (oct + 4) * 12 + note
}

pub struct PianoRoll {
    clock_trigger: SchmittTrigger,
    reset_trigger: SchmittTrigger,
    run_trigger: SchmittTrigger,
    retrigger_pulse: PulseGenerator,
    eop_pulse: PulseGenerator,
    gate_pulse: PulseGenerator,
    divider: ClockDivider,
    run_input_active: bool,
    run_input_changed: bool,
    clock_buffer: Ring<256>,
    pub clock_delay: i32,
    recording_in: SchmittTrigger,
    voct_in: Ring<512>,
    gate_in: Ring<512>,
    retrigger_in: Ring<512>,
    velocity_in: Ring<512>,
    pub pattern_data: PatternData,
    pub transport: Transport,
    pub driver_mode: bool,
    /// Editor view state and panel colours upstream saves with the patch (kept as is).
    #[cfg(feature = "std")]
    ui_state: serde_json::Map<std::string::String, serde_json::Value>,
}

impl Default for PianoRoll {
    fn default() -> Self {
        PianoRoll {
            clock_trigger: SchmittTrigger::default(),
            reset_trigger: SchmittTrigger::default(),
            run_trigger: SchmittTrigger::default(),
            retrigger_pulse: PulseGenerator::default(),
            eop_pulse: PulseGenerator::default(),
            gate_pulse: PulseGenerator::default(),
            divider: ClockDivider::new(32),
            run_input_active: false,
            run_input_changed: false,
            clock_buffer: Ring::new(),
            clock_delay: 0,
            recording_in: SchmittTrigger::default(),
            voct_in: Ring::new(),
            gate_in: Ring::new(),
            retrigger_in: Ring::new(),
            velocity_in: Ring::new(),
            pattern_data: PatternData::default(),
            transport: Transport::default(),
            driver_mode: false,
            #[cfg(feature = "std")]
            ui_state: serde_json::Map::new(),
        }
    }
}

fn pitch_to_voct(pitch: i32) -> f32 {
    let octave = (pitch / 12) as f32;
    let semitone = (pitch % 12) as f32;
    (octave - 4.0) + (1.0 / 12.0) * semitone
}

impl RackModule for PianoRoll {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.transport.reset();
        self.pattern_data.reset();
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let mut o = self.ui_state.clone();
        o.insert("patterns".into(), self.pattern_data.to_json());
        o.insert("currentPattern".into(), self.transport.current_pattern().into());
        o.insert("currentStep".into(), self.transport.current_step_in_pattern().into());
        o.insert("clockDelay".into(), self.clock_delay.into());
        o.insert("sequenceRunning".into(), self.transport.is_running().into());
        o.insert("driverMode".into(), self.driver_mode.into());
        Some(serde_json::Value::Object(o))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let int = |v: &serde_json::Value| v.as_i64().unwrap_or(0);
        if let Some(obj) = j.as_object() {
            for k in ["backgroundHue", "backgroundSaturation", "backgroundLuminosity", "lowestDisplayNote", "notesToShow", "currentMeasure"] {
                if let Some(v) = obj.get(k) {
                    self.ui_state.insert(k.into(), v.clone());
                }
            }
        }
        if let Some(v) = j.get("clockDelay") {
            self.clock_delay = int(v) as i32;
        }
        if let Some(v) = j.get("patterns") {
            self.pattern_data.from_json(v);
        }
        if let Some(v) = j.get("currentPattern") {
            self.transport.set_pattern(int(v) as i32);
        }
        if let Some(v) = j.get("currentStep") {
            self.transport.set_step_in_pattern(int(v) as i32);
        }
        if let Some(v) = j.get("sequenceRunning") {
            self.transport.running = v.as_bool().unwrap_or(false);
        }
        if let Some(v) = j.get("driverMode") {
            self.driver_mode = v.as_bool().unwrap_or(false);
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if !self.divider.process() {
            return;
        }
        let mut clock_tick = false;
        while (self.clock_buffer.size() as i64) <= self.clock_delay as i64 {
            let v = if self.transport.is_running() { io.inputs[id::IN_CLOCK].voltages[0] } else { 0.0 };
            self.clock_buffer.push(v);
        }
        let mut clock_level = 0.0;
        while (self.clock_buffer.size() as i64) > self.clock_delay as i64 {
            clock_level = self.clock_buffer.shift();
            clock_tick |= self.clock_trigger.process(clock_level);
        }

        if self.reset_trigger.process(io.inputs[id::IN_RESET].voltages[0]) {
            self.transport.reset();
            self.gate_pulse.reset();
            if clock_level > 1.0 || self.driver_mode {
                clock_tick = true;
            }
        }
        if io.inputs[id::IN_PATTERN].channels() > 0 {
            let next = (quantize_pitch(io.inputs[id::IN_PATTERN].voltages[0]) - 48).clamp(0, 63);
            self.transport.set_pattern(next);
        }
        if self.recording_in.process(io.inputs[id::IN_RECORD].voltages[0]) {
            self.transport.toggle_recording();
        }
        if self.run_trigger.process(io.inputs[id::IN_RUN].voltages[0]) {
            self.transport.toggle_run();
            let at_start = self.transport.current_step_in_pattern() == -1;
            if (clock_level > 1.0 && at_start) || (self.driver_mode && at_start) {
                clock_tick = true;
            }
            if !self.transport.is_running() {
                self.gate_pulse.reset();
            }
        }
        if clock_tick {
            self.transport.advance_step(&self.pattern_data);
        }

        let active = io.inputs[id::IN_RUN].channels() > 0;
        self.run_input_changed = self.run_input_active != active;
        self.run_input_active = active;
        if self.run_input_changed && self.transport.is_running() {
            if self.run_input_active {
                let again = self.gate_pulse.process(0.0);
                self.gate_pulse.reset();
                if again {
                    self.gate_pulse.trigger(PLUGGED_GATE_DURATION);
                }
            } else {
                let remaining = self.gate_pulse.remaining;
                let again = self.gate_pulse.process(0.0) && remaining > 0.0;
                self.gate_pulse.reset();
                if again {
                    self.gate_pulse.trigger(remaining);
                }
            }
        }

        if !self.transport.is_recording() {
            self.voct_in.clear();
            self.gate_in.clear();
            self.retrigger_in.clear();
            self.velocity_in.clear();
        }
        if self.transport.is_recording() && self.transport.is_running() {
            while !self.voct_in.full() {
                self.voct_in.push(io.inputs[id::IN_VOCT].voltages[0]);
            }
            while !self.gate_in.full() {
                self.gate_in.push(io.inputs[id::IN_GATE].voltages[0]);
            }
            while !self.retrigger_in.full() {
                self.retrigger_in.push(io.inputs[id::IN_RETRIGGER].voltages[0]);
            }
            while !self.velocity_in.full() {
                self.velocity_in.push(io.inputs[id::IN_VELOCITY].voltages[0]);
            }
            let d = &mut self.pattern_data;
            let t = &self.transport;
            let pattern = t.current_pattern();
            let measure = t.current_measure(d);
            let sim = t.current_step_in_measure(d);
            if io.inputs[id::IN_VOCT].channels() > 0 {
                let v = self.voct_in.shift();
                d.set_step_pitch(pattern, measure, sim, quantize_pitch(v));
            }
            if io.inputs[id::IN_GATE].channels() > 0 {
                let g = self.gate_in.shift();
                if clock_tick && g < 0.1 {
                    d.set_step_active(pattern, measure, sim, false);
                }
                if g >= 1.0 {
                    d.set_step_active(pattern, measure, sim, true);
                }
            }
            if io.inputs[id::IN_RETRIGGER].channels() > 0 {
                let r = self.retrigger_in.shift();
                if clock_tick && r < 0.1 {
                    d.set_step_retrigger(pattern, measure, sim, false);
                }
                if r >= 1.0 {
                    d.set_step_retrigger(pattern, measure, sim, true);
                }
            }
            if io.inputs[id::IN_VELOCITY].channels() > 0 {
                let v = self.velocity_in.shift();
                if clock_tick {
                    d.set_step_velocity(pattern, measure, sim, 0.0);
                }
                if v > 0.0 {
                    d.increase_step_velocity_to(pattern, measure, sim, rescale(v, 0.0, 10.0, 0.0, 1.0));
                }
            }
        }

        if self.transport.is_running() && clock_tick && !self.transport.is_recording() {
            let d = &self.pattern_data;
            let t = &self.transport;
            if t.is_last_step_of_pattern(d) {
                self.eop_pulse.trigger(1e-3);
            }
            let st = d.step(t.current_pattern(), t.current_measure(d), t.current_step_in_measure(d));
            if st.active {
                if !self.gate_pulse.process(0.0) || st.retrigger {
                    self.retrigger_pulse.trigger(1e-3);
                }
                self.gate_pulse.trigger(if self.run_input_active { PLUGGED_GATE_DURATION } else { UNPLUGGED_GATE_DURATION });
                io.outputs[id::OUT_VELOCITY].set_channels(1);
                io.outputs[id::OUT_VELOCITY].voltages[0] = st.velocity * 10.0;
                io.outputs[id::OUT_VOCT].set_channels(1);
                io.outputs[id::OUT_VOCT].voltages[0] = pitch_to_voct(st.pitch);
            } else {
                self.gate_pulse.reset();
            }
        }

        let dt = args.sample_time * self.divider.division as f32;
        io.outputs[id::OUT_RETRIGGER].set_channels(1);
        io.outputs[id::OUT_RETRIGGER].voltages[0] = if self.retrigger_pulse.process(dt) { 10.0 } else { 0.0 };
        io.outputs[id::OUT_GATE].set_channels(1);
        io.outputs[id::OUT_GATE].voltages[0] = if self.gate_pulse.process(dt) { 10.0 } else { 0.0 };
        if io.outputs[id::OUT_RETRIGGER].channels() == 0 && io.outputs[id::OUT_RETRIGGER].voltages[0] > 0.0 {
            // retrigger unpatched: the gate drops for the trigger's length instead
            io.outputs[id::OUT_GATE].voltages[0] = 0.0;
        }
        io.outputs[id::OUT_EOP].set_channels(1);
        io.outputs[id::OUT_EOP].voltages[0] = if self.eop_pulse.process(dt) { 10.0 } else { 0.0 };

        let gate_in = &io.inputs[id::IN_GATE];
        if gate_in.channels() > 0 && gate_in.voltages[0] > 1.0 {
            if io.inputs[id::IN_VOCT].channels() > 0 {
                io.outputs[id::OUT_VOCT].voltages[0] = io.inputs[id::IN_VOCT].voltages[0];
            }
            if io.outputs[id::OUT_RETRIGGER].channels() == 0 && io.inputs[id::IN_RETRIGGER].channels() > 0 {
                io.outputs[id::OUT_GATE].voltages[0] = io.inputs[id::IN_GATE].voltages[0] - io.inputs[id::IN_RETRIGGER].voltages[0];
            } else {
                io.outputs[id::OUT_GATE].voltages[0] = io.inputs[id::IN_GATE].voltages[0];
            }
            if io.inputs[id::IN_RETRIGGER].channels() > 0 {
                io.outputs[id::OUT_RETRIGGER].voltages[0] = io.inputs[id::IN_RETRIGGER].voltages[0];
            }
            if io.inputs[id::IN_VELOCITY].channels() > 0 {
                io.outputs[id::OUT_VELOCITY].voltages[0] = io.inputs[id::IN_VELOCITY].voltages[0];
            }
        }

        for o in [id::OUT_CLOCK, id::OUT_RESET, id::OUT_PATTERN, id::OUT_RUN, id::OUT_RECORD] {
            io.outputs[o].set_channels(1);
        }
        io.outputs[id::OUT_CLOCK].voltages[0] = io.inputs[id::IN_CLOCK].voltages[0];
        io.outputs[id::OUT_RESET].voltages[0] = io.inputs[id::IN_RESET].voltages[0];
        io.outputs[id::OUT_PATTERN].voltages[0] = self.transport.current_pattern() as f32 * (1.0 / 12.0);
        io.outputs[id::OUT_RUN].voltages[0] = io.inputs[id::IN_RUN].voltages[0];
        io.outputs[id::OUT_RECORD].voltages[0] = io.inputs[id::IN_RECORD].voltages[0];
    }
}
