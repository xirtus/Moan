//! PMS Studio's 800 × 320 instrument plates and Klank's 300 × 138 perspective room.
//! Model controls share the 14-bit NRPN encoding defined in the PMS Suite.
//! The stage selects the instrument's actual distance and mic controls where
//! available. Fallbacks are labelled with the parameter they actually change.
#[path = "pms_model.rs"]
mod model;
use super::{NAMES, SUITE};
use crate::{
    model::{PluginSlot, Project, Track},
    piano_roll::Audition,
    symp_faceplates::svg_art::SvgArt,
};
use egui::{
    pos2, vec2, Align2, Color32 as C, FontId, Id, Painter, Pos2, Rect, RichText, Sense, Shape,
    Stroke, Ui,
};
use std::{cell::RefCell, io::Read};

type Plate = (&'static str, u8, u8, &'static [u8]);
const PLATES: [Plate; 100] = include!("pms_plates.in");
const MINT: C = C::from_rgb(146, 239, 218);
const GOLD: C = C::from_rgb(250, 189, 109);
const INK: C = C::from_rgb(16, 22, 25);
const DIM: C = C::from_rgb(162, 182, 182);
const DEFAULTS: [f32; 15] = [
    0.,
    0.85,
    0.,
    0.25,
    0.,
    0.5,
    0.5,
    0.5,
    0.5,
    0.5,
    0.,
    48. / 74.,
    0.,
    0.5,
    0.,
];
const TUNINGS: [&str; 6] = [
    "Equal (12-TET)",
    "Just Major",
    "Pythagorean",
    "Maqam Rast",
    "Maqam Bayati",
    "Maqam Hijaz",
];

fn slot(t: &Track) -> Option<&PluginSlot> {
    t.hosted_instrument.as_ref().filter(|s| s.info.id == SUITE)
}
/// MSB zero selects the current instrument's control bank. Four events per
/// override, at most 47 controls, fit the host's 256-event MIDI block.
pub(crate) fn nrpn(index: usize, v: f32) -> Option<[(u8, u8); 4]> {
    let n = index.checked_sub(model::BASE)?;
    if n >= 48 || !v.is_finite() {
        return None;
    }
    let bits = (v.clamp(0., 1.) * 16383.).round() as u16;
    Some([
        (99, 0),
        (98, n as u8),
        (6, (bits >> 7) as u8),
        (38, (bits & 127) as u8),
    ])
}
fn value(t: &Track, i: usize) -> f32 {
    let (idx, default) = if i >= model::BASE {
        let program = program(t);
        let idx = model::macro_index(program, i);
        (
            idx,
            if idx < DEFAULTS.len() {
                DEFAULTS[idx]
            } else {
                model::controls(program)[i - model::BASE].default
            },
        )
    } else {
        (i, DEFAULTS[i])
    };
    slot(t)
        .and_then(|s| s.params.iter().find(|p| p.0 == idx))
        .map_or(default, |p| p.1)
}
fn set(t: &mut Track, i: usize, v: f32) {
    if !v.is_finite() {
        return;
    }
    let i = if i >= model::BASE {
        let n = program(t);
        if i - model::BASE >= model::controls(n).len() {
            return;
        }
        model::macro_index(n, i)
    } else if i < DEFAULTS.len() {
        i
    } else {
        return;
    };
    let Some(s) = t.hosted_instrument.as_mut().filter(|s| s.info.id == SUITE) else {
        return;
    };
    let v = v.clamp(0., 1.);
    if let Some(p) = s.params.iter_mut().find(|p| p.0 == i) {
        p.1 = v;
    } else {
        s.params.push((i, v));
    }
    if i == 0 {
        s.params.retain(|(index, _)| *index < model::BASE);
        t.instrument = Some(NAMES[(v * 99.).round() as usize]);
    }
}
pub(super) fn program(t: &Track) -> usize {
    (value(t, 0).clamp(0., 1.) * 99.).round() as usize
}
pub(crate) fn saved(t: &Track) -> Vec<(usize, f32)> {
    slot(t)
        .map(|s| {
            s.params
                .iter()
                .copied()
                .filter(|(i, v)| {
                    ((1..DEFAULTS.len()).contains(i)
                        || (*i >= model::BASE && *i < model::BASE + 48))
                        && v.is_finite()
                })
                .collect()
        })
        .unwrap_or_default()
}
pub(crate) fn restore(t: &mut Track, overrides: &[(usize, f32)]) {
    for &(i, v) in overrides.iter().take(DEFAULTS.len() + 48) {
        if i != 0 {
            set(t, i, v);
        }
    }
}

fn parse_art(i: usize) -> Option<SvgArt> {
    let mut svg = String::new();
    flate2::read::GzDecoder::new(PLATES[i].3)
        .read_to_string(&mut svg)
        .ok()?;
    SvgArt::parse_clipped(&svg)
}

