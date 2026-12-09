// SPDX-License-Identifier: GPL-3.0-only

use moan_mcp::{
    analyze_audio, bjorklund, compare_pre_post_fx, parse_wav_bytes, McpDawSession, McpError,
    McpServer, ScaleKind, SessionTransaction, ToolDefinition, ToolProvider, TransactionError,
};
use prowave_engine::MAX_TRACKS;
use serde_json::{json, Value};
use std::f32::consts::TAU;
use std::io::{BufReader, Cursor};

struct CustomMockProvider;

impl ToolProvider for CustomMockProvider {
    fn tools(&self) -> Vec<ToolDefinition> {
        vec![ToolDefinition {
            name: "custom_ping_tool".into(),
            description: "Custom registered extension tool".into(),
            input_schema: json!({ "type": "object" }),
        }]
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, McpError> {
        if name == "custom_ping_tool" {
            Ok(json!({ "pong": true, "echo": args }))
        } else {
            Err(McpError::method_not_found("not found"))
        }
    }
}

#[test]
fn json_rpc_stdio_roundtrip_and_extensible_provider() {
    let mut server = McpServer::new(McpDawSession::with_default_track());
    server.register_provider(Box::new(CustomMockProvider));

    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"ping","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"resources/list","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"moan://symp/catalog"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"custom_ping_tool","arguments":{"x":42}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":7,"method":"unknown/method","params":{}}"#,
        "\n",
        "{invalid json\n",
    );

    let reader = BufReader::new(Cursor::new(input.as_bytes()));
    let mut out = Vec::new();
    server.serve(reader, &mut out).expect("serve should succeed");

    let text = String::from_utf8(out).expect("valid utf8");
    let lines: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid response json"))
        .collect();

