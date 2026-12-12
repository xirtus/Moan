// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust, zero-external-dependency `#![no_std]` + `alloc` VCV Rack / Cardinal `.vcv`
//! JSON patch importer for EuropaRack (`moan-modular`).
//!
//! Parses standard VCV Rack / Cardinal JSON (`modules` and `cables`) and maps common
//! Fundamental, Cardinal, and open-source Eurorack models into a compiled [`PatchGraph`].

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::graph::{Error as GraphError, NodeId, PatchGraph};
use crate::modules::ModuleKind;

/// Summary of a VCV Rack / Cardinal `.vcv` JSON patch import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcvImportReport {
    pub nodes_mapped: usize,
    pub cables_mapped: usize,
    pub unmapped_models: Vec<String>,
}

/// Error returned when parsing or compiling a `.vcv` JSON patch fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VcvImportError {
    InvalidJson(String),
    MissingModulesArray,
    Graph(GraphError),
}

impl From<GraphError> for VcvImportError {
    fn from(e: GraphError) -> Self {
        Self::Graph(e)
    }
}

/// Maps a VCV Rack / Cardinal `(plugin, model)` pair to an EuropaRack [`ModuleKind`].
pub fn map_vcv_model(plugin: &str, model: &str) -> Option<ModuleKind> {
    let m = model.trim();
    let _p = plugin.trim();
    match m {
        "VCO" | "VCO-1" | "VCO-2" | "VCO2" | "Oscillator" => Some(ModuleKind::AnalogVco),
        "VCF" | "Ladder" | "LadderVCF" | "Filter" => Some(ModuleKind::LadderVcf),
        "SVF" | "StateVariableFilter" | "MultimodeFilter" => Some(ModuleKind::StateVariableVcf),
        "ADSR" | "EG" | "Envelope" | "Env" => Some(ModuleKind::PolyAdsr),
        "LFO" | "LFO-1" | "LFO-2" | "LFO2" => Some(ModuleKind::TempoLfo),
        "VCA" | "VCA-1" | "VCA-2" | "VCMixer" | "Mixer" | "Mix" => Some(ModuleKind::PolyVca),
        "Delay" | "StereoDelay" | "Chronoblob" => Some(ModuleKind::StereoDelay),
        "Reverb" | "Plateau" | "Freeverb" | "StereoReverb" => {
            Some(ModuleKind::StereoGranularReverb)
        }
        "AudioInterface" | "AudioInterface2" | "AudioInterface64" | "Audio-2" | "Audio-8"
        | "Audio-16" | "HostAudio2" | "HostAudio8" => Some(ModuleKind::MasterOut),
        "MIDI-CV" | "MIDIToCVInterface" | "HostMIDI" | "MidiToCv" => Some(ModuleKind::PolyMidiToCv),
        "Plaits" | "MacroOscillator2" => Some(ModuleKind::MacroOscillatorII),
        "Braids" | "MacroOscillator" => Some(ModuleKind::MacroOscillatorI),
        "Rings" | "Resonator" => Some(ModuleKind::SympatheticModalResonator),
        "Elements" | "ModalSynthesizer" => Some(ModuleKind::PhysicalVoiceExciter),
        "Clouds" | "TextureSynthesizer" => Some(ModuleKind::TextureGranularI),
        "Beads" => Some(ModuleKind::TextureGranularII),
        "Wavefolder" | "Fold" | "Folder" => Some(ModuleKind::Wavefolder),
        "LPG" | "LowPassGate" | "DualLPG" => Some(ModuleKind::DualVactrolLpg),
        "Clock" | "Clocked" | "ClockDivider" => Some(ModuleKind::ClockDivider),
        "Euclidean" | "EuclideanSeq" => Some(ModuleKind::EuclideanSeq),
        "Turing" | "TuringMachine" | "Quantizer" => Some(ModuleKind::TuringQuantizer),
        _ => None,
    }
}