thread_local! {
    static ART: RefCell<Option<(usize,Option<SvgArt>)>> = const { RefCell::new(None) };
    static THUMBS: RefCell<std::collections::HashMap<(usize, u32), Option<SvgArt>>> =
        RefCell::new(std::collections::HashMap::new());
}

/// The PMS plate (program) the track plays, if it plays the PMS Suite.
pub(crate) fn plate_index(t: &Track) -> Option<usize> {
    slot(t).map(|_| program(t))
}

pub(crate) fn plate_name(i: usize) -> &'static str {
    NAMES.get(i).copied().unwrap_or("PMS")
}

/// Paints plate `i` fitted into `r`, with its own texture per size so headers, folded tiles
/// and the open tile don't re-rasterise each other's copy every frame.
pub(crate) fn paint_plate_thumb(p: &Painter, r: Rect, i: usize) {
    if i >= PLATES.len() {
        return;
    }
    THUMBS.with_borrow_mut(|thumbs| {
        let key = (i, r.height().round().max(1.0) as u32);
        if let Some(art) = thumbs.entry(key).or_insert_with(|| parse_art(i)) {
            let aspect = art.aspect_ratio();
            let w = r.width().min(r.height() * aspect);
            art.paint(p, Rect::from_center_size(r.center(), vec2(w, w / aspect)));
        }
    })
}
fn plate(p: &Painter, r: Rect, i: usize) {
    ART.with_borrow_mut(|cache| {
        if cache.as_ref().map(|e| e.0) != Some(i) {
            *cache = Some((i, parse_art(i)));
        }
        if let Some((_, Some(art))) = cache {
            let aspect = art.aspect_ratio();
            let w = r.width().min(r.height() * aspect);
            art.paint(p, Rect::from_center_size(r.center(), vec2(w, w / aspect)));
        } else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                NAMES[i],
                FontId::proportional(16.),
                GOLD,
            );
        }
    })
}

// docs/pms-studio/klank-room.js project(), position() and move(), in viewBox units.
fn project(x: f32, z: f32, h: f32) -> Pos2 {
    let scale = 1. / (1. + 0.85 * z);
    pos2(
        150. + (x - 0.5) * 282. * scale,
        119. - (154. * z + h) * scale,
    )
}
fn unproject(p: Pos2) -> (f32, f32) {
    let dy = (119. - p.y).clamp(0., 154. / 1.85);
    let z = (dy / (154. - 0.85 * dy)).clamp(0., 1.);
    (
        (0.5 + (p.x - 150.) * (1. + 0.85 * z) / 282.).clamp(0., 1.),
        z,
    )
}
fn gain_to_mic(db: f32) -> f32 {
    10_f32.powf((db - 6.) / 20.).clamp(0., 1.)
}
fn mic_to_gain(v: f32) -> f32 {
    (6. + 20. * v.clamp(0.0001, 1.).log10()).clamp(-60., 6.)
}

