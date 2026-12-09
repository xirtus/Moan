// SPDX-License-Identifier: GPL-3.0-only
//! Natural-language musical DSL tools, DAW session tools, and Mix Doctor MCP handlers.

use crate::mix_doctor::{analyze_audio, compare_pre_post_fx, read_wav_file};
use crate::server::{McpError, ToolDefinition, ToolProvider};
use crate::transaction::{
    validate_bpm, validate_gain_db, validate_pitch, validate_symp_instrument_id,
    validate_track_index, validate_velocity, McpDawSession, SessionTransaction, SympFxState,
    SympInstrumentState, MAX_GAIN_DB, MIN_GAIN_DB,
};
use moan_symp::SympKind;
use prowave_engine::{FxKind, MAX_INSERTS, MAX_TRACKS};
use prowave_project::{InsertDoc, NoteDoc, RegionDoc, SympTrackDoc, TrackDoc, TrackKindDoc};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Core MCP `ToolProvider` exposing DAW session controls, 7 musical DSL tools, SYMP catalog
/// inspection, and the audio-aware Mix Doctor.
pub struct DawToolProvider {
    session: Arc<Mutex<McpDawSession>>,
}

impl DawToolProvider {
    pub fn new(session: Arc<Mutex<McpDawSession>>) -> Self {
        Self { session }
    }
}

impl ToolProvider for DawToolProvider {
    fn tools(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "daw_open_project".into(),
                description: "Open a .prowave project file into the active MCP DAW session.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["path"],
                    "properties": {
                        "path": { "type": "string", "description": "Filesystem path to a .prowave project archive" }
                    }
                }),
            },
            ToolDefinition {
                name: "daw_save_project".into(),
                description: "Save the active MCP DAW session to a .prowave project file.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Destination .prowave path (defaults to currently open project path)" }
                    }
                }),
            },
            ToolDefinition {
                name: "daw_get_session".into(),
                description: "Inspect current DAW session state, tracks, tempo, inserts, and SYMP assignments.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "include_notes": { "type": "boolean", "default": false }
                    }
                }),
            },
            ToolDefinition {
                name: "daw_add_track".into(),
                description: "Add a new track (Instrument, Audio, Drummer, Bus, Aux) atomically.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["name"],
                    "properties": {
                        "name": { "type": "string" },
                        "kind": { "type": "string", "enum": ["Instrument", "Audio", "Drummer", "Bus", "Aux"], "default": "Instrument" }
                    }
                }),
            },
            ToolDefinition {
                name: "daw_set_tempo".into(),
                description: "Set project tempo in BPM (validated within [20.0, 300.0]).".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["bpm"],
                    "properties": {
                        "bpm": { "type": "number", "minimum": 20.0, "maximum": 300.0 }
                    }
                }),
            },
            ToolDefinition {
                name: "symp_list_catalog".into(),
                description: "List built-in Project SYMP instruments and studio effects.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "enum": ["all", "instrument", "effect"], "default": "all" }
                    }
                }),
            },
            ToolDefinition {
                name: "create_euclidean_pattern".into(),
                description: "Generate a Bjorklund Euclidean rhythm pattern of quantized MIDI notes on a track.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "steps", "pulses"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "steps": { "type": "integer", "minimum": 1, "maximum": 64 },
                        "pulses": { "type": "integer", "minimum": 0, "maximum": 64 },
                        "rotation": { "type": "integer", "default": 0 },
                        "pitch_or_drum": { "description": "MIDI pitch (0..127), note name ('C4'), or drum name ('kick','snare','hihat','clap')", "default": 36 },
                        "start_bar": { "type": "number", "minimum": 0.0, "default": 0.0 },
                        "bars": { "type": "number", "minimum": 0.25, "maximum": 64.0, "default": 1.0 },
                        "velocity": { "type": "integer", "minimum": 1, "maximum": 127, "default": 100 },
                        "region_name": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "compose_in_scale".into(),
                description: "Compose a diatonic/modal melody and chord progression quantized strictly to a named musical scale.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "root", "scale_name"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "root": { "description": "Root note name ('C','F#','Bb') or pitch class (0..11)" },
                        "scale_name": { "type": "string", "enum": ["Major", "Minor", "Dorian", "Phrygian", "Lydian", "Mixolydian", "Pentatonic", "HarmonicMinor", "WholeTone"] },
                        "bars": { "type": "number", "minimum": 0.25, "maximum": 64.0, "default": 4.0 },
                        "start_bar": { "type": "number", "minimum": 0.0, "default": 0.0 },
                        "rhythm_density": { "type": "number", "minimum": 0.1, "maximum": 1.0, "default": 0.5 },
                        "octave": { "type": "integer", "minimum": 0, "maximum": 8, "default": 4 },
                        "chord_progression": { "type": "array", "items": { "type": "string" } },
                        "velocity": { "type": "integer", "minimum": 1, "maximum": 127, "default": 92 },
                        "region_name": { "type": "string" }
                    }
                }),
            },
            ToolDefinition {
                name: "apply_eq_intent".into(),
                description: "Apply a musical EQ intent ('warmth','air','de-mud','vocal presence','sub tighten') or explicit bands to a track.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "intent_or_bands"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "intent_or_bands": {
                            "description": "Intent string ('warmth','air','de-mud','vocal presence','sub tighten') or band list [{freq_hz, gain_db, q}]"
                        },
                        "slot": { "type": "integer", "minimum": 0 }
                    }
                }),
            },
            ToolDefinition {
                name: "apply_compression_intent".into(),
                description: "Apply a compression style ('punchy drums','vocal opto','bus glue','brickwall limit') or explicit dynamics params to a track.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "style_or_params"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "style_or_params": {
                            "description": "Style string ('punchy drums','vocal opto','bus glue','brickwall limit') or explicit {threshold_db, ratio, attack_ms, release_ms, makeup_db}"
                        },
                        "use_symp": { "type": "boolean", "default": false },
                        "slot": { "type": "integer", "minimum": 0 }
                    }
                }),
            },
            ToolDefinition {
                name: "gain_stage_mix".into(),
                description: "Adjust track fader/trim gains safely within [-96.0, +6.0] dB, optionally targeting LUFS and headroom.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "target_lufs": { "type": "number", "minimum": -60.0, "maximum": -5.0 },
                        "headroom_db": { "type": "number", "minimum": 0.0, "maximum": 24.0 },
                        "tracks": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["track_index"],
                                "properties": {
                                    "track_index": { "type": "integer", "minimum": 0 },
                                    "gain_db": { "type": "number", "minimum": -96.0, "maximum": 6.0 },
                                    "trim_db": { "type": "number" },
                                    "pan": { "type": "number", "minimum": -1.0, "maximum": 1.0 },
                                    "mute": { "type": "boolean" },
                                    "solo": { "type": "boolean" }
                                }
                            }
                        }
                    }
                }),
            },
            ToolDefinition {
                name: "symp_load_instrument".into(),
                description: "Validate against moan_symp::CATALOG and load a SYMP instrument and factory preset onto a track.".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "symp_id"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "symp_id": { "type": "string" },
                        "preset_index": { "type": "integer", "minimum": 0, "default": 0 }
                    }
                }),
            },
            ToolDefinition {
                name: "symp_tweak_params".into(),
                description: "Tweak SYMP instrument or effect parameters by fuzzy/case-insensitive ParamSpec name or numeric index, clamped to [min, max].".into(),
                input_schema: json!({
                    "type": "object",
                    "required": ["track_index", "param_updates"],
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "insert_index": { "type": "integer", "minimum": 0 },
                        "param_updates": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["name_or_index", "value"],
                                "properties": {
                                    "name_or_index": {},
                                    "value": { "type": "number" }
                                }
                            }
                        }
                    }
                }),
            },
            ToolDefinition {
                name: "mix_doctor_analyze".into(),
                description: "Analyze audio (session track/master render, WAV path, or float arrays) for BS.1770 LUFS, true peak, crest factor, 6-band spectral tilt, stereo correlation, and transient density.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "start_bar": { "type": "number", "minimum": 0.0, "default": 0.0 },
                        "bars": { "type": "number", "minimum": 0.25, "maximum": 64.0, "default": 2.0 },
                        "wav_path": { "type": "string" },
                        "samples_l": { "type": "array", "items": { "type": "number" } },
                        "samples_r": { "type": "array", "items": { "type": "number" } },
                        "sample_rate": { "type": "integer", "minimum": 8000, "maximum": 192000, "default": 48000 }
                    }
                }),
            },
            ToolDefinition {
                name: "mix_doctor_compare_fx".into(),
                description: "Compare pre-FX vs post-FX audio (via offline session render, WAV paths, or float arrays) and return signed acoustic deltas and diagnostics.".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "track_index": { "type": "integer", "minimum": 0 },
                        "start_bar": { "type": "number", "minimum": 0.0, "default": 0.0 },
                        "bars": { "type": "number", "minimum": 0.25, "maximum": 64.0, "default": 2.0 },
                        "pre_wav_path": { "type": "string" },
                        "post_wav_path": { "type": "string" },
                        "pre_l": { "type": "array", "items": { "type": "number" } },
                        "pre_r": { "type": "array", "items": { "type": "number" } },
                        "post_l": { "type": "array", "items": { "type": "number" } },
                        "post_r": { "type": "array", "items": { "type": "number" } },
                        "sample_rate": { "type": "integer", "minimum": 8000, "maximum": 192000, "default": 48000 }
                    }
                }),
            },
        ]
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, McpError> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| McpError::internal("session lock poisoned"))?;
        match name {
            "daw_open_project" => handle_open_project(&mut session, &args),
            "daw_save_project" => handle_save_project(&mut session, &args),
            "daw_get_session" => handle_get_session(&session, &args),
            "daw_add_track" => handle_add_track(&mut session, &args),
            "daw_set_tempo" => handle_set_tempo(&mut session, &args),
            "symp_list_catalog" => handle_symp_list_catalog(&args),
            "create_euclidean_pattern" => handle_create_euclidean_pattern(&mut session, &args),
            "compose_in_scale" => handle_compose_in_scale(&mut session, &args),
            "apply_eq_intent" => handle_apply_eq_intent(&mut session, &args),
            "apply_compression_intent" => handle_apply_compression_intent(&mut session, &args),
            "gain_stage_mix" => handle_gain_stage_mix(&mut session, &args),
            "symp_load_instrument" => handle_symp_load_instrument(&mut session, &args),
            "symp_tweak_params" => handle_symp_tweak_params(&mut session, &args),
            "mix_doctor_analyze" => handle_mix_doctor_analyze(&session, &args),
            "mix_doctor_compare_fx" => handle_mix_doctor_compare_fx(&session, &args),
            _ => Err(McpError::method_not_found(format!("unknown tool '{name}'"))),
        }
    }
}

