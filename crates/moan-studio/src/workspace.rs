//! The tiled workspace around the Tracks area and the Mixer, in Moan's usual (Logic) look:
//!
//! - **Instruments** (left column): the selected track's instrument opens as a tile, drawn
//!   from its studio art (SYMP faceplate, PMS studio); the other tracks fold to slim rows with
//!   their instrument's art. The column can show the Library instead.
//! - **Effects** (right column): the selected track's inserts as tiles. Clicking an insert in
//!   the Mixer opens it here instead of in a floating window.
//! - **Pedalboard**: the same inserts as stompboxes, in the Mixer's empty space right of the
//!   master strips.
//! - **Tabs**: the top-level track stacks. A tab shows only its tracks in the Tracks area and
//!   the Mixer, and its stack's strip is the tab's master.
//!
//! A tile can take over the Tracks area (Enlarge; Esc gives it back), and each column folds
//! to a strip at its edge.

use crate::i18n::tr;
use crate::mixer::Meters;
use crate::model::{Project, TrackKind};
use crate::studio_kit::{bold, semi};
use crate::UiState;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui,
};
use prowave_engine::FxKind;

pub const LEFT_W: f32 = 430.0;
pub const RIGHT_W: f32 = 390.0;
const FOLDED_W: f32 = 30.0;
pub const TABS_H: f32 = 34.0;

const COL_BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1f);
const TILE_BG: Color32 = Color32::from_rgb(0x23, 0x23, 0x27);
const TILE_HEAD: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2f);
const TILE_EDGE: Color32 = Color32::from_rgb(0x34, 0x34, 0x3a);
const SELECT_BLUE: Color32 = Color32::from_rgb(0x0a, 0x84, 0xff);
const TEXT: Color32 = Color32::from_rgb(0xe4, 0xe4, 0xe8);
const DIM: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x94);

/// What has taken over the Tracks area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Instrument,
    Effect(usize),
}

#[derive(Debug)]
pub struct Workspace {
    pub instruments: bool,
    pub effects: bool,
    pub pedalboard: bool,
    /// The left column shows the Library instead of the track tiles.
    pub library: bool,
    pub folded_left: bool,
    pub folded_right: bool,
    pub stage: Option<Stage>,
    /// The insert open in the Effects column (others fold), for the selected track.
    pub open_fx: Option<usize>,
    /// The tab being renamed and the text typed so far.
    renaming: Option<(usize, String)>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            instruments: true,
            effects: true,
            pedalboard: true,
            library: false,
            folded_left: false,
            folded_right: false,
            stage: None,
            open_fx: None,
            renaming: None,
        }
    }
}

impl Workspace {
    pub fn left_width(&self) -> f32 {
        if self.folded_left {
            FOLDED_W
        } else {
            LEFT_W
        }
    }
    pub fn right_width(&self) -> f32 {
        if self.folded_right {
            FOLDED_W
        } else {
            RIGHT_W
        }
    }
}

// ------------------------------------------------------------------ shared tile parts

