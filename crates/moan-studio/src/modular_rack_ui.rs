// SPDX-License-Identifier: GPL-3.0-only
//! Interactive EuropaRack Modular Rack, Vibe Forge 8-Slot A/B Synth/FX Builder,
//! and Audio-Aware Mix Doctor UI for Moan Studio.
//!
//! - Uses `modular_gpu` WGSL shaders when available, with automatic `egui::Painter` 2D fallback
//!   for headless (`--screenshot`, `--bench`, `--export-canvas`).
//! - Idle-friendly: 0% background redraw when audio/telemetry/drag is silent.
//! - Zero third-party trademark strings in any UI label, description, or identifier.

use crate::import;
use crate::model::{Insert, Project, TrackKind, VibeForgeTrackUse};
use crate::modular_gpu::{self, FaceplateStyle};
use crate::theme::{ACCENT_MUSE, ACCENT_RACK, GRID_BG, PANEL, PANEL_RAISED, TEXT_DIM};
use egui::{
    pos2, vec2, Color32, CornerRadius, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, Ui,
};
use moan_mcp::mix_doctor::{
    analyze_audio, compare_pre_post_fx, read_wav_file, MixDoctorReport, PrePostDeltaReport,
};
use moan_mcp::McpDawSession;
use moan_modular::{
    find_metadata, CableColor, CableId, CompiledPatchSwap, FactoryPatch, ModularCommand,
    ModularCommandRing, ModuleCategory, NodeId, PatchGraph, PortId, PortKind,
    ScopeTelemetrySnapshot, BLOCK_FRAMES, CATALOG, RATE,
};
use moan_modular_bridge::osc::OscAudioEndpoint;
use moan_modular_bridge::{MidiCvBridge, MidiProtocol, OscBridge};
use moan_vibe_forge::{
    compile_prompt_with_presets, refine_params, ForgeKind, ForgePreset, ForgeProgram,
    MoanForgeBundle, RefinementResult, RefinementTarget, TestBin, TimbreMetrics, TEST_BIN_SLOTS,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_OSC_BIND: &str = "127.0.0.1:9000";
const DEFAULT_OSC_PEER: &str = "127.0.0.1:9001";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct CableDrag {
    from_node: NodeId,
    from_port: PortId,
    color: CableColor,
    origin: Pos2,
}

/// Persistent state for the EuropaRack Modular Patchbay window.
pub struct ModularRackState {
    pub open: bool,
    pub patch_kind: FactoryPatch,
    pub graph: PatchGraph,
    pub swap: Arc<CompiledPatchSwap>,
    pub dark_room: bool,
    pub faceplate_style: FaceplateStyle,
    pub bars: u32,
    pub root_midi: u8,
    pub last_status: Option<String>,
    pub render_count: u64,

    // Module browser & cable editing
    pub browser_search: String,
    pub browser_category: Option<ModuleCategory>,
    dragging_cable: Option<CableDrag>,
    selected_cable: Option<CableId>,

    // Live telemetry & idle-redraw tracking
    pub telemetry: ScopeTelemetrySnapshot,
    prev_telemetry: ScopeTelemetrySnapshot,
    preview_playing: bool,

    // 1-Click MIDI Learn & Protocol Bridge
    pub midi_bridge: MidiCvBridge,
    pub midi_protocol: MidiProtocol,
    pub midi_learn_mode: bool,
    midi_dirty: bool,

    // Bidirectional UDP OSC 1.0/1.1 Server/Client
    pub osc_bind_addr: String,
    pub osc_peer_addr: String,
    osc_bridge: Option<OscBridge>,
    osc_endpoint: Option<OscAudioEndpoint>,

    // Tracks the project `modular_rack` snapshot revision to sync Undo / Open
    synced_rack_hex: String,
}

impl Default for ModularRackState {
    fn default() -> Self {
        let patch_kind = FactoryPatch::KrellAutogenerativeLpg;
        let mut graph = patch_kind.build().unwrap_or_else(|_| PatchGraph::new());
        auto_layout_graph(&mut graph);
        let swap = Arc::new(CompiledPatchSwap::new_empty());
        publish_graph_to_swap(&mut graph, &swap);

        Self {
            open: false,
            patch_kind,
            graph,
            swap,
            dark_room: true,
            faceplate_style: FaceplateStyle::ObsidianBlack,
            bars: 4,
            root_midi: 48,
            last_status: None,
            render_count: 0,
            browser_search: String::new(),
            browser_category: None,
            dragging_cable: None,
            selected_cable: None,
            telemetry: ScopeTelemetrySnapshot::new(),
            prev_telemetry: ScopeTelemetrySnapshot::new(),
            preview_playing: false,
            midi_bridge: MidiCvBridge::new(),
            midi_protocol: MidiProtocol::Midi1,
            midi_learn_mode: false,
            midi_dirty: false,
            osc_bind_addr: DEFAULT_OSC_BIND.to_string(),
            osc_peer_addr: DEFAULT_OSC_PEER.to_string(),
            osc_bridge: None,
            osc_endpoint: None,
            synced_rack_hex: String::new(),
        }
    }
}

impl ModularRackState {
    pub fn set_patch(&mut self, patch: FactoryPatch, project: &mut Project) {
        self.patch_kind = patch;
        if let Ok(mut g) = patch.build() {
            auto_layout_graph(&mut g);
            self.graph = g;
            publish_graph_to_swap(&mut self.graph, &self.swap);
            self.sync_to_project(project);
            self.last_status = Some(format!("Loaded patch: {}", patch.name()));
        }
    }

    /// Writes the encoded `PatchGraph` into `project.modular_rack` for Undo & `.prowave` persistence.
    pub fn sync_to_project(&mut self, project: &mut Project) {
        if let Ok(bytes) = self.graph.encode_patch() {
            let patch_hex = bytes_to_hex(&bytes);
            self.synced_rack_hex = patch_hex.clone();
            project.modular_rack = Some(prowave_project::ModularRackDoc {
                patch_name: self.patch_kind.name().to_string(),
                patch_hex,
                dark_room: self.dark_room,
                bars: self.bars,
                root_midi: self.root_midi,
            });
        }
    }

    /// Pulls `project.modular_rack` if Undo/Redo or `.prowave` Open replaced it.
    fn sync_from_project_if_changed(&mut self, project: &Project) {
        let Some(doc) = project.modular_rack.as_ref() else {
            return;
        };
        if doc.patch_hex.is_empty() || doc.patch_hex == self.synced_rack_hex {
            return;
        }
        if let Some(bytes) = hex_to_bytes(&doc.patch_hex) {
            if let Ok(mut g) = PatchGraph::decode_patch(&bytes) {
                auto_layout_graph(&mut g);
                let _ = g.compile();
                self.graph = g;
                publish_graph_to_swap(&mut self.graph, &self.swap);
                self.dark_room = doc.dark_room;
                self.bars = doc.bars.clamp(1, 32);
                self.root_midi = doc.root_midi.min(127);
                if let Some(p) = FactoryPatch::ALL.iter().find(|p| p.name() == doc.patch_name) {
                    self.patch_kind = *p;
                }
                self.synced_rack_hex = doc.patch_hex.clone();
            }
        }
    }

    fn toggle_osc(&mut self) {
        if self.osc_bridge.is_some() {
            self.osc_bridge = None;
            self.osc_endpoint = None;
            self.last_status = Some("OSC bridge stopped.".into());
            return;
        }
        let Ok(local) = self.osc_bind_addr.trim().parse::<SocketAddr>() else {
            self.last_status = Some("Invalid OSC local address (expected IP:port).".into());
            return;
        };
        let peer = self.osc_peer_addr.trim().parse::<SocketAddr>().ok();
        match OscBridge::bind(local, peer) {
            Ok((bridge, endpoint)) => {
                self.osc_bridge = Some(bridge);
                self.osc_endpoint = Some(endpoint);
                self.last_status = Some(format!("OSC bridge listening on {local}"));
            }
            Err(e) => {
                self.last_status = Some(format!("OSC bind failed: {e}"));
            }
        }
    }

    /// Feeds raw MIDI 1.0 channel voice messages into `MidiCvBridge` (handling 1-click MIDI Learn
    /// and CC/Note modulation), drains resulting `ModularCommand`s into both `self.graph` and
    /// `self.swap`, and publishes/syncs learned or parameter changes immediately.
    pub fn process_raw_midi(&mut self, raw_msgs: &[([u8; 3], u8)], project: &mut Project) -> usize {
        if raw_msgs.is_empty() {
            return 0;
        }
        let ring = ModularCommandRing::<256>::new();
        let was_armed = self.midi_bridge.learn.is_armed();
        let prev_mappings = self.midi_bridge.learn.mapping_count();
        for &(bytes, len) in raw_msgs {
            let n = usize::from(len).min(3);
            if n >= 2 {
                self.midi_bridge.process_midi1(&bytes[..n], &ring);
            }
        }
        let mut applied = 0usize;
        let mut param_or_learn_changed = false;
        while let Some(cmd) = ring.pop() {
            self.graph.apply_command(cmd);
            let _ = self.swap.push_command(cmd);
            if matches!(cmd, ModularCommand::SetParam { .. }) {
                param_or_learn_changed = true;
            }
            applied += 1;
        }
        if (was_armed && !self.midi_bridge.learn.is_armed())
            || self.midi_bridge.learn.mapping_count() != prev_mappings
        {
            param_or_learn_changed = true;
            self.last_status = Some(format!(
                "MIDI Learn mapped ({} mappings)",
                self.midi_bridge.learn.mapping_count()
            ));
        }
        if param_or_learn_changed {
            publish_graph_to_swap(&mut self.graph, &self.swap);
            self.sync_to_project(project);
        }
        if applied > 0 || param_or_learn_changed {
            self.midi_dirty = true;
        }
        applied
    }

    fn poll_osc(&mut self) -> bool {
        let mut changed = false;
        let mut pending_patch: Option<FactoryPatch> = None;
        if let Some(bridge) = self.osc_bridge.as_mut() {
            if bridge.poll_inbound() > 0 {
                changed = true;
            }
            if let Some(ep) = self.osc_endpoint.as_mut() {
                if ep.drain_to_graph(&mut self.graph) > 0 {
                    changed = true;
                }
                if let Some(idx) = ep.pending_patch_index.take() {
                    if let Ok(i) = usize::try_from(idx) {
                        if let Some(&patch) = FactoryPatch::ALL.get(i) {
                            pending_patch = Some(patch);
                        }
                    }
                }
                if let Some((bytes, len)) = ep.pending_patch_name.take() {
                    let n = usize::from(len).min(bytes.len());
                    if let Ok(name) = std::str::from_utf8(&bytes[..n]) {
                        let needle = name.trim();
                        if let Some(&patch) = FactoryPatch::ALL.iter().find(|p| {
                            p.name().eq_ignore_ascii_case(needle)
                                || format!("{p:?}").eq_ignore_ascii_case(needle)
                        }) {
                            pending_patch = Some(patch);
                        }
                    }
                }
                let _ = ep.push_telemetry(self.telemetry);
            }
            let _ = bridge.flush_outbound_telemetry();
        }
        if let Some(patch) = pending_patch {
            if let Ok(mut g) = patch.build() {
                auto_layout_graph(&mut g);
                self.patch_kind = patch;
                self.graph = g;
                self.last_status = Some(format!("OSC loaded patch: {}", patch.name()));
                changed = true;
            }
        }
        changed
    }

    /// Polls inbound OSC and synchronizes any graph/patch mutations to `CompiledPatchSwap`
    /// and `Project` immediately.
    pub fn poll_osc_and_sync(&mut self, project: &mut Project) -> bool {
        let changed = self.poll_osc();
        if changed {
            publish_graph_to_swap(&mut self.graph, &self.swap);
            self.sync_to_project(project);
        }
        changed
    }

    fn step_preview_audio(&mut self) {
        for _ in 0..8 {
            self.graph.process_quantum(BLOCK_FRAMES);
        }
        self.telemetry = *self.graph.telemetry_snapshot();
    }
}

fn auto_layout_graph(graph: &mut PatchGraph) {
    let all_zero = graph
        .nodes
        .iter()
        .all(|n| n.x.abs() < 1.0 && n.y.abs() < 1.0);
    if !all_zero {
        return;
    }
    let mut x = 16.0f32;
    let mut y = 16.0f32;
    for node in &mut graph.nodes {
        let meta = find_metadata(node.kind);
        let w = (meta.hp_width as f32 * 13.0).clamp(136.0, 236.0);
        if x + w > 920.0 {
            x = 16.0;
            y += 238.0;
        }
        node.x = x;
        node.y = y;
        x += w + 16.0;
    }
}

fn publish_graph_to_swap(graph: &mut PatchGraph, swap: &CompiledPatchSwap) {
    if graph.needs_recompile() {
        let _ = graph.compile();
    }
    if let Ok(bytes) = graph.encode_patch() {
        if let Ok(rt_graph) = PatchGraph::decode_patch(&bytes) {
            let _ = swap.publish_graph(rt_graph);
        }
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for i in (0..hex.len()).step_by(2) {
        out.push(u8::from_str_radix(&hex[i..i + 2], 16).ok()?);
    }
    Some(out)
}

#[inline]
fn cable_color_rgba(c: CableColor) -> Color32 {
    match c {
        CableColor::CrimsonAudio => Color32::from_rgb(0xe8, 0x52, 0x52),
        CableColor::GoldPitchCv => Color32::from_rgb(0xf5, 0xb0, 0x27),
        CableColor::CyanModCv => Color32::from_rgb(0x38, 0xbd, 0xf8),
        CableColor::EmeraldGate => Color32::from_rgb(0x34, 0xd3, 0x99),
        CableColor::VioletMidi => Color32::from_rgb(0xa8, 0x55, 0xf7),
    }
}

#[inline]
fn port_color_rgba(kind: PortKind) -> Color32 {
    cable_color_rgba(kind.default_color())
}

#[inline]
fn category_label(c: ModuleCategory) -> &'static str {
    match c {
        ModuleCategory::AudioIo => "Audio I/O",
        ModuleCategory::Midi => "MIDI",
        ModuleCategory::Oscillator => "Oscillator",
        ModuleCategory::Filter => "Filter",
        ModuleCategory::Amplifier => "Amp / LPG",
        ModuleCategory::Modulator => "Modulator",
        ModuleCategory::Sequencer => "Sequencer",
        ModuleCategory::Utility => "Utility",
        ModuleCategory::Effect => "FX",
        ModuleCategory::Host => "Host",
    }
}

/// Shows the unified EuropaRack GPU/2D Modular Patchbay window.
pub fn show(ctx: &egui::Context, project: &mut Project, rack: &mut ModularRackState) {
    if !rack.open {
        return;
    }
    rack.sync_from_project_if_changed(project);

    let osc_changed = rack.poll_osc_and_sync(project);
    let midi_changed = std::mem::take(&mut rack.midi_dirty);
    if rack.preview_playing {
        rack.step_preview_audio();
    } else {
        let swap_snap = rack.swap.read_telemetry();
        if swap_snap.write_cursor != 0 || swap_snap.peak_l > 0.0 || swap_snap.peak_r > 0.0 {
            rack.telemetry = swap_snap;
        }
    }

    let mut open = rack.open;
    let bg = if rack.dark_room {
        Color32::from_rgb(0x10, 0x11, 0x15)
    } else {
        PANEL
    };

    egui::Window::new(
        RichText::new("EuropaRack — West Coast & Modular Patchbay")
            .color(Color32::WHITE)
            .strong(),
    )
    .id(Id::unique("moan_europarack"))
    .open(&mut open)
    .default_size([1020.0, 620.0])
    .min_size([760.0, 460.0])
    .resizable(true)
    .frame(
        egui::Frame::window(&ctx.global_style())
            .fill(bg)
            .stroke(Stroke::new(1.0, ACCENT_RACK.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(8)),
    )
    .show(ctx, |ui| {
        draw_rack_top_bar(ui, ctx, project, rack);
        ui.separator();

        ui.horizontal_top(|ui| {
            // Left: Module Browser (all 33 ModuleKinds)
            draw_module_browser(ui, project, rack);
            ui.separator();

            // Right: Live Scope + Interactive Rack Canvas + Cable Strip + Bake Controls
            ui.vertical(|ui| {
                let time_sec = ctx.input(|i| i.time) as f32;
                let scope_w = ui.available_width().max(260.0);
                let (scope_rect, _) = ui.allocate_exact_size(vec2(scope_w, 56.0), Sense::hover());
                modular_gpu::paint_scope(
                    ui,
                    scope_rect,
                    &rack.telemetry,
                    ACCENT_RACK,
                    Color32::from_rgb(0x34, 0xd3, 0x99),
                    time_sec,
                );
                ui.add_space(4.0);

                draw_rack_canvas(ui, ctx, project, rack, time_sec);
                ui.add_space(4.0);
                draw_cable_inspector_and_bake(ui, ctx, project, rack);
            });
        });

        if let Some(status) = &rack.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(ACCENT_RACK).size(11.0));
        }
    });

    let active_drag = rack.dragging_cable.is_some();
    if modular_gpu::should_repaint(
        &rack.telemetry,
        &rack.prev_telemetry,
        active_drag,
        osc_changed || midi_changed || rack.preview_playing,
    ) {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    rack.prev_telemetry = rack.telemetry;
    rack.open = open;
}

fn draw_rack_top_bar(
    ui: &mut Ui,
    _ctx: &egui::Context,
    project: &mut Project,
    rack: &mut ModularRackState,
) {
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("rack_factory_patch")
            .width(210.0)
            .selected_text(rack.patch_kind.name())
            .show_ui(ui, |ui| {
                for p in FactoryPatch::ALL {
                    if ui.selectable_label(rack.patch_kind == p, p.name()).clicked() {
                        rack.set_patch(p, project);
                    }
                }
            });

        egui::ComboBox::from_id_salt("rack_faceplate_style")
            .width(140.0)
            .selected_text(rack.faceplate_style.label())
            .show_ui(ui, |ui| {
                for style in FaceplateStyle::ALL {
                    if ui
                        .selectable_label(rack.faceplate_style == style, style.label())
                        .clicked()
                    {
                        rack.faceplate_style = style;
                    }
                }
            });

        ui.checkbox(&mut rack.dark_room, "Dark Room");

        // Live preview toggle (drives oscilloscope & vactrol LEDs)
        let preview_btn = egui::Button::new(
            RichText::new(if rack.preview_playing {
                "Stop Preview"
            } else {
                "Run Preview"
            })
            .size(11.0)
            .color(if rack.preview_playing {
                Color32::from_rgb(0x10, 0x10, 0x14)
            } else {
                Color32::WHITE
            }),
        )
        .fill(if rack.preview_playing {
            ACCENT_RACK
        } else {
            PANEL_RAISED
        });
        if ui.add(preview_btn).clicked() {
            rack.preview_playing = !rack.preview_playing;
        }

        // 1-Click MIDI Learn toggle + protocol badge
        let armed = rack.midi_bridge.learn.is_armed();
        let learn_label = if armed {
            "MIDI Learn: Armed (move CC)".to_string()
        } else if rack.midi_learn_mode {
            format!("MIDI Learn ON ({})", rack.midi_bridge.learn.mapping_count())
        } else {
            format!("1-Click MIDI Learn ({})", rack.midi_bridge.learn.mapping_count())
        };
        if ui
            .selectable_label(rack.midi_learn_mode || armed, learn_label)
            .clicked()
        {
            rack.midi_learn_mode = !rack.midi_learn_mode;
            if !rack.midi_learn_mode {
                rack.midi_bridge.learn.cancel_learn();
            }
        }
        if rack.midi_bridge.learn.mapping_count() > 0 && ui.small_button("Clear MIDI").clicked() {
            rack.midi_bridge.learn.clear_mappings();
        }
        egui::ComboBox::from_id_salt("rack_midi_proto")
            .width(86.0)
            .selected_text(match rack.midi_protocol {
                MidiProtocol::Midi1 => "MIDI 1.0",
                MidiProtocol::Mpe => "MPE",
                MidiProtocol::Midi2Ump => "MIDI 2.0",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut rack.midi_protocol, MidiProtocol::Midi1, "MIDI 1.0");
                ui.selectable_value(&mut rack.midi_protocol, MidiProtocol::Mpe, "MPE");
                ui.selectable_value(&mut rack.midi_protocol, MidiProtocol::Midi2Ump, "MIDI 2.0");
            });

        // OSC port & status controls
        ui.separator();
        ui.label(RichText::new("OSC:").color(TEXT_DIM).size(11.0));
        ui.add(
            egui::TextEdit::singleline(&mut rack.osc_bind_addr)
                .desired_width(108.0)
                .hint_text("127.0.0.1:9000"),
        );
        let osc_active = rack.osc_bridge.is_some();
        if ui
            .selectable_label(osc_active, if osc_active { "OSC Active" } else { "Start OSC" })
            .clicked()
        {
            rack.toggle_osc();
        }
        if let Some(b) = &rack.osc_bridge {
            let stats = b.stats();
            ui.label(
                RichText::new(format!(
                    "rx:{} tx:{} drop:{}",
                    stats.received_packets.load(std::sync::atomic::Ordering::Relaxed),
                    stats.sent_packets.load(std::sync::atomic::Ordering::Relaxed),
                    b.dropped_events()
                ))
                .size(10.5)
                .color(TEXT_DIM),
            );
        }
    });
}