fn req_usize(args: &Value, key: &str) -> Result<usize, McpError> {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| McpError::invalid_params(format!("missing or invalid integer '{key}'")))
}

fn opt_usize(args: &Value, key: &str) -> Result<Option<usize>, McpError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|u| usize::try_from(u).ok())
            .map(Some)
            .ok_or_else(|| {
                McpError::invalid_params(format!("'{key}' must be a non-negative integer"))
            }),
    }
}

fn opt_u32(args: &Value, key: &str, default: u32) -> Result<u32, McpError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .and_then(|u| u32::try_from(u).ok())
            .ok_or_else(|| {
                McpError::invalid_params(format!("'{key}' must be a valid u32 integer"))
            }),
    }
}

fn opt_i64(args: &Value, key: &str, default: i64) -> Result<i64, McpError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_i64()
            .ok_or_else(|| McpError::invalid_params(format!("'{key}' must be an integer"))),
    }
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, McpError> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| McpError::invalid_params(format!("missing or invalid string '{key}'")))
}

fn opt_f32(args: &Value, key: &str, default: f32) -> Result<f32, McpError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_f64()
            .map(|x| x as f32)
            .ok_or_else(|| McpError::invalid_params(format!("'{key}' must be a number"))),
    }
}

fn handle_open_project(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let path_str = req_str(args, "path")?;
    let opened = McpDawSession::open(&PathBuf::from(path_str))?;
    *session = opened;
    Ok(json!({
        "opened": path_str,
        "name": session.project.name,
        "tempo": session.project.tempo,
        "tracks": session.project.tracks.len(),
        "song_rev": session.song_rev
    }))
}

fn handle_save_project(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let path_buf = args
        .get("path")
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let saved = session.save(path_buf.as_deref())?;
    Ok(json!({
        "saved": saved.display().to_string(),
        "song_rev": session.song_rev
    }))
}

fn handle_get_session(session: &McpDawSession, args: &Value) -> Result<Value, McpError> {
    let include_notes = args
        .get("include_notes")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let tracks: Vec<Value> = session
        .project
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let note_count: usize = t.regions.iter().map(|r| r.notes.len()).sum();
            let mut obj = json!({
                "index": idx,
                "name": t.name,
                "kind": format!("{:?}", t.kind),
                "volume_db": t.volume_db,
                "pan": t.pan,
                "mute": t.mute,
                "solo": t.solo,
                "instrument": t.instrument,
                "symp": session.symp_instruments.get(&idx),
                "fx": t.fx.iter().enumerate().map(|(slot, ins)| json!({
                    "slot": slot,
                    "kind": ins.kind,
                    "bypass": ins.bypass,
                    "params": ins.params,
                    "symp_fx": session.symp_effects.get(&(idx, slot)),
                })).collect::<Vec<_>>(),
                "region_count": t.regions.len(),
                "note_count": note_count,
            });
            if include_notes {
                if let Some(map) = obj.as_object_mut() {
                    map.insert("regions".into(), json!(t.regions));
                }
            }
            obj
        })
        .collect();

    Ok(json!({
        "name": session.project.name,
        "project_path": session.project_path.as_ref().map(|p| p.display().to_string()),
        "song_rev": session.song_rev,
        "sample_rate": session.sample_rate,
        "tempo": session.project.tempo,
        "sig": session.project.sig,
        "master_vol": session.project.master_vol,
        "tracks": tracks,
    }))
}

fn handle_add_track(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let name = req_str(args, "name")?.trim().to_string();
    if name.is_empty() {
        return Err(McpError::invalid_params("track name cannot be empty"));
    }
    let kind_str = args
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("Instrument");
    let kind = match kind_str.to_ascii_lowercase().as_str() {
        "instrument" => TrackKindDoc::Instrument,
        "audio" => TrackKindDoc::Audio,
        "drummer" => TrackKindDoc::Drummer,
        "bus" => TrackKindDoc::Bus,
        "aux" => TrackKindDoc::Aux,
        other => {
            return Err(McpError::invalid_params(format!(
                "unsupported track kind '{other}'"
            )))
        }
    };

    let idx = SessionTransaction::run(
        session,
        |s| {
            if s.project.tracks.len() >= MAX_TRACKS {
                return Err(crate::transaction::TransactionError::validation(format!(
                    "track count reached MAX_TRACKS ({MAX_TRACKS})"
                )));
            }
            Ok(())
        },
        |s| {
            let idx = s.project.tracks.len();
            s.project.tracks.push(TrackDoc {
                name: name.clone(),
                kind,
                ..TrackDoc::default()
            });
            Ok(idx)
        },
    )?;

    Ok(json!({
        "track_index": idx,
        "name": name,
        "kind": kind_str,
        "song_rev": session.song_rev,
    }))
}

