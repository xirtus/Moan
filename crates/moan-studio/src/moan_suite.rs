//! Moan Studio Power Suite: Muse AI Studio (`moan-gen`), Ariel Formant Vocal Synth (`moan-core`),
//! and EuropaRack Modular Patchbay (`moan-modular`).
//!
//! Zero-cost baseline: none of these panels allocate audio buffers or touch the network until
//! the user explicitly opens them and triggers generation/rendering.

use crate::import;
use crate::model::Project;
use crate::theme::{ACCENT_ARIEL, ACCENT_MUSE, ACCENT_RACK, GRID_BG, PANEL, PANEL_RAISED, TEXT_DIM};
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use moan_core::vocal::{self, VoiceParams};
use moan_core::{Frame, RATE};
use moan_gen::{
    encode_wav_16bit, parse_studio_chat, MuseJobRequest, MuseMode, RamTier, StemRole, Tier0Engine,
};
use moan_modular::{FactoryPatch, PatchGraph};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MuseTab {
    CreateSong,
    Stems,
    StudioChat,
    Bridge,
}

pub struct MuseState {
    pub open: bool,
    pub tab: MuseTab,
    pub tier: RamTier,
    pub prompt: String,
    pub lyrics: String,
    pub key_scale: String,
    pub bars: u32,
    pub chat_input: String,
    pub chat_log: Vec<String>,
    pub bridge_url: String,
    pub last_status: Option<String>,
    pub nonce_counter: u64,
}