fn draw_module_browser(ui: &mut Ui, project: &mut Project, rack: &mut ModularRackState) {
    ui.vertical(|ui| {
        ui.set_width(216.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("MODULES ({})", CATALOG.len()))
                    .strong()
                    .color(ACCENT_RACK)
                    .size(11.5),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(if modular_gpu::is_available() { "GPU" } else { "2D" })
                        .size(10.0)
                        .color(TEXT_DIM),
                );
            });
        });
        ui.add(
            egui::TextEdit::singleline(&mut rack.browser_search)
                .hint_text("Filter 33 modules...")
                .desired_width(208.0),
        );
        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            if ui
                .selectable_label(rack.browser_category.is_none(), RichText::new("All").size(10.0))
                .clicked()
            {
                rack.browser_category = None;
            }
            for cat in [
                ModuleCategory::Oscillator,
                ModuleCategory::Filter,
                ModuleCategory::Amplifier,
                ModuleCategory::Modulator,
                ModuleCategory::Sequencer,
                ModuleCategory::Effect,
                ModuleCategory::Utility,
                ModuleCategory::Midi,
                ModuleCategory::AudioIo,
                ModuleCategory::Host,
            ] {
                if ui
                    .selectable_label(
                        rack.browser_category == Some(cat),
                        RichText::new(category_label(cat)).size(10.0),
                    )
                    .clicked()
                {
                    rack.browser_category = Some(cat);
                }
            }
        });
        ui.add_space(4.0);

        let q = rack.browser_search.trim().to_ascii_lowercase();
        let mut spawn_kind = None;
        egui::ScrollArea::vertical()
            .id_salt("modular_browser_scroll")
            .max_height(430.0)
            .show(ui, |ui| {
                for meta in &CATALOG {
                    if let Some(cat) = rack.browser_category {
                        if meta.category != cat {
                            continue;
                        }
                    }
                    if !q.is_empty() {
                        let hay_n = meta.name.to_ascii_lowercase();
                        let hay_d = meta.description.to_ascii_lowercase();
                        let tag_hit = meta.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q));
                        if !hay_n.contains(&q) && !hay_d.contains(&q) && !tag_hit {
                            continue;
                        }
                    }
                    let resp = ui
                        .horizontal(|ui| {
                            let add = ui.small_button("+").clicked();
                            let lbl = ui.selectable_label(false, RichText::new(meta.name).size(11.0));
                            if add || lbl.clicked() {
                                spawn_kind = Some(meta.kind);
                            }
                            lbl
                        })
                        .inner;
                    resp.on_hover_text(meta.description);
                }
            });

        if let Some(kind) = spawn_kind {
            if let Ok(node_id) = rack.graph.add_module(kind) {
                let count = rack.graph.nodes.len();
                let col = (count.saturating_sub(1)) % 4;
                let row = (count.saturating_sub(1)) / 4;
                if let Some(node) = rack.graph.find_node_mut(node_id) {
                    node.x = 16.0 + col as f32 * 212.0;
                    node.y = 16.0 + row as f32 * 238.0;
                }
                publish_graph_to_swap(&mut rack.graph, &rack.swap);
                rack.sync_to_project(project);
                rack.last_status = Some(format!(
                    "Spawned {} (Node #{})",
                    find_metadata(kind).name,
                    node_id
                ));
            }
        }
    });
}

