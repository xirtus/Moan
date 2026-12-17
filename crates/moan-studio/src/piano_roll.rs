//! Piano Roll (Logic Pro: Piano Roll editor): editor tabs, local toolbar, the left inspector
//! (Time Quantize, Scale Quantize, Velocity), piano keys, ruler with the region strip, and
//! the note grid.
//!
//! Works today: select (click, Shift-click, marquee), move (time and pitch, with Snap),
//! resize from the right edge, create (click), drag-select, delete (Del or right-click), keyboard nudging, Time Quantize
//! with Strength and Swing, Scale Quantize, velocity editing, zoom and scrolling. Edits go to
//! the project and reach the engine when the mouse is released. Score, Step Sequencer and
//! Smart Tempo are not implemented yet and show dimmed.
use crate::i18n::{tr, trf};
use crate::model::{Note, Project, TrackKind};
use crate::note_edit::{self, GRIDS, MODES, ROOTS};
use crate::tracks_area::{snap_step, snap_to, Snap};
use crate::widgets::{
    back_chevron, menu_title, popup_button, slider_h, todo_item, BLUE, BTN_BG, TEXT, TEXT_DIM,
};
use crate::UiState;
use egui::{
    pos2, vec2, Align2, Color32, FontId, Key, Painter, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

const TAB_H: f32 = 26.0;
const TOOLBAR_H: f32 = 30.0;
const INSPECTOR_W: f32 = 240.0;
const KEYS_W: f32 = 48.0;
const RULER_H: f32 = 22.0;
const REGION_H: f32 = 18.0;
const SB_H: f32 = 12.0;
const VEL_H: f32 = 72.0;

const PANEL_BG: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x20);
const TOOLBAR_BG: Color32 = Color32::from_rgb(0x21, 0x21, 0x25);
const ROW_WHITE: Color32 = Color32::from_rgb(0x18, 0x18, 0x1c);
const ROW_BLACK: Color32 = Color32::from_rgb(0x12, 0x12, 0x15);
const ROW_SCALE_ROOT: Color32 = Color32::from_rgb(0x24, 0x2b, 0x38);
const ROW_SCALE_IN_WHITE: Color32 = Color32::from_rgb(0x1e, 0x21, 0x2a);
const ROW_SCALE_IN_BLACK: Color32 = Color32::from_rgb(0x19, 0x1b, 0x23);
const ROW_SCALE_OUT: Color32 = Color32::from_rgb(0x10, 0x10, 0x13);
const NOTE_SEL: Color32 = Color32::from_rgb(0xff, 0xd8, 0x7a);

/// Musical scales supported by Piano Roll scale highlighting and scale lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Major,
    Minor,
    Dorian,
    Mixolydian,
    MajorPentatonic,
    MinorPentatonic,
    Chromatic,
}

impl Scale {
    /// Maps an index into `note_edit::MODES` to a `Scale`.
    pub fn from_mode_index(idx: usize) -> Self {
        match idx {
            0 => Self::Major,
            1 => Self::Minor,
            2 => Self::Dorian,
            3 => Self::Mixolydian,
            4 => Self::MajorPentatonic,
            5 => Self::MinorPentatonic,
            6 => Self::Chromatic,
            _ => Self::Major,
        }
    }

    /// Semitone offsets from the root (0..12) that belong to this scale.
    pub fn offsets(self) -> &'static [u8] {
        let idx = match self {
            Self::Major => 0,
            Self::Minor => 1,
            Self::Dorian => 2,
            Self::Mixolydian => 3,
            Self::MajorPentatonic => 4,
            Self::MinorPentatonic => 5,
            Self::Chromatic => 6,
        };
        MODES[idx].1
    }

    /// Returns true if `pitch` belongs to this scale rooted at `root` (0..12).
    pub fn contains(self, pitch: u8, root: u8) -> bool {
        let pc = (pitch as i32 - (root % 12) as i32).rem_euclid(12) as u8;
        self.offsets().contains(&pc)
    }
}

/// Snaps `pitch` (0..=127) to the nearest pitch in `scale` rooted at `root` (0..12),
/// resolving equidistant ties downward.
pub fn snap_pitch_to_scale(pitch: u8, root: u8, scale: Scale) -> u8 {
    note_edit::scale_snap(pitch.min(127), root % 12, scale.offsets())
}

/// Steps `pitch` by one scale degree up (`dir > 0`) or down (`dir < 0`) within `scale`,
/// staying inside `0..=127`.
fn step_pitch_in_scale(pitch: u8, dir: i32, root: u8, scale: Scale) -> u8 {
    let mut p = pitch as i32;
    let step = dir.signum();
    if step == 0 {
        return pitch;
    }
    loop {
        p += step;
        if !(0..=127).contains(&p) {
            return pitch;
        }
        if scale.contains(p as u8, root) {
            return p as u8;
        }
    }
}

/// Generates a deterministic Euclidean rhythm (Bjorklund algorithm) of `pulses` hits evenly
/// distributed across `steps` grid slots, rotated by `rotation` steps, starting at `start_beat`
/// with each step lasting `step_beats`.
pub fn generate_euclidean_pattern(
    steps: usize,
    pulses: usize,
    rotation: usize,
    start_beat: f64,
    step_beats: f64,
    pitch: u8,
    velocity: u8,
) -> Vec<Note> {
    if steps == 0
        || pulses == 0
        || !start_beat.is_finite()
        || !(step_beats.is_finite() && step_beats > 0.0)
    {
        return Vec::new();
    }
    let k = pulses.min(steps);
    let mut head: Vec<Vec<bool>> = (0..k).map(|_| vec![true]).collect();
    let mut tail: Vec<Vec<bool>> = (0..(steps - k)).map(|_| vec![false]).collect();

    while tail.len() > 1 {
        let pair_count = head.len().min(tail.len());
        let mut next_head = Vec::with_capacity(pair_count);
        for i in 0..pair_count {
            let mut combined = head[i].clone();
            combined.extend_from_slice(&tail[i]);
            next_head.push(combined);
        }
        let next_tail = if head.len() > pair_count {
            head[pair_count..].to_vec()
        } else {
            tail[pair_count..].to_vec()
        };
        head = next_head;
        tail = next_tail;
    }

    let mut pattern: Vec<bool> = Vec::with_capacity(steps);
    for seq in head.into_iter().chain(tail.into_iter()) {
        pattern.extend(seq);
    }
    if rotation > 0 && !pattern.is_empty() {
        let shift = rotation % pattern.len();
        pattern.rotate_right(shift);
    }

    let pitch = pitch.min(127);
    let vel = velocity.clamp(1, 127);
    let len = step_beats as f32;
    pattern
        .into_iter()
        .enumerate()
        .filter_map(|(i, hit)| {
            hit.then(|| Note {
                start: (start_beat + i as f64 * step_beats) as f32,
                len,
                pitch,
                vel,
            })
        })
        .collect()
}

/// Builds a deterministic diatonic chord (stacked thirds: triad for `voices == 3`, 7th for
/// `voices == 4`, 9th for `voices == 5`, etc.) strictly inside `scale` rooted at `scale_root`
/// (0..12).
pub fn generate_scale_chord(
    root_pitch: u8,
    scale_root: u8,
    scale: Scale,
    voices: usize,
    start_beat: f64,
    len_beats: f64,
    velocity: u8,
) -> Vec<Note> {
    if voices == 0
        || !start_beat.is_finite()
        || !(len_beats.is_finite() && len_beats > 0.0)
    {
        return Vec::new();
    }
    let scale_root = scale_root % 12;
    let vel = velocity.clamp(1, 127);
    let start = start_beat as f32;
    let len = len_beats as f32;

    let mut cur = snap_pitch_to_scale(root_pitch.min(127), scale_root, scale);
    let mut out = Vec::with_capacity(voices);
    out.push(Note {
        start,
        len,
        pitch: cur,
        vel,
    });
    for _ in 1..voices {
        let step1 = step_pitch_in_scale(cur, 1, scale_root, scale);
        let step2 = step_pitch_in_scale(step1, 1, scale_root, scale);
        if step2 <= cur || step1 <= cur {
            break;
        }
        cur = step2;
        out.push(Note {
            start,
            len,
            pitch: cur,
            vel,
        });
    }
    out
}

/// Parses a project key name such as `"Cmaj"`, `"Ebmin"`, `"F#maj"`, or `"Cbmaj"` into
/// `(root_pitch_class, Scale)`. Falls back to `(0, Scale::Major)` (C major).
pub fn parse_project_key(key: &str) -> (u8, Scale) {
    let (root_str, scale) = if let Some(r) = key.strip_suffix("min") {
        (r, Scale::Minor)
    } else if let Some(r) = key.strip_suffix("maj") {
        (r, Scale::Major)
    } else {
        (key, Scale::Major)
    };
    let mut chars = root_str.chars();
    let base: i32 = match chars.next() {
        Some('C' | 'c') => 0,
        Some('D' | 'd') => 2,
        Some('E' | 'e') => 4,
        Some('F' | 'f') => 5,
        Some('G' | 'g') => 7,
        Some('A' | 'a') => 9,
        Some('B' | 'b') => 11,
        _ => return (0, Scale::Major),
    };
    let acc: i32 = match chars.next() {
        Some('#') => 1,
        Some('b') => -1,
        _ => 0,
    };
    ((base + acc).rem_euclid(12) as u8, scale)
}

/// A non-interactive ghost note from another visible, unmuted MIDI track, positioned in beats
/// relative to the active region's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostNote {
    pub start: f32,
    pub len: f32,
    pub pitch: u8,
    pub color: Color32,
}

