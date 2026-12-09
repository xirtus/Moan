// SPDX-License-Identifier: GPL-3.0-only
//! Headless MCP server wiring (`--mcp`) and `ToolProvider` adapters connecting
//! `moan-mcp` (`DawToolProvider`), `moan-modular-bridge` (`ModularToolRegistry`),
//! and `moan-vibe-forge` (`TestBin`, prompt compiler, closed-loop refinement, `.moanforge` bundles).

use moan_mcp::{McpDawSession, McpError, McpServer, ToolDefinition, ToolProvider};
use moan_modular::{CompiledPatchSwap, PatchGraph};
use moan_modular_bridge::ModularToolRegistry;
use moan_vibe_forge::{
    compile_prompt_with_presets, refine_params, ForgeKind, ForgePreset, ForgeProgram,
    MoanForgeBundle, RefinementTarget, TestBin, TimbreMetrics, TEST_BIN_SLOTS,
};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// `ToolProvider` adapter wrapping `moan_modular_bridge::ModularToolRegistry` over a shared
/// `PatchGraph` / `CompiledPatchSwap` bridge.
pub struct ModularToolProvider {
    registry: Arc<Mutex<ModularToolRegistry>>,
}

impl ModularToolProvider {
    pub fn new(registry: Arc<Mutex<ModularToolRegistry>>) -> Self {
        Self { registry }
    }
}

impl ToolProvider for ModularToolProvider {
    fn tools(&self) -> Vec<ToolDefinition> {
        ModularToolRegistry::schemas()
            .into_iter()
            .map(|s| ToolDefinition {
                name: s.name.to_string(),
                description: s.description.to_string(),
                input_schema: s.input_schema,
            })
            .collect()
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, McpError> {
        let mut guard = self
            .registry
            .lock()
            .map_err(|_| McpError::internal("modular registry lock poisoned"))?;
        guard
            .handle_tool_call(name, args)
            .map_err(McpError::invalid_params)
    }
}

/// Shared Vibe Forge state backing the 8-slot A/B Test Bin and MCP tools.
pub struct VibeForgeMcpState {
    pub test_bin: TestBin,
    pub slot_programs: [Option<ForgeProgram>; TEST_BIN_SLOTS],
    pub slot_prompts: [String; TEST_BIN_SLOTS],
    pub slot_presets: [Vec<ForgePreset>; TEST_BIN_SLOTS],
}

impl Default for VibeForgeMcpState {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl VibeForgeMcpState {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            test_bin: TestBin::new(sample_rate),
            slot_programs: std::array::from_fn(|_| None),
            slot_prompts: std::array::from_fn(|_| String::new()),
            slot_presets: std::array::from_fn(|_| Vec::new()),
        }
    }

    pub fn store_slot(
        &mut self,
        slot: usize,
        prompt: String,
        program: ForgeProgram,
        presets: Vec<ForgePreset>,
    ) -> Result<(), String> {
        let idx = slot.min(TEST_BIN_SLOTS - 1);
        self.test_bin
            .load_slot(idx, program.clone())
            .map_err(|e| format!("slot validation failed: {e:?}"))?;
        self.slot_programs[idx] = Some(program);
        self.slot_prompts[idx] = prompt;
        self.slot_presets[idx] = presets;
        Ok(())
    }
}

/// `ToolProvider` adapter exposing `vibe_forge_compile`, `vibe_forge_refine`,
/// `vibe_forge_ab_select`, and `vibe_forge_export_bundle`.
pub struct VibeForgeToolProvider {
    state: Arc<Mutex<VibeForgeMcpState>>,
}

impl VibeForgeToolProvider {
    pub fn new(state: Arc<Mutex<VibeForgeMcpState>>) -> Self {
        Self { state }
    }
}