fn room(ui: &mut Ui, t: &mut Track) -> bool {
    let k = ui.available_width() / 300.;
    let (r, resp) = ui.allocate_exact_size(vec2(300. * k, 138. * k), Sense::click_and_drag());
    let p = ui.painter_at(r);
    let at = |x, y| r.min + vec2(x, y) * k;
    let pt = |x, z, h| {
        let q = project(x, z, h);
        at(q.x, q.y)
    };
    let (depth, _) = model::room_param(program(t));
    let microphone = model::microphone(program(t));
    let get_mic =
        |t: &Track| microphone.map_or_else(|| gain_to_mic(t.volume_db), |(idx, _)| value(t, idx));
    let set_mic = |t: &mut Track, v: f32| {
        if let Some((idx, _)) = microphone {
            set(t, idx, v)
        } else {
            t.volume_db = mic_to_gain(v)
        }
    };
    let mut mic = get_mic(t);
    let mut changed = false;
    let drag_mic = resp.id.with("gain");
    let tip = at(195., 121. - 76. * mic);
    if resp.drag_started() || resp.clicked() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| resp.interact_pointer_pos());
        ui.data_mut(|d| {
            d.insert_temp(drag_mic, origin.is_some_and(|o| o.distance(tip) <= 16. * k))
        });
        resp.request_focus();
    }
    let is_mic = ui.data(|d| d.get_temp::<bool>(drag_mic).unwrap_or(false));
    if resp.dragged() || resp.clicked() {
        if let Some(cursor) = resp.interact_pointer_pos() {
            let local = ((cursor - r.min) / k).to_pos2();
            if is_mic {
                set_mic(t, (121. - local.y) / 76.);
            } else {
                let (x, z) = unproject(local);
                t.pan = x * 2. - 1.;
                set(t, depth, z);
            }
            changed = true;
        }
    }
    if resp.has_focus() {
        let (dx, dy) = ui.input_mut(|i| {
            let mut step = |key| {
                if i.consume_key(egui::Modifiers::NONE, key) {
                    0.025
                } else {
                    0.
                }
            };
            (
                step(egui::Key::ArrowRight) - step(egui::Key::ArrowLeft),
                step(egui::Key::ArrowUp) - step(egui::Key::ArrowDown),
            )
        });
        if dx != 0. || dy != 0. {
            if is_mic {
                set_mic(t, mic + dy);
            } else {
                t.pan = (t.pan + 2. * dx).clamp(-1., 1.);
                set(t, depth, value(t, depth) + dy);
            }
            changed = true;
        }
    }
    resp.on_hover_text("Drag the instrument for pan and room depth. Drag the mic vertically for the indicated mic control. Arrow keys make fine changes.");
    mic = get_mic(t);
    let mic_pt = at(195., 121. - 76. * mic);
    let z = value(t, depth);
    let src = pt(0.5 + 0.5 * t.pan, z, 0.);
    p.rect_filled(r, 6., C::from_rgb(12, 17, 20));
    let poly = |points: Vec<Pos2>, color| {
        p.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let line = |a, b, col, width| {
        p.line_segment([a, b], Stroke::new(width * k, col));
    };
    poly(
        vec![
            pt(0., 1., 54.),
            pt(1., 1., 54.),
            pt(1., 1., 0.),
            pt(0., 1., 0.),
        ],
        C::from_rgb(25, 38, 40),
    );
    for i in 0..20 {
        let a = i as f32 / 20.;
        let b = a + 0.05;
        let c = i * 2;
        poly(
            vec![pt(0., a, 0.), pt(1., a, 0.), pt(1., b, 0.), pt(0., b, 0.)],
            C::from_rgb(17 + c, 23 + c, 25 + c),
        );
    }
    let grid = C::from_rgba_unmultiplied(133, 153, 149, 92);
    for i in 0..=10 {
        let s = i as f32 / 10.;
        line(pt(s, 0., 0.), pt(s, 1., 0.), grid, 0.8);
        line(pt(0., s, 0.), pt(1., s, 0.), grid, 0.8);
        line(pt(s, 1., 0.), pt(s, 1., 54.), grid, 0.8);
        for x in [0., 1.] {
            line(pt(x, s, 0.), pt(x, s, 54.), grid, 0.8);
        }
    }
    for x in [0., 1.] {
        line(pt(x, 0., 54.), pt(x, 1., 54.), DIM, 1.);
    }
    line(pt(0., 1., 54.), pt(1., 1., 54.), DIM, 1.);
    let a = src - vec2(15., 10.) * k;
    let b = src + vec2(15., -10.) * k;
    poly(
        vec![mic_pt, a, b],
        C::from_rgba_unmultiplied(131, 228, 211, 36),
    );
    for end in [a, b] {
        for [a, b] in (0..12).map(|i| {
            [
                mic_pt.lerp(end, i as f32 / 12.),
                mic_pt.lerp(end, (i as f32 + 0.5) / 12.),
            ]
        }) {
            line(a, b, MINT.gamma_multiply(0.7), 0.7);
        }
    }
    let scale = k * (1.12 - 0.35 * z);
    p.add(egui::epaint::EllipseShape::filled(
        src,
        vec2(18., 5.) * scale,
        C::from_black_alpha(148),
    ));
    let pin = src - vec2(0., 12.) * scale;
    p.circle_filled(pin, 12. * scale, C::from_rgb(71, 44, 29));
    p.circle_stroke(pin, 12. * scale, Stroke::new(1.5, GOLD));
    p.text(
        pin,
        Align2::CENTER_CENTER,
        "♪",
        FontId::proportional(17. * scale),
        GOLD,
    );
    p.circle_filled(mic_pt, 14. * k, C::from_rgb(18, 40, 38));
    p.circle_stroke(mic_pt, 14. * k, Stroke::new(1.2, MINT));
    p.rect_filled(
        Rect::from_center_size(mic_pt - vec2(0., 3.) * k, vec2(6., 11.) * k),
        3. * k,
        MINT,
    );
    p.add(Shape::line(
        (0..=20)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::PI / 20.;
                mic_pt + vec2(7. * angle.cos(), 7. * angle.sin() - 3.) * k
            })
            .collect(),
        Stroke::new(1.5 * k, MINT),
    ));
    line(
        mic_pt + vec2(0., 4.) * k,
        mic_pt + vec2(0., 9.) * k,
        MINT,
        1.4,
    );
    line(
        mic_pt + vec2(-4., 9.) * k,
        mic_pt + vec2(4., 9.) * k,
        MINT,
        1.4,
    );
    changed
}

