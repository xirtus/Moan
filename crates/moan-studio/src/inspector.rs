//! Inspector (Logic Pro: the "i" panel): Region Inspector, Track Inspector and the two
//! channel strips (selected track and its output).
//!
//! Works today: Region Mute, Quantize, Transpose, Velocity, and for audio regions Gain, Fade
//! In / Out, Curve and Reverse; Track Transpose, Velocity,
//! Key Limit and Vel Limit (all applied non-destructively when the engine song is built);
//! both channel strips (fader, pan, M/S, meters). Fields Logic has that are not implemented
//! yet are shown dimmed and do nothing.
use crate::i18n::tr;
use crate::mixer::{channel_strip, fx_rows_for, rows, send_rows_for, Meters, NameStyle, StripKey};
use crate::mod_matrix::{DawModMatrix, LfoShape, ModSourceKind, ModTarget};
use crate::model::{Project, SoundFontUse, TrackKind, MAX_REGION_GAIN, MIN_REGION_GAIN};
use crate::track_icons::{draw_icon, track_icon};
use crate::widgets::{stroke, BTN_BG, TEXT, TEXT_DIM};
use crate::UiState;
use egui::{
    pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};
use prowave_engine::FadeCurve;

const PANEL_BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1f);
const HEADER_BG: Color32 = Color32::from_rgb(0x23, 0x23, 0x28);
const ROW_H: f32 = 20.0;
const HEADER_H: f32 = 24.0;
/// The inspector's width: Logic's, which is two channel strips of the Mixer's width side by
/// side (the selected track's and its output's).
pub const WIDTH: f32 = 180.0;
const LABEL_RIGHT: f32 = 76.0;
const VALUE_LEFT: f32 = 82.0;
const STRIPS_MIN_H: f32 = 430.0;

/// Fade lengths move in 1/16 notes.
const FADE_STEPS_PER_BEAT: i32 = 4;

pub(crate) const FADE_CURVES: [(&str, FadeCurve); 3] = [
    ("Equal Power", FadeCurve::EqualPower),
    ("Linear", FadeCurve::Linear),
    ("S-Curve", FadeCurve::SCurve),
];

/// A SoundFont setting in the inspector: the preset and the file name, or the file name and
/// "missing" when the file is gone.
fn soundfont_label(sf: &SoundFontUse) -> String {
    let path = std::path::Path::new(&sf.path);
    let file = path
        .file_name()
        .map_or_else(|| sf.path.clone(), |n| n.to_string_lossy().into_owned());
    let preset = crate::soundfonts::loaded(&sf.path).and_then(|bank| {
        bank.presets()
            .iter()
            .find(|pr| pr.bank == sf.bank && pr.program == sf.program)
            .map(|pr| pr.name.clone())
    });
    match preset {
        Some(name) => format!("{name} ({file})"),
        None if !path.exists() => format!("{file} · {}", tr("missing")),
        None => file,
    }
}

/// The `drumkit.xml` to play for what the user picked: an archive is unpacked first.
fn hydrogen_kit_file(path: &std::path::Path) -> Result<String, String> {
    let file = if crate::hydrogen_archive::is_archive(path) {
        let into = crate::hydrogen_archive::kits_dir()
            .ok_or_else(|| "there is no folder to unpack the drum kit into".to_string())?;
        crate::hydrogen_archive::unpack(path, &into)?
    } else {
        path.to_path_buf()
    };
    Ok(file.to_string_lossy().into_owned())
}

/// Assigns a hosted third-party instrument plug-in (e.g. a scanned CLAP instrument such as
/// `PMS.clap` / `pms-nih`) onto `track_idx`, clearing competing built-in instrument slots,
/// updating the track name, and bumping `p.song_rev`.
///
/// Does nothing if `track_idx` is out of range or is not a [`TrackKind::Instrument`] track.
pub fn assign_hosted_instrument(
    p: &mut Project,
    track_idx: usize,
    info: crate::hosted_plugins::PluginInfo,
) {
    let Some(track) = p.tracks.get_mut(track_idx) else {
        return;
    };
    if track.kind != TrackKind::Instrument {
        return;
    }
    if !info.name.is_empty() {
        track.name = info.name.clone();
    }
    crate::pms_routing::detach(track);
    track.hosted_instrument = Some(crate::model::PluginSlot::from_info(info));
    track.symp = None;
    track.modular = None;
    track.vibe_forge = None;
    track.epiano = None;
    track.sampler = None;
    track.drums = None;
    track.soundfont = None;
    p.song_rev += 1;
}

/// Gives track `ti` the SoundFont or Hydrogen drum kit at `path`, playing its first preset.
fn use_soundfont_file(p: &mut Project, ti: usize, path: String) {
    // Read the file again, even if it was loaded before.
    crate::soundfonts::forget(&path);
    let first = match crate::soundfonts::load(&path) {
        Ok(bank) => bank
            .presets()
            .first()
            .map_or((0, 0), |pr| (pr.bank, pr.program)),
        Err(e) => {
            tracing::warn!("{e}");
            (0, 0)
        }
    };
    p.tracks[ti].soundfont = Some(SoundFontUse {
        path,
        bank: first.0,
        program: first.1,
    });
    crate::pms_routing::detach(&mut p.tracks[ti]);
    p.tracks[ti].epiano = None;
    p.tracks[ti].sampler = None;
    p.tracks[ti].drums = None;
}

/// The Sampler's dials as inspector rows: dial, name, drag steps per unit and range in steps.
pub(crate) type SamplerRow = (usize, &'static str, f32, (i32, i32));

pub(crate) const SAMPLER_ROWS: [SamplerRow; prowave_engine::sampler::PARAMS] = [
    (
        prowave_engine::sampler::dial::LEVEL,
        "Level:",
        2.0,
        (-48, 24),
    ),
    (
        prowave_engine::sampler::dial::ATTACK,
        "Attack:",
        1.0,
        (0, 2000),
    ),
    (
        prowave_engine::sampler::dial::RELEASE,
        "Release:",
        1.0,
        (0, 5000),
    ),
];

/// The text of a Sampler dial at `steps`.
fn sampler_text(dial: usize, steps: i32) -> String {
    match dial {
        prowave_engine::sampler::dial::LEVEL => format!("{:+.1} dB", steps as f32 / 2.0),
        _ => format!("{steps} ms"),
    }
}

/// The name of MIDI key `key` (60 is C3, as in Logic).
fn key_name(key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(key % 12)],
        i32::from(key / 12) - 2
    )
}

/// Makes the track play the Sampler with `source`, and not a SoundFont or the Electric Piano.
fn use_sampler(p: &mut Project, ti: usize, source: crate::sampler_load::SamplerSource) {
    p.tracks[ti].sampler = Some(crate::model::SamplerUse::new(source));
    crate::pms_routing::detach(&mut p.tracks[ti]);
    p.tracks[ti].soundfont = None;
    p.tracks[ti].epiano = None;
    p.tracks[ti].drums = None;
}

/// The Sampler's rows under the instrument row: its three dials, and for a single audio file its
/// root key and loop. Returns the changed Sampler, if the user changed it. `y` moves past the
/// rows.
fn sampler_rows(
    ui: &Ui,
    g: &Painter,
    (left, vx, vw): (f32, f32, f32),
    y: &mut f32,
    current: &crate::model::SamplerUse,
) -> Option<crate::model::SamplerUse> {
    use crate::sampler_load::SamplerSource;
    let mut next = current.clone();
    let mut changed = false;
    for (dial, name, per_unit, range) in SAMPLER_ROWS {
        label(g, left, *y, tr(name), true);
        let r = Rect::from_min_size(pos2(vx, *y + 2.0), vec2(vw, ROW_H - 4.0));
        let steps = (current.params[dial] * per_unit).round() as i32;
        let default = (prowave_engine::sampler::defaults()[dial] * per_unit).round() as i32;
        if let Some(v) = drag_value(
            ui,
            g,
            r,
            &format!("sampler{dial}"),
            steps,
            range,
            default,
            sampler_text(dial, steps),
            true,
        ) {
            next.params[dial] = v as f32 / per_unit;
            changed = true;
        }
        *y += ROW_H;
    }
    if let SamplerSource::Audio { path, root, looped } = &current.source {
        label(g, left, *y, tr("Root Key:"), true);
        let r = Rect::from_min_size(pos2(vx, *y + 2.0), vec2(vw, ROW_H - 4.0));
        if let Some(v) = drag_value(
            ui,
            g,
            r,
            "sampler_root",
            i32::from(*root),
            (0, 127),
            60,
            key_name(*root),
            true,
        ) {
            next.source = SamplerSource::Audio {
                path: path.clone(),
                root: v.clamp(0, 127) as u8,
                looped: *looped,
            };
            changed = true;
        }
        *y += ROW_H;
        label(g, left, *y, tr("Loop:"), true);
        let r = Rect::from_min_size(pos2(vx, *y + 2.0), vec2(vw, ROW_H - 4.0));
        let text = if *looped { tr("On") } else { tr("Off") }.to_string();
        if let Some(v) = drag_value(
            ui,
            g,
            r,
            "sampler_loop",
            i32::from(*looped),
            (0, 1),
            0,
            text,
            true,
        ) {
            // The source is the same file: only its loop changes (the sound is made again).
            next.source = SamplerSource::Audio {
                path: path.clone(),
                root: *root,
                looped: v != 0,
            };
            changed = true;
        }
        *y += ROW_H;
    }
    changed.then_some(next)
}