    // 8 responses expected (notifications/initialized must NOT emit a response).
    assert_eq!(lines.len(), 8);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[0]["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "moan-mcp");

    assert_eq!(lines[1]["id"], 2);
    assert_eq!(lines[1]["result"], json!({}));

    assert_eq!(lines[2]["id"], 3);
    let tools = lines[2]["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "create_euclidean_pattern"));
    assert!(tools.iter().any(|t| t["name"] == "compose_in_scale"));
    assert!(tools.iter().any(|t| t["name"] == "apply_eq_intent"));
    assert!(tools.iter().any(|t| t["name"] == "apply_compression_intent"));
    assert!(tools.iter().any(|t| t["name"] == "gain_stage_mix"));
    assert!(tools.iter().any(|t| t["name"] == "symp_load_instrument"));
    assert!(tools.iter().any(|t| t["name"] == "symp_tweak_params"));
    assert!(tools.iter().any(|t| t["name"] == "mix_doctor_analyze"));
    assert!(tools.iter().any(|t| t["name"] == "mix_doctor_compare_fx"));
    assert!(tools.iter().any(|t| t["name"] == "custom_ping_tool"));

    assert_eq!(lines[3]["id"], 4);
    let resources = lines[3]["result"]["resources"].as_array().unwrap();
    assert!(resources.iter().any(|r| r["uri"] == "moan://session/current"));
    assert!(resources.iter().any(|r| r["uri"] == "moan://symp/catalog"));

    assert_eq!(lines[4]["id"], 5);
    let catalog_text = lines[4]["result"]["contents"][0]["text"].as_str().unwrap();
    let catalog: Vec<Value> = serde_json::from_str(catalog_text).unwrap();
    assert_eq!(catalog.len(), moan_symp::CATALOG.len()); // 61 instruments + 12 FX = 73 plugins

    assert_eq!(lines[5]["id"], 6);
    assert_eq!(lines[5]["result"]["structuredContent"]["pong"], true);
    assert_eq!(lines[5]["result"]["structuredContent"]["echo"]["x"], 42);

    assert_eq!(lines[6]["id"], 7);
    assert_eq!(lines[6]["error"]["code"], -32601);

    assert_eq!(lines[7]["id"], Value::Null);
    assert_eq!(lines[7]["error"]["code"], -32700);
}

#[test]
fn atomic_transaction_rolls_back_on_validation_and_readback_failures() {
    let mut session = McpDawSession::with_default_track();
    session.project.tempo = 124.0;
    let initial_rev = session.song_rev;
    let initial_project = session.project.clone();

    // 1. Simulated readback failure after mutation must atomically restore everything.
    let res: Result<(), TransactionError> = SessionTransaction::run_with_readback(
        &mut session,
        |_| Ok(()),
        |s| {
            s.project.tempo = 140.0;
            s.project.tracks[0].volume_db = -3.0;
            s.project.tracks[0].name = "Mutated".into();
            Ok(())
        },
        |_| Err(TransactionError::readback("simulated readback mismatch")),
    );
    assert!(res.is_err());
    assert_eq!(session.song_rev, initial_rev);
    assert_eq!(session.project, initial_project);

    // 2. Corrupt invariant caught by built-in readback verifier triggers rollback.
    let res2: Result<(), TransactionError> = SessionTransaction::run(
        &mut session,
        |_| Ok(()),
        |s| {
            s.project.tracks[0].volume_db = 42.0; // violates [-96, +6] dB
            Ok(())
        },
    );
    assert!(res2.is_err());
    assert_eq!(session.song_rev, initial_rev);
    assert_eq!(session.project, initial_project);

    // 3. Tool-level validation errors leave session untouched.
    let mut server = McpServer::new(session);
    assert!(server
        .call_tool(
            "daw_set_tempo",
            json!({ "bpm": 999.0 })
        )
        .is_err());
    assert!(server
        .call_tool(
            "create_euclidean_pattern",
            json!({ "track_index": MAX_TRACKS + 5, "steps": 8, "pulses": 3 })
        )
        .is_err());
    assert!(server
        .call_tool(
            "create_euclidean_pattern",
            json!({ "track_index": 0, "steps": 8, "pulses": 3, "pitch_or_drum": 200 })
        )
        .is_err());
    assert!(server
        .call_tool(
            "gain_stage_mix",
            json!({ "tracks": [{ "track_index": 0, "gain_db": 24.0 }] })
        )
        .is_err());
    assert!(server
        .call_tool(
            "symp_load_instrument",
            json!({ "track_index": 0, "symp_id": "org.symp.nonexistent" })
        )
        .is_err());
    // Loading an effect ID as an instrument must fail validation and roll back.
    assert!(server
        .call_tool(
            "symp_load_instrument",
            json!({ "track_index": 0, "symp_id": "org.symp.fx.dynamics" })
        )
        .is_err());

    let guard = server.session().lock().unwrap();
    assert_eq!(guard.song_rev, initial_rev);
    assert_eq!(guard.project, initial_project);
}

#[test]
fn bjorklund_euclidean_patterns_match_canonical_rhythms() {
    assert_eq!(
        bjorklund(8, 3, 0),
        vec![true, false, false, true, false, false, true, false]
    );
    assert_eq!(
        bjorklund(8, 5, 0),
        vec![true, false, true, true, false, true, true, false]
    );
    assert_eq!(
        bjorklund(16, 5, 0),
        vec![
            true, false, false, true, false, false, true, false, false, true, false, false, true,
            false, false, false
        ]
    );
    assert_eq!(
        bjorklund(8, 3, 1),
        vec![false, true, false, false, true, false, false, true]
    );
}

#[test]
fn all_seven_dsl_tools_and_project_roundtrip_work() {
    let mut server = McpServer::new(McpDawSession::with_default_track());

    // Add a second track for drums
    let add_res = server
        .call_tool("daw_add_track", json!({ "name": "Drums", "kind": "Instrument" }))
        .unwrap();
    assert_eq!(add_res["track_index"], 1);

    // 1. Euclidean pattern
    let euc = server
        .call_tool(
            "create_euclidean_pattern",
            json!({
                "track_index": 1,
                "steps": 16,
                "pulses": 5,
                "rotation": 2,
                "pitch_or_drum": "snare",
                "start_bar": 0.0,
                "bars": 2.0,
                "velocity": 110
            }),
        )
        .unwrap();
    assert_eq!(euc["pitch"], 38);
    assert_eq!(euc["notes_created"], 10);

    // 2. Compose in scale across all 9 scale modes
    let scales = [
        ("Major", [0u8, 2, 4, 5, 7, 9, 11].as_slice()),
        ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
        ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
        ("Phrygian", &[0, 1, 3, 5, 7, 8, 10]),
        ("Lydian", &[0, 2, 4, 6, 7, 9, 11]),
        ("Mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
        ("Pentatonic", &[0, 2, 4, 7, 9]),
        ("HarmonicMinor", &[0, 2, 3, 5, 7, 8, 11]),
        ("WholeTone", &[0, 2, 4, 6, 8, 10]),
    ];
    for (scale_name, expected_intervals) in scales {
        let parsed = ScaleKind::parse(scale_name).unwrap();
        assert_eq!(parsed.intervals(), expected_intervals);
    }

    let comp = server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "D",
                "scale_name": "Dorian",
                "bars": 2.0,
                "rhythm_density": 0.5,
                "octave": 4,
                "chord_progression": ["i", "IV", "v", "i"]
            }),
        )
        .unwrap();
    assert!(comp["notes_created"].as_u64().unwrap() > 0);
    {
        let guard = server.session().lock().unwrap();
        let region = &guard.project.tracks[0].regions[0];
        let dorian_pcs: Vec<u8> = [0u8, 2, 3, 5, 7, 9, 10]
            .iter()
            .map(|&iv| (2 + iv) % 12)
            .collect();
        for n in &region.notes {
            assert!(
                dorian_pcs.contains(&(n.pitch % 12)),
                "note pitch {} outside D Dorian",
                n.pitch
            );
        }
    }

