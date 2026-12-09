// SPDX-License-Identifier: GPL-3.0-only
//! Integration tests for `moan-modular-bridge` (M5):
//! - 16-ch MIDI 1.0 / MPE / MIDI 2.0 UMP CV + 1-click MIDI Learn
//! - Loopback UDP OSC 1.0/1.1 SPSC roundtrip + adversarial rejection + bounded queue overflow
//! - All 9 `modular_*` MCP tool handlers + West Coast voice audio render + scope snapshot
//! - Zero-allocation audio drain (`assert_no_alloc` in debug + `CountingAlloc` in `--release`)
//! - Zero third-party trademark strings in public schemas/APIs

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::thread;
use std::time::Duration;

use assert_no_alloc::assert_no_alloc;
use moan_modular::{
    FactoryPatch, ModularCommand, ModularCommandRing, ModuleKind, PatchGraph, PortKind,
    ScopeTelemetrySnapshot, SignalBuffer, BLOCK_FRAMES, MAX_POLY,
};
use moan_modular_bridge::osc::{parse_osc_command, OscAudioEndpoint};
use moan_modular_bridge::{
    decode_packet, encode_packet, MidiCvBridge, ModularToolRegistry, MpeConfig, OscArg, OscBridge,
    OscError, OscMessage, OscPacket, OscToAudioEvent, MAX_OSC_BUNDLE_DEPTH, MAX_OSC_PACKET_BYTES,
    OSC_RING_CAPACITY,
};
use serde_json::json;

struct CountingAlloc;