impl Default for MuseState {
    fn default() -> Self {
        Self {
            open: false,
            tab: MuseTab::CreateSong,
            tier: RamTier::Tier0Featherweight,
            prompt: "dark noir synthwave, punchy analog bass, shimmering pads, crisp drums".into(),
            lyrics: "[00:00.00] Midnight neon glow\n[00:04.00] Moan Studio in flow".into(),
            key_scale: "C minor".into(),
            bars: 8,
            chat_input: String::new(),
            chat_log: vec![
                "Muse Studio ready (Tier 0 pure-Rust zero-RAM engine active).".into(),
                "Try: \"create a 124 bpm dark techno track\" or \"extract stems\".".into(),
            ],
            bridge_url: "http://127.0.0.1:8080".into(),
            last_status: None,
            nonce_counter: 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArielPreset {
    Soprano,
    Alto,
    Tenor,
    Bass,
    NoirChoir,
    Whisper,
}

impl ArielPreset {
    const ALL: [Self; 6] = [
        Self::Soprano,
        Self::Alto,
        Self::Tenor,
        Self::Bass,
        Self::NoirChoir,
        Self::Whisper,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Soprano => "Soprano",
            Self::Alto => "Alto",
            Self::Tenor => "Tenor",
            Self::Bass => "Bass",
            Self::NoirChoir => "Noir Choir",
            Self::Whisper => "Whisper",
        }
    }

    fn apply(self, p: &mut VoiceParams) {
        match self {
            Self::Soprano => {
                p.f0 = 330.0;
                p.formant_scale = 1.24;
                p.vibrato_depth = 6.0;
                p.vibrato_rate = 5.6;
                p.aspiration = 0.08;
                p.effort = 0.6;
                p.tilt = 0.1;
            }
            Self::Alto => {
                p.f0 = 246.9;
                p.formant_scale = 1.12;
                p.vibrato_depth = 4.5;
                p.vibrato_rate = 5.2;
                p.aspiration = 0.06;
                p.effort = 0.55;
                p.tilt = 0.0;
            }
            Self::Tenor => {
                p.f0 = 164.8;
                p.formant_scale = 0.98;
                p.vibrato_depth = 4.0;
                p.vibrato_rate = 5.0;
                p.aspiration = 0.05;
                p.effort = 0.6;
                p.tilt = -0.05;
            }
            Self::Bass => {
                p.f0 = 98.0;
                p.formant_scale = 0.84;
                p.vibrato_depth = 2.5;
                p.vibrato_rate = 4.4;
                p.aspiration = 0.04;
                p.effort = 0.7;
                p.tilt = -0.2;
            }
            Self::NoirChoir => {
                p.f0 = 220.0;
                p.formant_scale = 1.08;
                p.vibrato_depth = 8.5;
                p.vibrato_rate = 4.8;
                p.aspiration = 0.22;
                p.effort = 0.45;
                p.tilt = -0.15;
            }
            Self::Whisper => {
                p.f0 = 180.0;
                p.formant_scale = 1.05;
                p.vibrato_depth = 0.0;
                p.vibrato_rate = 5.0;
                p.aspiration = 0.85;
                p.effort = 0.15;
                p.tilt = 0.35;
            }
        }
    }
}

pub struct ArielState {
    pub open: bool,
    pub preset: ArielPreset,
    pub lyrics: String,
    pub params: VoiceParams,
    pub last_status: Option<String>,
    pub render_count: u64,
}

impl Default for ArielState {
    fn default() -> Self {
        let mut params = VoiceParams::default();
        ArielPreset::NoirChoir.apply(&mut params);
        Self {
            open: false,
            preset: ArielPreset::NoirChoir,
            lyrics: "midnight neon dreams in moan studio".into(),
            params,
            last_status: None,
            render_count: 0,
        }
    }
}

pub struct EuropaRackState {
    pub open: bool,
    pub patch_kind: FactoryPatch,
    pub graph: PatchGraph,
    pub dark_room: bool,
    pub bars: u32,
    pub root_midi: u8,
    pub last_status: Option<String>,
    pub render_count: u64,
}

impl Default for EuropaRackState {
    fn default() -> Self {
        let patch_kind = FactoryPatch::EuclideanAcidBassline;
        let graph = patch_kind.build().unwrap_or_else(|_| PatchGraph::new());
        Self {
            open: false,
            patch_kind,
            graph,
            dark_room: true,
            bars: 4,
            root_midi: 48, // C3
            last_status: None,
            render_count: 0,
        }
    }
}

#[derive(Default)]
pub struct MoanSuite {
    pub muse: MuseState,
    pub ariel: ArielState,
    pub rack: EuropaRackState,
    pub symp: crate::symp_ui::SympRackState,
}

fn temp_wav_path(prefix: &str, id: u64) -> PathBuf {
    let dir = std::env::temp_dir().join("moan-studio-renders");
    let _ = std::fs::create_dir_all(&dir);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    dir.join(format!("{prefix}_{ts}_{id}.wav"))
}

fn push_frames_to_track(
    project: &mut Project,
    ctx: &egui::Context,
    frames: &[Frame],
    track_name: &str,
    track_color: Color32,
    file_prefix: &str,
    id: u64,
) -> Result<String, String> {
    if frames.is_empty() {
        return Err("Generated buffer was empty".into());
    }
    let wav_bytes = encode_wav_16bit(frames).map_err(|e| format!("WAV encode failed: {e:?}"))?;
    let path = temp_wav_path(file_prefix, id);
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
    Ok(format!("Added \"{track_name}\" ({secs:.1}s, 48 kHz stereo) to timeline"))
}

fn make_nonce(counter: &mut u64) -> [u8; 16] {
    *counter = counter.wrapping_add(1);
    let mut n = [0u8; 16];
    let c = counter.to_le_bytes();
    n[0..8].copy_from_slice(&c);
    n[8..16].copy_from_slice(&0x4D4F_414E_5354_5544u64.to_le_bytes());
    n
}

fn bars_to_frames(bars: u32, bpm: f32) -> usize {
    let beats = bars as f64 * 4.0;
    let secs = beats * 60.0 / (bpm.max(40.0) as f64);
    ((secs * RATE as f64) as usize).clamp(RATE as usize, (RATE as usize) * 60)
}

pub fn show_windows(ctx: &egui::Context, project: &mut Project, suite: &mut MoanSuite) {
    show_muse_window(ctx, project, &mut suite.muse);
    show_ariel_window(ctx, project, &mut suite.ariel);
    show_rack_window(ctx, project, &mut suite.rack);
    crate::symp_ui::show_symp_window(ctx, &mut suite.symp, project);
}

fn show_muse_window(ctx: &egui::Context, project: &mut Project, muse: &mut MuseState) {
    if !muse.open {
        return;
    }
    let mut open = muse.open;
    egui::Window::new(RichText::new("✦ Muse AI Studio").color(Color32::WHITE).strong())
        .id(egui::Id::unique("moan_muse_studio"))
        .open(&mut open)
        .default_size([480.0, 420.0])
        .resizable(true)
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(PANEL)
                .stroke(Stroke::new(1.0, ACCENT_MUSE.linear_multiply(0.75)))
                .corner_radius(CornerRadius::same(8)),
        )
        .show(ctx, |ui| {
            // Header bar with tier badge & tabs
            ui.horizontal(|ui| {
                ui.selectable_value(&mut muse.tab, MuseTab::CreateSong, "Create Song");
                ui.selectable_value(&mut muse.tab, MuseTab::Stems, "6-Stem Split");
                ui.selectable_value(&mut muse.tab, MuseTab::StudioChat, "Studio Chat");
                ui.selectable_value(&mut muse.tab, MuseTab::Bridge, "Tier & Bridge");
            });
            ui.separator();

            match muse.tab {
                MuseTab::CreateSong => {
                    ui.label(RichText::new("Style / Prompt").color(TEXT_DIM).size(11.5));
                    ui.add(
                        egui::TextEdit::multiline(&mut muse.prompt)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("Lyrics / LRC Guide").color(TEXT_DIM).size(11.5));
                    ui.add(
                        egui::TextEdit::multiline(&mut muse.lyrics)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Key:");
                        ui.add(egui::TextEdit::singleline(&mut muse.key_scale).desired_width(90.0));
                        ui.label("Length:");
                        ui.add(egui::DragValue::new(&mut muse.bars).range(2..=32).suffix(" bars"));
                        ui.label(
                            RichText::new(format!("Sync: {:.1} BPM", project.tempo))
                                .color(ACCENT_MUSE),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let gen_btn = egui::Button::new(
                            RichText::new("✦ Generate to Timeline")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(ACCENT_MUSE);
                        if ui.add(gen_btn).clicked() {
                            let frames = bars_to_frames(muse.bars, project.tempo);
                            let nonce = make_nonce(&mut muse.nonce_counter);
                            let req = MuseJobRequest {
                                nonce,
                                mode: MuseMode::CreateSong {
                                    prompt: muse.prompt.clone(),
                                    lyrics: muse.lyrics.clone(),
                                    vocal_language: "en".into(),
                                    bpm: project.tempo.round() as u16,
                                    key_scale: muse.key_scale.clone(),
                                    time_sig: [4, 4],
                                    duration_frames: frames,
                                    thinking_cot: false,
                                    batch_count: 1,
                                },
                                reference_pcm: None,
                                midi_pattern: None,
                                target_tier: muse.tier,
                                created_at_ms: 0,
                            };
                            let engine = Tier0Engine::new();
                            match engine.execute(&req) {
                                Ok(res) => {
                                    let title = format!("Muse: {}", muse.key_scale);
                                    muse.last_status = Some(
                                        match push_frames_to_track(
                                            project,
                                            ctx,
                                            &res.frames,
                                            &title,
                                            ACCENT_MUSE,
                                            "muse_song",
                                            muse.nonce_counter,
                                        ) {
                                            Ok(msg) => msg,
                                            Err(e) => e,
                                        },
                                    );
                                }
                                Err(e) => {
                                    muse.last_status = Some(format!("Muse error: {e:?}"));
                                }
                            }
                        }

                        if ui.button("Generate + 6 Stems").clicked() {
                            let frames = bars_to_frames(muse.bars, project.tempo);
                            let nonce = make_nonce(&mut muse.nonce_counter);
                            let req = MuseJobRequest {
                                nonce,
                                mode: MuseMode::CreateSong {
                                    prompt: muse.prompt.clone(),
                                    lyrics: muse.lyrics.clone(),
                                    vocal_language: "en".into(),
                                    bpm: project.tempo.round() as u16,
                                    key_scale: muse.key_scale.clone(),
                                    time_sig: [4, 4],
                                    duration_frames: frames,
                                    thinking_cot: false,
                                    batch_count: 1,
                                },
                                reference_pcm: None,
                                midi_pattern: None,
                                target_tier: muse.tier,
                                created_at_ms: 0,
                            };
                            let engine = Tier0Engine::new();
                            if let Ok(song) = engine.execute(&req) {
                                let stem_req = MuseJobRequest {
                                    nonce: make_nonce(&mut muse.nonce_counter),
                                    mode: MuseMode::ExtractStems,
                                    reference_pcm: Some(song.frames),
                                    midi_pattern: None,
                                    target_tier: muse.tier,
                                    created_at_ms: 0,
                                };
                                match engine.execute(&stem_req) {
                                    Ok(res) => {
                                        let mut added = 0usize;
                                        for (role, audio) in &res.stems {
                                            let (name, col) = stem_style(*role);
                                            if push_frames_to_track(
                                                project,
                                                ctx,
                                                audio,
                                                name,
                                                col,
                                                "muse_stem",
                                                muse.nonce_counter + added as u64,
                                            )
                                            .is_ok()
                                            {
                                                added += 1;
                                            }
                                        }
                                        muse.last_status = Some(format!(
                                            "Generated & split {added} stems onto timeline"
                                        ));
                                    }
                                    Err(e) => {
                                        muse.last_status = Some(format!("Stem error: {e:?}"));
                                    }
                                }
                            }
                        }
                    });
                }

                MuseTab::Stems => {
                    ui.label(
                        "Split generated or layered audio into 6 discrete tracks: Vocals, Drums, Bass, Chords, FX, and Other.",
                    );
                    ui.add_space(6.0);
                    let roles = [
                        (StemRole::Drums, "Add Drums Layer"),
                        (StemRole::Bass, "Add Bass Layer"),
                        (StemRole::Chords, "Add Chords Layer"),
                        (StemRole::Vocals, "Add Vocal Formant Layer"),
                        (StemRole::Fx, "Add FX Layer"),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        for (role, label) in roles {
                            if ui.button(label).clicked() {
                                let frames = bars_to_frames(muse.bars, project.tempo);
                                let seed = vec![[0i16; 2]; frames];
                                let req = MuseJobRequest {
                                    nonce: make_nonce(&mut muse.nonce_counter),
                                    mode: MuseMode::AddLayer { role },
                                    reference_pcm: Some(std::sync::Arc::new(seed)),
                                    midi_pattern: None,
                                    target_tier: muse.tier,
                                    created_at_ms: 0,
                                };
                                let engine = Tier0Engine::new();
                                match engine.execute(&req) {
                                    Ok(res) => {
                                        let (name, col) = stem_style(role);
                                        muse.last_status = Some(
                                            match push_frames_to_track(
                                                project,
                                                ctx,
                                                &res.frames,
                                                name,
                                                col,
                                                "muse_layer",
                                                muse.nonce_counter,
                                            ) {
                                                Ok(msg) => msg,
                                                Err(e) => e,
                                            },
                                        );
                                    }
                                    Err(e) => {
                                        muse.last_status = Some(format!("Layer error: {e:?}"));
                                    }
                                }
                            }
                        }
                    });
                }

                MuseTab::StudioChat => {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for line in &muse.chat_log {
                                ui.label(RichText::new(line).size(12.0));
                            }
                        });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut muse.chat_input)
                                .hint_text("e.g. create a 128 bpm synthwave groove...")
                                .desired_width(ui.available_width() - 68.0),
                        );
                        let send = ui.button("Send").clicked()
                            || (resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if send && !muse.chat_input.trim().is_empty() {
                            let cmd_text = muse.chat_input.trim().to_string();
                            muse.chat_log.push(format!("> {cmd_text}"));
                            let parsed = parse_studio_chat(&cmd_text, false, false);
                            muse.chat_log.push(format!("Muse parsed: {parsed:?}"));
                            muse.prompt = cmd_text;
                            muse.chat_input.clear();
                        }
                    });
                }

                MuseTab::Bridge => {
                    ui.label(RichText::new("Hardware Execution Tier").strong());
                    ui.radio_value(
                        &mut muse.tier,
                        RamTier::Tier0Featherweight,
                        "Tier 0: Featherweight (0 MB RAM, Pure Rust DSP — Instant)",
                    );
                    ui.radio_value(
                        &mut muse.tier,
                        RamTier::Tier1RemoteBridge,
                        "Tier 1: Remote Bridge (ACE-Step / Suno Studio Bridge HTTP)",
                    );
                    ui.radio_value(
                        &mut muse.tier,
                        RamTier::Tier2LocalTurboLite,
                        "Tier 2: Local Turbo Lite (~2.4 GB GGUF, 6–20 GB RAM)",
                    );
                    ui.radio_value(
                        &mut muse.tier,
                        RamTier::Tier3LocalStudioXl,
                        "Tier 3: Local Studio XL (~7.7 GB GGUF, >= 20 GB RAM)",
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Bridge Endpoint:");
                        ui.text_edit_singleline(&mut muse.bridge_url);
                    });
                    ui.label(
                        RichText::new("Run scripts/start_moan_ace_bridge.sh for local ACE-Step 1.5 hosting.")
                            .color(TEXT_DIM)
                            .size(11.0),
                    );
                }
            }

            if let Some(status) = &muse.last_status {
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(status).color(ACCENT_MUSE).size(11.5));
            }
        });
    muse.open = open;
}

