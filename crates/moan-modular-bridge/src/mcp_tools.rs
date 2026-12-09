// SPDX-License-Identifier: GPL-3.0-only
//! Specialized Modular MCP Tool Schemas & Deterministic Handlers (`moan-modular-bridge`).
//!
//! Decoupled from `moan-mcp` so `moan-studio` (M6) or any MCP host can register these 9 tools:
//! 1. `modular_list_modules`
//! 2. `modular_spawn_module`
//! 3. `modular_remove_module`
//! 4. `modular_patch_cable`
//! 5. `modular_unpatch_cable`
//! 6. `modular_set_param`
//! 7. `modular_load_patch`
//! 8. `modular_build_west_coast_voice`
//! 9. `modular_scope_snapshot`

use std::sync::Arc;

use moan_modular::{
    find_metadata, CableColor, CompiledPatchSwap, FactoryPatch, ModularCommand, ModuleCategory,
    ModuleKind, NodeId, PatchGraph, PortId, CATALOG,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModularToolSchema {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ModularToolRequest {
    pub name: String,
    pub arguments: Value,
}

/// Stateful Modular Rack controller exposing the 9 `modular_*` MCP tools over a shared
/// `PatchGraph` and lock-free `CompiledPatchSwap`.
pub struct ModularToolRegistry {
    graph: PatchGraph,
    swap: Arc<CompiledPatchSwap>,
    active_patch_name: Option<String>,
}

impl Default for ModularToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModularToolRegistry {
    pub fn new() -> Self {
        let mut graph = PatchGraph::new();
        let _ = graph.compile();
        let swap = Arc::new(CompiledPatchSwap::new_empty());
        let mut reg = Self {
            graph,
            swap,
            active_patch_name: None,
        };
        let _ = reg.publish_to_swap();
        reg
    }

    pub fn with_swap(mut graph: PatchGraph, swap: Arc<CompiledPatchSwap>) -> Self {
        if graph.needs_recompile() {
            let _ = graph.compile();
        }
        let mut reg = Self {
            graph,
            swap,
            active_patch_name: None,
        };
        let _ = reg.publish_to_swap();
        reg
    }

    pub fn graph(&self) -> &PatchGraph {
        &self.graph
    }

    pub fn graph_mut(&mut self) -> &mut PatchGraph {
        &mut self.graph
    }

    pub fn swap(&self) -> &Arc<CompiledPatchSwap> {
        &self.swap
    }

    pub fn active_patch_name(&self) -> Option<&str> {
        self.active_patch_name.as_deref()
    }

    fn publish_to_swap(&mut self) -> Result<(), String> {
        if self.graph.needs_recompile() {
            self.graph
                .compile()
                .map_err(|e| format!("graph compile failed: {e:?}"))?;
        }
        let bytes = self
            .graph
            .encode_patch()
            .map_err(|e| format!("patch encode failed: {e:?}"))?;
        let rt_graph = PatchGraph::decode_patch(&bytes)
            .map_err(|e| format!("patch decode failed: {e:?}"))?;
        self.swap
            .publish_graph(rt_graph)
            .map_err(|e| format!("swap publish failed: {e:?}"))?;
        Ok(())
    }

    /// Return JSON Schemas for all 9 Modular MCP tools (zero third-party trademark strings).
    pub fn schemas() -> Vec<ModularToolSchema> {
        vec![
            ModularToolSchema {
                name: "modular_list_modules",
                description: "List all available EuropaRack DSP modules (with ports, categories, and tags) plus active rack nodes and cables.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "category": { "type": "string", "description": "Optional category filter (audio_io, midi, oscillator, filter, amplifier, modulator, sequencer, utility, effect, host)." },
                        "query": { "type": "string", "description": "Optional search query matching name, description, or tags." }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_spawn_module",
                description: "Spawn a modular synthesizer module into the rack and publish the compiled graph atomically.",
                input_schema: json!({
                    "type": "object",
                    "required": ["kind"],
                    "properties": {
                        "kind": { "description": "ModuleKind name (e.g. 'ComplexDualOsc', 'DualVactrolLpg', 'Wavefolder') or numeric kind ID (0..32)." },
                        "x": { "type": "number", "description": "Optional horizontal rack position." },
                        "y": { "type": "number", "description": "Optional vertical rack position." }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_remove_module",
                description: "Remove a module node and its connected patch cables from the rack.",
                input_schema: json!({
                    "type": "object",
                    "required": ["node_id"],
                    "properties": {
                        "node_id": { "type": "integer", "minimum": 1, "description": "Target NodeId to remove." }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_patch_cable",
                description: "Connect an output port on one module to an input port on another module with optional attenuation and cable color.",
                input_schema: json!({
                    "type": "object",
                    "required": ["from_node", "from_port", "to_node", "to_port"],
                    "properties": {
                        "from_node": { "type": "integer", "minimum": 1 },
                        "from_port": { "type": "integer", "minimum": 0, "maximum": 255 },
                        "to_node": { "type": "integer", "minimum": 1 },
                        "to_port": { "type": "integer", "minimum": 0, "maximum": 255 },
                        "attenuation": { "type": "number", "minimum": -4.0, "maximum": 4.0, "default": 1.0 },
                        "color": { "type": "string", "enum": ["audio", "pitch", "mod", "gate", "midi"] }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_unpatch_cable",
                description: "Disconnect a patch cable by its CableId.",
                input_schema: json!({
                    "type": "object",
                    "required": ["cable_id"],
                    "properties": {
                        "cable_id": { "type": "integer", "minimum": 1 }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_set_param",
                description: "Set a module parameter in real time via the lock-free ModularCommandRing.",
                input_schema: json!({
                    "type": "object",
                    "required": ["node_id", "param", "value"],
                    "properties": {
                        "node_id": { "type": "integer", "minimum": 1 },
                        "param": { "type": "integer", "minimum": 0, "maximum": 65535 },
                        "value": { "type": "number" }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_load_patch",
                description: "Load one of the 16 built-in West Coast / Eurorack factory patches into the rack.",
                input_schema: json!({
                    "type": "object",
                    "required": ["patch"],
                    "properties": {
                        "patch": { "description": "FactoryPatch name (e.g. 'KrellAutogenerativeLpg') or index (0..15)." }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_build_west_coast_voice",
                description: "Build and patch a complete West Coast voice (Poly MIDI-to-CV + Complex Dual Oscillator + Wavefolder + Dual Vactrol LPG + Dual Slope Generator + Master Out + optional Source of Uncertainty).",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "include_uncertainty": { "type": "boolean", "default": true, "description": "Whether to spawn and patch Source of Uncertainty into FM index and symmetry." },
                        "carrier_hz": { "type": "number", "minimum": 20.0, "maximum": 4000.0, "default": 261.6256 },
                        "wavefold": { "type": "number", "minimum": 1.0, "maximum": 10.0, "default": 2.6 },
                        "lpg_damping": { "type": "number", "minimum": 0.0, "maximum": 1.0, "default": 0.25 }
                    }
                }),
            },
            ModularToolSchema {
                name: "modular_scope_snapshot",
                description: "Read the latest real-time oscilloscope waveform (128 samples), stereo peak meters, and vactrol LED brightness telemetry.",
                input_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        ]
    }

    pub fn handle_request(&mut self, req: ModularToolRequest) -> Result<Value, String> {
        self.handle_tool_call(&req.name, req.arguments)
    }

    pub fn handle_tool_call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        match name {
            "modular_list_modules" => self.tool_list_modules(&args),
            "modular_spawn_module" => self.tool_spawn_module(&args),
            "modular_remove_module" => self.tool_remove_module(&args),
            "modular_patch_cable" => self.tool_patch_cable(&args),
            "modular_unpatch_cable" => self.tool_unpatch_cable(&args),
            "modular_set_param" => self.tool_set_param(&args),
            "modular_load_patch" => self.tool_load_patch(&args),
            "modular_build_west_coast_voice" => self.tool_build_west_coast_voice(&args),
            "modular_scope_snapshot" => self.tool_scope_snapshot(),
            other => Err(format!("unknown modular tool: {other}")),
        }
    }

    fn tool_list_modules(&self, args: &Value) -> Result<Value, String> {
        let category_filter = args
            .get("category")
            .and_then(|v| v.as_str())
            .map(parse_category)
            .transpose()?;
        let query_filter = args
            .get("query")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        let mut catalog_json = Vec::new();
        for meta in &CATALOG {
            if let Some(cat) = category_filter {
                if meta.category != cat {
                    continue;
                }
            }
            if let Some(ref q) = query_filter {
                let hay_name = meta.name.to_ascii_lowercase();
                let hay_desc = meta.description.to_ascii_lowercase();
                let tag_hit = meta.tags.iter().any(|t| t.to_ascii_lowercase().contains(q));
                if !hay_name.contains(q) && !hay_desc.contains(q) && !tag_hit {
                    continue;
                }
            }
            catalog_json.push(json!({
                "kind_id": meta.kind as u8,
                "kind": kind_variant_name(meta.kind),
                "name": meta.name,
                "category": category_name(meta.category),
                "description": meta.description,
                "hp_width": meta.hp_width,
                "inputs_count": meta.inputs_count,
                "outputs_count": meta.outputs_count,
                "tags": meta.tags,
            }));
        }

        let active_nodes = self.serialize_nodes();
        let active_cables = self.serialize_cables();
        let factory_patches: Vec<Value> = FactoryPatch::ALL
            .iter()
            .enumerate()
            .map(|(i, p)| json!({ "index": i, "name": p.name() }))
            .collect();

        Ok(json!({
            "catalog": catalog_json,
            "factory_patches": factory_patches,
            "active_patch": self.active_patch_name,
            "rack": {
                "nodes": active_nodes,
                "cables": active_cables,
            }
        }))
    }

    fn tool_spawn_module(&mut self, args: &Value) -> Result<Value, String> {
        let kind_val = args
            .get("kind")
            .ok_or_else(|| "missing required field 'kind'".to_owned())?;
        let kind = parse_module_kind(kind_val)?;

        let node_id = self
            .graph
            .add_module(kind)
            .map_err(|e| format!("failed to add module: {e:?}"))?;

        if let Some(node) = self.graph.find_node_mut(node_id) {
            if let Some(x) = args.get("x").and_then(|v| v.as_f64()) {
                if x.is_finite() {
                    node.x = x as f32;
                }
            }
            if let Some(y) = args.get("y").and_then(|v| v.as_f64()) {
                if y.is_finite() {
                    node.y = y as f32;
                }
            }
        }

        self.publish_to_swap()?;
        let meta = find_metadata(kind);
        let node = self
            .graph
            .find_node(node_id)
            .ok_or_else(|| "spawned node missing".to_owned())?;

        Ok(json!({
            "node_id": node_id,
            "kind_id": kind as u8,
            "kind": kind_variant_name(kind),
            "name": meta.name,
            "param_count": node.module.param_count(),
            "inputs": node.module.inputs().iter().map(|p| json!({"id": p.id, "name": p.name, "kind": format!("{:?}", p.kind)})).collect::<Vec<_>>(),
            "outputs": node.module.outputs().iter().map(|p| json!({"id": p.id, "name": p.name, "kind": format!("{:?}", p.kind)})).collect::<Vec<_>>(),
        }))
    }

    fn tool_remove_module(&mut self, args: &Value) -> Result<Value, String> {
        let node_id = req_u64(args, "node_id")? as NodeId;
        self.graph
            .remove_module(node_id)
            .map_err(|e| format!("failed to remove module {node_id}: {e:?}"))?;
        self.publish_to_swap()?;

        Ok(json!({
            "removed_node_id": node_id,
            "remaining_nodes": self.graph.nodes.len(),
            "remaining_cables": self.graph.cables.len(),
        }))
    }

    fn tool_patch_cable(&mut self, args: &Value) -> Result<Value, String> {
        let from_node = req_u64(args, "from_node")? as NodeId;
        let from_port = u8::try_from(req_u64(args, "from_port")?)
            .map_err(|_| "from_port out of range 0..=255".to_owned())?;
        let to_node = req_u64(args, "to_node")? as NodeId;
        let to_port = u8::try_from(req_u64(args, "to_port")?)
            .map_err(|_| "to_port out of range 0..=255".to_owned())?;

        let attenuation = match args.get("attenuation").and_then(|v| v.as_f64()) {
            Some(a) => {
                if !a.is_finite() {
                    return Err("attenuation must be finite".to_owned());
                }
                Some((a as f32).clamp(-4.0, 4.0))
            }
            None => None,
        };

        let color = match args.get("color").and_then(|v| v.as_str()) {
            Some("audio") => Some(CableColor::CrimsonAudio),
            Some("pitch") => Some(CableColor::GoldPitchCv),
            Some("mod") => Some(CableColor::CyanModCv),
            Some("gate") => Some(CableColor::EmeraldGate),
            Some("midi") => Some(CableColor::VioletMidi),
            Some(other) => return Err(format!("unknown cable color: {other}")),
            None => None,
        };

        let cable_id = self
            .graph
            .connect(from_node, from_port, to_node, to_port, color, attenuation)
            .map_err(|e| format!("failed to connect cable: {e:?}"))?;

        self.publish_to_swap()?;

        Ok(json!({
            "cable_id": cable_id,
            "from_node": from_node,
            "from_port": from_port,
            "to_node": to_node,
            "to_port": to_port,
            "attenuation": attenuation.unwrap_or(1.0),
        }))
    }

    fn tool_unpatch_cable(&mut self, args: &Value) -> Result<Value, String> {
        let cable_id = req_u64(args, "cable_id")? as u32;
        self.graph
            .disconnect(cable_id)
            .map_err(|e| format!("failed to disconnect cable {cable_id}: {e:?}"))?;
        self.publish_to_swap()?;

        Ok(json!({
            "removed_cable_id": cable_id,
            "remaining_cables": self.graph.cables.len(),
        }))
    }

    fn tool_set_param(&mut self, args: &Value) -> Result<Value, String> {
        let node_id = req_u64(args, "node_id")? as NodeId;
        let param_idx = u16::try_from(req_u64(args, "param")?)
            .map_err(|_| "param index out of range 0..=65535".to_owned())?;
        let val_f64 = args
            .get("value")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "missing numeric 'value'".to_owned())?;
        if !val_f64.is_finite() {
            return Err("parameter value must be finite".to_owned());
        }
        let value = val_f64 as f32;

        let node = self
            .graph
            .find_node_mut(node_id)
            .ok_or_else(|| format!("unknown node_id {node_id}"))?;
        if (param_idx as usize) >= node.module.param_count() {
            return Err(format!(
                "param index {param_idx} out of range (param_count = {})",
                node.module.param_count()
            ));
        }

        node.module.set_param(param_idx as usize, value);
        let readback = node.module.get_param(param_idx as usize);
        let enqueued = self.swap.push_command(ModularCommand::SetParam {
            node: node_id,
            param: param_idx,
            value: readback,
        });

        Ok(json!({
            "node_id": node_id,
            "param": param_idx,
            "value": readback,
            "enqueued": enqueued,
        }))
    }

    fn tool_load_patch(&mut self, args: &Value) -> Result<Value, String> {
        let patch_val = args
            .get("patch")
            .ok_or_else(|| "missing required field 'patch'".to_owned())?;
        let patch = parse_factory_patch(patch_val)?;
        let graph = patch
            .build()
            .map_err(|e| format!("failed to build factory patch: {e:?}"))?;

        self.graph = graph;
        self.active_patch_name = Some(patch.name().to_owned());
        self.publish_to_swap()?;

        Ok(json!({
            "patch": patch.name(),
            "nodes": self.serialize_nodes(),
            "cables": self.serialize_cables(),
        }))
    }

    fn tool_build_west_coast_voice(&mut self, args: &Value) -> Result<Value, String> {
        let include_uncertainty = args
            .get("include_uncertainty")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let carrier_hz = args
            .get("carrier_hz")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .unwrap_or(261.6256) as f32;
        let wavefold = args
            .get("wavefold")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .unwrap_or(2.6) as f32;
        let lpg_damping = args
            .get("lpg_damping")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .unwrap_or(0.25) as f32;

        let mut g = PatchGraph::new();
        let midi = g
            .add_module(ModuleKind::PolyMidiToCv)
            .map_err(|e| format!("{e:?}"))?;
        let osc = g
            .add_module(ModuleKind::ComplexDualOsc)
            .map_err(|e| format!("{e:?}"))?;
        let folder = g
            .add_module(ModuleKind::Wavefolder)
            .map_err(|e| format!("{e:?}"))?;
        let lpg = g
            .add_module(ModuleKind::DualVactrolLpg)
            .map_err(|e| format!("{e:?}"))?;
        let dusg = g
            .add_module(ModuleKind::DualSlopeGen)
            .map_err(|e| format!("{e:?}"))?;
        let out = g
            .add_module(ModuleKind::MasterOut)
            .map_err(|e| format!("{e:?}"))?;

        let uncert = if include_uncertainty {
            Some(
                g.add_module(ModuleKind::SourceOfUncertainty)
                    .map_err(|e| format!("{e:?}"))?,
            )
        } else {
            None
        };

        // Layout coordinates for clean modular rack presentation
        let layout: &[(NodeId, f32, f32)] = &[
            (midi, 0.0, 0.0),
            (osc, 160.0, 0.0),
            (folder, 420.0, 0.0),
            (lpg, 560.0, 0.0),
            (dusg, 740.0, 0.0),
            (out, 960.0, 0.0),
        ];
        for &(id, x, y) in layout {
            if let Some(n) = g.find_node_mut(id) {
                n.x = x;
                n.y = y;
            }
        }
        if let Some(u_id) = uncert {
            if let Some(n) = g.find_node_mut(u_id) {
                n.x = 160.0;
                n.y = 380.0;
            }
        }

        // Musical West Coast voice voicing
        if let Some(m) = g.find_node_mut(osc) {
            m.module.set_param(0, carrier_hz.clamp(20.0, 4000.0));
            m.module.set_param(1, 1.5); // Mod ratio
            m.module.set_param(2, 1.4); // TZFM index
            m.module.set_param(7, 1.2); // Internal wavefold
        }
        if let Some(m) = g.find_node_mut(folder) {
            m.module.set_param(0, wavefold.clamp(1.0, 10.0));
            m.module.set_param(1, 0.12);
        }
        if let Some(m) = g.find_node_mut(lpg) {
            m.module.set_param(0, 2.0); // Both LP + VCA
            m.module.set_param(1, 0.0); // Closed when unexcited
            m.module.set_param(2, lpg_damping.clamp(0.0, 1.0));
            m.module.set_param(3, 1.05);
        }
        if let Some(m) = g.find_node_mut(dusg) {
            m.module.set_param(0, 6.0);   // Fast attack 6 ms
            m.module.set_param(1, 320.0); // Percussive/plucked decay 320 ms
            m.module.set_param(2, 0.35);  // Exp curve
            m.module.set_param(3, 0.0);   // Triggered by MIDI gate
        }

        // Core West Coast patch topology
        g.connect(midi, 0, osc, 0, None, None)
            .map_err(|e| format!("{e:?}"))?;
        g.connect(midi, 1, dusg, 0, None, None)
            .map_err(|e| format!("{e:?}"))?;
        g.connect(midi, 3, lpg, 2, None, None)
            .map_err(|e| format!("{e:?}"))?;
        g.connect(dusg, 0, lpg, 1, None, Some(0.9))
            .map_err(|e| format!("{e:?}"))?;
        g.connect(dusg, 0, folder, 1, None, Some(0.45))
            .map_err(|e| format!("{e:?}"))?;
        g.connect(osc, 2, folder, 0, None, None)
            .map_err(|e| format!("{e:?}"))?;
        g.connect(folder, 0, lpg, 0, None, None)
            .map_err(|e| format!("{e:?}"))?;
        g.connect(lpg, 0, out, 0, None, None)
            .map_err(|e| format!("{e:?}"))?;

        if let Some(u_id) = uncert {
            g.connect(midi, 1, u_id, 0, None, None)
                .map_err(|e| format!("{e:?}"))?;
            g.connect(u_id, 0, osc, 3, None, Some(0.35))
                .map_err(|e| format!("{e:?}"))?;
            g.connect(u_id, 2, osc, 4, None, Some(0.25))
                .map_err(|e| format!("{e:?}"))?;
        }

        g.compile().map_err(|e| format!("{e:?}"))?;
        self.graph = g;
        self.active_patch_name = Some("West Coast Voice".to_owned());
        self.publish_to_swap()?;

        Ok(json!({
            "patch": "West Coast Voice",
            "node_ids": {
                "poly_midi_to_cv": midi,
                "complex_dual_osc": osc,
                "wavefolder": folder,
                "dual_vactrol_lpg": lpg,
                "dual_slope_gen": dusg,
                "master_out": out,
                "source_of_uncertainty": uncert,
            },
            "nodes": self.serialize_nodes(),
            "cables": self.serialize_cables(),
        }))
    }

    fn tool_scope_snapshot(&self) -> Result<Value, String> {
        let swap_snap = self.swap.read_telemetry();
        let snap = if swap_snap.write_cursor > 0
            || swap_snap.peak_l > 0.0
            || swap_snap.peak_r > 0.0
        {
            swap_snap
        } else {
            *self.graph.telemetry_snapshot()
        };

        Ok(json!({
            "peak_l": snap.peak_l,
            "peak_r": snap.peak_r,
            "vactrol_led": snap.vactrol_led,
            "write_cursor": snap.write_cursor,
            "waveform": snap.waveform.to_vec(),
        }))
    }

    fn serialize_nodes(&self) -> Vec<Value> {
        self.graph
            .nodes
            .iter()
            .map(|n| {
                let meta = find_metadata(n.kind);
                let params: Vec<f32> = (0..n.module.param_count())
                    .map(|p| n.module.get_param(p))
                    .collect();
                json!({
                    "node_id": n.id,
                    "kind_id": n.kind as u8,
                    "kind": kind_variant_name(n.kind),
                    "name": meta.name,
                    "x": n.x,
                    "y": n.y,
                    "params": params,
                })
            })
            .collect()
    }

    fn serialize_cables(&self) -> Vec<Value> {
        self.graph
            .cables
            .iter()
            .map(|c| {
                json!({
                    "cable_id": c.id,
                    "from_node": c.from_node,
                    "from_port": c.from_port,
                    "to_node": c.to_node,
                    "to_port": c.to_port,
                    "attenuation": c.attenuation,
                    "color": format!("{:?}", c.color),
                })
            })
            .collect()
    }
}

fn req_u64(args: &Value, key: &str) -> Result<u64, String> {
    args.get(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| format!("missing unsigned integer field '{key}'"))
}

fn normalize_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn parse_category(s: &str) -> Result<ModuleCategory, String> {
    match normalize_key(s).as_str() {
        "audioio" | "io" => Ok(ModuleCategory::AudioIo),
        "midi" => Ok(ModuleCategory::Midi),
        "oscillator" | "osc" => Ok(ModuleCategory::Oscillator),
        "filter" | "vcf" => Ok(ModuleCategory::Filter),
        "amplifier" | "amp" | "vca" | "lpg" => Ok(ModuleCategory::Amplifier),
        "modulator" | "mod" | "env" | "lfo" => Ok(ModuleCategory::Modulator),
        "sequencer" | "seq" => Ok(ModuleCategory::Sequencer),
        "utility" | "util" => Ok(ModuleCategory::Utility),
        "effect" | "fx" => Ok(ModuleCategory::Effect),
        "host" => Ok(ModuleCategory::Host),
        _ => Err(format!("unknown module category: {s}")),
    }
}

fn category_name(c: ModuleCategory) -> &'static str {
    match c {
        ModuleCategory::AudioIo => "audio_io",
        ModuleCategory::Midi => "midi",
        ModuleCategory::Oscillator => "oscillator",
        ModuleCategory::Filter => "filter",
        ModuleCategory::Amplifier => "amplifier",
        ModuleCategory::Modulator => "modulator",
        ModuleCategory::Sequencer => "sequencer",
        ModuleCategory::Utility => "utility",
        ModuleCategory::Effect => "effect",
        ModuleCategory::Host => "host",
    }
}

fn kind_variant_name(k: ModuleKind) -> &'static str {
    match k {
        ModuleKind::TrackIn => "TrackIn",
        ModuleKind::MasterOut => "MasterOut",
        ModuleKind::PolyMidiToCv => "PolyMidiToCv",
        ModuleKind::AnalogVco => "AnalogVco",
        ModuleKind::Fm4OpMacro => "Fm4OpMacro",
        ModuleKind::ArielFormantCv => "ArielFormantCv",
        ModuleKind::LadderVcf => "LadderVcf",
        ModuleKind::StateVariableVcf => "StateVariableVcf",
        ModuleKind::PolyVca => "PolyVca",
        ModuleKind::Wavefolder => "Wavefolder",
        ModuleKind::PolyAdsr => "PolyAdsr",
        ModuleKind::TempoLfo => "TempoLfo",
        ModuleKind::ClockDivider => "ClockDivider",
        ModuleKind::EuclideanSeq => "EuclideanSeq",
        ModuleKind::TuringQuantizer => "TuringQuantizer",
        ModuleKind::SampleAndHoldSlew => "SampleAndHoldSlew",
        ModuleKind::MatrixMixer => "MatrixMixer",
        ModuleKind::StereoDelay => "StereoDelay",
        ModuleKind::ModularPluginHost => "ModularPluginHost",
        ModuleKind::ComplexDualOsc => "ComplexDualOsc",
        ModuleKind::DualVactrolLpg => "DualVactrolLpg",
        ModuleKind::DualSlopeGen => "DualSlopeGen",
        ModuleKind::SourceOfUncertainty => "SourceOfUncertainty",
        ModuleKind::TouchplateSequencer => "TouchplateSequencer",
        ModuleKind::AttenuverterOffset => "AttenuverterOffset",
        ModuleKind::BooleanLogic => "BooleanLogic",
        ModuleKind::StereoGranularReverb => "StereoGranularReverb",
        ModuleKind::MacroOscillatorI => "MacroOscillatorI",
        ModuleKind::MacroOscillatorII => "MacroOscillatorII",
        ModuleKind::SympatheticModalResonator => "SympatheticModalResonator",
        ModuleKind::PhysicalVoiceExciter => "PhysicalVoiceExciter",
        ModuleKind::TextureGranularI => "TextureGranularI",
        ModuleKind::TextureGranularII => "TextureGranularII",
    }
}

fn parse_module_kind(val: &Value) -> Result<ModuleKind, String> {
    if let Some(id) = val.as_u64() {
        for meta in &CATALOG {
            if (meta.kind as u64) == id {
                return Ok(meta.kind);
            }
        }
        return Err(format!("unknown module kind id: {id}"));
    }

    let raw = val
        .as_str()
        .ok_or_else(|| "module kind must be a string or integer".to_owned())?;
    let norm = normalize_key(raw);

    for meta in &CATALOG {
        if normalize_key(kind_variant_name(meta.kind)) == norm || normalize_key(meta.name) == norm {
            return Ok(meta.kind);
        }
    }

    Err(format!("unknown module kind: {raw}"))
}

fn parse_factory_patch(val: &Value) -> Result<FactoryPatch, String> {
    if let Some(idx) = val.as_u64() {
        return FactoryPatch::ALL
            .get(idx as usize)
            .copied()
            .ok_or_else(|| format!("factory patch index {idx} out of range"));
    }

    let raw = val
        .as_str()
        .ok_or_else(|| "patch must be a string or integer".to_owned())?;
    let norm = normalize_key(raw);

    for &patch in &FactoryPatch::ALL {
        let variant = format!("{patch:?}");
        if normalize_key(&variant) == norm || normalize_key(patch.name()) == norm {
            return Ok(patch);
        }
    }

    Err(format!("unknown factory patch: {raw}"))
}

/// Helper to keep unused `PortId` import warnings suppressed if port helpers are referenced externally.
#[allow(dead_code)]
const fn _port_id_check(p: PortId) -> PortId {
    p
}