/// A tile's title bar: colour dot, title, a dimmer subtitle, then enlarge and fold buttons.
/// Returns (title clicked, enlarge clicked, fold clicked).
fn tile_head(
    ui: &mut Ui,
    color: Color32,
    title: &str,
    sub: &str,
    open: bool,
    enlarged: bool,
) -> (bool, bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let g = ui.painter();
    let top_round = if open {
        CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }
    } else {
        CornerRadius::same(8)
    };
    g.rect_filled(rect, top_round, if resp.hovered() { Color32::from_rgb(0x30, 0x30, 0x36) } else { TILE_HEAD });
    g.circle_filled(pos2(rect.left() + 14.0, rect.center().y), 4.5, color);
    let title_g = g.layout_no_wrap(title.to_string(), egui::FontId::proportional(12.5), TEXT);
    let max_title = rect.width() - 110.0;
    let clip = g.with_clip_rect(Rect::from_min_max(rect.min, pos2(rect.left() + 26.0 + max_title, rect.bottom())));
    let tw = title_g.size().x;
    clip.galley(pos2(rect.left() + 26.0, rect.center().y - title_g.size().y / 2.0), title_g, TEXT);
    if !sub.is_empty() && tw < max_title - 30.0 {
        clip.text(
            pos2(rect.left() + 34.0 + tw, rect.center().y),
            Align2::LEFT_CENTER,
            sub,
            egui::FontId::proportional(11.5),
            DIM,
        );
    }
    let mut enlarge = false;
    let mut fold = false;
    let ink = Stroke::new(1.5, Color32::from_rgb(0xa8, 0xa8, 0xb0));
    for which in 0..2 {
        let x = rect.right() - 16.0 - 26.0 * which as f32;
        let r = Rect::from_center_size(pos2(x, rect.center().y), vec2(22.0, 22.0));
        let b = ui.interact(r, ui.scope_id().with((title, "tile-button", which)), Sense::click());
        if b.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(5), Color32::from_rgb(0x3a, 0x3a, 0x42));
        }
        let c = r.center();
        let g = ui.painter();
        if which == 0 {
            g.line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], ink);
            if !open {
                g.line_segment([c - vec2(0.0, 4.0), c + vec2(0.0, 4.0)], ink);
            }
            fold |= b.on_hover_text(if open { tr("Fold") } else { tr("Open") }).clicked();
        } else {
            // Corner brackets: outwards to enlarge, inwards to give the space back.
            let (o, i) = if enlarged { (2.0, 5.0) } else { (5.0, 2.0) };
            for (sx, sy) in [(-1.0, -1.0), (1.0, 1.0)] {
                let corner = c + vec2(sx * o, sy * o);
                let towards = c + vec2(sx * i, sy * i);
                g.line_segment([corner, pos2(towards.x, corner.y)], ink);
                g.line_segment([corner, pos2(corner.x, towards.y)], ink);
            }
            enlarge |= b
                .on_hover_text(if enlarged { tr("Give the space back (Esc)") } else { tr("Enlarge into the Tracks area") })
                .clicked();
        }
    }
    (resp.clicked() && !enlarge && !fold, enlarge, fold)
}

/// A tile: rounded frame with its title bar; `body` draws inside when open.
fn tile_frame<R>(ui: &mut Ui, selected: bool, body: impl FnOnce(&mut Ui) -> R) -> R {
    let stroke = if selected {
        Stroke::new(2.0, SELECT_BLUE)
    } else {
        Stroke::new(1.0, TILE_EDGE)
    };
    egui::Frame::new()
        .fill(TILE_BG)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            body(ui)
        })
        .inner
}

/// A folded column: a thin strip at the window's edge with the column's name; a click
/// unfolds it.
fn folded_strip(ui: &mut Ui, label: &str) -> bool {
    let rect = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(rect, Sense::click());
    let g = ui.painter();
    g.rect_filled(rect, 0.0, if resp.hovered() { Color32::from_rgb(0x24, 0x24, 0x29) } else { COL_BG });
    let galley = g.layout_no_wrap(label.to_uppercase(), semi(10.5), DIM);
    let pos = pos2(rect.center().x - galley.size().y / 2.0, rect.top() + 16.0);
    g.add(egui::epaint::TextShape::new(pos + vec2(galley.size().y, 0.0), galley, DIM).with_angle(std::f32::consts::FRAC_PI_2));
    resp.on_hover_text(tr("Unfold")).clicked()
}

fn column_head(ui: &mut Ui, title: &str, sub: &str, right: impl FnOnce(&mut Ui)) -> bool {
    let mut fold = false;
    ui.horizontal(|ui| {
        ui.set_height(30.0);
        ui.label(RichText::new(title).font(bold(13.0)).color(TEXT));
        if !sub.is_empty() {
            ui.label(RichText::new(sub).size(12.0).color(DIM));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            fold = ui
                .add(egui::Button::new(RichText::new("‹").size(14.0)).frame(false))
                .on_hover_text(tr("Fold to the edge"))
                .clicked();
            right(ui);
        });
    });
    fold
}

