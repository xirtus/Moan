//! Library (Logic Pro: Library pane): "Library / All Sounds" header, the selected patch's
//! icon and name, Search Sounds, the category column with the patch column next to it,
//! and the Revert / Delete / Save… footer.
//!
//! Choosing a patch loads it on the selected track: the track takes the patch name, its
//! instrument slot and Audio FX chain change, and the icon follows the category. Choosing a
//! Project SYMP instrument preset (Riptide, Halcyon, Elements, OB-X, etc.) assigns that live
//! SYMP `SympTrackUse` + factory preset + parameters onto the selected instrument track, which
//! `engine_sync` immediately loads into the audio engine. Revert restores what the track had
//! before. Patch names are ProWave's own.
use crate::i18n::tr;
use crate::model::{EuropaRackTrackUse, Project, SympTrackUse, TrackKind};
use crate::track_icons::{draw_icon, track_icon};
use crate::widgets::{stroke, BTN_BG, TEXT, TEXT_DIM};
use crate::UiState;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect, Sense, Shape, Stroke, Ui};

const PANEL_BG: Color32 = Color32::from_rgb(0x19, 0x19, 0x1d);
const ROW_H: f32 = 19.0;
const SEL_BG: Color32 = Color32::from_rgb(0x5a, 0x5a, 0x5a);

pub struct Category {
    pub name: &'static str,
    pub fx: &'static [&'static str],
    pub patches: &'static [&'static str],
}

const EQ_COMP: &[&str] = &["Channel EQ", "Compressor"];
const EQ_COMP_VERB: &[&str] = &["Channel EQ", "Compressor", "ChromaVerb"];
const KEYS_FX: &[&str] = &["Channel EQ", "Tremolo", "Tape Delay"];
const SYNTH_FX: &[&str] = &["Channel EQ", "Chorus", "Tape Delay", "Space D"];

pub static CATEGORIES: &[Category] = &[
    Category {
        name: "User Patches",
        fx: &[],
        patches: &[],
    },
    Category {
        name: "Bass",
        fx: EQ_COMP,
        patches: &[
            "Deep Finger Bass",
            "Fretless Glide",
            "Picked Rock Bass",
            "Round Upright",
            "Slap Funk Bass",
            "Sub Synth Bass",
            "Vintage Muted Bass",
        ],
    },
    Category {
        name: "Drum Kit",
        fx: EQ_COMP_VERB,
        patches: &[
            "Brushed Jazz Kit",
            "Dry Studio Kit",
            "Garage Room Kit",
            "Live Arena Kit",
            "Tight Funk Kit",
            "Warm Vintage Kit",
        ],
    },
    Category {
        name: "Electronic Drum Kit",
        fx: EQ_COMP,
        patches: &[
            "Boom Bap Machine",
            "Classic 808 Kit",
            "Classic 909 Kit",
            "Electro Pulse Kit",
            "Lo-Fi Beat Box",
            "Trap Night Kit",
        ],
    },
    Category {
        name: "Guitar",
        fx: &["Channel EQ", "Compressor", "Space D"],
        patches: &[
            "Bright Steel String",
            "Clean Strat Chords",
            "Nylon Concert",
            "Twelve String Shimmer",
            "Warm Jazz Hollow",
        ],
    },
    Category {
        name: "Guitar Amp",
        fx: &["Amp Designer", "Channel EQ", "Space D"],
        patches: &[
            "British Crunch",
            "Clean Combo",
            "Plexi Lead",
            "Studio Clean",
            "Surf Combo",
            "Tweed Drive",
        ],
    },
    Category {
        name: "Keyboards",
        fx: KEYS_FX,
        patches: &[
            "Bright Tine Piano",
            "Classic Tine Piano",
            "Dark Tine Ballad",
            "Glassy Reed Piano",
            "Phased Tines",
            "Stage Suitcase",
            "Velvet Reed Piano",
            "Wide Tine Stereo",
        ],
    },
    Category {
        name: "Mallet",
        fx: &["Channel EQ", "Space D"],
        patches: &[
            "Concert Marimba",
            "Soft Vibraphone",
            "Toy Glockenspiel",
            "Warm Xylophone",
        ],
    },
    Category {
        name: "Orchestral",
        fx: &["Channel EQ", "Space D"],
        patches: &[
            "Chamber Ensemble",
            "Film Score Tutti",
            "Pizzicato Section",
            "Soft Woodwinds",
        ],
    },
    Category {
        name: "Percussion",
        fx: EQ_COMP,
        patches: &[
            "Conga Set",
            "Frame Drum",
            "Shaker Loop Kit",
            "Tambourine Kit",
        ],
    },
    Category {
        name: "Piano",
        fx: &["Channel EQ", "Compressor", "Space D"],
        patches: &[
            "Bright Concert Grand",
            "Felt Upright",
            "Intimate Studio Grand",
            "Mellow Grand",
            "Pop Rock Grand",
        ],
    },
    Category {
        name: "Quick Sampler",
        fx: EQ_COMP,
        patches: &["Chopped Vocal", "One Shot Hit", "Sliced Breakbeat"],
    },
    Category {
        name: "Studio Horns",
        fx: &["Channel EQ", "Space D"],
        patches: &[
            "Brass Section",
            "Soft Flugelhorn",
            "Tenor Sax Solo",
            "Trombone Section",
        ],
    },
    Category {
        name: "Studio Strings",
        fx: &["Channel EQ", "Space D"],
        patches: &[
            "Cello Section",
            "Full Strings Legato",
            "Strings Spiccato",
            "Violin Section",
        ],
    },
    Category {
        name: "Synthesizer",
        fx: SYNTH_FX,
        patches: &[
            "Airy Glass Pad",
            "Analog Drift Pad",
            "Bright Saw Lead",
            "Classic Analog Pad",
            "Detuned Supersaw",
            "Evolving Motion Pad",
            "Fat Mono Bass",
            "Hollow Pulse Lead",
            "Lush Poly Strings",
            "Night Drive Arp",
            "Soft Brass Synth",
            "Warm Juno-style Pad",
        ],
    },
    Category {
        name: "Vintage B3 Organ",
        fx: &["Channel EQ", "Overdrive"],
        patches: &[
            "Classic Rock Organ",
            "Gospel Drawbars",
            "Jazz Combo Organ",
            "Soft Ballad Organ",
        ],
    },
    Category {
        name: "Vintage Clav",
        fx: &["Channel EQ", "Phaser"],
        patches: &["Funky Clav", "Muted Clav", "Wah Clav"],
    },
    Category {
        name: "Vintage Electric Piano",
        fx: KEYS_FX,
        patches: &[
            "Classic Tine Piano",
            "Mellow Reed Piano",
            "Suitcase Tremolo",
        ],
    },
    Category {
        name: "Vintage Mellotron",
        fx: &["Channel EQ", "Space D"],
        patches: &["Tape Choir", "Tape Flutes", "Tape Strings"],
    },
    Category {
        name: "World",
        fx: &["Channel EQ", "Space D"],
        patches: &["Kalimba", "Koto", "Sitar", "Steel Drums"],
    },
    Category {
        name: "Arpeggiator",
        fx: SYNTH_FX,
        patches: &["Bouncing Arp", "Gated Pluck Arp", "Rising Sequence"],
    },
    Category {
        name: "Cinematic",
        fx: SYNTH_FX,
        patches: &["Dark Atmosphere", "Epic Riser", "Tension Drone"],
    },
    Category {
        name: "Legacy",
        fx: EQ_COMP,
        patches: &["Analog Brass", "Classic Pluck", "Retro Lead"],
    },
];