fn handle_set_tempo(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let bpm = opt_f32(args, "bpm", f32::NAN)?;
    SessionTransaction::run(
        session,
        |_| {
            validate_bpm(bpm)?;
            Ok(())
        },
        |s| {
            s.project.tempo = bpm;
            Ok(())
        },
    )?;
    Ok(json!({
        "tempo": session.project.tempo,
        "song_rev": session.song_rev
    }))
}

fn handle_symp_list_catalog(args: &Value) -> Result<Value, McpError> {
    let filter = args
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("all")
        .to_ascii_lowercase();
    let entries: Vec<Value> = moan_symp::CATALOG
        .iter()
        .filter(|e| match filter.as_str() {
            "instrument" | "instruments" => e.kind == SympKind::Instrument,
            "effect" | "effects" | "fx" => e.kind == SympKind::Effect,
            _ => true,
        })
        .map(|e| {
            json!({
                "id": e.id,
                "name": e.name,
                "category": e.category,
                "tagline": e.tagline,
                "kind": match e.kind {
                    SympKind::Instrument => "instrument",
                    SympKind::Effect => "effect",
                }
            })
        })
        .collect();
    Ok(json!({
        "count": entries.len(),
        "entries": entries
    }))
}

/// Bjorklund Euclidean rhythm generator returning `steps` booleans with `pulses` active hits.
pub fn bjorklund(steps: usize, pulses: usize, rotation: isize) -> Vec<bool> {
    if steps == 0 {
        return Vec::new();
    }
    let pulses = pulses.min(steps);
    if pulses == 0 {
        return vec![false; steps];
    }
    if pulses == steps {
        return vec![true; steps];
    }

    let mut groups: Vec<Vec<bool>> = Vec::with_capacity(steps);
    for _ in 0..pulses {
        groups.push(vec![true]);
    }
    for _ in 0..(steps - pulses) {
        groups.push(vec![false]);
    }

    let mut left_count = pulses;
    let mut right_count = steps - pulses;

    while right_count > 1 && left_count > 0 {
        let pair_count = left_count.min(right_count);
        let split_at = groups.len() - right_count;
        for i in 0..pair_count {
            let suffix = groups[split_at + i].clone();
            groups[i].extend_from_slice(&suffix);
        }
        groups.truncate(split_at + right_count - pair_count);
        let new_right = if right_count > left_count {
            right_count - pair_count
        } else {
            left_count - pair_count
        };
        left_count = pair_count;
        right_count = new_right;
    }

    let mut flat = Vec::with_capacity(steps);
    for g in groups {
        flat.extend(g);
    }
    if flat.len() == steps {
        let rot = rotation.rem_euclid(steps as isize) as usize;
        flat.rotate_right(rot);
    }
    flat
}

fn parse_pitch_or_drum(val: Option<&Value>) -> Result<u8, McpError> {
    let Some(v) = val else {
        return Ok(36);
    };
    if let Some(n) = v.as_i64() {
        return validate_pitch(n).map_err(McpError::from);
    }
    let Some(raw) = v.as_str() else {
        return Err(McpError::invalid_params(
            "pitch_or_drum must be a MIDI integer (0..127), note name, or drum name",
        ));
    };
    let s = raw.trim().to_ascii_lowercase();
    let drum = match s.as_str() {
        "kick" | "bd" | "bass_drum" | "bassdrum" => Some(36),
        "rim" | "rimshot" | "sidestick" => Some(37),
        "snare" | "sd" | "snare_drum" => Some(38),
        "clap" | "handclap" | "cp" => Some(39),
        "low_tom" | "tom_low" | "floor_tom" => Some(41),
        "closed_hat" | "closed_hihat" | "hihat" | "hh" | "ch" => Some(42),
        "pedal_hat" => Some(44),
        "mid_tom" | "tom_mid" => Some(47),
        "open_hat" | "open_hihat" | "oh" => Some(46),
        "crash" | "crash_cymbal" => Some(49),
        "high_tom" | "tom_high" => Some(50),
        "ride" | "ride_cymbal" => Some(51),
        "cowbell" | "cb" => Some(56),
        _ => None,
    };
    if let Some(p) = drum {
        return Ok(p);
    }
    parse_note_name(raw)
        .ok_or_else(|| McpError::invalid_params(format!("unrecognized pitch_or_drum '{raw}'")))
}

fn parse_note_name(raw: &str) -> Option<u8> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let mut chars = s.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0i16,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (accidental, oct_str) = if let Some(after) = rest.strip_prefix('#') {
        (1i16, after)
    } else if let Some(after) = rest.strip_prefix('b') {
        (-1i16, after)
    } else {
        (0i16, rest.as_str())
    };
    let octave: i16 = if oct_str.is_empty() {
        4
    } else {
        oct_str.parse().ok()?
    };
    let midi = (octave + 1) * 12 + base + accidental;
    if (0..=127).contains(&midi) {
        Some(midi as u8)
    } else {
        None
    }
}

fn parse_root_pitch_class(val: &Value) -> Result<u8, McpError> {
    if let Some(n) = val.as_i64() {
        if !(0..=127).contains(&n) {
            return Err(McpError::invalid_params("root pitch class out of range"));
        }
        return Ok((n % 12) as u8);
    }
    let s = val
        .as_str()
        .ok_or_else(|| McpError::invalid_params("root must be note name or pitch class"))?;
    let pc = parse_note_name(s)
        .map(|m| m % 12)
        .ok_or_else(|| McpError::invalid_params(format!("invalid root note '{s}'")))?;
    Ok(pc)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleKind {
    Major,
    Minor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Pentatonic,
    HarmonicMinor,
    WholeTone,
}

impl ScaleKind {
    pub fn parse(name: &str) -> Option<Self> {
        let norm: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match norm.as_str() {
            "major" | "ionian" | "maj" => Some(Self::Major),
            "minor" | "naturalminor" | "aeolian" | "min" => Some(Self::Minor),
            "dorian" => Some(Self::Dorian),
            "phrygian" => Some(Self::Phrygian),
            "lydian" => Some(Self::Lydian),
            "mixolydian" => Some(Self::Mixolydian),
            "pentatonic" | "majorpentatonic" => Some(Self::Pentatonic),
            "harmonicminor" | "harmminor" => Some(Self::HarmonicMinor),
            "wholetone" => Some(Self::WholeTone),
            _ => None,
        }
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Pentatonic => &[0, 2, 4, 7, 9],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::WholeTone => &[0, 2, 4, 6, 8, 10],
        }
    }
}