    // 3. Apply EQ intent (all 5 intents + explicit bands)
    for intent in ["warmth", "air", "de-mud", "vocal presence", "sub tighten"] {
        let res = server
            .call_tool(
                "apply_eq_intent",
                json!({ "track_index": 0, "intent_or_bands": intent }),
            )
            .unwrap();
        assert_eq!(res["kind"], "Channel EQ");
    }
    let eq_explicit = server
        .call_tool(
            "apply_eq_intent",
            json!({
                "track_index": 0,
                "intent_or_bands": [{ "freq_hz": 1200.0, "gain_db": 4.0, "q": 1.2 }]
            }),
        )
        .unwrap();
    assert_eq!(eq_explicit["params"][1], 4.0);

    // 4. Apply compression intent (all 4 styles + SYMP dynamics)
    for style in ["punchy drums", "vocal opto", "bus glue", "brickwall limit"] {
        server
            .call_tool(
                "apply_compression_intent",
                json!({ "track_index": 0, "style_or_params": style }),
            )
            .unwrap();
    }
    let symp_comp = server
        .call_tool(
            "apply_compression_intent",
            json!({
                "track_index": 1,
                "style_or_params": "vocal opto",
                "use_symp": true
            }),
        )
        .unwrap();
    assert_eq!(symp_comp["kind"], "org.symp.fx.dynamics");

    // 5. Gain stage mix
    let gs = server
        .call_tool(
            "gain_stage_mix",
            json!({
                "tracks": [
                    { "track_index": 0, "gain_db": -6.0, "pan": -0.15 },
                    { "track_index": 1, "gain_db": -4.5, "pan": 0.1 }
                ]
            }),
        )
        .unwrap();
    assert_eq!(gs["tracks"][0]["volume_db"], -6.0);

    // 6. SYMP load instrument
    let loaded = server
        .call_tool(
            "symp_load_instrument",
            json!({
                "track_index": 0,
                "symp_id": "org.symp.westcoast",
                "preset_index": 0
            }),
        )
        .unwrap();
    assert_eq!(loaded["symp_id"], "org.symp.westcoast");

    // 7. SYMP tweak params (both by name fuzzy/case-insensitive and by index with clamping)
    let first_param_name = loaded["params"][0]["name"].as_str().unwrap().to_lowercase();
    let first_max = loaded["params"][0]["max"].as_f64().unwrap();
    let tweaked = server
        .call_tool(
            "symp_tweak_params",
            json!({
                "track_index": 0,
                "param_updates": [
                    { "name_or_index": first_param_name, "value": 999999.0 },
                    { "name_or_index": 1, "value": -999999.0 }
                ]
            }),
        )
        .unwrap();
    assert!((tweaked["updated"][0]["value"].as_f64().unwrap() - first_max).abs() < 1e-4);

    // Tweak SYMP dynamics effect on track 1 slot 0 by fuzzy name
    let fx_tweaked = server
        .call_tool(
            "symp_tweak_params",
            json!({
                "track_index": 1,
                "insert_index": 0,
                "param_updates": [
                    { "name_or_index": "threshold", "value": -12.0 },
                    { "name_or_index": "makeup_gain_db", "value": 4.0 }
                ]
            }),
        )
        .unwrap();
    assert_eq!(fx_tweaked["updated"][0]["value"], -12.0);
    assert_eq!(fx_tweaked["updated"][1]["value"], 4.0);