fn draw_rack_canvas(
    ui: &mut Ui,
    ctx: &egui::Context,
    project: &mut Project,
    rack: &mut ModularRackState,
    time_sec: f32,
) {
    let avail_w = ui.available_width().max(500.0);
    let canvas_h = 370.0;
    let mut jack_positions: HashMap<(NodeId, bool, PortId), Pos2> = HashMap::new();
    let mut remove_node_id: Option<NodeId> = None;
    let mut topology_dirty = false;
    let mut param_dirty = false;
    let mut pending_connect: Option<(NodeId, PortId, NodeId, PortId)> = None;

    let mut frame_origin = Pos2::ZERO;
    egui::Frame::new()
        .fill(if rack.dark_room {
            Color32::from_rgb(0x0b, 0x0c, 0x10)
        } else {
            GRID_BG
        })
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x28, 0x2c, 0x35)))
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .id_salt("modular_rack_canvas_scroll")
                .max_width(avail_w)
                .max_height(canvas_h)
                .show(ui, |ui| {
                    let mut max_x = avail_w;
                    let mut max_y = canvas_h;
                    for node in &rack.graph.nodes {
                        let meta = find_metadata(node.kind);
                        let w = (meta.hp_width as f32 * 13.0).clamp(150.0, 236.0);
                        max_x = max_x.max(node.x + w + 24.0);
                        max_y = max_y.max(node.y + 236.0);
                    }
                    let (canvas_rect, _) =
                        ui.allocate_exact_size(vec2(max_x, max_y), Sense::hover());
                    frame_origin = canvas_rect.min;

                    let fg = rack.faceplate_style.text_color(rack.dark_room);
                    let sub_fg = rack.faceplate_style.subtext_color(rack.dark_room);

                    for (node_idx, node) in rack.graph.nodes.iter_mut().enumerate() {
                        let meta = find_metadata(node.kind);
                        let w = (meta.hp_width as f32 * 13.0).clamp(150.0, 236.0);
                        let h = 216.0;
                        let card_rect = Rect::from_min_size(
                            frame_origin + vec2(node.x, node.y),
                            vec2(w, h),
                        );

                        let led0 = node
                            .module
                            .telemetry_led()
                            .unwrap_or_else(|| rack.telemetry.vactrol_led[node_idx % 8]);
                        let led1 = rack.telemetry.vactrol_led[(node_idx + 1) % 8];
                        modular_gpu::paint_faceplate(
                            ui,
                            card_rect,
                            rack.faceplate_style,
                            rack.dark_room,
                            ACCENT_RACK,
                            [led0, led1],
                            rack.telemetry.peak_l.max(rack.telemetry.peak_r),
                        );

                        // Module card content inside child UI
                        let inner_rect = card_rect.shrink2(vec2(8.0, 8.0));
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(inner_rect)
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                        );
                        child.horizontal(|ui| {
                            ui.label(
                                RichText::new(meta.name)
                                    .strong()
                                    .color(fg)
                                    .size(11.0),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").clicked() {
                                        remove_node_id = Some(node.id);
                                    }
                                    ui.label(
                                        RichText::new(format!("#{}", node.id))
                                            .size(9.5)
                                            .color(sub_fg),
                                    );
                                },
                            );
                        });
                        child.add_space(2.0);

                        // Parameters + 1-Click MIDI Learn
                        let pcount = node.module.param_count();
                        for pidx in 0..pcount.min(4) {
                            let mut val = node.module.get_param(pidx);
                            let max_v = if val.abs() > 10.0 {
                                (val.abs() * 2.0).max(2000.0)
                            } else {
                                (val.abs() * 2.0).max(1.0)
                            };
                            let min_v = if val < 0.0 { -max_v } else { 0.0 };
                            child.horizontal(|ui| {
                                ui.label(RichText::new(format!("P{pidx}")).size(10.0).color(sub_fg));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut val)
                                            .range(min_v..=max_v)
                                            .speed(((max_v - min_v) * 0.005).max(0.01)),
                                    )
                                    .changed()
                                {
                                    node.module.set_param(pidx, val);
                                    let _ = rack.swap.push_command(ModularCommand::SetParam {
                                        node: node.id,
                                        param: pidx as u16,
                                        value: val,
                                    });
                                    param_dirty = true;
                                }
                                if rack.midi_learn_mode && ui.small_button("Learn").clicked() {
                                    rack.midi_bridge.arm_learn_range(
                                        node.id,
                                        pidx as u16,
                                        min_v,
                                        max_v,
                                    );
                                    rack.last_status = Some(format!(
                                        "MIDI Learn armed for Node #{} P{pidx} (move any CC / MPE / UMP control)",
                                        node.id
                                    ));
                                }
                            });
                        }

                        // Jack sockets row at bottom of faceplate
                        let jack_y_in = card_rect.bottom() - 34.0;
                        let jack_y_out = card_rect.bottom() - 14.0;
                        let inputs = node.module.inputs();
                        let outputs = node.module.outputs();
                        let g = ui.painter();

                        for (idx, port) in inputs.iter().take(6).enumerate() {
                            let jx = card_rect.left() + 18.0 + idx as f32 * 24.0;
                            let jpos = pos2(jx, jack_y_in);
                            jack_positions.insert((node.id, false, port.id), jpos);
                            let col = port_color_rgba(port.kind);
                            g.circle_filled(jpos, 6.5, Color32::from_rgb(0x11, 0x13, 0x18));
                            g.circle_stroke(jpos, 6.5, Stroke::new(1.8, col));
                            let jr = Rect::from_center_size(jpos, vec2(15.0, 15.0));
                            let resp = ui.interact(
                                jr,
                                Id::unique(("jack_in", node.id, port.id)),
                                Sense::hover(),
                            );
                            if let Some(drag) = rack.dragging_cable {
                                if resp.hovered() && ctx.input(|i| i.pointer.any_released()) {
                                    pending_connect =
                                        Some((drag.from_node, drag.from_port, node.id, port.id));
                                }
                            }
                            resp.on_hover_text(format!("IN: {} ({:?})", port.name, port.kind));
                        }

                        for (idx, port) in outputs.iter().take(6).enumerate() {
                            let jx = card_rect.left() + 18.0 + idx as f32 * 24.0;
                            let jpos = pos2(jx, jack_y_out);
                            jack_positions.insert((node.id, true, port.id), jpos);
                            let col = port_color_rgba(port.kind);
                            g.circle_filled(jpos, 6.5, Color32::from_rgb(0x22, 0x25, 0x2c));
                            g.circle_stroke(jpos, 6.5, Stroke::new(2.0, col));
                            let jr = Rect::from_center_size(jpos, vec2(15.0, 15.0));
                            let resp = ui.interact(
                                jr,
                                Id::unique(("jack_out", node.id, port.id)),
                                Sense::drag(),
                            );
                            if resp.drag_started() {
                                rack.dragging_cable = Some(CableDrag {
                                    from_node: node.id,
                                    from_port: port.id,
                                    color: port.kind.default_color(),
                                    origin: jpos,
                                });
                            }
                            resp.on_hover_text(format!(
                                "OUT: {} ({:?}) — drag to an IN jack to patch",
                                port.name, port.kind
                            ));
                        }
                    }

                    // Render catenary patch cables + right-click attenuation/unpatch handle
                    let active_sway = rack.telemetry.peak_l > 1e-3 || rack.preview_playing;
                    let mut cable_to_disconnect: Option<CableId> = None;
                    let mut cable_atten_edit: Option<(CableId, f32)> = None;

                    for cable in &rack.graph.cables {
                        let Some(&p0) =
                            jack_positions.get(&(cable.from_node, true, cable.from_port))
                        else {
                            continue;
                        };
                        let Some(&p1) =
                            jack_positions.get(&(cable.to_node, false, cable.to_port))
                        else {
                            continue;
                        };
                        let col = cable_color_rgba(cable.color);
                        modular_gpu::paint_cable(
                            ui,
                            p0,
                            p1,
                            col,
                            cable.attenuation,
                            time_sec,
                            active_sway,
                        );

                        // Midpoint right-click handle for attenuation / unpatch
                        let sag_px = (22.0 + p0.distance(p1) * 0.16).clamp(18.0, 96.0);
                        let mid = pos2(0.5 * (p0.x + p1.x), 0.5 * (p0.y + p1.y) + sag_px * 0.5);
                        let hr = Rect::from_center_size(mid, vec2(14.0, 14.0));
                        let resp = ui.interact(
                            hr,
                            Id::unique(("cable_handle", cable.id)),
                            Sense::click(),
                        );
                        if resp.clicked() {
                            rack.selected_cable = Some(cable.id);
                        }
                        resp.context_menu(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Cable #{} ({} -> {})",
                                    cable.id, cable.from_node, cable.to_node
                                ))
                                .strong(),
                            );
                            let mut atten = cable.attenuation;
                            if ui
                                .add(egui::Slider::new(&mut atten, -2.0..=2.0).text("Atten"))
                                .changed()
                            {
                                cable_atten_edit = Some((cable.id, atten));
                            }
                            if ui.button("Unpatch Cable").clicked() {
                                cable_to_disconnect = Some(cable.id);
                                ui.close();
                            }
                        });
                    }

                    // Active drag-to-patch preview cable
                    if let Some(drag) = rack.dragging_cable {
                        if let Some(pointer) = ctx.pointer_interact_pos() {
                            modular_gpu::paint_cable(
                                ui,
                                drag.origin,
                                pointer,
                                cable_color_rgba(drag.color),
                                1.0,
                                time_sec,
                                true,
                            );
                        }
                        if ctx.input(|i| i.pointer.any_released()) {
                            rack.dragging_cable = None;
                        }
                    }

                    if let Some((cid, new_atten)) = cable_atten_edit {
                        if let Some(c) = rack.graph.cables.iter_mut().find(|c| c.id == cid) {
                            c.attenuation = new_atten;
                            topology_dirty = true;
                        }
                    }
                    if let Some(cid) = cable_to_disconnect {
                        if rack.graph.disconnect(cid).is_ok() {
                            topology_dirty = true;
                            rack.last_status = Some(format!("Unpatched cable #{cid}"));
                        }
                    }
                });
        });

    if let Some((fn_id, fp_id, tn_id, tp_id)) = pending_connect {
        if let Ok(cid) = rack.graph.connect(fn_id, fp_id, tn_id, tp_id, None, None) {
            topology_dirty = true;
            rack.last_status = Some(format!(
                "Patched cable #{cid}: Node #{fn_id}:{fp_id} -> Node #{tn_id}:{tp_id}"
            ));
        }
    }
    if let Some(nid) = remove_node_id {
        if rack.graph.remove_module(nid).is_ok() {
            topology_dirty = true;
            rack.last_status = Some(format!("Removed module Node #{nid}"));
        }
    }
    if topology_dirty {
        publish_graph_to_swap(&mut rack.graph, &rack.swap);
        rack.sync_to_project(project);
    } else if param_dirty {
        rack.sync_to_project(project);
    }
}

