//! Project SYMP Studio Rack & Liquid Glass / SexOS Photoreal Hardware Faceplate UI.
//!
//! Connects all 66 Project SYMP pure-Rust plugins (55 Instruments + 11 Studio FX, 1,255+ presets,
//! and 49 declarative `FaceplateTheme` hardware skins) directly into Moan Studio's timeline and
//! real-time audio engine (`prowave-engine::SfPlayer::instrument`).

use crate::import;
use crate::model::{Project, SympTrackUse, TrackKind};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui,
};
use moan_symp::{
    self, ChassisMaterial, DisplayWidget, FaceplateTheme, KnobStyle, ParamSpec, SympEvent,
    SympEventKind, SympKind, SympPluginEntry, CATALOG,
};
use std::f32::consts::TAU;

/// Curated accent colour for the Project SYMP pill in Moan Studio's Control Bar.
pub const ACCENT_SYMP: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);

const CATEGORIES: &[&str] = &[
    "All",
    "Acoustic",
    "Physical",
    "Analog",
    "Synth",
    "FM",
    "Keys",
    "Drums",
    "Granular",
    "Retro",
    "Cinema",
    "Bass",
    "World",
    "Modular",
    "Studio FX",
];

#[inline]
fn c32(rgba: moan_symp::ui_skin::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(rgba.r, rgba.g, rgba.b, rgba.a)
}

#[inline]
fn faceplate_for(id: &str) -> &'static FaceplateTheme {
    moan_symp::lookup_faceplate(id).unwrap_or(&moan_symp::SYMP_FACEPLATE_CATALOG[0])
}

/// Persistent UI state for the floating Project SYMP Studio Rack window.
pub struct SympRackState {
    pub open: bool,
    pub search: String,
    pub category: &'static str,
    pub selected_id: &'static str,
    pub preset_index: usize,
    pub preset_count: usize,
    pub preset_names: Vec<String>,
    pub param_specs: &'static [ParamSpec],
    pub param_values: Vec<f32>,
    pub last_status: Option<String>,
    pub render_count: usize,
    loaded_id: &'static str,
}

impl Default for SympRackState {
    fn default() -> Self {
        let mut s = Self {
            open: false,
            search: String::new(),
            category: "All",
            selected_id: "org.symp.horizon",
            preset_index: 0,
            preset_count: 0,
            preset_names: Vec::new(),
            param_specs: &[],
            param_values: Vec::new(),
            last_status: None,
            render_count: 0,
            loaded_id: "",
        };
        s.ensure_loaded();
        s
    }
}

impl SympRackState {
    /// Ensures `preset_names`, `param_specs`, and `param_values` match `selected_id`.
    pub fn ensure_loaded(&mut self) {
        if self.loaded_id == self.selected_id {
            return;
        }
        self.loaded_id = self.selected_id;
        self.preset_index = 0;
        self.preset_names.clear();
        self.param_values.clear();
        self.param_specs = &[];
        self.preset_count = 0;

        if let Some(inst) = moan_symp::instantiate_instrument(self.selected_id, 48_000.0) {
            let specs = inst.param_specs();
            self.param_specs = specs;
            self.param_values = specs.iter().map(|p| inst.get_param(p.id)).collect();
            self.preset_count = inst.preset_count();
            self.preset_names = (0..self.preset_count)
                .map(|i| inst.preset_meta(i).name.to_string())
                .collect();
        } else if let Some(fx) = moan_symp::instantiate_effect(self.selected_id, 48_000.0) {
            let specs = fx.param_specs();
            self.param_specs = specs;
            self.param_values = specs.iter().map(|p| fx.get_param(p.id)).collect();
            self.preset_count = fx.preset_count();
            self.preset_names = (0..self.preset_count)
                .map(|i| fx.preset_meta(i).name.to_string())
                .collect();
        }
    }