    // Save & Re-open project roundtrip
    let tmp_path = std::env::temp_dir().join(format!(
        "moan_mcp_roundtrip_{}.prowave",
        std::process::id()
    ));
    server
        .call_tool("daw_save_project", json!({ "path": tmp_path.display().to_string() }))
        .unwrap();
    let opened = server
        .call_tool("daw_open_project", json!({ "path": tmp_path.display().to_string() }))
        .unwrap();
    assert_eq!(opened["tracks"], 2);

    // Inspect session with notes and via resource URI
    let session_json = server
        .call_tool("daw_get_session", json!({ "include_notes": true }))
        .unwrap();
    assert_eq!(session_json["tracks"].as_array().unwrap().len(), 2);
    let session_res = server.read_resource("moan://session/current").unwrap();
    assert!(session_res.contains("Drums"));
    let _ = std::fs::remove_file(&tmp_path);
}

#[test]
fn gain_stage_auto_lufs_and_mix_doctor_input_variants() {
    let mut server = McpServer::new(McpDawSession::with_default_track());
    server
        .call_tool(
            "symp_load_instrument",
            json!({ "track_index": 0, "symp_id": "org.symp.monod", "preset_index": 0 }),
        )
        .unwrap();
    server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "A",
                "scale_name": "Minor",
                "bars": 1.0,
                "rhythm_density": 0.5,
                "octave": 3
            }),
        )
        .unwrap();

    // Auto gain-stage toward -16 LUFS with 1.5 dB headroom
    let staged = server
        .call_tool(
            "gain_stage_mix",
            json!({ "target_lufs": -16.0, "headroom_db": 1.5 }),
        )
        .unwrap();
    let vol = staged["tracks"][0]["volume_db"].as_f64().unwrap();
    assert!((-96.0..=6.0).contains(&vol));

    // Direct float-array Mix Doctor analyze & compare
    let pre = gen_sine(220.0, 0.25, 48_000, 0.5);
    let post = gen_sine(220.0, 0.5, 48_000, 0.5);
    let arr_an = server
        .call_tool(
            "mix_doctor_analyze",
            json!({ "samples_l": pre, "samples_r": pre, "sample_rate": 48000 }),
        )
        .unwrap();
    assert!((arr_an["stereo_correlation"].as_f64().unwrap() - 1.0).abs() < 1e-4);

    let arr_cmp = server
        .call_tool(
            "mix_doctor_compare_fx",
            json!({
                "pre_l": pre,
                "pre_r": pre,
                "post_l": post,
                "post_r": post,
                "sample_rate": 48000
            }),
        )
        .unwrap();
    assert!(arr_cmp["delta_lufs"].as_f64().unwrap() > 5.0);

    // WAV path Mix Doctor analyze & compare
    let pre_wav = std::env::temp_dir().join(format!("moan_mcp_pre_{}.wav", std::process::id()));
    let post_wav = std::env::temp_dir().join(format!("moan_mcp_post_{}.wav", std::process::id()));
    let pre_i: Vec<f32> = pre.iter().flat_map(|&s| [s, s]).collect();
    let post_i: Vec<f32> = post.iter().flat_map(|&s| [s, s]).collect();
    prowave_engine::write_wav(&pre_wav, &pre_i, 48_000).unwrap();
    prowave_engine::write_wav(&post_wav, &post_i, 48_000).unwrap();

    let wav_an = server
        .call_tool(
            "mix_doctor_analyze",
            json!({ "wav_path": pre_wav.display().to_string() }),
        )
        .unwrap();
    assert!((wav_an["sample_rate"].as_u64().unwrap()) == 48_000);

    let wav_cmp = server
        .call_tool(
            "mix_doctor_compare_fx",
            json!({
                "pre_wav_path": pre_wav.display().to_string(),
                "post_wav_path": post_wav.display().to_string()
            }),
        )
        .unwrap();
    assert!(wav_cmp["delta_dbtp"].as_f64().unwrap() > 5.0);

    let _ = std::fs::remove_file(&pre_wav);
    let _ = std::fs::remove_file(&post_wav);
}

fn gen_sine(freq: f32, amp: f32, sr: u32, secs: f32) -> Vec<f32> {
    let n = (sr as f32 * secs) as usize;
    (0..n)
        .map(|i| amp * (TAU * freq * (i as f32) / (sr as f32)).sin())
        .collect()
}