fn draw_cable_inspector_and_bake(
    ui: &mut Ui,
    ctx: &egui::Context,
    project: &mut Project,
    rack: &mut ModularRackState,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "{} modules • {} cables",
                rack.graph.nodes.len(),
                rack.graph.cables.len()
            ))
            .color(TEXT_DIM)
            .size(11.0),
        );

        if let Some(cid) = rack.selected_cable {
            if let Some(idx) = rack.graph.cables.iter().position(|c| c.id == cid) {
                let mut atten = rack.graph.cables[idx].attenuation;
                ui.separator();
                ui.label(RichText::new(format!("Cable #{cid}:")).size(11.0));
                if ui
                    .add(
                        egui::DragValue::new(&mut atten)
                            .range(-2.0..=2.0)
                            .speed(0.02)
                            .prefix("x"),
                    )
                    .changed()
                {
                    rack.graph.cables[idx].attenuation = atten;
                    publish_graph_to_swap(&mut rack.graph, &rack.swap);
                    rack.sync_to_project(project);
                }
                if ui.small_button("Unpatch").clicked() && rack.graph.disconnect(cid).is_ok() {
                    rack.selected_cable = None;
                    publish_graph_to_swap(&mut rack.graph, &rack.swap);
                    rack.sync_to_project(project);
                }
            } else {
                rack.selected_cable = None;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn = egui::Button::new(
                RichText::new("Render Patch to Timeline")
                    .color(Color32::from_rgb(0x18, 0x10, 0x04))
                    .strong(),
            )
            .fill(ACCENT_RACK);
            if ui.add(btn).clicked() {
                rack.render_count += 1;
                let total_frames = bars_to_frames(rack.bars, project.tempo);
                let step_frames = (total_frames / (rack.bars as usize * 4).max(1)).max(4800);
                let intervals = [0u8, 3, 7, 10, 12, 7, 3, 0];
                let mut notes = Vec::new();
                let mut pos = 0usize;
                let mut idx = 0usize;
                while pos < total_frames {
                    let key = (rack.root_midi + intervals[idx % intervals.len()]).min(127);
                    notes.push(moan_core::midi::Note {
                        start: pos as u32,
                        frames: (step_frames * 3 / 4) as u32,
                        key,
                        velocity: 108,
                    });
                    pos += step_frames;
                    idx += 1;
                }
                rack.graph.reset();
                match rack.graph.bake_to_frames(total_frames, None, &notes) {
                    Ok(frames) => {
                        let name = format!("Rack: {}", rack.patch_kind.name());
                        rack.last_status = Some(
                            match push_rack_frames_to_track(
                                project,
                                ctx,
                                &frames,
                                &name,
                                ACCENT_RACK,
                                rack.render_count,
                            ) {
                                Ok(msg) => msg,
                                Err(e) => e,
                            },
                        );
                    }
                    Err(e) => {
                        rack.last_status = Some(format!("EuropaRack bake error: {e:?}"));
                    }
                }
            }
            ui.add(egui::DragValue::new(&mut rack.root_midi).range(24..=84));
            ui.label("Root MIDI:");
            ui.add(egui::DragValue::new(&mut rack.bars).range(1..=16));
            ui.label("Bars:");
        });
    });
}