impl ToolProvider for VibeForgeToolProvider {
    fn tools(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "vibe_forge_compile".into(),
                description: "Compile a natural-language DSP prompt into a validated #![no_std] Vibe Forge bytecode program and optionally load it into an 8-slot A/B Test Bin slot.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["prompt"],
                    "properties": {
                        "prompt": { "type": "string", "description": "Natural-language description of the synth or effect (e.g. 'warm wavefolded West Coast pluck', 'tape saturator')." },
                        "slot": { "type": "integer", "minimum": 0, "maximum": 7, "description": "Optional Test Bin slot index (0..=7) to load and select." }
                    }
                }),
            },
            ToolDefinition {
                name: "vibe_forge_refine".into(),
                description: "Run closed-loop acoustic/spectral parameter refinement on a compiled Vibe Forge program or Test Bin slot.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "slot": { "type": "integer", "minimum": 0, "maximum": 7, "description": "Slot index (defaults to active A/B slot)." },
                        "prompt": { "type": "string", "description": "Optional prompt to compile if slot is empty." },
                        "target": { "type": "string", "enum": ["harmonics", "partials", "metrics"], "default": "harmonics" },
                        "f0_hz": { "type": "number", "default": 110.0 },
                        "harmonic_amps": { "type": "array", "items": { "type": "number" } },
                        "partials": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } },
                        "target_centroid_hz": { "type": "number", "default": 1200.0 },
                        "target_harmonicity": { "type": "number", "default": 0.75 },
                        "midi_note": { "type": "integer", "minimum": 0, "maximum": 127, "default": 48 },
                        "max_iters": { "type": "integer", "minimum": 1, "maximum": 64, "default": 16 }
                    }
                }),
            },
            ToolDefinition {
                name: "vibe_forge_ab_select".into(),
                description: "Switch the active 8-slot A/B Test Bin slot atomically (10 ms click-free equal-power crossfade) and optionally compile or load a .moanforge bundle into that slot.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["slot"],
                    "properties": {
                        "slot": { "type": "integer", "minimum": 0, "maximum": 7 },
                        "prompt": { "type": "string", "description": "Optional prompt to compile into the slot before selecting." },
                        "bundle_json": { "type": "string", "description": "Optional .moanforge JSON bundle string to validate and load into the slot." }
                    }
                }),
            },
            ToolDefinition {
                name: "vibe_forge_export_bundle".into(),
                description: "Serialize a compiled Vibe Forge slot into a checksum-verified .moanforge JSON bundle and optionally write it to disk.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "slot": { "type": "integer", "minimum": 0, "maximum": 7, "description": "Slot index (defaults to active A/B slot)." },
                        "output_path": { "type": "string", "description": "Optional file path to write the .moanforge JSON bundle." }
                    }
                }),
            },
        ]
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, McpError> {
        match name {
            "vibe_forge_compile" => self.tool_compile(&args),
            "vibe_forge_refine" => self.tool_refine(&args),
            "vibe_forge_ab_select" => self.tool_ab_select(&args),
            "vibe_forge_export_bundle" => self.tool_export_bundle(&args),
            other => Err(McpError::method_not_found(format!("unknown tool '{other}'"))),
        }
    }
}

fn parse_optional_slot(args: &Value, default_slot: usize) -> Result<usize, McpError> {
    match args.get("slot") {
        None | Some(Value::Null) => Ok(default_slot),
        Some(val) => {
            let Some(raw) = val.as_u64() else {
                return Err(McpError::invalid_params("slot must be an integer in 0..=7"));
            };
            let Ok(idx) = usize::try_from(raw) else {
                return Err(McpError::invalid_params("slot must be in 0..=7"));
            };
            if idx >= TEST_BIN_SLOTS {
                return Err(McpError::invalid_params("slot must be in 0..=7"));
            }
            Ok(idx)
        }
    }
}

