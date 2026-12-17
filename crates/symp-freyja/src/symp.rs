// SPDX-License-Identifier: GPL-3.0-or-later
//! `SympInstrument` adapter: exposes Freyja to Moan / Project SYMP (`org.symp.freyja`).
//!
//! Every Odin 2 automatable parameter is a SYMP parameter (ids follow [`crate::params::PARAMS`]),
//! and the 260 factory patches are the preset bank.

use alloc::vec::Vec;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

use crate::params::PARAMS;
use crate::patch::{self, OdinPatch, Var};
use crate::presets::FACTORY;
use crate::rack_controls::RACK_CONTROLS;
use crate::synth::{Freyja, MidiEvent, INIT_PATCH};
use crate::tables::{CHIPDRAW_STEPS, SPECDRAW_STEPS, WAVEDRAW_STEPS};

const SCALAR_COUNT: usize = PARAMS.len() + RACK_CONTROLS.len();
const DRAW_STRIDE: usize = WAVEDRAW_STEPS + CHIPDRAW_STEPS + SPECDRAW_STEPS;
const TUNING_START: usize = SCALAR_COUNT + 3 * DRAW_STRIDE;
pub const PARAM_COUNT: usize = TUNING_START + 128;
pub const INIT_PRESET: usize = FACTORY.len();

const fn scalar(index: usize) -> crate::params::OdinParam {
    if index < PARAMS.len() {
        PARAMS[index]
    } else {
        RACK_CONTROLS[index - PARAMS.len()]
    }
}

const fn build_specs() -> [ParamSpec; PARAM_COUNT] {
    let mut out = [ParamSpec::new(0, "", "", 0.0, 1.0, 0.0, "", false); PARAM_COUNT];
    let mut i = 0;
    while i < SCALAR_COUNT {
        let p = scalar(i);
        out[i] = ParamSpec::new(i as u32, p.1, p.2, p.3, p.4, p.5, "", p.6);
        i += 1;
    }
    while i < TUNING_START {
        let location = (i - SCALAR_COUNT) % DRAW_STRIDE;
        let (name, min) = if location < WAVEDRAW_STEPS {
            ("WaveDraw", -1.0)
        } else if location < WAVEDRAW_STEPS + CHIPDRAW_STEPS {
            ("ChipDraw", -1.0)
        } else {
            ("SpecDraw", 0.0)
        };
        out[i] = ParamSpec::new(i as u32, name, "draw", min, 1.0, 0.0, "", false);
        i += 1;
    }
    while i < PARAM_COUNT {
        out[i] = ParamSpec::new(i as u32, "Note frequency", "tuning", -1.0, f32::MAX, 0.0, "Hz", false);
        i += 1;
    }
    out
}

/// SYMP parameter table (same order as [`PARAMS`]).
pub static PARAM_SPECS: [ParamSpec; PARAM_COUNT] = build_specs();

/// Index of an Odin parameter id in the SYMP parameter table.
pub fn param_index(odin_id: &str) -> Option<usize> {
    PARAMS.iter().position(|p| p.0 == odin_id).or_else(|| {
        RACK_CONTROLS.binary_search_by_key(&odin_id, |p| p.0)
            .ok().map(|i| PARAMS.len() + i)
    })
}

/// Parameter identifier for grouping controls in the native rack.
pub fn control_key(index: usize) -> Option<&'static str> {
    (index < SCALAR_COUNT).then(|| scalar(index).0)
}

/// Project-local tuning values. Zero selects ordinary 12-TET, negative disables a key.
pub fn tuning_values_mut(values: &mut [f32]) -> Option<&mut [f32]> {
    values.get_mut(TUNING_START..PARAM_COUNT)
}