std::thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TRACKING.with(|t| {
            if t.get() {
                ALLOC_COUNT.with(|c| c.set(c.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        TRACKING.with(|t| {
            if t.get() {
                ALLOC_COUNT.with(|c| c.set(c.get() + 1));
            }
        });
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn assert_zero_allocs(label: &str, f: impl FnOnce()) {
    ALLOC_COUNT.with(|c| c.set(0));
    TRACKING.with(|t| t.set(true));
    assert_no_alloc(f);
    TRACKING.with(|t| t.set(false));
    let allocs = ALLOC_COUNT.with(|c| c.get());
    assert_eq!(allocs, 0, "{label} performed {allocs} heap allocations!");
}

#[test]
fn midi1_mpe_and_midi2_ump_16ch_polyphony_and_learn() {
    let mut bridge = MidiCvBridge::new().with_mpe(MpeConfig::default());
    let ring: ModularCommandRing<256> = ModularCommandRing::new();

    // 1. Trigger 16 simultaneous voices using MIDI 1.0 (ch 1..=15) + MIDI 2.0 UMP (ch 0)
    for ch in 1..16u8 {
        let key = 48 + ch;
        let vel = 80 + (ch % 40);
        bridge.process_midi1(&[0x90 | ch, key, vel], &ring);
    }
    // 16th voice via MIDI 2.0 UMP 64-bit Note On (MT=0x4, opcode=0x9, ch=0, note=72, 16-bit vel=0xFFFF)
    let ump_note_on_w0 = (0x4 << 28) | (0x9 << 20) | (72 << 8);
    let ump_note_on_w1 = 0xFFFF_0000;
    bridge.process_ump_word_pair(ump_note_on_w0, ump_note_on_w1, &ring);

    let frame = bridge.frame();
    assert_eq!(frame.active_voices, 16);
    for v in 0..MAX_POLY {
        assert!((frame.gate_cv[v] - 10.0).abs() < 1e-4, "voice {v} gate should be 10V");
    }
    // Voice 15 (ch 0, note 72 = C5) should have pitch_cv = +1.0V and velocity_cv = 10.0V
    assert!((frame.pitch_cv[15] - 1.0).abs() < 1e-4);
    assert!((frame.velocity_cv[15] - 10.0).abs() < 1e-4);

    // 2. MPE per-member-channel pitch bend (+/-48st) and CC74 slide on ch 1 ONLY
    // Max positive 14-bit pitch bend (0x7F, 0x7F -> 16383 -> ~+48st = +4.0V)
    bridge.process_midi1(&[0xE1, 0x7F, 0x7F], &ring);
    // Max CC74 slide on ch 1 -> +10.0V
    bridge.process_midi1(&[0xB1, 74, 127], &ring);
    // Channel pressure on ch 1 -> 10.0V
    bridge.process_midi1(&[0xD1, 127], &ring);

    let f_mpe = bridge.frame();
    // Voice 0 is ch 1, note 49 = (49 - 60)/12 = -11/12 V + ~4.0V bend
    let expected_base = (49.0 - 60.0) / 12.0;
    assert!(
        (f_mpe.pitch_cv[0] - (expected_base + 4.0)).abs() < 0.01,
        "MPE ch 1 pitch_cv = {}",
        f_mpe.pitch_cv[0]
    );
    assert!((f_mpe.slide_cv[0] - 10.0).abs() < 1e-3);
    assert!((f_mpe.pressure_cv[0] - 10.0).abs() < 1e-3);
    // Voice 1 (ch 2, note 50) must be completely unaffected by ch 1's bend/slide/pressure
    assert!((f_mpe.pitch_cv[1] - (50.0 - 60.0) / 12.0).abs() < 1e-4);
    assert!(f_mpe.slide_cv[1].abs() < 1e-4);
    assert!(f_mpe.pressure_cv[1].abs() < 1e-4);

    // 3. MIDI 2.0 UMP 32-bit Pitch Bend on ch 2 (MT=0x4, opcode=0xE, ch=2, w1=0x0000_0000 -> -48st)
    let ump_pb_w0 = (0x4 << 28) | (0xE << 20) | (2 << 16);
    bridge.process_ump_word_pair(ump_pb_w0, 0x0000_0000, &ring);
    assert!(
        (bridge.frame().pitch_cv[1] - ((50.0 - 60.0) / 12.0 - 4.0)).abs() < 0.01,
        "UMP 32-bit pitch bend failed: {}",
        bridge.frame().pitch_cv[1]
    );

    // 4. 1-Click MIDI Learn: arm -> CC -> verify bound & SetParam emitted
    while ring.pop().is_some() {}
    bridge.arm_learn_range(7, 2, 0.0, 10.0);
    assert!(bridge.learn.is_armed());
    // Send MIDI 2.0 UMP Assignable Controller (MT=0x4, opcode=0x3, group=0, ch=0, bank=1, index=5, w1=0x8000_0000)
    let ump_assign_w0 = (0x4 << 28) | (0x3 << 20) | (1 << 8) | 5;
    let emitted = bridge.process_ump_word_pair(ump_assign_w0, 0x8000_0000, &ring);
    assert_eq!(emitted, 1);
    assert!(!bridge.learn.is_armed());
    assert_eq!(bridge.learn.mapping_count(), 1);

    match ring.pop() {
        Some(ModularCommand::SetParam { node, param, value }) => {
            assert_eq!(node, 7);
            assert_eq!(param, 2);
            assert!((value - 5.0).abs() < 0.01, "expected ~5.0, got {value}");
        }
        other => panic!("expected SetParam from MIDI learn, got {other:?}"),
    }

    // Subsequent controller event uses existing binding without re-arming
    bridge.process_ump_word_pair(ump_assign_w0, u32::MAX, &ring);
    match ring.pop() {
        Some(ModularCommand::SetParam { node, param, value }) => {
            assert_eq!(node, 7);
            assert_eq!(param, 2);
            assert!((value - 10.0).abs() < 1e-3);
        }
        other => panic!("expected SetParam 10.0, got {other:?}"),
    }
}

#[test]
fn osc_loopback_udp_roundtrip_and_telemetry() {
    let (mut server, mut audio_ep) = OscBridge::bind_loopback(None).unwrap();
    let server_addr = server.local_addr().unwrap();

    let (client, _client_audio) = OscBridge::bind_loopback(Some(server_addr)).unwrap();
    let client_addr = client.local_addr().unwrap();
    server.set_peer_addr(Some(client_addr));

    // Send param, CV, gate, and patch load over real loopback UDP
    let msgs = [
        OscMessage {
            address: "/moan/rack/node/2/param/0".to_owned(),
            args: vec![OscArg::Float(880.0)],
        },
        OscMessage {
            address: "/moan/rack/cv/3".to_owned(),
            args: vec![OscArg::Float(3.25)],
        },
        OscMessage {
            address: "/moan/rack/gate/3".to_owned(),
            args: vec![OscArg::Float(10.0)],
        },
        OscMessage {
            address: "/moan/rack/patch/load".to_owned(),
            args: vec![OscArg::String("KrellAutogenerativeLpg".to_owned())],
        },
    ];

    for msg in msgs {
        client
            .send_packet(server_addr, &OscPacket::Message(msg))
            .unwrap();
    }

    // Poll briefly for loopback UDP delivery
    let mut received = 0usize;
    for _ in 0..40 {
        received += server.poll_inbound();
        if received >= 4 {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(received, 4);

    // Drain on audio side into a real PatchGraph
    let mut graph = PatchGraph::new();
    let _midi = graph.add_module(ModuleKind::PolyMidiToCv).unwrap();
    let vco = graph.add_module(ModuleKind::ComplexDualOsc).unwrap();
    assert_eq!(vco, 2);
    graph.compile().unwrap();

    let drained = audio_ep.drain_to_graph(&mut graph);
    assert_eq!(drained, 4);
    assert!((graph.find_node(vco).unwrap().module.get_param(0) - 880.0).abs() < 1e-3);
    assert!((audio_ep.cv[3] - 3.25).abs() < 1e-4);
    assert!((audio_ep.gate[3] - 10.0).abs() < 1e-4);
    let (name_bytes, len) = audio_ep.pending_patch_name.unwrap();
    assert_eq!(
        std::str::from_utf8(&name_bytes[..len as usize]).unwrap(),
        "KrellAutogenerativeLpg"
    );

    // Outbound telemetry bundle roundtrip: Audio -> OscBridge -> UDP -> Client socket
    let mut snap = ScopeTelemetrySnapshot::new();
    snap.peak_l = 0.72;
    snap.peak_r = 0.68;
    snap.vactrol_led[0] = 0.91;
    snap.waveform[0] = 0.42;
    snap.write_cursor = 17;
    assert!(audio_ep.push_telemetry(snap));

    let flushed = server.flush_outbound_telemetry().unwrap();
    assert_eq!(flushed, 1);

    // Verify client socket receives valid OSC #bundle for /moan/rack/telemetry/scope
    // Use client's underlying non-blocking receive via a helper packet inspect:
    // Re-bind check: let's receive directly by polling via a small second OscBridge?
    // Even simpler: send a scope bundle back to a test UDP socket or verify encode/decode directly!
    // Wait: let's actually read from client via a raw UdpSocket on loopback to verify the wire bytes!
    let mut rx_buf = [0u8; 4096];
    let mut got_bundle = None;
    let raw_rx = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    raw_rx.set_nonblocking(true).unwrap();
    server.set_peer_addr(Some(raw_rx.local_addr().unwrap()));
    assert!(audio_ep.push_telemetry(snap));
    assert_eq!(server.flush_outbound_telemetry().unwrap(), 1);

    for _ in 0..40 {
        if let Ok((n, _)) = raw_rx.recv_from(&mut rx_buf) {
            got_bundle = Some(decode_packet(&rx_buf[..n]).unwrap());
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }

    match got_bundle.expect("expected UDP telemetry bundle") {
        OscPacket::Bundle { elements, .. } => {
            assert_eq!(elements.len(), 1);
            match &elements[0] {
                OscPacket::Message(m) => {
                    assert_eq!(m.address, "/moan/rack/telemetry/scope");
                    assert_eq!(m.args[0], OscArg::Float(0.72));
                    assert_eq!(m.args[1], OscArg::Float(0.68));
                    assert_eq!(m.args[2], OscArg::Float(0.91));
                    assert_eq!(m.args[11], OscArg::Int(17));
                }
                _ => panic!("expected message inside bundle"),
            }
        }
        _ => panic!("expected bundle"),
    }
}

#[test]
fn osc_rejects_malformed_oversized_nan_and_deep_bundles() {
    // 1. Empty & unaligned
    assert_eq!(decode_packet(&[]), Err(OscError::EmptyPacket));
    assert_eq!(decode_packet(&[b'/', b'a', 0]), Err(OscError::UnalignedLength));

    // 2. Oversized
    let big = vec![0u8; MAX_OSC_PACKET_BYTES + 4];
    assert_eq!(decode_packet(&big), Err(OscError::PacketTooLarge));

    // 3. Non-zero string padding
    let bad_pad = [b'/', b'a', 0, 1, b',', 0, 0, 0];
    assert_eq!(decode_packet(&bad_pad), Err(OscError::NonZeroStringPadding));

    // 4. NaN / Inf floats rejected on both decode and encode
    let mut nan_pkt = Vec::new();
    nan_pkt.extend_from_slice(b"/moan/rack/cv/0\0");
    nan_pkt.extend_from_slice(b",f\0\0");
    nan_pkt.extend_from_slice(&f32::NAN.to_be_bytes());
    assert_eq!(decode_packet(&nan_pkt), Err(OscError::NonFiniteFloat));

    let inf_msg = OscPacket::Message(OscMessage {
        address: "/moan/rack/cv/0".to_owned(),
        args: vec![OscArg::Float(f32::INFINITY)],
    });
    assert_eq!(encode_packet(&inf_msg), Err(OscError::NonFiniteFloat));

    // 5. Negative or truncated blob length
    let mut bad_blob = Vec::new();
    bad_blob.extend_from_slice(b"/a\0\0,b\0\0");
    bad_blob.extend_from_slice(&(-4i32).to_be_bytes());
    assert_eq!(decode_packet(&bad_blob), Err(OscError::NegativeBlobLength));

    let mut trunc_blob = Vec::new();
    trunc_blob.extend_from_slice(b"/a\0\0,b\0\0");
    trunc_blob.extend_from_slice(&64i32.to_be_bytes());
    assert_eq!(decode_packet(&trunc_blob), Err(OscError::TruncatedPayload));

    // 6. Bundle nesting depth: depth 8 succeeds, depth 9 fails
    fn nest_bundle(levels: usize) -> OscPacket {
        let mut pkt = OscPacket::Message(OscMessage {
            address: "/moan/rack/gate/0".to_owned(),
            args: vec![OscArg::Bool(true)],
        });
        for _ in 0..levels {
            pkt = OscPacket::Bundle {
                timetag: 1,
                elements: vec![pkt],
            };
        }
        pkt
    }

    let ok_8 = encode_packet(&nest_bundle(MAX_OSC_BUNDLE_DEPTH)).unwrap();
    assert!(decode_packet(&ok_8).is_ok());

    assert_eq!(
        encode_packet(&nest_bundle(MAX_OSC_BUNDLE_DEPTH + 1)),
        Err(OscError::BundleDepthExceeded)
    );
    // Construct raw 9-deep bundle bytes directly to test decoder path
    let mut raw_9 = Vec::new();
    raw_9.extend_from_slice(b"#bundle\0");
    raw_9.extend_from_slice(&1u64.to_be_bytes());
    raw_9.extend_from_slice(&(ok_8.len() as i32).to_be_bytes());
    raw_9.extend_from_slice(&ok_8);
    assert_eq!(decode_packet(&raw_9), Err(OscError::BundleDepthExceeded));
}

#[test]
fn osc_bounded_spsc_queue_overflow_drops_newest_and_counts() {
    let (mut bridge, mut endpoint) = OscBridge::bind_loopback(None).unwrap();
    let msg_bytes = encode_packet(&OscPacket::Message(OscMessage {
        address: "/moan/rack/cv/0".to_owned(),
        args: vec![OscArg::Float(4.5)],
    }))
    .unwrap();

    // Push 300 events into a CAP = 256 SPSC ring without draining
    let mut pushed = 0usize;
    for _ in 0..300 {
        pushed += bridge.push_inbound_packet(&msg_bytes).unwrap();
    }
    assert_eq!(pushed, OSC_RING_CAPACITY);
    assert_eq!(bridge.dropped_events(), 300 - OSC_RING_CAPACITY as u64);

    // Verify outbound telemetry bounded ring overflow too
    let mut tele_pushed = 0usize;
    for _ in 0..270 {
        if endpoint.push_telemetry(ScopeTelemetrySnapshot::new()) {
            tele_pushed += 1;
        }
    }
    assert_eq!(tele_pushed, OSC_RING_CAPACITY);
    assert_eq!(endpoint.dropped_telemetry(), 270 - OSC_RING_CAPACITY as u64);

    // Ensure parse_osc_command maps valid message
    let parsed = parse_osc_command(&OscMessage {
        address: "/moan/rack/gate/15".to_owned(),
        args: vec![OscArg::Bool(true)],
    });
    assert_eq!(
        parsed,
        Some(OscToAudioEvent::SetGate {
            channel: 15,
            voltage: 10.0
        })
    );
}

#[test]
fn mcp_tools_all_9_handlers_and_west_coast_voice_render() {
    assert_eq!(ModularToolRegistry::schemas().len(), 9);
    let mut reg = ModularToolRegistry::new();

    // 1. modular_list_modules
    let list = reg
        .handle_tool_call("modular_list_modules", json!({"category": "oscillator"}))
        .unwrap();
    assert!(!list["catalog"].as_array().unwrap().is_empty());

    // 2. modular_spawn_module
    let n1 = reg
        .handle_tool_call(
            "modular_spawn_module",
            json!({"kind": "ComplexDualOsc", "x": 10.0, "y": 20.0}),
        )
        .unwrap();
    let n1_id = n1["node_id"].as_u64().unwrap();
    let n2 = reg
        .handle_tool_call("modular_spawn_module", json!({"kind": "MasterOut"}))
        .unwrap();
    let n2_id = n2["node_id"].as_u64().unwrap();

    // 3. modular_patch_cable
    let cable = reg
        .handle_tool_call(
            "modular_patch_cable",
            json!({
                "from_node": n1_id,
                "from_port": 0,
                "to_node": n2_id,
                "to_port": 0,
                "attenuation": 0.75
            }),
        )
        .unwrap();
    let cable_id = cable["cable_id"].as_u64().unwrap();

    // 4. modular_set_param
    let setp = reg
        .handle_tool_call(
            "modular_set_param",
            json!({"node_id": n1_id, "param": 0, "value": 330.0}),
        )
        .unwrap();
    assert!((setp["value"].as_f64().unwrap() - 330.0).abs() < 1e-3);
    assert!(reg
        .handle_tool_call(
            "modular_set_param",
            json!({"node_id": n1_id, "param": 0, "value": "bad"}),
        )
        .is_err());

    // 5. modular_unpatch_cable
    let unpatched = reg
        .handle_tool_call("modular_unpatch_cable", json!({"cable_id": cable_id}))
        .unwrap();
    assert_eq!(unpatched["remaining_cables"].as_u64().unwrap(), 0);

    // 6. modular_remove_module
    let removed = reg
        .handle_tool_call("modular_remove_module", json!({"node_id": n1_id}))
        .unwrap();
    assert_eq!(removed["remaining_nodes"].as_u64().unwrap(), 1);

    // 7. modular_load_patch
    let loaded = reg
        .handle_tool_call(
            "modular_load_patch",
            json!({"patch": "KrellAutogenerativeLpg"}),
        )
        .unwrap();
    assert_eq!(loaded["patch"], "Krell Autogenerative LPG");
    assert!(!loaded["nodes"].as_array().unwrap().is_empty());

    // 8. modular_build_west_coast_voice + render via CompiledPatchSwap + 9. modular_scope_snapshot
    let wc = reg
        .handle_tool_call(
            "modular_build_west_coast_voice",
            json!({"include_uncertainty": true, "carrier_hz": 220.0, "wavefold": 3.0}),
        )
        .unwrap();
    assert!(wc["node_ids"]["poly_midi_to_cv"].as_u64().is_some());
    assert!(wc["node_ids"]["complex_dual_osc"].as_u64().is_some());
    assert!(wc["node_ids"]["wavefolder"].as_u64().is_some());
    assert!(wc["node_ids"]["dual_vactrol_lpg"].as_u64().is_some());
    assert!(wc["node_ids"]["dual_slope_gen"].as_u64().is_some());
    assert!(wc["node_ids"]["master_out"].as_u64().is_some());
    assert!(wc["node_ids"]["source_of_uncertainty"].as_u64().is_some());

    // Trigger a note on the live CompiledPatchSwap and process 32 blocks (~42 ms)
    let mut active_graph: Option<Box<PatchGraph>> = None;
    let swap = reg.swap().clone();
    assert!(swap.push_command(ModularCommand::NoteEvent(
        moan_modular::ModularMidiEvent::note_on(0, 0, 60, 115)
    )));

    let mut max_peak = 0.0_f32;
    for _ in 0..32 {
        let snap = swap.process_with(&mut active_graph, BLOCK_FRAMES);
        max_peak = max_peak.max(snap.peak_l).max(snap.peak_r);
        for &s in &snap.waveform {
            assert!(s.is_finite());
        }
    }
    assert!(
        max_peak > 1e-3,
        "West Coast voice should render audible finite audio, peak = {max_peak}"
    );

    // 9. modular_scope_snapshot
    let scope = reg
        .handle_tool_call("modular_scope_snapshot", json!({}))
        .unwrap();
    let wave = scope["waveform"].as_array().unwrap();
    assert_eq!(wave.len(), 128);
    assert!(wave.iter().any(|v| v.as_f64().unwrap().abs() > 1e-4));
}

#[test]
fn zero_alloc_audio_drain_midi_osc_and_graph_swap() {
    let mut bridge = MidiCvBridge::new();
    bridge.arm_learn(1, 0);
    let cmd_ring: ModularCommandRing<256> = ModularCommandRing::new();

    let (mut osc_bridge, mut osc_ep): (OscBridge, OscAudioEndpoint) =
        OscBridge::bind_loopback(None).unwrap();
    let osc_msg = encode_packet(&OscPacket::Message(OscMessage {
        address: "/moan/rack/node/1/param/0".to_owned(),
        args: vec![OscArg::Float(440.0)],
    }))
    .unwrap();
    osc_bridge.push_inbound_packet(&osc_msg).unwrap();

    let mut reg = ModularToolRegistry::new();
    reg.handle_tool_call("modular_build_west_coast_voice", json!({}))
        .unwrap();
    let swap = reg.swap().clone();
    let mut active: Option<Box<PatchGraph>> = None;
    // Initial swap-in (retires nothing on first call)
    let _ = swap.process_with(&mut active, BLOCK_FRAMES);

    let mut pitch = SignalBuffer::new(PortKind::PitchCv);
    let mut gate = SignalBuffer::new(PortKind::Gate);
    let mut vel = SignalBuffer::new(PortKind::ModCv);
    let mut slide = SignalBuffer::new(PortKind::ModCv);
    let mut press = SignalBuffer::new(PortKind::ModCv);
    let mut mod_w = SignalBuffer::new(PortKind::ModCv);

    let ump_note_w0 = (0x4 << 28) | (0x9 << 20) | (60 << 8);
    let ump_note_w1 = 0xC000_0000;
    let ump_cc_w0 = (0x4 << 28) | (0xB << 20) | (74 << 8);
    let ump_cc_w1 = 0xB000_0000;

    assert_zero_allocs("M5 audio-thread MIDI + OSC drain + PatchGraph render", || {
        bridge.process_midi1(&[0x91, 64, 100], &cmd_ring);
        bridge.process_midi1(&[0xB1, 1, 90], &cmd_ring);
        bridge.process_ump_word_pair(ump_note_w0, ump_note_w1, &cmd_ring);
        bridge.process_ump_word_pair(ump_cc_w0, ump_cc_w1, &cmd_ring);
        bridge.write_cv_buffers(
            &mut pitch,
            &mut gate,
            &mut vel,
            &mut slide,
            &mut press,
            &mut mod_w,
            BLOCK_FRAMES,
        );

        osc_ep.drain_to_ring(&cmd_ring);
        while let Some(cmd) = cmd_ring.pop() {
            let _ = swap.push_command(cmd);
        }
        let snap = swap.process_with(&mut active, BLOCK_FRAMES);
        let _ = osc_ep.push_telemetry(snap);
    });
}

#[test]
fn zero_third_party_trademarks_in_public_schemas_and_apis() {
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
    ];

    let schemas_json = serde_json::to_string(&ModularToolRegistry::schemas())
        .unwrap()
        .to_ascii_lowercase();
    for term in forbidden {
        assert!(
            !schemas_json.contains(term),
            "forbidden trademark '{term}' found in MCP tool schemas"
        );
    }

    let mut reg = ModularToolRegistry::new();
    let list_json = serde_json::to_string(
        &reg.handle_tool_call("modular_list_modules", json!({}))
            .unwrap(),
    )
    .unwrap()
    .to_ascii_lowercase();
    for term in forbidden {
        assert!(
            !list_json.contains(term),
            "forbidden trademark '{term}' found in modular_list_modules output"
        );
    }

    for &patch in &FactoryPatch::ALL {
        let lower = patch.name().to_ascii_lowercase();
        for term in forbidden {
            assert!(
                !lower.contains(term),
                "forbidden trademark '{term}' found in factory patch name '{}'",
                patch.name()
            );
        }
    }
}