impl VibeForgeToolProvider {
    fn tool_compile(&mut self, args: &Value) -> Result<Value, McpError> {
        let prompt = args
            .get("prompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| McpError::invalid_params("vibe_forge_compile requires non-empty 'prompt'"))?;

        let (program, presets) = compile_prompt_with_presets(prompt);

        let mut guard = self
            .state
            .lock()
            .map_err(|_| McpError::internal("vibe forge state lock poisoned"))?;
        let target_slot = parse_optional_slot(args, guard.test_bin.selected_slot())?;
        guard
            .store_slot(target_slot, prompt.to_string(), program.clone(), presets.clone())
            .map_err(McpError::internal)?;
        guard.test_bin.select_slot(target_slot);

        let params_json: Vec<Value> = program
            .param_meta
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "index": i,
                    "name": p.name,
                    "min": p.min,
                    "max": p.max,
                    "default": p.default,
                    "unit": p.unit,
                })
            })
            .collect();

        Ok(json!({
            "id": program.id,
            "name": program.name,
            "kind": match program.kind {
                ForgeKind::Instrument => "instrument",
                ForgeKind::Effect => "effect",
            },
            "slot": target_slot,
            "fuel_limit": program.fuel_limit,
            "ops_count": program.ops.len(),
            "param_count": program.param_meta.len(),
            "preset_count": presets.len(),
            "params": params_json,
        }))
    }

    fn tool_refine(&mut self, args: &Value) -> Result<Value, McpError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| McpError::internal("vibe forge state lock poisoned"))?;
        let slot = parse_optional_slot(args, guard.test_bin.selected_slot())?;

        if guard.slot_programs[slot].is_none() {
            if let Some(prompt) = args.get("prompt").and_then(Value::as_str) {
                let (prog, presets) = compile_prompt_with_presets(prompt);
                guard
                    .store_slot(slot, prompt.to_string(), prog, presets)
                    .map_err(McpError::internal)?;
            } else {
                return Err(McpError::invalid_params(format!(
                    "slot {slot} is empty; pass 'prompt' or compile first"
                )));
            }
        }

        let mut program = guard.slot_programs[slot]
            .clone()
            .ok_or_else(|| McpError::internal("missing slot program"))?;
        let midi_note = args
            .get("midi_note")
            .and_then(Value::as_u64)
            .unwrap_or(48)
            .min(127) as u8;
        let max_iters = args
            .get("max_iters")
            .and_then(Value::as_u64)
            .unwrap_or(16)
            .clamp(1, 64) as usize;
        let target_kind = args
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("harmonics");

        let target = match target_kind {
            "partials" => {
                let partials_hz_amp: Vec<(f32, f32)> = args
                    .get("partials")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| {
                                let pair = item.as_array()?;
                                let f = pair.first()?.as_f64()? as f32;
                                let a = pair.get(1)?.as_f64()? as f32;
                                (f.is_finite() && a.is_finite() && f > 0.0).then_some((f, a))
                            })
                            .collect()
                    })
                    .filter(|v: &Vec<(f32, f32)>| !v.is_empty())
                    .unwrap_or_else(|| vec![(220.0, 0.7), (440.0, 0.4), (660.0, 0.25)]);
                RefinementTarget::Partials {
                    partials_hz_amp,
                    sample_rate: 48_000,
                    midi_note,
                    duration_secs: 0.25,
                }
            }
            "metrics" => {
                let centroid = args
                    .get("target_centroid_hz")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite() && *v > 20.0)
                    .unwrap_or(1200.0) as f32;
                let harmonicity = args
                    .get("target_harmonicity")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.75) as f32;
                RefinementTarget::Metrics {
                    target: TimbreMetrics {
                        spectral_centroid_hz: centroid,
                        spectral_flatness: 0.15,
                        spectral_flux: 0.1,
                        harmonicity_ratio: harmonicity.clamp(0.0, 1.0),
                        odd_even_harmonic_ratio: 1.0,
                        attack_time_ms: 8.0,
                        decay_time_ms: 150.0,
                        rms_dbfs: -18.0,
                        peak_dbfs: -3.0,
                        zero_crossing_rate: 0.05,
                    },
                    sample_rate: 48_000,
                    midi_note,
                    duration_secs: 0.25,
                }
            }
            _ => {
                let f0_hz = args
                    .get("f0_hz")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite() && *v >= 20.0)
                    .unwrap_or(110.0) as f32;
                let harmonic_amps: Vec<f32> = args
                    .get("harmonic_amps")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_f64().map(|x| x as f32))
                            .filter(|v| v.is_finite() && *v >= 0.0)
                            .collect()
                    })
                    .filter(|v: &Vec<f32>| !v.is_empty())
                    .unwrap_or_else(|| vec![1.0, 0.65, 0.4, 0.25]);
                RefinementTarget::Harmonics {
                    f0_hz,
                    harmonic_amps,
                    sample_rate: 48_000,
                    midi_note,
                    duration_secs: 0.25,
                }
            }
        };

        let report = refine_params(&mut program, &target, max_iters);
        let prompt = guard.slot_prompts[slot].clone();
        let presets = guard.slot_presets[slot].clone();
        guard
            .store_slot(slot, prompt, program, presets)
            .map_err(McpError::internal)?;

        Ok(json!({
            "slot": slot,
            "initial_score": report.initial_score,
            "final_score": report.final_score,
            "iterations": report.iterations,
            "optimized_params": report.optimized_params,
            "metrics": {
                "spectral_centroid_hz": report.metrics.spectral_centroid_hz,
                "harmonicity_ratio": report.metrics.harmonicity_ratio,
                "spectral_flatness": report.metrics.spectral_flatness,
                "rms_dbfs": report.metrics.rms_dbfs,
                "peak_dbfs": report.metrics.peak_dbfs,
            }
        }))
    }

    fn tool_ab_select(&mut self, args: &Value) -> Result<Value, McpError> {
        let slot = args
            .get("slot")
            .and_then(Value::as_u64)
            .ok_or_else(|| McpError::invalid_params("vibe_forge_ab_select requires integer 'slot'"))?
            as usize;
        if slot >= TEST_BIN_SLOTS {
            return Err(McpError::invalid_params("slot must be in 0..=7"));
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| McpError::internal("vibe forge state lock poisoned"))?;

        if let Some(bundle_json) = args.get("bundle_json").and_then(Value::as_str) {
            let bundle = MoanForgeBundle::from_json_bytes(bundle_json.as_bytes())
                .map_err(|e| McpError::invalid_params(format!("invalid .moanforge bundle: {e}")))?;
            let prog = bundle
                .to_program()
                .map_err(|e| McpError::invalid_params(format!("invalid bundle program: {e}")))?;
            guard
                .store_slot(slot, bundle.author_prompt, prog, bundle.presets)
                .map_err(McpError::internal)?;
        } else if let Some(prompt) = args.get("prompt").and_then(Value::as_str) {
            let (prog, presets) = compile_prompt_with_presets(prompt);
            guard
                .store_slot(slot, prompt.to_string(), prog, presets)
                .map_err(McpError::internal)?;
        }

        guard.test_bin.select_slot(slot);
        let loaded_slots: Vec<usize> = (0..TEST_BIN_SLOTS)
            .filter(|&i| guard.slot_programs[i].is_some())
            .collect();
        let slot_name = guard.slot_programs[slot]
            .as_ref()
            .map(|p| p.name.clone());
        let slot_kind = guard.slot_programs[slot].as_ref().map(|p| match p.kind {
            ForgeKind::Instrument => "instrument",
            ForgeKind::Effect => "effect",
        });

        Ok(json!({
            "active_slot": guard.test_bin.selected_slot(),
            "loaded_slots": loaded_slots,
            "slot_name": slot_name,
            "slot_kind": slot_kind,
        }))
    }

    fn tool_export_bundle(&mut self, args: &Value) -> Result<Value, McpError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| McpError::internal("vibe forge state lock poisoned"))?;
        let slot = parse_optional_slot(args, guard.test_bin.selected_slot())?;
        let program = guard.slot_programs[slot]
            .as_ref()
            .ok_or_else(|| McpError::invalid_params(format!("slot {slot} has no compiled program")))?;
        let prompt = &guard.slot_prompts[slot];
        let presets = guard.slot_presets[slot].clone();
        let bundle = MoanForgeBundle::from_program(program, prompt, presets)
            .map_err(|e| McpError::internal(format!("bundle creation failed: {e}")))?;
        let bytes = bundle
            .to_json_bytes()
            .map_err(|e| McpError::internal(format!("bundle serialization failed: {e}")))?;

        let output_path = args.get("output_path").and_then(Value::as_str);
        if let Some(path_str) = output_path {
            let p = Path::new(path_str);
            if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)
                    .map_err(|e| McpError::internal(format!("mkdir failed: {e}")))?;
            }
            std::fs::write(p, &bytes)
                .map_err(|e| McpError::internal(format!("write failed: {e}")))?;
        }

        let bundle_json = String::from_utf8(bytes)
            .map_err(|e| McpError::internal(format!("utf8 error: {e}")))?;

        Ok(json!({
            "slot": slot,
            "id": bundle.id,
            "name": bundle.name,
            "format_version": bundle.format_version,
            "checksum_fnv64": format!("0x{:016x}", bundle.checksum_fnv64),
            "byte_len": bundle_json.len(),
            "output_path": output_path,
            "bundle_json": bundle_json,
        }))
    }
}