fn handle_create_euclidean_pattern(
    session: &mut McpDawSession,
    args: &Value,
) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let steps = req_usize(args, "steps")?;
    let pulses = req_usize(args, "pulses")?;
    let rotation_i64 = opt_i64(args, "rotation", 0)?;
    let rotation = isize::try_from(rotation_i64)
        .map_err(|_| McpError::invalid_params("'rotation' is out of range"))?;
    let pitch = parse_pitch_or_drum(args.get("pitch_or_drum"))?;
    let start_bar = opt_f32(args, "start_bar", 0.0)?;
    let bars = opt_f32(args, "bars", 1.0)?;
    let velocity = opt_i64(args, "velocity", 100)?;
    let region_name = args
        .get("region_name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("Euclidean E({pulses},{steps})"));

    let vel = validate_velocity(velocity)?;

    let hits = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            if steps == 0 || steps > 64 {
                return Err(crate::transaction::TransactionError::validation(
                    "steps must be within 1..=64",
                ));
            }
            if pulses > steps {
                return Err(crate::transaction::TransactionError::validation(format!(
                    "pulses ({pulses}) cannot exceed steps ({steps})"
                )));
            }
            if !start_bar.is_finite() || start_bar < 0.0 {
                return Err(crate::transaction::TransactionError::validation(
                    "start_bar must be >= 0.0",
                ));
            }
            if !bars.is_finite() || bars <= 0.0 || bars > 64.0 {
                return Err(crate::transaction::TransactionError::validation(
                    "bars must be within (0.0, 64.0]",
                ));
            }
            Ok(())
        },
        |s| {
            let beats_per_bar =
                f32::from(s.project.sig.0.max(1)) * 4.0 / f32::from(s.project.sig.1.max(1));
            let total_beats = bars * beats_per_bar;
            let pattern = bjorklund(steps, pulses, rotation);
            let step_beats = beats_per_bar / (steps as f32);
            let note_len = (step_beats * 0.75).max(0.05);

            let mut notes = Vec::new();
            let mut beat_cursor = 0.0f32;
            while beat_cursor + 1e-4 < total_beats {
                for (step_idx, &active) in pattern.iter().enumerate() {
                    if active {
                        let start = beat_cursor + (step_idx as f32) * step_beats;
                        if start < total_beats - 1e-4 {
                            let accent = if step_idx == 0 {
                                vel
                            } else {
                                vel.saturating_sub(8).max(1)
                            };
                            notes.push(NoteDoc {
                                start,
                                len: note_len.min((total_beats - start).max(0.05)),
                                pitch,
                                vel: accent,
                            });
                        }
                    }
                }
                beat_cursor += beats_per_bar;
            }

            let count = notes.len();
            s.project.tracks[track_index].regions.push(RegionDoc {
                name: region_name.clone(),
                start_bar,
                len_bars: bars,
                notes,
                ..RegionDoc::default()
            });
            Ok((pattern, count))
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "pitch": pitch,
        "steps": steps,
        "pulses": pulses,
        "rotation": rotation,
        "pattern": hits.0,
        "notes_created": hits.1,
        "song_rev": session.song_rev
    }))
}

fn parse_roman_degree(token: &str) -> usize {
    let t: String = token
        .trim()
        .chars()
        .take_while(|c| matches!(c, 'I' | 'V' | 'i' | 'v'))
        .collect();
    match t.to_ascii_uppercase().as_str() {
        "I" => 0,
        "II" => 1,
        "III" => 2,
        "IV" => 3,
        "V" => 4,
        "VI" => 5,
        "VII" => 6,
        _ => 0,
    }
}

fn handle_compose_in_scale(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let root_val = args
        .get("root")
        .ok_or_else(|| McpError::invalid_params("missing 'root'"))?;
    let root_pc = parse_root_pitch_class(root_val)?;
    let scale_str = req_str(args, "scale_name")?;
    let scale = ScaleKind::parse(scale_str).ok_or_else(|| {
        McpError::invalid_params(format!("unsupported scale_name '{scale_str}'"))
    })?;
    let bars = opt_f32(args, "bars", 4.0)?;
    let start_bar = opt_f32(args, "start_bar", 0.0)?;
    let rhythm_density = opt_f32(args, "rhythm_density", 0.5)?;
    let octave = opt_i64(args, "octave", 4)?;
    let velocity = opt_i64(args, "velocity", 92)?;
    let chord_prog: Vec<String> = args
        .get("chord_progression")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_else(|| vec!["I".into(), "IV".into(), "V".into(), "I".into()]);
    let region_name = args
        .get("region_name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("{scale_str} Composition"));

    let vel = validate_velocity(velocity)?;

    let notes_created = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            if !bars.is_finite() || bars <= 0.0 || bars > 64.0 {
                return Err(crate::transaction::TransactionError::validation(
                    "bars must be within (0.0, 64.0]",
                ));
            }
            if !start_bar.is_finite() || start_bar < 0.0 {
                return Err(crate::transaction::TransactionError::validation(
                    "start_bar must be >= 0.0",
                ));
            }
            if !rhythm_density.is_finite() || !(0.1..=1.0).contains(&rhythm_density) {
                return Err(crate::transaction::TransactionError::validation(
                    "rhythm_density must be within [0.1, 1.0]",
                ));
            }
            if !(0..=8).contains(&octave) {
                return Err(crate::transaction::TransactionError::validation(
                    "octave must be within 0..=8",
                ));
            }
            Ok(())
        },
        |s| {
            let intervals = scale.intervals();
            let beats_per_bar =
                f32::from(s.project.sig.0.max(1)) * 4.0 / f32::from(s.project.sig.1.max(1));
            let total_beats = bars * beats_per_bar;
            let mut base_i16 = (octave as i16 + 1) * 12 + i16::from(root_pc);
            while base_i16 < 24 {
                base_i16 += 12;
            }
            while base_i16 > 96 {
                base_i16 -= 12;
            }
            let base_midi = base_i16 as u8;
            let mut chord_base = base_midi.saturating_sub(12);
            while chord_base < 24 {
                chord_base += 12;
            }
            let bar_count = bars.ceil().max(1.0) as usize;
            let prog = if chord_prog.is_empty() {
                vec!["I".to_string()]
            } else {
                chord_prog
            };

            let mut notes = Vec::new();
            let slots_per_bar = ((rhythm_density * 8.0).round() as usize).clamp(1, 8);
            let melody_step = beats_per_bar / (slots_per_bar as f32);

            for bar_idx in 0..bar_count {
                let bar_start = (bar_idx as f32) * beats_per_bar;
                let bar_end = ((bar_idx + 1) as f32 * beats_per_bar).min(total_beats);
                let bar_span = (bar_end - bar_start).max(0.0);
                if bar_span <= 1e-4 {
                    break;
                }
                let deg = parse_roman_degree(&prog[bar_idx % prog.len()]);
                let n = intervals.len();

                // Diatonic triad strictly quantized to the active scale, respecting fractional bars.
                let chord_len = (bar_span * 0.92).max(0.05).min(bar_span);
                for chord_offset in [0usize, 2, 4] {
                    let idx = deg + chord_offset;
                    let oct_shift = (idx / n) as u8 * 12;
                    let pitch = (chord_base + intervals[idx % n] + oct_shift).min(127);
                    notes.push(NoteDoc {
                        start: bar_start,
                        len: chord_len,
                        pitch,
                        vel: (vel as f32 * 0.8).round().max(1.0) as u8,
                    });
                }

                // Scale-locked melodic phrase over the bar.
                for step_idx in 0..slots_per_bar {
                    let scale_pos = (deg + step_idx * 2 + (bar_idx % 3)) % n;
                    let oct_bump = if step_idx % 4 == 3 { 12 } else { 0 };
                    let pitch = (base_midi + intervals[scale_pos] + oct_bump).min(127);
                    let start = bar_start + (step_idx as f32) * melody_step;
                    if start < total_beats - 1e-4 {
                        let remaining = (total_beats - start).max(0.05);
                        notes.push(NoteDoc {
                            start,
                            len: (melody_step * 0.8).max(0.05).min(remaining),
                            pitch,
                            vel,
                        });
                    }
                }
            }

            let count = notes.len();
            s.project.tracks[track_index].regions.push(RegionDoc {
                name: region_name,
                start_bar,
                len_bars: bars,
                notes,
                ..RegionDoc::default()
            });
            Ok(count)
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "root_pitch_class": root_pc,
        "scale_name": scale_str,
        "scale_intervals": scale.intervals(),
        "notes_created": notes_created,
        "song_rev": session.song_rev
    }))
}