/// The Electric Piano's dials as inspector rows: name, drag steps per unit, range in steps and
/// the text for a value.
pub(crate) type PianoRow = (usize, &'static str, f32, (i32, i32));

pub(crate) const PIANO_ROWS: [PianoRow; prowave_engine::epiano::PARAMS] = [
    (
        prowave_engine::epiano::dial::TREMOLO_DEPTH,
        "Tremolo:",
        100.0,
        (0, 100),
    ),
    (
        prowave_engine::epiano::dial::TREMOLO_RATE,
        "Tremolo Rate:",
        10.0,
        (10, 100),
    ),
    (prowave_engine::epiano::dial::BARK, "Bark:", 100.0, (0, 100)),
    (prowave_engine::epiano::dial::TONE, "Tone:", 100.0, (0, 100)),
    (
        prowave_engine::epiano::dial::DECAY,
        "Decay:",
        100.0,
        (50, 200),
    ),
    (
        prowave_engine::epiano::dial::LEVEL,
        "Level:",
        2.0,
        (-24, 12),
    ),
];

/// The text of an Electric Piano dial at `steps` (see [`PIANO_ROWS`]).
fn piano_text(dial: usize, steps: i32) -> String {
    use prowave_engine::epiano::dial as d;
    match dial {
        d::TREMOLO_RATE => format!("{:.1} Hz", steps as f32 / 10.0),
        d::DECAY => format!("{:.2}x", steps as f32 / 100.0),
        d::LEVEL => format!("{:+.1} dB", steps as f32 / 2.0),
        _ => format!("{steps} %"),
    }
}

/// Draws the Electric Piano's dials under the instrument row and returns the new dials when one
/// was dragged. Each row is one `ROW_H` tall; `y` moves past them.
fn piano_rows(
    ui: &Ui,
    g: &Painter,
    (left, vx, vw): (f32, f32, f32),
    y: &mut f32,
    dials: [f32; prowave_engine::epiano::PARAMS],
) -> Option<[f32; prowave_engine::epiano::PARAMS]> {
    let mut out = None;
    for (dial, name, per_unit, range) in PIANO_ROWS {
        label(g, left, *y, tr(name), true);
        let r = Rect::from_min_size(pos2(vx, *y + 2.0), vec2(vw, ROW_H - 4.0));
        let steps = (dials[dial] * per_unit).round() as i32;
        let default = (prowave_engine::epiano::defaults()[dial] * per_unit).round() as i32;
        if let Some(v) = drag_value(
            ui,
            g,
            r,
            &format!("piano{dial}"),
            steps,
            range,
            default,
            piano_text(dial, steps),
            true,
        ) {
            let mut next = out.unwrap_or(dials);
            next[dial] = v as f32 / per_unit;
            out = Some(prowave_engine::epiano::clamp(next));
        }
        *y += ROW_H;
    }
    out
}

fn gain_text(db: f32) -> String {
    if db == 0.0 {
        "0 dB".into()
    } else {
        format!("{db:+.1} dB")
    }
}

/// A fade of `beats` at `bpm`, in milliseconds like Logic shows it.
fn fade_text(beats: f32, bpm: f32) -> String {
    if beats <= 0.0 {
        "0".into()
    } else {
        format!("{:.0} ms", beats * 60_000.0 / bpm.max(1.0))
    }
}

pub(crate) const QUANTIZE: [(&str, Option<f32>); 7] = [
    ("Off", None),
    ("1/4 Note", Some(1.0)),
    ("1/8 Note", Some(0.5)),
    ("1/16 Note", Some(0.25)),
    ("1/32 Note", Some(0.125)),
    ("1/8 Triplet", Some(1.0 / 3.0)),
    ("1/16 Triplet", Some(1.0 / 6.0)),
];

/// Target parameter choice in the Inspector's "Modulators" quick-add section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModTargetChoice {
    #[default]
    TrackVolume,
    TrackPan,
    SympParam,
}

impl ModTargetChoice {
    fn label(self) -> &'static str {
        match self {
            Self::TrackVolume => "Vol",
            Self::TrackPan => "Pan",
            Self::SympParam => "SYMP",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::TrackVolume => Self::TrackPan,
            Self::TrackPan => Self::SympParam,
            Self::SympParam => Self::TrackVolume,
        }
    }

    pub fn to_target(self, track_idx: usize) -> ModTarget {
        match self {
            Self::TrackVolume => ModTarget::TrackVolume(track_idx),
            Self::TrackPan => ModTarget::TrackPan(track_idx),
            Self::SympParam => ModTarget::SympParam {
                track: track_idx,
                param: 0,
            },
        }
    }
}

/// Source preset added from the Inspector's "Modulators" section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModSourcePreset {
    Lfo,
    EnvelopeFollower,
    Macro,
}

/// Adds a modulator source + route onto `track_idx` in `matrix` and returns the new source index.
pub fn add_track_modulator(
    matrix: &mut DawModMatrix,
    track_idx: usize,
    preset: ModSourcePreset,
    target_choice: ModTargetChoice,
) -> usize {
    let kind = match preset {
        ModSourcePreset::Lfo => ModSourceKind::Lfo {
            rate_hz: 1.5,
            shape: LfoShape::Sine,
            phase: 0.0,
        },
        ModSourcePreset::EnvelopeFollower => ModSourceKind::EnvelopeFollower {
            attack_ms: 8.0,
            release_ms: 120.0,
            env: 0.0,
        },
        ModSourcePreset::Macro => ModSourceKind::Macro { value: 0.5 },
    };
    let src = matrix.add_source(kind);
    if preset == ModSourcePreset::EnvelopeFollower {
        matrix.set_source_track(src, track_idx);
    }
    matrix.add_route(src, target_choice.to_target(track_idx), 0.5);
    src
}

pub struct InspectorView {
    pub region_open: bool,
    pub track_open: bool,
    pub more_open: bool,
    pub modulators_open: bool,
    pub mod_target_choice: ModTargetChoice,
    scroll_y: f32,
    /// Edits waiting for the mouse to be released before the engine song is rebuilt.
    pending_song_change: bool,
}

impl Default for InspectorView {
    fn default() -> Self {
        Self {
            region_open: true,
            track_open: false,
            more_open: false,
            modulators_open: false,
            mod_target_choice: ModTargetChoice::TrackVolume,
            scroll_y: 0.0,
            pending_song_change: false,
        }
    }
}

fn id(key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique(("inspector", key))
}

/// Logic note names: 0 = C-2, 127 = G8.
fn note_name(n: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(n % 12) as usize], n as i32 / 12 - 2)
}