/// Parameter IDs for the active Odin oscillator's drawing editor.
pub fn draw_range(oscillator: usize, model: i32) -> Option<core::ops::Range<usize>> {
    if oscillator >= 3 {
        return None;
    }
    let start = SCALAR_COUNT + oscillator * DRAW_STRIDE;
    match model {
        20 => Some(start..start + WAVEDRAW_STEPS),
        21 => Some(start + WAVEDRAW_STEPS..start + WAVEDRAW_STEPS + CHIPDRAW_STEPS),
        22 => Some(start + WAVEDRAW_STEPS + CHIPDRAW_STEPS..start + DRAW_STRIDE),
        _ => None,
    }
}

/// Export the rack's current controls in Odin's native patch format.
pub fn export_patch(values: &[f32], name: &str) -> Option<Vec<u8>> {
    if values.len() != PARAM_COUNT || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut patch = patch::parse(INIT_PATCH)?;
    for (i, &(key, ..)) in PARAMS.iter().enumerate() {
        if matches!(key, "pitchbend" | "modwheel") {
            continue;
        }
        if let Some((_, value)) = patch.params.iter_mut().find(|(id, _)| id == key) {
            *value = values[i];
        } else {
            patch.params.push((alloc::string::String::from(key), values[i]));
        }
    }
    for (node, properties) in &mut patch.nodes {
        if node == "draw" {
            properties.clear();
            for oscillator in 0..3 {
                for (model, field) in [(20, "wavedraw"), (21, "chipdraw"), (22, "specdraw")] {
                    for (offset, i) in draw_range(oscillator, model)?.enumerate() {
                        let key = alloc::format!("osc{}_{field}_values_{offset}", oscillator + 1);
                        properties.push((key, Var::Num(f64::from(values[i]))));
                    }
                }
            }
        } else {
            for (key, value) in properties {
                if key == "patch_name" {
                    *value = Var::Str(alloc::string::String::from(name));
                } else if let Some(i) = param_index(key) {
                    *value = Var::Num(f64::from(values[i]));
                }
            }
        }
    }
    Some(patch.to_bytes())
}

/// SYMP Freyja as a SYMP instrument.
pub struct SympFreyjaEngine {
    synth: Freyja,
    values: [f32; SCALAR_COUNT],
    init_values: [f32; SCALAR_COUNT],
    preset: usize,
    events: Vec<(usize, MidiEvent)>,
}