fn segmented(ui: &mut Ui, options: &[&str], chosen: usize) -> Option<usize> {
    let mut picked = None;
    egui::Frame::new()
        .fill(Color32::from_rgb(0x2c, 0x2c, 0x31))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(2)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (n, label) in options.iter().enumerate().rev() {
                let on = n == chosen;
                let b = egui::Button::new(RichText::new(*label).size(11.5).color(if on { Color32::WHITE } else { Color32::from_gray(0xb8) }))
                    .fill(if on { Color32::from_rgb(0x4a, 0x4a, 0x52) } else { Color32::TRANSPARENT })
                    .corner_radius(CornerRadius::same(5))
                    .min_size(vec2(0.0, 20.0));
                if ui.add(b).clicked() {
                    picked = Some(n);
                }
            }
        });
    picked
}

// ------------------------------------------------------------------ instruments column

fn instrument_name(p: &Project, i: usize) -> String {
    let t = &p.tracks[i];
    if let Some(art) = crate::instrument_art::art_for(t) {
        return match art {
            crate::instrument_art::Art::Pms(_) => format!("PMS · {}", crate::instrument_art::label(art)),
            crate::instrument_art::Art::Symp(_) => crate::instrument_art::label(art),
        };
    }
    match t.kind {
        TrackKind::Audio => tr("Audio").to_string(),
        TrackKind::Drummer => tr("Drummer").to_string(),
        _ => String::new(),
    }
}

/// The tracks the column lists: those with a sound source, in the tab being looked at.
fn listed(p: &Project, i: usize) -> bool {
    matches!(p.tracks[i].kind, TrackKind::Instrument | TrackKind::Audio | TrackKind::Drummer) && p.in_tab(i)
}

pub fn instruments_column(ui: &mut Ui, p: &mut Project, s: &mut UiState) {
    if s.workspace.folded_left {
        if folded_strip(ui, &tr("Instruments")) {
            s.workspace.folded_left = false;
        }
        return;
    }
    egui::Frame::new().fill(COL_BG).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let mut mode = usize::from(s.workspace.library);
        let fold = column_head(ui, &tr("Instruments"), "", |ui| {
            if let Some(m) = segmented(ui, &[&tr("Tracks"), &tr("Library")], mode) {
                mode = m;
            }
        });
        s.workspace.library = mode == 1;
        if fold {
            s.workspace.folded_left = true;
        }
        if s.workspace.library {
            crate::library::show(ui, p, s);
            return;
        }
        egui::ScrollArea::vertical().id_salt("instrument-tiles").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let selected = p.selected_track.min(p.tracks.len().saturating_sub(1));
            if p.tracks.is_empty() {
                return;
            }
            // The selected track's tile first, open; then the others as rows.
            if listed(p, selected) || p.tracks[selected].kind == TrackKind::Instrument {
                selected_instrument_tile(ui, p, s, selected);
            }
            for i in 0..p.tracks.len() {
                if i != selected && listed(p, i) && folded_row(ui, p, i) {
                    p.selected_track = i;
                    s.workspace.open_fx = None;
                }
            }
            ui.add_space(4.0);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, Color32::from_rgb(0x3c, 0x3c, 0x44)), StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr("+ Choose an instrument in the Library"), egui::FontId::proportional(12.0), DIM);
            if resp.clicked() {
                s.workspace.library = true;
            }
        });
    });
}

fn selected_instrument_tile(ui: &mut Ui, p: &mut Project, s: &mut UiState, i: usize) {
    let title = format!("{} · {}", i + 1, p.tracks[i].name);
    let sub = instrument_name(p, i);
    let color = p.tracks[i].color;
    let enlarged = s.workspace.stage == Some(Stage::Instrument);
    tile_frame(ui, true, |ui| {
        let (_, enlarge, _fold) = tile_head(ui, color, &title, &sub, true, enlarged);
        if enlarge {
            s.workspace.stage = if enlarged { None } else { Some(Stage::Instrument) };
        }
        if enlarged {
            placeholder(ui, &tr("Showing in the Tracks area"));
        } else {
            instrument_body(ui, p, s);
        }
    });
}