fn handle_apply_eq_intent(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let spec_val = args
        .get("intent_or_bands")
        .or_else(|| args.get("intent"))
        .or_else(|| args.get("bands"))
        .ok_or_else(|| McpError::invalid_params("missing 'intent_or_bands'"))?;
    let slot_opt = opt_usize(args, "slot")?;

    // ChannelEq params: [Low dB (-18..18), Mid dB (-18..18), Mid Freq Hz (100..8000), Mid Q (0.3..8.0), High dB (-18..18)]
    let eq_params = parse_eq_params(spec_val)?;

    let slot = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            let track = &s.project.tracks[track_index];
            if let Some(slot) = slot_opt {
                if slot > track.fx.len() || slot >= MAX_INSERTS {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "EQ slot {slot} out of range"
                    )));
                }
            }
            for (i, (&v, info)) in eq_params
                .iter()
                .zip(FxKind::ChannelEq.params())
                .enumerate()
            {
                if !v.is_finite() || !(info.min..=info.max).contains(&v) {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "EQ param {i} ('{}') value {v} out of range [{}, {}]",
                        info.name, info.min, info.max
                    )));
                }
            }
            Ok(())
        },
        |s| {
            let track = &mut s.project.tracks[track_index];
            let target_slot = slot_opt.unwrap_or_else(|| {
                track
                    .fx
                    .iter()
                    .position(|ins| FxKind::from_name(&ins.kind) == Some(FxKind::ChannelEq))
                    .unwrap_or(track.fx.len())
            });
            if target_slot >= MAX_INSERTS {
                return Err(crate::transaction::TransactionError::validation(format!(
                    "track {track_index} already has MAX_INSERTS ({MAX_INSERTS}) effects"
                )));
            }
            let doc = InsertDoc {
                kind: FxKind::ChannelEq.name().to_string(),
                params: eq_params.clone(),
                ..InsertDoc::default()
            };
            if target_slot < track.fx.len() {
                track.fx[target_slot] = doc;
                s.symp_effects.remove(&(track_index, target_slot));
            } else {
                track.fx.push(doc);
                track.inserts.push(FxKind::ChannelEq.name().to_string());
            }
            Ok(target_slot)
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "slot": slot,
        "kind": FxKind::ChannelEq.name(),
        "params": eq_params,
        "song_rev": session.song_rev
    }))
}

fn parse_eq_params(val: &Value) -> Result<Vec<f32>, McpError> {
    if let Some(intent) = val.as_str() {
        return eq_intent_preset(intent);
    }
    if let Some(obj) = val.as_object() {
        if let Some(intent) = obj.get("intent").and_then(Value::as_str) {
            return eq_intent_preset(intent);
        }
        if let Some(bands) = obj.get("bands").and_then(Value::as_array) {
            return eq_bands_to_params(bands);
        }
        // Single explicit band `{freq_hz, gain_db, q}`
        if obj.contains_key("freq_hz") && obj.contains_key("gain_db") {
            return eq_bands_to_params(std::slice::from_ref(val));
        }
    }
    if let Some(bands) = val.as_array() {
        return eq_bands_to_params(bands);
    }
    Err(McpError::invalid_params(
        "intent_or_bands must be an intent string or {freq_hz, gain_db, q} band(s)",
    ))
}

fn eq_intent_preset(intent: &str) -> Result<Vec<f32>, McpError> {
    let key: String = intent
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '_'], " ");
    let params = match key.as_str() {
        "warmth" | "warm" => vec![3.5, 1.5, 280.0, 0.8, -1.5],
        "air" | "airy" | "sparkle" => vec![0.0, 1.0, 4500.0, 0.9, 4.5],
        "de mud" | "demud" | "clean" => vec![-1.5, -4.5, 320.0, 1.4, 0.5],
        "vocal presence" | "presence" => vec![-1.0, 3.5, 3000.0, 1.2, 2.0],
        "sub tighten" | "tighten" | "tight sub" => vec![-5.0, 1.5, 140.0, 1.1, 0.0],
        other => {
            return Err(McpError::invalid_params(format!(
                "unknown EQ intent '{other}' (expected warmth, air, de-mud, vocal presence, or sub tighten)"
            )))
        }
    };
    Ok(params)
}

fn eq_bands_to_params(bands: &[Value]) -> Result<Vec<f32>, McpError> {
    if bands.is_empty() {
        return Err(McpError::invalid_params("EQ bands array cannot be empty"));
    }
    let mut low_db = 0.0f32;
    let mut mid_db = 0.0f32;
    let mut mid_freq = 1000.0f32;
    let mut mid_q = 1.0f32;
    let mut high_db = 0.0f32;

    for b in bands {
        let freq = opt_f32(b, "freq_hz", f32::NAN)?;
        let gain = opt_f32(b, "gain_db", f32::NAN)?;
        let q = opt_f32(b, "q", 1.0)?;
        if !freq.is_finite() || !(20.0..=20_000.0).contains(&freq) {
            return Err(McpError::invalid_params(format!(
                "EQ band freq_hz {freq} out of range [20, 20000]"
            )));
        }
        if !gain.is_finite() || !(-18.0..=18.0).contains(&gain) {
            return Err(McpError::invalid_params(format!(
                "EQ band gain_db {gain} out of range [-18, 18]"
            )));
        }
        if !q.is_finite() || !(0.3..=8.0).contains(&q) {
            return Err(McpError::invalid_params(format!(
                "EQ band q {q} out of range [0.3, 8.0]"
            )));
        }
        if freq < 180.0 {
            low_db = (low_db + gain).clamp(-18.0, 18.0);
        } else if freq > 5500.0 {
            high_db = (high_db + gain).clamp(-18.0, 18.0);
        } else {
            mid_db = gain;
            mid_freq = freq.clamp(100.0, 8000.0);
            mid_q = q;
        }
    }

    Ok(vec![low_db, mid_db, mid_freq, mid_q, high_db])
}

