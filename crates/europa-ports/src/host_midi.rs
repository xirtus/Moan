// SPDX-License-Identifier: GPL-3.0-or-later
//! Host MIDI: MIDI from Moan to CV (with polyphony modes, MPE, sustain, transport pulses) and CV
//! back to MIDI.
//!
//! Ported from Cardinal `HostMIDI` (Copyright (C) 2021-2024 Filipe Coelho, GPL-3.0-or-later),
//! itself based on VCV Rack Core `MIDI-CV` / `CV-MIDI` and `dsp::MidiGenerator`
//! (Copyright (C) VCV, GPL-3.0-or-later).

use alloc::vec::Vec;

use crate::dsp::digital::PulseGenerator;
use crate::dsp::filter::ExponentialFilter;
use crate::host::{HostBlock, MidiEvent};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ProcessArgs, RackModule};

pub static MIDI_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.midi",
    name: "Host MIDI",
    family: "Host",
    description: "Notes, wheels and transport from Moan as CV, and CV back to MIDI",
    tags: &["host", "midi", "poly"],
    hp: 9,
    params: &[],
    inputs: &["1V/octave pitch", "Gate", "Velocity", "Aftertouch", "Pitchbend", "Mod wheel", "Clock", "Volume", "Pan", "Start trigger", "Stop trigger", "Continue trigger"],
    outputs: &["1V/octave pitch", "Gate", "Velocity", "Aftertouch", "Pitchbend", "Mod wheel", "Retrigger", "Clock", "Clock divider", "Start trigger", "Stop trigger", "Continue trigger"],
    lights: 0,
    origin: Origin { plugin: "Cardinal", model: "HostMIDI", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2021-2024 Filipe Coelho; (C) VCV" },
};

const PITCH: usize = 0;
const GATE: usize = 1;
const VELOCITY: usize = 2;
const AFTERTOUCH: usize = 3;
const PITCHBEND: usize = 4;
const MODWHEEL: usize = 5;
const RETRIGGER: usize = 6;
const START: usize = 9;
const STOP: usize = 10;
const CONTINUE: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PolyMode {
    Rotate = 0,
    Reuse = 1,
    Reset = 2,
    Mpe = 3,
}

impl PolyMode {
    fn from_i64(v: i64) -> Self {
        match v {
            1 => PolyMode::Reuse,
            2 => PolyMode::Reset,
            3 => PolyMode::Mpe,
            _ => PolyMode::Rotate,
        }
    }
}

struct MidiInput {
    event_pos: usize,
    event_frame: u32,
    last_counter: u32,
    was_playing: bool,
    channel: u8,
    pw_range: f32,
    smooth: bool,
    channels: usize,
    poly_mode: PolyMode,
    pedal: bool,
    notes: [u8; 16],
    gates: [bool; 16],
    gates_force_gap: [bool; 16],
    gate_force_gaps: bool,
    velocities: [u8; 16],
    aftertouches: [u8; 16],
    held: Vec<u8>,
    rotate_index: i32,
    pws: [u16; 16],
    mods: [u8; 16],
    pw_filters: [ExponentialFilter; 16],
    mod_filters: [ExponentialFilter; 16],
    start_pulse: PulseGenerator,
    stop_pulse: PulseGenerator,
    continue_pulse: PulseGenerator,
    retrigger: [PulseGenerator; 16],
}

impl MidiInput {
    fn new() -> Self {
        let mut f = ExponentialFilter::default();
        f.set_tau(1.0 / 30.0);
        let mut m = MidiInput {
            event_pos: 0,
            event_frame: 0,
            last_counter: 0,
            was_playing: false,
            channel: 0,
            pw_range: 0.0,
            smooth: false,
            channels: 1,
            poly_mode: PolyMode::Rotate,
            pedal: false,
            notes: [60; 16],
            gates: [false; 16],
            gates_force_gap: [false; 16],
            gate_force_gaps: false,
            velocities: [0; 16],
            aftertouches: [0; 16],
            held: Vec::with_capacity(128),
            rotate_index: -1,
            pws: [8192; 16],
            mods: [0; 16],
            pw_filters: [f; 16],
            mod_filters: [f; 16],
            start_pulse: PulseGenerator::default(),
            stop_pulse: PulseGenerator::default(),
            continue_pulse: PulseGenerator::default(),
            retrigger: [PulseGenerator::default(); 16],
        };
        m.reset();
        m
    }