/// The selected track's instrument: its SYMP faceplate or PMS studio, else its art.
fn instrument_body(ui: &mut Ui, p: &mut Project, s: &mut UiState) {
    ui.add_space(2.0);
    if crate::symp_ui::show_track_instrument(ui, &mut s.suite.symp, p, &mut s.audition) {
        return;
    }
    if crate::pms_routing::stage::tile(ui, p, &mut s.audition) {
        return;
    }
    let t = &p.tracks[p.selected_track];
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
    let icon = Rect::from_center_size(r.center() - vec2(0.0, 10.0), vec2(64.0, 64.0));
    crate::track_icons::draw_icon(ui.painter(), icon, crate::track_icons::track_icon(t));
    ui.painter().text(
        pos2(r.center().x, icon.bottom() + 16.0),
        Align2::CENTER_CENTER,
        if t.kind == TrackKind::Audio { tr("Audio track") } else { tr("Choose a SYMP or PMS instrument in the Library") },
        egui::FontId::proportional(11.5),
        DIM,
    );
}

fn placeholder(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, egui::FontId::proportional(11.5), DIM);
}

/// A folded track: colour dot, the instrument's art, number and name, instrument. Returns
/// whether it was clicked.
fn folded_row(ui: &mut Ui, p: &Project, i: usize) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let g = ui.painter();
    g.rect_filled(r, CornerRadius::same(8), if resp.hovered() { Color32::from_rgb(0x2e, 0x2e, 0x34) } else { TILE_HEAD });
    g.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, TILE_EDGE), StrokeKind::Inside);
    let t = &p.tracks[i];
    g.circle_filled(pos2(r.left() + 14.0, r.center().y), 4.5, t.color);
    let art = Rect::from_min_size(pos2(r.left() + 26.0, r.top() + 6.0), vec2(52.0, 30.0));
    if !crate::instrument_art::paint(g, art, t) {
        g.rect_filled(art, CornerRadius::same(5), Color32::from_rgb(0x16, 0x16, 0x19));
        crate::track_icons::draw_icon(g, Rect::from_center_size(art.center(), vec2(26.0, 26.0)), crate::track_icons::track_icon(t));
    }
    let name = format!("{} · {}", i + 1, t.name);
    let x = art.right() + 10.0;
    let clip = g.with_clip_rect(Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - 10.0, r.bottom())));
    let ng = clip.layout_no_wrap(name, egui::FontId::proportional(12.5), TEXT);
    let nw = ng.size().x;
    clip.galley(pos2(x, r.center().y - ng.size().y / 2.0), ng, TEXT);
    clip.text(pos2(x + nw + 8.0, r.center().y), Align2::LEFT_CENTER, instrument_name(p, i), egui::FontId::proportional(11.5), DIM);
    resp.on_hover_text(tr("Show this track's instrument")).clicked()
}

// ------------------------------------------------------------------ effects column

fn pedal_color(kind: FxKind) -> (Color32, Color32) {
    let (a, b) = match kind {
        FxKind::Delay => ((0x7b, 0xe0, 0xa5), (0x23, 0x88, 0x5a)),
        FxKind::Chorus => ((0x59, 0xb7, 0xff), (0x25, 0x63, 0xa8)),
        FxKind::Phaser => ((0xff, 0xd8, 0x4d), (0xb8, 0x8a, 0x00)),
        FxKind::Overdrive => ((0xff, 0x9f, 0x43), (0xb4, 0x52, 0x0f)),
        FxKind::Amp => ((0xe2, 0xc4, 0x7a), (0x8a, 0x6a, 0x2a)),
        FxKind::Decimator | FxKind::LoFi => ((0xff, 0x8f, 0xa3), (0xb8, 0x32, 0x5a)),
        FxKind::Reverb => ((0xb3, 0x9c, 0xff), (0x5b, 0x3f, 0xb0)),
        FxKind::Filter => ((0x5e, 0xe0, 0xe0), (0x16, 0x80, 0x7f)),
        FxKind::Compressor | FxKind::MultiComp | FxKind::Gate | FxKind::Limiter => ((0xc7, 0xcc, 0xd2), (0x6c, 0x72, 0x7a)),
        FxKind::ChannelEq | FxKind::MultiEq | FxKind::PultEq | FxKind::KestrelEq => ((0x9f, 0xb3, 0xc8), (0x4a, 0x5d, 0x72)),
        FxKind::Plugin => ((0xc5, 0x8c, 0xff), (0x6a, 0x3f, 0xa8)),
    };
    (Color32::from_rgb(a.0, a.1, a.2), Color32::from_rgb(b.0, b.1, b.2))
}