fn handle_apply_compression_intent(
    session: &mut McpDawSession,
    args: &Value,
) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let spec_val = args
        .get("style_or_params")
        .or_else(|| args.get("style"))
        .ok_or_else(|| McpError::invalid_params("missing 'style_or_params'"))?;
    let use_symp = args
        .get("use_symp")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let slot_opt = opt_usize(args, "slot")?;

    // [Threshold (-60..0), Ratio (1..20), Attack (0.1..100), Release (10..1000), Make-up (0..24)]
    let (comp_params, symp_mode) = parse_compression_params(spec_val)?;
    let sr = session.sample_rate as f32;

    let (slot, kind_name) = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            let track = &s.project.tracks[track_index];
            if let Some(slot) = slot_opt {
                if slot > track.fx.len() || slot >= MAX_INSERTS {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "Compressor slot {slot} out of range"
                    )));
                }
            }
            for (i, (&v, info)) in comp_params
                .iter()
                .zip(FxKind::Compressor.params())
                .enumerate()
            {
                if !v.is_finite() || !(info.min..=info.max).contains(&v) {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "Compressor param {i} ('{}') value {v} out of range [{}, {}]",
                        info.name, info.min, info.max
                    )));
                }
            }
            Ok(())
        },
        |s| {
            let track = &mut s.project.tracks[track_index];
            let target_slot = slot_opt.unwrap_or_else(|| {
                track
                    .fx
                    .iter()
                    .position(|ins| {
                        FxKind::from_name(&ins.kind) == Some(FxKind::Compressor)
                            || ins.symp_fx.as_deref() == Some("org.symp.fx.dynamics")
                            || ins.kind == "org.symp.fx.dynamics"
                    })
                    .unwrap_or(track.fx.len())
            });
            if target_slot >= MAX_INSERTS {
                return Err(crate::transaction::TransactionError::validation(format!(
                    "track {track_index} already has MAX_INSERTS ({MAX_INSERTS}) effects"
                )));
            }

            if use_symp {
                let symp_id = "org.symp.fx.dynamics";
                let fx = moan_symp::instantiate_effect(symp_id, sr).ok_or_else(|| {
                    crate::transaction::TransactionError::apply(
                        "failed to instantiate org.symp.fx.dynamics",
                    )
                })?;
                let specs = fx.param_specs();
                let mut native_params: Vec<f32> =
                    specs.iter().map(|sp| fx.get_param(sp.id)).collect();
                // Map Mode (0), Threshold (1), Ratio (2), Attack (3), Release (4), Makeup (11)
                if !native_params.is_empty() {
                    native_params[0] = specs[0].clamp(symp_mode as f32);
                }
                if native_params.len() > 1 {
                    native_params[1] = specs[1].clamp(comp_params[0]);
                }
                if native_params.len() > 2 {
                    native_params[2] = specs[2].clamp(comp_params[1]);
                }
                if native_params.len() > 3 {
                    native_params[3] = specs[3].clamp(comp_params[2]);
                }
                if native_params.len() > 4 {
                    native_params[4] = specs[4].clamp(comp_params[3]);
                }
                if native_params.len() > 11 {
                    native_params[11] = specs[11].clamp(comp_params[4]);
                }

                let norm_params: Vec<f32> = native_params
                    .iter()
                    .zip(specs.iter())
                    .map(|(&v, sp)| {
                        let span = (sp.max - sp.min).max(1e-6);
                        ((v - sp.min) / span).clamp(0.0, 1.0)
                    })
                    .collect();

                let entry_name = moan_symp::find_entry(symp_id)
                    .map(|e| e.name)
                    .unwrap_or(symp_id);
                let doc = InsertDoc {
                    kind: entry_name.to_string(),
                    params: norm_params,
                    symp_fx: Some(symp_id.to_string()),
                    ..InsertDoc::default()
                };
                if target_slot < track.fx.len() {
                    track.fx[target_slot] = doc;
                } else {
                    track.fx.push(doc);
                    track.inserts.push(entry_name.to_string());
                }
                s.symp_effects.insert(
                    (track_index, target_slot),
                    SympFxState {
                        id: symp_id.to_string(),
                        preset: 0,
                        params: native_params,
                    },
                );
                Ok((target_slot, symp_id.to_string()))
            } else {
                let kind_name = FxKind::Compressor.name().to_string();
                let doc = InsertDoc {
                    kind: kind_name.clone(),
                    params: comp_params.clone(),
                    ..InsertDoc::default()
                };
                if target_slot < track.fx.len() {
                    track.fx[target_slot] = doc;
                    s.symp_effects.remove(&(track_index, target_slot));
                } else {
                    track.fx.push(doc);
                    track.inserts.push(kind_name.clone());
                }
                Ok((target_slot, kind_name))
            }
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "slot": slot,
        "kind": kind_name,
        "params": comp_params,
        "song_rev": session.song_rev
    }))
}

fn parse_compression_params(val: &Value) -> Result<(Vec<f32>, usize), McpError> {
    if let Some(style) = val.as_str() {
        return compression_style_preset(style);
    }
    if let Some(obj) = val.as_object() {
        if let Some(style) = obj.get("style").and_then(Value::as_str) {
            return compression_style_preset(style);
        }
        let thr = opt_f32(val, "threshold_db", -18.0)?;
        let ratio = opt_f32(val, "ratio", 3.0)?;
        let atk = opt_f32(val, "attack_ms", 10.0)?;
        let rel = opt_f32(val, "release_ms", 120.0)?;
        let makeup = opt_f32(val, "makeup_db", 0.0)?;
        return Ok((vec![thr, ratio, atk, rel, makeup], 0));
    }
    Err(McpError::invalid_params(
        "style_or_params must be a style string or {threshold_db, ratio, attack_ms, release_ms, makeup_db}",
    ))
}

fn compression_style_preset(style: &str) -> Result<(Vec<f32>, usize), McpError> {
    let key: String = style
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '_'], " ");
    match key.as_str() {
        "punchy drums" | "drums" => Ok((vec![-16.0, 4.5, 18.0, 85.0, 2.5], 0)),
        "vocal opto" | "opto" | "vocal" => Ok((vec![-20.0, 3.0, 12.0, 220.0, 3.0], 1)),
        "bus glue" | "glue" => Ok((vec![-14.0, 2.0, 25.0, 180.0, 1.5], 3)),
        "brickwall limit" | "brickwall" | "limit" | "limiter" => {
            Ok((vec![-6.0, 20.0, 0.1, 50.0, 0.0], 0))
        }
        other => Err(McpError::invalid_params(format!(
            "unknown compression style '{other}' (expected punchy drums, vocal opto, bus glue, or brickwall limit)"
        ))),
    }
}

fn handle_gain_stage_mix(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let target_lufs = args
        .get("target_lufs")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let headroom_db = args
        .get("headroom_db")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let track_updates = args.get("tracks").and_then(Value::as_array).cloned();

    // If automatic target_lufs is requested without explicit per-track gain overrides, measure
    // current mix loudness offline before entering the transaction.
    let auto_trim_db = if let Some(target) = target_lufs {
        if !target.is_finite() || !(-60.0..=-5.0).contains(&target) {
            return Err(McpError::invalid_params(format!(
                "target_lufs {target} out of range [-60.0, -5.0]"
            )));
        }
        if !session.project.tracks.is_empty() && track_updates.is_none() {
            let rendered = session.render_audio(None, 0.0, 1.0, true)?;
            let report = analyze_audio(&rendered.left, &rendered.right, rendered.sample_rate)
                .map_err(|e| McpError::internal(e.message))?;
            if report.integrated_lufs > moan_core::loudness::SILENCE_LUFS + 1.0 {
                let mut trim = target - report.integrated_lufs;
                if let Some(hr) = headroom_db {
                    let max_tp = -hr.clamp(0.0, 24.0);
                    if report.true_peak_dbtp + trim > max_tp {
                        trim = max_tp - report.true_peak_dbtp;
                    }
                }
                Some(trim.clamp(-24.0, 12.0))
            } else {
                Some(0.0)
            }
        } else {
            Some(0.0)
        }
    } else {
        headroom_db.map(|hr| -hr.clamp(0.0, 24.0) * 0.25)
    };

    let adjusted = SessionTransaction::run(
        session,
        |s| {
            if let Some(hr) = headroom_db {
                if !hr.is_finite() || !(0.0..=24.0).contains(&hr) {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "headroom_db {hr} out of range [0.0, 24.0]"
                    )));
                }
            }
            if let Some(ref updates) = track_updates {
                for item in updates {
                    let t_idx = item
                        .get("track_index")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| {
                            crate::transaction::TransactionError::validation(
                                "each entry in tracks requires integer track_index",
                            )
                        })? as usize;
                    validate_track_index(&s.project, t_idx)?;
                    if let Some(g) = item.get("gain_db").and_then(Value::as_f64) {
                        validate_gain_db(g as f32)?;
                    }
                    if let Some(trim) = item.get("trim_db").and_then(Value::as_f64) {
                        let t = trim as f32;
                        if !t.is_finite() {
                            return Err(crate::transaction::TransactionError::validation(
                                "trim_db must be finite",
                            ));
                        }
                    }
                    if let Some(pan) = item.get("pan").and_then(Value::as_f64) {
                        let p = pan as f32;
                        if !p.is_finite() || !(-1.0..=1.0).contains(&p) {
                            return Err(crate::transaction::TransactionError::validation(format!(
                                "pan {p} out of range [-1.0, 1.0]"
                            )));
                        }
                    }
                }
            }
            Ok(())
        },
        |s| {
            let mut summary = Vec::new();
            if let Some(ref updates) = track_updates {
                for item in updates {
                    let t_idx = item
                        .get("track_index")
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as usize;
                    let tr = &mut s.project.tracks[t_idx];
                    if let Some(g) = item.get("gain_db").and_then(Value::as_f64) {
                        tr.volume_db = (g as f32).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
                    }
                    if let Some(trim) = item.get("trim_db").and_then(Value::as_f64) {
                        tr.volume_db = (tr.volume_db + trim as f32).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
                    }
                    if let Some(pan) = item.get("pan").and_then(Value::as_f64) {
                        tr.pan = (pan as f32).clamp(-1.0, 1.0);
                    }
                    if let Some(m) = item.get("mute").and_then(Value::as_bool) {
                        tr.mute = m;
                    }
                    if let Some(solo) = item.get("solo").and_then(Value::as_bool) {
                        tr.solo = solo;
                    }
                    summary.push(json!({
                        "track_index": t_idx,
                        "volume_db": tr.volume_db,
                        "pan": tr.pan,
                    }));
                }
            } else if let Some(trim) = auto_trim_db {
                for (t_idx, tr) in s.project.tracks.iter_mut().enumerate() {
                    if !tr.mute {
                        tr.volume_db = (tr.volume_db + trim).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
                    }
                    summary.push(json!({
                        "track_index": t_idx,
                        "volume_db": tr.volume_db,
                        "pan": tr.pan,
                    }));
                }
            }
            Ok(summary)
        },
    )?;

    Ok(json!({
        "tracks": adjusted,
        "target_lufs": target_lufs,
        "headroom_db": headroom_db,
        "song_rev": session.song_rev
    }))
}