fn bars_to_frames(bars: u32, bpm: f32) -> usize {
    let beats = bars as f64 * 4.0;
    let secs = beats * 60.0 / (bpm.max(40.0) as f64);
    ((secs * RATE as f64) as usize).clamp(RATE as usize, (RATE as usize) * 60)
}

fn push_rack_frames_to_track(
    project: &mut Project,
    ctx: &egui::Context,
    frames: &[moan_core::Frame],
    track_name: &str,
    track_color: Color32,
    id: u64,
) -> Result<String, String> {
    if frames.is_empty() {
        return Err("Generated buffer was empty".into());
    }
    let wav_bytes =
        moan_gen::encode_wav_16bit(frames).map_err(|e| format!("WAV encode failed: {e:?}"))?;
    let dir = std::env::temp_dir().join("moan-studio-renders");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("europarack_{id}.wav"));
    std::fs::write(&path, &wav_bytes).map_err(|e| format!("Failed to write WAV: {e}"))?;
    import::import_audio(project, &path, ctx).map_err(|e| format!("Import failed: {e}"))?;
    if let Some(track) = project.tracks.last_mut() {
        track.name = track_name.to_string();
        track.color = track_color;
        if let Some(reg) = track.regions.first_mut() {
            reg.name = track_name.to_string();
        }
    }
    project.song_rev += 1;
    let secs = frames.len() as f32 / RATE as f32;
    Ok(format!(
        "Added \"{track_name}\" ({secs:.1}s, 48 kHz stereo) to timeline"
    ))
}

// ============================================================================
// Vibe Forge 8-Slot A/B Test Bin & Prompt Compiler Window
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ForgeRefineMode {
    Harmonics,
    Metrics,
}