    fn reset(&mut self) {
        self.event_pos = 0;
        self.event_frame = 0;
        self.last_counter = 0;
        self.was_playing = false;
        self.channel = 0;
        self.smooth = false;
        self.channels = 1;
        self.poly_mode = PolyMode::Rotate;
        self.pw_range = 0.0;
        self.gate_force_gaps = false;
        self.panic(true);
    }

    fn panic(&mut self, reset_pitch: bool) {
        for c in 0..16 {
            self.notes[c] = 60;
            self.gates[c] = false;
            self.gates_force_gap[c] = false;
            self.velocities[c] = 0;
            self.aftertouches[c] = 0;
            self.pw_filters[c].reset();
            self.mod_filters[c].reset();
        }
        if reset_pitch {
            for c in 0..16 {
                self.pws[c] = 8192;
                self.mods[c] = 0;
            }
        }
        self.pedal = false;
        self.rotate_index = -1;
        self.held.clear();
    }

    fn set_channels(&mut self, n: usize) {
        if n != self.channels {
            self.channels = n;
            self.panic(true);
        }
    }

    /// Returns true on the first frame of a host block.
    fn process(&mut self, args: &ProcessArgs, io: &mut ModuleIo, host: &HostBlock, bypassed: bool) -> bool {
        let changed = self.last_counter != host.process_counter;
        if changed {
            self.last_counter = host.process_counter;
            self.event_pos = 0;
            if bypassed {
                self.event_frame = 1;
                return true;
            }
            self.event_frame = 0;
            let t = &host.transport;
            if t.playing {
                if !self.was_playing {
                    self.was_playing = true;
                    if t.frame == 0 {
                        self.start_pulse.trigger(1e-3);
                    }
                    self.continue_pulse.trigger(1e-3);
                }
            } else if self.was_playing {
                self.was_playing = false;
                self.stop_pulse.trigger(1e-3);
            }
        } else if bypassed {
            self.event_frame += 1;
            return false;
        }

        while let Some(ev) = host.midi_in.get(self.event_pos) {
            if ev.frame > self.event_frame {
                break;
            }
            self.event_pos += 1;
            if ev.len == 0 {
                continue;
            }
            if self.channel != 0 && ev.data[0] < 0xF0 && (ev.data[0] & 0x0F) != self.channel - 1 {
                continue;
            }
            self.process_message(ev.data);
        }
        self.event_frame += 1;

        let wheel_channels = if self.poly_mode == PolyMode::Mpe { 16 } else { 1 };
        let mut pw_values = [0.0f32; 16];
        io.outputs[PITCHBEND].set_channels(wheel_channels);
        io.outputs[MODWHEEL].set_channels(wheel_channels);
        for c in 0..wheel_channels {
            let mut pw = (self.pws[c] as i16 as i32 - 8192) as f32 / 8191.0;
            pw = crate::dsp::clamp(pw, -1.0, 1.0);
            if self.smooth {
                pw = self.pw_filters[c].process(args.sample_time, pw);
            } else {
                self.pw_filters[c].out = pw;
            }
            pw_values[c] = pw;
            io.outputs[PITCHBEND].set_voltage(pw * 5.0, c);
            let mut m = self.mods[c] as f32 / 127.0;
            m = crate::dsp::clamp(m, 0.0, 1.0);
            if self.smooth {
                m = self.mod_filters[c].process(args.sample_time, m);
            } else {
                self.mod_filters[c].out = m;
            }
            io.outputs[MODWHEEL].set_voltage(m * 10.0, c);
        }

        let ch = self.channels;
        for p in [PITCH, GATE, VELOCITY, AFTERTOUCH, RETRIGGER] {
            io.outputs[p].set_channels(ch);
        }
        for c in 0..ch {
            let pw = pw_values[if self.poly_mode == PolyMode::Mpe { c } else { 0 }];
            let pitch = (self.notes[c] as f32 - 60.0 + pw * self.pw_range) / 12.0;
            io.outputs[PITCH].set_voltage(pitch, c);
            io.outputs[GATE].set_voltage(if self.gates[c] && !self.gates_force_gap[c] { 10.0 } else { 0.0 }, c);
            io.outputs[VELOCITY].set_voltage(crate::dsp::rescale(self.velocities[c] as f32, 0.0, 127.0, 0.0, 10.0), c);
            io.outputs[AFTERTOUCH].set_voltage(crate::dsp::rescale(self.aftertouches[c] as f32, 0.0, 127.0, 0.0, 10.0), c);
            io.outputs[RETRIGGER].set_voltage(if self.retrigger[c].process(args.sample_time) { 10.0 } else { 0.0 }, c);
            self.gates_force_gap[c] = false;
        }
        io.outputs[START].set_voltage(if self.start_pulse.process(args.sample_time) { 10.0 } else { 0.0 }, 0);
        io.outputs[STOP].set_voltage(if self.stop_pulse.process(args.sample_time) { 10.0 } else { 0.0 }, 0);
        io.outputs[CONTINUE].set_voltage(if self.continue_pulse.process(args.sample_time) { 10.0 } else { 0.0 }, 0);
        changed
    }