    /// Loads factory preset `idx` into the inspector state and returns the updated parameter list.
    fn apply_preset(&mut self, idx: usize) {
        if self.preset_count == 0 {
            return;
        }
        let clamped = idx.min(self.preset_count - 1);
        self.preset_index = clamped;
        if let Some(mut inst) = moan_symp::instantiate_instrument(self.selected_id, 48_000.0) {
            inst.load_preset(clamped);
            self.param_values = inst
                .param_specs()
                .iter()
                .map(|p| inst.get_param(p.id))
                .collect();
        } else if let Some(mut fx) = moan_symp::instantiate_effect(self.selected_id, 48_000.0) {
            fx.load_preset(clamped);
            self.param_values = fx
                .param_specs()
                .iter()
                .map(|p| fx.get_param(p.id))
                .collect();
        }
    }

    /// Syncs the rack's current preset/params onto the selected track if that track uses this SYMP ID.
    fn sync_to_selected_track(&self, project: &mut Project) {
        if let Some(track) = project.tracks.get_mut(project.selected_track) {
            if let Some(symp) = track.symp.as_mut() {
                if symp.id == self.selected_id {
                    symp.preset = self.preset_index;
                    symp.params = self.param_values.clone();
                }
            }
        }
    }

    /// Assigns the currently selected SYMP instrument to the active MIDI/instrument track.
    fn assign_to_selected_track(&mut self, project: &mut Project) {
        let Some(entry) = moan_symp::find_entry(self.selected_id) else {
            return;
        };
        if entry.kind != SympKind::Instrument {
            self.last_status = Some(format!(
                "{} is a Studio FX processor — use it on a Mixer Audio FX slot.",
                entry.name
            ));
            return;
        }
        if let Some(track) = project.tracks.get_mut(project.selected_track) {
            if track.kind == TrackKind::Instrument || track.kind == TrackKind::Audio {
                track.symp = Some(SympTrackUse {
                    id: entry.id.to_string(),
                    preset: self.preset_index,
                    params: self.param_values.clone(),
                });
                track.epiano = None;
                track.sampler = None;
                track.drums = None;
                track.soundfont = None;
                track.modular = None;
                let preset_label = self
                    .preset_names
                    .get(self.preset_index)
                    .map(String::as_str)
                    .unwrap_or("Init");
                self.last_status = Some(format!(
                    "Loaded {} [{}] onto Track {}: \"{}\"",
                    entry.name,
                    preset_label,
                    project.selected_track + 1,
                    track.name
                ));
            } else {
                self.last_status = Some(
                    "Select a Software Instrument track to assign a SYMP synth.".to_string(),
                );
            }
        }
    }