fn stem_style(role: StemRole) -> (&'static str, Color32) {
    match role {
        StemRole::Vocals => ("Muse Vocals", ACCENT_ARIEL),
        StemRole::Drums => ("Muse Drums", Color32::from_rgb(0xe8, 0x5d, 0x4a)),
        StemRole::Bass => ("Muse Bass", Color32::from_rgb(0x3b, 0x82, 0xf6)),
        StemRole::Chords => ("Muse Chords", ACCENT_MUSE),
        StemRole::Fx => ("Muse FX", ACCENT_RACK),
        StemRole::Other => ("Muse Other", Color32::from_rgb(0x6c, 0xd0, 0x5a)),
    }
}

fn show_ariel_window(ctx: &egui::Context, project: &mut Project, ariel: &mut ArielState) {
    if !ariel.open {
        return;
    }
    let mut open = ariel.open;
    egui::Window::new(
        RichText::new("◉ Ariel Formant Vocal Synth")
            .color(Color32::WHITE)
            .strong(),
    )
    .id(egui::Id::unique("moan_ariel_vocal"))
    .open(&mut open)
    .default_size([430.0, 380.0])
    .resizable(true)
    .frame(
        egui::Frame::window(&ctx.global_style())
            .fill(PANEL)
            .stroke(Stroke::new(1.0, ACCENT_ARIEL.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(8)),
    )
    .show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Voice:").color(TEXT_DIM));
            for preset in ArielPreset::ALL {
                if ui
                    .selectable_label(ariel.preset == preset, preset.name())
                    .clicked()
                {
                    ariel.preset = preset;
                    preset.apply(&mut ariel.params);
                }
            }
        });
        ui.separator();
        ui.label(
            RichText::new("Lyrics / Ariel Directive DSL")
                .color(TEXT_DIM)
                .size(11.5),
        );
        ui.add(
            egui::TextEdit::multiline(&mut ariel.lyrics)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);

        egui::Grid::new("ariel_params_grid")
            .num_columns(2)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                ui.label("Pitch (f0 Hz)");
                ui.add(egui::Slider::new(&mut ariel.params.f0, 65.0..=660.0).suffix(" Hz"));
                ui.end_row();

                ui.label("Phoneme Rate");
                ui.add(egui::Slider::new(&mut ariel.params.rate_ms, 50.0..=260.0).suffix(" ms"));
                ui.end_row();

                ui.label("Formant Scale");
                ui.add(egui::Slider::new(&mut ariel.params.formant_scale, 0.70..=1.50));
                ui.end_row();

                ui.label("Vibrato Depth");
                ui.add(egui::Slider::new(&mut ariel.params.vibrato_depth, 0.0..=15.0).suffix(" Hz"));
                ui.end_row();

                ui.label("Breathiness");
                ui.add(egui::Slider::new(&mut ariel.params.aspiration, 0.0..=1.0));
                ui.end_row();

                ui.label("Vocal Effort");
                ui.add(egui::Slider::new(&mut ariel.params.effort, 0.0..=1.0));
                ui.end_row();

                ui.label("Spectral Tilt");
                ui.add(egui::Slider::new(&mut ariel.params.tilt, -0.9..=0.9));
                ui.end_row();
            });

        ui.add_space(8.0);
        let btn = egui::Button::new(
            RichText::new("◉ Render Vocal to Timeline")
                .color(Color32::from_rgb(0x0c, 0x16, 0x16))
                .strong(),
        )
        .fill(ACCENT_ARIEL);
        if ui.add(btn).clicked() {
            ariel.render_count += 1;
            match vocal::synthesize(&ariel.lyrics, &ariel.params) {
                Ok((frames, _spans)) => {
                    let name = format!("Ariel ({})", ariel.preset.name());
                    ariel.last_status = Some(
                        match push_frames_to_track(
                            project,
                            ctx,
                            &frames,
                            &name,
                            ACCENT_ARIEL,
                            "ariel_vocal",
                            ariel.render_count,
                        ) {
                            Ok(msg) => msg,
                            Err(e) => e,
                        },
                    );
                }
                Err(e) => {
                    ariel.last_status = Some(format!("Ariel synth error: {e:?}"));
                }
            }
        }

        if let Some(status) = &ariel.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(ACCENT_ARIEL).size(11.5));
        }
    });
    ariel.open = open;
}