fn handle_symp_load_instrument(
    session: &mut McpDawSession,
    args: &Value,
) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let symp_id = req_str(args, "symp_id")?.to_string();
    let preset_index = opt_usize(args, "preset_index")?.unwrap_or(0);
    let sr = session.sample_rate as f32;

    let loaded = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            validate_symp_instrument_id(&symp_id)?;
            Ok(())
        },
        |s| {
            let mut inst = moan_symp::instantiate_instrument(&symp_id, sr).ok_or_else(|| {
                crate::transaction::TransactionError::apply(format!(
                    "failed to instantiate SYMP instrument '{symp_id}'"
                ))
            })?;
            let count = inst.preset_count().max(1);
            let clamped_preset = preset_index.min(count - 1);
            inst.load_preset(clamped_preset);
            let preset_meta = inst.preset_meta(clamped_preset);
            let specs = inst.param_specs();
            let params: Vec<f32> = specs.iter().map(|sp| inst.get_param(sp.id)).collect();

            s.project.tracks[track_index].instrument = Some(symp_id.clone());
            s.project.tracks[track_index].symp = Some(SympTrackDoc {
                id: symp_id.clone(),
                preset: clamped_preset,
                params: params.clone(),
            });
            s.project.tracks[track_index].kind = TrackKindDoc::Instrument;
            s.symp_instruments.insert(
                track_index,
                SympInstrumentState {
                    id: symp_id.clone(),
                    preset: clamped_preset,
                    params: params.clone(),
                },
            );
            let param_summary: Vec<Value> = specs
                .iter()
                .zip(&params)
                .map(|(sp, &val)| {
                    json!({
                        "index": sp.id,
                        "name": sp.name,
                        "value": val,
                        "min": sp.min,
                        "max": sp.max,
                        "unit": sp.unit,
                    })
                })
                .collect();
            Ok((inst.display_name(), preset_meta.name, clamped_preset, param_summary))
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "symp_id": symp_id,
        "display_name": loaded.0,
        "preset_name": loaded.1,
        "preset_index": loaded.2,
        "params": loaded.3,
        "song_rev": session.song_rev
    }))
}

fn match_param_spec(specs: &[moan_symp::ParamSpec], name_or_index: &Value) -> Result<usize, McpError> {
    if let Some(idx) = name_or_index.as_u64() {
        let i = idx as usize;
        if i < specs.len() {
            return Ok(i);
        }
        return Err(McpError::invalid_params(format!(
            "parameter index {i} out of bounds (0..{})",
            specs.len()
        )));
    }
    let query = name_or_index
        .as_str()
        .ok_or_else(|| McpError::invalid_params("name_or_index must be string or integer"))?;

    let q_lower = query.trim().to_ascii_lowercase();
    let q_norm: String = q_lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    // 1. Exact case-insensitive match
    if let Some((idx, _)) = specs
        .iter()
        .enumerate()
        .find(|(_, s)| s.name.eq_ignore_ascii_case(query.trim()))
    {
        return Ok(idx);
    }

    // 2. Normalized alphanumeric match (ignores spaces/underscores/hyphens)
    if let Some((idx, _)) = specs.iter().enumerate().find(|(_, s)| {
        let sn: String = s
            .name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        sn == q_norm
    }) {
        return Ok(idx);
    }

    // 3. Fuzzy substring match (preferring prefix / shorter names)
    let mut candidates: Vec<(usize, usize)> = specs
        .iter()
        .enumerate()
        .filter_map(|(idx, s)| {
            let s_lower = s.name.to_ascii_lowercase();
            let s_norm: String = s_lower.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if s_lower.contains(&q_lower) || (!q_norm.is_empty() && s_norm.contains(&q_norm)) {
                Some((idx, s.name.len()))
            } else {
                None
            }
        })
        .collect();
    candidates.sort_by_key(|&(_, len)| len);
    candidates
        .first()
        .map(|&(idx, _)| idx)
        .ok_or_else(|| McpError::invalid_params(format!("no SYMP parameter matching '{query}'")))
}