    fn process_message(&mut self, d: [u8; 3]) {
        let (status, chan, note, value) = (d[0] >> 4, d[0] & 0x0F, d[1], d[2]);
        match status {
            0x8 => self.release_note(note),
            0x9 => {
                if value > 0 {
                    let c = self.press_note(note, chan as usize);
                    self.velocities[c] = value;
                } else {
                    self.release_note(note);
                }
            }
            0xa => {
                for c in 0..16 {
                    if self.notes[c] == note {
                        self.aftertouches[c] = value;
                    }
                }
            }
            0xb => match note {
                0x01 => {
                    let c = if self.poly_mode == PolyMode::Mpe { chan as usize } else { 0 };
                    self.mods[c] = value;
                }
                0x40 => {
                    if value >= 64 {
                        self.pedal = true;
                    } else {
                        self.release_pedal();
                    }
                }
                0x7b => {
                    if value == 0 {
                        self.panic(false);
                    }
                }
                _ => {}
            },
            0xd => {
                if self.poly_mode == PolyMode::Mpe {
                    self.aftertouches[chan as usize] = note;
                } else {
                    self.aftertouches = [note; 16];
                }
            }
            0xe => {
                let c = if self.poly_mode == PolyMode::Mpe { chan as usize } else { 0 };
                self.pws[c] = ((value as u16) << 7) | note as u16;
            }
            0xf => match chan {
                0xa => self.start_pulse.trigger(1e-3),
                0xb => self.continue_pulse.trigger(1e-3),
                0xc => self.stop_pulse.trigger(1e-3),
                _ => {}
            },
            _ => {}
        }
    }

    fn assign_channel(&mut self, note: u8) -> usize {
        if self.channels == 1 {
            return 0;
        }
        let n = self.channels as i32;
        let rotate = |s: &mut Self| {
            for _ in 0..n {
                s.rotate_index += 1;
                if s.rotate_index >= n {
                    s.rotate_index = 0;
                }
                if !s.gates[s.rotate_index as usize] {
                    return s.rotate_index as usize;
                }
            }
            s.rotate_index += 1;
            if s.rotate_index >= n {
                s.rotate_index = 0;
            }
            s.rotate_index as usize
        };
        match self.poly_mode {
            PolyMode::Reuse => {
                if let Some(c) = (0..self.channels).find(|&c| self.notes[c] == note) {
                    return c;
                }
                rotate(self)
            }
            PolyMode::Rotate => rotate(self),
            PolyMode::Reset => (0..self.channels).find(|&c| !self.gates[c]).unwrap_or(self.channels - 1),
            PolyMode::Mpe => 0,
        }
    }

    fn press_note(&mut self, note: u8, msg_channel: usize) -> usize {
        if let Some(i) = self.held.iter().position(|&n| n == note) {
            self.held.remove(i);
        }
        self.held.push(note);
        let c = if self.poly_mode == PolyMode::Mpe { msg_channel } else { self.assign_channel(note) };
        self.notes[c] = note;
        self.gates[c] = true;
        self.retrigger[c].trigger(1e-3);
        c
    }

    fn release_note(&mut self, note: u8) {
        if let Some(i) = self.held.iter().position(|&n| n == note) {
            self.held.remove(i);
        }
        if self.pedal {
            return;
        }
        for c in 0..self.channels {
            if self.notes[c] == note {
                self.gates[c] = false;
                self.gates_force_gap[c] = self.gate_force_gaps;
            }
        }
        if self.channels == 1 && note == self.notes[0] {
            if let Some(&last) = self.held.last() {
                self.notes[0] = last;
                self.gates[0] = true;
            }
        }
    }