fn gen_white_noise(sr: u32, secs: f32) -> Vec<f32> {
    let n = (sr as f32 * secs) as usize;
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let u = ((state >> 32) as u32) as f32 / (u32::MAX as f32) * 2.0 - 1.0;
        out.push(u * 0.25);
    }
    out
}

fn gen_pink_noise(sr: u32, secs: f32) -> Vec<f32> {
    // Paul Kellet 7-pole pink noise filter over deterministic white noise.
    let white = gen_white_noise(sr, secs);
    let mut b0 = 0.0f32;
    let mut b1 = 0.0f32;
    let mut b2 = 0.0f32;
    let mut b3 = 0.0f32;
    let mut b4 = 0.0f32;
    let mut b5 = 0.0f32;
    let mut b6 = 0.0f32;
    white
        .into_iter()
        .map(|w| {
            b0 = 0.99886 * b0 + w * 0.0555179;
            b1 = 0.99332 * b1 + w * 0.0750759;
            b2 = 0.96900 * b2 + w * 0.153_852;
            b3 = 0.86650 * b3 + w * 0.3104856;
            b4 = 0.55000 * b4 + w * 0.5329522;
            b5 = -0.7616 * b5 - w * 0.0168980;
            let pink = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.12;
            b6 = w * 0.115926;
            pink
        })
        .collect()
}

#[test]
fn mix_doctor_measures_sine_noise_transients_phase_and_fx_deltas() {
    let sr = 48_000;

    // 1. 1 kHz stereo sine at 0.5 amplitude (-6.02 dBFS, crest ~3.01 dB, correlation +1.0)
    let sine = gen_sine(1000.0, 0.5, sr, 1.5);
    let sine_report = analyze_audio(&sine, &sine, sr).unwrap();
    assert!((sine_report.crest_factor_db - 3.01).abs() < 0.25);
    assert!((sine_report.stereo_correlation - 1.0).abs() < 1e-4);
    assert!((sine_report.true_peak_dbtp - (-6.02)).abs() < 0.25);
    assert!(sine_report.integrated_lufs > -12.0 && sine_report.integrated_lufs < -2.0);
    assert!(sine_report.spectral_bands.high_mid_db > sine_report.spectral_bands.sub_db + 30.0);

    // 2. White noise vs Pink noise spectral tilt
    let white = gen_white_noise(sr, 2.0);
    let white_rep = analyze_audio(&white, &white, sr).unwrap();
    let pink = gen_pink_noise(sr, 2.0);
    let pink_rep = analyze_audio(&pink, &pink, sr).unwrap();
    assert!(
        white_rep.spectral_bands.tilt_db_per_octave.abs() < 1.5,
        "white tilt expected ~0 dB/oct, got {}",
        white_rep.spectral_bands.tilt_db_per_octave
    );
    assert!(
        pink_rep.spectral_bands.tilt_db_per_octave < -1.8,
        "pink tilt expected ~-3 dB/oct, got {}",
        pink_rep.spectral_bands.tilt_db_per_octave
    );
    assert!(
        pink_rep.spectral_bands.tilt_db_per_octave < white_rep.spectral_bands.tilt_db_per_octave - 1.5
    );

    // 3. Out-of-phase stereo signal (L = +s, R = -s) -> correlation -1.0 + diagnostic
    let inv: Vec<f32> = sine.iter().map(|x| -x).collect();
    let oop_rep = analyze_audio(&sine, &inv, sr).unwrap();
    assert!(oop_rep.stereo_correlation <= -0.99);
    assert!(oop_rep.ms_ratio_db <= -50.0);
    assert!(oop_rep
        .diagnostics
        .iter()
        .any(|d| d.contains("Negative stereo phase correlation")));

    // 4. Transient impulse train (4 pulses per second over 2 seconds = 8 impulses)
    let mut bursts = vec![0.0f32; sr as usize * 2];
    for p in 0..8 {
        let start = p * (sr as usize / 4) + 1200;
        for k in 0..240 {
            let env = 1.0 - (k as f32 / 240.0);
            bursts[start + k] = 0.8 * env * (TAU * 2500.0 * (k as f32) / (sr as f32)).sin();
        }
    }
    let tr_rep = analyze_audio(&bursts, &bursts, sr).unwrap();
    assert!(
        (tr_rep.transients.onsets_per_sec - 4.0).abs() <= 0.6,
        "expected ~4 onsets/sec, got {}",
        tr_rep.transients.onsets_per_sec
    );
    assert!(tr_rep.transients.average_sharpness > 1.0);

    // 5. Pre/Post FX comparison (gain + low-shelf boost)
    let post_boosted: Vec<f32> = pink.iter().map(|&x| (x * 1.5).clamp(-0.99, 0.99)).collect();
    let delta = compare_pre_post_fx(&pink, &pink, &post_boosted, &post_boosted, sr).unwrap();
    assert!(delta.delta_lufs > 2.5);
    assert!(delta.delta_dbtp > 2.5);
}