fn show_rack_window(ctx: &egui::Context, project: &mut Project, rack: &mut EuropaRackState) {
    if !rack.open {
        return;
    }
    let mut open = rack.open;
    let bg = if rack.dark_room {
        Color32::from_rgb(0x11, 0x11, 0x15)
    } else {
        PANEL
    };
    egui::Window::new(
        RichText::new("⚡ EuropaRack Modular Patchbay")
            .color(Color32::WHITE)
            .strong(),
    )
    .id(egui::Id::unique("moan_europarack"))
    .open(&mut open)
    .default_size([560.0, 400.0])
    .resizable(true)
    .frame(
        egui::Frame::window(&ctx.global_style())
            .fill(bg)
            .stroke(Stroke::new(1.0, ACCENT_RACK.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(8)),
    )
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Factory Patch")
                .selected_text(rack.patch_kind.name())
                .show_ui(ui, |ui| {
                    for p in FactoryPatch::ALL {
                        if ui.selectable_label(rack.patch_kind == p, p.name()).clicked() {
                            rack.patch_kind = p;
                            if let Ok(g) = p.build() {
                                rack.graph = g;
                                rack.last_status = Some(format!("Loaded patch: {}", p.name()));
                            }
                        }
                    }
                });
            ui.checkbox(&mut rack.dark_room, "Dark Room");
        });
        ui.separator();

        // Render interactive rack module cards horizontally
        egui::ScrollArea::horizontal()
            .max_height(210.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for node in &mut rack.graph.nodes {
                        egui::Frame::new()
                            .fill(if rack.dark_room { GRID_BG } else { PANEL_RAISED })
                            .stroke(Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x3e)))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.set_min_width(128.0);
                                ui.set_min_height(175.0);
                                ui.label(
                                    RichText::new(format!("{:?}", node.kind))
                                        .color(ACCENT_RACK)
                                        .strong()
                                        .size(12.0),
                                );
                                ui.label(
                                    RichText::new(format!("Node #{}", node.id))
                                        .color(TEXT_DIM)
                                        .size(10.0),
                                );
                                ui.separator();
                                let pcount = node.module.param_count();
                                for idx in 0..pcount.min(4) {
                                    let mut val = node.module.get_param(idx);
                                    let max_v = if val.abs() > 10.0 {
                                        (val.abs() * 2.0).max(2000.0)
                                    } else {
                                        (val.abs() * 2.0).max(1.0)
                                    };
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("P{idx}"))
                                                .color(TEXT_DIM)
                                                .size(10.5),
                                        );
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut val)
                                                    .range(0.0..=max_v)
                                                    .speed((max_v * 0.005).max(0.01)),
                                            )
                                            .changed()
                                        {
                                            node.module.set_param(idx, val);
                                        }
                                    });
                                }
                            });
                    }
                });
            });

        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "Active Graph: {} modules • {} patch cables • 64-frame polyphonic scheduler",
                rack.graph.nodes.len(),
                rack.graph.cables.len()
            ))
            .color(TEXT_DIM)
            .size(11.0),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Bars:");
            ui.add(egui::DragValue::new(&mut rack.bars).range(1..=16));
            ui.label("Root MIDI:");
            ui.add(egui::DragValue::new(&mut rack.root_midi).range(24..=84));
            let btn = egui::Button::new(
                RichText::new("⚡ Render Patch to Timeline")
                    .color(Color32::from_rgb(0x18, 0x10, 0x04))
                    .strong(),
            )
            .fill(ACCENT_RACK);
            if ui.add(btn).clicked() {
                rack.render_count += 1;
                let total_frames = bars_to_frames(rack.bars, project.tempo);
                let step_frames = (total_frames / (rack.bars as usize * 4).max(1)).max(4800);
                // Build a musical arpeggio trigger pattern in the selected root key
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
                            match push_frames_to_track(
                                project,
                                ctx,
                                &frames,
                                &name,
                                ACCENT_RACK,
                                "europarack",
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
        });

        if let Some(status) = &rack.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(ACCENT_RACK).size(11.5));
        }
    });
    rack.open = open;
}