fn handle_symp_tweak_params(session: &mut McpDawSession, args: &Value) -> Result<Value, McpError> {
    let track_index = req_usize(args, "track_index")?;
    let insert_index = opt_usize(args, "insert_index")?;
    let updates = args
        .get("param_updates")
        .and_then(Value::as_array)
        .ok_or_else(|| McpError::invalid_params("missing 'param_updates' array"))?;
    if updates.is_empty() {
        return Err(McpError::invalid_params("param_updates cannot be empty"));
    }

    let sr = session.sample_rate as f32;

    let applied = SessionTransaction::run(
        session,
        |s| {
            validate_track_index(&s.project, track_index)?;
            if let Some(slot) = insert_index {
                if !s.symp_effects.contains_key(&(track_index, slot)) {
                    return Err(crate::transaction::TransactionError::validation(format!(
                        "track {track_index} slot {slot} has no loaded SYMP effect"
                    )));
                }
            } else if !s.symp_instruments.contains_key(&track_index) {
                return Err(crate::transaction::TransactionError::validation(format!(
                    "track {track_index} has no loaded SYMP instrument"
                )));
            }
            for upd in updates {
                let Some(val) = upd.get("value").and_then(Value::as_f64) else {
                    return Err(crate::transaction::TransactionError::validation(
                        "each param_update requires numeric 'value'",
                    ));
                };
                if !(val as f32).is_finite() {
                    return Err(crate::transaction::TransactionError::validation(
                        "parameter value must be finite",
                    ));
                }
            }
            Ok(())
        },
        |s| {
            let specs: &'static [moan_symp::ParamSpec] = if let Some(slot) = insert_index {
                let fx_id = s
                    .symp_effects
                    .get(&(track_index, slot))
                    .map(|fx| fx.id.clone())
                    .ok_or_else(|| {
                        crate::transaction::TransactionError::apply("missing SYMP effect")
                    })?;
                let fx = moan_symp::instantiate_effect(&fx_id, sr).ok_or_else(|| {
                    crate::transaction::TransactionError::apply("failed to instantiate SYMP effect")
                })?;
                fx.param_specs()
            } else {
                let inst_id = s
                    .symp_instruments
                    .get(&track_index)
                    .map(|inst| inst.id.clone())
                    .ok_or_else(|| {
                        crate::transaction::TransactionError::apply("missing SYMP instrument")
                    })?;
                let inst = moan_symp::instantiate_instrument(&inst_id, sr).ok_or_else(|| {
                    crate::transaction::TransactionError::apply(
                        "failed to instantiate SYMP instrument",
                    )
                })?;
                inst.param_specs()
            };

            let mut results = Vec::with_capacity(updates.len());
            for upd in updates {
                let key = upd.get("name_or_index").ok_or_else(|| {
                    crate::transaction::TransactionError::validation(
                        "each param_update requires 'name_or_index'",
                    )
                })?;
                let raw_val = upd.get("value").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let idx = match_param_spec(specs, key).map_err(|e| {
                    crate::transaction::TransactionError::validation(e.message)
                })?;
                let spec = specs[idx];
                let clamped = spec.clamp(raw_val);

                if let Some(slot) = insert_index {
                    if let Some(fx_state) = s.symp_effects.get_mut(&(track_index, slot)) {
                        if idx < fx_state.params.len() {
                            fx_state.params[idx] = clamped;
                        }
                        if let Some(ins_doc) = s.project.tracks[track_index].fx.get_mut(slot) {
                            if ins_doc.params.len() < specs.len() {
                                ins_doc.params = fx_state
                                    .params
                                    .iter()
                                    .zip(specs.iter())
                                    .map(|(&v, sp)| {
                                        let sp_span = (sp.max - sp.min).max(1e-6);
                                        ((v - sp.min) / sp_span).clamp(0.0, 1.0)
                                    })
                                    .collect();
                            } else {
                                let span = (spec.max - spec.min).max(1e-6);
                                ins_doc.params[idx] = ((clamped - spec.min) / span).clamp(0.0, 1.0);
                            }
                        }
                    }
                } else if let Some(inst_state) = s.symp_instruments.get_mut(&track_index) {
                    if idx < inst_state.params.len() {
                        inst_state.params[idx] = clamped;
                    }
                    if let Some(ref mut symp_doc) = s.project.tracks[track_index].symp {
                        if symp_doc.params.len() < inst_state.params.len() {
                            symp_doc.params = inst_state.params.clone();
                        } else if idx < symp_doc.params.len() {
                            symp_doc.params[idx] = clamped;
                        }
                    } else {
                        s.project.tracks[track_index].symp = Some(SympTrackDoc {
                            id: inst_state.id.clone(),
                            preset: inst_state.preset,
                            params: inst_state.params.clone(),
                        });
                    }
                }

                results.push(json!({
                    "index": idx,
                    "name": spec.name,
                    "value": clamped,
                    "unit": spec.unit,
                }));
            }
            Ok(results)
        },
    )?;

    Ok(json!({
        "track_index": track_index,
        "insert_index": insert_index,
        "updated": applied,
        "song_rev": session.song_rev
    }))
}

fn parse_float_array(args: &Value, key: &str) -> Result<Vec<f32>, McpError> {
    let arr = args
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| McpError::invalid_params(format!("missing float array '{key}'")))?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let f = v
            .as_f64()
            .ok_or_else(|| McpError::invalid_params(format!("'{key}' must contain numbers")))?
            as f32;
        out.push(f);
    }
    Ok(out)
}

fn handle_mix_doctor_analyze(session: &McpDawSession, args: &Value) -> Result<Value, McpError> {
    let (left, right, sr) = if let Some(wav_path) = args.get("wav_path").and_then(Value::as_str) {
        read_wav_file(&PathBuf::from(wav_path)).map_err(|e| McpError::invalid_params(e.message))?
    } else if args.get("samples_l").is_some() {
        let l = parse_float_array(args, "samples_l")?;
        let r = if args.get("samples_r").is_some() {
            parse_float_array(args, "samples_r")?
        } else {
            l.clone()
        };
        let sr = opt_u32(args, "sample_rate", session.sample_rate)?;
        (l, r, sr)
    } else {
        let track_index = opt_usize(args, "track_index")?;
        let start_bar = opt_f32(args, "start_bar", 0.0)?;
        let bars = opt_f32(args, "bars", 2.0)?;
        let rendered = session.render_audio(track_index, start_bar, bars, true)?;
        (rendered.left, rendered.right, rendered.sample_rate)
    };

    let report = analyze_audio(&left, &right, sr)
        .map_err(|e| McpError::invalid_params(e.message))?;
    serde_json::to_value(report)
        .map_err(|e| McpError::internal(format!("failed to serialize MixDoctorReport: {e}")))
}

fn handle_mix_doctor_compare_fx(session: &McpDawSession, args: &Value) -> Result<Value, McpError> {
    let (pre_l, pre_r, post_l, post_r, sr) =
        if let (Some(pre_path), Some(post_path)) = (
            args.get("pre_wav_path").and_then(Value::as_str),
            args.get("post_wav_path").and_then(Value::as_str),
        ) {
            let (pl, pr, sr_pre) = read_wav_file(&PathBuf::from(pre_path))
                .map_err(|e| McpError::invalid_params(e.message))?;
            let (ql, qr, sr_post) = read_wav_file(&PathBuf::from(post_path))
                .map_err(|e| McpError::invalid_params(e.message))?;
            if sr_pre != sr_post {
                return Err(McpError::invalid_params(format!(
                    "pre WAV sample rate ({sr_pre}) != post WAV sample rate ({sr_post})"
                )));
            }
            (pl, pr, ql, qr, sr_pre)
        } else if args.get("pre_l").is_some() && args.get("post_l").is_some() {
            let pl = parse_float_array(args, "pre_l")?;
            let pr = if args.get("pre_r").is_some() {
                parse_float_array(args, "pre_r")?
            } else {
                pl.clone()
            };
            let ql = parse_float_array(args, "post_l")?;
            let qr = if args.get("post_r").is_some() {
                parse_float_array(args, "post_r")?
            } else {
                ql.clone()
            };
            let sr = opt_u32(args, "sample_rate", session.sample_rate)?;
            (pl, pr, ql, qr, sr)
        } else {
            let track_index = opt_usize(args, "track_index")?;
            let start_bar = opt_f32(args, "start_bar", 0.0)?;
            let bars = opt_f32(args, "bars", 2.0)?;
            let pre = session.render_audio(track_index, start_bar, bars, false)?;
            let post = session.render_audio(track_index, start_bar, bars, true)?;
            (pre.left, pre.right, post.left, post.right, post.sample_rate)
        };

    let delta = compare_pre_post_fx(&pre_l, &pre_r, &post_l, &post_r, sr)
        .map_err(|e| McpError::invalid_params(e.message))?;
    serde_json::to_value(delta)
        .map_err(|e| McpError::internal(format!("failed to serialize PrePostDeltaReport: {e}")))
}