#[test]
fn mix_doctor_offline_session_render_and_wav_parse() {
    let mut server = McpServer::new(McpDawSession::with_default_track());
    server
        .call_tool(
            "symp_load_instrument",
            json!({ "track_index": 0, "symp_id": "org.symp.monod", "preset_index": 0 }),
        )
        .unwrap();
    server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "C",
                "scale_name": "Minor",
                "bars": 1.0,
                "rhythm_density": 0.5,
                "octave": 3
            }),
        )
        .unwrap();
    server
        .call_tool(
            "apply_eq_intent",
            json!({ "track_index": 0, "intent_or_bands": "air" }),
        )
        .unwrap();

    // Render and analyze active session via MCP tool
    let analysis = server
        .call_tool("mix_doctor_analyze", json!({ "track_index": 0, "bars": 1.0 }))
        .unwrap();
    let lufs = analysis["integrated_lufs"].as_f64().unwrap();
    assert!(lufs > -70.0 && lufs < 0.0, "expected audible LUFS, got {lufs}");

    // Compare pre-FX vs post-FX via MCP tool (air EQ boosts high/presence relative to pre-FX)
    let cmp = server
        .call_tool(
            "mix_doctor_compare_fx",
            json!({ "track_index": 0, "bars": 1.0 }),
        )
        .unwrap();
    let delta_air = cmp["delta_bands"][5].as_f64().unwrap();
    assert!(
        delta_air > 1.0,
        "air EQ intent should boost air band in offline render, delta_air={delta_air}"
    );

    // WAV roundtrip via prowave_engine::write_wav -> mix_doctor::parse_wav_bytes
    let tmp_wav = std::env::temp_dir().join(format!("moan_mcp_test_{}.wav", std::process::id()));
    let sine = gen_sine(440.0, 0.4, 48_000, 0.5);
    let interleaved: Vec<f32> = sine.iter().flat_map(|&s| [s, s]).collect();
    prowave_engine::write_wav(&tmp_wav, &interleaved, 48_000).unwrap();
    let bytes = std::fs::read(&tmp_wav).unwrap();
    let _ = std::fs::remove_file(&tmp_wav);
    let (wl, wr, wsr) = parse_wav_bytes(&bytes).unwrap();
    assert_eq!(wsr, 48_000);
    assert_eq!(wl.len(), sine.len());
    assert_eq!(wr.len(), sine.len());
    let wav_rep = analyze_audio(&wl, &wr, wsr).unwrap();
    assert!((wav_rep.stereo_correlation - 1.0).abs() < 1e-3);
}