/// Builds a full `McpServer` wired with `DawToolProvider`, `ModularToolProvider` (over a shared
/// `PatchGraph` + `CompiledPatchSwap`), and `VibeForgeToolProvider`.
pub fn build_mcp_server(
    project_path: Option<&Path>,
) -> Result<(McpServer, Arc<Mutex<ModularToolRegistry>>), String> {
    let session = McpDawSession::from_path_or_default(project_path)
        .map_err(|e| format!("failed to initialize MCP DAW session: {e}"))?;
    let mut server = McpServer::new(session);

    let swap = Arc::new(CompiledPatchSwap::new_empty());
    let mut graph = PatchGraph::new();
    let _ = graph.compile();
    let registry = Arc::new(Mutex::new(ModularToolRegistry::with_swap(graph, swap)));
    let vf_state = Arc::new(Mutex::new(VibeForgeMcpState::default()));

    server.register_provider(Box::new(ModularToolProvider::new(Arc::clone(&registry))));
    server.register_provider(Box::new(VibeForgeToolProvider::new(vf_state)));
    Ok((server, registry))
}

/// Runs the native stdio JSON-RPC 2.0 MCP server (`--mcp`) without opening a GUI window.
pub fn serve_stdio(project_path: Option<&Path>) -> Result<(), String> {
    let (mut server, _registry) = build_mcp_server(project_path)?;
    server
        .serve_stdio()
        .map_err(|e| format!("MCP stdio I/O error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_server_registers_daw_modular_and_vibe_forge_tools() {
        let (mut server, _reg) = build_mcp_server(None).unwrap();

        let init_resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#)
            .unwrap();
        let init_val: Value = serde_json::from_str(&init_resp).unwrap();
        assert_eq!(init_val["result"]["serverInfo"]["name"], "moan-mcp");

        let list_resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
            .unwrap();
        let list_val: Value = serde_json::from_str(&list_resp).unwrap();
        let tools = list_val["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();

        // Core DAW/DSL/Mix Doctor tools
        assert!(names.contains(&"create_euclidean_pattern"));
        assert!(names.contains(&"mix_doctor_analyze"));
        // 9 Modular Bridge tools
        assert!(names.contains(&"modular_list_modules"));
        assert!(names.contains(&"modular_build_west_coast_voice"));
        assert!(names.contains(&"modular_scope_snapshot"));
        // 4 Vibe Forge tools
        assert!(names.contains(&"vibe_forge_compile"));
        assert!(names.contains(&"vibe_forge_refine"));
        assert!(names.contains(&"vibe_forge_ab_select"));
        assert!(names.contains(&"vibe_forge_export_bundle"));

        // Trademark hygiene across all registered tool descriptions & names
        let forbidden = [
            "buchla",
            "serge",
            "moog",
            "ableton",
            "vital",
            "vcv",
            "plogue",
            "bidule",
            "mutable instruments",
            "plaits",
            "braids",
            "clouds",
            "beads",
            "elements",
        ];
        for t in tools {
            let blob = format!("{} {}", t["name"], t["description"]).to_lowercase();
            for term in forbidden {
                assert!(
                    !blob.contains(term),
                    "trademark term '{term}' found in MCP tool metadata: {blob}"
                );
            }
        }
    }

    #[test]
    fn mcp_modular_and_vibe_forge_roundtrip() {
        let (mut server, reg) = build_mcp_server(None).unwrap();

        let voice = server
            .call_tool("modular_build_west_coast_voice", json!({ "include_uncertainty": true }))
            .unwrap();
        assert_eq!(voice["patch"], "West Coast Voice");
        assert!(reg.lock().unwrap().graph().nodes.len() >= 7);

        let compiled = server
            .call_tool(
                "vibe_forge_compile",
                json!({ "prompt": "warm wavefolded West Coast pluck", "slot": 0 }),
            )
            .unwrap();
        assert_eq!(compiled["slot"], 0);
        assert!(compiled["ops_count"].as_u64().unwrap() > 0);

        let ab = server
            .call_tool(
                "vibe_forge_ab_select",
                json!({ "slot": 1, "prompt": "tape saturator" }),
            )
            .unwrap();
        assert_eq!(ab["active_slot"], 1);

        let exported = server
            .call_tool("vibe_forge_export_bundle", json!({ "slot": 1 }))
            .unwrap();
        let json_str = exported["bundle_json"].as_str().unwrap();
        assert!(MoanForgeBundle::from_json_bytes(json_str.as_bytes()).is_ok());

        let refined = server
            .call_tool(
                "vibe_forge_refine",
                json!({ "slot": 0, "target": "harmonics", "max_iters": 4 }),
            )
            .unwrap();
        assert!(refined["iterations"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn vibe_forge_tools_reject_invalid_slot_with_invalid_params() {
        let (mut server, _reg) = build_mcp_server(None).unwrap();
        let mut id = 100u64;
        for tool in [
            "vibe_forge_compile",
            "vibe_forge_refine",
            "vibe_forge_ab_select",
            "vibe_forge_export_bundle",
        ] {
            for bad_slot in [json!(-1), json!("bad"), json!(8)] {
                let req = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": {
                        "name": tool,
                        "arguments": {
                            "prompt": "warm pluck",
                            "slot": bad_slot,
                        }
                    }
                });
                id += 1;
                let resp_str = server.handle_line(&req.to_string()).unwrap();
                let resp: Value = serde_json::from_str(&resp_str).unwrap();
                assert_eq!(
                    resp["error"]["code"], -32602,
                    "expected -32602 invalid_params for {tool} with slot={bad_slot}, got {resp}"
                );
            }
        }
    }
}