fn note(n: u8) -> String {
    format!(
        "{}{}",
        ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][usize::from(n % 12)],
        n as i16 / 12 - 1
    )
}
fn play_plate(ui: &mut Ui, i: usize) -> Option<(u8, u8)> {
    let (_, lo, hi, _) = PLATES[i];
    let w = ui.available_width();
    let (r, res) = ui.allocate_exact_size(vec2(w, w * 0.40 + 28.), Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6., C::from_rgb(22, 28, 31));
    let top = r.with_max_y(r.bottom() - 29.);
    plate(&p, top.shrink(3.), i);
    let keys = Rect::from_min_max(pos2(r.left(), top.bottom()), r.max);
    let active = res.is_pointer_button_down_on();
    let cursor = res.interact_pointer_pos().or_else(|| res.hover_pos());
    let key = cursor.map(|pt| {
        lo + (((pt.x - r.left()) / w * (hi - lo + 1) as f32)
            .floor()
            .max(0.) as u8)
            .min(hi - lo)
    });
    let dx = w / (hi - lo + 1) as f32;
    for n in lo..=hi {
        let x = r.left() + dx * (n - lo) as f32;
        let black = matches!(n % 12, 1 | 3 | 6 | 8 | 10);
        let bar = Rect::from_min_size(
            pos2(x, keys.top()),
            vec2((dx - 0.8).max(1.), if black { 18. } else { 27. }),
        );
        p.rect_filled(
            bar,
            1.,
            if Some(n) == key {
                GOLD
            } else if black {
                C::from_rgb(54, 74, 75)
            } else {
                C::from_rgb(151, 177, 175)
            },
        );
    }
    if let Some(n) = key {
        p.text(
            top.left_top() + vec2(8., 8.),
            Align2::LEFT_TOP,
            note(n),
            FontId::monospace(14.),
            GOLD,
        );
    }
    res.on_hover_text(
        "Hold to play. Move left or right to change pitch and up or down to change velocity.",
    );
    if active {
        Some((
            key?,
            (120. - ((cursor?.y - top.top()) / r.height()).clamp(0., 1.) * 70.).round() as u8,
        ))
    } else {
        None
    }
}

fn dial(ui: &mut Ui, t: &mut Track, i: usize, label: &str) -> bool {
    let mut v = value(t, i);
    let mut changed = false;
    ui.vertical(|ui| {
        ui.set_width(84.);
        let (r, res) = ui.allocate_exact_size(vec2(84., 79.), Sense::click_and_drag());
        if res.dragged() {
            let dy = ui.input(|inp| inp.pointer.delta().y);
            v = (v - dy
                / if ui.input(|inp| inp.modifiers.shift) {
                    900.
                } else {
                    150.
                })
            .clamp(0., 1.);
        }
        if res.double_clicked() {
            v = DEFAULTS[i];
        }
        let p = ui.painter_at(r);
        let c = r.center() - vec2(0., 3.);
        let a0 = 2.26;
        let sweep = 4.9;
        let point = |a: f32, r: f32| c + vec2(a.cos(), a.sin()) * r;
        p.circle_filled(c + vec2(1., 3.), 22., C::from_black_alpha(174));
        for j in (1..=19).rev() {
            p.circle_filled(
                c - vec2(0.08, 0.13) * (19 - j) as f32,
                j as f32,
                C::from_gray(78 - j * 3),
            );
        }
        p.circle_stroke(c, 19., Stroke::new(1., DIM.gamma_multiply(0.6)));
        let accent = if i == 3 { MINT } else { GOLD };
        for j in 0..=24 {
            let f = j as f32 / 24.;
            let a = a0 + f * sweep;
            p.line_segment(
                [point(a, 22.), point(a, if j % 6 == 0 { 26. } else { 24. })],
                Stroke::new(1.4, if f <= v { accent } else { C::from_gray(70) }),
            );
        }
        let a = a0 + v * sweep;
        p.line_segment([point(a, 6.), point(a, 16.)], Stroke::new(2., accent));
        p.text(
            r.center_top(),
            Align2::CENTER_TOP,
            label,
            FontId::proportional(11.),
            C::WHITE,
        );
        p.text(
            r.center_bottom(),
            Align2::CENTER_BOTTOM,
            format!("{:.0}%", v * 100.),
            FontId::monospace(11.),
            accent,
        );
        if v != value(t, i) {
            set(t, i, v);
            changed = true;
        }
        res.on_hover_text("Drag vertically. Hold Shift for fine changes. Double-click to reset.");
    });
    changed
}

fn title(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).color(MINT).size(11.).strong());
}

fn settings(ui: &mut Ui, t: &mut Track) -> bool {
    let mut changed = false;
    ui.spacing_mut().slider_width = 135.;
    let mut hz = 392. + 74. * value(t, 11);
    let mut seed = (value(t, 10) * 127.).round() as u8 + 1;
    let mut channels = (value(t, 14) * 15.).round() as u8;
    let mut tuning = (value(t, 12) * 5.).round() as usize;
    egui::Grid::new("pms_tuning")
        .spacing([14., 7.])
        .show(ui, |ui| {
            ui.label("A4 tuning");
            if ui
                .add(
                    egui::Slider::new(&mut hz, 392.0..=466.0)
                        .suffix(" Hz")
                        .fixed_decimals(1),
                )
                .changed()
            {
                set(t, 11, (hz - 392.) / 74.);
                changed = true;
            }
            ui.end_row();
            ui.label("Temperament");
            egui::ComboBox::from_id_salt("tuning")
                .selected_text(TUNINGS[tuning])
                .width(180.)
                .show_ui(ui, |ui| {
                    for (n, s) in TUNINGS.iter().enumerate() {
                        if ui.selectable_value(&mut tuning, n, *s).changed() {
                            set(t, 12, n as f32 / 5.);
                            changed = true;
                        }
                    }
                });
            ui.end_row();
            ui.label("Wear unit");
            if ui.add(egui::Slider::new(&mut seed, 1..=128)).changed() {
                set(t, 10, (seed - 1) as f32 / 127.);
                changed = true;
            }
            ui.end_row();
            ui.label("MPE channels");
            if ui.add(egui::Slider::new(&mut channels, 0..=15)).changed() {
                set(t, 14, channels as f32 / 15.);
                changed = true;
            }
            ui.end_row();
        });
    changed
}