#[test]
fn prowave_studio_interop_symp_vibeforge_and_plugin_roundtrip() {
    use prowave_project::{
        InsertDoc, PluginDoc, ProjectDoc, SympTrackDoc, TrackDoc, TrackKindDoc, VibeForgeInsertDoc,
    };

    let mut project = ProjectDoc::default();
    let mut track = TrackDoc {
        name: "Studio SYMP Track".into(),
        kind: TrackKindDoc::Instrument,
        // Deliberately leave `instrument: None` to match `moan-studio`'s TrackDoc.symp persistence
        instrument: None,
        symp: Some(SympTrackDoc {
            id: "org.symp.monod".into(),
            preset: 1,
            params: vec![0.42; 16],
        }),
        fx: vec![
            // SYMP Dynamics with display name in `kind` and catalog ID in `symp_fx`
            InsertDoc {
                kind: "SYMP Dynamics".into(),
                params: vec![0.5; 16],
                symp_fx: Some("org.symp.fx.dynamics".into()),
                ..InsertDoc::default()
            },
            // Vibe Forge insert with display name in `kind` and VibeForgeInsertDoc
            InsertDoc {
                kind: "Vibe Forge".into(),
                params: vec![0.5; 64],
                vibe_forge: Some(VibeForgeInsertDoc {
                    prompt: "warm tape".into(),
                    bundle_json: "{}".into(),
                    params: vec![0.5; 64],
                }),
                ..InsertDoc::default()
            },
            // Hosted third-party plugin with display name in `kind` and PluginDoc
            InsertDoc {
                kind: "ThirdParty Hall".into(),
                params: vec![0.25, 0.75],
                plugin: Some(PluginDoc {
                    format: "CLAP".into(),
                    id: "com.example.hall".into(),
                    name: "ThirdParty Hall".into(),
                    ..PluginDoc::default()
                }),
                ..InsertDoc::default()
            },
        ],
        ..TrackDoc::default()
    };
    track.inserts = track.fx.iter().map(|i| i.kind.clone()).collect();
    project.tracks.push(track);

    let tmp_path = std::env::temp_dir().join(format!(
        "moan_mcp_studio_interop_{}.prowave",
        std::process::id()
    ));

    // Save -> Open -> Tweak -> Mix Doctor -> Save
    let mut initial_session = McpDawSession::new(project);
    initial_session.save(Some(&tmp_path)).unwrap();

    let mut server = McpServer::new(McpDawSession::with_default_track());
    let opened = server
        .call_tool("daw_open_project", json!({ "path": tmp_path.display().to_string() }))
        .unwrap();
    assert_eq!(opened["tracks"], 1);

    {
        let guard = server.session().lock().unwrap();
        let symp_inst = guard.symp_instruments.get(&0).expect("TrackDoc.symp should hydrate");
        assert_eq!(symp_inst.id, "org.symp.monod");
        assert_eq!(symp_inst.preset, 1);
        assert!((symp_inst.params[0] - 0.42).abs() < 1e-4);

        let symp_fx = guard
            .symp_effects
            .get(&(0, 0))
            .expect("InsertDoc.symp_fx should hydrate");
        assert_eq!(symp_fx.id, "org.symp.fx.dynamics");
    }

    // Tweak both the SYMP instrument (persisting into TrackDoc.symp) and the SYMP FX insert
    server
        .call_tool(
            "symp_tweak_params",
            json!({
                "track_index": 0,
                "param_updates": [{ "name_or_index": 0, "value": 0.77 }]
            }),
        )
        .unwrap();
    server
        .call_tool(
            "symp_tweak_params",
            json!({
                "track_index": 0,
                "insert_index": 0,
                "param_updates": [{ "name_or_index": "threshold", "value": -14.0 }]
            }),
        )
        .unwrap();

    // Compose notes and run Mix Doctor offline render & compare with VibeForge + hosted plugin slots present
    server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "C",
                "scale_name": "Minor",
                "bars": 1.0,
                "octave": 3
            }),
        )
        .unwrap();
    let cmp = server
        .call_tool("mix_doctor_compare_fx", json!({ "track_index": 0, "bars": 1.0 }))
        .unwrap();
    assert!(cmp["post"]["integrated_lufs"].as_f64().unwrap() > -70.0);

    // Save again and reload to confirm TrackDoc.symp and InsertDoc.symp_fx edits persisted
    server.call_tool("daw_save_project", json!({})).unwrap();
    let reopened = McpDawSession::open(&tmp_path).unwrap();
    let _ = std::fs::remove_file(&tmp_path);

    let persisted_symp = reopened.project.tracks[0].symp.as_ref().unwrap();
    assert_eq!(persisted_symp.preset, 1);
    assert!((persisted_symp.params[0] - 0.77).abs() < 1e-4);
    assert_eq!(
        reopened.project.tracks[0].fx[0].symp_fx.as_deref(),
        Some("org.symp.fx.dynamics")
    );
    assert!(reopened.project.tracks[0].fx[1].vibe_forge.is_some());
    assert!(reopened.project.tracks[0].fx[2].plugin.is_some());
}