    /// Renders a 4-bar musical showcase WAV through the active SYMP instrument and adds it to the timeline.
    fn bake_demo_to_track(&mut self, project: &mut Project, ctx: &egui::Context) {
        let Some(entry) = moan_symp::find_entry(self.selected_id) else {
            return;
        };
        if entry.kind != SympKind::Instrument {
            self.last_status = Some("Select a SYMP Instrument to bake an audio demo clip.".into());
            return;
        }
        let Some(mut inst) = moan_symp::instantiate_instrument(entry.id, 48_000.0) else {
            return;
        };
        inst.load_preset(self.preset_index);
        for (spec, &val) in self.param_specs.iter().zip(self.param_values.iter()) {
            inst.set_param(spec.id, val);
        }

        let sr = 48_000usize;
        let total_frames = sr * 4; // 4 seconds musical phrase
        let mut out_l = vec![0.0f32; total_frames];
        let mut out_r = vec![0.0f32; total_frames];

        // Expressive 4-step harmonic progression (Cmin9 -> Abmaj7 -> Fm9 -> G7sus4).
        let chords: [&[u8]; 4] = [
            &[48, 60, 63, 67, 70],
            &[44, 56, 60, 63, 67],
            &[41, 53, 56, 60, 63],
            &[43, 55, 60, 62, 67],
        ];
        let block = 128usize;
        let step_frames = sr;
        let mut frame = 0usize;
        while frame < total_frames {
            let end = (frame + block).min(total_frames);
            let mut events: Vec<SympEvent> = Vec::new();
            for (ci, chord) in chords.iter().enumerate() {
                let on_at = ci * step_frames;
                let off_at = on_at + (step_frames * 85) / 100;
                if on_at >= frame && on_at < end {
                    for &n in *chord {
                        events.push(SympEvent {
                            sample_offset: (on_at - frame) as u32,
                            kind: SympEventKind::NoteOn {
                                note: n,
                                velocity: 0.78,
                            },
                        });
                    }
                }
                if off_at >= frame && off_at < end {
                    for &n in *chord {
                        events.push(SympEvent {
                            sample_offset: (off_at - frame) as u32,
                            kind: SympEventKind::NoteOff { note: n },
                        });
                    }
                }
            }
            inst.process(&events, &mut out_l[frame..end], &mut out_r[frame..end]);
            frame = end;
        }

        // Write 16-bit PCM WAV into temp folder and import as an audio region.
        self.render_count += 1;
        let slug: String = entry
            .id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let path = std::env::temp_dir().join(format!("moan_{}_{}.wav", slug, self.render_count));
        if let Err(e) = write_wav_16bit_stereo(&path, sr as u32, &out_l, &out_r) {
            self.last_status = Some(format!("Failed to write demo WAV: {e}"));
            return;
        }
        let preset_name = self
            .preset_names
            .get(self.preset_index)
            .map(String::as_str)
            .unwrap_or("Init");
        let label = format!("{} — {}", entry.name, preset_name);
        match import::import_audio(project, &path, ctx) {
            Ok(_) => {
                if let Some(t) = project.tracks.last_mut() {
                    t.name = label.clone();
                    t.color = c32(faceplate_for(entry.id).primary_accent);
                    if let Some(reg) = t.regions.first_mut() {
                        reg.name = label.clone();
                    }
                }
                project.song_rev += 1;
                self.last_status = Some(format!("Baked 4s showcase clip: {label}"));
            }
            Err(e) => {
                self.last_status = Some(format!("Import error: {e}"));
            }
        }
    }
}

fn write_wav_16bit_stereo(
    path: &std::path::Path,
    sr: u32,
    l: &[f32],
    r: &[f32],
) -> Result<(), String> {
    let n = l.len().min(r.len());
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&2u16.to_le_bytes()); // stereo
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..n {
        let sl = (l[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let sr_s = (r[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&sl.to_le_bytes());
        buf.extend_from_slice(&sr_s.to_le_bytes());
    }
    std::fs::write(path, buf).map_err(|e| e.to_string())
}

/// Shows the floating Project SYMP Studio Rack & Liquid Glass Faceplate window.
pub fn show_symp_window(
    ctx: &egui::Context,
    state: &mut SympRackState,
    project: &mut Project,
) {
    if !state.open {
        return;
    }
    state.ensure_loaded();

    let mut open = state.open;
    egui::Window::new("Project SYMP — Pure-Rust Synth & Studio FX Suite")
        .open(&mut open)
        .default_size([960.0, 620.0])
        .min_size([740.0, 480.0])
        .resizable(true)
        .show(ctx, |ui| {
            let entry = moan_symp::find_entry(state.selected_id).unwrap_or(&CATALOG[0]);
            let theme = faceplate_for(entry.id);

            ui.horizontal_top(|ui| {
                // ── Left Column: Searchable 66-Plugin Catalog Browser ──
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("SYMP RACK").strong().color(ACCENT_SYMP).size(12.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} plugins", CATALOG.len()))
                                    .color(Color32::from_rgb(0x88, 0x92, 0xa4))
                                    .size(10.5),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.search)
                            .hint_text("Search 55 synths + 11 FX…")
                            .desired_width(242.0),
                    );
                    ui.add_space(4.0);

                    // Category filter wrap
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                        for &cat in CATEGORIES {
                            let active = state.category == cat;
                            let btn = egui::Button::new(
                                RichText::new(cat).size(10.0).color(if active {
                                    Color32::from_rgb(0x0b, 0x0e, 0x14)
                                } else {
                                    Color32::from_rgb(0xc8, 0xd0, 0xdc)
                                }),
                            )
                            .fill(if active {
                                ACCENT_SYMP
                            } else {
                                Color32::from_rgb(0x22, 0x26, 0x30)
                            })
                            .corner_radius(CornerRadius::same(3));
                            if ui.add(btn).clicked() {
                                state.category = cat;
                            }
                        }
                    });
                    ui.add_space(6.0);

                    let q = state.search.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("symp_browser_scroll")
                        .max_height(460.0)
                        .show(ui, |ui| {
                            for item in CATALOG {
                                let cat_match = match state.category {
                                    "All" => true,
                                    "Studio FX" => item.kind == SympKind::Effect,
                                    other => {
                                        item.kind == SympKind::Instrument && item.category == other
                                    }
                                };
                                if !cat_match {
                                    continue;
                                }
                                if !q.is_empty()
                                    && !item.name.to_ascii_lowercase().contains(&q)
                                    && !item.category.to_ascii_lowercase().contains(&q)
                                    && !item.tagline.to_ascii_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let is_sel = item.id == state.selected_id;
                                let item_theme = faceplate_for(item.id);
                                let accent = c32(item_theme.primary_accent);
                                if draw_browser_row(ui, item, accent, is_sel) {
                                    state.selected_id = item.id;
                                    state.ensure_loaded();
                                }
                            }
                        });
                });

                ui.separator();

                // ── Right Column: Liquid Glass / SexOS Photoreal Hardware Faceplate ──
                ui.vertical(|ui| {
                    draw_hardware_faceplate(ui, ctx, state, entry, theme, project);
                });
            });
        });
    state.open = open;
}