/// What the track had before patches were auditioned on it (for Revert).
#[derive(Clone)]
struct Saved {
    track: usize,
    name: String,
    inserts: Vec<crate::model::Insert>,
    category: Option<&'static str>,
    instrument: Option<&'static str>,
    hosted: Option<crate::model::PluginSlot>,
    symp: Option<SympTrackUse>,
    epiano: Option<crate::model::EPianoUse>,
    sampler: Option<crate::model::SamplerUse>,
    drums: Option<crate::drum_kit::DrumsUse>,
    soundfont: Option<crate::model::SoundFontUse>,
    vibe_forge: Option<crate::model::VibeForgeTrackUse>,
    modular: Option<EuropaRackTrackUse>,
}

/// Cached searchable SYMP preset entry: `(instrument_id, instrument_name, preset_idx, preset_name)`.
type SympSearchEntry = (&'static str, &'static str, usize, String);

#[derive(Default)]
pub struct LibraryView {
    pub category: Option<usize>,
    /// Selected SYMP instrument catalog ID in the left column (mutually exclusive with `category`).
    pub symp_selected: Option<&'static str>,
    /// Whether the EuropaRack modular synthesizer category is selected in the left column.
    pub modular_selected: bool,
    pub search: String,
    /// (category, patch) last loaded from built-in `CATEGORIES`.
    pub loaded: Option<(usize, usize)>,
    /// (symp_id, preset_index) last loaded from `moan_symp::CATALOG`.
    pub symp_loaded: Option<(&'static str, usize)>,
    /// Factory preset index last loaded from `moan_modular::FactoryPatch::ALL`.
    pub modular_loaded: Option<usize>,
    /// Cached preset names for `symp_presets_for` so we do not instantiate instruments per frame.
    symp_presets_for: Option<&'static str>,
    symp_presets: Vec<String>,
    /// Lazily populated flat index of all SYMP instrument presets for fast search.
    symp_search_cache: Option<Vec<SympSearchEntry>>,
    saved: Option<Saved>,
    scroll_left: f32,
    scroll_right: f32,
}

fn id(key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique(("library", key))
}

fn symp_preset_names_for<'a>(v: &'a mut LibraryView, symp_id: &'static str) -> &'a [String] {
    if v.symp_presets_for != Some(symp_id) {
        v.symp_presets_for = Some(symp_id);
        v.symp_presets.clear();
        if let Some(inst) = moan_symp::instantiate_instrument(symp_id, 48_000.0) {
            let count = inst.preset_count().max(1);
            for i in 0..count {
                let name = if i < inst.preset_count() {
                    inst.preset_meta(i).name.to_string()
                } else {
                    "Init".to_string()
                };
                v.symp_presets.push(name);
            }
        }
    }
    &v.symp_presets
}

fn ensure_symp_search_cache(v: &mut LibraryView) -> &[SympSearchEntry] {
    if v.symp_search_cache.is_none() {
        let mut entries = Vec::new();
        for entry in moan_symp::instruments() {
            if let Some(inst) = moan_symp::instantiate_instrument(entry.id, 48_000.0) {
                let count = inst.preset_count();
                if count == 0 {
                    entries.push((entry.id, entry.name, 0, "Init".to_string()));
                } else {
                    for pi in 0..count {
                        entries.push((
                            entry.id,
                            entry.name,
                            pi,
                            inst.preset_meta(pi).name.to_string(),
                        ));
                    }
                }
            }
        }
        v.symp_search_cache = Some(entries);
    }
    v.symp_search_cache.as_deref().unwrap_or(&[])
}

fn save_track_for_revert(t: &crate::model::Track, ti: usize, v: &mut LibraryView) {
    if v.saved.as_ref().is_none_or(|s| s.track != ti) {
        v.saved = Some(Saved {
            track: ti,
            name: t.name.clone(),
            inserts: t.inserts.clone(),
            category: t.category,
            instrument: t.instrument,
            hosted: t.hosted_instrument.clone(),
            symp: t.symp.clone(),
            epiano: t.epiano,
            sampler: t.sampler.clone(),
            drums: t.drums.clone(),
            soundfont: t.soundfont.clone(),
            vibe_forge: t.vibe_forge.clone(),
            modular: t.modular.clone(),
        });
    }
}

fn load_patch(p: &mut Project, v: &mut LibraryView, cat: usize, patch: usize) {
    let Some(c) = CATEGORIES.get(cat) else { return };
    let Some(name) = c.patches.get(patch) else {
        return;
    };
    let ti = p.selected_track;
    let Some(t) = p.tracks.get_mut(ti) else {
        return;
    };
    // A folder only groups tracks; there is no channel strip to load a patch into.
    if t.kind == TrackKind::Folder {
        return;
    }
    save_track_for_revert(t, ti, v);
    t.name = (*name).to_string();
    t.category = Some(c.name);
    t.inserts = crate::model::inserts_from_names(c.fx);
    if t.kind == TrackKind::Instrument {
        t.symp = None;
        t.modular = None;
    }
    p.song_rev = p.song_rev.wrapping_add(1);
    v.loaded = Some((cat, patch));
    v.symp_loaded = None;
    v.modular_loaded = None;
}

/// Assigns a Project SYMP instrument + factory preset onto the selected track.
/// On Software Instrument tracks this populates `track.symp` (which `engine_sync` immediately
/// loads into the live audio engine) and clears competing instrument slots.
pub fn load_symp_preset(p: &mut Project, v: &mut LibraryView, symp_id: &'static str, preset: usize) {
    let Some(entry) = moan_symp::find_entry(symp_id) else {
        return;
    };
    if entry.kind != moan_symp::SympKind::Instrument {
        return;
    }
    let ti = p.selected_track;
    let Some(t) = p.tracks.get_mut(ti) else {
        return;
    };
    if t.kind == TrackKind::Folder {
        return;
    }
    let Some(mut inst) = moan_symp::instantiate_instrument(entry.id, 48_000.0) else {
        return;
    };
    let preset_count = inst.preset_count();
    let clamped = if preset_count > 0 {
        preset.min(preset_count - 1)
    } else {
        0
    };
    if preset_count > 0 {
        inst.load_preset(clamped);
    }
    let params: Vec<f32> = inst
        .param_specs()
        .iter()
        .map(|spec| inst.get_param(spec.id))
        .collect();
    let preset_name = if preset_count > 0 {
        inst.preset_meta(clamped).name
    } else {
        "Init"
    };

    save_track_for_revert(t, ti, v);
    t.name = if preset_name.is_empty() || preset_name.eq_ignore_ascii_case("init") {
        entry.name.to_string()
    } else {
        format!("{} — {}", entry.name, preset_name)
    };
    t.category = Some(entry.category);
    if t.kind == TrackKind::Instrument {
        crate::pms_routing::detach(t);
        t.symp = Some(SympTrackUse {
            id: entry.id.to_string(),
            preset: clamped,
            params,
        });
        t.epiano = None;
        t.sampler = None;
        t.drums = None;
        t.soundfont = None;
        t.vibe_forge = None;
        t.modular = None;
    }
    p.song_rev = p.song_rev.wrapping_add(1);
    v.symp_loaded = Some((entry.id, clamped));
    v.loaded = None;
    v.modular_loaded = None;
}

/// Assigns a EuropaRack (`moan-modular`) factory patch preset onto the selected track.
/// On Software Instrument tracks this populates `track.modular` (which `engine_sync` immediately
/// loads into the live audio engine via `EuropaRackInstrument`) and clears competing slots.
pub fn load_modular_preset(p: &mut Project, v: &mut LibraryView, preset: usize) {
    let all = moan_modular::FactoryPatch::ALL;
    if all.is_empty() {
        return;
    }
    let clamped = preset.min(all.len() - 1);
    let patch = all[clamped];
    let ti = p.selected_track;
    let Some(t) = p.tracks.get_mut(ti) else {
        return;
    };
    if t.kind == TrackKind::Folder {
        return;
    }

    save_track_for_revert(t, ti, v);
    t.name = format!("EuropaRack — {}", patch.name());
    t.category = Some("Modular");
    if t.kind == TrackKind::Instrument {
        crate::pms_routing::detach(t);
        t.modular = Some(EuropaRackTrackUse::factory(clamped));
        t.symp = None;
        t.epiano = None;
        t.sampler = None;
        t.drums = None;
        t.soundfont = None;
        t.vibe_forge = None;
    }
    p.song_rev = p.song_rev.wrapping_add(1);
    v.modular_loaded = Some(clamped);
    v.symp_loaded = None;
    v.loaded = None;
}

fn revert(p: &mut Project, v: &mut LibraryView) {
    if let Some(s) = v.saved.take() {
        if let Some(t) = p.tracks.get_mut(s.track) {
            t.name = s.name;
            t.inserts = s.inserts;
            t.category = s.category;
            t.instrument = s.instrument;
            t.hosted_instrument = s.hosted;
            t.symp = s.symp;
            t.epiano = s.epiano;
            t.sampler = s.sampler;
            t.drums = s.drums;
            t.soundfont = s.soundfont;
            t.vibe_forge = s.vibe_forge;
            t.modular = s.modular;
        }
        p.song_rev = p.song_rev.wrapping_add(1);
        v.loaded = None;
        v.symp_loaded = None;
        v.modular_loaded = None;
    }
}

/// A list row; returns the click response.
fn list_row(
    ui: &Ui,
    g: &Painter,
    r: Rect,
    key: (u8, usize, usize),
    text: &str,
    selected: bool,
    chevron: bool,
) -> egui::Response {
    let resp = ui.interact(r, id(key), Sense::click());
    if selected {
        g.rect_filled(r, 3.0, SEL_BG);
    } else if resp.hovered() {
        g.rect_filled(r, 3.0, Color32::from_white_alpha(10));
    }
    let font = FontId::proportional(12.5);
    let max_w = r.width() - if chevron { 22.0 } else { 10.0 };
    let shown = crate::mixer::elide(g, text, &font, max_w);
    g.text(
        pos2(r.left() + 6.0, r.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        TEXT,
    );
    if chevron {
        let c = pos2(r.right() - 9.0, r.center().y);
        g.add(Shape::line(
            vec![
                c + vec2(-2.0, -4.0),
                c + vec2(2.0, 0.0),
                c + vec2(-2.0, 4.0),
            ],
            stroke(TEXT_DIM),
        ));
    }
    resp
}

/// Scrollable column of rows; returns the clicked index.
#[allow(clippy::too_many_arguments)]
fn column(
    ui: &Ui,
    g: &Painter,
    rect: Rect,
    which: u8,
    scroll: &mut f32,
    items: &[String],
    selected: Option<usize>,
    chevrons: bool,
) -> Option<usize> {
    if ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|pt| rect.contains(pt))
    {
        *scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let content = items.len() as f32 * ROW_H;
    *scroll = scroll.clamp(0.0, (content - rect.height()).max(0.0));
    let gc = g.with_clip_rect(rect.intersect(g.clip_rect()));
    let mut clicked = None;
    for (i, text) in items.iter().enumerate() {
        let y = rect.top() + i as f32 * ROW_H - *scroll;
        if y + ROW_H < rect.top() || y > rect.bottom() {
            continue;
        }
        let r = Rect::from_min_size(pos2(rect.left() + 4.0, y), vec2(rect.width() - 8.0, ROW_H))
            .intersect(rect);
        if list_row(
            ui,
            &gc,
            r,
            (which, i, items.len()),
            text,
            selected == Some(i),
            chevrons,
        )
        .clicked()
        {
            clicked = Some(i);
        }
    }
    clicked
}

fn footer_button(ui: &Ui, g: &Painter, r: Rect, key: &str, label: &str, enabled: bool) -> bool {
    let resp = enabled.then(|| ui.interact(r, id(("footer", key)), Sense::click()));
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
        label,
        FontId::proportional(12.5),
        if enabled {
            TEXT
        } else {
            Color32::from_gray(0x78)
        },
    );
    resp.is_some_and(|r| r.clicked())
}

pub fn show(ui: &mut Ui, p: &mut Project, s: &mut UiState) {
    let panel = ui.available_rect_before_wrap();
    ui.allocate_rect(panel, Sense::hover());
    let g = ui.painter_at(panel);
    g.rect_filled(panel, 0.0, PANEL_BG);
    g.line_segment(
        [panel.right_top(), panel.right_bottom()],
        Stroke::new(1.0, Color32::from_gray(0x22)),
    );
    let v = &mut s.library;
    let left = panel.left();
    let w = panel.width();

    // Header: "Library  All Sounds ⇕"
    let hy = panel.top() + 14.0;
    let lib = g.text(
        pos2(panel.center().x - 6.0, hy),
        Align2::RIGHT_CENTER,
        tr("Library"),
        FontId::proportional(13.0),
        TEXT,
    );
    let all = g.text(
        pos2(panel.center().x + 2.0, hy),
        Align2::LEFT_CENTER,
        tr("All Sounds"),
        FontId::proportional(12.5),
        TEXT_DIM,
    );
    let c = pos2(all.right() + 8.0, hy);
    g.add(Shape::line(
        vec![
            c + vec2(-2.5, -1.5),
            c + vec2(0.0, -4.0),
            c + vec2(2.5, -1.5),
        ],
        stroke(TEXT_DIM),
    ));
    g.add(Shape::line(
        vec![c + vec2(-2.5, 1.5), c + vec2(0.0, 4.0), c + vec2(2.5, 1.5)],
        stroke(TEXT_DIM),
    ));
    let _ = lib;

    // Big icon of the selected track's sound, and its name.
    let icon = Rect::from_center_size(pos2(panel.center().x, panel.top() + 82.0), vec2(84.0, 84.0));
    if let Some(t) = p.tracks.get(p.selected_track) {
        draw_icon(&g, icon, track_icon(t));
        let font = FontId::proportional(12.5);
        let name = crate::mixer::elide(&g, &t.name, &font, w - 20.0);
        g.text(
            pos2(panel.center().x, icon.bottom() + 16.0),
            Align2::CENTER_CENTER,
            name,
            font,
            TEXT,
        );
    }

    // Search field.
    let search_r =
        Rect::from_min_size(pos2(left + 8.0, icon.bottom() + 32.0), vec2(w - 16.0, 22.0));
    g.rect_filled(search_r, 5.0, Color32::from_gray(0x2a));
    let mc = pos2(search_r.left() + 12.0, search_r.center().y);
    g.circle_stroke(mc + vec2(-1.0, -1.0), 4.0, stroke(TEXT_DIM));
    g.line_segment([mc + vec2(2.0, 2.0), mc + vec2(5.0, 5.0)], stroke(TEXT_DIM));
    let edit_r = Rect::from_min_max(
        pos2(search_r.left() + 22.0, search_r.top() + 2.0),
        pos2(search_r.right() - 6.0, search_r.bottom() - 2.0),
    );
    ui.put(
        edit_r,
        egui::TextEdit::singleline(&mut v.search)
            .hint_text(tr("Search Sounds"))
            .frame(egui::Frame::NONE)
            .text_color(TEXT)
            .font(FontId::proportional(12.5)),
    );

    // Columns.
    let footer_h = 34.0;
    let cols = Rect::from_min_max(
        pos2(left, search_r.bottom() + 8.0),
        pos2(panel.right(), panel.bottom() - footer_h),
    );
    let query = v.search.trim().to_lowercase();
    if !query.is_empty() {
        // Search results: SYMP instrument presets, EuropaRack modular patches, then built-in Library patches.
        enum SearchHit {
            Symp(&'static str, usize, String),
            Modular(usize, String),
            Patch(usize, usize, String),
        }
        let mut hits: Vec<SearchHit> = Vec::new();
        for (sid, sname, pi, pname) in ensure_symp_search_cache(v) {
            if sname.to_lowercase().contains(&query) || pname.to_lowercase().contains(&query) {
                hits.push(SearchHit::Symp(sid, *pi, format!("{sname} — {pname}")));
            }
        }
        for (pi, patch) in moan_modular::FactoryPatch::ALL.iter().enumerate() {
            let pname = patch.name();
            if "europarack".contains(&query)
                || "modular".contains(&query)
                || pname.to_lowercase().contains(&query)
            {
                hits.push(SearchHit::Modular(pi, format!("EuropaRack — {pname}")));
            }
        }
        for (ci, c) in CATEGORIES.iter().enumerate() {
            for (pi, n) in c.patches.iter().enumerate() {
                if n.to_lowercase().contains(&query) {
                    hits.push(SearchHit::Patch(ci, pi, (*n).to_string()));
                }
            }
        }
        let items: Vec<String> = hits
            .iter()
            .map(|h| match h {
                SearchHit::Symp(_, _, label)
                | SearchHit::Modular(_, label)
                | SearchHit::Patch(_, _, label) => label.clone(),
            })
            .collect();
        let sel = hits.iter().position(|h| match h {
            SearchHit::Symp(sid, pi, _) => v.symp_loaded == Some((*sid, *pi)),
            SearchHit::Modular(pi, _) => v.modular_loaded == Some(*pi),
            SearchHit::Patch(ci, pi, _) => v.loaded == Some((*ci, *pi)),
        });
        if let Some(i) = column(ui, &g, cols, 2, &mut v.scroll_right, &items, sel, false) {
            match &hits[i] {
                SearchHit::Symp(sid, pi, _) => {
                    load_symp_preset(p, v, sid, *pi);
                    s.suite.symp.open_instrument(sid);
                }
                SearchHit::Modular(pi, _) => load_modular_preset(p, v, *pi),
                SearchHit::Patch(ci, pi, _) => load_patch(p, v, *ci, *pi),
            }
        }
        if hits.is_empty() {
            g.text(
                pos2(cols.center().x, cols.top() + 20.0),
                Align2::CENTER_CENTER,
                tr("No results"),
                FontId::proportional(12.0),
                TEXT_DIM,
            );
        }
    } else {
        let symp_list: Vec<&'static moan_symp::SympPluginEntry> =
            moan_symp::instruments().collect();
        let symp_count = symp_list.len();
        let modular_row = symp_count;
        let has_right = v.symp_selected.is_some() || v.modular_selected || v.category.is_some();
        let split = if has_right {
            left + w * 0.5
        } else {
            panel.right()
        };
        let left_col = Rect::from_min_max(cols.min, pos2(split, cols.bottom()));
        let mut left_items: Vec<String> = Vec::with_capacity(symp_count + 1 + CATEGORIES.len());
        for entry in &symp_list {
            left_items.push(entry.name.to_string());
        }
        left_items.push("EuropaRack".to_string());
        for c in CATEGORIES {
            left_items.push(tr(c.name).to_string());
        }
        let left_sel = if let Some(sid) = v.symp_selected {
            symp_list.iter().position(|e| e.id == sid)
        } else if v.modular_selected {
            Some(modular_row)
        } else {
            v.category.map(|ci| symp_count + 1 + ci)
        };
        if let Some(i) = column(
            ui,
            &g,
            left_col,
            0,
            &mut v.scroll_left,
            &left_items,
            left_sel,
            true,
        ) {
            if i < symp_count {
                let sid = symp_list[i].id;
                v.symp_selected = Some(sid);
                v.modular_selected = false;
                v.category = None;
                s.suite.symp.open_instrument(sid);
            } else if i == modular_row {
                v.modular_selected = !v.modular_selected;
                if v.modular_selected {
                    v.symp_selected = None;
                    v.category = None;
                }
            } else {
                let ci = i - (symp_count + 1);
                if v.category == Some(ci) {
                    v.category = None;
                } else {
                    v.category = Some(ci);
                    v.symp_selected = None;
                    v.modular_selected = false;
                }
            }
            v.scroll_right = 0.0;
        }
        if let Some(sid) = v.symp_selected {
            let right_col = Rect::from_min_max(pos2(split, cols.top()), cols.max);
            g.line_segment(
                [pos2(split, cols.top()), pos2(split, cols.bottom())],
                Stroke::new(1.0, Color32::from_gray(0x2c)),
            );
            let items: Vec<String> = symp_preset_names_for(v, sid).to_vec();
            let sel = v.symp_loaded.filter(|(id, _)| *id == sid).map(|(_, pi)| pi);
            if let Some(pi) = column(
                ui,
                &g,
                right_col,
                1,
                &mut v.scroll_right,
                &items,
                sel,
                false,
            ) {
                load_symp_preset(p, v, sid, pi);
                s.suite.symp.open_instrument(sid);
            }
        } else if v.modular_selected {
            let right_col = Rect::from_min_max(pos2(split, cols.top()), cols.max);
            g.line_segment(
                [pos2(split, cols.top()), pos2(split, cols.bottom())],
                Stroke::new(1.0, Color32::from_gray(0x2c)),
            );
            let items: Vec<String> = moan_modular::FactoryPatch::ALL
                .iter()
                .map(|patch| patch.name().to_string())
                .collect();
            let sel = v.modular_loaded;
            if let Some(pi) = column(
                ui,
                &g,
                right_col,
                1,
                &mut v.scroll_right,
                &items,
                sel,
                false,
            ) {
                load_modular_preset(p, v, pi);
            }
        } else if let Some(ci) = v.category {
            let right_col = Rect::from_min_max(pos2(split, cols.top()), cols.max);
            g.line_segment(
                [pos2(split, cols.top()), pos2(split, cols.bottom())],
                Stroke::new(1.0, Color32::from_gray(0x2c)),
            );
            let items: Vec<String> = CATEGORIES[ci]
                .patches
                .iter()
                .map(|n| n.to_string())
                .collect();
            let sel = v.loaded.filter(|(c, _)| *c == ci).map(|(_, pi)| pi);
            if let Some(pi) = column(
                ui,
                &g,
                right_col,
                1,
                &mut v.scroll_right,
                &items,
                sel,
                false,
            ) {
                load_patch(p, v, ci, pi);
            }
        }
    }

    // Footer: Revert / Delete / Save…
    let fy = panel.bottom() - footer_h + 6.0;
    g.line_segment(
        [pos2(left, fy - 6.0), pos2(panel.right(), fy - 6.0)],
        Stroke::new(1.0, Color32::from_gray(0x2a)),
    );
    let bw = (w - 32.0) / 3.0;
    let can_revert = v.saved.is_some();
    if footer_button(
        ui,
        &g,
        Rect::from_min_size(pos2(left + 8.0, fy), vec2(bw, 22.0)),
        "revert",
        tr("Revert"),
        can_revert,
    ) {
        revert(p, v);
    }
    footer_button(
        ui,
        &g,
        Rect::from_min_size(pos2(left + 16.0 + bw, fy), vec2(bw, 22.0)),
        "delete",
        tr("Delete"),
        false,
    );
    footer_button(
        ui,
        &g,
        Rect::from_min_size(pos2(left + 24.0 + 2.0 * bw, fy), vec2(bw, 22.0)),
        "save",
        tr("Save…"),
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn category(name: &str) -> usize {
        CATEGORIES
            .iter()
            .position(|c| c.name == name)
            .unwrap_or(usize::MAX)
    }

    #[test]
    fn loading_a_patch_updates_the_selected_track_and_revert_restores_it() {
        let mut p = Project::demo();
        p.selected_track = 0;
        let before = (p.tracks[0].name.clone(), p.tracks[0].inserts.clone());
        let mut v = LibraryView::default();
        let synth = category("Synthesizer");
        load_patch(&mut p, &mut v, synth, 0);
        let t = &p.tracks[0];
        assert_eq!(t.name, CATEGORIES[synth].patches[0]);
        // A patch names no instrument: the track keeps its own, and the sound is the patch's.
        assert_eq!(t.instrument, p.tracks[0].instrument);
        assert_eq!(
            t.inserts,
            crate::model::inserts_from_names(CATEGORIES[synth].fx)
        );
        assert_eq!(t.category, Some("Synthesizer"));
        // A second audition keeps the original state for Revert.
        load_patch(&mut p, &mut v, category("Bass"), 1);
        revert(&mut p, &mut v);
        let t = &p.tracks[0];
        assert_eq!((t.name.clone(), t.inserts.clone()), before);
        assert_eq!(t.category, None);
        assert!(v.loaded.is_none());
    }

    #[test]
    fn the_guitar_amp_patches_put_the_amp_on_the_track() {
        let mut p = Project::demo();
        p.selected_track = 0;
        let mut v = LibraryView::default();
        load_patch(&mut p, &mut v, category("Guitar Amp"), 0);
        assert_eq!(p.tracks[0].category, Some("Guitar Amp"));
        assert!(p.tracks[0]
            .inserts
            .iter()
            .any(|i| i.kind == prowave_engine::FxKind::Amp));
    }

    #[test]
    fn aux_tracks_take_the_channel_strip_but_not_an_instrument_and_folders_nothing() {
        let mut p = Project::demo();
        let aux = p.add_track(TrackKind::Aux);
        let mut v = LibraryView::default();
        load_patch(&mut p, &mut v, category("Guitar"), 0);
        assert_eq!(p.tracks[aux].instrument, None);
        assert_eq!(p.tracks[aux].category, Some("Guitar"));

        let folder = p.add_track(TrackKind::Folder);
        let name = p.tracks[folder].name.clone();
        load_patch(&mut p, &mut v, category("Bass"), 0);
        assert_eq!(p.tracks[folder].name, name);
        assert_eq!(p.tracks[folder].category, None);
    }

    #[test]
    fn audio_tracks_keep_their_input_instead_of_an_instrument() {
        let mut p = Project::demo();
        let audio = p
            .tracks
            .iter()
            .position(|t| t.kind == TrackKind::Audio)
            .unwrap_or(0);
        p.selected_track = audio;
        let mut v = LibraryView::default();
        load_patch(&mut p, &mut v, category("Guitar"), 0);
        assert_eq!(p.tracks[audio].instrument, None);
        assert_eq!(p.tracks[audio].category, Some("Guitar"));
    }

    #[test]
    fn every_category_except_user_patches_has_patches() {
        for c in CATEGORIES.iter().skip(1) {
            assert!(!c.patches.is_empty(), "{}", c.name);
        }
    }

    #[test]
    fn loading_symp_preset_assigns_symp_track_use_and_reverts_cleanly() {
        let mut p = Project::demo();
        let inst = p
            .tracks
            .iter()
            .position(|t| t.kind == TrackKind::Instrument)
            .expect("demo has an instrument track");
        p.selected_track = inst;
        let orig_name = p.tracks[inst].name.clone();
        let orig_symp = p.tracks[inst].symp.clone();
        let mut v = LibraryView::default();

        for symp_id in ["org.symp.riptide", "org.symp.halcyon", "org.symp.elements"] {
            let rev_before = p.song_rev;
            load_symp_preset(&mut p, &mut v, symp_id, 0);
            let t = &p.tracks[inst];
            let symp = t.symp.as_ref().expect("SYMP instrument should be assigned");
            assert_eq!(symp.id, symp_id);
            assert_eq!(symp.preset, 0);
            assert!(!symp.params.is_empty(), "{symp_id} should populate params");
            assert!(t.epiano.is_none());
            assert!(t.sampler.is_none());
            assert!(t.drums.is_none());
            assert!(t.soundfont.is_none());
            assert_eq!(v.symp_loaded, Some((symp_id, 0)));
            assert!(p.song_rev > rev_before);
        }

        // Switching to a built-in Library patch clears track.symp.
        load_patch(&mut p, &mut v, category("Synthesizer"), 0);
        assert!(p.tracks[inst].symp.is_none());
        assert!(v.symp_loaded.is_none());

        // Revert restores the track's original state.
        revert(&mut p, &mut v);
        assert_eq!(p.tracks[inst].name, orig_name);
        assert_eq!(p.tracks[inst].symp, orig_symp);
        assert!(v.loaded.is_none());
        assert!(v.symp_loaded.is_none());
    }

    #[test]
    fn loading_symp_preset_on_audio_or_folder_does_not_assign_symp() {
        let mut p = Project::demo();
        let audio = p
            .tracks
            .iter()
            .position(|t| t.kind == TrackKind::Audio)
            .expect("demo has an audio track");
        p.selected_track = audio;
        let mut v = LibraryView::default();
        load_symp_preset(&mut p, &mut v, "org.symp.riptide", 0);
        assert!(p.tracks[audio].symp.is_none());

        let folder = p.add_track(TrackKind::Folder);
        let folder_name = p.tracks[folder].name.clone();
        p.selected_track = folder;
        load_symp_preset(&mut p, &mut v, "org.symp.halcyon", 0);
        assert_eq!(p.tracks[folder].name, folder_name);
        assert!(p.tracks[folder].symp.is_none());
    }

    #[test]
    fn loading_europarack_preset_assigns_modular_track_use_and_reverts_cleanly() {
        let mut p = Project::demo();
        let inst = p
            .tracks
            .iter()
            .position(|t| t.kind == TrackKind::Instrument)
            .expect("demo has an instrument track");
        p.selected_track = inst;
        let orig_name = p.tracks[inst].name.clone();
        let orig_modular = p.tracks[inst].modular.clone();
        let mut v = LibraryView::default();

        for preset in [0usize, 3, 5] {
            let rev_before = p.song_rev;
            load_modular_preset(&mut p, &mut v, preset);
            let t = &p.tracks[inst];
            let m = t.modular.as_ref().expect("EuropaRack should be assigned");
            assert_eq!(m.preset, preset);
            assert!(m.patch_bytes.is_none());
            assert!(t.symp.is_none());
            assert!(t.epiano.is_none());
            assert!(t.sampler.is_none());
            assert!(t.drums.is_none());
            assert!(t.soundfont.is_none());
            assert!(t.vibe_forge.is_none());
            assert_eq!(v.modular_loaded, Some(preset));
            assert!(p.song_rev > rev_before);
        }

        // Switching to a built-in Library patch clears track.modular.
        load_patch(&mut p, &mut v, category("Synthesizer"), 0);
        assert!(p.tracks[inst].modular.is_none());
        assert!(v.modular_loaded.is_none());

        // Revert restores the track's original state.
        revert(&mut p, &mut v);
        assert_eq!(p.tracks[inst].name, orig_name);
        assert_eq!(p.tracks[inst].modular, orig_modular);
        assert!(v.modular_loaded.is_none());
    }
}
