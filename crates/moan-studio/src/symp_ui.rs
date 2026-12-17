//! Project SYMP Studio Rack & Liquid Glass / SexOS Photoreal Hardware Faceplate UI.
//!
//! Connects the SYMP catalog and its faceplate themes to Moan Studio’s timeline and
//! real-time audio engine (`prowave-engine::SfPlayer::instrument`).

use crate::import;
use crate::model::{Project, SympTrackUse, TrackKind};
use crate::piano_roll::Audition;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui,
};
use moan_symp::{
    self, ChassisMaterial, DisplayWidget, FaceplateTheme, KnobStyle, ParamSpec, SympEvent,
    SympEventKind, SympInstrument, SympKind, SympPluginEntry, CATALOG,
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

fn load_scala_tuning(paths: &[std::path::PathBuf]) -> Result<moan_symp::TuningTable, String> {
    const STANDARD_SCALE: &str = "12-TET\n12\n100.0\n200.0\n300.0\n400.0\n500.0\n600.0\n700.0\n800.0\n900.0\n1000.0\n1100.0\n2/1";
    let (mut scale, mut map) = (None, None);
    for path in paths {
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
        let slot = match extension.to_ascii_lowercase().as_str() {
            "scl" => &mut scale,
            "kbm" => &mut map,
            _ => return Err("Choose Scala .scl or .kbm files.".into()),
        };
        if slot.is_some() {
            return Err("Choose one scale and at most one keyboard mapping.".into());
        }
        *slot = Some(std::fs::read_to_string(path).map_err(|error| format!("Could not read {}: {error}", path.display()))?);
    }
    moan_symp::TuningTable::from_scl_kbm(scale.as_deref().unwrap_or(STANDARD_SCALE), map.as_deref())
        .map_err(str::to_owned)
}

#[derive(Default)]
struct OdinBank {
    patches: Vec<(String, Vec<u8>)>,
}

impl OdinBank {
    fn open(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read as _;
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut patches = Vec::new();
        for i in 0..zip.len() {
            let entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let Some(path) = entry.enclosed_name() else { continue };
            if !entry.is_file() || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("odin")) {
                continue;
            }
            let mut bytes = Vec::new();
            // The bank stays in memory. No archive entry is extracted as a file.
            const MAX_PATCH_BYTES: u64 = 1 << 20;
            if patches.len() == 1024 || entry.size() > MAX_PATCH_BYTES {
                return Err("Odin bank exceeds the supported patch count or patch size.".into());
            }
            entry.take(MAX_PATCH_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            if bytes.len() as u64 > MAX_PATCH_BYTES {
                return Err("Odin bank contains an oversized patch.".into());
            }
            let name = path.to_string_lossy().replace('\\', "/");
            if bytes.starts_with(b"Odin\0") && !patches.iter().any(|(n, _)| n == &name) {
                patches.push((name, bytes));
            }
        }
        if patches.is_empty() {
            return Err("The soundbank contains no Odin patches.".into());
        }
        patches.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Ok(Self { patches })
    }

    fn encode(&self) -> Result<Vec<u8>, String> {
        use std::io::Write as _;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in &self.patches {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map(|cursor| cursor.into_inner()).map_err(|e| e.to_string())
    }
}

fn matches_search(entry: &SympPluginEntry, query: &str) -> bool {
    let contains = |value: &str| value.to_lowercase().contains(query);
    query.is_empty()
        || [entry.name, entry.category, entry.tagline, entry.id].into_iter().any(contains)
        || moan_symp::instrument_reference(entry.id).is_some_and(|reference| {
            [reference.upstream, reference.hardware, reference.aliases]
                .into_iter()
                .any(contains)
        })
}

/// Persistent UI state for the floating Project SYMP Studio Rack window.
pub struct SympRackState {
    pub open: bool,
    pub focused: bool,
    pub capture_focus: bool,
    focus_placement: FocusPlacement,
    focus_move_to: Option<Pos2>,
    focus_workspace: Option<Rect>,
    focus_rendered_in_workspace: bool,
    /// The instrument the workspace's instrument column drew this frame (it takes the place
    /// of the floating and docked focus views for that instrument).
    column_instrument: Option<&'static str>,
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
    parameter_track: Option<usize>,
    freyja_bank: OdinBank,
    freyja_bank_name: String,
    web_note: Option<(u16, u8)>,
    web_controls: [f32; 2],
    preset_browse: bool,
    halcyon_user_tones: Vec<(String, Vec<f32>)>,
}

impl Default for SympRackState {
    fn default() -> Self {
        let mut s = Self {
            open: false,
            focused: false,
            capture_focus: false,
            focus_placement: FocusPlacement::Dock,
            focus_move_to: None,
            focus_workspace: None,
            focus_rendered_in_workspace: false,
            column_instrument: None,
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
            parameter_track: None,
            freyja_bank: OdinBank::default(),
            freyja_bank_name: String::new(),
            web_note: None,
            web_controls: [0.0; 2],
            preset_browse: false,
            halcyon_user_tones: Vec::new(),
        };
        s.ensure_loaded();
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusPlacement {
    Floating,
    Dock,
    Left,
    Right,
}

fn focus_edge(workspace: Rect, pointer: Pos2) -> Option<FocusPlacement> {
    if !workspace.contains(pointer) {
        return None;
    }
    let threshold = (workspace.width() * 0.08).min(32.0);
    if pointer.x - workspace.left() <= threshold {
        Some(FocusPlacement::Left)
    } else if workspace.right() - pointer.x <= threshold {
        Some(FocusPlacement::Right)
    } else if workspace.bottom() - pointer.y <= threshold {
        Some(FocusPlacement::Dock)
    } else {
        None
    }
}

fn focus_escape(ctx: &egui::Context, state: &mut SympRackState) {
    if state.open
        && state.focused
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        state.focused = false;
    }
}

fn focus_toolbar(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
) -> Option<egui::Response> {
    let floating = state.focus_placement == FocusPlacement::Floating;
    ui.horizontal(|ui| {
        let compact = ui.available_width() < 380.0;
        let drag = floating.then(|| {
            let (rect, response) = ui.allocate_exact_size(vec2(34.0, 22.0), Sense::drag());
            let ink = if response.hovered() || response.dragged() {
                ACCENT_SYMP
            } else {
                Color32::from_gray(145)
            };
            for y in [-4.0, 0.0, 4.0] {
                ui.painter().line_segment(
                    [rect.center() + vec2(-7.0, y), rect.center() + vec2(7.0, y)],
                    Stroke::new(1.5, ink),
                );
            }
            response
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag the instrument")
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Close").clicked() {
                state.open = false;
                state.focused = false;
                state.preset_browse = false;
            }
            if ui
                .small_button("Catalog")
                .on_hover_text("Browse Project SYMP (Esc)")
                .clicked()
            {
                state.focused = false;
            }
            if !floating
                && ui
                    .small_button("Float")
                    .on_hover_text("Move the instrument out of the workspace tile")
                    .clicked()
            {
                state.focus_placement = FocusPlacement::Floating;
                state.focus_move_to = Some(ui.min_rect().min);
            }
            let placements = [
                (FocusPlacement::Dock, "Dock", "Dock below the timeline, beside the mixer"),
                (FocusPlacement::Right, "Tile right", "Tile to the right of the timeline"),
                (FocusPlacement::Left, "Tile left", "Tile to the left of the timeline"),
            ];
            let mut placement_buttons = |ui: &mut Ui, menu: bool| {
                for (placement, label, hint) in placements {
                    if state.focus_placement != placement
                        && ui.small_button(label).on_hover_text(hint).clicked()
                    {
                        state.focus_placement = placement;
                        if menu {
                            ui.close();
                        }
                    }
                }
            };
            if compact {
                ui.menu_button("Tile", |ui| placement_buttons(ui, true));
            } else {
                placement_buttons(ui, false);
            }
            if moan_symp::find_entry(state.selected_id)
                .is_some_and(|entry| entry.kind == SympKind::Instrument)
                && state.web_track(project).is_none()
                && ui
                    .small_button("Assign")
                    .on_hover_text("Assign this instrument to the selected track")
                    .clicked()
            {
                state.assign_to_selected_track(project);
            }
            if state.preset_count > 0 {
                ui.menu_button("Presets", |ui| {
                    let height = ui.spacing().interact_size.y;
                    egui::ScrollArea::vertical().max_height(320.0).show_rows(
                        ui,
                        height,
                        state.preset_names.len(),
                        |ui, rows| {
                            for index in rows {
                                if ui
                                    .selectable_label(
                                        state.preset_index == index,
                                        &state.preset_names[index],
                                    )
                                    .clicked()
                                {
                                    state.apply_preset(index);
                                    state.sync_to_selected_track(project);
                                    ui.close();
                                }
                            }
                        },
                    );
                });
            }
        });
        drag
    })
    .inner
}

fn focused_instrument(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
    audition: &mut Vec<Audition>,
) {
    let ctx = ui.ctx().clone();
    let entry = moan_symp::find_entry(state.selected_id).unwrap_or(&CATALOG[0]);
    egui::ScrollArea::both()
        .id_salt(("focused-instrument", entry.id))
        .show(ui, |ui| {
            let rect = draw_hardware_faceplate(
                ui,
                &ctx,
                state,
                entry,
                faceplate_for(entry.id),
                project,
                audition,
                true,
            );
            if state.capture_focus {
                ctx.data_mut(|data| {
                    data.insert_temp(
                        egui::Id::unique("symp_focus_bounds"),
                        rect.intersect(ui.clip_rect()),
                    )
                });
            }
        });
}

const FOCUS_BG: Color32 = Color32::from_rgb(9, 11, 16);

pub fn begin_workspace(ui: &Ui, state: &mut SympRackState) {
    focus_escape(ui.ctx(), state);
    state.focus_rendered_in_workspace = false;
    state.focus_workspace = Some(ui.available_rect_before_wrap());
}

fn draw_workspace_focus(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
    audition: &mut Vec<Audition>,
) {
    state.focus_rendered_in_workspace = true;
    state.ensure_loaded();
    state.restore_track_params(project);
    focus_toolbar(ui, state, project);
    if state.open && state.focused {
        focused_instrument(ui, state, project, audition);
    }
}

/// The faceplate's accent colour, for nameplates and tile dots.
pub fn accent_for(id: &str) -> Color32 {
    crate::symp_faceplates::swtd::panel(id).map_or_else(|| c32(faceplate_for(id).primary_accent), |panel| panel.accent)
}

/// Draws the selected track's SYMP instrument in the workspace's instrument column, fitted to
/// the column's width. Returns false when the selected track has no SYMP instrument (or the
/// SYMP Rack browser is showing another one).
pub fn show_track_instrument(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
    audition: &mut Vec<Audition>,
) -> bool {
    let Some(entry) = project
        .tracks
        .get(project.selected_track)
        .and_then(|track| track.symp.as_ref())
        .and_then(|symp| moan_symp::find_entry(&symp.id))
        .filter(|entry| entry.kind == SympKind::Instrument)
    else {
        return false;
    };
    let browsing = state.open && !state.focused;
    if browsing && state.selected_id != entry.id {
        return false;
    }
    state.selected_id = entry.id;
    state.ensure_loaded();
    state.restore_track_params(project);
    state.column_instrument = Some(entry.id);
    let ctx = ui.ctx().clone();
    egui::ScrollArea::horizontal()
        .id_salt(("column-instrument", entry.id))
        .show(ui, |ui| {
            draw_hardware_faceplate(ui, &ctx, state, entry, faceplate_for(entry.id), project, audition, true);
        });
    true
}

/// Use the right side of the bottom workspace row, or the full row when the mixer is hidden.
pub fn show_mixer_dock(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
    audition: &mut Vec<Audition>,
    split: bool,
) {
    if !state.mixer_docked() {
        return;
    }
    if split {
        let width = ui.available_width();
        let max_width = width * 0.8;
        let min_width = max_width.min(240.0);
        egui::Panel::right("symp_mixer_dock")
            .resizable(true)
            .default_size((width * 0.58).clamp(min_width, max_width))
            .size_range(min_width..=max_width)
            .frame(egui::Frame::new().fill(FOCUS_BG))
            .show(ui, |ui| draw_workspace_focus(ui, state, project, audition));
    } else {
        egui::Frame::new().fill(FOCUS_BG).show(ui, |ui| {
            draw_workspace_focus(ui, state, project, audition);
        });
    }
}

/// Reserve space at the left or right of the arrange view for a side tile.
pub fn show_workspace_tile(
    ui: &mut Ui,
    state: &mut SympRackState,
    project: &mut Project,
    audition: &mut Vec<Audition>,
) {
    if !state.open
        || !state.focused
        || state.capture_focus
        || state.focus_rendered_in_workspace
        || state.in_column()
    {
        return;
    }
    let tile = match state.focus_placement {
        FocusPlacement::Floating | FocusPlacement::Dock => return,
        FocusPlacement::Left => egui::Panel::left("symp_focus_left"),
        FocusPlacement::Right => egui::Panel::right("symp_focus_right"),
    };
    let width = ui.available_width();
    let max_width = width * 0.65;
    let min_width = max_width.min(260.0);
    tile.resizable(true)
        .default_size((width * 0.5).clamp(min_width, max_width))
        .size_range(min_width..=max_width)
        .frame(egui::Frame::new().fill(FOCUS_BG))
        .show(ui, |ui| draw_workspace_focus(ui, state, project, audition));
}

impl SympRackState {
    pub fn open_instrument(&mut self, id: &str) {
        let Some(entry) = moan_symp::find_entry(id).filter(|entry| entry.kind == SympKind::Instrument)
        else {
            return;
        };
        self.selected_id = entry.id;
        self.open = true;
        self.focused = true;
        self.preset_browse = false;
    }

    pub fn float_focus(&mut self) {
        self.focus_placement = FocusPlacement::Floating;
    }

    pub fn mixer_docked(&self) -> bool {
        self.open
            && self.focused
            && !self.capture_focus
            && self.focus_placement == FocusPlacement::Dock
            && !self.in_column()
    }

    fn in_column(&self) -> bool {
        self.column_instrument == Some(self.selected_id)
    }

    /// Ensures `preset_names`, `param_specs`, and `param_values` match `selected_id`.
    pub fn ensure_loaded(&mut self) {
        if self.loaded_id == self.selected_id {
            return;
        }
        self.loaded_id = self.selected_id;
        self.parameter_track = None;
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
            if self.selected_id == "org.symp.halcyon" {
                self.preset_names.extend(self.halcyon_user_tones.iter().map(|(name, _)| name.clone()));
                self.preset_count = self.preset_names.len();
            }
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
        if self.selected_id == "org.symp.halcyon" {
            let factory = self.preset_count - self.halcyon_user_tones.len();
            if let Some((_, values)) = clamped.checked_sub(factory)
                .and_then(|index| self.halcyon_user_tones.get(index))
            {
                self.preset_index = clamped;
                self.param_values.clone_from(values);
                return;
            }
        }
        let tuning = if self.selected_id == "org.symp.freyja" {
            moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values)
                .and_then(|values| <[f32; 128]>::try_from(&*values).ok())
        } else {
            None
        };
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
        if let Some((tuning, values)) = tuning.zip(
            moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values),
        ) {
            values.copy_from_slice(&tuning);
        }
    }

    fn import_halcyon_tones(&mut self, project: &mut Project) {
        let Some(paths) = rfd::FileDialog::new().add_filter("Halcyon SysEx", &["syx"]).pick_files() else {
            return;
        };
        let mut engine = moan_symp::SympHalcyonEngine::new(48_000.0);
        let first = engine.preset_count();
        for path in paths {
            if let Ok(bytes) = std::fs::read(path) {
                engine.import_sysex(&bytes);
            }
        }
        let imported = engine.preset_count() - first;
        if imported == 0 {
            self.last_status = Some("No Halcyon tones were found in those SysEx files.".into());
            return;
        }
        let first_user = self.preset_count;
        for index in first..engine.preset_count() {
            engine.load_preset(index);
            let name = engine.preset_meta(index).name.to_owned();
            let values = self.param_specs.iter().map(|spec| engine.get_param(spec.id)).collect();
            self.preset_names.push(name.clone());
            self.halcyon_user_tones.push((name, values));
        }
        self.preset_count = self.preset_names.len();
        self.apply_preset(first_user);
        self.sync_to_selected_track(project);
        self.last_status = Some(format!("Imported {imported} Halcyon tones"));
    }

    fn step_preset(&mut self, previous: bool, next: bool, project: &mut Project) {
        if self.preset_count > 0 && (previous || next) {
            let step = if previous { self.preset_count - 1 } else { 1 };
            self.apply_preset((self.preset_index + step) % self.preset_count);
            self.sync_to_selected_track(project);
        }
    }

    fn aud_note(&mut self, note: Option<u8>, project: &Project, audition: &mut Vec<Audition>) {
        let track = self.web_track(project);
        let target = track.zip(note);
        if self.web_note == target {
            return;
        }
        if let Some((track, pitch)) = self.web_note.take() {
            audition.push(Audition::OffTrack { track, pitch });
        }
        if let Some((track, pitch)) = target {
            audition.push(Audition::On { track, pitch, vel: 100 });
            self.web_note = target;
        } else if note.is_some() {
            self.last_status = Some("Assign this instrument to the selected track to play its keyboard.".into());
        }
    }

    fn aud_controls(&mut self, bend: f32, modulation: f32, project: &Project, audition: &mut Vec<Audition>) {
        if let Some(track) = self.web_track(project) {
            if self.web_controls[0] != bend {
                let value = (8192.0 + 8192.0 * bend).round().clamp(0.0, 16383.0) as u16;
                audition.push(Audition::Control { track, number: 128, value });
            }
            if self.web_controls[1] != modulation {
                let value = (127.0 * modulation).round() as u16;
                audition.push(Audition::Control { track, number: 1, value });
            }
        }
        self.web_controls = [bend, modulation];
    }

    fn web_track(&self, project: &Project) -> Option<u16> {
        let index = project.selected_track;
        let settings = project.tracks.get(index)?.symp.as_ref()?;
        let track = u16::try_from(index).ok()?;
        (settings.id == self.selected_id && index < prowave_engine::MAX_TRACKS).then_some(track)
    }

    fn restore_track_params(&mut self, project: &Project) {
        let Some(track) = project.tracks.get(project.selected_track).and_then(|track| {
            track.symp.as_ref().filter(|symp| symp.id == self.selected_id)
        }) else {
            self.parameter_track = None;
            return;
        };
        let preset = track.preset.min(self.preset_count.saturating_sub(1));
        if self.parameter_track != Some(project.selected_track)
            || self.preset_index != preset
            || self.param_values.iter().zip(&track.params).any(|(current, saved)| current != saved)
        {
            if self.selected_id == "org.symp.freyja" {
                if let Some(tuning) = moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values) {
                    tuning.fill(0.0);
                }
            }
            self.apply_preset(preset);
            for (value, &saved) in self.param_values.iter_mut().zip(&track.params) {
                *value = saved;
            }
            self.parameter_track = Some(project.selected_track);
        }
    }

    fn freyja_patch_buttons(&mut self, ui: &mut Ui, project: &mut Project) {
        if ui.small_button("Load .odin").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Odin patch", &["odin"]).pick_file() {
                let loaded = std::fs::read(&path).ok().and_then(|bytes| {
                    let mut instrument = moan_symp::SympFreyjaEngine::new(48_000.0);
                    instrument.load_preset(moan_symp::freyja_controls::INIT_PRESET);
                    instrument.load_odin(&bytes).then(|| instrument.param_specs().iter()
                        .map(|spec| instrument.get_param(spec.id)).collect())
                });
                if let Some(values) = loaded {
                    let mut values: Vec<f32> = values;
                    if let Some((before, after)) = moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values)
                        .zip(moan_symp::freyja_controls::tuning_values_mut(&mut values))
                    {
                        after.copy_from_slice(before);
                    }
                    self.preset_index = moan_symp::freyja_controls::INIT_PRESET;
                    self.param_values = values;
                    self.sync_to_selected_track(project);
                    self.last_status = Some(format!("Loaded {}", path.file_name().unwrap_or_default().to_string_lossy()));
                } else {
                    self.last_status = Some("Could not read an Odin patch from that file.".into());
                }
            }
        }
        if ui.small_button("Save .odin").clicked() {
            let name = self.preset_names.get(self.preset_index).map_or("Freyja Patch", String::as_str);
            if let Some(path) = rfd::FileDialog::new().add_filter("Odin patch", &["odin"])
                .set_file_name(format!("{name}.odin")).save_file()
            {
                let patch_name = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or(name);
                self.last_status = Some(match moan_symp::freyja_controls::export_patch(&self.param_values, patch_name) {
                    Some(bytes) => match std::fs::write(&path, bytes) {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(error) => format!("Could not save Odin patch: {error}"),
                    },
                    None => "The current Freyja patch could not be encoded.".into(),
                });
            }
        }
        if ui.small_button("Scala Tuning").on_hover_text("Choose an .scl scale and an optional .kbm keyboard map").clicked() {
            if let Some(paths) = rfd::FileDialog::new().add_filter("Scala tuning", &["scl", "kbm"]).pick_files() {
                self.last_status = Some(match load_scala_tuning(&paths) {
                    Ok(tuning) => {
                        if let Some(values) = moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values) {
                            for (value, &hz) in values.iter_mut().zip(tuning.freqs()) {
                                *value = if hz == 0.0 { -1.0 } else { hz };
                            }
                        }
                        self.sync_to_selected_track(project);
                        "Applied Scala tuning".into()
                    }
                    Err(error) => error,
                });
            }
        }
        if let Some(values) = moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values) {
            if values.iter().any(|&v| v != 0.0) && ui.small_button("Reset Tuning").clicked() {
                values.fill(0.0);
                self.sync_to_selected_track(project);
                self.last_status = Some("Tuning reset to 12-TET, A4 440 Hz".into());
            }
        }
    }

    fn freyja_soundbanks(&mut self, ui: &mut Ui, project: &mut Project) {
        if ui.small_button("Open .osb").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Odin soundbank", &["osb"]).pick_file() {
                self.last_status = Some(match OdinBank::open(&path) {
                    Ok(bank) => {
                        self.freyja_bank = bank;
                        format!("Loaded {} Odin patches", self.freyja_bank.patches.len())
                    }
                    Err(error) => error,
                });
            }
        }
        let mut selected = None;
        egui::ComboBox::from_id_salt("freyja-osb").selected_text("User Bank").show_ui(ui, |ui| {
            for (index, (path, _)) in self.freyja_bank.patches.iter().enumerate() {
                if ui.selectable_label(false, path.trim_end_matches(".odin")).clicked() {
                    selected = Some(index);
                }
            }
        });
        if let Some(index) = selected {
            let (path, bytes) = &self.freyja_bank.patches[index];
            let mut engine = moan_symp::SympFreyjaEngine::new(48_000.0);
            engine.load_preset(moan_symp::freyja_controls::INIT_PRESET);
            if engine.load_odin(bytes) {
                let mut values: Vec<_> = engine.param_specs().iter().map(|s| engine.get_param(s.id)).collect();
                if let Some((before, after)) = moan_symp::freyja_controls::tuning_values_mut(&mut self.param_values)
                    .zip(moan_symp::freyja_controls::tuning_values_mut(&mut values))
                {
                    after.copy_from_slice(before);
                }
                self.param_values = values;
                self.preset_index = moan_symp::freyja_controls::INIT_PRESET;
                self.last_status = Some(format!("Loaded {path}"));
                self.sync_to_selected_track(project);
            } else {
                self.last_status = Some(format!("Could not read {path} as an Odin patch"));
            }
        }
        ui.add(egui::TextEdit::singleline(&mut self.freyja_bank_name).hint_text("New patch name").desired_width(120.0));
        if ui.small_button("Add to Bank").clicked() {
            let name = self.freyja_bank_name.trim();
            let entry = format!("User/{name}.odin");
            let valid = !name.is_empty() && !name.chars().any(|c| c == '/' || c == '\\' || c.is_control())
                && !self.freyja_bank.patches.iter().any(|(path, _)| path == &entry);
            if let Some(bytes) = valid.then(|| moan_symp::freyja_controls::export_patch(&self.param_values, name)).flatten() {
                self.freyja_bank.patches.push((entry, bytes));
                self.freyja_bank_name.clear();
            } else {
                self.last_status = Some("Enter a new, unique patch name.".into());
            }
        }
        if ui.add_enabled(!self.freyja_bank.patches.is_empty(), egui::Button::new("Save .osb")).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Odin soundbank", &["osb"])
                .set_file_name("Freyja.osb").save_file()
            {
                self.last_status = Some(match self.freyja_bank.encode()
                    .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(error) => error,
                });
            }
        }
    }

    /// The rack edits native values. Effect inserts store normalized settings.
    fn write_effect_settings(&self, insert: &mut crate::model::Insert) {
        if insert.symp_fx != Some(self.selected_id) {
            return;
        }
        for ((dst, spec), &value) in insert.params.iter_mut().zip(self.param_specs).zip(&self.param_values) {
            let span = (spec.max - spec.min).max(1e-6);
            *dst = ((spec.clamp(value) - spec.min) / span).clamp(0., 1.);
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
                crate::pms_routing::detach(track);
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

    /// Render four seconds of the selected rhythm pattern or chord progression to the timeline.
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
        inst.set_tempo(project.tempo_at(project.position_beats));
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
        let beat = (entry.id == "org.symp.drums808").then(||crate::symp_faceplates::hardware::dense::beat(ctx));
        let rhythm = matches!(
            entry.id,
            "org.symp.drums909" | "org.symp.drums606"
        )
        .then(|| crate::symp_faceplates::hardware::pattern(ctx, entry.id));
        let native_drums = (entry.category == "Drums"
            && crate::symp_faceplates::swtd::panel(entry.id).is_some())
        .then(|| crate::symp_faceplates::swtd::beat(ctx, entry.id));
        let bass_steps = (entry.id == "org.symp.ba55")
            .then(|| crate::symp_faceplates::swtd::bass_steps(ctx));
        let mut frame = 0usize;
        while frame < total_frames {
            let end = (frame + block).min(total_frames);
            let mut events: Vec<SympEvent> = Vec::new();
            if let Some(machine) = &beat {
                machine.schedule(frame,end,sr,&mut events);
            } else if let Some(lanes) = rhythm {
                // Two bars of sixteenths at 120 BPM.
                let interval = sr / 8;
                let step = frame.div_ceil(interval);
                if step * interval < end {
                    for (bits, note) in lanes.iter().zip(crate::symp_faceplates::hardware::NOTES) {
                        if bits & (1 << (step % 16)) != 0 {
                            events.push(SympEvent {
                                sample_offset: (step * interval - frame) as u32,
                                kind: SympEventKind::NoteOn {
                                    note,
                                    velocity: 0.85,
                                },
                            });
                        }
                    }
                }
            } else if let Some(patterns) = native_drums {
                let interval = sr / 8;
                let step = frame.div_ceil(interval);
                let onset = step * interval;
                if onset < end {
                    let lanes = crate::symp_faceplates::swtd::drum_lanes(entry.id);
                    for (pattern, &(_, note)) in patterns.into_iter().zip(lanes) {
                        if pattern & (1 << (step % 16)) != 0 {
                            events.push(SympEvent {
                                sample_offset: (onset - frame) as u32,
                                kind: SympEventKind::NoteOn {
                                    note,
                                    velocity: if note == 42 { 0.52 } else { 0.88 },
                                },
                            });
                        }
                    }
                }
            } else if let Some(steps) = bass_steps {
                let interval = sr / 8;
                let riff = [36, 36, 48, 43, 36, 39, 36, 46, 32, 32, 44, 39, 31, 43, 34, 36];
                for step in frame / interval..=(end - 1) / interval {
                    if steps & (1 << (step % 16)) == 0 {
                        continue;
                    }
                    let note = riff[step % riff.len()];
                    let on = step * interval;
                    let off = on + interval * 3 / 4;
                    if (frame..end).contains(&on) {
                        events.push(SympEvent {
                            sample_offset: (on - frame) as u32,
                            kind: SympEventKind::NoteOn {
                                note,
                                velocity: if step % 4 == 0 { 0.98 } else { 0.68 },
                            },
                        });
                    }
                    if (frame..end).contains(&off) {
                        events.push(SympEvent {
                            sample_offset: (off - frame) as u32,
                            kind: SympEventKind::NoteOff { note },
                        });
                    }
                }
            } else {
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
    audition: &mut Vec<Audition>,
) {
    // The instrument column draws before this, every frame it is shown.
    let column = state.column_instrument.take();
    if !state.open {
        if column.is_none() {
            state.aud_note(None, project, audition);
        }
        return;
    }
    if state.web_note.is_some_and(|(track, _)| state.web_track(project) != Some(track)) {
        state.aud_note(None, project, audition);
    }
    state.ensure_loaded();
    focus_escape(ctx, state);
    let focused = state.focused;

    let mut open = state.open;
    let mut panel_drawn = state.focus_rendered_in_workspace || (column == Some(state.selected_id) && !state.capture_focus);
    let height = if matches!(state.selected_id, "org.symp.freyja" | "org.symp.halcyon" | "org.symp.hexafm" | "org.symp.riptide") {
        785.0
    } else {
        660.0
    };
    if focused && !panel_drawn && (state.capture_focus || state.focus_placement == FocusPlacement::Floating) {
        state.restore_track_params(project);
        let viewport = ctx.content_rect();
        let size = vec2(980.0, height).min(viewport.size());
        let window = egui::Window::new("Focused SYMP Instrument")
            .id(egui::Id::unique("symp_instrument_focus"))
            .title_bar(false)
            .movable(false)
            .constrain_to(viewport)
            .default_rect(Rect::from_center_size(viewport.center(), size))
            .resizable(true);
        let window = if state.capture_focus {
            window.frame(egui::Frame::new()).anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        } else {
            let window = window.frame(egui::Frame::new().fill(Color32::from_rgb(9, 11, 16)).corner_radius(6).inner_margin(4));
            if let Some(position) = state.focus_move_to.take() { window.current_pos(position) } else { window }
        };
        if let Some(shown) = window.show(ctx, |ui| {
                let drag = if state.capture_focus { None } else { focus_toolbar(ui, state, project) };
                if state.open && state.focused {
                    panel_drawn = true;
                    focused_instrument(ui, state, project, audition);
                }
                drag
            }) {
            if let Some(drag) = shown.inner.flatten() {
                if drag.dragged_by(egui::PointerButton::Primary) {
                    state.focus_move_to = Some(shown.response.rect.min + drag.drag_delta());
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    ctx.request_repaint();
                }
                if drag.drag_stopped_by(egui::PointerButton::Primary) {
                    if let Some(edge) = state.focus_workspace.zip(ctx.pointer_latest_pos()).and_then(|(workspace, pointer)| focus_edge(workspace, pointer)) {
                        state.focus_placement = edge;
                        state.focus_move_to = None;
                    }
                }
            }
        }
    } else if !focused && !panel_drawn {
    let mut studio = (*ctx.global_style()).clone();
    crate::studio_kit::apply_studio_style(&mut studio);
    egui::Window::new("Project SYMP — Pure-Rust Synth & Studio FX Suite")
        .frame(egui::Frame::window(&studio))
        .open(&mut open)
        .default_size([1180.0, height])
        .min_size([740.0, 480.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.set_style(studio.clone());
            let entry = moan_symp::find_entry(state.selected_id).unwrap_or(&CATALOG[0]);
            ui.horizontal_top(|ui| {
                // ── Left Column: Searchable Catalog Browser ──
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("SYMP RACK").font(crate::studio_kit::bold(12.0)).extra_letter_spacing(3.0).color(crate::studio_kit::INK_SOFT));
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
                            .hint_text("Search instruments and effects…")
                            .desired_width(242.0),
                    );
                    ui.add_space(4.0);

                    // Category filter wrap
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                        for &cat in CATEGORIES {
                            if crate::studio_kit::pill(ui, cat, state.category == cat, ACCENT_SYMP).clicked() {
                                state.category = cat;
                            }
                        }
                    });
                    ui.add_space(6.0);

                    let q = state.search.trim().to_lowercase();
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
                                if !matches_search(item, &q) {
                                    continue;
                                }
                                let is_sel = item.id == state.selected_id;
                                let item_theme = faceplate_for(item.id);
                                let accent = crate::symp_faceplates::swtd::panel(item.id)
                                    .map_or_else(|| c32(item_theme.primary_accent), |panel| panel.accent);
                                if draw_browser_row(ui, item, accent, is_sel) {
                                    state.selected_id = item.id;
                                }
                            }
                        });
                });

                ui.separator();

                // ── Right Column: Liquid Glass / SexOS Photoreal Hardware Faceplate ──
                ui.vertical(|ui| {
                    state.ensure_loaded();
                    state.restore_track_params(project);
                    let entry = moan_symp::find_entry(state.selected_id).unwrap_or(entry);
                    let theme = faceplate_for(entry.id);
                    egui::ScrollArea::both()
                        .id_salt(("symp-panel", entry.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            panel_drawn = true;
                            draw_hardware_faceplate(ui, ctx, state, entry, theme, project, audition, false);
                        });
                });
            });
        });
    }
    if !focused && !state.focus_rendered_in_workspace {
        state.open = open;
    }
    if !state.open || !panel_drawn {
        state.aud_note(None, project, audition);
    }
    if state.open && state.preset_browse && matches!(state.selected_id, "org.symp.freyja" | "org.symp.hexafm" | "org.symp.monolith" | "org.symp.riptide") {
        let mut browse = true;
        let title = match state.selected_id {
            "org.symp.freyja" => "Freyja Presets",
            "org.symp.hexafm" => "HexaFM Presets",
            "org.symp.monolith" => "Monolith Presets",
            _ => "Riptide Presets",
        };
        egui::Window::new(title)
            .open(&mut browse)
            .default_width(300.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(410.0).show(ui, |ui| {
                    for index in 0..state.preset_names.len() {
                        if ui.selectable_label(index == state.preset_index, &state.preset_names[index]).clicked() {
                            state.apply_preset(index);
                            state.sync_to_selected_track(project);
                            state.preset_browse = false;
                        }
                    }
                });
            });
        state.preset_browse &= browse;
    }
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
    } else if let Some(reference) = moan_symp::instrument_reference(item.id) {
        format!("{} · {}", item.category, reference.upstream)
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
    audition: &mut Vec<Audition>,
    focused: bool,
) -> Rect {
    let native_panel = crate::symp_faceplates::swtd::panel(entry.id);
    let accent = native_panel.map_or_else(|| c32(theme.primary_accent), |panel| panel.accent);
    let accent2 = c32(theme.secondary_accent);
    let bg_col = c32(theme.faceplate_bg);
    let border_glow = c32(theme.liquid_glass.border_glow);
    let wood_cheeks = native_panel.is_none() && theme.wood_cheeks;
    let is_light_chassis = native_panel.is_none()
        && matches!(theme.material, ChassisMaterial::CreamJapaneseAbs);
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

    let freyja = entry.id == "org.symp.freyja";
    let halcyon = entry.id == "org.symp.halcyon";
    let riptide = entry.id == "org.symp.riptide";
    let drum_machine = matches!(entry.id, "org.symp.drums808" | "org.symp.drums909" | "org.symp.drums606");
    let performance_deck = freyja || riptide || matches!(entry.id, "org.symp.hexafm" | "org.symp.monolith");
    let use_gpu = !focused && !performance_deck && !halcyon && native_panel.is_none() && crate::symp_gpu::is_available();
    let time_sec = ctx.input(|i| i.time) as f32;
    let interactive_or_playing = project.playing || ctx.input(|i| i.pointer.any_down());
    if use_gpu && interactive_or_playing {
        // Animate the GPU phosphor OLED/CRT scope while audio is playing or knobs are dragged;
        // silent idle scopes consume 0 background repaints.
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    let owns_chassis = performance_deck || halcyon || drum_machine || entry.id == "org.symp.virusv";
    let bare = focused && owns_chassis;
    let bg_fill = if focused {
        Color32::from_rgb(9, 11, 16)
    } else if use_gpu {
        Color32::TRANSPARENT
    } else if freyja {
        Color32::from_rgb(15, 19, 28)
    } else if native_panel.is_some() {
        Color32::from_rgb(26, 28, 33)
    } else {
        bg_col
    };
    let border_stroke = if use_gpu || bare {
        Stroke::NONE
    } else {
        Stroke::new(1.2, border_glow)
    };

    let bg_idx = ui.painter().add(Shape::Noop);

    let frame = egui::Frame::new()
        .fill(bg_fill)
        .stroke(border_stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(if bare { egui::Margin::ZERO } else { egui::Margin::symmetric(if wood_cheeks { 18 } else { 12 }, 10) });

    let resp = frame.show(ui, |ui| {
        if !focused {
        // ── Faceplate Header Bar ──
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 420.0).max(200.0));
                if native_panel.is_none() {
                    ui.label(
                        RichText::new(entry.name.to_uppercase())
                            .font(crate::studio_kit::bold(18.0))
                            .extra_letter_spacing(4.0)
                            .color(title_fg),
                    );
                }
                ui.add(egui::Label::new(
                    RichText::new(if theme.instrument_or_fx_id == entry.id {
                        theme.subtitle
                    } else {
                        entry.tagline
                    }.to_uppercase())
                    .font(crate::studio_kit::semi(9.5))
                    .extra_letter_spacing(1.8)
                    .color(sub_fg),
                ).truncate());
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::studio_kit::key_button(ui, "Focus", false, None).on_hover_text("Show only the instrument. Press Esc to return to the rack.").clicked() {
                    state.focused = true;
                }
                if entry.kind == SympKind::Instrument {
                    if crate::studio_kit::key_button(ui, "Assign to Track", true, Some(accent)).clicked() {
                        state.assign_to_selected_track(project);
                    }
                    if crate::studio_kit::key_button(ui, "Bake 4s Demo", false, Some(accent2)).clicked() {
                        state.bake_demo_to_track(project, ctx);
                    }
                } else {
                    let insert_clicked = crate::studio_kit::key_button(ui, "Insert FX on Track", true, Some(accent)).clicked();
                    if let Some(slot) = project.tracks.get_mut(project.selected_track)
                        .and_then(|t| t.inserts.iter_mut().rev().find(|i| i.symp_fx == Some(entry.id)))
                    {
                        if crate::studio_kit::key_button(ui, "Apply to last matching FX", false, None).clicked() {
                            state.write_effect_settings(slot);
                            state.last_status = Some(format!("Applied {} settings to the last matching insert.", entry.name));
                        }
                    }
                    if insert_clicked {
                        if let Some(track) = project.tracks.get_mut(project.selected_track) {
                            if track.inserts.len() < prowave_engine::MAX_INSERTS {
                                let mut insert = crate::model::Insert::new_symp_fx(entry.id);
                                state.write_effect_settings(&mut insert);
                                track.inserts.push(insert);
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

        if let Some(reference) = moan_symp::instrument_reference(entry.id) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Native interpretation").size(10.0).color(sub_fg));
                ui.hyperlink_to(reference.upstream, reference.manual_url)
                    .on_hover_text("Open the upstream instrument manual");
                if !reference.hardware.is_empty() {
                    ui.label(RichText::new(reference.hardware).size(10.0).color(sub_fg));
                }
            });
        }

        // ── Preset Selector Strip + Hero OLED Display ──
        ui.horizontal(|ui| {
            if state.preset_count > 0 {
                let cur_name = state
                    .preset_names
                    .get(state.preset_index)
                    .map(String::as_str)
                    .unwrap_or("Init")
                    .to_owned();
                let bottom = format!("{} / {}", state.preset_index + 1, state.preset_count);
                match crate::studio_kit::vfd(
                    ui,
                    460.0,
                    &format!("{:03}", state.preset_index + 1),
                    cur_name.split(" [").next().unwrap_or(&cur_name),
                    entry.category,
                    &bottom,
                    crate::studio_kit::VFD_PINK,
                ) {
                    crate::studio_kit::VfdClick::Previous => {
                        let prev = if state.preset_index == 0 { state.preset_count - 1 } else { state.preset_index - 1 };
                        state.apply_preset(prev);
                        state.sync_to_selected_track(project);
                    }
                    crate::studio_kit::VfdClick::Next => {
                        let next = (state.preset_index + 1) % state.preset_count;
                        state.apply_preset(next);
                        state.sync_to_selected_track(project);
                    }
                    crate::studio_kit::VfdClick::Name(name) => {
                        let name = name.on_hover_text("Choose a preset");
                        egui::Popup::menu(&name).show(|ui| {
                            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                                for i in 0..state.preset_count {
                                    let label = format!(
                                        "{:03}  {}",
                                        i + 1,
                                        state.preset_names.get(i).map(String::as_str).unwrap_or("Preset")
                                    );
                                    if ui.selectable_label(i == state.preset_index, label).clicked() {
                                        state.apply_preset(i);
                                        state.sync_to_selected_track(project);
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                }
            }
        });

        if entry.id == "org.symp.freyja" {
            ui.horizontal_wrapped(|ui| {
                state.freyja_patch_buttons(ui, project);
                ui.menu_button("Soundbanks", |ui| state.freyja_soundbanks(ui, project));
            });
        }
        ui.add_space(6.0);
        }

        // ── Live Rotary Knob Matrix / Bespoke Photorealistic Vector Faceplate ──
        let mut any_changed = false;
        if riptide {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("riptide_preset_index"), state.preset_index));
        }
        if state.selected_id == "org.symp.hexafm" {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("hexafm_preset_index"), state.preset_index));
        }
        if state.selected_id == "org.symp.freyja" {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("freyja_preset_index"), state.preset_index));
        }
        let preset = state.preset_names.get(state.preset_index).map(String::as_str).unwrap_or("Init");
        let freyja_deck = egui::Id::unique("freyja_deck");
        if performance_deck {
            let deck = crate::symp_faceplates::FreyjaDeck {
                preset: preset.to_owned(), bend: state.web_controls[0], modulation: state.web_controls[1],
                ..Default::default()
            };
            ui.data_mut(|data| data.insert_temp(freyja_deck, deck));
        }
        let mut analog_deck = crate::symp_faceplates::halcyon::Deck {
            preset: preset.to_owned(), index: state.preset_index,
            bend: state.web_controls[0], modulation: state.web_controls[1], ..Default::default()
        };
        let halcyon_changed = if halcyon {
            crate::symp_faceplates::halcyon::draw(ui, state.param_specs, &mut state.param_values, &mut analog_deck)
        } else { None };
        if let Some(bespoke_changed) = halcyon_changed.or_else(|| crate::symp_faceplates::draw_bespoke_faceplate(
            ui,
            entry.id,
            theme,
            preset,
            state.param_specs,
            &mut state.param_values,
            time_sec,
        )) {
            any_changed = bespoke_changed;
        } else {
            draw_hero_display(ui, theme, accent, accent2, &state.param_values, time_sec);
            ui.add_space(8.0);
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
        }

        if any_changed {
            state.sync_to_selected_track(project);
        }
        if !state.capture_focus {
            crate::symp_faceplates::hardware::rhythm_track(ui, entry.id, project);
        }

        if performance_deck {
            if let Some(deck) = ui.data_mut(|data| data.remove_temp::<crate::symp_faceplates::FreyjaDeck>(freyja_deck)) {
                state.step_preset(deck.previous, deck.next, project);
                state.preset_browse |= deck.browse;
                if !freyja {
                    state.aud_controls(deck.bend, deck.modulation, project, audition);
                } else {
                    state.web_controls = [deck.bend, deck.modulation];
                }
                let panic = riptide && ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("riptide_panic"))).unwrap_or(false);
                if panic {
                    state.aud_note(None, project, audition);
                    if let Some(track) = state.web_track(project) {
                        audition.push(Audition::Control { track, number: 120, value: 0 });
                    }
                } else {
                    state.aud_note(deck.note, project, audition);
                }
            }
        } else if halcyon && halcyon_changed.is_some() {
            state.step_preset(analog_deck.previous, analog_deck.next, project);
            if analog_deck.load { state.import_halcyon_tones(project); }
            state.aud_controls(analog_deck.bend, analog_deck.modulation, project, audition);
            state.aud_note(analog_deck.note, project, audition);
        } else {
            state.aud_note(None, project, audition);
        }

        if let Some(status) = state.last_status.as_ref().filter(|_| !focused) {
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
    } else if wood_cheeks && !bare {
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
    resp.response.rect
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
        let norm = crate::symp_faceplates::drag_position(ui,&resp,(*value-spec.min)/span,dy*sens);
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
    crate::symp_faceplates::hardware::dial(ui,center,radius,Color32::WHITE,Some(cap_fill));
    g.circle_stroke(center,radius,Stroke::new(0.6,cap_rim));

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

#[cfg(test)]
mod rack_tests {
    use super::*;

    #[test]
    fn freyja_archive_round_trip() {
        let mut rack = SympRackState::default();
        rack.selected_id = "org.symp.freyja";
        rack.ensure_loaded();
        let archive = OdinBank { patches: vec![(
            "User/Patch.odin".into(),
            moan_symp::freyja_controls::export_patch(&rack.param_values, "Patch").unwrap(),
        )] };
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), archive.encode().unwrap()).unwrap();
        let reopened = OdinBank::open(file.path()).unwrap();
        assert_eq!(reopened.patches, archive.patches);
    }
    #[test]
    fn rack_search_finds_upstream_names_and_hardware() {
        let matra = moan_symp::find_entry("org.symp.matratze").unwrap();
        assert!(matches_search(matra, "matra-4"));
        assert!(matches_search(matra, "matratze"));
        assert!(matches_search(matra, "moog matriarch"));
        assert!(!matches_search(matra, "kyra"));
        let franz = moan_symp::find_entry("org.symp.franzbaer").unwrap();
        assert!(matches_search(franz, "tanzbär"));
        assert!(matches_search(franz, "tanzbar"));
    }

    #[test]
    fn relay_preset_and_edits_reach_insert_settings() {
        let mut rack = SympRackState::default();
        rack.selected_id = "org.symp.fx.relay";
        rack.ensure_loaded();
        rack.apply_preset(3);
        rack.param_values[0] = 62.0;
        let mut insert = crate::model::Insert::new_symp_fx(rack.selected_id);
        rack.write_effect_settings(&mut insert);
        assert_eq!(insert.params[1], 1.);
        assert!((insert.params[0] - 38./57.).abs() < 1e-6);
        let mut other = crate::model::Insert::new_symp_fx("org.symp.fx.bubblegum");
        let old = other.params;
        rack.write_effect_settings(&mut other);
        assert_eq!(other.params, old);
    }
}

#[cfg(test)]
#[path = "symp_focus_tests.rs"]
mod focus_layout_tests;