fn panel(ui: &mut Ui, t: &mut Track) -> (bool, Option<(u8, u8)>) {
    let mut changed = false;
    let mut playing = None;
    ui.visuals_mut().selection.bg_fill = C::from_rgb(31, 91, 83);
    ui.visuals_mut().widgets.active.bg_fill = MINT;
    ui.spacing_mut().item_spacing = vec2(8., 7.);
    let mut i = program(t);
    ui.horizontal(|ui| {
        ui.label(RichText::new("PMS").color(MINT).size(20.).strong());
        ui.separator();
        if ui.button("◀").clicked() {
            i = (i + 99) % 100;
        }
        egui::ComboBox::from_id_salt("program")
            .selected_text(format!("{:02}    {}", i + 1, NAMES[i]))
            .width(265.)
            .height(360.)
            .show_ui(ui, |ui| {
                let mut last = "";
                for (n, (family, _, _, _)) in PLATES.iter().enumerate() {
                    if *family != last {
                        title(ui, family);
                        last = family;
                    }
                    ui.selectable_value(&mut i, n, NAMES[n]);
                }
            });
        if ui.button("▶").clicked() {
            i = (i + 1) % 100;
        }
        if i != program(t) {
            set(t, 0, i as f32 / 99.);
            changed = true;
        }
        let (family, lo, hi, _) = PLATES[i];
        ui.label(
            RichText::new(format!("{}    /    {} – {}", family, note(lo), note(hi))).color(DIM),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(&t.name).color(GOLD));
        });
    });
    ui.separator();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(460.);
            title(ui, "PLAY THE INSTRUMENT");
            playing = play_plate(ui, i);
            ui.label(
                RichText::new(
                    "Hold and slide to play    ·    Left to right for pitch, up for velocity",
                )
                .color(DIM)
                .size(11.),
            );
            ui.separator();
            let tab = ui.scope_id().with("pms_controls");
            let mut perform = ui.data(|d| d.get_temp::<bool>(tab)).unwrap_or(false);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut perform, false, "Instrument controls");
                ui.selectable_value(&mut perform, true, "Performance & wear");
            });
            ui.data_mut(|d| d.insert_temp(tab, perform));
            if !perform {
                changed |= model::editor(ui, t);
            } else {
                title(ui, "PERFORMANCE");
                ui.horizontal(|ui| {
                    for (idx, label) in [
                        (1, "Expression"),
                        (2, "Mod wheel"),
                        (13, "Velocity"),
                        (3, "Room"),
                        (4, "Wear"),
                    ] {
                        changed |= dial(ui, t, idx, label);
                    }
                });
                title(ui, "INSTRUMENT WEAR");
                ui.horizontal(|ui| {
                    for (idx, label) in [
                        (5, "Tuning"),
                        (6, "Exciter"),
                        (7, "Loss"),
                        (8, "Noise"),
                        (9, "Structure"),
                    ] {
                        changed |= dial(ui, t, idx, label);
                    }
                });
            }
        });
        ui.add_space(8.);
        ui.vertical(|ui| {
            ui.set_width(342.);
            ui.horizontal(|ui| {
                title(ui, "ACOUSTIC SPACE");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Center")
                        .on_hover_text("Center track pan")
                        .clicked()
                    {
                        t.pan = 0.;
                        changed = true;
                    }
                });
            });
            let (depth_idx, depth_label) = model::room_param(i);
            let mic = model::microphone(i);
            let mic_label = mic.map_or("Mic gain", |(_, label)| label);
            changed |= room(ui, t);
            ui.label(
                RichText::new(format!(
                    "Source  ·  Pan + {depth_label}       Mic  ·  {mic_label}"
                ))
                .color(DIM)
                .size(11.),
            );
            ui.spacing_mut().slider_width = 190.;
            egui::Grid::new("stage_values")
                .spacing([12., 5.])
                .show(ui, |ui| {
                    ui.label("Pan");
                    let mut pan = t.pan * 100.;
                    if ui
                        .add(egui::Slider::new(&mut pan, -100.0..=100.0).fixed_decimals(0))
                        .changed()
                    {
                        t.pan = pan / 100.;
                        changed = true;
                    }
                    ui.end_row();
                    ui.label(depth_label);
                    let mut depth = value(t, depth_idx) * 100.;
                    if ui
                        .add(
                            egui::Slider::new(&mut depth, 0.0..=100.0)
                                .suffix("%")
                                .fixed_decimals(0),
                        )
                        .changed()
                    {
                        set(t, depth_idx, depth / 100.);
                        changed = true;
                    }
                    ui.end_row();
                    ui.label(mic_label);
                    if let Some((idx, _)) = mic {
                        let mut v = value(t, idx) * 100.;
                        if ui
                            .add(
                                egui::Slider::new(&mut v, 0.0..=100.0)
                                    .suffix("%")
                                    .fixed_decimals(0),
                            )
                            .changed()
                        {
                            set(t, idx, v / 100.);
                            changed = true;
                        }
                    } else {
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut t.volume_db, -60.0..=6.0)
                                    .suffix(" dB")
                                    .fixed_decimals(1),
                            )
                            .changed();
                    }
                    ui.end_row();
                });
            ui.separator();
            title(ui, "TUNING AND RESPONSE");
            changed |= settings(ui, t);
        });
    });
    (changed, playing)
}