/// Moves an insert the Mixer just opened into the Effects column (instead of a window), for
/// the built-in effects that draw inline.
fn adopt_mixer_window(p: &mut Project, s: &mut UiState) {
    let Some((ti, slot)) = s.mixer.fx_window else {
        return;
    };
    if ti == crate::mixer::MASTER_STRIP {
        return;
    }
    let Some(insert) = p.tracks.get(ti).and_then(|t| t.inserts.get(slot)) else {
        return;
    };
    if insert.hosted != 0 || insert.kind == FxKind::Reverb {
        return;
    }
    p.selected_track = ti;
    s.workspace.open_fx = Some(slot);
    s.workspace.folded_right = false;
    s.mixer.fx_window = None;
}

pub fn effects_column(ui: &mut Ui, p: &mut Project, s: &mut UiState, meters: &Meters) {
    adopt_mixer_window(p, s);
    if s.workspace.folded_right {
        if folded_strip(ui, &tr("Effects")) {
            s.workspace.folded_right = false;
        }
        return;
    }
    egui::Frame::new().fill(COL_BG).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        if p.tracks.is_empty() {
            return;
        }
        let ti = p.selected_track.min(p.tracks.len() - 1);
        let sub = format!("· {} {}", ti + 1, p.tracks[ti].name);
        if column_head(ui, &tr("Effects"), &sub, |_| {}) {
            s.workspace.folded_right = true;
        }
        egui::ScrollArea::vertical().id_salt("effect-tiles").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let count = p.tracks[ti].inserts.len();
            if count == 0 {
                placeholder(ui, &tr("No effects on this track: add one in the Mixer's Audio FX slot"));
            }
            let open = s.workspace.open_fx.filter(|&n| n < count).or((count > 0).then_some(0));
            for slot in 0..count {
                let insert = p.tracks[ti].inserts[slot];
                let (family, _) = crate::fx_ui::look(insert.kind);
                let (color, _) = pedal_color(insert.kind);
                let is_open = open == Some(slot);
                let enlarged = s.workspace.stage == Some(Stage::Effect(slot));
                let title = insert.label();
                let sub = if insert.bypass { tr("bypassed").to_string() } else { tr(family).to_string() };
                tile_frame(ui, false, |ui| {
                    let (clicked, enlarge, fold) = tile_head(ui, color, &title, &sub, is_open, enlarged);
                    if clicked || fold {
                        s.workspace.open_fx = if is_open && fold { Some(usize::MAX) } else { Some(slot) };
                    }
                    if enlarge {
                        s.workspace.stage = if enlarged { None } else { Some(Stage::Effect(slot)) };
                    }
                    if is_open && !(fold) {
                        if enlarged {
                            placeholder(ui, &tr("Showing in the Tracks area"));
                        } else {
                            crate::fx_ui::tile(ui, p, s, meters, ti, slot);
                        }
                    }
                });
            }
        });
    });
}

// ------------------------------------------------------------------ stage (enlarged tile)

/// Draws the tile that took over the Tracks area. Returns false when none did.
pub fn stage(ui: &mut Ui, p: &mut Project, s: &mut UiState, meters: &Meters) -> bool {
    let Some(stage) = s.workspace.stage else {
        return false;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) || p.tracks.is_empty() {
        s.workspace.stage = None;
        return false;
    }
    let ti = p.selected_track.min(p.tracks.len() - 1);
    if let Stage::Effect(slot) = stage {
        if slot >= p.tracks[ti].inserts.len() {
            s.workspace.stage = None;
            return false;
        }
    }
    egui::Frame::new().fill(COL_BG).inner_margin(8).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        tile_frame(ui, true, |ui| match stage {
            Stage::Instrument => {
                let title = format!("{} · {}", ti + 1, p.tracks[ti].name);
                let sub = instrument_name(p, ti);
                let (_, enlarge, _) = tile_head(ui, p.tracks[ti].color, &title, &sub, true, true);
                if enlarge {
                    s.workspace.stage = None;
                }
                egui::ScrollArea::vertical().id_salt("stage-instrument").show(ui, |ui| instrument_body(ui, p, s));
            }
            Stage::Effect(slot) => {
                let insert = p.tracks[ti].inserts[slot];
                let (color, _) = pedal_color(insert.kind);
                let (_, enlarge, _) = tile_head(ui, color, &insert.label(), "", true, true);
                if enlarge {
                    s.workspace.stage = None;
                }
                crate::fx_ui::tile(ui, p, s, meters, ti, slot);
            }
        });
    });
    true
}