/// Collects MIDI notes from other visible, unmuted MIDI/instrument tracks whose time span
/// overlaps the active region `(active_track, active_region)`. Returned `start` values are
/// relative to the active region's start beat.
pub fn collect_ghost_notes(
    p: &Project,
    active_track: usize,
    active_region: usize,
) -> Vec<GhostNote> {
    let Some(active) = p
        .tracks
        .get(active_track)
        .and_then(|t| t.regions.get(active_region))
    else {
        return Vec::new();
    };
    let win_start = p.region_start_beats(active);
    let win_end = p.region_end_beats(active);
    if win_end <= win_start {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (ti, track) in p.tracks.iter().enumerate() {
        if ti == active_track || track.mute || p.hidden_by_fold(ti) {
            continue;
        }
        if !matches!(
            track.kind,
            TrackKind::Instrument | TrackKind::Drummer | TrackKind::ExternalMidi
        ) {
            continue;
        }
        for region in &track.regions {
            if region.params.mute {
                continue;
            }
            let r_start = p.region_start_beats(region);
            let r_end = p.region_end_beats(region);
            if r_end <= win_start || r_start >= win_end {
                continue;
            }
            let transpose = region.params.transpose as i32;
            for n in &region.notes {
                let abs_start = r_start + n.start as f64;
                let abs_end = abs_start + n.len as f64;
                if abs_end > win_start && abs_start < win_end {
                    out.push(GhostNote {
                        start: (abs_start - win_start) as f32,
                        len: n.len,
                        pitch: (n.pitch as i32 + transpose).clamp(0, 127) as u8,
                        color: track.color,
                    });
                }
            }
        }
    }
    out
}
/// Logic's velocity colours for a note: green when soft, yellow, then red when hard.
pub(crate) fn velocity_color(vel: u8) -> Color32 {
    let t = (vel as f32 / 127.0).clamp(0.0, 1.0);
    let green = Color32::from_rgb(60, 185, 70);
    let yellow = Color32::from_rgb(232, 200, 40);
    let red = Color32::from_rgb(216, 43, 40);
    if t < 0.5 {
        green.lerp_to_gamma(yellow, t / 0.5)
    } else {
        yellow.lerp_to_gamma(red, ((t - 0.5) / 0.37).min(1.0))
    }
}

/// The bright bar colour Logic gives a region in the editor (a yellow track: 253, 197, 0).
fn region_bar_color(c: Color32) -> Color32 {
    let max = c.r().max(c.g()).max(c.b()).max(1) as f32;
    let s = |v: u8| v as f32 * 253.0 / max;
    let (r, g, b) = (s(c.r()), s(c.g()), s(c.b()));
    let lum = 0.3 * r + 0.59 * g + 0.11 * b;
    let k = |v: f32| (lum + (v - lum) * 1.3).clamp(0.0, 253.0) as u8;
    Color32::from_rgb(k(r), k(g), k(b))
}

/// Live notes the Piano Roll wants to play; `main` forwards them to the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audition {
    On {
        pitch: u8,
        vel: u8,
        track: u16,
    },
    Off {
        pitch: u8,
    },
    OffTrack {
        pitch: u8,
        track: u16,
    },
    /// A controller played live on a track: its number (128 is the pitch bend) and value.
    Control {
        track: u16,
        number: u8,
        value: u16,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pointer,
    Pencil,
}

enum Drag {
    None,
    /// Pencil: a note was just created; dragging sets its length.
    Create {
        index: usize,
    },
    Move {
        anchor_beat: f32,
        anchor_pitch: i32,
        orig: Vec<(usize, f32, u8)>,
    },
    Resize {
        anchor_beat: f32,
        orig: Vec<(usize, f32)>,
    },
    Marquee {
        from: Pos2,
    },
}

/// Alias for `PianoView` used by callers referring to the Piano Roll view state.
#[allow(dead_code)]
pub type PianoRollView = PianoView;

pub struct PianoView {
    tool: Tool,
    /// Pitch currently sounding because of the mouse (key press or note edit).
    held: Option<u8>,
    /// Fit the region to the width of the editor on the next frame.
    fit: bool,
    /// Note whose velocity stem is being dragged in the velocity lane.
    vel_drag: Option<usize>,
    /// Keep `held` sounding until this time even if the mouse is up (click-created notes).
    release_at: Option<f64>,
    pub beat_px: f32,
    pub key_h: f32,
    scroll_x: f32,
    scroll_y: f32,
    pub selected: Vec<usize>,
    grid: usize,
    strength: f32,
    swing: f32,
    scale_root: Option<u8>,
    scale_mode: usize,
    /// Tint in-scale vs out-of-scale pitch rows using the active key/scale.
    pub scale_highlight: bool,
    /// Snap newly drawn and vertically dragged notes to the active scale.
    pub scale_lock: bool,
    /// Overlay non-interactive ghost notes from sibling MIDI tracks.
    pub ghost_notes: bool,
    new_velocity: u8,
    drag: Drag,
    centered_for: Option<(usize, usize)>,
    /// Edits waiting for the mouse to be released before the engine song is rebuilt.
    dirty: bool,
}

impl PianoView {
    /// Active `(root, scale)` for scale highlighting and scale lock: uses the Piano Roll
    /// inspector's Scale Quantize setting when enabled, otherwise falls back to `project_key`.
    pub fn active_scale(&self, project_key: &str) -> (u8, Scale) {
        if let Some(root) = self.scale_root {
            (root % 12, Scale::from_mode_index(self.scale_mode))
        } else {
            parse_project_key(project_key)
        }
    }
}

impl Default for PianoView {
    fn default() -> Self {
        Self {
            tool: Tool::Pointer,
            held: None,
            fit: true,
            vel_drag: None,
            release_at: None,
            beat_px: 64.0,
            key_h: 12.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            selected: Vec::new(),
            grid: 3,
            strength: 1.0,
            swing: 0.0,
            scale_root: None,
            scale_mode: 0,
            scale_highlight: true,
            scale_lock: false,
            ghost_notes: true,
            new_velocity: 100,
            drag: Drag::None,
            centered_for: None,
            dirty: false,
        }
    }
}

/// Starts, switches or stops the audition note; `pitch = None` releases.
fn audition(
    out: &mut Vec<Audition>,
    held: &mut Option<u8>,
    pitch: Option<u8>,
    vel: u8,
    track: u16,
) {
    if *held == pitch {
        return;
    }
    if let Some(old) = *held {
        out.push(Audition::Off { pitch: old });
    }
    if let Some(pitch) = pitch {
        out.push(Audition::On { pitch, vel, track });
    }
    *held = pitch;
}

/// The bars that start between `from` and `to` (beats from the region's start `origin`), as
/// (beats from `origin`, 0-based bar number).
fn bar_starts(p: &Project, origin: f64, from: f32, to: f32) -> Vec<(f64, u32)> {
    p.bars_in(origin + from as f64, origin + to as f64)
        .into_iter()
        .map(|b| (b.start - origin, b.bar0))
        .filter(|(rel, _)| *rel >= from as f64 - 1e-9)
        .collect()
}

/// Snap step in beats for the Piano Roll. Smart follows the zoom, like Logic's; when zoomed
/// out it falls back to the signature's beat (an eighth in 6/8).
fn piano_step(snap: Snap, beat_px: f32, beats_per_bar: f64, beat_unit: f64) -> f32 {
    match snap {
        Snap::Smart => match beat_px {
            x if x >= 160.0 => 0.0625,
            x if x >= 80.0 => 0.125,
            x if x >= 24.0 => 0.25,
            _ => beat_unit as f32,
        },
        other => snap_step(other, beat_px, beats_per_bar, beat_unit) as f32,
    }
}

/// Pixels a page-follow leaves between the view's left edge and the playhead.
const FOLLOW_MARGIN: f32 = 8.0;

/// The horizontal scroll that keeps the playhead on screen while the transport plays or records.
/// `playhead_px` is the playhead in content pixels (beats times the beat width). While it is in
/// the view, the scroll is unchanged; once it leaves the view on either side, the view pages so
/// the playhead sits near its left edge, as Logic's Page follow does. The caller clamps the result
/// to the content.
pub fn follow_scroll(scroll_x: f32, view_w: f32, playhead_px: f32) -> f32 {
    if !(scroll_x.is_finite() && view_w.is_finite() && playhead_px.is_finite()) {
        return scroll_x;
    }
    if playhead_px >= scroll_x && playhead_px <= scroll_x + view_w {
        scroll_x
    } else {
        (playhead_px - FOLLOW_MARGIN).max(0.0)
    }
}

/// Shortest a scrollbar thumb is drawn, so it stays easy to grab.
const MIN_THUMB: f32 = 24.0;

/// Length of a scrollbar thumb on a bar `track` long, for a `view` of `content`. Never shorter
/// than [`MIN_THUMB`] unless the bar itself is, and never longer than the bar: a panel dragged
/// very small must not crash the editor.
fn thumb_len(track: f32, view: f32, content: f32) -> f32 {
    let track = track.max(0.0);
    let share = if content > 0.0 { view / content } else { 1.0 };
    let len = track * share;
    if len.is_finite() {
        len.clamp(MIN_THUMB.min(track), track)
    } else {
        track
    }
}

fn id(key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique(("piano_roll", key))
}

fn is_black(pitch: i32) -> bool {
    matches!(pitch.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Logic octave naming: pitch 60 is C3.
fn c_label(pitch: i32) -> String {
    format!("C{}", pitch / 12 - 2)
}

/// The region the editor shows: the selected MIDI region, else the first one of the track.
pub(crate) fn target_region(p: &Project, s: &UiState) -> Option<(usize, usize)> {
    if let Some((t, r)) = s.tracks.selected {
        if p.tracks
            .get(t)
            .is_some_and(|tr| tr.kind != TrackKind::Audio && r < tr.regions.len())
        {
            return Some((t, r));
        }
    }
    let t = p.selected_track.min(p.tracks.len().checked_sub(1)?);
    let tr = &p.tracks[t];
    (tr.kind != TrackKind::Audio && !tr.regions.is_empty()).then_some((t, 0))
}

/// The editor tabs; the one for the region on show is lit, the rest are not there yet.
/// Returns the tab clicked (the Piano Roll and the Score switch when `switch` allows).
fn tabs(ui: &Ui, g: &Painter, bar: Rect, active: usize, switch: bool) -> Option<usize> {
    let mut clicked = None;
    g.rect_filled(bar, 0.0, PANEL_BG);
    let tabs = [
        tr("Piano Roll"),
        tr("Score"),
        tr("Step Sequencer"),
        tr("Drummer Editor"),
        tr("Smart Tempo"),
    ];
    let font = FontId::proportional(12.5);
    let widths: Vec<f32> = tabs
        .iter()
        .map(|t| g.layout_no_wrap((*t).into(), font.clone(), TEXT).size().x + 28.0)
        .collect();
    let total: f32 = widths.iter().sum();
    let mut x = bar.center().x - total / 2.0;
    for (i, (t, w)) in tabs.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, bar.top() + 3.0), vec2(*w, TAB_H - 6.0));
        if switch && i < 2 {
            let resp = ui.interact(r, egui::Id::unique(("editor_tab", i)), Sense::click());
            if resp.hovered() && i != active {
                g.rect_filled(r, 4.0, Color32::from_white_alpha(14));
            }
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        if i == active {
            g.rect_filled(r, 4.0, BLUE);
            g.text(
                r.center(),
                Align2::CENTER_CENTER,
                *t,
                font.clone(),
                Color32::WHITE,
            );
        } else {
            // The editors that are not there yet are dimmed and inert.
            let live = switch && i < 2;
            g.text(
                r.center(),
                Align2::CENTER_CENTER,
                *t,
                font.clone(),
                if live { TEXT } else { Color32::from_gray(0x7e) },
            );
        }
        x += *w;
    }
    clicked
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GenAction {
    Euclidean5_16,
    Euclidean3_8,
    DiatonicTriad,
    Diatonic7th,
}

struct Actions {
    delete: bool,
    select_all: bool,
    quantize: bool,
    scale: bool,
    gen: Option<GenAction>,
    /// Open the MIDI Transform window, with this preset (or as it was left).
    transform: Option<Option<crate::transform::Preset>>,
    /// Whether there is something to undo / redo, and the one picked in the Edit menu.
    can_undo: bool,
    can_redo: bool,
    undo: Option<crate::undo::UndoCmd>,
}

fn toolbar(
    ui: &Ui,
    bar: Rect,
    v: &mut PianoView,
    has_sel: bool,
    snap: &mut Snap,
    act: &mut Actions,
) {
    const NS: &str = "piano_toolbar";
    let g = ui.painter_at(bar);
    g.rect_filled(bar, 0.0, TOOLBAR_BG);
    g.line_segment(
        [bar.left_bottom(), bar.right_bottom()],
        Stroke::new(1.0, Color32::from_gray(0x24)),
    );
    let cy = bar.center().y;
    back_chevron(&g, pos2(bar.left() + 16.0, cy));
    let mut x = bar.left() + 32.0;
    let uid = |k: &str| egui::Id::unique((NS, k.to_string()));

    let (edit, w) = menu_title(ui, &g, x, cy, tr("Edit"), uid("Edit"));
    x += w + 2.0;
    egui::Popup::menu(&edit).show(|ui| {
        ui.set_min_width(230.0);
        crate::widgets::undo_items(ui, act.can_undo, act.can_redo, &mut act.undo);
        ui.separator();
        if ui
            .add_enabled(
                has_sel,
                egui::Button::new(tr("Delete")).shortcut_text(tr("Del")),
            )
            .clicked()
        {
            act.delete = true;
            ui.close();
        }
        let sc = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND,
            Key::A,
        ));
        if ui
            .add(egui::Button::new(tr("Select All")).shortcut_text(sc))
            .clicked()
        {
            act.select_all = true;
            ui.close();
        }
        ui.separator();
        if ui
            .add(egui::Button::new(tr("Quantize")).shortcut_text("Q"))
            .clicked()
        {
            act.quantize = true;
            ui.close();
        }
    });
    let (func, w) = menu_title(ui, &g, x, cy, tr("Functions"), uid("Functions"));
    x += w + 2.0;
    egui::Popup::menu(&func).show(|ui| {
        ui.set_min_width(230.0);
        if ui
            .add_enabled(
                v.scale_root.is_some(),
                egui::Button::new(tr("Scale Quantize")),
            )
            .clicked()
        {
            act.scale = true;
            ui.close();
        }
        ui.separator();
        use crate::transform::Preset;
        for (label, preset) in [
            (tr("MIDI Transform…"), None),
            (tr("Transpose…"), Some(Preset::Transpose)),
            (tr("Legato"), Some(Preset::Legato)),
            (tr("Humanize…"), Some(Preset::Humanize)),
            (tr("Fixed Velocity…"), Some(Preset::FixedVelocity)),
        ] {
            if ui.button(label).clicked() {
                act.transform = Some(preset);
                ui.close();
            }
        }
        todo_item(ui, tr("Note Repeat…"));
    });
    let (view, w) = menu_title(ui, &g, x, cy, tr("View"), uid("View"));
    x += w + 2.0;
    egui::Popup::menu(&view).show(|ui| {
        ui.set_min_width(230.0);
        if ui.button(tr("Zoom In")).clicked() {
            v.beat_px = (v.beat_px * 1.25).min(400.0);
            ui.close();
        }
        if ui.button(tr("Zoom Out")).clicked() {
            v.beat_px = (v.beat_px / 1.25).max(12.0);
            ui.close();
        }
        ui.separator();
        if ui.button(tr("Zoom to Fit")).clicked() {
            v.fit = true;
            ui.close();
        }
        ui.separator();
        if ui
            .selectable_label(v.scale_highlight, "Scale Highlighting")
            .clicked()
        {
            v.scale_highlight = !v.scale_highlight;
            ui.close();
        }
        if ui.selectable_label(v.scale_lock, "Scale Lock").clicked() {
            v.scale_lock = !v.scale_lock;
            ui.close();
        }
        if ui.selectable_label(v.ghost_notes, "Ghost Notes").clicked() {
            v.ghost_notes = !v.ghost_notes;
            ui.close();
        }
        todo_item(ui, tr("Note Colors"));
    });

    let (gen_menu, w) = menu_title(ui, &g, x, cy, "Gen", uid("Gen"));
    x += w + 14.0;
    egui::Popup::menu(&gen_menu).show(|ui| {
        ui.set_min_width(180.0);
        if ui.button("Euclidean 5/16").clicked() {
            act.gen = Some(GenAction::Euclidean5_16);
            ui.close();
        }
        if ui.button("Euclidean 3/8").clicked() {
            act.gen = Some(GenAction::Euclidean3_8);
            ui.close();
        }
        ui.separator();
        if ui.button("Diatonic Triad").clicked() {
            act.gen = Some(GenAction::DiatonicTriad);
            ui.close();
        }
        if ui.button("Diatonic 7th").clicked() {
            act.gen = Some(GenAction::Diatonic7th);
            ui.close();
        }
    });

    // Tool buttons: Pointer / Pencil (shortcuts: Esc and P).
    for (i, tool) in [Tool::Pointer, Tool::Pencil].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x + i as f32 * 30.0, cy - 10.0), vec2(26.0, 20.0));
        let resp = ui.interact(
            r,
            uid(if i == 0 {
                "tool_pointer"
            } else {
                "tool_pencil"
            }),
            Sense::click(),
        );
        let on = v.tool == tool;
        if on {
            g.rect_filled(r, 4.0, BLUE);
        } else if resp.hovered() {
            g.rect_filled(r, 4.0, Color32::from_white_alpha(14));
        }
        let col = if on { Color32::WHITE } else { TEXT };
        let c = r.center();
        if i == 0 {
            g.add(Shape::line(
                vec![
                    c + vec2(-3.0, -6.0),
                    c + vec2(5.0, 2.0),
                    c + vec2(1.0, 2.5),
                    c + vec2(-1.0, 7.0),
                    c + vec2(-3.0, -6.0),
                ],
                Stroke::new(1.3, col),
            ));
        } else {
            g.line_segment(
                [c + vec2(5.0, -6.0), c + vec2(-4.0, 3.0)],
                Stroke::new(2.4, col),
            );
            g.add(Shape::convex_polygon(
                vec![
                    c + vec2(-4.0, 3.0),
                    c + vec2(-6.0, 7.0),
                    c + vec2(-2.0, 5.0),
                ],
                col,
                Stroke::NONE,
            ));
        }
        if resp.clicked() {
            v.tool = tool;
        }
    }

    // Right side: zoom sliders, then Snap.
    let (lo, hi) = (12f32.ln(), 400f32.ln());
    let hz = Rect::from_min_size(pos2(bar.right() - 76.0, cy - 6.0), vec2(64.0, 12.0));
    let t = ((v.beat_px.ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
    if let Some(n) = slider_h(ui, &g, hz, uid("hz"), t, true) {
        v.beat_px = (lo + n * (hi - lo)).exp();
    }
    let vz = Rect::from_min_size(hz.min - vec2(86.0, 0.0), vec2(54.0, 12.0));
    let t = (v.key_h - 6.0) / 18.0;
    if let Some(n) = slider_h(ui, &g, vz, uid("vz"), t, true) {
        v.key_h = 6.0 + n * 18.0;
    }
    let snap_r = Rect::from_min_size(pos2(vz.left() - 190.0, cy - 10.0), vec2(150.0, 20.0));
    let resp = popup_button(ui, &g, snap_r, uid("snap"), snap.label());
    egui::Popup::menu(&resp).show(|ui| {
        for m in Snap::ALL {
            if ui.selectable_label(*snap == m, m.label()).clicked() {
                *snap = m;
                ui.close();
            }
        }
    });
    let snap_label = tr("Snap:");
    let snap_label_w = g
        .layout_no_wrap(snap_label.into(), FontId::proportional(12.5), TEXT_DIM)
        .size()
        .x;
    g.text(
        pos2(snap_r.left() - 6.0, cy),
        Align2::RIGHT_CENTER,
        snap_label,
        FontId::proportional(12.5),
        TEXT_DIM,
    );

    // Scale Highlight, Scale Lock, and Ghost Notes toggles.
    let mut tx = x + 64.0;
    let snap_limit = snap_r.left() - snap_label_w - 14.0;
    if tx + 10.0 < snap_limit {
        g.line_segment(
            [pos2(tx, cy - 8.0), pos2(tx, cy + 8.0)],
            Stroke::new(1.0, Color32::from_gray(0x34)),
        );
        tx += 8.0;
        let pill_font = FontId::proportional(11.5);
        for (key, label, tip, flag) in [
            (
                "scale_hl",
                "Scale",
                "Highlight in-scale pitch rows",
                &mut v.scale_highlight,
            ),
            (
                "scale_lock",
                "Lock",
                "Snap drawn and dragged notes to the active scale",
                &mut v.scale_lock,
            ),
            (
                "ghost_notes",
                "Ghosts",
                "Show ghost notes from other visible MIDI tracks",
                &mut v.ghost_notes,
            ),
        ] {
            let tw = g
                .layout_no_wrap(label.into(), pill_font.clone(), TEXT)
                .size()
                .x;
            let w = (tw + 14.0).max(44.0);
            let r = Rect::from_min_size(pos2(tx, cy - 10.0), vec2(w, 20.0));
            if r.right() > snap_limit {
                break;
            }
            let resp = ui
                .interact(r, uid(key), Sense::click())
                .on_hover_text(tip);
            if *flag {
                g.rect_filled(r, 4.0, BLUE);
            } else if resp.hovered() {
                g.rect_filled(r, 4.0, Color32::from_white_alpha(18));
            } else {
                g.rect_filled(r, 4.0, BTN_BG);
            }
            g.text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                pill_font.clone(),
                if *flag { Color32::WHITE } else { TEXT },
            );
            if resp.clicked() {
                *flag = !*flag;
            }
            tx += w + 4.0;
        }
    }
}