    fn release_pedal(&mut self) {
        if !self.pedal {
            return;
        }
        self.pedal = false;
        if self.channels == 1 {
            if let Some(&last) = self.held.last() {
                self.notes[0] = last;
            }
        } else {
            for c in 0..self.channels {
                if !self.gates[c] {
                    continue;
                }
                self.gates[c] = self.held.contains(&self.notes[c]);
            }
        }
    }
}

/// Rack `dsp::MidiGenerator<16>` writing to the host's MIDI out.
struct MidiOutput {
    channel: u8,
    frame: i64,
    vels: [i8; 16],
    notes: [i8; 16],
    gates: [bool; 16],
    key_pressures: [i8; 16],
    ccs: [i8; 128],
    pw: i16,
    start: bool,
    stop: bool,
    cont: bool,
    conn: [bool; 8],
}

impl MidiOutput {
    fn new() -> Self {
        let mut m = MidiOutput { channel: 0, frame: -1, vels: [100; 16], notes: [60; 16], gates: [false; 16], key_pressures: [-1; 16], ccs: [-1; 128], pw: 0x2000, start: false, stop: false, cont: false, conn: [false; 8] };
        m.reset();
        m
    }
    fn reset(&mut self) {
        self.vels = [100; 16];
        self.notes = [60; 16];
        self.gates = [false; 16];
        self.key_pressures = [-1; 16];
        self.ccs = [-1; 128];
        self.pw = 0x2000;
        self.start = false;
        self.stop = false;
        self.cont = false;
    }
    /// Cardinal `writeMidiMessage`.
    fn send(&self, host: &mut HostBlock, bytes: &[u8]) {
        if host.bypassed || self.frame < 0 {
            return;
        }
        let size = match bytes[0] & 0xF0 {
            0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 3,
            0xC0 | 0xD0 => 2,
            0xF0 => match bytes[0] & 0x0F {
                0x1 | 0x2 | 0x3 | 0xE => 3,
                0x6 | 0x8 | 0xA | 0xB | 0xC | 0xF => 1,
                _ => return,
            },
            _ => return,
        };
        if bytes.len() < size {
            return;
        }
        let mut data = [0u8; 3];
        data[..size].copy_from_slice(&bytes[..size]);
        if self.channel != 0 && data[0] < 0xF0 {
            data[0] |= self.channel & 0x0F;
        }
        host.midi_out.push(MidiEvent { frame: self.frame as u32, data, len: size as u8 });
    }
    fn set_note_gate(&mut self, host: &mut HostBlock, note: i8, gate: bool, c: usize) {
        let changed = gate && self.gates[c] && note != self.notes[c];
        let enabled = gate && !self.gates[c];
        let disabled = !gate && self.gates[c];
        if changed || disabled {
            self.send(host, &[0x80, self.notes[c] as u8, self.vels[c] as u8]);
        }
        if changed || enabled {
            self.send(host, &[0x90, note as u8, self.vels[c] as u8]);
        }
        self.notes[c] = note;
        self.gates[c] = gate;
    }
    fn set_key_pressure(&mut self, host: &mut HostBlock, v: i8, c: usize) {
        if self.key_pressures[c] == v {
            return;
        }
        self.key_pressures[c] = v;
        self.send(host, &[0xa0, self.notes[c] as u8, v as u8]);
    }
    fn set_cc(&mut self, host: &mut HostBlock, v: i8, id: usize) {
        if self.ccs[id] == v {
            return;
        }
        self.ccs[id] = v;
        self.send(host, &[0xb0, id as u8, v as u8]);
    }
    fn set_pitch_wheel(&mut self, host: &mut HostBlock, pw: i16) {
        if self.pw == pw {
            return;
        }
        self.pw = pw;
        self.send(host, &[0xe0, (pw & 0x7f) as u8, ((pw >> 7) & 0x7f) as u8]);
    }
    fn set_transport(&mut self, host: &mut HostBlock, which: usize, on: bool) {
        let (state, code) = match which {
            0 => (&mut self.start, 0xfa),
            1 => (&mut self.stop, 0xfc),
            _ => (&mut self.cont, 0xfb),
        };
        if *state == on {
            return;
        }
        *state = on;
        if on {
            self.send(host, &[code]);
        }
    }
}

pub struct HostMidi {
    input: MidiInput,
    output: MidiOutput,
}