// ------------------------------------------------------------------ pedalboard

/// The selected track's inserts as stompboxes in the Mixer's free space. A pedal's knobs move
/// its first two settings, its footswitch bypasses it, and a click on its body opens it in the
/// Effects column.
pub fn pedalboard(ui: &mut Ui, p: &mut Project, s: &mut UiState, area: Rect) {
    if !s.workspace.pedalboard || p.tracks.is_empty() {
        return;
    }
    let ti = p.selected_track.min(p.tracks.len() - 1);
    let g = ui.painter_at(area);
    // The board: dark ribbed tray with a title.
    let board = area.shrink2(vec2(6.0, 8.0));
    g.rect_filled(board, CornerRadius::same(10), Color32::from_rgb(0x17, 0x17, 0x1a));
    let ribs = (board.height() / 6.0) as usize;
    for k in 0..ribs {
        let y = board.top() + 3.0 + k as f32 * 6.0;
        g.line_segment([pos2(board.left() + 8.0, y), pos2(board.right() - 8.0, y)], Stroke::new(1.0, Color32::from_rgb(0x1e, 0x1e, 0x22)));
    }
    g.rect_stroke(board, CornerRadius::same(10), Stroke::new(1.0, Color32::from_rgb(0x2e, 0x2e, 0x34)), StrokeKind::Inside);
    g.text(
        pos2(board.left() + 14.0, board.top() + 14.0),
        Align2::LEFT_CENTER,
        format!("{}   ·   {}", tr("PEDALBOARD"), p.tracks[ti].name),
        semi(10.0),
        DIM,
    );
    let count = p.tracks[ti].inserts.len();
    if count == 0 {
        g.text(board.center(), Align2::CENTER_CENTER, tr("Add effects in the Audio FX slots to see them here"), egui::FontId::proportional(11.5), DIM);
        return;
    }
    let inner = Rect::from_min_max(pos2(board.left() + 12.0, board.top() + 28.0), pos2(board.right() - 12.0, board.bottom() - 10.0));
    let ph = inner.height().min(220.0);
    let pw = (ph * 0.66).min((inner.width() - 10.0 * (count as f32 - 1.0)) / count as f32).max(54.0);
    let ph = ph.min(pw / 0.62);
    let total = count as f32 * pw + (count as f32 - 1.0) * 10.0;
    let x0 = inner.left() + ((inner.width() - total) / 2.0).max(0.0);
    let y0 = inner.center().y - ph / 2.0;
    let clip = ui.painter_at(inner);
    for slot in 0..count {
        let r = Rect::from_min_size(pos2(x0 + slot as f32 * (pw + 10.0), y0), vec2(pw, ph));
        if r.left() > inner.right() {
            break;
        }
        pedal(ui, &clip, p, s, ti, slot, r);
    }
}