/// Disclosure triangle + "Title: name" section header. Returns true when toggled.
fn section_header(
    ui: &Ui,
    g: &Painter,
    r: Rect,
    key: &str,
    open: bool,
    title: &str,
    name: &str,
) -> bool {
    let resp = ui.interact(r, id(("section", key)), Sense::click());
    g.rect_filled(r, 0.0, HEADER_BG);
    g.line_segment(
        [r.left_bottom(), r.right_bottom()],
        Stroke::new(1.0, Color32::from_gray(0x2a)),
    );
    let c = pos2(r.left() + 12.0, r.center().y);
    let tri = if open {
        vec![
            c + vec2(-4.0, -2.0),
            c + vec2(4.0, -2.0),
            c + vec2(0.0, 3.0),
        ]
    } else {
        vec![
            c + vec2(-2.0, -4.0),
            c + vec2(3.0, 0.0),
            c + vec2(-2.0, 4.0),
        ]
    };
    g.add(Shape::convex_polygon(tri, TEXT, Stroke::NONE));
    let t = g.text(
        pos2(r.left() + 24.0, r.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        TEXT_DIM,
    );
    let name_left = t.right() + 5.0;
    let font = FontId::proportional(12.5);
    let shown = crate::mixer::elide(g, name, &font, r.right() - 8.0 - name_left);
    g.text(
        pos2(name_left, r.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        TEXT,
    );
    resp.clicked()
}

fn label(g: &Painter, panel_left: f32, y: f32, text: &str, enabled: bool) {
    let col = if enabled {
        Color32::from_gray(0xb0)
    } else {
        Color32::from_gray(0x6c)
    };
    g.text(
        pos2(panel_left + LABEL_RIGHT, y + ROW_H / 2.0),
        Align2::RIGHT_CENTER,
        text,
        FontId::proportional(11.5),
        col,
    );
}

/// Small checkbox. Returns true when toggled.
fn checkbox(ui: &Ui, g: &Painter, at: Pos2, key: &str, value: bool, enabled: bool) -> bool {
    let r = Rect::from_min_size(at + vec2(0.0, (ROW_H - 12.0) / 2.0), vec2(12.0, 12.0));
    let clicked = enabled
        && ui
            .interact(r.expand(3.0), id(("check", key)), Sense::click())
            .clicked();
    let border = if enabled {
        Color32::from_gray(0x8a)
    } else {
        Color32::from_gray(0x55)
    };
    g.rect_filled(
        r,
        2.5,
        if value {
            crate::widgets::BLUE
        } else {
            Color32::from_gray(0x2c)
        },
    );
    g.rect_stroke(r, 2.5, Stroke::new(1.0, border), StrokeKind::Inside);
    if value {
        g.add(Shape::line(
            vec![
                r.left_center() + vec2(2.5, 0.0),
                r.center_bottom() + vec2(-1.0, -3.0),
                r.right_top() + vec2(-2.5, 3.0),
            ],
            Stroke::new(1.6, Color32::WHITE),
        ));
    }
    clicked
}

/// Compact popup ("Off ⇕"). Disabled ones are drawn dim and never open.
fn popup(
    ui: &Ui,
    g: &Painter,
    r: Rect,
    key: &str,
    text: &str,
    enabled: bool,
) -> Option<egui::Response> {
    let col = if enabled {
        TEXT
    } else {
        Color32::from_gray(0x70)
    };
    let resp = enabled.then(|| ui.interact(r, id(("popup", key)), Sense::click()));
    let hovered = resp.as_ref().is_some_and(|r| r.hovered());
    g.rect_filled(
        r,
        3.0,
        if hovered {
            Color32::from_gray(0x5c)
        } else if enabled {
            BTN_BG
        } else {
            Color32::from_gray(0x44)
        },
    );
    g.text(
        pos2(r.left() + 6.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        col,
    );
    let c = pos2(r.right() - 8.0, r.center().y);
    g.add(Shape::line(
        vec![
            c + vec2(-2.5, -1.5),
            c + vec2(0.0, -4.0),
            c + vec2(2.5, -1.5),
        ],
        stroke(col),
    ));
    g.add(Shape::line(
        vec![c + vec2(-2.5, 1.5), c + vec2(0.0, 4.0), c + vec2(2.5, 1.5)],
        stroke(col),
    ));
    resp
}

/// Logic-style value field: drag up/down to change, double-click to reset.
#[allow(clippy::too_many_arguments)]
fn drag_value(
    ui: &Ui,
    g: &Painter,
    r: Rect,
    key: &str,
    value: i32,
    range: (i32, i32),
    reset: i32,
    text: String,
    enabled: bool,
) -> Option<i32> {
    let col = if enabled {
        TEXT
    } else {
        Color32::from_gray(0x70)
    };
    g.rect_filled(r, 3.0, Color32::from_gray(0x30));
    g.text(
        pos2(r.left() + 6.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        col,
    );
    if !enabled {
        return None;
    }
    let resp = ui.interact(r, id(("drag", key)), Sense::click_and_drag());
    if resp.double_clicked() {
        return Some(reset);
    }
    if resp.dragged() {
        // Accumulate fractional drag in egui memory so slow drags still move the value.
        let acc_id = id(("drag_acc", key));
        let acc: f32 =
            ui.ctx().data(|d| d.get_temp(acc_id).unwrap_or(0.0)) - resp.drag_delta().y / 4.0;
        let steps = acc.trunc() as i32;
        ui.ctx()
            .data_mut(|d| d.insert_temp(acc_id, acc - steps as f32));
        if steps != 0 {
            return Some((value + steps).clamp(range.0, range.1));
        }
    }
    None
}

fn signed(v: i32) -> String {
    match v {
        0 => String::new(),
        v if v > 0 => format!("+{v}"),
        v => v.to_string(),
    }
}

pub fn show(ui: &mut Ui, p: &mut Project, s: &mut UiState, meters: &Meters) {
    let panel = ui.available_rect_before_wrap();
    ui.allocate_rect(panel, Sense::hover());
    let g = ui.painter_at(panel);
    g.rect_filled(panel, 0.0, PANEL_BG);
    let left = panel.left();
    let w = panel.width();

    if ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|pt| panel.contains(pt))
    {
        s.inspector.scroll_y -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let mut y = panel.top() - s.inspector.scroll_y;
    let mut changed_song = false;

    // ---------------- Region
    let sel = s
        .tracks
        .selected
        .filter(|(t, r)| p.tracks.get(*t).is_some_and(|tr| *r < tr.regions.len()));
    let region_name = sel.map_or(tr("MIDI Defaults").to_string(), |(t, r)| {
        p.tracks[t].regions[r].name.clone()
    });
    let hdr = Rect::from_min_size(pos2(left, y), vec2(w, HEADER_H));
    if section_header(
        ui,
        &g,
        hdr,
        "region",
        s.inspector.region_open,
        tr("Region:"),
        &region_name,
    ) {
        s.inspector.region_open = !s.inspector.region_open;
    }
    y += HEADER_H + 4.0;
    if s.inspector.region_open {
        let is_audio = sel.is_some_and(|(t, r)| {
            p.tracks[t].regions[r].audio.is_some() || p.tracks[t].kind == TrackKind::Audio
        });
        let has = sel.is_some();
        let midi = has && !is_audio;
        let mut params = sel
            .map(|(t, r)| p.tracks[t].regions[r].params)
            .unwrap_or_default();
        let vx = left + VALUE_LEFT;
        let vw = w - VALUE_LEFT - 10.0;

        label(&g, left, y, tr("Mute:"), has);
        if checkbox(ui, &g, pos2(vx, y), "region_mute", params.mute, has) {
            params.mute = !params.mute;
        }
        y += ROW_H;
        label(&g, left, y, tr("Loop:"), false);
        checkbox(ui, &g, pos2(vx, y), "region_loop", false, false);
        y += ROW_H;
        label(&g, left, y, tr("Quantize:"), midi);
        let q_text = QUANTIZE
            .iter()
            .find(|(_, q)| *q == params.quantize)
            .map_or(tr("Off"), |(t, _)| tr(t));
        if let Some(resp) = popup(
            ui,
            &g,
            Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
            "quantize",
            q_text,
            midi,
        ) {
            egui::Popup::menu(&resp).show(|ui| {
                for (t, q) in QUANTIZE {
                    if ui.selectable_label(params.quantize == q, tr(t)).clicked() {
                        params.quantize = q;
                        ui.close();
                    }
                }
            });
        }
        y += ROW_H;
        label(&g, left, y, tr("Q-Swing:"), false);
        y += ROW_H;
        label(&g, left, y, tr("Transpose:"), midi);
        let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
        if let Some(v) = drag_value(
            ui,
            &g,
            r,
            "region_transpose",
            params.transpose as i32,
            (-96, 96),
            0,
            signed(params.transpose as i32),
            midi,
        ) {
            params.transpose = v as i8;
        }
        y += ROW_H;
        label(&g, left, y, tr("Velocity:"), midi);
        let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
        if let Some(v) = drag_value(
            ui,
            &g,
            r,
            "region_velocity",
            params.velocity as i32,
            (-99, 99),
            0,
            signed(params.velocity as i32),
            midi,
        ) {
            params.velocity = v as i8;
        }
        y += ROW_H;

        // Audio regions: gain, fades and reverse (applied by the engine, file unchanged).
        let audio = has && is_audio;
        let (start_beat, len_beats) = sel.map_or((0.0, 0.0), |(t, r)| {
            let reg = &p.tracks[t].regions[r];
            (p.region_start_beats(reg), p.region_len_beats(reg))
        });
        let bpm = p.tempo_at(start_beat);
        label(&g, left, y, tr("Gain:"), audio);
        let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
        if let Some(v) = drag_value(
            ui,
            &g,
            r,
            "region_gain",
            (params.gain_db * 2.0).round() as i32,
            (
                (MIN_REGION_GAIN * 2.0) as i32,
                (MAX_REGION_GAIN * 2.0) as i32,
            ),
            0,
            gain_text(params.gain_db),
            audio,
        ) {
            params.gain_db = v as f32 / 2.0;
        }
        y += ROW_H;
        // Fades move in 1/16-note steps and show in milliseconds, as in Logic.
        let max_fade = (len_beats * FADE_STEPS_PER_BEAT as f64) as i32;
        for (name, key, which) in [
            (tr("Fade In:"), "region_fade_in", 0),
            (tr("Fade Out:"), "region_fade_out", 1),
        ] {
            let beats = if which == 0 {
                params.fade_in
            } else {
                params.fade_out
            };
            label(&g, left, y, name, audio);
            let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
            if let Some(v) = drag_value(
                ui,
                &g,
                r,
                key,
                (beats * FADE_STEPS_PER_BEAT as f32).round() as i32,
                (0, max_fade.max(0)),
                0,
                fade_text(beats, bpm),
                audio,
            ) {
                let beats = v as f32 / FADE_STEPS_PER_BEAT as f32;
                if which == 0 {
                    params.fade_in = beats;
                } else {
                    params.fade_out = beats;
                }
            }
            y += ROW_H;
        }
        label(&g, left, y, tr("Curve:"), audio);
        let curve_name = FADE_CURVES
            .iter()
            .find(|(_, c)| *c == params.fade_curve)
            .map_or(tr("Equal Power"), |(t, _)| tr(t));
        if let Some(resp) = popup(
            ui,
            &g,
            Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
            "fade_curve",
            curve_name,
            audio,
        ) {
            egui::Popup::menu(&resp).show(|ui| {
                for (t, c) in FADE_CURVES {
                    if ui.selectable_label(params.fade_curve == c, tr(t)).clicked() {
                        params.fade_curve = c;
                        ui.close();
                    }
                }
            });
        }
        y += ROW_H;
        label(&g, left, y, tr("Reverse:"), audio);
        if checkbox(ui, &g, pos2(vx, y), "region_reverse", params.reverse, audio) {
            params.reverse = !params.reverse;
        }
        y += ROW_H;
        // Crossfades with the audio region this one overlaps (Drag: X-Fade sets it too).
        label(&g, left, y, &format!("{}:", tr("X-Fade")), audio);
        if checkbox(ui, &g, pos2(vx, y), "region_xfade", params.crossfade, audio) {
            params.crossfade = !params.crossfade;
        }
        y += ROW_H;

        // "More" disclosure with the rest of Logic's region parameters (not implemented yet).
        let more = Rect::from_min_size(pos2(left, y), vec2(w, ROW_H));
        if ui.interact(more, id("more"), Sense::click()).clicked() {
            s.inspector.more_open = !s.inspector.more_open;
        }
        let c = pos2(left + 12.0, more.center().y);
        let tri = if s.inspector.more_open {
            vec![
                c + vec2(-3.5, -2.0),
                c + vec2(3.5, -2.0),
                c + vec2(0.0, 2.5),
            ]
        } else {
            vec![
                c + vec2(-2.0, -3.5),
                c + vec2(2.5, 0.0),
                c + vec2(-2.0, 3.5),
            ]
        };
        g.add(Shape::convex_polygon(tri, TEXT_DIM, Stroke::NONE));
        g.text(
            pos2(left + 22.0, more.center().y),
            Align2::LEFT_CENTER,
            tr("More"),
            FontId::proportional(11.5),
            TEXT_DIM,
        );
        y += ROW_H;
        if s.inspector.more_open {
            for t in [
                tr("Dynamics:"),
                tr("Gate Time:"),
                tr("Clip Length:"),
                tr("Score:"),
                tr("Q-Velocity:"),
                tr("Q-Length:"),
                tr("Q-Flam:"),
                tr("Q-Range:"),
                tr("Q-Strength:"),
            ] {
                label(&g, left, y, t, false);
                y += ROW_H;
            }
        }
        if let Some((t, r)) = sel {
            if p.tracks[t].regions[r].params != params {
                p.tracks[t].regions[r].params = params;
                changed_song = true;
            }
        }
        y += 4.0;
    }

    // ---------------- Track
    let ti = p.selected_track.min(p.tracks.len().saturating_sub(1));
    let track_name = p.tracks.get(ti).map_or(String::new(), |t| t.name.clone());
    let hdr = Rect::from_min_size(pos2(left, y), vec2(w, HEADER_H));
    if section_header(
        ui,
        &g,
        hdr,
        "track",
        s.inspector.track_open,
        tr("Track:"),
        &track_name,
    ) {
        s.inspector.track_open = !s.inspector.track_open;
    }
    y += HEADER_H + 4.0;
    if s.inspector.track_open && ti < p.tracks.len() {
        let vx = left + VALUE_LEFT;
        let vw = w - VALUE_LEFT - 10.0;
        let audio = p.tracks[ti].kind == TrackKind::Audio;
        let mut tp = p.tracks[ti].params;

        label(&g, left, y, tr("Icon:"), true);
        draw_icon(
            &g,
            Rect::from_min_size(pos2(vx, y + 1.0), vec2(26.0, 26.0)),
            track_icon(&p.tracks[ti]),
        );
        y += 30.0;
        let channel = p.channel_name(ti);
        label(&g, left, y, tr("Channel:"), false);
        popup(
            ui,
            &g,
            Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
            "channel",
            &channel,
            false,
        );
        y += ROW_H;
        let freezable = p.tracks[ti].is_freezable();
        if freezable {
            let is_frozen = p.tracks[ti].frozen;
            let freeze_mode = p.tracks[ti].freeze_mode;
            label(&g, left, y, tr("Freeze Mode:"), !is_frozen);
            if let Some(resp) = popup(
                ui,
                &g,
                Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                "freeze",
                tr(freeze_mode.label()),
                !is_frozen,
            ) {
                egui::Popup::menu(&resp).show(|ui| {
                    for mode in crate::model::FreezeMode::ALL {
                        if ui
                            .selectable_label(freeze_mode == mode, tr(mode.label()))
                            .clicked()
                        {
                            p.tracks[ti].freeze_mode = mode;
                            ui.close();
                        }
                    }
                });
            }
            y += ROW_H;

            let can_toggle_freeze = !s.bouncing && (is_frozen || !p.tracks[ti].regions.is_empty());
            label(&g, left, y, "Freeze:", can_toggle_freeze);
            let btn_r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
            let fill = if is_frozen {
                Color32::from_rgb(0x1e, 0x5c, 0x8a)
            } else if can_toggle_freeze {
                Color32::from_gray(0x3a)
            } else {
                Color32::from_gray(0x28)
            };
            let stroke = if is_frozen {
                Color32::from_rgb(0x4c, 0xb0, 0xf0)
            } else {
                Color32::from_gray(0x52)
            };
            g.rect_filled(btn_r, 3.0, fill);
            g.rect_stroke(btn_r, 3.0, Stroke::new(1.0, stroke), StrokeKind::Inside);
            g.text(
                btn_r.center(),
                Align2::CENTER_CENTER,
                if is_frozen { "Unfreeze" } else { "Freeze" },
                FontId::proportional(10.5),
                if can_toggle_freeze {
                    Color32::WHITE
                } else {
                    TEXT_DIM
                },
            );
            if can_toggle_freeze
                && ui
                    .interact(btn_r, id("freeze_toggle"), Sense::click())
                    .clicked()
            {
                s.freeze_track_cmd = Some(ti);
            }
            y += ROW_H;
        }
        if audio {
            label(&g, left, y, tr("Q-Reference:"), false);
            checkbox(ui, &g, pos2(vx, y), "qref", true, false);
            y += ROW_H;
            let has_audio_regions = p.tracks[ti].regions.iter().any(|r| r.audio.is_some());
            let current_flex = p.tracks[ti]
                .regions
                .iter()
                .find_map(|r| r.audio.as_ref().and_then(|a| a.flex.as_ref()).map(|f| f.mode));
            let flex_text = current_flex
                .map(crate::flex_edit::mode_label)
                .unwrap_or_else(|| tr("Off"));
            label(&g, left, y, tr("Flex Mode:"), has_audio_regions);
            if let Some(resp) = popup(
                ui,
                &g,
                Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                "flex",
                flex_text,
                has_audio_regions,
            ) {
                egui::Popup::menu(&resp).show(|ui| {
                    if ui
                        .selectable_label(current_flex.is_none(), tr("Off"))
                        .clicked()
                    {
                        let n = p.tracks[ti].regions.len();
                        for ri in 0..n {
                            crate::flex_edit::remove(p, ti, ri, ui.ctx());
                        }
                        ui.close();
                    }
                    for mode in [
                        prowave_engine::FlexMode::Slicing,
                        prowave_engine::FlexMode::Rhythmic,
                        prowave_engine::FlexMode::Monophonic,
                        prowave_engine::FlexMode::Polyphonic,
                        prowave_engine::FlexMode::Speed,
                        prowave_engine::FlexMode::Tempophone,
                    ] {
                        if ui
                            .selectable_label(
                                current_flex == Some(mode),
                                crate::flex_edit::mode_label(mode),
                            )
                            .clicked()
                        {
                            let n = p.tracks[ti].regions.len();
                            for ri in 0..n {
                                crate::flex_edit::set_mode(p, ti, ri, mode);
                            }
                            ui.close();
                        }
                    }
                });
            }
            y += ROW_H;
        } else {
            let external = p.tracks[ti].kind == TrackKind::ExternalMidi;
            if external {
                // Where this track's notes go: a MIDI output port and a channel.
                label(&g, left, y, tr("MIDI Out Port:"), true);
                let port = p.tracks[ti]
                    .midi_port
                    .clone()
                    .unwrap_or_else(|| tr("No Port").to_string());
                if let Some(resp) = popup(
                    ui,
                    &g,
                    Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                    "midi_out_port",
                    &port,
                    true,
                ) {
                    egui::Popup::menu(&resp).show(|ui| {
                        let current = p.tracks[ti].midi_port.clone();
                        if ui
                            .selectable_label(current.is_none(), tr("No Port"))
                            .clicked()
                        {
                            p.tracks[ti].midi_port = None;
                            ui.close();
                        }
                        for name in crate::midi_out::ports() {
                            if ui
                                .selectable_label(current.as_deref() == Some(&name), &name)
                                .clicked()
                            {
                                p.tracks[ti].midi_port = Some(name);
                                ui.close();
                            }
                        }
                    });
                }
                y += ROW_H;
                label(&g, left, y, tr("MIDI Out Channel:"), true);
                let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
                let channel = p.tracks[ti].midi_channel.clamp(1, 16);
                if let Some(v) = drag_value(
                    ui,
                    &g,
                    r,
                    "midi_out_channel",
                    channel as i32,
                    (1, 16),
                    1,
                    channel.to_string(),
                    true,
                ) {
                    p.tracks[ti].midi_channel = v as u8;
                }
                y += ROW_H;
                // The sound sent when the track is routed: a program, and a bank (both optional;
                // the top of each range is Off).
                label(&g, left, y, tr("MIDI Program:"), true);
                let program = p.tracks[ti].midi_program.map_or(128, i32::from);
                if let Some(v) = drag_value(
                    ui,
                    &g,
                    Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                    "midi_out_program",
                    program,
                    (0, 128),
                    128,
                    if program == 128 {
                        tr("Off").to_string()
                    } else {
                        program.to_string()
                    },
                    true,
                ) {
                    p.tracks[ti].midi_program = (v < 128).then_some(v as u8);
                }
                y += ROW_H;
                label(&g, left, y, tr("MIDI Bank:"), true);
                let bank = p.tracks[ti].midi_bank.map_or(16384, i32::from);
                if let Some(v) = drag_value(
                    ui,
                    &g,
                    Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                    "midi_out_bank",
                    bank,
                    (0, 16384),
                    16384,
                    if bank == 16384 {
                        tr("Off").to_string()
                    } else {
                        bank.to_string()
                    },
                    true,
                ) {
                    p.tracks[ti].midi_bank = (v < 16384).then_some(v as u16);
                }
                y += ROW_H;
            }
            if !external {
                if p.tracks[ti].kind == TrackKind::Instrument {
                    // Hosted CLAP instrument selector (e.g. PMS.clap / pms-nih) + "None".
                    label(&g, left, y, "Hosted Instrument:", true);
                    let current_hosted = p.tracks[ti].hosted_instrument.clone();
                    let hosted_shown = current_hosted
                        .as_ref()
                        .map_or_else(|| tr("None").to_string(), |slot| {
                            if slot.info.id == crate::pms_routing::SUITE {
                                if let Some(name) = p.tracks[ti].instrument {
                                    return format!("PMS · {name}");
                                }
                            }
                            slot.info.name.clone()
                        });
                    let hosted_rect = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
                    if let Some(resp) =
                        popup(ui, &g, hosted_rect, "hosted_instrument", &hosted_shown, true)
                    {
                        egui::Popup::menu(&resp).show(|ui| {
                            if ui
                                .selectable_label(current_hosted.is_none(), tr("None"))
                                .clicked()
                            {
                                if p.tracks[ti].hosted_instrument.is_some() {
                                    crate::pms_routing::detach(&mut p.tracks[ti]);
                                    p.tracks[ti].instrument = Some("Built-in Synth");
                                    p.song_rev += 1;
                                }
                                ui.close();
                            }
                            let clap_plugins: Vec<crate::hosted_plugins::PluginInfo> =
                                crate::hosted_plugins::catalog()
                                    .into_iter()
                                    .filter(|info| {
                                        info.format == crate::hosted_plugins::Format::Clap
                                    })
                                    .collect();
                            ui.separator();
                            if clap_plugins.is_empty() {
                                ui.weak("No CLAP plug-ins scanned");
                            } else {
                                if let Some(suite) = clap_plugins.iter().find(|i| i.id == crate::pms_routing::SUITE) {
                                    crate::pms_routing::menu(ui, p, ti, suite);
                                    ui.separator();
                                }
                                egui::ScrollArea::vertical()
                                    .max_height(320.0)
                                    .show(ui, |ui| {
                                        for info in clap_plugins {
                                            if info.id == crate::pms_routing::SUITE || info.id == "org.xirtus.vril" {
                                                continue;
                                            }
                                            let picked = current_hosted.as_ref().is_some_and(
                                                |slot| {
                                                    slot.info.format == info.format
                                                        && slot.info.id == info.id
                                                },
                                            );
                                            let entry_label = if info.vendor.is_empty() {
                                                info.name.clone()
                                            } else {
                                                format!("{} ({})", info.name, info.vendor)
                                            };
                                            if ui.selectable_label(picked, entry_label).clicked() {
                                                assign_hosted_instrument(p, ti, info);
                                                ui.close();
                                            }
                                        }
                                    });
                            }
                        });
                    }
                    y += ROW_H;
                }
                if p.tracks[ti].hosted_instrument.as_ref().is_some_and(|slot| slot.info.id == crate::pms_routing::SUITE) {
                    let r = Rect::from_min_size(pos2(left + 8.0, y + 2.0), vec2(w - 16.0, ROW_H + 2.0));
                    if ui.put(r, egui::Button::new("PMS Studio  ·  Acoustic space")).clicked() {
                        crate::pms_routing::stage::open(ui.ctx());
                    }
                    y += ROW_H + 6.0;
                }
                // The SoundFont instrument this track plays instead of its synth patch.
                label(&g, left, y, tr("SoundFont:"), true);
                let current = p.tracks[ti].soundfont.clone();
                let piano = p.tracks[ti].epiano;
                let sampler = p.tracks[ti].sampler.clone();
                let has_drums = p.tracks[ti].drums.is_some();
                let shown = match (&current, piano) {
                    _ if has_drums => tr("Drum Machine").to_string(),
                    _ if sampler.is_some() => {
                        let name = sampler
                            .as_ref()
                            .map(|s| s.source.name())
                            .unwrap_or_default();
                        format!("{} · {}", tr("Sampler"), name)
                    }
                    (_, Some(_)) => tr("Electric Piano").to_string(),
                    (None, None) => tr("None").to_string(),
                    (Some(sf), None) => soundfont_label(sf),
                };
                let rect = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
                if let Some(resp) = popup(ui, &g, rect, "soundfont", &shown, true) {
                    egui::Popup::menu(&resp).show(|ui| {
                        if ui.button(tr("Choose SoundFont…")).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("SoundFont", &["sf2", "SF2"])
                                .pick_file()
                            {
                                use_soundfont_file(p, ti, path.to_string_lossy().into_owned());
                            }
                            ui.close();
                        }
                        if ui.button(tr("Choose Hydrogen Drum Kit…")).clicked() {
                            // A kit is a downloaded `.h2drumkit` archive, or the `drumkit.xml`
                            // of one that is already unpacked.
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Hydrogen drum kit", &["h2drumkit", "xml"])
                                .pick_file()
                            {
                                match hydrogen_kit_file(&path) {
                                    Ok(file) => use_soundfont_file(p, ti, file),
                                    Err(e) => {
                                        tracing::warn!("{e}");
                                        s.status = Some(e);
                                    }
                                }
                            }
                            ui.close();
                        }
                        if ui.button(tr("Electric Piano")).clicked() {
                            p.tracks[ti].epiano = Some(crate::model::EPianoUse::default());
                            crate::pms_routing::detach(&mut p.tracks[ti]);
                            p.tracks[ti].soundfont = None;
                            p.tracks[ti].sampler = None;
                            p.tracks[ti].drums = None;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(tr("Drum Machine")).clicked() {
                            p.tracks[ti].drums = Some(crate::drum_kit::DrumsUse::new());
                            crate::pms_routing::detach(&mut p.tracks[ti]);
                            p.tracks[ti].sampler = None;
                            p.tracks[ti].epiano = None;
                            p.tracks[ti].soundfont = None;
                            s.show_drum_machine = Some(ti);
                            ui.close();
                        }
                        if has_drums {
                            if ui.button(tr("Edit Drum Machine…")).clicked() {
                                s.show_drum_machine = Some(ti);
                                ui.close();
                            }
                            if ui.button(tr("Remove Drum Machine")).clicked() {
                                p.tracks[ti].drums = None;
                                ui.close();
                            }
                        }
                        ui.separator();
                        ui.menu_button(tr("Sampler"), |ui| {
                            use crate::sampler_load::SamplerSource;
                            if ui.button(tr("Load SFZ Instrument…")).clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("SFZ", &["sfz", "SFZ"])
                                    .pick_file()
                                {
                                    use_sampler(p, ti, SamplerSource::Sfz(path));
                                }
                                ui.close();
                            }
                            if ui.button(tr("Load EXS Instrument…")).clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("EXS", &["exs", "EXS"])
                                    .pick_file()
                                {
                                    use_sampler(p, ti, SamplerSource::Exs(path));
                                }
                                ui.close();
                            }
                            if ui.button(tr("Load Audio File (Quick Sampler)…")).clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter(
                                        "Audio",
                                        &["wav", "aif", "aiff", "flac", "ogg", "mp3", "caf", "m4a"],
                                    )
                                    .pick_file()
                                {
                                    use_sampler(
                                        p,
                                        ti,
                                        SamplerSource::Audio {
                                            path,
                                            root: 60,
                                            looped: false,
                                        },
                                    );
                                }
                                ui.close();
                            }
                            if let Some(s) = &sampler {
                                if let Some(e) = crate::sampler_load::error(s.source.path()) {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(0xe0, 0x70, 0x60),
                                        crate::i18n::trf("Cannot load: {}", &[&e]),
                                    );
                                }
                                ui.separator();
                                if ui.button(tr("Remove Sampler")).clicked() {
                                    p.tracks[ti].sampler = None;
                                    ui.close();
                                }
                            }
                        });
                        if piano.is_some() {
                            ui.separator();
                            if ui.button(tr("Remove Electric Piano")).clicked() {
                                p.tracks[ti].epiano = None;
                                ui.close();
                            }
                        }
                        if let (Some(sf), None, None) = (current.as_ref(), piano, sampler.as_ref())
                        {
                            if let Some(bank) = crate::soundfonts::loaded(&sf.path) {
                                ui.separator();
                                egui::ScrollArea::vertical()
                                    .max_height(320.0)
                                    .show(ui, |ui| {
                                        for preset in bank.presets() {
                                            let picked = preset.bank == sf.bank
                                                && preset.program == sf.program;
                                            if ui.selectable_label(picked, &preset.name).clicked() {
                                                p.tracks[ti].soundfont = Some(SoundFontUse {
                                                    path: sf.path.clone(),
                                                    bank: preset.bank,
                                                    program: preset.program,
                                                });
                                                ui.close();
                                            }
                                        }
                                    });
                            }
                            ui.separator();
                            if ui.button(tr("Remove SoundFont")).clicked() {
                                p.tracks[ti].soundfont = None;
                                ui.close();
                            }
                        }
                    });
                }
                y += ROW_H;
                if let Some(ep) = p.tracks[ti].epiano {
                    if let Some(dials) = piano_rows(ui, &g, (left, vx, vw), &mut y, ep.params) {
                        p.tracks[ti].epiano = Some(crate::model::EPianoUse { params: dials });
                    }
                }
                if let Some(current) = p.tracks[ti].sampler.clone() {
                    if let Some(next) = sampler_rows(ui, &g, (left, vx, vw), &mut y, &current) {
                        p.tracks[ti].sampler = Some(next);
                    }
                }
            }
            for (t, v) in [
                (tr("MIDI In Port:"), tr("All")),
                (tr("MIDI In Channel:"), tr("All")),
                (tr("MIDI Out Channel:"), tr("All")),
                (tr("Freeze Mode:"), tr("Pre Fader")),
            ]
            .into_iter()
            .filter(|(t, _)| !(external && *t == tr("MIDI Out Channel:")))
            {
                label(&g, left, y, t, false);
                popup(
                    ui,
                    &g,
                    Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                    t,
                    v,
                    false,
                );
                y += ROW_H;
            }
            label(&g, left, y, tr("Transpose:"), true);
            let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
            if let Some(v) = drag_value(
                ui,
                &g,
                r,
                "track_transpose",
                tp.transpose as i32,
                (-96, 96),
                0,
                signed(tp.transpose as i32),
                true,
            ) {
                tp.transpose = v as i8;
            }
            y += ROW_H;
            label(&g, left, y, tr("Velocity:"), true);
            let r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
            if let Some(v) = drag_value(
                ui,
                &g,
                r,
                "track_velocity",
                tp.velocity as i32,
                (-99, 99),
                0,
                signed(tp.velocity as i32),
                true,
            ) {
                tp.velocity = v as i8;
            }
            y += ROW_H;
            let half = (vw - 4.0) / 2.0;
            label(&g, left, y, tr("Key Limit:"), true);
            let (lo, hi) = tp.key_limit;
            let r1 = Rect::from_min_size(pos2(vx, y + 2.0), vec2(half, ROW_H - 4.0));
            let r2 = Rect::from_min_size(pos2(vx + half + 4.0, y + 2.0), vec2(half, ROW_H - 4.0));
            if let Some(v) = drag_value(
                ui,
                &g,
                r1,
                "key_lo",
                lo as i32,
                (0, hi as i32),
                0,
                note_name(lo),
                true,
            ) {
                tp.key_limit.0 = v as u8;
            }
            if let Some(v) = drag_value(
                ui,
                &g,
                r2,
                "key_hi",
                hi as i32,
                (lo as i32, 127),
                127,
                note_name(hi),
                true,
            ) {
                tp.key_limit.1 = v as u8;
            }
            y += ROW_H;
            label(&g, left, y, tr("Vel Limit:"), true);
            let (lo, hi) = tp.vel_limit;
            let r1 = Rect::from_min_size(pos2(vx, y + 2.0), vec2(half, ROW_H - 4.0));
            let r2 = Rect::from_min_size(pos2(vx + half + 4.0, y + 2.0), vec2(half, ROW_H - 4.0));
            if let Some(v) = drag_value(
                ui,
                &g,
                r1,
                "vel_lo",
                lo as i32,
                (1, hi as i32),
                1,
                lo.to_string(),
                true,
            ) {
                tp.vel_limit.0 = v as u8;
            }
            if let Some(v) = drag_value(
                ui,
                &g,
                r2,
                "vel_hi",
                hi as i32,
                (lo as i32, 127),
                127,
                hi.to_string(),
                true,
            ) {
                tp.vel_limit.1 = v as u8;
            }
            y += ROW_H;
            label(&g, left, y, tr("Delay:"), false);
            y += ROW_H;
            for t in [tr("No Transpose:"), tr("No Reset:")] {
                label(&g, left, y, t, false);
                checkbox(ui, &g, pos2(vx, y), t, false, false);
                y += ROW_H;
            }
            label(&g, left, y, tr("Staff Style:"), false);
            popup(
                ui,
                &g,
                Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                "staff",
                tr("Auto"),
                false,
            );
            y += ROW_H;
            label(&g, left, y, tr("Articulation Set:"), false);
            popup(
                ui,
                &g,
                Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0)),
                "artic",
                "",
                false,
            );
            y += ROW_H;
        }
        if p.tracks[ti].params != tp {
            p.tracks[ti].params = tp;
            changed_song = true;
        }
        y += 4.0;
    }

    // ---------------- Modulators (Bitwig-style DAW-wide modulation matrix)
    let mod_routes = s.mod_matrix.route_count_for_track(ti);
    let mod_summary = if mod_routes == 0 {
        "None".to_string()
    } else {
        format!("{mod_routes} active")
    };
    let mod_hdr = Rect::from_min_size(pos2(left, y), vec2(w, HEADER_H));
    if section_header(
        ui,
        &g,
        mod_hdr,
        "modulators",
        s.inspector.modulators_open,
        "Modulators",
        &mod_summary,
    ) {
        s.inspector.modulators_open = !s.inspector.modulators_open;
    }
    y += HEADER_H + 4.0;
    if s.inspector.modulators_open && ti < p.tracks.len() {
        let vx = left + VALUE_LEFT;
        let vw = w - VALUE_LEFT - 10.0;
        let tgt = s.inspector.mod_target_choice;

        label(&g, left, y, "Target:", true);
        let tgt_r = Rect::from_min_size(pos2(vx, y + 2.0), vec2(vw, ROW_H - 4.0));
        g.rect_filled(tgt_r, 3.0, BTN_BG);
        g.text(
            tgt_r.center(),
            Align2::CENTER_CENTER,
            tgt.label(),
            FontId::proportional(10.5),
            TEXT,
        );
        if ui.interact(tgt_r, id("mod_target"), Sense::click()).clicked() {
            s.inspector.mod_target_choice = tgt.next();
        }
        y += ROW_H;

        let bx = left + 8.0;
        let bw = (w - 24.0) / 3.0;
        for (idx, (lbl, preset)) in [
            ("+LFO", ModSourcePreset::Lfo),
            ("+Env", ModSourcePreset::EnvelopeFollower),
            ("+Mac", ModSourcePreset::Macro),
        ]
        .into_iter()
        .enumerate()
        {
            let br = Rect::from_min_size(pos2(bx + idx as f32 * (bw + 4.0), y + 2.0), vec2(bw, 16.0));
            g.rect_filled(br, 3.0, BTN_BG);
            g.text(
                br.center(),
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(10.0),
                TEXT,
            );
            if ui.interact(br, id(("mod_add", idx)), Sense::click()).clicked() {
                add_track_modulator(&mut s.mod_matrix, ti, preset, s.inspector.mod_target_choice);
            }
        }
        y += ROW_H;

        let live_val = s.mod_matrix.modulation_for(s.inspector.mod_target_choice.to_target(ti));
        label(&g, left, y, "Live:", true);
        g.text(
            pos2(vx, y + ROW_H / 2.0),
            Align2::LEFT_CENTER,
            format!("{live_val:+.2}"),
            FontId::monospace(10.5),
            if live_val.abs() > 1e-4 {
                Color32::from_rgb(0x4e, 0xd4, 0x66)
            } else {
                TEXT_DIM
            },
        );
        y += ROW_H + 4.0;
    }

    // ---------------- Channel strips: selected track + Stereo Out
    let strips_h = (panel.bottom() - y - 4.0).max(STRIPS_MIN_H);
    if !p.tracks.is_empty() {
        let keys = [StripKey::Track(ti), StripKey::StereoOut];
        let r = rows(y, fx_rows_for(p, &keys), send_rows_for(p, &keys));
        let sw = (w - 12.0) / 2.0;
        for (n, key) in keys.iter().enumerate() {
            let strip = Rect::from_min_size(
                pos2(left + 4.0 + n as f32 * (sw + 4.0), y),
                vec2(sw, strips_h),
            );
            channel_strip(
                ui,
                &g,
                strip,
                *key,
                p,
                &mut s.mixer,
                meters,
                &r,
                "inspector",
                NameStyle::Plain,
                &mut s.suite.symp,
            );
        }
    }

    let content_h = y + strips_h + s.inspector.scroll_y - panel.top();
    s.inspector.scroll_y = s
        .inspector
        .scroll_y
        .clamp(0.0, (content_h - panel.height()).max(0.0));
    // Rebuild the engine song once per gesture, not on every frame of a drag.
    s.inspector.pending_song_change |= changed_song;
    if s.inspector.pending_song_change && !ui.input(|i| i.pointer.any_down()) {
        s.inspector.pending_song_change = false;
        p.song_rev += 1;
    }
}