/// Imports a VCV Rack / Cardinal `.vcv` JSON document into a compiled EuropaRack [`PatchGraph`].
pub fn import_vcv_json(json: &str) -> Result<(PatchGraph, VcvImportReport), VcvImportError> {
    let root = parse_json(json).map_err(VcvImportError::InvalidJson)?;
    let modules_val = root
        .get("modules")
        .and_then(JsonValue::as_array)
        .ok_or(VcvImportError::MissingModulesArray)?;

    let mut graph = PatchGraph::new();
    let mut id_map: BTreeMap<i64, (NodeId, ModuleKind)> = BTreeMap::new();
    let mut unmapped_models = Vec::new();
    let mut nodes_mapped = 0usize;

    for mval in modules_val {
        let Some(id) = mval.get("id").and_then(JsonValue::as_i64) else {
            continue;
        };
        let plugin = mval
            .get("plugin")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        let model = mval.get("model").and_then(JsonValue::as_str).unwrap_or("");

        let Some(kind) = map_vcv_model(plugin, model) else {
            if !model.is_empty() {
                unmapped_models.push(if plugin.is_empty() {
                    model.to_string()
                } else {
                    format!("{plugin}:{model}")
                });
            }
            continue;
        };

        let node_id = graph.add_module(kind)?;
        id_map.insert(id, (node_id, kind));
        nodes_mapped += 1;

        if let Some(params) = mval.get("params").and_then(JsonValue::as_array) {
            if let Some(node) = graph.find_node_mut(node_id) {
                let max_params = node.module.param_count();
                for pval in params {
                    let pid = pval
                        .get("id")
                        .and_then(JsonValue::as_i64)
                        .and_then(|v| usize::try_from(v).ok());
                    let val = pval
                        .get("value")
                        .and_then(JsonValue::as_f64)
                        .map(|v| v as f32);
                    if let (Some(pid), Some(v)) = (pid, val) {
                        if pid < max_params && v.is_finite() {
                            node.module.set_param(pid, v);
                        }
                    }
                }
            }
        }
    }

    let mut cables_mapped = 0usize;
    let mut seen_cables: Vec<(NodeId, u8, NodeId, u8)> = Vec::new();

    if let Some(cables_val) = root.get("cables").and_then(JsonValue::as_array) {
        for cval in cables_val {
            let Some(out_mod) = cval.get("outputModuleId").and_then(JsonValue::as_i64) else {
                continue;
            };
            let Some(in_mod) = cval.get("inputModuleId").and_then(JsonValue::as_i64) else {
                continue;
            };
            let out_port_raw = cval
                .get("outputId")
                .and_then(JsonValue::as_i64)
                .unwrap_or(0)
                .max(0) as usize;
            let in_port_raw = cval
                .get("inputId")
                .and_then(JsonValue::as_i64)
                .unwrap_or(0)
                .max(0) as usize;

            let Some(&(src_node, _)) = id_map.get(&out_mod) else {
                continue;
            };
            let Some(&(dst_node, dst_kind)) = id_map.get(&in_mod) else {
                continue;
            };

            let src_out_count = graph
                .find_node(src_node)
                .map_or(0, |n| n.module.outputs().len());
            let dst_in_count = graph
                .find_node(dst_node)
                .map_or(0, |n| n.module.inputs().len());
            if src_out_count == 0 || dst_in_count == 0 {
                continue;
            }

            let src_port = out_port_raw.min(src_out_count - 1) as u8;
            // MasterOut has 1 stereo input port (id 0); both VCV Audio L (0) and R (1) map to 0.
            let dst_port = if dst_kind == ModuleKind::MasterOut {
                0u8
            } else {
                in_port_raw.min(dst_in_count - 1) as u8
            };

            let key = (src_node, src_port, dst_node, dst_port);
            if seen_cables.contains(&key) {
                continue;
            }
            if graph
                .connect(src_node, src_port, dst_node, dst_port, None, None)
                .is_ok()
            {
                seen_cables.push(key);
                cables_mapped += 1;
            }
        }
    }

    graph.compile()?;

    Ok((
        graph,
        VcvImportReport {
            nodes_mapped,
            cables_mapped,
            unmapped_models,
        },
    ))
}

// ============================================================================
// Minimal zero-external-dep `#![no_std]` + `alloc` recursive-descent JSON parser
// ============================================================================

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(v) => Some(v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            JsonValue::Number(n) if n.is_finite() => Some(*n as i64),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

fn parse_json(src: &str) -> Result<JsonValue, String> {
    let mut p = JsonParser {
        bytes: src.as_bytes(),
        pos: 0,
    };
    let val = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("trailing characters at byte {}", p.pos));
    }
    Ok(val)
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => self.expect_lit(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(c) => Err(format!("unexpected byte '{}' at {}", c as char, self.pos)),
            None => Err("unexpected end of JSON".to_string()),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let val = self.parse_value()?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| "unterminated string escape".to_string())?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("short \\u escape".to_string());
                            }
                            let hex = core::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| "invalid utf8 in \\u escape".to_string())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| "invalid hex in \\u escape".to_string())?;
                            self.pos += 4;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                        _ => return Err(format!("unknown escape '\\{}'", esc as char)),
                    }
                }
                _ => {
                    // Decode UTF-8 byte sequence safely.
                    let start = self.pos - 1;
                    let width = utf8_char_width(b);
                    let end = (start + width).min(self.bytes.len());
                    let s = core::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| "invalid utf-8 in JSON string".to_string())?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = core::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number utf8".to_string())?;
        let n = s
            .parse::<f64>()
            .map_err(|_| format!("invalid number '{s}'"))?;
        Ok(JsonValue::Number(n))
    }
}