fn pedal(ui: &mut Ui, g: &egui::Painter, p: &mut Project, s: &mut UiState, ti: usize, slot: usize, r: Rect) {
    let insert = p.tracks[ti].inserts[slot];
    let (light, dark) = pedal_color(insert.kind);
    let k = r.width() / 100.0;
    // Shadow, enclosure with a vertical sheen, bevel.
    g.rect_filled(r.translate(vec2(0.0, 5.0 * k)), CornerRadius::same(10), Color32::from_black_alpha(140));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), light);
    mesh.colored_vertex(r.right_top(), light.lerp_to_gamma(dark, 0.35));
    mesh.colored_vertex(r.right_bottom(), dark);
    mesh.colored_vertex(r.left_bottom(), light.lerp_to_gamma(dark, 0.6));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    let body_shape = egui::Shape::mesh(mesh);
    g.add(egui::Shape::rect_filled(r, CornerRadius::same(10), dark));
    g.with_clip_rect(r.shrink(2.0)).add(body_shape);
    g.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, Color32::from_white_alpha(70)), StrokeKind::Inside);
    // Two cream knobs on the first two settings.
    let params = insert.kind.params();
    for n in 0..2usize.min(params.len()) {
        let c = pos2(r.left() + r.width() * (0.3 + 0.4 * n as f32), r.top() + 22.0 * k + 6.0);
        let rad = 13.0 * k + 3.0;
        let id = ui.scope_id().with(("pedal-knob", ti, slot, n));
        let resp = ui.interact(Rect::from_center_size(c, vec2(rad * 2.2, rad * 2.2)), id, Sense::drag());
        let info = &params[n];
        let span = (info.max - info.min).max(1e-6);
        let mut t = ((insert.params[n] - info.min) / span).clamp(0.0, 1.0);
        if resp.dragged() {
            t = (t - resp.drag_delta().y / 160.0).clamp(0.0, 1.0);
            p.tracks[ti].inserts[slot].params[n] = info.min + t * span;
            p.song_rev += 1;
        }
        g.circle_filled(c + vec2(0.0, 2.0), rad, Color32::from_black_alpha(110));
        g.circle_filled(c, rad, Color32::from_rgb(0xe9, 0xe3, 0xcf));
        g.circle_stroke(c, rad, Stroke::new(1.0, Color32::from_rgb(0x9c, 0x94, 0x80)));
        let a = (-135.0 + 270.0 * t).to_radians();
        let dir = vec2(a.sin(), -a.cos());
        g.line_segment([c + dir * rad * 0.25, c + dir * rad * 0.85], Stroke::new(2.0, Color32::from_rgb(0x1b, 0x1b, 0x1b)));
        resp.on_hover_text(format!("{}: {:.2} {}", info.name, insert.params[n], info.unit));
    }
    // LED.
    let led = pos2(r.center().x, r.top() + r.height() * 0.45);
    let on = !insert.bypass;
    if on {
        g.circle_filled(led, 7.0 * k, Color32::from_rgba_unmultiplied(255, 60, 60, 60));
    }
    g.circle_filled(led, 3.5 * k + 1.0, if on { Color32::from_rgb(0xff, 0x3b, 0x3b) } else { Color32::from_rgb(0x4a, 0x18, 0x18) });
    // Name.
    let label = insert.label().to_uppercase();
    let name = g.layout(label, bold((10.0 * k + 2.0).clamp(8.0, 14.0)), Color32::from_black_alpha(190), r.width() - 10.0);
    g.galley(pos2(r.center().x - name.size().x / 2.0, r.top() + r.height() * 0.56), name, Color32::from_black_alpha(190));
    // Footswitch: bypass.
    let fs = pos2(r.center().x, r.bottom() - 20.0 * k - 4.0);
    let frad = 13.0 * k + 3.0;
    let fid = ui.scope_id().with(("pedal-switch", ti, slot));
    let fresp = ui.interact(Rect::from_center_size(fs, vec2(frad * 2.4, frad * 2.4)), fid, Sense::click());
    g.circle_filled(fs + vec2(0.0, 2.0), frad, Color32::from_black_alpha(120));
    g.circle_filled(fs, frad, Color32::from_rgb(0x9a, 0xa0, 0xa6));
    g.circle_filled(fs - vec2(frad * 0.2, frad * 0.25), frad * 0.55, Color32::from_rgb(0xe8, 0xea, 0xec));
    if fresp.on_hover_text(if on { tr("Bypass") } else { tr("Turn on") }).clicked() {
        p.tracks[ti].inserts[slot].bypass = on;
        p.song_rev += 1;
    }
    // Body click: open it in the Effects column.
    let body = Rect::from_min_max(pos2(r.left(), r.top() + r.height() * 0.38), pos2(r.right(), r.top() + r.height() * 0.72));
    if ui.interact(body, ui.scope_id().with(("pedal-body", ti, slot)), Sense::click()).on_hover_text(tr("Open in Effects")).clicked() {
        s.workspace.open_fx = Some(slot);
        s.workspace.folded_right = false;
        s.workspace.effects = true;
    }
}