#[test]
fn strict_optional_integer_and_u32_validation_rejects_invalid_inputs() {
    let mut server = McpServer::new(McpDawSession::with_default_track());
    server
        .call_tool(
            "symp_load_instrument",
            json!({ "track_index": 0, "symp_id": "org.symp.monod", "preset_index": 0 }),
        )
        .unwrap();

    let (rev_before, project_before) = {
        let g = server.session().lock().unwrap();
        (g.song_rev, g.project.clone())
    };

    // Negative / invalid optional integers must return -32602 without mutating session state.
    let err_insert = server
        .call_tool(
            "symp_tweak_params",
            json!({
                "track_index": 0,
                "insert_index": -1,
                "param_updates": [{ "name_or_index": 0, "value": 0.5 }]
            }),
        )
        .unwrap_err();
    assert_eq!(err_insert.code, -32602);

    let err_preset = server
        .call_tool(
            "symp_load_instrument",
            json!({
                "track_index": 0,
                "symp_id": "org.symp.monod",
                "preset_index": -1
            }),
        )
        .unwrap_err();
    assert_eq!(err_preset.code, -32602);

    let err_eq_slot = server
        .call_tool(
            "apply_eq_intent",
            json!({ "track_index": 0, "intent_or_bands": "warmth", "slot": -1 }),
        )
        .unwrap_err();
    assert_eq!(err_eq_slot.code, -32602);

    let err_comp_slot = server
        .call_tool(
            "apply_compression_intent",
            json!({ "track_index": 0, "style_or_params": "bus glue", "slot": -1 }),
        )
        .unwrap_err();
    assert_eq!(err_comp_slot.code, -32602);

    let err_md_track = server
        .call_tool(
            "mix_doctor_analyze",
            json!({ "track_index": -1, "bars": 1.0 }),
        )
        .unwrap_err();
    assert_eq!(err_md_track.code, -32602);

    // sample_rate overflowing u32 (2^32 + 48000 = 4295015296) must return -32602, not truncate to 48000.
    let err_sr_an = server
        .call_tool(
            "mix_doctor_analyze",
            json!({
                "samples_l": [0.1, 0.2, 0.1, 0.0],
                "samples_r": [0.1, 0.2, 0.1, 0.0],
                "sample_rate": 4_295_015_296u64
            }),
        )
        .unwrap_err();
    assert_eq!(err_sr_an.code, -32602);

    let err_sr_cmp = server
        .call_tool(
            "mix_doctor_compare_fx",
            json!({
                "pre_l": [0.1, 0.2, 0.1, 0.0],
                "post_l": [0.1, 0.2, 0.1, 0.0],
                "sample_rate": 4_295_015_296u64
            }),
        )
        .unwrap_err();
    assert_eq!(err_sr_cmp.code, -32602);

    let g = server.session().lock().unwrap();
    assert_eq!(g.song_rev, rev_before);
    assert_eq!(g.project, project_before);
}

#[test]
fn compose_in_scale_preserves_root_at_extreme_octaves_and_fractional_bars() {
    let mut server = McpServer::new(McpDawSession::with_default_track());

    // Octave 0 with D (pc=2): must stay D (pc=2), not clamp to C1 (pc=0).
    server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "D",
                "scale_name": "Major",
                "bars": 0.5,
                "octave": 0,
                "chord_progression": ["I"]
            }),
        )
        .unwrap();

    // Octave 8 with G (pc=7): must stay G (pc=7), not clamp to C7 (pc=0).
    server
        .call_tool(
            "compose_in_scale",
            json!({
                "track_index": 0,
                "root": "G",
                "scale_name": "Major",
                "bars": 0.5,
                "octave": 8,
                "chord_progression": ["I"]
            }),
        )
        .unwrap();

    let guard = server.session().lock().unwrap();
    let d_reg = &guard.project.tracks[0].regions[0];
    assert_eq!(d_reg.notes[0].pitch % 12, 2);
    assert!(d_reg.notes[0].len <= 2.0 + 1e-4, "0.5 bar chord len must fit 2 beats");

    let g_reg = &guard.project.tracks[0].regions[1];
    assert_eq!(g_reg.notes[0].pitch % 12, 7);
    assert!(g_reg.notes[0].len <= 2.0 + 1e-4);
}

#[test]
fn zero_trademark_names_in_mcp_tools_and_resources() {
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
        "rings",
        "clouds",
        "beads",
        "elements",
        "logic pro",
        "pro tools",
        "fl studio",
        "cubase",
        "reaper",
    ];

    let server = McpServer::new(McpDawSession::with_default_track());
    for tool in server.list_tools() {
        let hay = format!("{} {} {}", tool.name, tool.description, tool.input_schema)
            .to_ascii_lowercase();
        for brand in forbidden {
            assert!(
                !hay.contains(brand),
                "forbidden trademark '{brand}' found in tool '{}'",
                tool.name
            );
        }
    }
    for res in server.list_resources() {
        let hay = format!("{} {} {}", res.uri, res.name, res.description).to_ascii_lowercase();
        for brand in forbidden {
            assert!(
                !hay.contains(brand),
                "forbidden trademark '{brand}' found in resource '{}'",
                res.uri
            );
        }
    }
}