#[inline]
fn utf8_char_width(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::RATE;
    use moan_core::midi::Note;

    #[test]
    fn vcv_json_imports_4_module_patch_and_renders_finite_bounded_audio() {
        // Standard VCV Rack / Cardinal JSON patch:
        // MIDI-CV -> VCO -> VCF -> VCA -> Audio-8, with ADSR modulating VCF + VCA,
        // plus one unmapped module to verify VcvImportReport::unmapped_models.
        let vcv_json = r#"{
            "version": "2.5.2",
            "modules": [
                { "id": 1, "plugin": "Core", "model": "MIDI-CV", "params": [] },
                { "id": 2, "plugin": "Fundamental", "model": "VCO", "params": [] },
                { "id": 3, "plugin": "Fundamental", "model": "VCF", "params": [
                    { "id": 0, "value": 1800.0 },
                    { "id": 1, "value": 0.45 },
                    { "id": 2, "value": 1.8 }
                ]},
                { "id": 4, "plugin": "Fundamental", "model": "ADSR", "params": [
                    { "id": 0, "value": 4.0 },
                    { "id": 1, "value": 120.0 },
                    { "id": 2, "value": 0.7 },
                    { "id": 3, "value": 150.0 }
                ]},
                { "id": 5, "plugin": "Fundamental", "model": "VCA", "params": [] },
                { "id": 6, "plugin": "Core", "model": "Audio-8", "params": [
                    { "id": 0, "value": 1.6 },
                    { "id": 1, "value": 1.4 }
                ]},
                { "id": 7, "plugin": "UnknownVendor", "model": "MysteryBox", "params": [] }
            ],
            "cables": [
                { "id": 1, "outputModuleId": 1, "outputId": 0, "inputModuleId": 2, "inputId": 0 },
                { "id": 2, "outputModuleId": 1, "outputId": 1, "inputModuleId": 4, "inputId": 0 },
                { "id": 3, "outputModuleId": 2, "outputId": 0, "inputModuleId": 3, "inputId": 0 },
                { "id": 4, "outputModuleId": 4, "outputId": 0, "inputModuleId": 3, "inputId": 1 },
                { "id": 5, "outputModuleId": 3, "outputId": 0, "inputModuleId": 5, "inputId": 0 },
                { "id": 6, "outputModuleId": 4, "outputId": 0, "inputModuleId": 5, "inputId": 1 },
                { "id": 7, "outputModuleId": 5, "outputId": 0, "inputModuleId": 6, "inputId": 0 },
                { "id": 8, "outputModuleId": 5, "outputId": 0, "inputModuleId": 6, "inputId": 1 }
            ]
        }"#;

        let (mut graph, report) = import_vcv_json(vcv_json).expect("VCV JSON import should succeed");
        assert_eq!(report.nodes_mapped, 6);
        // Cable 8 duplicates Cable 7 on MasterOut port 0, so 7 unique cables are mapped.
        assert_eq!(report.cables_mapped, 7);
        assert_eq!(
            report.unmapped_models,
            alloc::vec!["UnknownVendor:MysteryBox".to_string()]
        );

        let frames = (RATE / 2) as usize; // 0.5 s @ 48 kHz
        let notes = [Note {
            start: 0,
            frames: frames as u32,
            key: 60,
            velocity: 110,
        }];
        let pcm = graph
            .bake_to_frames(frames, None, &notes)
            .expect("imported VCV graph should bake cleanly");
        assert_eq!(pcm.len(), frames);

        let mut peak = 0.0f64;
        let mut sum_sq = 0.0f64;
        for &[l, r] in pcm.iter() {
            let fl = l as f64 / 32768.0;
            let fr = r as f64 / 32768.0;
            assert!(fl.is_finite() && fr.is_finite());
            peak = peak.max(fl.abs().max(fr.abs()));
            sum_sq += fl * fl + fr * fr;
        }
        let rms = (sum_sq / (2.0 * frames as f64)).sqrt();
        assert!(peak <= 1.0, "peak must be <= 1.0, got {peak}");
        assert!(
            rms > 0.01,
            "imported VCV patch must render audible non-silent audio (rms={rms})"
        );
    }

    #[test]
    fn vcv_model_mapping_covers_fundamental_cardinal_and_mutable() {
        assert_eq!(map_vcv_model("Fundamental", "VCO"), Some(ModuleKind::AnalogVco));
        assert_eq!(map_vcv_model("Fundamental", "VCF"), Some(ModuleKind::LadderVcf));
        assert_eq!(map_vcv_model("Fundamental", "ADSR"), Some(ModuleKind::PolyAdsr));
        assert_eq!(map_vcv_model("Fundamental", "LFO"), Some(ModuleKind::TempoLfo));
        assert_eq!(map_vcv_model("Fundamental", "VCA"), Some(ModuleKind::PolyVca));
        assert_eq!(map_vcv_model("Fundamental", "Delay"), Some(ModuleKind::StereoDelay));
        assert_eq!(map_vcv_model("Core", "Audio-8"), Some(ModuleKind::MasterOut));
        assert_eq!(map_vcv_model("AudibleInstruments", "Plaits"), Some(ModuleKind::MacroOscillatorII));
        assert_eq!(map_vcv_model("AudibleInstruments", "Rings"), Some(ModuleKind::SympatheticModalResonator));
        assert_eq!(map_vcv_model("AudibleInstruments", "Clouds"), Some(ModuleKind::TextureGranularI));
        assert!(import_vcv_json("{ invalid").is_err());
        assert!(import_vcv_json("{}").is_err());
    }
}