// ------------------------------------------------------------------ tabs

/// The tab strip above the Tracks area: All, then one tab per top-level track stack, then +
/// to make a new tab from the selected tracks. Double-click a tab to rename it.
pub fn tabs(ui: &mut Ui, p: &mut Project, s: &mut UiState) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0x1f, 0x1f, 0x23));
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, Color32::from_rgb(0x0c, 0x0c, 0x0e)));
    let current = p.tab_stack();
    if p.tab.is_some() && current.is_none() {
        p.tab = None;
    }
    ui.horizontal_centered(|ui| {
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let all_count = (0..p.tracks.len()).filter(|&i| !p.tracks[i].is_stack_parent()).count();
        if tab_button(ui, &tr("All"), Color32::from_gray(0x9a), all_count, current.is_none()).clicked() {
            p.tab = None;
        }
        for stack in p.tab_stacks() {
            if let Some((i, text)) = s.workspace.renaming.as_mut().filter(|(i, _)| *i == stack) {
                let _ = i;
                let resp = ui.add(egui::TextEdit::singleline(text).desired_width(110.0).font(egui::FontId::proportional(12.0)));
                resp.request_focus();
                if resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let name = text.trim().to_string();
                    if !name.is_empty() {
                        p.tracks[stack].name = name;
                    }
                    s.workspace.renaming = None;
                }
                continue;
            }
            let count = p.folder_end(stack) - stack - 1;
            let t = &p.tracks[stack];
            let resp = tab_button(ui, &t.name, t.color, count, current == Some(stack));
            if resp.double_clicked() {
                s.workspace.renaming = Some((stack, p.tracks[stack].name.clone()));
            } else if resp.clicked() {
                p.tab = Some(stack);
                // The tab's master strip is selected, so its fader and inserts are at hand.
                p.selected_track = (stack + 1 < p.folder_end(stack)).then_some(stack + 1).unwrap_or(stack);
            }
            resp.on_hover_text(tr("Double-click to rename"));
        }
        let picked = s.tracks.selected_tracks(p);
        let add = ui
            .add(egui::Button::new(RichText::new("+").size(14.0)).frame(false).min_size(vec2(26.0, 24.0)))
            .on_hover_text(tr("New tab from the selected tracks (its own master strip)"));
        if add.clicked() {
            let picked = if picked.is_empty() { vec![p.selected_track] } else { picked };
            let n = p.tab_stacks().len() + 1;
            if let Some(stack) = p.create_track_stack(&picked, true) {
                p.tracks[stack].name = format!("{} {n}", tr("Tab"));
                p.tab = Some(stack);
                s.workspace.renaming = Some((stack, p.tracks[stack].name.clone()));
            }
        }
    });
}

fn tab_button(ui: &mut Ui, label: &str, color: Color32, count: usize, on: bool) -> egui::Response {
    let text = format!("{label}  {count}");
    let galley = ui.painter().layout_no_wrap(text.clone(), egui::FontId::proportional(12.0), TEXT);
    let size = vec2(galley.size().x + 30.0, 24.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let g = ui.painter();
    let fill = if on {
        Color32::from_rgb(0x3a, 0x3a, 0x42)
    } else if resp.hovered() {
        Color32::from_rgb(0x2c, 0x2c, 0x32)
    } else {
        Color32::TRANSPARENT
    };
    g.rect_filled(r, CornerRadius::same(6), fill);
    if on {
        g.rect_filled(Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 2.0), pos2(r.right() - 8.0, r.bottom())), CornerRadius::same(1), color);
    }
    g.circle_filled(pos2(r.left() + 11.0, r.center().y), 3.5, color);
    g.text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, label, egui::FontId::proportional(12.0), if on { Color32::WHITE } else { Color32::from_gray(0xc8) });
    let lw = g.layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), TEXT).size().x;
    g.text(pos2(r.left() + 26.0 + lw, r.center().y), Align2::LEFT_CENTER, count.to_string(), egui::FontId::proportional(10.5), DIM);
    resp
}