fn draw_browser_row(
    ui: &mut Ui,
    item: &SympPluginEntry,
    accent: Color32,
    selected: bool,
) -> bool {
    let desired = vec2(236.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let g = ui.painter();

    let bg = if selected {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36)
    } else if resp.hovered() {
        Color32::from_rgb(0x28, 0x2c, 0x36)
    } else {
        Color32::from_rgb(0x1b, 0x1e, 0x26)
    };
    let stroke = if selected {
        Stroke::new(1.0, accent)
    } else {
        Stroke::new(0.5, Color32::from_rgb(0x2d, 0x33, 0x40))
    };
    g.rect(rect, CornerRadius::same(4), bg, stroke, StrokeKind::Inside);

    // Left category accent rail
    let rail = Rect::from_min_size(rect.min + vec2(1.0, 4.0), vec2(3.0, rect.height() - 8.0));
    g.rect_filled(rail, CornerRadius::same(2), accent);

    g.text(
        rect.min + vec2(10.0, 6.0),
        Align2::LEFT_TOP,
        item.name,
        FontId::proportional(11.5),
        if selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xe2, 0xe8, 0xf0)
        },
    );
    let badge = if item.kind == SympKind::Effect {
        format!("FX · {}", item.category)
    } else {
        item.category.to_string()
    };
    g.text(
        rect.min + vec2(10.0, 20.0),
        Align2::LEFT_TOP,
        badge,
        FontId::proportional(9.5),
        Color32::from_rgb(0x88, 0x94, 0xa8),
    );

    resp.on_hover_text(item.tagline).clicked()
}