impl Default for HostMidi {
    fn default() -> Self {
        HostMidi { input: MidiInput::new(), output: MidiOutput::new() }
    }
}

impl RackModule for HostMidi {
    fn spec(&self) -> &'static ModuleSpec {
        &MIDI_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.input.reset();
        self.output.reset();
        self.output.channel = 0;
    }
    fn process_terminal_input(&mut self, io: &mut ModuleIo, args: &ProcessArgs, host: &mut HostBlock, _k: usize, bypassed: bool) {
        if self.input.process(args, io, host, bypassed) {
            self.output.frame = 0;
            for (i, p) in [1usize, 2, 3, 4, 5, 9, 10, 11].iter().enumerate() {
                self.output.conn[i] = io.inputs[*p].is_connected();
            }
        } else {
            self.output.frame += 1;
        }
    }
    fn process_terminal_output(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, host: &mut HostBlock, _k: usize, bypassed: bool) {
        if bypassed {
            return;
        }
        let [gate, vel, aft, pb, mw, start, stop, cont] = self.output.conn;
        let o = &mut self.output;
        for c in 0..io.inputs[0].channels() {
            if vel {
                let n = 10.0 * 100.0 / 127.0;
                o.vels[c] = ((io.inputs[2].normal_poly_voltage(n, c) / 10.0 * 127.0 + 0.5) as i32).clamp(0, 127) as i8;
            } else {
                o.vels[c] = 100;
            }
            let note = ((io.inputs[0].voltage(c) * 12.0 + 60.5) as i32).clamp(0, 127) as i8;
            let g = if gate { io.inputs[1].poly_voltage(c) >= 1.0 } else { false };
            o.set_note_gate(host, note, g, c);
            let a = if aft { ((io.inputs[3].poly_voltage(c) / 10.0 * 127.0 + 0.5) as i32).clamp(0, 127) as i8 } else { 0 };
            o.set_key_pressure(host, a, c);
        }
        let p = if pb { (((io.inputs[4].voltage(0) + 5.0) / 10.0 * 16383.0 + 0.5) as i32).clamp(0, 16383) as i16 } else { 0 };
        o.set_pitch_wheel(host, p);
        let m = if mw { ((io.inputs[5].voltage(0) / 10.0 * 127.0 + 0.5) as i32).clamp(0, 127) as i8 } else { 0 };
        o.set_cc(host, m, 0x01);
        o.set_transport(host, 0, start && io.inputs[9].voltage(0) >= 1.0);
        o.set_transport(host, 1, stop && io.inputs[10].voltage(0) >= 1.0);
        o.set_transport(host, 2, cont && io.inputs[11].voltage(0) >= 1.0);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let i = &mut self.input;
        i.pw_range = j.get("pwRange").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        if let Some(v) = j.get("smooth").and_then(|v| v.as_bool()) {
            i.smooth = v;
        }
        if let Some(v) = j.get("forceGateGaps").and_then(|v| v.as_bool()) {
            i.gate_force_gaps = v;
        }
        if let Some(v) = j.get("channels").and_then(|v| v.as_i64()) {
            i.set_channels(v.clamp(1, 16) as usize);
        }
        if let Some(v) = j.get("polyMode").and_then(|v| v.as_i64()) {
            i.poly_mode = PolyMode::from_i64(v);
        }
        if let Some(v) = j.get("lastPitch").and_then(|v| v.as_i64()) {
            i.pws[0] = v as u16;
        }
        if let Some(v) = j.get("lastMod").and_then(|v| v.as_i64()) {
            i.mods[0] = v as u8;
        }
        if let Some(v) = j.get("inputChannel").and_then(|v| v.as_i64()) {
            i.channel = v as u8;
        }
        if let Some(v) = j.get("outputChannel").and_then(|v| v.as_i64()) {
            self.output.channel = (v & 0x0F) as u8;
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let i = &self.input;
        let mut j = serde_json::json!({
            "pwRange": i.pw_range, "smooth": i.smooth, "forceGateGaps": i.gate_force_gaps,
            "channels": i.channels, "polyMode": i.poly_mode as i64,
            "inputChannel": i.channel, "outputChannel": self.output.channel,
        });
        if i.poly_mode != PolyMode::Mpe {
            j["lastPitch"] = i.pws[0].into();
            j["lastMod"] = i.mods[0].into();
        }
        Some(j)
    }
}