impl SympFreyjaEngine {
    /// Builds the engine (allocates wavetables: call off the audio thread) and loads preset 0.
    pub fn new(sample_rate: f32) -> Self {
        let mut init_values = [0.0; SCALAR_COUNT];
        for (i, value) in init_values.iter_mut().enumerate() {
            *value = scalar(i).5;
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
        if !bytes.starts_with(b"Odin\0") {
            return false;
        }
        match patch::parse(bytes) {
            Some(p) if !p.params.is_empty() => {
                self.apply(&p);
                true
            }
            _ => false,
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

fn overlay(values: &mut [f32; SCALAR_COUNT], p: &OdinPatch) {
    for node in ["osc", "fx", "lfo", "misc", "mod"] {
        for (key, value) in p.node(node).into_iter().flatten() {
            if let (Some(i), Some(value)) = (param_index(key), value.num()) {
                values[i] = value as f32;
            }
        }
    }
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
        let index = id as usize;
        if let Some(&value) = self.values.get(index) {
            value
        } else if index < TUNING_START {
            let offset = index - SCALAR_COUNT;
            self.synth.draw_point(offset / DRAW_STRIDE, offset % DRAW_STRIDE)
        } else if index < PARAM_COUNT {
            self.synth.tuning_hz[index - TUNING_START]
        } else {
            0.0
        }
    }
    fn set_param(&mut self, id: u32, value: f32) {
        let index = id as usize;
        if let Some(spec) = PARAM_SPECS.get(index).filter(|_| value.is_finite()) {
            let v = spec.clamp(value);
            if index < SCALAR_COUNT {
                if self.values[index] != v {
                    self.values[index] = v;
                    self.synth.set(scalar(index).0, v);
                }
            } else if index < TUNING_START {
                let offset = index - SCALAR_COUNT;
                self.synth.set_draw_point(offset / DRAW_STRIDE, offset % DRAW_STRIDE, v);
            } else {
                self.synth.tuning_hz[index - TUNING_START] = v;
            }
        }
    }
    fn preset_count(&self) -> usize {
        FACTORY.len() + 1
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        if index >= INIT_PRESET {
            return PresetMeta { index: INIT_PRESET, name: "Init Patch", category: "Init", author: "" };
        }
        let (category, name, _) = FACTORY[index];
        PresetMeta { index, name, category, author: author_of(name) }
    }
    /// Parses the factory patch (small allocations): call from the control thread.
    fn load_preset(&mut self, index: usize) {
        let index = index.min(INIT_PRESET);
        self.preset = index;
        let bytes = FACTORY.get(index).map_or(INIT_PATCH, |preset| preset.2);
        if let Some(p) = patch::parse(bytes) {
            self.apply(&p);
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.synth.sample_rate()).abs() > 0.5 {
            // Wavetables are built per sample rate, so this rebuilds the engine (allocates).
            let tuning = self.synth.tuning_hz;
            self.synth = Freyja::new(sr);
            self.synth.tuning_hz = tuning;
            let i = self.preset;
            self.load_preset(i);
        }
    }
    fn set_tempo(&mut self, bpm: f32) {
        self.synth.set_bpm(bpm);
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
        assert_eq!(e.preset_count(), 261);
        assert_eq!(e.preset_meta(INIT_PRESET).name, "Init Patch");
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

    #[test]
    fn native_patch_properties_stay_after_odin_automation() {
        let mut e = SympFreyjaEngine::new(48_000.0);
        e.load_preset(INIT_PRESET);
        assert_eq!(param_index("osc1_oct"), Some(0));
        let oscillator = param_index("osc1_type").unwrap() as u32;
        assert!(oscillator as usize >= PARAMS.len());
        assert_eq!(e.get_param(oscillator), 2.0);
        e.set_param(oscillator, 20.0);
        let point = draw_range(0, 20).unwrap().start as u32 + 17;
        e.set_param(point, -0.75);
        assert_eq!(e.get_param(point), -0.75);
        let route = param_index("source_row_8").unwrap() as u32;
        e.set_param(route, 1000.0);
        assert_eq!(e.get_param(route), 1000.0);
        assert!(!e.load_odin(b"anything else"));
        assert_eq!(e.get_param(route), 1000.0);
        assert!(e.load_odin(INIT_PATCH));
        assert_eq!(e.get_param(route), 0.0);
        assert_ne!(e.get_param(point), -0.75);
    }

    #[test]
    fn rack_patch_preserves_drawings_and_modulation_when_exported() {
        let mut engine = SympFreyjaEngine::new(48_000.0);
        engine.load_preset(INIT_PRESET);
        let shape = draw_range(1, 22).unwrap().start as u32 + 25;
        let model = param_index("osc2_type").unwrap() as u32;
        let lfo_wave = param_index("lfo4_wave").unwrap() as u32;
        let source = param_index("source_row_8").unwrap() as u32;
        let destination = param_index("dest_2_row_8").unwrap() as u32;
        let depth = param_index("amount_1_row_8").unwrap() as u32;
        let fields = [(shape, 0.6), (model, 22.0), (lfo_wave, 22.0), (source, 303.0), (destination, 301.0), (depth, -0.45)];
        for (id, value) in fields {
            engine.set_param(id, value);
        }
        let values: Vec<_> = engine.param_specs().iter().map(|spec| engine.get_param(spec.id)).collect();
        let bytes = export_patch(&values, "Glass Harmonics").unwrap();
        assert_eq!(patch::parse(&bytes).unwrap().name(), Some("Glass Harmonics"));
        engine.load_preset(INIT_PRESET);
        assert!(engine.load_odin(&bytes));
        for (id, value) in fields {
            assert_eq!(engine.get_param(id), value);
        }
    }
}