fn small_q(ui: &Ui, g: &Painter, r: Rect, key: &str, enabled: bool) -> bool {
    let resp = enabled.then(|| ui.interact(r, id(("q", key)), Sense::click()));
    let hovered = resp.as_ref().is_some_and(|r| r.hovered());
    g.rect_filled(
        r,
        4.0,
        if hovered {
            Color32::from_gray(0x62)
        } else {
            BTN_BG
        },
    );
    g.text(
        r.center(),
        Align2::CENTER_CENTER,
        "Q",
        FontId::proportional(12.0),
        if enabled {
            TEXT
        } else {
            Color32::from_gray(0x78)
        },
    );
    resp.is_some_and(|r| r.clicked())
}

pub fn show(ui: &mut Ui, p: &mut Project, s: &mut UiState) {
    let area = ui.available_rect_before_wrap();
    ui.allocate_rect(area, Sense::hover());
    let g = ui.painter_at(area);
    g.rect_filled(area, 0.0, PANEL_BG);
    let tab_bar = Rect::from_min_size(area.min, vec2(area.width(), TAB_H));
    let region = target_region(p, s);
    // A Pattern or Drummer region has its own editor.
    let generated = region.and_then(|(t, r)| {
        p.tracks[t].regions[r]
            .generated
            .as_ref()
            .map(|g| matches!(g.source, crate::model::Generator::Drummer(_)))
    });
    // Ordinary MIDI regions can be shown as a score as well.
    let ordinary =
        region.is_some_and(|(t, r)| generated.is_none() && p.tracks[t].regions[r].folder.is_none());
    let active = match generated {
        None if ordinary && s.score_tab => 1,
        None => 0,
        Some(false) => 2,
        Some(true) => 3,
    };
    if let Some(i) = tabs(ui, &g, tab_bar, active, ordinary) {
        s.score_tab = i == 1;
    }
    if let (Some((ti, ri)), true) = (region, active == 1) {
        s.piano_focus = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|pt| area.contains(pt));
        let body = Rect::from_min_max(pos2(area.left(), tab_bar.bottom()), area.max);
        crate::score::show(ui, p, s, ti, ri, body);
        return;
    }
    if let (Some((ti, ri)), Some(_)) = (region, generated) {
        s.piano_focus = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|pt| area.contains(pt));
        let body = Rect::from_min_max(pos2(area.left(), tab_bar.bottom()), area.max);
        crate::step_editor::show(ui, p, s, ti, ri, body);
        return;
    }
    let bar = Rect::from_min_size(
        pos2(area.left(), tab_bar.bottom()),
        vec2(area.width(), TOOLBAR_H),
    );
    let body = Rect::from_min_max(pos2(area.left(), bar.bottom()), area.max);
    let hovered = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|pt| area.contains(pt));
    s.piano_focus = hovered;

    let has_sel = !s.piano.selected.is_empty();
    let mut act = Actions {
        delete: false,
        select_all: false,
        quantize: false,
        scale: false,
        gen: None,
        transform: None,
        can_undo: s.can_undo,
        can_redo: s.can_redo,
        undo: None,
    };
    let mut snap = s.tracks.snap;
    toolbar(ui, bar, &mut s.piano, has_sel, &mut snap, &mut act);
    s.tracks.snap = snap;
    if let Some(preset) = act.transform {
        s.transform.open_with(preset);
    }
    if act.undo.is_some() {
        s.undo_cmd = act.undo;
    }

    let Some((ti, ri)) = region else {
        g.text(
            body.center(),
            Align2::CENTER_CENTER,
            tr("Select a MIDI region to edit its notes"),
            FontId::proportional(13.0),
            TEXT_DIM,
        );
        return;
    };
    // A take folder's notes are its comp: they are edited after it is flattened.
    if p.tracks[ti].regions[ri].folder.is_some() {
        g.text(
            body.center(),
            Align2::CENTER_CENTER,
            tr("This is a take folder: flatten it to edit its notes"),
            FontId::proportional(13.0),
            TEXT_DIM,
        );
        return;
    }
    let origin = p.region_start_beats(&p.tracks[ti].regions[ri]);
    // The bar and beat length where the region starts (the grid draws every bar on its own).
    let bpb = p.bar_len_at(origin);
    let unit = p.beat_unit_at(origin);
    let (region_name, start_bar, len_beats) = {
        let r = &p.tracks[ti].regions[ri];
        (r.name.clone(), r.start_bar, p.region_len_beats(r) as f32)
    };
    let track_name = p.tracks[ti].name.clone();
    let region_color = region_bar_color(p.tracks[ti].color);
    let position = p.position_beats - origin;

    // Layout.
    let insp = Rect::from_min_size(body.min, vec2(INSPECTOR_W, body.height()));
    let editor = Rect::from_min_max(pos2(insp.right(), body.top()), body.max);
    let lower = editor.bottom() - SB_H - VEL_H - 4.0;
    let keys = Rect::from_min_max(
        pos2(editor.left(), editor.top() + RULER_H + REGION_H),
        pos2(editor.left() + KEYS_W, lower),
    );
    let grid = Rect::from_min_max(
        pos2(keys.right(), keys.top()),
        pos2(editor.right() - SB_H, lower),
    );
    let hbar = Rect::from_min_max(
        pos2(grid.left(), grid.bottom()),
        pos2(grid.right(), grid.bottom() + SB_H),
    );
    let vbar = Rect::from_min_max(
        pos2(grid.right(), grid.top()),
        pos2(editor.right(), grid.bottom()),
    );
    let vel_rect = Rect::from_min_max(
        pos2(grid.left(), hbar.bottom() + 4.0),
        pos2(grid.right(), editor.bottom()),
    );
    let vel_label = Rect::from_min_max(
        pos2(keys.left(), vel_rect.top()),
        pos2(keys.right(), vel_rect.bottom()),
    );
    let ruler = Rect::from_min_max(
        pos2(grid.left(), editor.top()),
        pos2(editor.right(), editor.top() + RULER_H),
    );
    let region_bar = Rect::from_min_max(
        pos2(grid.left(), ruler.bottom()),
        pos2(editor.right(), grid.top()),
    );

    let v = &mut s.piano;
    let (down, now) = ui.input(|i| (i.pointer.primary_down(), i.time));
    if v.held.is_some() && !down {
        match v.release_at {
            Some(t) if now < t => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(30)),
            _ => {
                audition(&mut s.audition, &mut v.held, None, 0, 0);
                v.release_at = None;
            }
        }
    }
    let track_u8 = ti.min(u16::MAX as usize) as u16;
    let notes_len = p.tracks[ti].regions[ri].notes.len();
    v.selected.retain(|i| *i < notes_len);

    // Centre on the notes when a different region is opened.
    if v.centered_for != Some((ti, ri)) {
        v.centered_for = Some((ti, ri));
        v.fit = true;
        let notes = &p.tracks[ti].regions[ri].notes;
        let (lo, hi) = notes
            .iter()
            .fold((127u8, 0u8), |(a, b), n| (a.min(n.pitch), b.max(n.pitch)));
        let mid = if notes.is_empty() {
            60.0
        } else {
            (lo as f32 + hi as f32) / 2.0
        };
        v.scroll_y = (127.0 - mid) * v.key_h - grid.height() / 2.0;
        v.scroll_x = 0.0;
        v.selected.clear();
    }

    if v.fit {
        v.fit = false;
        v.beat_px = ((grid.width() - 16.0) / len_beats.max(1.0)).clamp(12.0, 400.0);
        v.scroll_x = 0.0;
    }

    // Wheel: vertical scroll; Shift = horizontal; Ctrl/Cmd = horizontal zoom.
    if ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|pt| editor.contains(pt))
    {
        let (d, m) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers));
        if m.command && d.y != 0.0 {
            v.beat_px = (v.beat_px * (1.0 + d.y * 0.003)).clamp(12.0, 400.0);
        } else if m.shift {
            v.scroll_x -= d.y + d.x;
        } else {
            v.scroll_x -= d.x;
            v.scroll_y -= d.y;
        }
    }
    v.scroll_y = v
        .scroll_y
        .clamp(0.0, (128.0 * v.key_h - grid.height()).max(0.0));
    let content_w = ((len_beats + 2.0) * v.beat_px).max(grid.width());
    let content_h = 128.0 * v.key_h;
    {
        let gs = ui.painter_at(Rect::from_min_max(hbar.min, vbar.max));
        gs.rect_filled(hbar, 0.0, Color32::from_gray(0x2a));
        gs.rect_filled(vbar, 0.0, Color32::from_gray(0x2a));
        let tw = hbar.width();
        let thumb_w = thumb_len(tw, grid.width(), content_w);
        let max_x = (content_w - grid.width()).max(1.0);
        let thumb_x = hbar.left() + (tw - thumb_w) * (v.scroll_x / max_x).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(
            pos2(thumb_x, hbar.top() + 2.0),
            vec2(thumb_w, hbar.height() - 4.0),
        );
        let r = ui.interact(thumb, id("hthumb"), Sense::drag());
        if r.dragged() {
            v.scroll_x += r.drag_delta().x * max_x / (tw - thumb_w).max(1.0);
        }
        gs.rect_filled(
            thumb,
            4.0,
            Color32::from_gray(if r.hovered() || r.dragged() {
                0x88
            } else {
                0x66
            }),
        );

        let th = vbar.height();
        let thumb_h = thumb_len(th, grid.height(), content_h);
        let max_y = (content_h - grid.height()).max(1.0);
        let thumb_y = vbar.top() + (th - thumb_h) * (v.scroll_y / max_y).clamp(0.0, 1.0);
        let thumb = Rect::from_min_size(
            pos2(vbar.left() + 2.0, thumb_y),
            vec2(vbar.width() - 4.0, thumb_h),
        );
        let r = ui.interact(thumb, id("vthumb"), Sense::drag());
        if r.dragged() {
            v.scroll_y += r.drag_delta().y * max_y / (th - thumb_h).max(1.0);
        }
        gs.rect_filled(
            thumb,
            4.0,
            Color32::from_gray(if r.hovered() || r.dragged() {
                0x88
            } else {
                0x66
            }),
        );
    }
    // While the transport plays or records, the view follows the playhead (see `follow_scroll`).
    if (p.playing || p.recording) && (0.0..=f64::from(len_beats)).contains(&position) {
        v.scroll_x = follow_scroll(v.scroll_x, grid.width(), position as f32 * v.beat_px);
    }
    v.scroll_y = v.scroll_y.clamp(0.0, (content_h - grid.height()).max(0.0));
    v.scroll_x = v.scroll_x.clamp(0.0, (content_w - grid.width()).max(0.0));
    let (beat_px, key_h, scroll_x, scroll_y) = (v.beat_px, v.key_h, v.scroll_x, v.scroll_y);
    let x_of = |beat: f32| grid.left() + beat * beat_px - scroll_x;
    let y_of = |pitch: i32| grid.top() + (127 - pitch) as f32 * key_h - scroll_y;
    let beat_at = |x: f32| (x - grid.left() + scroll_x) / beat_px;
    let pitch_at =
        |y: f32| (127 - ((y - grid.top() + scroll_y) / key_h).floor() as i32).clamp(0, 127);
    let step = piano_step(s.tracks.snap, beat_px, bpb, unit);
    let bars = bar_starts(
        p,
        origin,
        scroll_x / beat_px,
        (scroll_x + grid.width()) / beat_px,
    );

    // ---- Grid background
    let (active_root, active_scale) = v.active_scale(p.key);
    let gg = ui.painter_at(grid);
    gg.rect_filled(grid, 0.0, ROW_WHITE);
    let top_pitch = pitch_at(grid.top());
    let bottom_pitch = pitch_at(grid.bottom());
    for pitch in bottom_pitch..=top_pitch {
        let y = y_of(pitch);
        let row = Rect::from_min_size(pos2(grid.left(), y), vec2(grid.width(), key_h));
        let row_color = if v.scale_highlight {
            let in_scale = active_scale.contains(pitch as u8, active_root);
            let is_root = (pitch - active_root as i32).rem_euclid(12) == 0;
            if is_root {
                ROW_SCALE_ROOT
            } else if in_scale {
                if is_black(pitch) {
                    ROW_SCALE_IN_BLACK
                } else {
                    ROW_SCALE_IN_WHITE
                }
            } else {
                ROW_SCALE_OUT
            }
        } else if is_black(pitch) {
            ROW_BLACK
        } else {
            ROW_WHITE
        };
        gg.rect_filled(row, 0.0, row_color);
        if pitch % 12 == 0 {
            gg.line_segment(
                [row.left_bottom(), row.right_bottom()],
                Stroke::new(1.0, Color32::from_gray(0x44)),
            );
        }
    }
    let first = (scroll_x / beat_px).floor() as i32;
    let last = ((scroll_x + grid.width()) / beat_px).ceil() as i32;
    let sub = (step < 1.0 && step * beat_px >= 8.0).then_some(step);
    for b in first..=last {
        let bx = x_of(b as f32);
        gg.line_segment(
            [pos2(bx, grid.top()), pos2(bx, grid.bottom())],
            Stroke::new(1.0, Color32::from_gray(0x3a)),
        );
        if let Some(st) = sub {
            let mut k = st;
            while k < 1.0 {
                let sx = x_of(b as f32 + k);
                gg.line_segment(
                    [pos2(sx, grid.top()), pos2(sx, grid.bottom())],
                    Stroke::new(1.0, Color32::from_gray(0x33)),
                );
                k += st;
            }
        }
    }
    for &(rel, _) in &bars {
        let bx = x_of(rel as f32);
        gg.line_segment(
            [pos2(bx, grid.top()), pos2(bx, grid.bottom())],
            Stroke::new(1.0, Color32::from_gray(0x58)),
        );
    }
    // Outside the region: dim.
    let (rx0, rx1) = (x_of(0.0), x_of(len_beats));
    if rx0 > grid.left() {
        gg.rect_filled(
            Rect::from_min_max(grid.min, pos2(rx0.min(grid.right()), grid.bottom())),
            0.0,
            Color32::from_black_alpha(70),
        );
    }
    if rx1 < grid.right() {
        gg.rect_filled(
            Rect::from_min_max(pos2(rx1.max(grid.left()), grid.top()), grid.max),
            0.0,
            Color32::from_black_alpha(70),
        );
    }

    // ---- Piano keys: press to play, drag to glissando
    let kresp = ui.interact(keys, id("keys"), Sense::click_and_drag());
    if kresp.is_pointer_button_down_on() {
        if let Some(pt) = kresp.interact_pointer_pos() {
            audition(
                &mut s.audition,
                &mut v.held,
                Some(pitch_at(pt.y) as u8),
                100,
                track_u8,
            );
            v.release_at = None;
        }
    }

    // ---- Interaction
    let resp = ui.interact(grid, id("grid"), Sense::click_and_drag());
    let shift = ui.input(|i| i.modifiers.shift);
    let edge_beats = 10.0 / beat_px;
    let notes = &mut p.tracks[ti].regions[ri].notes;
    // Right-click deletes the note under the pointer.
    let (secondary, hover, down_now) = ui.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Secondary),
            i.pointer.hover_pos(),
            i.pointer.primary_down(),
        )
    });
    if let Some(pt) = hover.filter(|pt| grid.contains(*pt) && resp.hovered()) {
        let (beat, pitch) = (beat_at(pt.x), pitch_at(pt.y));
        let over_note = note_edit::hit_note(notes, beat, pitch as u8, edge_beats);
        if over_note.is_some_and(|(_, on_edge)| on_edge) || matches!(v.drag, Drag::Resize { .. }) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if secondary {
            if let Some((i, _)) = over_note {
                notes.remove(i);
                v.selected.clear();
                v.dirty = true;
            }
        }
    }
    if let Drag::Create { index } = v.drag {
        if down_now {
            if let (Some(n), Some(pt)) = (notes.get_mut(index), hover) {
                let len = snap_to((beat_at(pt.x) - n.start) as f64, step as f64) as f32;
                n.len = len.max(step.max(0.0625));
            }
        } else {
            v.drag = Drag::None;
            v.dirty = true;
        }
    }
    if resp.drag_started() && !matches!(v.drag, Drag::Create { .. }) {
        let origin = ui.input(|i| i.pointer.press_origin());
        if let Some(pt) = origin.or(resp.interact_pointer_pos()) {
            let (beat, pitch) = (beat_at(pt.x), pitch_at(pt.y));
            match note_edit::hit_note(notes, beat, pitch as u8, edge_beats) {
                Some((i, on_edge)) => {
                    audition(
                        &mut s.audition,
                        &mut v.held,
                        Some(notes[i].pitch),
                        notes[i].vel,
                        track_u8,
                    );
                    v.release_at = None;
                    if !v.selected.contains(&i) {
                        if shift {
                            v.selected.push(i);
                        } else {
                            v.selected = vec![i];
                        }
                    }
                    v.drag = if on_edge {
                        Drag::Resize {
                            anchor_beat: beat,
                            orig: v.selected.iter().map(|&k| (k, notes[k].len)).collect(),
                        }
                    } else {
                        Drag::Move {
                            anchor_beat: beat,
                            anchor_pitch: pitch,
                            orig: v
                                .selected
                                .iter()
                                .map(|&k| (k, notes[k].start, notes[k].pitch))
                                .collect(),
                        }
                    };
                }
                None if v.tool == Tool::Pencil && beat >= 0.0 => {
                    let start = (beat / step).floor() * step;
                    let pitch_u8 = if v.scale_lock {
                        snap_pitch_to_scale(pitch as u8, active_root, active_scale)
                    } else {
                        pitch as u8
                    };
                    notes.push(Note {
                        start,
                        len: step.max(0.0625),
                        pitch: pitch_u8,
                        vel: v.new_velocity,
                    });
                    let index = notes.len() - 1;
                    v.selected = vec![index];
                    v.drag = Drag::Create { index };
                    audition(
                        &mut s.audition,
                        &mut v.held,
                        Some(pitch_u8),
                        v.new_velocity,
                        track_u8,
                    );
                    v.release_at = None;
                    v.dirty = true;
                }
                None => {
                    if !shift {
                        v.selected.clear();
                    }
                    v.drag = Drag::Marquee { from: pt };
                }
            }
        }
    }
    if resp.dragged() {
        if let Some(pt) = resp.interact_pointer_pos() {
            let (beat, pitch) = (beat_at(pt.x), pitch_at(pt.y));
            match &v.drag {
                Drag::Move {
                    anchor_beat,
                    anchor_pitch,
                    orig,
                } => {
                    let delta = snap_to((beat - anchor_beat) as f64, step as f64) as f32;
                    let dp = pitch - anchor_pitch;
                    for &(i, start, pc) in orig {
                        notes[i].start = (start + delta).max(0.0);
                        let raw = (pc as i32 + dp).clamp(0, 127) as u8;
                        notes[i].pitch = if v.scale_lock {
                            snap_pitch_to_scale(raw, active_root, active_scale)
                        } else {
                            raw
                        };
                    }
                }
                Drag::Resize { anchor_beat, orig } => {
                    let delta = snap_to((beat - anchor_beat) as f64, step as f64) as f32;
                    for &(i, len) in orig {
                        notes[i].len = (len + delta).max(0.0625);
                    }
                }
                Drag::Marquee { from } => {
                    let (b0, p0) = (beat_at(from.x), pitch_at(from.y));
                    v.selected = note_edit::marquee(notes, b0, beat, p0 as u8, pitch as u8);
                }
                Drag::Create { index } => {
                    if let Some(n) = notes.get_mut(*index) {
                        n.len = (snap_to((beat - n.start) as f64, step as f64) as f32)
                            .max(step.max(0.0625));
                    }
                }
                Drag::None => {}
            }
            if let Drag::Move {
                orig, anchor_pitch, ..
            } = &v.drag
            {
                let first = orig.first().map(|o| o.2 as i32).unwrap_or(0);
                let raw = (first + pitch - anchor_pitch).clamp(0, 127) as u8;
                let now_pitch = if v.scale_lock {
                    snap_pitch_to_scale(raw, active_root, active_scale)
                } else {
                    raw
                };
                audition(&mut s.audition, &mut v.held, Some(now_pitch), 100, track_u8);
            }
        }
    }
    if resp.drag_stopped() {
        if matches!(
            v.drag,
            Drag::Move { .. } | Drag::Resize { .. } | Drag::Create { .. }
        ) {
            v.dirty = true;
        }
        v.drag = Drag::None;
    }
    if resp.clicked() {
        if let Some(pt) = resp.interact_pointer_pos() {
            match note_edit::hit_note(notes, beat_at(pt.x), pitch_at(pt.y) as u8, 0.0) {
                Some((i, _)) if shift => {
                    if let Some(k) = v.selected.iter().position(|x| *x == i) {
                        v.selected.remove(k);
                    } else {
                        v.selected.push(i);
                    }
                }
                Some((i, _)) => {
                    v.selected = vec![i];
                    audition(
                        &mut s.audition,
                        &mut v.held,
                        Some(notes[i].pitch),
                        notes[i].vel,
                        track_u8,
                    );
                    v.release_at = Some(now + 0.25);
                }
                // A click (press and release without dragging) on empty space creates a note.
                None if !shift => {
                    let (beat, pitch) = (beat_at(pt.x), pitch_at(pt.y));
                    if beat >= 0.0 {
                        let start = (beat / step).floor() * step;
                        let pitch_u8 = if v.scale_lock {
                            snap_pitch_to_scale(pitch as u8, active_root, active_scale)
                        } else {
                            pitch as u8
                        };
                        notes.push(Note {
                            start,
                            len: step.max(0.0625),
                            pitch: pitch_u8,
                            vel: v.new_velocity,
                        });
                        v.selected = vec![notes.len() - 1];
                        audition(
                            &mut s.audition,
                            &mut v.held,
                            Some(pitch_u8),
                            v.new_velocity,
                            track_u8,
                        );
                        v.release_at = Some(now + 0.25);
                        v.dirty = true;
                    }
                }
                None => {}
            }
        }
    }
    // ---- Velocity lane (FL Studio style): drag a stem up or down to set that note's velocity.
    let vresp = ui.interact(vel_rect, id("vel_lane"), Sense::click_and_drag());
    if vresp.drag_started() || vresp.clicked() {
        let origin = ui.input(|i| i.pointer.press_origin());
        if let Some(pt) = origin.or(vresp.interact_pointer_pos()) {
            let near = |n: &Note| (x_of(n.start) - pt.x).abs();
            let best = notes
                .iter()
                .enumerate()
                .filter(|(_, n)| near(n) <= 7.0)
                .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
                .map(|(i, _)| i);
            v.vel_drag = best;
            if let Some(i) = best {
                if !v.selected.contains(&i) {
                    v.selected = vec![i];
                }
            }
        }
    }
    if let Some(i) = v.vel_drag {
        match (down_now, hover) {
            (true, Some(pt)) => {
                let nv = (((vel_rect.bottom() - pt.y) / vel_rect.height()) * 127.0)
                    .round()
                    .clamp(1.0, 127.0) as i32;
                if let Some(cur) = notes.get(i).map(|n| n.vel as i32) {
                    let delta = nv - cur;
                    let targets = if v.selected.contains(&i) {
                        v.selected.clone()
                    } else {
                        vec![i]
                    };
                    for k in targets {
                        if let Some(n) = notes.get_mut(k) {
                            n.vel = (n.vel as i32 + delta).clamp(1, 127) as u8;
                        }
                    }
                    v.dirty = true;
                }
            }
            (true, None) => {}
            (false, _) => v.vel_drag = None,
        }
    }

    // ---- Keyboard (only while the pointer is over the editor)
    if hovered && !ui.ctx().egui_wants_keyboard_input() {
        let (del, all, q, up, down, left, right, big) = ui.input(|i| {
            (
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.modifiers.command && i.key_pressed(Key::A),
                !i.modifiers.command && i.key_pressed(Key::Q),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.modifiers.shift,
            )
        });
        if ui.input(|i| i.key_pressed(Key::P) && !i.modifiers.command) {
            v.tool = Tool::Pencil;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            v.tool = Tool::Pointer;
        }
        act.delete |= del;
        act.select_all |= all;
        act.quantize |= q;
        let dp = (up as i32 - down as i32) * if big { 12 } else { 1 };
        let dt = (right as i32 - left as i32) as f32 * step;
        if (dp != 0 || dt != 0.0) && !v.selected.is_empty() {
            for &i in &v.selected {
                if dp != 0 {
                    notes[i].pitch = if v.scale_lock && dp.abs() == 1 {
                        step_pitch_in_scale(notes[i].pitch, dp, active_root, active_scale)
                    } else {
                        let raw = (notes[i].pitch as i32 + dp).clamp(0, 127) as u8;
                        if v.scale_lock {
                            snap_pitch_to_scale(raw, active_root, active_scale)
                        } else {
                            raw
                        }
                    };
                }
                notes[i].start = (notes[i].start + dt).max(0.0);
            }
            v.dirty = true;
        }
    }
    if act.select_all {
        v.selected = (0..notes.len()).collect();
    }

    // ---- Inspector (left): quantize, scale quantize, velocity
    let gi = ui.painter_at(insp);
    gi.rect_filled(insp, 0.0, PANEL_BG);
    gi.line_segment(
        [insp.right_top(), insp.right_bottom()],
        Stroke::new(1.0, Color32::from_gray(0x24)),
    );
    let ix = insp.left() + 12.0;
    let iw = insp.width() - 24.0;
    let mut y = insp.top() + 10.0;
    let n_sel = v.selected.len();
    // Region header: icon, name and track, like Logic's MIDI region inspector.
    let icon = Rect::from_min_size(pos2(ix, y - 2.0), vec2(26.0, 22.0));
    crate::track_icons::draw_icon(&gi, icon, crate::track_icons::IconKind::Note);
    let font = FontId::proportional(12.0);
    let name = crate::mixer::elide(&gi, &region_name, &font, iw - 70.0);
    gi.text(
        pos2(insp.center().x, y + 2.0),
        Align2::CENTER_CENTER,
        name,
        font,
        TEXT,
    );
    let font = FontId::proportional(10.0);
    let sub = crate::mixer::elide(&gi, &trf("on Track {}", &[&track_name]), &font, iw - 70.0);
    gi.text(
        pos2(insp.center().x, y + 16.0),
        Align2::CENTER_CENTER,
        sub,
        font,
        TEXT_DIM,
    );
    let box_r = Rect::from_min_size(pos2(ix + iw - 24.0, y), vec2(24.0, 18.0));
    gi.rect_filled(box_r, 3.0, Color32::from_gray(0x4a));
    gi.rect_stroke(
        Rect::from_center_size(box_r.center(), vec2(10.0, 8.0)),
        1.5,
        Stroke::new(1.0, Color32::from_gray(0xc0)),
        StrokeKind::Inside,
    );
    y += 46.0;

    gi.text(
        pos2(ix, y),
        Align2::LEFT_TOP,
        tr("Time Quantize (classic)"),
        FontId::proportional(11.5),
        TEXT_DIM,
    );
    y += 18.0;
    let grid_r = Rect::from_min_size(pos2(ix, y), vec2(iw - 38.0, 20.0));
    let gresp = popup_button(ui, &gi, grid_r, id("grid_popup"), tr(GRIDS[v.grid].0));
    egui::Popup::menu(&gresp).show(|ui| {
        for (i, (label, _)) in GRIDS.iter().enumerate() {
            if ui.selectable_label(v.grid == i, tr(label)).clicked() {
                v.grid = i;
                ui.close();
            }
        }
    });
    if small_q(
        ui,
        &gi,
        Rect::from_min_size(pos2(ix + iw - 30.0, y), vec2(30.0, 20.0)),
        "time",
        true,
    ) {
        act.quantize = true;
    }
    y += 34.0;
    for (label, key, value) in [
        (tr("Strength"), "strength", &mut v.strength),
        (tr("Swing"), "swing", &mut v.swing),
    ] {
        gi.text(
            pos2(ix, y),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(11.5),
            TEXT_DIM,
        );
        gi.text(
            pos2(ix + iw, y),
            Align2::RIGHT_TOP,
            format!("{}", (*value * 100.0).round() as i32),
            FontId::proportional(11.5),
            TEXT,
        );
        y += 18.0;
        let r = Rect::from_min_size(pos2(ix, y), vec2(iw, 14.0));
        if let Some(n) = slider_h(ui, &gi, r, id(key), *value, true) {
            *value = n;
        }
        y += 28.0;
    }
    gi.line_segment(
        [
            pos2(insp.left() + 6.0, y - 8.0),
            pos2(insp.right() - 6.0, y - 8.0),
        ],
        Stroke::new(1.0, Color32::from_gray(0x2c)),
    );
    y += 4.0;

    gi.text(
        pos2(ix, y),
        Align2::LEFT_TOP,
        tr("Scale Quantize"),
        FontId::proportional(11.5),
        TEXT_DIM,
    );
    y += 18.0;
    let root_r = Rect::from_min_size(pos2(ix, y), vec2(70.0, 20.0));
    let root_text = v.scale_root.map_or(tr("Off"), |r| ROOTS[r as usize]);
    let rresp = popup_button(ui, &gi, root_r, id("root_popup"), root_text);
    egui::Popup::menu(&rresp).show(|ui| {
        if ui
            .selectable_label(v.scale_root.is_none(), tr("Off"))
            .clicked()
        {
            v.scale_root = None;
            ui.close();
        }
        for (i, r) in ROOTS.iter().enumerate() {
            if ui
                .selectable_label(v.scale_root == Some(i as u8), *r)
                .clicked()
            {
                v.scale_root = Some(i as u8);
                ui.close();
            }
        }
    });
    let mode_r = Rect::from_min_size(pos2(ix + 76.0, y), vec2(iw - 76.0 - 38.0, 20.0));
    let mresp = popup_button(ui, &gi, mode_r, id("mode_popup"), tr(MODES[v.scale_mode].0));
    egui::Popup::menu(&mresp).show(|ui| {
        for (i, (label, _)) in MODES.iter().enumerate() {
            if ui.selectable_label(v.scale_mode == i, tr(label)).clicked() {
                v.scale_mode = i;
                ui.close();
            }
        }
    });
    if small_q(
        ui,
        &gi,
        Rect::from_min_size(pos2(ix + iw - 30.0, y), vec2(30.0, 20.0)),
        "scale",
        v.scale_root.is_some(),
    ) {
        act.scale = true;
    }
    y += 38.0;
    gi.line_segment(
        [
            pos2(insp.left() + 6.0, y - 10.0),
            pos2(insp.right() - 6.0, y - 10.0),
        ],
        Stroke::new(1.0, Color32::from_gray(0x2c)),
    );

    // Velocity of the selection (average), or the velocity for new notes.
    let vel = if n_sel == 0 {
        v.new_velocity as f32
    } else {
        v.selected.iter().map(|&i| notes[i].vel as f32).sum::<f32>() / n_sel as f32
    };
    gi.text(
        pos2(ix, y),
        Align2::LEFT_TOP,
        tr("Velocity"),
        FontId::proportional(11.5),
        TEXT_DIM,
    );
    gi.text(
        pos2(ix + iw, y),
        Align2::RIGHT_TOP,
        format!("{}", vel.round() as i32),
        FontId::proportional(11.5),
        TEXT,
    );
    y += 18.0;
    if let Some(n) = slider_h(
        ui,
        &gi,
        Rect::from_min_size(pos2(ix, y), vec2(iw, 14.0)),
        id("velocity"),
        vel / 127.0,
        true,
    ) {
        let new = (n * 127.0).round().clamp(1.0, 127.0) as u8;
        if n_sel == 0 {
            v.new_velocity = new;
        } else {
            let d = new as i32 - vel.round() as i32;
            for &i in &v.selected {
                notes[i].vel = (notes[i].vel as i32 + d).clamp(1, 127) as u8;
            }
            v.dirty = true;
        }
    }

    // Automation / MIDI: what the lane under the notes shows (Note Velocity).
    let ay = insp.bottom() - 112.0;
    if ay > y + 24.0 {
        gi.text(
            pos2(ix, ay),
            Align2::LEFT_TOP,
            tr("Automation/MIDI"),
            FontId::proportional(11.5),
            TEXT_DIM,
        );
        let power = Rect::from_min_size(pos2(ix, ay + 18.0), vec2(26.0, 20.0));
        gi.rect_filled(power, 3.0, Color32::from_rgb(0x2a, 0x5a, 0xb0));
        gi.circle_stroke(power.center(), 5.0, Stroke::new(1.3, Color32::WHITE));
        let region_btn =
            Rect::from_min_size(pos2(ix + 28.0, ay + 18.0), vec2(iw - 28.0 - 34.0, 20.0));
        gi.rect_filled(region_btn, 0.0, BLUE);
        gi.text(
            region_btn.center(),
            Align2::CENTER_CENTER,
            tr("Region"),
            FontId::proportional(11.5),
            Color32::WHITE,
        );
        let curve = Rect::from_min_size(pos2(ix + iw - 30.0, ay + 18.0), vec2(30.0, 20.0));
        gi.rect_filled(curve, 3.0, Color32::from_gray(0x4a));
        let box_r = Rect::from_min_size(pos2(ix, ay + 42.0), vec2(iw, 44.0));
        gi.rect_filled(box_r, 3.0, Color32::from_gray(0x30));
        gi.text(
            pos2(box_r.center().x, box_r.top() + 10.0),
            Align2::CENTER_CENTER,
            tr("Note Velocity"),
            FontId::proportional(11.5),
            Color32::from_rgb(0x4c, 0xe0, 0x4c),
        );
    }

    let hint = tr("Click: add · Drag: select · Del/Right-click: delete");
    let hint_font = FontId::proportional(10.5);
    let hint_text = crate::mixer::elide(&gi, hint, &hint_font, iw);
    gi.text(
        pos2(ix, insp.bottom() - 18.0),
        Align2::LEFT_TOP,
        hint_text,
        hint_font,
        Color32::from_gray(0x88),
    );

    // ---- Apply toolbar/inspector actions
    let targets: Vec<usize> = if v.selected.is_empty() {
        (0..notes.len()).collect()
    } else {
        v.selected.clone()
    };
    if act.quantize {
        note_edit::quantize(notes, &targets, GRIDS[v.grid].1, v.strength, v.swing);
        v.dirty = true;
    }
    if act.scale {
        if let Some(root) = v.scale_root {
            note_edit::scale_quantize(notes, &targets, root, MODES[v.scale_mode].1);
            v.dirty = true;
        }
    }
    if act.delete && !v.selected.is_empty() {
        let mut sel = std::mem::take(&mut v.selected);
        sel.sort_unstable_by(|a, b| b.cmp(a));
        for i in sel {
            if i < notes.len() {
                notes.remove(i);
            }
        }
        v.dirty = true;
    }
    if let Some(gen_cmd) = act.gen {
        let start_beat = position.max(0.0);
        let root_pitch = v
            .selected
            .first()
            .and_then(|&i| notes.get(i))
            .map(|n| n.pitch)
            .unwrap_or(60 + active_root);
        let generated = match gen_cmd {
            GenAction::Euclidean5_16 => {
                generate_euclidean_pattern(16, 5, 0, start_beat, 0.25, root_pitch, 100)
            }
            GenAction::Euclidean3_8 => {
                generate_euclidean_pattern(8, 3, 0, start_beat, 0.5, root_pitch, 100)
            }
            GenAction::DiatonicTriad => {
                generate_scale_chord(root_pitch, active_root, active_scale, 3, start_beat, 1.0, 96)
            }
            GenAction::Diatonic7th => {
                generate_scale_chord(root_pitch, active_root, active_scale, 4, start_beat, 1.0, 96)
            }
        };
        if !generated.is_empty() {
            let first_idx = notes.len();
            notes.extend(generated);
            v.selected = (first_idx..notes.len()).collect();
            v.dirty = true;
        }
    }

    // ---- Draw keys, notes, ruler, playhead (after edits so they show immediately)
    let notes = &p.tracks[ti].regions[ri].notes;
    let gk = ui.painter_at(keys);
    gk.rect_filled(keys, 0.0, Color32::from_gray(0x20));
    for pitch in bottom_pitch..=top_pitch {
        let y = y_of(pitch);
        let row = Rect::from_min_size(pos2(keys.left(), y), vec2(KEYS_W, key_h));
        if is_black(pitch) {
            gk.rect_filled(
                Rect::from_min_size(row.min, vec2(KEYS_W * 0.62, key_h)),
                0.0,
                Color32::from_gray(0x14),
            );
            gk.rect_filled(
                Rect::from_min_max(pos2(row.left() + KEYS_W * 0.62, row.top()), row.max),
                0.0,
                Color32::from_gray(0xe2),
            );
        } else {
            gk.rect_filled(row, 0.0, Color32::from_gray(0xee));
            gk.line_segment(
                [row.left_bottom(), row.right_bottom()],
                Stroke::new(1.0, Color32::from_gray(0x9a)),
            );
        }
        if v.held == Some(pitch as u8) {
            gk.rect_filled(
                row,
                0.0,
                Color32::from_rgba_unmultiplied(0x2f, 0x6f, 0xd8, 200),
            );
        }
        if pitch % 12 == 0 {
            gk.text(
                pos2(keys.right() - 4.0, y + key_h / 2.0),
                Align2::RIGHT_CENTER,
                c_label(pitch),
                FontId::proportional(9.5),
                Color32::from_gray(0x30),
            );
        }
    }
    // Ghost notes from other visible, unmuted MIDI tracks (drawn behind active notes).
    if v.ghost_notes {
        for gn in collect_ghost_notes(p, ti, ri) {
            let r = Rect::from_min_size(
                pos2(x_of(gn.start), y_of(gn.pitch as i32) + 1.0),
                vec2((gn.len * beat_px).max(3.0), key_h - 2.0),
            );
            if r.right() < grid.left()
                || r.left() > grid.right()
                || r.bottom() < grid.top()
                || r.top() > grid.bottom()
            {
                continue;
            }
            let fill = Color32::from_rgba_unmultiplied(gn.color.r(), gn.color.g(), gn.color.b(), 26);
            let edge = Color32::from_rgba_unmultiplied(gn.color.r(), gn.color.g(), gn.color.b(), 96);
            gg.rect_filled(r, 1.5, fill);
            gg.rect_stroke(r, 1.5, Stroke::new(1.0, edge), StrokeKind::Inside);
        }
    }
    for (i, n) in notes.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(x_of(n.start), y_of(n.pitch as i32) + 1.0),
            vec2((n.len * beat_px).max(3.0), key_h - 2.0),
        );
        if r.right() < grid.left()
            || r.left() > grid.right()
            || r.bottom() < grid.top()
            || r.top() > grid.bottom()
        {
            continue;
        }
        let selected = v.selected.contains(&i);
        // Logic draws a note with a light edge of its velocity colour around a deeper body.
        let color = velocity_color(n.vel);
        let (fill, edge) = if selected {
            (NOTE_SEL, Color32::WHITE)
        } else {
            (
                color.lerp_to_gamma(Color32::from_gray(0x80), 0.3),
                color.lerp_to_gamma(Color32::WHITE, 0.65),
            )
        };
        gg.rect_filled(r, 1.5, fill);
        gg.rect_stroke(r, 1.5, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    if let Drag::Marquee { from } = &v.drag {
        if let Some(now) = ui.input(|i| i.pointer.hover_pos()) {
            let r = Rect::from_two_pos(*from, now);
            gg.rect_filled(r, 0.0, Color32::from_white_alpha(22));
            gg.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, Color32::from_white_alpha(150)),
                StrokeKind::Inside,
            );
        }
    }

    // Velocity lane.
    let gv = ui.painter_at(Rect::from_min_max(vel_label.min, vel_rect.max));
    gv.rect_filled(vel_label, 0.0, Color32::from_gray(0x2c));
    gv.text(
        vel_label.center(),
        Align2::CENTER_CENTER,
        tr("Velocity"),
        FontId::proportional(10.5),
        TEXT_DIM,
    );
    gv.rect_filled(vel_rect, 0.0, ROW_WHITE);
    for f in [0.25f32, 0.5, 0.75] {
        let y = vel_rect.bottom() - f * vel_rect.height();
        gv.line_segment(
            [pos2(vel_rect.left(), y), pos2(vel_rect.right(), y)],
            Stroke::new(1.0, Color32::from_gray(0x36)),
        );
    }
    for &(rel, _) in &bars {
        let bx = x_of(rel as f32);
        gv.line_segment(
            [pos2(bx, vel_rect.top()), pos2(bx, vel_rect.bottom())],
            Stroke::new(1.0, Color32::from_gray(0x44)),
        );
    }
    for (i, n) in p.tracks[ti].regions[ri].notes.iter().enumerate() {
        let x = x_of(n.start);
        if x < vel_rect.left() - 4.0 || x > vel_rect.right() + 4.0 {
            continue;
        }
        let top = vel_rect.bottom() - n.vel as f32 / 127.0 * (vel_rect.height() - 6.0);
        let col = if v.selected.contains(&i) {
            NOTE_SEL
        } else {
            Color32::from_rgb(115, 197, 113)
        };
        // Logic shows each note's velocity as a dot with a line along the note.
        let end = x_of(n.start + n.len);
        gv.line_segment(
            [pos2(x, top), pos2(end.max(x + 2.0), top)],
            Stroke::new(1.5, col),
        );
        gv.circle_filled(pos2(x, top), 2.5, Color32::from_rgb(131, 218, 127));
    }

    // Ruler (absolute bar numbers) and region strip.
    let gr = ui.painter_at(Rect::from_min_max(
        pos2(keys.left(), editor.top()),
        editor.max,
    ));
    gr.rect_filled(
        Rect::from_min_max(
            pos2(keys.left(), editor.top()),
            pos2(editor.right(), grid.top()),
        ),
        0.0,
        Color32::from_gray(0x1f),
    );
    // The part of the ruler over the region is gold, as in Logic.
    let ruler_gold = Color32::from_rgb(
        (region_color.r() as f32 * 0.66) as u8,
        (region_color.g() as f32 * 0.64) as u8,
        (region_color.b() as f32 * 0.64) as u8,
    );
    let gold = Rect::from_min_max(
        pos2(rx0.max(grid.left()), ruler.top()),
        pos2(rx1.min(grid.right()), ruler.bottom()),
    );
    if gold.width() > 0.0 {
        gr.rect_filled(gold, 0.0, ruler_gold);
    }
    let label_every = [1i32, 2, 4, 8, 16]
        .into_iter()
        .find(|n| *n as f32 * bpb as f32 * beat_px >= 36.0)
        .unwrap_or(32);
    for &(rel, bar0) in &bars {
        let x = x_of(rel as f32);
        gr.line_segment(
            [pos2(x, ruler.top() + 3.0), pos2(x, ruler.bottom())],
            Stroke::new(1.0, Color32::from_gray(0x78)),
        );
        if (bar0 as i32 - (start_bar as i32 - 1)) % label_every == 0 {
            gr.text(
                pos2(x + 3.0, ruler.top() + 4.0),
                Align2::LEFT_TOP,
                format!("{}", bar0 + 1),
                FontId::proportional(11.0),
                TEXT,
            );
        }
    }
    let strip = Rect::from_min_max(
        pos2(rx0.max(region_bar.left()), region_bar.top() + 1.0),
        pos2(rx1.min(region_bar.right()), region_bar.bottom()),
    );
    if strip.width() > 0.0 {
        gr.rect_filled(strip, 0.0, region_color);
        gr.rect_stroke(
            strip,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(27, 21, 14)),
            StrokeKind::Inside,
        );
        gr.text(
            pos2(strip.left() + 6.0, strip.center().y),
            Align2::LEFT_CENTER,
            &region_name,
            FontId::proportional(10.5),
            Color32::from_gray(0x20),
        );
    }
    gr.line_segment(
        [
            pos2(keys.left(), grid.top()),
            pos2(editor.right(), grid.top()),
        ],
        Stroke::new(1.0, Color32::from_gray(0x20)),
    );
    let px = x_of(position as f32);
    if px >= grid.left() && px <= grid.right() {
        gg.line_segment(
            [pos2(px, grid.top()), pos2(px, grid.bottom())],
            Stroke::new(1.0, crate::tracks_area::playhead_colors(p.recording).0),
        );
        gr.add(Shape::convex_polygon(
            vec![
                pos2(px - 5.0, ruler.top() + 2.0),
                pos2(px + 5.0, ruler.top() + 2.0),
                pos2(px, ruler.top() + 10.0),
            ],
            crate::tracks_area::playhead_colors(p.recording).1,
            Stroke::NONE,
        ));
    }

    // Rebuild the engine song once per gesture, not on every frame of a drag.
    if v.dirty && !ui.input(|i| i.pointer.any_down()) {
        v.dirty = false;
        p.song_rev += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoomed_out_smart_snap_uses_the_signature_beat() {
        assert_eq!(piano_step(Snap::Smart, 10.0, 4.0, 1.0), 1.0);
        assert_eq!(piano_step(Snap::Smart, 10.0, 3.0, 0.5), 0.5);
        assert_eq!(piano_step(Snap::Smart, 100.0, 3.0, 0.5), 0.125);
        assert_eq!(piano_step(Snap::Beat, 100.0, 3.0, 0.5), 0.5);
    }

    #[test]
    fn follow_keeps_the_view_while_the_playhead_is_visible() {
        // Visible range is [100, 500]; a playhead inside it changes nothing.
        assert_eq!(follow_scroll(100.0, 400.0, 300.0), 100.0);
        assert_eq!(follow_scroll(100.0, 400.0, 100.0), 100.0);
        assert_eq!(follow_scroll(100.0, 400.0, 500.0), 100.0);
    }

    #[test]
    fn follow_pages_forward_when_the_playhead_leaves_the_right_edge() {
        // Issue 150: once the playhead passes the visible range the view must page to it.
        let scroll = follow_scroll(100.0, 400.0, 900.0);
        assert_eq!(scroll, 900.0 - FOLLOW_MARGIN);
        // And the playhead is then on screen.
        assert!((scroll..=scroll + 400.0).contains(&900.0));
    }

    #[test]
    fn follow_pages_back_when_the_playhead_is_before_the_view() {
        // A loop back or a locate to the left.
        assert_eq!(
            follow_scroll(800.0, 400.0, 50.0),
            (50.0 - FOLLOW_MARGIN).max(0.0)
        );
        assert_eq!(follow_scroll(800.0, 400.0, 2.0), 0.0);
    }

    #[test]
    fn follow_ignores_a_non_finite_playhead() {
        assert_eq!(follow_scroll(120.0, 400.0, f32::NAN), 120.0);
        assert_eq!(follow_scroll(120.0, f32::INFINITY, 300.0), 120.0);
    }

    #[test]
    fn a_scrollbar_shorter_than_its_thumb_does_not_crash() {
        // The crash report: a 23 px scrollbar, thumb at least 24 px.
        assert_eq!(thumb_len(23.0, 100.0, 2000.0), 23.0);
        assert_eq!(thumb_len(0.0, 100.0, 2000.0), 0.0);
        assert_eq!(thumb_len(-5.0, 100.0, 2000.0), 0.0);
        // Normal sizes: proportional, with the minimum, never past the bar.
        assert_eq!(thumb_len(400.0, 100.0, 200.0), 200.0);
        assert_eq!(thumb_len(400.0, 1.0, 10_000.0), MIN_THUMB);
        assert_eq!(thumb_len(400.0, 500.0, 200.0), 400.0);
        // Nothing to scroll, or no size yet.
        assert_eq!(thumb_len(400.0, 0.0, 0.0), 400.0);
        assert_eq!(thumb_len(400.0, f32::NAN, 200.0), 400.0);
    }

    #[test]
    fn snap_pitch_to_scale_major_minor_and_pentatonic() {
        // C Major: {C, D, E, F, G, A, B}
        assert_eq!(snap_pitch_to_scale(60, 0, Scale::Major), 60); // C stays C
        assert_eq!(snap_pitch_to_scale(61, 0, Scale::Major), 60); // C# -> C (tie goes down)
        assert_eq!(snap_pitch_to_scale(63, 0, Scale::Major), 62); // D# -> D
        assert_eq!(snap_pitch_to_scale(66, 0, Scale::Major), 65); // F# -> F
        assert_eq!(snap_pitch_to_scale(70, 0, Scale::Major), 69); // A# -> A

        // A Minor (root 9): {A, B, C, D, E, F, G}
        assert_eq!(snap_pitch_to_scale(69, 9, Scale::Minor), 69); // A stays A
        assert_eq!(snap_pitch_to_scale(68, 9, Scale::Minor), 67); // G# -> G
        assert_eq!(snap_pitch_to_scale(60, 9, Scale::Minor), 60); // C stays C
        assert_eq!(snap_pitch_to_scale(61, 9, Scale::Minor), 60); // C# -> C

        // C Minor Pentatonic: {C, D#, F, G, A#}
        assert_eq!(snap_pitch_to_scale(60, 0, Scale::MinorPentatonic), 60); // C
        assert_eq!(snap_pitch_to_scale(61, 0, Scale::MinorPentatonic), 60); // C# -> C (dist 1 vs 2)
        assert_eq!(snap_pitch_to_scale(62, 0, Scale::MinorPentatonic), 63); // D -> D# (dist 1 vs 2)
        assert_eq!(snap_pitch_to_scale(64, 0, Scale::MinorPentatonic), 63); // E -> D# (tie goes down)
        assert_eq!(snap_pitch_to_scale(66, 0, Scale::MinorPentatonic), 65); // F# -> F

        // C Major Pentatonic: {C, D, E, G, A}
        assert_eq!(snap_pitch_to_scale(65, 0, Scale::MajorPentatonic), 64); // F -> E (dist 1 vs 2)
        assert_eq!(snap_pitch_to_scale(66, 0, Scale::MajorPentatonic), 67); // F# -> G (dist 1 vs 2)
        assert_eq!(snap_pitch_to_scale(71, 0, Scale::MajorPentatonic), 72); // B -> C (dist 1 vs 2)

        // Clamping at MIDI boundaries.
        assert_eq!(snap_pitch_to_scale(0, 0, Scale::Major), 0);
        assert_eq!(snap_pitch_to_scale(127, 0, Scale::Major), 127);
    }

    #[test]
    fn parse_project_key_handles_sharps_flats_and_modes() {
        assert_eq!(parse_project_key("Cmaj"), (0, Scale::Major));
        assert_eq!(parse_project_key("Amin"), (9, Scale::Minor));
        assert_eq!(parse_project_key("F#maj"), (6, Scale::Major));
        assert_eq!(parse_project_key("Ebmin"), (3, Scale::Minor));
        assert_eq!(parse_project_key("Cbmaj"), (11, Scale::Major));
    }

    #[test]
    fn collect_ghost_notes_gathers_sibling_overlap_and_excludes_muted_and_active() {
        use crate::model::{Region, RegionParams, Track};

        let mut p = Project::empty();
        p.tracks.clear();

        let make_region = |start_bar: f32, len_bars: f32, notes: Vec<Note>, mute: bool| Region {
            name: "R".into(),
            start_bar,
            len_bars,
            notes,
            controls: Vec::new(),
            folder: None,
            audio: None,
            params: RegionParams {
                mute,
                ..Default::default()
            },
            generated: None,
        };

        // Track 0 (active): bar 2..4 (beats 4..12 in 4/4)
        let mut active_track = Track::new("Lead", TrackKind::Instrument);
        active_track.regions.push(make_region(
            2.0,
            2.0,
            vec![Note {
                start: 0.0,
                len: 1.0,
                pitch: 72,
                vel: 100,
            }],
            false,
        ));

        // Track 1 (visible sibling): one overlapping note, one non-overlapping note
        let mut sibling_track = Track::new("Chords", TrackKind::Instrument);
        sibling_track.color = Color32::from_rgb(80, 160, 240);
        sibling_track.regions.push(make_region(
            1.0,
            4.0,
            vec![
                // Beat 1..2 (before active window 4..12) -> excluded
                Note {
                    start: 1.0,
                    len: 1.0,
                    pitch: 48,
                    vel: 90,
                },
                // Beat 6..8 (inside active window 4..12) -> included at rel start 2.0
                Note {
                    start: 6.0,
                    len: 2.0,
                    pitch: 60,
                    vel: 90,
                },
                // Beat 12..13 (starts right at window end) -> excluded
                Note {
                    start: 12.0,
                    len: 1.0,
                    pitch: 64,
                    vel: 90,
                },
            ],
            false,
        ));
        // A muted region on the same visible sibling track -> excluded
        sibling_track.regions.push(make_region(
            2.0,
            2.0,
            vec![Note {
                start: 1.0,
                len: 1.0,
                pitch: 67,
                vel: 90,
            }],
            true,
        ));

        // Track 2 (muted sibling) -> excluded
        let mut muted_track = Track::new("Muted Bass", TrackKind::Instrument);
        muted_track.mute = true;
        muted_track.regions.push(make_region(
            2.0,
            2.0,
            vec![Note {
                start: 0.0,
                len: 2.0,
                pitch: 36,
                vel: 100,
            }],
            false,
        ));

        // Track 3 (audio track) -> excluded
        let mut audio_track = Track::new("Audio", TrackKind::Audio);
        audio_track.regions.push(make_region(
            2.0,
            2.0,
            vec![Note {
                start: 0.0,
                len: 1.0,
                pitch: 55,
                vel: 100,
            }],
            false,
        ));

        p.tracks = vec![active_track, sibling_track, muted_track, audio_track];

        let ghosts = collect_ghost_notes(&p, 0, 0);
        assert_eq!(ghosts.len(), 1);
        assert_eq!(ghosts[0].pitch, 60);
        assert!((ghosts[0].start - 2.0).abs() < 1e-6);
        assert!((ghosts[0].len - 2.0).abs() < 1e-6);
        assert_eq!(ghosts[0].color, Color32::from_rgb(80, 160, 240));
    }

    #[test]
    fn euclidean_5_16_and_3_8_have_exact_pulse_counts_and_spacing() {
        // E(5, 16): 5 pulses at steps [0, 3, 6, 9, 12] -> step intervals [3, 3, 3, 3] (+ wrap 4)
        let e5_16 = generate_euclidean_pattern(16, 5, 0, 1.0, 0.25, 60, 100);
        assert_eq!(e5_16.len(), 5);
        let starts_5_16: Vec<f32> = e5_16.iter().map(|n| n.start).collect();
        assert_eq!(starts_5_16, vec![1.0, 1.75, 2.5, 3.25, 4.0]);
        assert!(e5_16.iter().all(|n| n.pitch == 60 && n.vel == 100 && (n.len - 0.25).abs() < 1e-6));

        // E(3, 8) Tresillo: 3 pulses at steps [0, 3, 6] -> step intervals [3, 3] (+ wrap 2)
        let e3_8 = generate_euclidean_pattern(8, 3, 0, 0.0, 0.5, 48, 90);
        assert_eq!(e3_8.len(), 3);
        let starts_3_8: Vec<f32> = e3_8.iter().map(|n| n.start).collect();
        assert_eq!(starts_3_8, vec![0.0, 1.5, 3.0]);
        assert!(e3_8.iter().all(|n| n.pitch == 48 && n.vel == 90 && (n.len - 0.5).abs() < 1e-6));

        // Rotation shifts steps circularly while preserving pulse count
        let e3_8_rot = generate_euclidean_pattern(8, 3, 1, 0.0, 0.5, 48, 90);
        assert_eq!(e3_8_rot.len(), 3);
        let starts_rot: Vec<f32> = e3_8_rot.iter().map(|n| n.start).collect();
        assert_eq!(starts_rot, vec![0.5, 2.0, 3.5]);
    }

    #[test]
    fn scale_chords_stay_strictly_inside_active_scale() {
        // C Major triad & 7th from C4 (60)
        let c_triad = generate_scale_chord(60, 0, Scale::Major, 3, 0.0, 1.0, 96);
        assert_eq!(
            c_triad.iter().map(|n| n.pitch).collect::<Vec<_>>(),
            vec![60, 64, 67]
        );
        let c_7th = generate_scale_chord(60, 0, Scale::Major, 4, 2.0, 1.5, 96);
        assert_eq!(
            c_7th.iter().map(|n| n.pitch).collect::<Vec<_>>(),
            vec![60, 64, 67, 71]
        );

        // Check every supported scale & root: every voice must belong to the scale
        for scale in [
            Scale::Major,
            Scale::Minor,
            Scale::Dorian,
            Scale::Mixolydian,
            Scale::MajorPentatonic,
            Scale::MinorPentatonic,
        ] {
            for root in [0u8, 2, 5, 9] {
                for voices in [3usize, 4, 5] {
                    let chord = generate_scale_chord(60 + root, root, scale, voices, 0.0, 1.0, 96);
                    assert_eq!(chord.len(), voices);
                    for note in &chord {
                        assert!(
                            scale.contains(note.pitch, root),
                            "pitch {} not in {:?} (root {})",
                            note.pitch,
                            scale,
                            root
                        );
                    }
                    // Strictly ascending voices
                    for w in chord.windows(2) {
                        assert!(w[1].pitch > w[0].pitch);
                    }
                }
            }
        }
    }
}
