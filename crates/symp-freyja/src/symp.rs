// SPDX-License-Identifier: GPL-3.0-or-later
//! `SympInstrument` adapter: exposes Freyja to Moan / Project SYMP (`org.symp.freyja`).
//!
//! Every Odin 2 automatable parameter is a SYMP parameter (ids follow [`crate::params::PARAMS`]),
//! and the 260 factory patches are the preset bank.

use alloc::vec::Vec;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

use crate::params::PARAMS;
use crate::patch::{self, OdinPatch};
use crate::presets::FACTORY;
use crate::synth::{Freyja, MidiEvent, INIT_PATCH};

/// Number of automatable parameters.
pub const PARAM_COUNT: usize = PARAMS.len();

const fn build_specs() -> [ParamSpec; PARAM_COUNT] {
    let mut out = [ParamSpec::new(0, "", "", 0.0, 1.0, 0.0, "", false); PARAM_COUNT];
    let mut i = 0;
    while i < PARAM_COUNT {
        let p = PARAMS[i];
        out[i] = ParamSpec::new(i as u32, p.1, p.2, p.3, p.4, p.5, "", p.6);
        i += 1;
    }
    out
}

/// SYMP parameter table (same order as [`PARAMS`]).
pub static PARAM_SPECS: [ParamSpec; PARAM_COUNT] = build_specs();

/// Index of an Odin parameter id in the SYMP parameter table.
pub fn param_index(odin_id: &str) -> Option<usize> {
    PARAMS.iter().position(|p| p.0 == odin_id)
}

/// SYMP Freyja as a SYMP instrument.
pub struct SympFreyjaEngine {
    synth: Freyja,
    values: [f32; PARAM_COUNT],
    init_values: [f32; PARAM_COUNT],
    preset: usize,
    events: Vec<(usize, MidiEvent)>,
}

impl SympFreyjaEngine {
    /// Builds the engine (allocates wavetables: call off the audio thread) and loads preset 0.
    pub fn new(sample_rate: f32) -> Self {
        let mut init_values = [0.0; PARAM_COUNT];
        for (i, p) in PARAMS.iter().enumerate() {
            init_values[i] = p.5;
        }
        if let Some(init) = patch::parse(INIT_PATCH) {
            overlay(&mut init_values, &init);
        }
        let mut e = SympFreyjaEngine {
            synth: Freyja::new(sample_rate),
            values: init_values,
            init_values,
            preset: 0,
            events: Vec::with_capacity(1024),
        };
        e.load_preset(0);
        e
    }

    /// Load any `.odin` patch (e.g. a user file). Returns false if it can't be parsed.
    pub fn load_odin(&mut self, bytes: &[u8]) -> bool {
        match patch::parse(bytes) {
            Some(p) => {
                self.apply(&p);
                true
            }
            None => false,
        }
    }

    fn apply(&mut self, p: &OdinPatch) {
        self.synth.load_patch(p);
        self.values = self.init_values;
        overlay(&mut self.values, p);
    }

    /// The engine itself, for UIs that need more than parameters (draw tables, patch name...).
    pub fn synth(&mut self) -> &mut Freyja {
        &mut self.synth
    }
}

fn overlay(values: &mut [f32; PARAM_COUNT], p: &OdinPatch) {
    for (id, v) in &p.params {
        if let Some(i) = param_index(id) {
            values[i] = *v;
        }
    }
}