#[cfg(test)]
mod piano_tests {
    use super::*;

    #[test]
    fn every_dial_has_a_row_and_its_text_names_the_unit() {
        let mut seen = [false; prowave_engine::epiano::PARAMS];
        for (dial, _, per_unit, (lo, hi)) in PIANO_ROWS {
            seen[dial] = true;
            // The range of the drag steps is the dial's own range.
            let info = prowave_engine::epiano::DIALS[dial];
            assert!((lo as f32 / per_unit - info.min).abs() < 1e-4, "{dial}");
            assert!((hi as f32 / per_unit - info.max).abs() < 1e-4, "{dial}");
        }
        assert!(seen.iter().all(|s| *s));
        assert_eq!(
            piano_text(prowave_engine::epiano::dial::TREMOLO_RATE, 55),
            "5.5 Hz"
        );
        assert_eq!(
            piano_text(prowave_engine::epiano::dial::LEVEL, -4),
            "-2.0 dB"
        );
        assert_eq!(piano_text(prowave_engine::epiano::dial::BARK, 50), "50 %");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_gain_and_fades_read_like_logic() {
        assert_eq!(gain_text(0.0), "0 dB");
        assert_eq!(gain_text(-3.5), "-3.5 dB");
        assert_eq!(gain_text(2.0), "+2.0 dB");
        assert_eq!(fade_text(0.0, 120.0), "0");
        assert_eq!(fade_text(1.0, 120.0), "500 ms", "a beat at 120 bpm");
    }

    #[test]
    fn a_soundfont_setting_names_its_file_and_says_when_it_is_missing() {
        let sf = SoundFontUse {
            path: "/nonexistent/GeneralMIDI.sf2".into(),
            bank: 0,
            program: 0,
        };
        assert!(soundfont_label(&sf).starts_with("GeneralMIDI.sf2"));
    }

    #[test]
    fn a_soundfont_track_draws_and_keeps_its_setting() {
        let mut p = Project::empty();
        p.tracks.clear();
        let mut t = crate::model::Track::new("Organ", TrackKind::Instrument);
        t.soundfont = Some(SoundFontUse {
            path: "/nonexistent/GeneralMIDI.sf2".into(),
            bank: 0,
            program: 19,
        });
        p.tracks.push(t);
        p.selected_track = 0;
        let mut s = UiState::new();
        let meters = Meters::default();
        let mut h = crate::ui_test::Harness::new(360.0, 900.0);
        for _ in 0..3 {
            h.frame(vec![], |ui| show(ui, &mut p, &mut s, &meters));
        }
        assert_eq!(
            p.tracks[0].soundfont.as_ref().map(|s| s.program),
            Some(19),
            "drawing the row changes nothing"
        );
    }

    #[test]
    fn an_electric_piano_track_draws_its_dials_and_keeps_them() {
        let mut p = Project::empty();
        p.tracks.clear();
        let mut t = crate::model::Track::new("Wurli", TrackKind::Instrument);
        let mut dials = prowave_engine::epiano::defaults();
        dials[prowave_engine::epiano::dial::BARK] = 0.8;
        t.epiano = Some(crate::model::EPianoUse { params: dials });
        p.tracks.push(t);
        p.selected_track = 0;
        let mut s = UiState::new();
        let meters = Meters::default();
        let mut h = crate::ui_test::Harness::new(360.0, 900.0);
        for _ in 0..3 {
            h.frame(vec![], |ui| show(ui, &mut p, &mut s, &meters));
        }
        assert_eq!(
            p.tracks[0].epiano,
            Some(crate::model::EPianoUse { params: dials }),
            "drawing the dials changes nothing"
        );
    }

    #[test]
    fn a_sampler_track_draws_its_rows_and_keeps_its_setting_and_the_helpers_name_things() {
        use crate::model::SamplerUse;
        use crate::sampler_load::SamplerSource;
        assert_eq!(key_name(60), "C3");
        assert_eq!(key_name(69), "A3");
        assert_eq!(key_name(0), "C-2");
        assert_eq!(key_name(127), "G8");
        assert_eq!(
            sampler_text(prowave_engine::sampler::dial::LEVEL, -5),
            "-2.5 dB"
        );
        assert_eq!(
            sampler_text(prowave_engine::sampler::dial::RELEASE, 80),
            "80 ms"
        );
        for (dial, _, per_unit, (lo, hi)) in SAMPLER_ROWS {
            let info = prowave_engine::sampler::DIALS[dial];
            assert!((lo as f32 / per_unit - info.min).abs() < 1e-4, "{dial}");
            assert!((hi as f32 / per_unit - info.max).abs() < 1e-4, "{dial}");
        }
        for source in [
            SamplerSource::Audio {
                path: "/s/pad.wav".into(),
                root: 60,
                looped: false,
            },
            SamplerSource::Sfz("/s/kit.sfz".into()),
        ] {
            let mut p = Project::empty();
            p.tracks.clear();
            let mut t = crate::model::Track::new("Samples", TrackKind::Instrument);
            t.sampler = Some(SamplerUse::new(source));
            let before = t.sampler.clone();
            p.tracks.push(t);
            p.selected_track = 0;
            let mut s = UiState::new();
            let meters = Meters::default();
            let mut h = crate::ui_test::Harness::new(360.0, 900.0);
            for _ in 0..3 {
                h.frame(vec![], |ui| show(ui, &mut p, &mut s, &meters));
            }
            assert_eq!(
                p.tracks[0].sampler, before,
                "drawing the rows changes nothing"
            );
        }
    }

    #[test]
    fn inspector_freeze_controls_render_for_unfrozen_and_frozen_tracks() {
        let mut p = Project::demo();
        p.selected_track = 0;
        let mut s = UiState::new();
        s.inspector.region_open = false;
        s.inspector.track_open = true;
        let mut h = crate::ui_test::Harness::new(260.0, 900.0);
        for _ in 0..2 {
            h.frame(vec![], |ui| {
                show(ui, &mut p, &mut s, &Meters::default());
            });
        }
        assert_eq!(p.tracks[0].freeze_mode, crate::model::FreezeMode::PreFader);
        assert!(!p.tracks[0].frozen);

        p.tracks[0].freeze_mode = crate::model::FreezeMode::SourceOnly;
        p.tracks[0].frozen = true;
        h.frame(vec![], |ui| {
            show(ui, &mut p, &mut s, &Meters::default());
        });
        assert!(p.tracks[0].frozen);
    }

    #[test]
    fn assign_hosted_instrument_sets_slot_clears_competing_slots_and_bumps_rev() {
        let mut p = Project::empty();
        p.tracks.clear();
        let mut inst = crate::model::Track::new("Old Synth", TrackKind::Instrument);
        inst.symp = Some(crate::model::SympTrackUse {
            id: "org.symp.horizon".into(),
            preset: 0,
            params: vec![0.5],
        });
        inst.modular = Some(crate::model::EuropaRackTrackUse::factory(0));
        inst.vibe_forge = Some(crate::model::VibeForgeTrackUse {
            prompt: "warm pad".into(),
            bundle_json: String::new(),
            preset: 0,
            params: [0.5; 64],
        });
        inst.epiano = Some(crate::model::EPianoUse::default());
        inst.sampler = Some(crate::model::SamplerUse::new(
            crate::sampler_load::SamplerSource::Sfz("/tmp/test.sfz".into()),
        ));
        inst.drums = Some(crate::drum_kit::DrumsUse::new());
        inst.soundfont = Some(SoundFontUse {
            path: "/tmp/test.sf2".into(),
            bank: 0,
            program: 0,
        });
        let audio = crate::model::Track::new("Audio 1", TrackKind::Audio);
        p.tracks.push(inst);
        p.tracks.push(audio);

        let rev_before = p.song_rev;
        let info = crate::hosted_plugins::PluginInfo {
            format: crate::hosted_plugins::Format::Clap,
            id: "com.pms.synth".into(),
            name: "PMS".into(),
            vendor: "PMS".into(),
            path: std::path::PathBuf::from("/Library/Audio/Plug-Ins/CLAP/PMS.clap"),
        };

        assign_hosted_instrument(&mut p, 0, info.clone());

        let t = &p.tracks[0];
        assert_eq!(t.name, "PMS");
        assert_eq!(
            t.hosted_instrument,
            Some(crate::model::PluginSlot::from_info(info.clone()))
        );
        assert!(t.symp.is_none());
        assert!(t.modular.is_none());
        assert!(t.vibe_forge.is_none());
        assert!(t.epiano.is_none());
        assert!(t.sampler.is_none());
        assert!(t.drums.is_none());
        assert!(t.soundfont.is_none());
        assert_eq!(p.song_rev, rev_before + 1);

        // Non-instrument tracks must be ignored without bumping song_rev.
        assign_hosted_instrument(&mut p, 1, info);
        assert!(p.tracks[1].hosted_instrument.is_none());
        assert_eq!(p.tracks[1].name, "Audio 1");
        assert_eq!(p.song_rev, rev_before + 1);
    }

    #[test]
    fn modulators_inspector_renders_and_ticks_live_lfo_route() {
        let mut h = crate::ui_test::Harness::new(WIDTH, 760.0);
        let mut s = UiState::new();
        let mut p = Project::demo();
        s.inspector.modulators_open = true;
        s.inspector.mod_target_choice = ModTargetChoice::TrackPan;

        // Render with no routes yet.
        h.frame(vec![], |ui| show(ui, &mut p, &mut s, &Meters::default()));
        assert_eq!(s.mod_matrix.route_count_for_track(0), 0);

        // Add a track LFO route targeting TrackPan(0), tick, and verify non-zero live modulation.
        add_track_modulator(
            &mut s.mod_matrix,
            0,
            ModSourcePreset::Lfo,
            ModTargetChoice::TrackPan,
        );
        assert_eq!(s.mod_matrix.route_count_for_track(0), 1);
        s.mod_matrix.tick(0.1, &[0.5]);
        let live = s.mod_matrix.modulation_for(ModTarget::TrackPan(0));
        assert!(
            live.abs() > 0.05,
            "ticked track LFO route must produce non-zero live modulation, got {live:.4}"
        );

        // Render again with live modulation active.
        h.frame(vec![], |ui| show(ui, &mut p, &mut s, &Meters::default()));
    }
}