fn draw_hardware_faceplate(
    ui: &mut Ui,
    ctx: &egui::Context,
    state: &mut SympRackState,
    entry: &SympPluginEntry,
    theme: &'static FaceplateTheme,
    project: &mut Project,
) {
    let accent = c32(theme.primary_accent);
    let accent2 = c32(theme.secondary_accent);
    let bg_col = c32(theme.faceplate_bg);
    let border_glow = c32(theme.liquid_glass.border_glow);
    let is_light_chassis = matches!(theme.material, ChassisMaterial::CreamJapaneseAbs);
    let title_fg = if is_light_chassis {
        Color32::from_rgb(0x2c, 0x16, 0x18)
    } else {
        Color32::from_rgb(0xf4, 0xf7, 0xfc)
    };
    let sub_fg = if is_light_chassis {
        Color32::from_rgb(0x6e, 0x42, 0x3b)
    } else {
        Color32::from_rgb(0x98, 0xa4, 0xb8)
    };

    let use_gpu = crate::symp_gpu::is_available();
    let time_sec = ctx.input(|i| i.time) as f32;
    let interactive_or_playing = project.playing || ctx.input(|i| i.pointer.any_down());
    if use_gpu && interactive_or_playing {
        // Animate the GPU phosphor OLED/CRT scope while audio is playing or knobs are dragged;
        // silent idle scopes consume 0 background repaints.
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    let bg_fill = if use_gpu { Color32::TRANSPARENT } else { bg_col };
    let border_stroke = if use_gpu {
        Stroke::NONE
    } else {
        Stroke::new(1.2, border_glow)
    };

    let bg_idx = ui.painter().add(Shape::Noop);

    let frame = egui::Frame::new()
        .fill(bg_fill)
        .stroke(border_stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(if theme.wood_cheeks { 18 } else { 12 }, 10));

    let resp = frame.show(ui, |ui| {
        // ── Faceplate Header Bar ──
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(theme.display_title)
                        .strong()
                        .size(18.0)
                        .color(title_fg),
                );
                ui.label(RichText::new(theme.subtitle).size(11.0).color(sub_fg));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if entry.kind == SympKind::Instrument {
                    let assign_btn = egui::Button::new(
                        RichText::new("Assign to Track")
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(0x0b, 0x0e, 0x14)),
                    )
                    .fill(accent)
                    .corner_radius(CornerRadius::same(5));
                    if ui.add(assign_btn).clicked() {
                        state.assign_to_selected_track(project);
                    }

                    let demo_btn = egui::Button::new(
                        RichText::new("Bake 4s Demo")
                            .size(11.0)
                            .color(title_fg),
                    )
                    .fill(Color32::from_rgba_unmultiplied(
                        accent2.r(),
                        accent2.g(),
                        accent2.b(),
                        48,
                    ))
                    .stroke(Stroke::new(1.0, accent2))
                    .corner_radius(CornerRadius::same(5));
                    if ui.add(demo_btn).clicked() {
                        state.bake_demo_to_track(project, ctx);
                    }
                } else {
                    let insert_btn = egui::Button::new(
                        RichText::new("Insert FX on Track")
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(0x0b, 0x0e, 0x14)),
                    )
                    .fill(accent)
                    .corner_radius(CornerRadius::same(5));
                    if ui.add(insert_btn).clicked() {
                        if let Some(track) = project.tracks.get_mut(project.selected_track) {
                            if track.inserts.len() < prowave_engine::MAX_INSERTS {
                                track.inserts.push(crate::model::Insert::new_symp_fx(entry.id));
                                state.last_status = Some(format!(
                                    "Inserted {} onto Track {}: \"{}\"",
                                    entry.name,
                                    project.selected_track + 1,
                                    track.name
                                ));
                            } else {
                                state.last_status = Some(format!(
                                    "Track {} already has the maximum {} insert FX slots.",
                                    project.selected_track + 1,
                                    prowave_engine::MAX_INSERTS
                                ));
                            }
                        }
                    }
                }
            });
        });

        ui.add_space(6.0);

        // ── Preset Selector Strip + Hero OLED Display ──
        ui.horizontal(|ui| {
            if state.preset_count > 0 {
                if ui.small_button("◀").clicked() {
                    let prev = if state.preset_index == 0 {
                        state.preset_count - 1
                    } else {
                        state.preset_index - 1
                    };
                    state.apply_preset(prev);
                    state.sync_to_selected_track(project);
                }
                let cur_name = state
                    .preset_names
                    .get(state.preset_index)
                    .map(String::as_str)
                    .unwrap_or("Init");
                egui::ComboBox::from_id_salt("symp_preset_combo")
                    .width(240.0)
                    .selected_text(format!(
                        "{:02} / {} — {}",
                        state.preset_index + 1,
                        state.preset_count,
                        cur_name
                    ))
                    .show_ui(ui, |ui| {
                        for i in 0..state.preset_count {
                            let label = format!(
                                "{:02} — {}",
                                i + 1,
                                state.preset_names.get(i).map(String::as_str).unwrap_or("Preset")
                            );
                            if ui.selectable_label(i == state.preset_index, label).clicked() {
                                state.apply_preset(i);
                                state.sync_to_selected_track(project);
                            }
                        }
                    });
                if ui.small_button("▶").clicked() {
                    let next = (state.preset_index + 1) % state.preset_count;
                    state.apply_preset(next);
                    state.sync_to_selected_track(project);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:?}", theme.material))
                        .size(10.0)
                        .color(sub_fg),
                );
            });
        });

        ui.add_space(6.0);

        // ── Hero OLED Telemetry Display Bay ──
        draw_hero_display(ui, theme, accent, accent2, &state.param_values, time_sec);

        ui.add_space(8.0);

        // ── Live Rotary Knob Matrix (Liquid Glass Surface) ──
        let mut any_changed = false;
        egui::ScrollArea::vertical()
            .id_salt("symp_knobs_scroll")
            .max_height(310.0)
            .show(ui, |ui| {
                let cols = 6usize;
                let specs = state.param_specs;
                for row in (0..specs.len()).step_by(cols) {
                    ui.horizontal(|ui| {
                        for col in 0..cols {
                            let idx = row + col;
                            if let Some(spec) = specs.get(idx) {
                                let val = state
                                    .param_values
                                    .get_mut(idx)
                                    .expect("param_values aligned with param_specs");
                                if draw_rotary_knob(
                                    ui,
                                    spec,
                                    val,
                                    theme.knob_style,
                                    accent,
                                    title_fg,
                                    sub_fg,
                                    is_light_chassis,
                                ) {
                                    any_changed = true;
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                }
            });

        if any_changed {
            state.sync_to_selected_track(project);
        }

        if let Some(status) = &state.last_status {
            ui.add_space(4.0);
            ui.label(RichText::new(status).color(accent).size(11.0));
        }
    });

    // Paint GPU-accelerated Liquid Glass + Photoreal Hardware Chassis behind the controls,
    // or fall back to 2D wood end-cheeks when running headless / without wgpu.
    if use_gpu {
        let r = resp.response.rect;
        ui.painter()
            .set(bg_idx, crate::symp_gpu::chassis_shape(r, theme, time_sec));
    } else if theme.wood_cheeks {
        let r = resp.response.rect;
        let g = ui.painter();
        let wood_dark = Color32::from_rgb(0x4a, 0x2b, 0x16);
        let wood_hi = Color32::from_rgb(0x6b, 0x3e, 0x20);
        let left_cheek = Rect::from_min_max(r.min, pos2(r.min.x + 11.0, r.max.y));
        let right_cheek = Rect::from_min_max(pos2(r.max.x - 11.0, r.min.y), r.max);
        g.rect_filled(left_cheek, CornerRadius::same(4), wood_dark);
        g.rect_filled(right_cheek, CornerRadius::same(4), wood_dark);
        g.line_segment(
            [left_cheek.right_top(), left_cheek.right_bottom()],
            Stroke::new(1.0, wood_hi),
        );
        g.line_segment(
            [right_cheek.left_top(), right_cheek.left_bottom()],
            Stroke::new(1.0, wood_hi),
        );
    }
}

fn draw_hero_display(
    ui: &mut Ui,
    theme: &FaceplateTheme,
    accent: Color32,
    accent2: Color32,
    params: &[f32],
    time_sec: f32,
) {
    let w = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 68.0), Sense::hover());
    let g = ui.painter();

    if crate::symp_gpu::is_available() {
        crate::symp_gpu::paint_hero_scope(ui, rect, theme, time_sec, params);
        g.text(
            rect.right_top() + vec2(-8.0, 6.0),
            Align2::RIGHT_TOP,
            format!("{:?} · GPU", theme.hero_display),
            FontId::proportional(9.0),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 200),
        );
        return;
    }

    // Recessed dark OLED glass screen
    g.rect(
        rect,
        CornerRadius::same(6),
        Color32::from_rgb(0x0a, 0x0d, 0x14),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120)),
        StrokeKind::Inside,
    );

    // Subtle oscilloscope grid
    let grid_col = Color32::from_rgba_unmultiplied(255, 255, 255, 14);
    for i in 1..4 {
        let y = rect.min.y + rect.height() * (i as f32 / 4.0);
        g.line_segment([pos2(rect.min.x + 6.0, y), pos2(rect.max.x - 6.0, y)], Stroke::new(0.6, grid_col));
    }

    let p0 = params.first().copied().unwrap_or(0.5);
    let p1 = params.get(1).copied().unwrap_or(0.35);

    match theme.hero_display {
        DisplayWidget::SpectrumAnalyzer32 | DisplayWidget::ApuFiveChannelMeter => {
            let bars = if matches!(theme.hero_display, DisplayWidget::ApuFiveChannelMeter) {
                5
            } else {
                28
            };
            let bw = (rect.width() - 24.0) / bars as f32;
            for i in 0..bars {
                let t = i as f32 / bars as f32;
                let h = ((t * 5.0 + p0 * 3.0).sin().abs() * 0.65 + 0.18) * (rect.height() - 16.0);
                let x = rect.min.x + 12.0 + i as f32 * bw;
                let br = Rect::from_min_max(
                    pos2(x + 1.5, rect.max.y - 8.0 - h),
                    pos2(x + bw - 2.0, rect.max.y - 8.0),
                );
                let col = if i % 3 == 0 { accent2 } else { accent };
                g.rect_filled(br, CornerRadius::same(2), col);
            }
        }
        DisplayWidget::SpatialRadarXY => {
            let c = rect.center();
            for r in [12.0, 22.0] {
                g.circle_stroke(c, r, Stroke::new(0.8, grid_col));
            }
            let px = c.x + (p0.sin() * 18.0);
            let py = c.y + (p1.cos() * 14.0);
            g.line_segment([c, pos2(px, py)], Stroke::new(1.2, accent2));
            g.circle_filled(pos2(px, py), 4.0, accent);
        }
        _ => {
            // Glowing phosphor waveform / filter curve
            let steps = 64usize;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let t = i as f32 / steps as f32;
                    let x = rect.min.x + 10.0 + t * (rect.width() - 20.0);
                    let env = (t * std::f32::consts::PI).sin();
                    let wave = ((t * TAU * (2.5 + p0.abs().fract() * 4.0)).sin()
                        + 0.45 * (t * TAU * (6.0 + p1.abs().fract() * 3.0)).cos())
                        * env;
                    let y = rect.center().y - wave * (rect.height() * 0.30);
                    pos2(x, y)
                })
                .collect();
            g.add(Shape::line(pts, Stroke::new(1.8, accent)));
        }
    }

    g.text(
        rect.right_top() + vec2(-8.0, 6.0),
        Align2::RIGHT_TOP,
        format!("{:?}", theme.hero_display),
        FontId::proportional(9.0),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 180),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_rotary_knob(
    ui: &mut Ui,
    spec: &ParamSpec,
    value: &mut f32,
    style: KnobStyle,
    accent: Color32,
    label_fg: Color32,
    sub_fg: Color32,
    light_chassis: bool,
) -> bool {
    let mut changed = false;
    let cell_w = 104.0;
    let cell_h = 74.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(cell_w, cell_h), Sense::click_and_drag());

    let span = (spec.max - spec.min).max(1e-6);
    if resp.dragged() {
        let dy = -resp.drag_delta().y;
        let sens = if ui.input(|i| i.modifiers.shift) {
            0.0015
        } else {
            0.005
        };
        let norm = ((*value - spec.min) / span + dy * sens).clamp(0.0, 1.0);
        let next = spec.clamp(spec.min + norm * span);
        if (next - *value).abs() > 1e-6 {
            *value = next;
            changed = true;
        }
    }
    if resp.double_clicked() {
        *value = spec.default;
        changed = true;
    }

    let norm = ((*value - spec.min) / span).clamp(0.0, 1.0);
    let g = ui.painter();

    // Subtle Liquid Glass cell backing
    let cell_bg = if light_chassis {
        Color32::from_rgba_unmultiplied(0x2c, 0x16, 0x18, 14)
    } else {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 10)
    };
    g.rect_filled(rect, CornerRadius::same(6), cell_bg);

    let center = pos2(rect.center().x, rect.min.y + 26.0);
    let radius = 15.5;

    // Value arc from -225° to +45°
    let start_a = std::f32::consts::FRAC_PI_4 * 3.0; // 135° (bottom-left)
    let sweep = std::f32::consts::FRAC_PI_2 * 3.0; // 270°
    let track_col = if light_chassis {
        Color32::from_rgba_unmultiplied(0x40, 0x26, 0x26, 70)
    } else {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 32)
    };
    draw_arc(g, center, radius + 3.5, start_a, start_a + sweep, Stroke::new(2.2, track_col));
    draw_arc(
        g,
        center,
        radius + 3.5,
        start_a,
        start_a + sweep * norm,
        Stroke::new(2.5, accent),
    );

    // Knob cap styled by `KnobStyle`
    let (cap_fill, cap_rim) = match style {
        KnobStyle::BrushedChampagneGold => (
            Color32::from_rgb(0xd4, 0xb8, 0x86),
            Color32::from_rgb(0x7c, 0x62, 0x38),
        ),
        KnobStyle::SilverDaviesPointer => (
            Color32::from_rgb(0xc8, 0xd0, 0xda),
            Color32::from_rgb(0x52, 0x5c, 0x6a),
        ),
        KnobStyle::FrostedLiquidGlass => (
            Color32::from_rgba_unmultiplied(0x3a, 0x48, 0x60, 220),
            accent,
        ),
        _ => (
            Color32::from_rgb(0x1f, 0x23, 0x2c),
            Color32::from_rgb(0x48, 0x52, 0x64),
        ),
    };
    g.circle_filled(center, radius, cap_fill);
    g.circle_stroke(center, radius, Stroke::new(1.1, cap_rim));

    // Pointer indicator
    let angle = start_a + sweep * norm;
    let tip = center + vec2(angle.cos(), angle.sin()) * (radius - 2.5);
    let inner = center + vec2(angle.cos(), angle.sin()) * 4.0;
    let needle_col = match style {
        KnobStyle::BrushedChampagneGold | KnobStyle::SilverDaviesPointer => {
            Color32::from_rgb(0x18, 0x1a, 0x20)
        }
        _ => accent,
    };
    g.line_segment([inner, tip], Stroke::new(2.0, needle_col));

    // Parameter name + formatted value
    g.text(
        pos2(rect.center().x, rect.min.y + 49.0),
        Align2::CENTER_TOP,
        spec.name,
        FontId::proportional(9.5),
        label_fg,
    );
    let val_str = if spec.is_stepped {
        format!("{:.0}{}", *value, spec.unit)
    } else if span >= 100.0 {
        format!("{:.0}{}", *value, spec.unit)
    } else {
        format!("{:.2}{}", *value, spec.unit)
    };
    g.text(
        pos2(rect.center().x, rect.min.y + 60.5),
        Align2::CENTER_TOP,
        val_str,
        FontId::proportional(9.0),
        sub_fg,
    );

    resp.on_hover_text(format!(
        "{} ({}) — drag vertically, Shift for fine, double-click to reset",
        spec.name, spec.group
    ));
    changed
}

fn draw_arc(g: &egui::Painter, c: Pos2, r: f32, a0: f32, a1: f32, stroke: Stroke) {
    let steps = 20usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    g.add(Shape::line(pts, stroke));
}