fn window_id() -> Id {
    Id::unique("pms_studio_open")
}
pub(crate) fn open(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(window_id(), true));
}

pub fn show(ui: &mut Ui, p: &mut Project, audition: &mut Vec<Audition>) {
    let ctx = ui.ctx();
    let id = window_id();
    let mut visible = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    // Native QA captures run against a disposable demo song, never replace an open project.
    if ctx
        .data(|d| d.get_temp::<bool>(id.with("launch")))
        .is_none()
    {
        ctx.data_mut(|d| d.insert_temp(id.with("launch"), true));
        if std::env::args_os().any(|a| a == "--screenshot") {
            if let Ok(name) = std::env::var("MOAN_PMS_STAGE") {
                if let (Some(n), Some(info)) = (
                    NAMES.iter().position(|n| *n == name),
                    crate::hosted_plugins::find(crate::hosted_plugins::Format::Clap, SUITE),
                ) {
                    let i = p.add_track(crate::model::TrackKind::Instrument);
                    super::attach(&mut p.tracks[i], n, info, None);
                    visible = true;
                }
            }
        }
    }
    let ti = p.selected_track;
    let old = ctx.data(|d| d.get_temp::<(u16, u8)>(id.with("held")));
    let mut held = None;
    if visible {
        if let Some(t) = p
            .tracks
            .get_mut(ti)
            .filter(|t| slot(t).is_some() && t.midi_port.is_none())
        {
            egui::Window::new("PMS Studio")
                .id(id.with("window"))
                .open(&mut visible)
                .resizable(false)
                .default_width(830.)
                .frame(egui::Frame::window(ui.style()).fill(INK).inner_margin(14))
                .show(ctx, |ui| {
                    let (changed, playing) = panel(ui, t);
                    if changed {
                        p.song_rev += 1;
                    }
                    held = playing.map(|(pitch, vel)| (ti as u16, pitch, vel));
                });
        } else {
            visible = false;
        }
        ctx.data_mut(|d| d.insert_temp(id, visible));
    }
    if !visible {
        held = None;
    }
    hold(ctx, id, old, held, audition);
}

/// The PMS Studio for the selected track inside a workspace tile (no window). Returns false
/// when the selected track doesn't play PMS.
pub(crate) fn tile(ui: &mut Ui, p: &mut Project, audition: &mut Vec<Audition>) -> bool {
    let ti = p.selected_track;
    let id = window_id().with("tile");
    let ctx = ui.ctx().clone();
    let old = ctx.data(|d| d.get_temp::<(u16, u8)>(id.with("held")));
    let mut held = None;
    let shown = match p.tracks.get_mut(ti).filter(|t| slot(t).is_some() && t.midi_port.is_none()) {
        Some(t) => {
            egui::Frame::new().fill(INK).inner_margin(10).show(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("pms-tile").show(ui, |ui| {
                    let (changed, playing) = panel(ui, t);
                    if changed {
                        p.song_rev += 1;
                    }
                    held = playing.map(|(pitch, vel)| (ti as u16, pitch, vel));
                });
            });
            true
        }
        None => false,
    };
    hold(&ctx, id, old, held, audition);
    shown
}