impl SympInstrument for SympFreyjaEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.freyja"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Freyja"
    }
    fn category(&self) -> &'static str {
        "Synth"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }
    fn get_param(&self, id: u32) -> f32 {
        self.values.get(id as usize).copied().unwrap_or(0.0)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = PARAM_SPECS.get(id as usize) {
            let v = spec.clamp(value);
            self.values[id as usize] = v;
            self.synth.set(PARAMS[id as usize].0, v);
        }
    }
    fn preset_count(&self) -> usize {
        FACTORY.len()
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let index = index.min(FACTORY.len() - 1);
        let (category, name, _) = FACTORY[index];
        PresetMeta { index, name, category, author: author_of(name) }
    }
    /// Parses the factory patch (small allocations): call from the control thread.
    fn load_preset(&mut self, index: usize) {
        let index = index.min(FACTORY.len() - 1);
        self.preset = index;
        if let Some(p) = patch::parse(FACTORY[index].2) {
            self.apply(&p);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.synth.sample_rate()).abs() > 0.5 {
            // Wavetables are built per sample rate, so this rebuilds the engine (allocates).
            self.synth = Freyja::new(sr);
            let i = self.preset;
            self.load_preset(i);
        }
    }
    fn reset(&mut self) {
        self.synth.reset_engine();
    }
    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len().min(out_r.len());
        self.events.clear();
        for ev in events {
            let at = (ev.sample_offset as usize).min(len.saturating_sub(1));
            let m = match ev.kind {
                SympEventKind::NoteOn { note, velocity } => {
                    let v = if velocity <= 1.0 { velocity * 127.0 } else { velocity };
                    let v = (libm::roundf(v) as i32).clamp(1, 127) as u8;
                    MidiEvent::NoteOn { note, velocity: v }
                }
                SympEventKind::NoteOff { note } => MidiEvent::NoteOff { note },
                SympEventKind::PitchBend { semitones } => {
                    let range = self.synth.pitchbend_amount().max(1e-3);
                    let w = (semitones / range).clamp(-1.0, 1.0);
                    MidiEvent::PitchWheel(libm::roundf(8192.0 + w * 8191.0) as u16)
                }
                SympEventKind::ControlChange { cc, value } => {
                    let v7 = if value <= 1.0 { libm::roundf(value * 127.0) } else { libm::roundf(value) };
                    let v7 = v7.clamp(0.0, 127.0) as u8;
                    match cc {
                        1 => MidiEvent::ModWheel(v7),
                        2 => MidiEvent::Breath(v7),
                        64 => MidiEvent::Sustain(v7 >= 64),
                        67 => MidiEvent::SoftPedal(v7 >= 64),
                        120 | 123 => MidiEvent::AllNotesOff,
                        _ => continue,
                    }
                }
                SympEventKind::ChannelPressure { pressure } => {
                    MidiEvent::ChannelPressure(libm::roundf(pressure.clamp(0.0, 1.0) * 127.0) as u8)
                }
                SympEventKind::ParamSet { .. } => continue,
                _ => continue,
            };
            if self.events.len() < self.events.capacity() {
                self.events.push((at, m));
            }
        }
        self.synth.process(&mut out_l[..len], &mut out_r[..len], &self.events);
    }
}

/// Patch authors are tagged in brackets in Odin's factory names, e.g. "Pluck [RS]".
fn author_of(name: &'static str) -> &'static str {
    match (name.rfind('['), name.rfind(']')) {
        (Some(a), Some(b)) if b > a + 1 => &name[a + 1..b],
        _ => "Odin 2 factory",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_plays_every_preset() {
        let mut e = SympFreyjaEngine::new(48_000.0);
        assert_eq!(e.preset_count(), 260);
        let (mut l, mut r) = (alloc::vec![0.0f32; 512], alloc::vec![0.0f32; 512]);
        for i in 0..e.preset_count() {
            e.load_preset(i);
            let on = [SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 0.8 } }];
            e.process(&on, &mut l, &mut r);
            for _ in 0..8 {
                e.process(&[], &mut l, &mut r);
            }
            assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()), "{}", e.preset_meta(i).name);
            e.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::ControlChange { cc: 123, value: 0.0 } }], &mut l, &mut r);
        }
    }

    #[test]
    fn usable_from_moan() {
        // moan-symp boxes instruments as `Box<dyn SympInstrument + Send>`.
        fn boxed<T: SympInstrument + Send + 'static>(t: T) -> alloc::boxed::Box<dyn SympInstrument + Send> {
            alloc::boxed::Box::new(t)
        }
        let b = boxed(SympFreyjaEngine::new(44_100.0));
        assert_eq!(b.instrument_id(), "org.symp.freyja");
        assert_eq!(b.param_specs().len(), PARAM_COUNT);
    }

    #[test]
    fn params_round_trip() {
        let mut e = SympFreyjaEngine::new(48_000.0);
        let i = param_index("fil1_freq").unwrap() as u32;
        e.set_param(i, 1234.0);
        assert_eq!(e.get_param(i), 1234.0);
        e.set_param(i, 1e9);
        assert_eq!(e.get_param(i), PARAM_SPECS[i as usize].max);
    }
}
