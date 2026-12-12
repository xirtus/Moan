// SPDX-License-Identifier: GPL-3.0-or-later
//! Load Rack/Cardinal patches (`.vcv`: plain JSON from Rack 1 / Cardinal, or Rack 2's zstd
//! tarball with `patch.json` plus per-module storage folders) into an [`Engine`].
//!
//! Follows Rack 2 `Engine::fromJson` / `Module::fromJson` / `paramsFromJson`
//! (VCV Rack, GPL-3.0-or-later): params are clamped to their range and rounded when snapped,
//! then `data` is applied, then module storage is read (`onAdd`), then the module is added.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::string::{String, ToString};
use std::vec::Vec;

use serde_json::Value;

use crate::engine::{Engine, Timing};
use crate::rack::ModuleIo;
use crate::registry;

/// What could not be loaded, so the UI can say so (and we know what to port next).
#[derive(Debug, Default, Clone)]
pub struct ImportReport {
    /// (plugin, model) -> count of modules we have no port for (yet).
    pub missing: BTreeMap<(String, String), usize>,
    pub cables_dropped: usize,
    pub modules_loaded: usize,
    pub rack_version: String,
}

impl ImportReport {
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty() && self.cables_dropped == 0
    }
}

pub struct ImportedPatch {
    pub engine: Engine,
    pub report: ImportReport,
}

/// Files of a Rack 2 patch archive, by path inside the archive (e.g. `modules/123/wavetable.wav`).
pub type Archive = HashMap<String, Vec<u8>>;

/// Parse `.vcv` bytes (JSON or zstd tar).
pub fn load_vcv(bytes: &[u8], sample_rate: f32) -> Result<ImportedPatch, String> {
    let (json, files) = unpack(bytes)?;
    load_json(&json, &files, sample_rate)
}

/// Split a `.vcv` into its patch JSON and archive files.
pub fn unpack(bytes: &[u8]) -> Result<(Value, Archive), String> {
    if bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        let mut dec = ruzstd::decoding::StreamingDecoder::new(bytes).map_err(|e| e.to_string())?;
        let mut tar_bytes = Vec::new();
        dec.read_to_end(&mut tar_bytes).map_err(|e| e.to_string())?;
        let mut files = Archive::new();
        let mut ar = tar::Archive::new(tar_bytes.as_slice());
        for entry in ar.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry.path().map_err(|e| e.to_string())?.to_string_lossy().trim_start_matches("./").to_string();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
            files.insert(path, data);
        }
        let pj = files.remove("patch.json").ok_or("archive has no patch.json")?;
        let json = serde_json::from_slice(&pj).map_err(|e| e.to_string())?;
        Ok((json, files))
    } else {
        let json = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Ok((json, Archive::new()))
    }
}

/// Rack `math::clampSafe`.
fn clamp_safe(x: f32, a: f32, b: f32) -> f32 {
    if a <= b {
        crate::dsp::clamp(x, a, b)
    } else {
        crate::dsp::clamp(x, b, a)
    }
}

/// Rack `Module::paramsFromJson` (+ the per-module legacy prelude).
fn params_from_json(io: &mut ModuleIo, spec: &crate::rack::ModuleSpec, params: &Value) {
    let Some(arr) = params.as_array() else { return };
    for (i, pj) in arr.iter().enumerate() {
        let id = pj.get("id").or_else(|| pj.get("paramId")).and_then(json_int).map(|v| v as usize).unwrap_or(i);
        let Some(ps) = spec.params.get(id) else { continue };
        if !(ps.min.is_finite() && ps.max.is_finite()) {
            continue;
        }
        if let Some(v) = pj.get("value").and_then(|v| v.as_f64()) {
            let mut v = clamp_safe(v as f32, ps.min, ps.max);
            if ps.snap {
                v = libm::roundf(v);
            }
            io.params[id] = v;
        }
    }
}

/// jansson `json_integer_value`: integers only (reals give 0).
fn json_int(v: &Value) -> Option<i64> {
    if v.is_i64() || v.is_u64() {
        v.as_i64()
    } else if v.is_f64() {
        Some(0)
    } else {
        None
    }
}

/// Build an engine from patch JSON. Modules we have not ported are skipped (and reported), as are
/// cables touching them.
pub fn load_json(root: &Value, files: &Archive, sample_rate: f32) -> Result<ImportedPatch, String> {
    let mut report = ImportReport { rack_version: root.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string(), ..Default::default() };
    let mut engine = Engine::new(sample_rate, Timing::Cardinal);
    let modules = root.get("modules").and_then(|m| m.as_array()).ok_or("patch has no modules")?;
    for (index, mj) in modules.iter().enumerate() {
        let plugin = mj.get("plugin").and_then(|v| v.as_str()).unwrap_or("");
        let model = mj.get("model").and_then(|v| v.as_str()).unwrap_or("");
        let Some(entry) = registry::by_origin(plugin, model) else {
            *report.missing.entry((plugin.to_string(), model.to_string())).or_default() += 1;
            continue;
        };
        let mut module = (entry.make)();
        let spec = module.spec();
        let mut io = ModuleIo::new(spec);
        let id = mj.get("id").and_then(json_int).unwrap_or(index as i64);
        if let Some(pj) = mj.get("params") {
            module.params_from_json_prelude(&mut io);
            params_from_json(&mut io, spec, pj);
        }
        let bypassed = mj.get("bypass").or_else(|| mj.get("disabled")).and_then(|v| v.as_bool()).unwrap_or(false);
        if let Some(d) = mj.get("data") {
            module.data_from_json(&mut io, d);
        }
        let version = mj.get("version").and_then(|v| v.as_str()).unwrap_or("");
        module.after_from_json(&mut io, version);
        let prefix = format!("modules/{id}/");
        module.on_patch_storage(&mut io, &|name: &str| files.get(&format!("{prefix}{name}")).cloned());
        let slot = engine.add_module(module, Some(io), Some(id));
        if let Some(p) = mj.get("pos").and_then(|v| v.as_array()) {
            let g = |i: usize| p.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) as i32;
            engine.slots[slot].pos = (g(0), g(1));
        }
        if bypassed {
            engine.set_bypassed(slot, true);
        }
        report.modules_loaded += 1;
    }
    let cables = root.get("cables").or_else(|| root.get("wires")).and_then(|c| c.as_array());
    for cj in cables.into_iter().flatten() {
        let g = |k: &str| cj.get(k).and_then(json_int);
        let (Some(om), Some(op), Some(im), Some(ip)) = (g("outputModuleId"), g("outputId"), g("inputModuleId"), g("inputId")) else {
            report.cables_dropped += 1;
            continue;
        };
        let (Some(os), Some(is)) = (engine.slot_by_id(om), engine.slot_by_id(im)) else {
            report.cables_dropped += 1;
            continue;
        };
        let color = cj.get("color").and_then(|v| v.as_str()).unwrap_or("");
        if engine.add_cable(os, op as usize, is, ip as usize, color, g("id")).is_none() {
            report.cables_dropped += 1;
        }
    }
    Ok(ImportedPatch { engine, report })
}