/// Sends Note Off for the note that was held and Note On for the one held now.
fn hold(
    ctx: &egui::Context,
    id: Id,
    old: Option<(u16, u8)>,
    held: Option<(u16, u8, u8)>,
    audition: &mut Vec<Audition>,
) {
    let new = held.map(|(track, pitch, _)| (track, pitch));
    if old != new {
        if let Some((_, pitch)) = old {
            audition.push(Audition::Off { pitch });
        }
        if let Some((track, pitch, vel)) = held {
            audition.push(Audition::On { track, pitch, vel });
        }
        ctx.data_mut(|d| {
            d.remove::<(u16, u8)>(id.with("held"));
            if let Some(note) = new {
                d.insert_temp(id.with("held"), note);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        hosted_plugins::{Format, PluginInfo},
        model::TrackKind,
        ui_test::Harness,
    };
    fn violin() -> Track {
        let mut t = Track::new("Strings", TrackKind::Instrument);
        super::super::attach(
            &mut t,
            0,
            PluginInfo {
                format: Format::Clap,
                id: SUITE.into(),
                name: "PMS".into(),
                vendor: "PMS".into(),
                path: "PMS.clap".into(),
            },
            None,
        );
        t
    }

    #[test]
    fn stage_projection_roundtrip() {
        for a in 0..=10 {
            for b in 0..=10 {
                let (x, z) = (a as f32 / 10., b as f32 / 10.);
                let (rx, rz) = unproject(project(x, z, 0.));
                assert!((rx - x).abs() < 0.00001 && (rz - z).abs() < 0.00001);
            }
        }
        for db in [-60., -15., -6., 0., 6.] {
            assert!((mic_to_gain(gain_to_mic(db)) - db).abs() < 0.0001);
        }
    }

    #[test]
    fn stage_drag_changes_distance_pan_and_mic_spread() {
        let mut t = violin();
        let mut harness = Harness::new(300., 138.);
        let mut paint = |ui: &mut Ui| {
            room(ui, &mut t);
        };
        harness.settle(&mut paint);
        harness.drag(
            &[project(0.5, 0.25, 0.), project(0.15, 0.8, 0.)],
            egui::PointerButton::Primary,
            &mut paint,
        );
        assert!((t.pan + 0.70).abs() < 0.01, "pan {}", t.pan);
        assert!((value(&t, model::BASE + 18) - 0.8).abs() < 0.01);
        let start = pos2(195., 121. - value(&t, model::BASE + 19) * 76.);
        harness.drag(
            &[start, pos2(195., 102.)],
            egui::PointerButton::Primary,
            |ui| {
                room(ui, &mut t);
            },
        );
        assert!((value(&t, model::BASE + 19) - 0.25).abs() < 0.05);
        assert!((t.pan + 0.70).abs() < 0.01);
        assert!((value(&t, model::BASE + 18) - 0.8).abs() < 0.01);
    }

    #[test]
    fn overrides_keep_program_and_ignore_bad_data() {
        let mut t = violin();
        set(&mut t, 0, 50. / 99.);
        restore(
            &mut t,
            &[
                (0, 1.),
                (3, 1.3),
                (3, 0.63),
                (8, -2.),
                (4, f32::NAN),
                (15, 0.8),
            ],
        );
        assert_eq!(t.instrument, Some("Concert Grand"));
        assert_eq!(saved(&t), vec![(3, 0.63), (8, 0.)]);
        let mut p = Project::empty();
        p.tracks = vec![t];
        let (doc, _) = crate::project_io::to_doc(&p);
        let json = serde_json::to_string(&doc).unwrap();
        let doc: prowave_project::ProjectDoc = serde_json::from_str(&json).unwrap();
        assert_eq!(doc.tracks[0].pms_params, vec![(3, 0.63), (8, 0.)]);
    }

    #[test]
    fn original_studio_art_for_every_program() {
        for i in 0..NAMES.len() {
            let art = parse_art(i).unwrap_or_else(|| panic!("bad plate for {}", NAMES[i]));
            assert!(art.aspect_ratio() > 0.);
            assert!(PLATES[i].1 <= PLATES[i].2 && PLATES[i].2 < 128);
        }
    }

    #[test]
    fn stage_model_bank_and_program_switch() {
        let mut t = violin();
        let mut total = 0;
        for i in 0..100 {
            set(&mut t, 0, i as f32 / 99.);
            assert_eq!(program(&t), i);
            assert!(saved(&t).is_empty());
            for (n, c) in model::controls(i).iter().enumerate() {
                assert!((0.0..=1.0).contains(&c.default));
                let idx = model::BASE + n;
                let message = nrpn(idx, 0.75).unwrap();
                assert_eq!(message, [(99, 0), (98, n as u8), (6, 95), (38, 127)]);
                set(&mut t, idx, 0.75);
                assert_eq!(value(&t, idx), 0.75);
                total += 1;
            }
            let overrides = saved(&t);
            let mut reloaded = violin();
            set(&mut reloaded, 0, i as f32 / 99.);
            restore(&mut reloaded, &overrides);
            assert_eq!(saved(&reloaded), overrides);
            set(&mut t, 3, DEFAULTS[3]);
            t.hosted_instrument
                .as_mut()
                .unwrap()
                .params
                .retain(|(id, _)| *id != 3);
        }
        assert_eq!(total, 2633);
        assert!(nrpn(3, 0.5).is_none());
        assert!(nrpn(128 + 48, 0.7).is_none());
    }

    #[test]
    #[ignore = "set PMS_CLAP_PATH to the PMS Suite CLAP"]
    fn local_all_programs_on_callback_stack() {
        use prowave_engine::{BlockInstrument, PLUGIN_BLOCK};
        let path = std::env::var_os("PMS_CLAP_PATH").unwrap();
        let info = prowave_plugin_host::scan_file(Format::Clap, std::path::Path::new(&path))
            .unwrap()
            .into_iter()
            .find(|p| p.id == SUITE)
            .unwrap();
        let mut t = violin();
        t.hosted_instrument.as_mut().unwrap().info = info;
        for (program, name) in NAMES.iter().enumerate() {
            set(&mut t, 0, program as f32 / 99.);
            let mut bridge =
                crate::engine_sync::instantiate_hosted_instrument(slot(&t).unwrap(), 48000.).unwrap();
            // CoreAudio's callback has much less stack space than the setup thread.
            std::thread::Builder::new()
                .stack_size(512 * 1024)
                .spawn(move || {
                    let (mut l, mut r) = ([0.; PLUGIN_BLOCK], [0.; PLUGIN_BLOCK]);
                    bridge.reset();
                    bridge.note_on(PLATES[program].1, 100);
                    bridge.render_block(&mut l, &mut r);
                    bridge.note_off(PLATES[program].1);
                    assert!(l.iter().chain(&r).all(|s| s.is_finite()));
                    bridge
                })
                .unwrap()
                .join()
                .unwrap();
            println!("Prepared and rendered {name}");
        }
    }

    #[test]
    #[ignore = "set PMS_CLAP_PATH to the PMS Suite CLAP"]
    fn local_nrpn_changes_audio() {
        use prowave_engine::{BlockInstrument, PLUGIN_BLOCK};
        let path = std::env::var_os("PMS_CLAP_PATH").unwrap();
        let info = prowave_plugin_host::scan_file(Format::Clap, std::path::Path::new(&path))
            .unwrap()
            .into_iter()
            .find(|p| p.id == SUITE)
            .unwrap();
        let mut t = violin();
        t.hosted_instrument.as_mut().unwrap().info = info;
        let vol = model::find(0, "volume").unwrap();
        set(&mut t, vol, 0.);
        let mut bridge =
            crate::engine_sync::instantiate_hosted_instrument(slot(&t).unwrap(), 48000.).unwrap();
        let mut play = |level: Option<f32>| {
            if let Some(v) = level {
                bridge.set_param(vol, v);
            }
            let (mut l, mut r) = ([0.; PLUGIN_BLOCK], [0.; PLUGIN_BLOCK]);
            bridge.render_block(&mut l, &mut r);
            bridge.note_on(67, 104);
            let mut energy = 0.0;
            for _ in 0..96 {
                bridge.render_block(&mut l, &mut r);
                energy += l.iter().chain(r.iter()).map(|x| x * x).sum::<f32>();
            }
            bridge.note_off(67);
            energy
        };
        let silent = play(None);
        let audible = play(Some(1.));
        println!("Solo Violin energy at zero and full model volume: {silent}, {audible}");
        assert!(audible.is_finite() && audible > silent * 2. + 0.00001);
    }
    #[test]
    #[ignore = "set PMS_CLAP_PATH to the PMS Suite CLAP"]
    fn local_stage_project_and_controls() {
        let path = std::env::var_os("PMS_CLAP_PATH").unwrap();
        let info = prowave_plugin_host::scan_file(Format::Clap, std::path::Path::new(&path))
            .unwrap()
            .into_iter()
            .find(|p| p.id == SUITE)
            .unwrap();
        let inst = prowave_plugin_host::load(&info, 48000., prowave_engine::PLUGIN_BLOCK).unwrap();
        for (i, v) in DEFAULTS.iter().enumerate() {
            let param = &inst.params()[i];
            println!("{i}: {} ({})", param.name, param.default);
            assert!((param.default - *v).abs() < 0.001, "{}", param.name);
        }
        crate::hosted_plugins::test_catalog(vec![info.clone()]);
        let mut p = Project::empty();
        let i = p.add_track(TrackKind::Instrument);
        let t = &mut p.tracks[i];
        super::super::attach(t, 0, info, None);
        set(t, 0, 2. / 99.);
        set(t, 3, 0.74);
        set(t, 4, 0.18);
        t.pan = -0.56;
        t.volume_db = -4.5;
        let (doc, _) = crate::project_io::to_doc(&p);
        let (p, _) =
            crate::project_io::from_doc(&doc, std::path::Path::new("."), &egui::Context::default());
        let t = &p.tracks[i];
        assert_eq!(t.pan, -0.56);
        assert_eq!(t.volume_db, -4.5);
        for &(idx, v) in &slot(t).unwrap().params {
            inst.set_param(idx, v);
        }
        assert_eq!(saved(t), vec![(3, 0.74), (4, 0.18)]);
        assert!(inst.param_text(0).ends_with("Solo Cello"));
        assert_eq!(inst.param(3), 0.74);
        crate::hosted_plugins::test_catalog(vec![]);
    }
}