/// Persistent UI state for the Vibe Forge prompt compiler & 8-slot A/B Test Bin window.
pub struct VibeForgeUiState {
    pub open: bool,
    pub prompt: String,
    pub active_slot: usize,
    pub test_bin: TestBin,
    pub slot_prompts: [String; TEST_BIN_SLOTS],
    pub slot_programs: [Option<ForgeProgram>; TEST_BIN_SLOTS],
    pub slot_presets: [Vec<ForgePreset>; TEST_BIN_SLOTS],
    pub slot_params: [[f32; 64]; TEST_BIN_SLOTS],
    pub refine_mode: ForgeRefineMode,
    pub target_f0_hz: f32,
    pub target_centroid_hz: f32,
    pub last_refine: Option<RefinementResult>,
    pub bundle_preview: String,
    pub last_status: Option<String>,
}

impl Default for VibeForgeUiState {
    fn default() -> Self {
        let mut s = Self {
            open: false,
            prompt: "warm wavefolded West Coast pluck".to_string(),
            active_slot: 0,
            test_bin: TestBin::new(48_000.0),
            slot_prompts: std::array::from_fn(|_| String::new()),
            slot_programs: std::array::from_fn(|_| None),
            slot_presets: std::array::from_fn(|_| Vec::new()),
            slot_params: [[0.5; 64]; TEST_BIN_SLOTS],
            refine_mode: ForgeRefineMode::Harmonics,
            target_f0_hz: 110.0,
            target_centroid_hz: 1200.0,
            last_refine: None,
            bundle_preview: String::new(),
            last_status: None,
        };
        s.compile_into_active_slot();
        s
    }
}

impl VibeForgeUiState {
    pub fn compile_into_active_slot(&mut self) {
        let prompt = self.prompt.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        let (prog, presets) = compile_prompt_with_presets(&prompt);
        let idx = self.active_slot.min(TEST_BIN_SLOTS - 1);
        let mut norm_params = [0.5f32; 64];
        for (i, spec) in prog.param_meta.iter().enumerate().take(64) {
            norm_params[i] = spec.normalize(spec.default);
        }
        if let Err(e) = self.test_bin.load_slot(idx, prog.clone()) {
            self.last_status = Some(format!("Forge compile failed: {e:?}"));
            return;
        }
        self.test_bin.select_slot(idx);
        self.slot_prompts[idx] = prompt;
        self.slot_programs[idx] = Some(prog.clone());
        self.slot_presets[idx] = presets;
        self.slot_params[idx] = norm_params;
        self.last_status = Some(format!(
            "Compiled \"{}\" ({} ops, {} params) into Slot {}",
            prog.name,
            prog.ops.len(),
            prog.param_meta.len(),
            idx + 1
        ));
    }

    fn export_slot_bundle_json(&self, slot: usize) -> Result<String, String> {
        let prog = self.slot_programs[slot]
            .as_ref()
            .ok_or_else(|| "Active slot has no compiled program".to_string())?;
        let bundle = MoanForgeBundle::from_program(
            prog,
            &self.slot_prompts[slot],
            self.slot_presets[slot].clone(),
        )
        .map_err(|e| format!("Bundle error: {e}"))?;
        let bytes = bundle
            .to_json_bytes()
            .map_err(|e| format!("Serialize error: {e}"))?;
        String::from_utf8(bytes).map_err(|e| format!("UTF-8 error: {e}"))
    }
}

/// Shows the Vibe Forge prompt compiler & 8-slot A/B Test Bin window.
pub fn show_vibe_forge_window(
    ctx: &egui::Context,
    project: &mut Project,
    vf: &mut VibeForgeUiState,
) {
    if !vf.open {
        return;
    }
    let mut open = vf.open;
    egui::Window::new(
        RichText::new("Vibe Forge — #![no_std] AI DSP Compiler & 8-Slot A/B Bin")
            .color(Color32::WHITE)
            .strong(),
    )
    .id(Id::unique("moan_vibe_forge_window"))
    .open(&mut open)
    .default_size([720.0, 560.0])
    .resizable(true)
    .frame(
        egui::Frame::window(&ctx.global_style())
            .fill(PANEL)
            .stroke(Stroke::new(1.0, ACCENT_MUSE.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(8)),
    )
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Prompt:").color(TEXT_DIM));
            ui.add(
                egui::TextEdit::singleline(&mut vf.prompt)
                    .hint_text("e.g. warm wavefolded West Coast pluck / tape saturator")
                    .desired_width(420.0),
            );
            if ui.button("Compile to Slot").clicked() {
                vf.compile_into_active_slot();
            }
        });
        ui.add_space(6.0);

        // 8-Slot A/B Test Bin
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("8-Slot A/B Bin:").strong().color(ACCENT_MUSE));
            for slot in 0..TEST_BIN_SLOTS {
                let loaded = vf.slot_programs[slot].is_some();
                let label = if let Some(prog) = &vf.slot_programs[slot] {
                    let short: String = prog.name.chars().take(12).collect();
                    format!("{}: {short}", slot + 1)
                } else {
                    format!("{}: —", slot + 1)
                };
                if ui
                    .selectable_label(vf.active_slot == slot, RichText::new(label).size(11.0))
                    .clicked()
                {
                    vf.active_slot = slot;
                    vf.test_bin.select_slot(slot);
                    if loaded {
                        vf.prompt = vf.slot_prompts[slot].clone();
                    }
                }
            }
        });
        ui.separator();

        let slot = vf.active_slot.min(TEST_BIN_SLOTS - 1);
        if let Some(prog) = vf.slot_programs[slot].clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({:?} • {} ops • fuel {})",
                        prog.name,
                        prog.kind,
                        prog.ops.len(),
                        prog.fuel_limit
                    ))
                    .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if prog.kind == ForgeKind::Instrument {
                        if ui.button("Assign Instrument to Track").clicked() {
                            match vf.export_slot_bundle_json(slot) {
                                Ok(bundle_json) => {
                                    if let Some(t) = project.tracks.get_mut(project.selected_track) {
                                        if matches!(t.kind, TrackKind::Instrument | TrackKind::Audio) {
                                            t.vibe_forge = Some(VibeForgeTrackUse {
                                                prompt: vf.slot_prompts[slot].clone(),
                                                bundle_json,
                                                preset: 0,
                                                params: vf.slot_params[slot],
                                            });
                                            t.symp = None;
                                            t.modular = None;
                                            t.epiano = None;
                                            t.sampler = None;
                                            t.drums = None;
                                            t.soundfont = None;
                                            vf.last_status = Some(format!(
                                                "Assigned Vibe Forge \"{}\" (64 params) to Track {}",
                                                prog.name,
                                                project.selected_track + 1
                                            ));
                                        }
                                    }
                                }
                                Err(e) => vf.last_status = Some(e),
                            }
                        }
                    } else if ui.button("Insert FX on Track").clicked() {
                        match vf.export_slot_bundle_json(slot) {
                            Ok(bundle_json) => {
                                if let Some(t) = project.tracks.get_mut(project.selected_track) {
                                    if t.inserts.len() < prowave_engine::MAX_INSERTS {
                                        t.inserts.push(Insert::new_vibe_forge(
                                            &vf.slot_prompts[slot],
                                            &bundle_json,
                                            vf.slot_params[slot],
                                        ));
                                        vf.last_status = Some(format!(
                                            "Inserted Vibe Forge \"{}\" (64 params) onto Track {}",
                                            prog.name,
                                            project.selected_track + 1
                                        ));
                                    }
                                }
                            }
                            Err(e) => vf.last_status = Some(e),
                        }
                    }

                    if ui.button("Export .moanforge").clicked() {
                        match vf.export_slot_bundle_json(slot) {
                            Ok(json_str) => {
                                vf.bundle_preview = json_str;
                                vf.last_status =
                                    Some("Generated checksum-verified .moanforge bundle.".into());
                            }
                            Err(e) => vf.last_status = Some(e),
                        }
                    }
                });
            });

            // Closed-loop Refinement Controls
            ui.horizontal(|ui| {
                ui.label("Refine Target:");
                ui.selectable_value(&mut vf.refine_mode, ForgeRefineMode::Harmonics, "Harmonics");
                ui.selectable_value(&mut vf.refine_mode, ForgeRefineMode::Metrics, "Metrics");
                if vf.refine_mode == ForgeRefineMode::Harmonics {
                    ui.label("f0:");
                    ui.add(egui::DragValue::new(&mut vf.target_f0_hz).range(30.0..=2000.0).suffix(" Hz"));
                } else {
                    ui.label("Centroid:");
                    ui.add(egui::DragValue::new(&mut vf.target_centroid_hz).range(100.0..=10000.0).suffix(" Hz"));
                }
                if ui.button("Run Closed-Loop Refine").clicked() {
                    let mut p_mut = prog.clone();
                    let target = match vf.refine_mode {
                        ForgeRefineMode::Harmonics => RefinementTarget::Harmonics {
                            f0_hz: vf.target_f0_hz,
                            harmonic_amps: vec![1.0, 0.7, 0.45, 0.3],
                            sample_rate: 48_000,
                            midi_note: 45,
                            duration_secs: 0.25,
                        },
                        ForgeRefineMode::Metrics => RefinementTarget::Metrics {
                            target: TimbreMetrics {
                                spectral_centroid_hz: vf.target_centroid_hz,
                                spectral_flatness: 0.15,
                                spectral_flux: 0.1,
                                harmonicity_ratio: 0.8,
                                odd_even_harmonic_ratio: 1.0,
                                attack_time_ms: 8.0,
                                decay_time_ms: 140.0,
                                rms_dbfs: -18.0,
                                peak_dbfs: -3.0,
                                zero_crossing_rate: 0.05,
                            },
                            sample_rate: 48_000,
                            midi_note: 45,
                            duration_secs: 0.25,
                        },
                    };
                    let res = refine_params(&mut p_mut, &target, 12);
                    for (i, spec) in p_mut.param_meta.iter().enumerate().take(64) {
                        vf.slot_params[slot][i] = spec.normalize(spec.default);
                    }
                    let _ = vf.test_bin.load_slot(slot, p_mut.clone());
                    vf.slot_programs[slot] = Some(p_mut);
                    vf.last_status = Some(format!(
                        "Refined ({} iters): score {:.3} -> {:.3}",
                        res.iterations, res.initial_score, res.final_score
                    ));
                    vf.last_refine = Some(res);
                }
            });
            ui.add_space(6.0);

            // Full 64-Parameter Matrix
            egui::ScrollArea::vertical()
                .id_salt("vibe_forge_params_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    egui::Grid::new("vf_64_params_grid")
                        .num_columns(4)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            for idx in 0..64 {
                                let label = prog
                                    .param_meta
                                    .get(idx)
                                    .map(|s| s.name.as_str())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("Param");
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:02} {label}", idx + 1))
                                            .size(10.5)
                                            .color(TEXT_DIM),
                                    );
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut vf.slot_params[slot][idx])
                                                .range(0.0..=1.0)
                                                .speed(0.01),
                                        )
                                        .changed()
                                    {
                                        vf.test_bin.set_param(idx, vf.slot_params[slot][idx]);
                                    }
                                });
                                if idx % 4 == 3 {
                                    ui.end_row();
                                }
                            }
                        });
                });

            if !vf.bundle_preview.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(".moanforge Bundle JSON:").size(10.5).color(TEXT_DIM));
                egui::ScrollArea::vertical()
                    .id_salt("vf_bundle_preview_scroll")
                    .max_height(80.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut vf.bundle_preview)
                                .desired_width(f32::INFINITY)
                                .font(FontId::monospace(10.0)),
                        );
                    });
            }
        } else {
            ui.label(
                RichText::new("Slot is empty — enter a prompt above and click Compile to Slot.")
                    .color(TEXT_DIM),
            );
        }

        if let Some(status) = &vf.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(ACCENT_MUSE).size(11.0));
        }
    });
    vf.open = open;
}