/// Compact Logic Noir studio pills rendered in the Control Bar (`SYMP`, `Muse`, `Ariel`, `Rack`).
pub fn control_bar_pills(ui: &mut Ui, right_x: f32, cy: f32, suite: &mut MoanSuite) {
    let pills: [(&str, Color32, bool); 4] = [
        ("SYMP", crate::symp_ui::ACCENT_SYMP, suite.symp.open),
        ("Muse", ACCENT_MUSE, suite.muse.open),
        ("Ariel", ACCENT_ARIEL, suite.ariel.open),
        ("Rack", ACCENT_RACK, suite.rack.open),
    ];
    let g = ui.painter();
    let pill_w = 44.0;
    let pill_h = 22.0;
    let gap = 5.0;
    let total_w = pills.len() as f32 * pill_w + (pills.len() as f32 - 1.0) * gap;
    let start_x = right_x - total_w;

    for (i, (label, accent, active)) in pills.iter().enumerate() {
        let x = start_x + i as f32 * (pill_w + gap);
        let rect = egui::Rect::from_center_size(
            egui::pos2(x + pill_w * 0.5, cy),
            egui::vec2(pill_w, pill_h),
        );
        let resp = ui.interact(
            rect,
            egui::Id::unique(("moan_suite_pill", *label)),
            egui::Sense::click(),
        );
        let bg = if *active {
            *accent
        } else if resp.hovered() {
            Color32::from_rgb(0x36, 0x36, 0x3e)
        } else {
            Color32::from_rgb(0x28, 0x28, 0x2e)
        };
        let border = if *active {
            *accent
        } else {
            accent.linear_multiply(0.55)
        };
        let fg = if *active {
            Color32::from_rgb(0x0f, 0x0f, 0x12)
        } else {
            Color32::from_rgb(0xe4, 0xe4, 0xec)
        };
        g.rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        g.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            egui::FontId::proportional(11.0),
            fg,
        );
        if resp.clicked() {
            match i {
                0 => suite.symp.open = !suite.symp.open,
                1 => suite.muse.open = !suite.muse.open,
                2 => suite.ariel.open = !suite.ariel.open,
                _ => suite.rack.open = !suite.rack.open,
            }
        }
        resp.on_hover_text(match i {
            0 => "Project SYMP — 55 pure-Rust instruments + 11 studio FX with Liquid Glass hardware faceplates",
            1 => "Muse AI Studio — prompt-to-track, 6-stem split, Studio Chat",
            2 => "Ariel — native parallel-formant vocal & singing synth",
            _ => "EuropaRack — 19-module polyphonic Eurorack patchbay",
        });
    }
}