// ============================================================================
// Mix Doctor Spectral & BS.1770-4 Loudness Drawer Window
// ============================================================================

/// Persistent UI state for the audio-aware Mix Doctor analyzer window.
pub struct MixDoctorUiState {
    pub open: bool,
    pub track_filter: Option<usize>,
    pub start_bar: f32,
    pub bars: f32,
    pub wav_path: PathBuf,
    pub report: Option<MixDoctorReport>,
    pub delta_report: Option<PrePostDeltaReport>,
    pub last_status: Option<String>,
}

impl Default for MixDoctorUiState {
    fn default() -> Self {
        Self {
            open: false,
            track_filter: None,
            start_bar: 0.0,
            bars: 2.0,
            wav_path: PathBuf::new(),
            report: None,
            delta_report: None,
            last_status: None,
        }
    }
}

/// Shows the Mix Doctor spectral balance, BS.1770-4 LUFS, True Peak & Pre/Post FX drawer.
pub fn show_mix_doctor_window(
    ctx: &egui::Context,
    project: &Project,
    md: &mut MixDoctorUiState,
) {
    if !md.open {
        return;
    }
    let mut open = md.open;
    let accent = Color32::from_rgb(0x34, 0xd3, 0x99);
    egui::Window::new(
        RichText::new("Mix Doctor — BS.1770-4 LUFS & 6-Band Spectral Analyzer")
            .color(Color32::WHITE)
            .strong(),
    )
    .id(Id::unique("moan_mix_doctor_window"))
    .open(&mut open)
    .default_size([560.0, 480.0])
    .resizable(true)
    .frame(
        egui::Frame::window(&ctx.global_style())
            .fill(PANEL)
            .stroke(Stroke::new(1.0, accent.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(8)),
    )
    .show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            let scope_label = match md.track_filter {
                None => "Master Bus".to_string(),
                Some(idx) => format!("Track {}", idx + 1),
            };
            egui::ComboBox::from_id_salt("mix_doctor_scope")
                .width(140.0)
                .selected_text(scope_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut md.track_filter, None, "Master Bus");
                    for (i, t) in project.tracks.iter().enumerate() {
                        ui.selectable_value(
                            &mut md.track_filter,
                            Some(i),
                            format!("{}: {}", i + 1, t.name),
                        );
                    }
                });

            ui.label("Bars:");
            ui.add(egui::DragValue::new(&mut md.bars).range(0.5..=16.0).speed(0.25));

            if ui.button("Analyze Mix").clicked() {
                let doc = crate::project_io::to_doc(project).0;
                let session = McpDawSession::new(doc);
                match session.render_audio(md.track_filter, md.start_bar, md.bars, true) {
                    Ok(rendered) => {
                        match analyze_audio(&rendered.left, &rendered.right, rendered.sample_rate) {
                            Ok(rep) => {
                                md.delta_report = None;
                                md.report = Some(rep);
                                md.last_status = Some("Analyzed offline session render.".into());
                            }
                            Err(e) => md.last_status = Some(format!("Analysis error: {e}")),
                        }
                    }
                    Err(e) => md.last_status = Some(format!("Render error: {e}")),
                }
            }

            if ui.button("Pre vs Post FX").clicked() {
                let doc = crate::project_io::to_doc(project).0;
                let session = McpDawSession::new(doc);
                match (
                    session.render_audio(md.track_filter, md.start_bar, md.bars, false),
                    session.render_audio(md.track_filter, md.start_bar, md.bars, true),
                ) {
                    (Ok(pre), Ok(post)) => {
                        match compare_pre_post_fx(
                            &pre.left,
                            &pre.right,
                            &post.left,
                            &post.right,
                            post.sample_rate,
                        ) {
                            Ok(delta) => {
                                md.report = Some(delta.post.clone());
                                md.delta_report = Some(delta);
                                md.last_status = Some("Computed Pre vs Post FX delta.".into());
                            }
                            Err(e) => md.last_status = Some(format!("Compare error: {e}")),
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        md.last_status = Some(format!("Render error: {e}"));
                    }
                }
            }

            if ui.button("Analyze WAV…").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("WAV", &["wav", "WAV"])
                    .pick_file()
                {
                    md.wav_path = path.clone();
                    match read_wav_file(&path)
                        .and_then(|(l, r, sr)| analyze_audio(&l, &r, sr))
                    {
                        Ok(rep) => {
                            md.delta_report = None;
                            md.report = Some(rep);
                            md.last_status = Some(format!("Analyzed {}", path.display()));
                        }
                        Err(e) => md.last_status = Some(format!("WAV error: {e}")),
                    }
                }
            }
        });
        ui.separator();

        if let Some(rep) = &md.report {
            egui::Grid::new("mix_doctor_metrics")
                .num_columns(4)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Integrated LUFS").color(TEXT_DIM));
                    ui.label(RichText::new(format!("{:.2} LUFS", rep.integrated_lufs)).strong());
                    ui.label(RichText::new("True Peak").color(TEXT_DIM));
                    ui.label(RichText::new(format!("{:.2} dBTP", rep.true_peak_dbtp)).strong());
                    ui.end_row();

                    ui.label(RichText::new("Crest Factor").color(TEXT_DIM));
                    ui.label(format!("{:.2} dB", rep.crest_factor_db));
                    ui.label(RichText::new("Stereo Phase").color(TEXT_DIM));
                    ui.label(format!("{:+.2} (M/S {:+.1} dB)", rep.stereo_correlation, rep.ms_ratio_db));
                    ui.end_row();

                    ui.label(RichText::new("Spectral Tilt").color(TEXT_DIM));
                    ui.label(format!("{:+.2} dB/oct", rep.spectral_bands.tilt_db_per_octave));
                    ui.label(RichText::new("Transients").color(TEXT_DIM));
                    ui.label(format!("{:.2} /s", rep.transients.onsets_per_sec));
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label(RichText::new("6-Band Spectral Balance").strong().color(accent));
            let bands = [
                ("Sub", rep.spectral_bands.sub_db),
                ("Bass", rep.spectral_bands.bass_db),
                ("Low-Mid", rep.spectral_bands.low_mid_db),
                ("High-Mid", rep.spectral_bands.high_mid_db),
                ("Presence", rep.spectral_bands.presence_db),
                ("Air", rep.spectral_bands.air_db),
            ];
            for (name, db) in bands {
                ui.horizontal(|ui| {
                    ui.set_min_width(480.0);
                    ui.label(RichText::new(format!("{name:<9}")).monospace().size(11.0));
                    let norm = ((db + 80.0) / 80.0).clamp(0.0, 1.0);
                    let (bar_r, _) = ui.allocate_exact_size(vec2(260.0, 10.0), Sense::hover());
                    ui.painter()
                        .rect_filled(bar_r, CornerRadius::same(2), Color32::from_rgb(0x16, 0x19, 0x20));
                    let fill = Rect::from_min_size(bar_r.min, vec2(bar_r.width() * norm, bar_r.height()));
                    ui.painter().rect_filled(fill, CornerRadius::same(2), accent);
                    ui.label(RichText::new(format!("{db:+.1} dB")).monospace().size(11.0));
                });
            }

            if let Some(delta) = &md.delta_report {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Pre vs Post FX: {:+.2} LUFS | {:+.2} dBTP | Crest {:+.2} dB",
                        delta.delta_lufs, delta.delta_dbtp, delta.delta_crest_db
                    ))
                    .color(ACCENT_RACK)
                    .size(11.5),
                );
            }

            ui.add_space(6.0);
            ui.label(RichText::new("Diagnostics").strong());
            for d in &rep.diagnostics {
                ui.label(RichText::new(format!("• {d}")).size(11.5));
            }
        } else {
            ui.label(
                RichText::new("Click 'Analyze Mix', 'Pre vs Post FX', or 'Analyze WAV…' to inspect loudness, phase, transients, and spectral balance.")
                    .color(TEXT_DIM),
            );
        }

        if let Some(status) = &md.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(accent).size(11.0));
        }
    });
    md.open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modular_rack_2d_fallback_renders_and_updates_project() {
        let mut project = Project::empty();
        let mut rack = ModularRackState::default();
        rack.open = true;
        rack.set_patch(FactoryPatch::WestCoastComplexFold, &mut project);
        assert!(project.modular_rack.is_some());
        assert!(!rack.graph.nodes.is_empty());

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(ui.ctx(), &mut project, &mut rack);
        });
        out.textures_delta.clear();
        assert!(rack.open);
    }

    #[test]
    fn vibe_forge_and_mix_doctor_windows_render_headlessly() {
        let mut project = Project::demo();
        let mut vf = VibeForgeUiState::default();
        vf.open = true;
        let mut md = MixDoctorUiState::default();
        md.open = true;

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            show_vibe_forge_window(ui.ctx(), &mut project, &mut vf);
            show_mix_doctor_window(ui.ctx(), &project, &mut md);
        });
        out.textures_delta.clear();
        assert!(vf.slot_programs[0].is_some());
    }

    #[test]
    fn zero_trademark_strings_in_modular_ui_source() {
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
        for meta in &CATALOG {
            let blob = format!("{} {}", meta.name, meta.description).to_lowercase();
            for term in forbidden {
                assert!(!blob.contains(term), "trademark '{term}' in catalog: {blob}");
            }
        }
        for patch in FactoryPatch::ALL {
            let lower = patch.name().to_lowercase();
            for term in forbidden {
                assert!(
                    !lower.contains(term),
                    "trademark '{term}' in patch: {lower}"
                );
            }
        }
    }

    #[test]
    fn midi_raw_to_bridge_1click_midi_learn_captures_cc_updates_graph_and_swap() {
        let mut project = Project::empty();
        let mut rack = ModularRackState::default();
        let (target_node, before_val) = rack
            .graph
            .nodes
            .iter()
            .find(|n| n.module.param_count() > 0)
            .map(|n| (n.id, n.module.get_param(0)))
            .expect("rack graph should have at least one parameterized module");
        let min_v = 0.0f32;
        let max_v = 100.0f32;

        rack.midi_learn_mode = true;
        rack.midi_bridge.arm_learn_range(target_node, 0, min_v, max_v);
        assert!(rack.midi_bridge.learn.is_armed());

        // Feed raw MIDI CC #74 (Brightness) at value 127 (max range); choose 0 if already at max.
        let cc_val = if (before_val - max_v).abs() < 1.0e-3 { 0 } else { 127 };
        let applied = rack.process_raw_midi(&[([0xb0, 74, cc_val], 3)], &mut project);
        assert!(applied >= 1);
        assert!(!rack.midi_bridge.learn.is_armed(), "learn should capture on first CC");
        assert_eq!(rack.midi_bridge.learn.mapping_count(), 1);

        let expected = if cc_val == 127 { max_v } else { min_v };
        let node_after = rack.graph.find_node(target_node).unwrap().module.get_param(0);
        assert!((node_after - expected).abs() < 1.0e-4);
        assert!(project.modular_rack.is_some());

        // Verify the swap has the updated graph ready for lock-free audio thread execution.
        let mut active = None;
        let _snap = rack.swap.process_with(&mut active, 64);
        let swap_val = active.unwrap().find_node(target_node).unwrap().module.get_param(0);
        assert!((swap_val - expected).abs() < 1.0e-4);
    }

    #[test]
    fn poll_osc_syncs_mutated_graph_to_compiled_patch_swap_and_project() {
        let mut project = Project::empty();
        let mut rack = ModularRackState::default();
        let (target_node, param_val) = {
            let n = rack
                .graph
                .nodes
                .iter()
                .find(|n| n.module.param_count() > 0)
                .expect("parameterized module");
            let cur = n.module.get_param(0);
            let next: f32 = if (cur - 42.5).abs() > 1.0 { 42.5 } else { 24.5 };
            (n.id, next)
        };

        let (bridge, ep) = OscBridge::bind_loopback(None).unwrap();
        let recv_addr = bridge.local_addr().unwrap();
        let (client, _client_ep) = OscBridge::bind_loopback(Some(recv_addr)).unwrap();
        client
            .send_packet(
                recv_addr,
                &moan_modular_bridge::osc::OscPacket::Message(
                    moan_modular_bridge::osc::OscMessage {
                        address: format!("/moan/rack/node/{target_node}/param/0"),
                        args: vec![moan_modular_bridge::osc::OscArg::Float(param_val)],
                    },
                ),
            )
            .unwrap();

        rack.osc_bridge = Some(bridge);
        rack.osc_endpoint = Some(ep);

        let mut changed = false;
        for _ in 0..100 {
            if rack.poll_osc_and_sync(&mut project) {
                changed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(changed, "OSC packet should report mutation");

        let graph_val = rack.graph.find_node(target_node).unwrap().module.get_param(0);
        assert!((graph_val - param_val).abs() < 1.0e-4);
        assert!(project.modular_rack.is_some());

        let mut active = None;
        let _snap = rack.swap.process_with(&mut active, 64);
        let swap_val = active.unwrap().find_node(target_node).unwrap().module.get_param(0);
        assert!((swap_val - param_val).abs() < 1.0e-4);
    }
}
