//! Native Freyja, with Odin 2's oscillator, modulation and performance sections.

use super::{draw_hw_knob_with_cap, paint_glass_well, paint_vgrad, KnobColors};
use egui::{
    pos2, vec2, Color32, ComboBox, DragValue, Frame, Pos2, RichText, Sense, Shape, Stroke, Ui,
};
use moan_symp::{freyja_controls as odin, freyja_wavetables as wavetables, ParamSpec};

#[path = "freyja_svg.rs"]
mod svg;

/// A still of the PLAY page (see `svg::thumbnail`).
pub(crate) fn thumbnail() -> String {
    svg::thumbnail()
}

const RED: Color32 = Color32::from_rgb(244, 63, 94);
const GOLD: Color32 = Color32::from_rgb(250, 204, 21);
const CYAN: Color32 = Color32::from_rgb(34, 211, 238);
const ORANGE: Color32 = Color32::from_rgb(251, 146, 60);
const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const BLUE: Color32 = Color32::from_rgb(96, 165, 250);
const INK: Color32 = Color32::from_rgb(221, 228, 241);
const PANEL: Color32 = Color32::from_rgb(24, 30, 41);
const EDGE: Color32 = Color32::from_rgb(54, 64, 82);

const OSC_MODELS: &[(i32, &str)] = &[
    (1, "Off"),
    (2, "Analog"),
    (3, "Wavetable"),
    (4, "Multi"),
    (5, "Vector"),
    (6, "Chiptune"),
    (7, "FM"),
    (8, "PM"),
    (15, "Noise"),
    (20, "WaveDraw"),
    (21, "ChipDraw"),
    (22, "SpecDraw"),
];
const FILTER_MODELS: &[(i32, &str)] = &[
    (1, "Off"),
    (2, "Lowpass 24"),
    (3, "Lowpass 12"),
    (4, "Bandpass 24"),
    (5, "Bandpass 12"),
    (6, "Highpass 24"),
    (7, "Highpass 12"),
    (15, "SEM-12"),
    (19, "Diode Ladder"),
    (24, "KRG-35 LP"),
    (25, "KRG-35 HP"),
    (30, "Comb"),
    (35, "Formant"),
    (40, "Ring Mod"),
];
const DENOMINATORS: &[(i32, &str)] = &[
    (0, "1"),
    (1, "2"),
    (2, "4"),
    (3, "8"),
    (4, "12"),
    (5, "16"),
    (6, "24"),
    (7, "32"),
    (8, "48"),
];
const ARP_DIRECTIONS: &[(i32, &str)] = &[
    (10, "Up"),
    (20, "Down"),
    (30, "Up–Down"),
    (40, "Down–Up"),
    (50, "Random"),
    (60, "Crawl Up"),
    (70, "Crawl Down"),
    (80, "Crawl Up–Down"),
    (90, "Crawl Down–Up"),
];
const EFFECTS: &[(&str, &str, &str, Color32)] = &[
    ("delay", "Delay", "delay_position", BLUE),
    ("phaser", "Phaser", "phaser_position", VIOLET),
    ("chorus", "Chorus", "chorus_position", GREEN),
    ("flanger", "Flanger", "flanger_position", ORANGE),
    ("rev", "Reverb", "reverb_position", CYAN),
];

struct Controls<'a> {
    specs: &'a [ParamSpec],
    values: &'a mut [f32],
    changed: bool,
}

impl Controls<'_> {
    fn value(&self, key: &str) -> f32 {
        self.values[odin::param_index(key).expect("Freyja control map")]
    }

    fn set(&mut self, key: &str, value: f32) {
        let index = odin::param_index(key).expect("Freyja control map");
        if self.values[index] != value {
            self.values[index] = value;
            self.changed = true;
        }
    }

    fn choice(&mut self, ui: &mut Ui, key: &str, label: &str, options: &[(i32, &str)], width: f32) {
        let mut value = self.value(key) as i32;
        let name = options
            .iter()
            .find(|option| option.0 == value)
            .map(|option| option.1);
        ComboBox::from_id_salt(key)
            .width(width)
            .height(290.0)
            .selected_text(name.map_or_else(|| value.to_string(), str::to_owned))
            .show_ui(ui, |ui| {
                for &(code, name) in options {
                    ui.selectable_value(&mut value, code, name);
                }
            })
            .response
            .on_hover_text(label);
        self.set(key, value as f32);
    }

    fn control(
        &mut self,
        ui: &mut Ui,
        index: usize,
        label: &'static str,
        accent: Color32,
        dial: bool,
    ) {
        let mut spec = self.specs[index];
        spec.name = label;
        let value = &mut self.values[index];
        if spec.is_stepped && spec.min == 0.0 && spec.max == 1.0 {
            let mut on = *value > 0.5;
            if ui.toggle_value(&mut on, label).changed() {
                *value = if on { 1.0 } else { 0.0 };
                self.changed = true;
            }
        } else if dial {
            let (rect, _) = ui.allocate_exact_size(vec2(62.0, 68.0), Sense::hover());
            self.changed |= draw_hw_knob_with_cap(
                ui,
                rect,
                &spec,
                value,
                KnobColors {
                    cap: None,
                    pointer: accent,
                    ring_glow: accent,
                    tick: Color32::from_gray(106),
                    label: INK,
                    val_fg: INK,
                },
                17.5,
                vector_knob_cap,
            );
        } else {
            self.changed |= ui
                .add(
                    DragValue::new(value)
                        .range(spec.min..=spec.max)
                        .speed(if spec.is_stepped {
                            1.0
                        } else {
                            (spec.max - spec.min) as f64 / 180.0
                        })
                        .max_decimals(if spec.is_stepped { 0 } else { 3 })
                        .prefix(format!("{label} ")),
                )
                .changed();
            *value = spec.clamp(*value);
        }
    }

    fn named(&mut self, ui: &mut Ui, key: &str, label: &'static str, accent: Color32, dial: bool) {
        self.control(
            ui,
            odin::param_index(key).expect("Freyja control map"),
            label,
            accent,
            dial,
        );
    }
}

fn vector_knob_cap(ui: &Ui, center: Pos2, radius: f32) {
    let painter = ui.painter();
    painter.circle_filled(
        center + vec2(1.0, 2.0),
        radius + 3.4,
        Color32::from_black_alpha(165),
    );
    painter.circle_filled(center, radius + 0.9, Color32::from_rgb(9, 12, 18));
    painter.circle_stroke(
        center,
        radius - 1.0,
        Stroke::new(1.3, Color32::from_rgb(47, 55, 69)),
    );
    const FACETS: u32 = 36;
    for i in 0..FACETS {
        let angle = std::f32::consts::TAU * i as f32 / FACETS as f32;
        let ray = vec2(angle.cos(), angle.sin());
        let gray = (31.0 + 12.0 * (-ray.y).max(0.0)) as u8;
        painter.line_segment(
            [
                center + ray * (radius * 0.79),
                center + ray * (radius * 0.96),
            ],
            Stroke::new(0.85, Color32::from_rgb(gray, gray + 4, gray + 11)),
        );
    }
    let face = radius * 0.78;
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(
        center - vec2(face * 0.27, face * 0.34),
        Color32::from_rgb(80, 88, 105),
    );
    for i in 0..FACETS {
        let angle = std::f32::consts::TAU * i as f32 / FACETS as f32;
        let ray = vec2(angle.cos(), angle.sin());
        let gray = (15.0 + 16.0 * (-ray.y).max(0.0)) as u8;
        mesh.colored_vertex(
            center + ray * face,
            Color32::from_rgb(gray, gray + 4, gray + 11),
        );
        mesh.add_triangle(0, i + 1, (i + 1) % FACETS + 1);
    }
    painter.add(Shape::mesh(mesh));
    painter.circle_stroke(
        center,
        face,
        Stroke::new(0.85, Color32::from_black_alpha(165)),
    );
}

fn module(ui: &mut Ui, title: &str, accent: Color32, draw: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, EDGE))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            let (rail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
            ui.painter()
                .rect_filled(rail, 1.0, accent.gamma_multiply(0.76));
            ui.label(RichText::new(title).color(INK).strong().size(13.0));
            draw(ui);
        });
}

fn choices(key: &str) -> Option<&'static [(i32, &'static str)]> {
    if key.ends_with("_synctime_denominator") {
        return Some(DENOMINATORS);
    }
    if key.ends_with("_analog_wave") {
        return Some(&[(0, "Saw"), (1, "Pulse"), (2, "Triangle"), (3, "Sine")]);
    }
    if key.ends_with("_vowel_left") || key.ends_with("_vowel_right") {
        return Some(&[
            (0, "A"),
            (1, "E"),
            (2, "I"),
            (3, "O"),
            (4, "U"),
            (5, "Ä"),
            (6, "Ö"),
            (7, "Ü"),
        ]);
    }
    if key.starts_with("lfo") && key.ends_with("_wave") {
        return Some(&[
            (0, "Sine"),
            (1, "Saw"),
            (2, "Triangle"),
            (3, "Pulse 50%"),
            (4, "Pulse 25%"),
            (5, "Pulse 12%"),
            (6, "Pump"),
            (7, "Sample & Hold"),
            (8, "Pulse ×4"),
            (9, "Pulse ×6"),
            (10, "Pulse ×8"),
            (11, "Pulse ×12"),
            (12, "Steps ×3"),
            (13, "Steps ×4"),
            (14, "Steps ×6"),
            (15, "Steps ×8"),
            (16, "Steps ×12"),
            (17, "WaveDraw 1"),
            (18, "WaveDraw 2"),
            (19, "WaveDraw 3"),
            (20, "ChipDraw 1"),
            (21, "ChipDraw 2"),
            (22, "ChipDraw 3"),
        ]);
    }
    match key {
        "legato" => Some(&[(0, "Legato"), (1, "Poly"), (2, "Retrigger")]),
        "unison_voices" => Some(&[(1, "1"), (2, "2"), (3, "3"), (4, "4"), (6, "6")]),
        "dist_algo" => Some(&[
            (1, "Clamp"),
            (2, "Fold"),
            (3, "Zero"),
            (4, "Sine"),
            (5, "Cube"),
        ]),
        "arp_direction" => Some(ARP_DIRECTIONS),
        _ if key.ends_with("_mod_source") => Some(&[(0, "Mod Envelope"), (10, "LFO 1")]),
        _ => None,
    }
}

fn strip_label(name: &'static str) -> &'static str {
    for prefix in [
        "Osc 1 ",
        "Osc 2 ",
        "Osc 3 ",
        "Filter1 ",
        "Filter2 ",
        "Filter3 ",
        "AmpEnv ",
        "FilterEnv ",
        "ModEnv ",
        "GlobalEnv ",
        "LFO1 ",
        "LFO2 ",
        "LFO3 ",
        "LFO4 ",
        "Delay ",
        "Phaser ",
        "Flanger ",
        "Chorus ",
        "Reverb ",
        "Distortion ",
        "Arp ",
        "Unison ",
        "Amplifier ",
        "Amp ",
    ] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest;
        }
    }
    name
}

fn oscillator_visible(key: &str, model: i32) -> bool {
    match key.split_once('_').map(|(_, field)| field).unwrap_or("") {
        "type" | "oct" | "semi" | "fine" | "vol" | "reset" | "sync" => false,
        "pulsewidth" | "drift" | "analog_wave" => model == 2,
        "position" | "pos_mod" | "mod_source" => model == 3,
        "wavetable" => matches!(model, 3 | 4),
        "multi_position" | "detune" | "spread" => model == 4,
        "vec_a" | "vec_b" | "vec_c" | "vec_d" | "vec_x" | "vec_y" => model == 5,
        "chipwave" | "chipnoise" | "arp_speed" | "arp_on" | "step_1" | "step_2" | "step_3"
        | "step_3_on" => model == 6,
        "carrier_wave" | "modulator_wave" | "carrier_ratio" | "modulator_ratio" | "fm" => {
            matches!(model, 7 | 8)
        }
        "exp_fm" => model == 7,
        "hp" | "lp" => model == 15,
        _ => true,
    }
}

fn table_choice(
    c: &mut Controls<'_>,
    ui: &mut Ui,
    key: &str,
    label: &str,
    codes: &[(i32, &str)],
) -> bool {
    let options = if key.ends_with("_wavetable") {
        wavetables::WT_2D
            .iter()
            .enumerate()
            .map(|(i, row)| (i as i32 + 1, wavetables::WT_NAMES[row[0] as usize]))
            .collect()
    } else if key.ends_with("_chipwave") {
        (1..=12)
            .chain(701..=703)
            .map(|code| (code, wave_name(wavetables::map_chiptune(code))))
            .collect()
    } else if key.ends_with("_carrier_wave") || key.ends_with("_modulator_wave") {
        let all = core::iter::once((1, "Sine")).chain(codes.iter().copied());
        all.map(|(code, _)| (code, wave_name(wavetables::map_fm(code))))
            .collect()
    } else if ["_vec_a", "_vec_b", "_vec_c", "_vec_d"]
        .iter()
        .any(|suffix| key.ends_with(suffix))
    {
        codes.to_vec()
    } else {
        return false;
    };
    c.choice(ui, key, label, &options, 91.0);
    true
}

fn wave_name(index: usize) -> &'static str {
    wavetables::WT_NAMES
        .get(index)
        .copied()
        .unwrap_or_else(|| match index % 3 {
            1 => "Draw 2",
            2 => "Draw 3",
            _ => "Draw 1",
        })
}

fn bank(
    c: &mut Controls<'_>,
    ui: &mut Ui,
    groups: &[&str],
    accent: Color32,
    show: impl Fn(&str) -> bool,
) {
    ui.horizontal_wrapped(|ui| {
        for (i, spec) in c.specs.iter().enumerate() {
            if !groups.contains(&spec.group) {
                continue;
            }
            let Some(key) = odin::control_key(i) else {
                continue;
            };
            if !show(key) {
                continue;
            }
            let label = strip_label(spec.name);
            if let Some(options) = choices(key) {
                ui.label(label);
                c.choice(ui, key, label, options, 55.0);
            } else if key.ends_with("_synctime_numerator") {
                let options = [
                    (0, "1"),
                    (1, "2"),
                    (2, "3"),
                    (3, "4"),
                    (4, "5"),
                    (5, "6"),
                    (6, "7"),
                    (7, "8"),
                    (8, "9"),
                    (9, "10"),
                    (10, "11"),
                    (11, "12"),
                    (12, "13"),
                    (13, "14"),
                    (14, "15"),
                    (15, "16"),
                ];
                ui.label(label);
                c.choice(ui, key, label, &options, 35.0);
            } else if !table_choice(c, ui, key, label, VECTOR_WAVES) {
                c.control(ui, i, label, accent, false);
            }
        }
    });
}

fn scope(c: &mut Controls<'_>, ui: &mut Ui, oscillator: usize, model: i32, accent: Color32) {
    let draw = odin::draw_range(oscillator, model);
    let (frame, action) = ui.allocate_exact_size(
        vec2(ui.available_width(), 128.0),
        if draw.is_some() {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    paint_glass_well(
        ui,
        frame,
        Color32::from_rgb(11, 17, 28),
        Color32::from_rgb(5, 10, 16),
        EDGE,
    );
    let rect = frame.shrink(7.0);
    let painter = ui.painter_at(rect);
    for i in 1..8 {
        let x = rect.left() + rect.width() * i as f32 / 8.0;
        painter.vline(
            x,
            rect.y_range(),
            Stroke::new(1.0, EDGE.gamma_multiply(0.55)),
        );
    }
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, EDGE));
    if let Some(range) = draw.clone() {
        let drag_id = action.id.with("previous-point");
        if let Some(pointer) = action
            .interact_pointer_pos()
            .filter(|_| action.clicked() || action.dragged())
        {
            let x = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let i = range.start + (x * (range.len() - 1) as f32).round() as usize;
            let y = (1.0 - (pointer.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            let value = if model == 22 { y } else { y * 2.0 - 1.0 };
            let last = if action.drag_started() || action.clicked() {
                None
            } else {
                ui.data(|data| data.get_temp::<(usize, f32)>(drag_id))
            }
            .unwrap_or((i, value));
            for k in last.0.min(i)..=last.0.max(i) {
                let t = if last.0 == i {
                    1.0
                } else {
                    (k as f32 - last.0 as f32) / (i as f32 - last.0 as f32)
                };
                c.values[k] = last.1 + (value - last.1) * t;
            }
            ui.data_mut(|data| data.insert_temp(drag_id, (i, value)));
            c.changed = true;
        }
    }
    let trace: Vec<_> = if let Some(range) = draw {
        let count = range.len() - 1;
        range
            .enumerate()
            .map(|(i, index)| {
                let value = c.values[index];
                let bipolar = if model == 22 {
                    value * 2.0 - 1.0
                } else {
                    value
                };
                pos2(
                    rect.left() + rect.width() * i as f32 / count as f32,
                    rect.center().y - bipolar * rect.height() * 0.5,
                )
            })
            .collect()
    } else {
        let b = Surface {
            origin: frame.min,
            scale: (frame.width() / 380.).clamp(0.65, 1.3),
        };
        b.lens(
            ui,
            frame,
            &osc_samples(c, oscillator, model, 0.),
            0.5,
            if model == 1 { 0.25 } else { 0.95 },
        );
        return;
    };
    if trace.len() > 1 {
        painter.add(Shape::line(
            trace.clone(),
            Stroke::new(5.0, accent.gamma_multiply(0.20)),
        ));
        painter.add(Shape::line(trace, Stroke::new(1.8, accent)));
    }
}

fn oscillators(c: &mut Controls<'_>, ui: &mut Ui) {
    ui.columns(3, |cols| {
        for (i, (col, accent)) in cols.iter_mut().zip([RED, GOLD, CYAN]).enumerate() {
            let group = ["osc1", "osc2", "osc3"][i];
            let key = |suffix| format!("{group}_{suffix}");
            module(col, ["OSC 1", "OSC 2", "OSC 3"][i], accent, |ui| {
                c.choice(ui, &key("type"), "Oscillator model", OSC_MODELS, 124.0);
                let model = c.value(&key("type")) as i32;
                scope(c, ui, i, model, accent);
                ui.horizontal_wrapped(|ui| {
                    for (k, label, dial) in [
                        ("oct", "Octave", false),
                        ("semi", "Semitone", false),
                        ("fine", "Fine", true),
                        ("vol", "Level", true),
                        ("reset", "Reset", false),
                    ] {
                        c.named(ui, &key(k), label, accent, dial);
                    }
                    if i > 0 {
                        c.named(ui, &key("sync"), "Sync", accent, false);
                    }
                });
                bank(c, ui, &[group], accent, |key| {
                    oscillator_visible(key, model)
                });
            });
        }
    });
}

fn filters(c: &mut Controls<'_>, ui: &mut Ui) {
    ui.columns(3, |cols| {
        for (i, (col, accent)) in cols.iter_mut().zip([ORANGE, VIOLET, BLUE]).enumerate() {
            let group = ["fil1", "fil2", "fil3"][i];
            let key = |suffix| format!("{group}_{suffix}");
            let title = ["FILTER 1", "FILTER 2", "FILTER 3 · STEREO"][i];
            module(col, title, accent, |ui| {
                c.choice(ui, &key("type"), "Filter model", FILTER_MODELS, 120.0);
                let model = c.value(&key("type")) as i32;
                ui.horizontal_wrapped(|ui| {
                    c.named(ui, &key("freq"), "Cutoff", accent, true);
                    c.named(ui, &key("res"), "Resonance", accent, true);
                    c.named(ui, &key("saturation"), "Drive", accent, true);
                });
                bank(c, ui, &[group], accent, |k| {
                    match k.split_once('_').unwrap().1 {
                        "type" | "freq" | "res" | "saturation" => false,
                        "sem_transition" => model == 15,
                        "comb_polarity" => model == 30,
                        "vowel_left" | "vowel_right" | "formant_transition" => model == 35,
                        "ring_mod_amount" => model == 40,
                        _ => true,
                    }
                });
            });
        }
    });
}

fn xy(c: &mut Controls<'_>, ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(vec2(109.0, 84.0), Sense::click_and_drag());
    paint_glass_well(
        ui,
        rect,
        Color32::from_rgb(11, 17, 28),
        Color32::from_rgb(5, 10, 16),
        EDGE,
    );
    let inner = rect.shrink(7.0);
    if let Some(p) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked() || response.dragged())
    {
        c.set(
            "xy_x",
            ((p.x - inner.left()) / inner.width()).clamp(0.0, 1.0),
        );
        c.set(
            "xy_y",
            ((inner.bottom() - p.y) / inner.height()).clamp(0.0, 1.0),
        );
    }
    let p = pos2(
        inner.left() + inner.width() * c.value("xy_x"),
        inner.bottom() - inner.height() * c.value("xy_y"),
    );
    ui.painter()
        .hline(inner.x_range(), p.y, Stroke::new(1.0, EDGE));
    ui.painter()
        .vline(p.x, inner.y_range(), Stroke::new(1.0, EDGE));
    ui.painter().circle_filled(p, 4.0, CYAN);
    ui.vertical(|ui| bank(c, ui, &["xy"], CYAN, |_| true));
}

fn fx(c: &mut Controls<'_>, ui: &mut Ui) {
    let mut order = EFFECTS.to_vec();
    order.sort_by_key(|effect| c.value(effect.2) as i32);
    ui.columns(5, |cols| {
        for (i, (col, &(group, title, position, accent))) in cols.iter_mut().zip(&order).enumerate()
        {
            module(col, title, accent, |ui| {
                if i > 0
                    && ui
                        .small_button("←")
                        .on_hover_text("Move earlier in the FX chain")
                        .clicked()
                {
                    let prev = order[i - 1].2;
                    let before = c.value(prev);
                    let current = c.value(position);
                    c.set(prev, current);
                    c.set(position, before);
                }
                bank(c, ui, &[group], accent, |key| !key.ends_with("_position"));
                if group == "rev" {
                    c.named(ui, "reverb_on", "On", accent, false);
                }
            });
        }
    });
}

fn matrix(c: &mut Controls<'_>, ui: &mut Ui) {
    module(ui, "MODULATION MATRIX", VIOLET, |ui| {
        egui::Grid::new("freyja_matrix")
            .striped(true)
            .spacing(vec2(7.0, 4.0))
            .show(ui, |ui| {
                for heading in [
                    "",
                    "Source",
                    "Destination 1",
                    "Depth 1",
                    "Destination 2",
                    "Depth 2",
                    "Scale Source",
                    "Scale Depth",
                    "",
                ] {
                    ui.label(heading);
                }
                ui.end_row();
                for row in 0..9 {
                    ui.label((row + 1).to_string());
                    let key = |name| format!("{name}_row_{row}");
                    for (name, options, width) in [
                        ("source", super::freyja_routing::SOURCES, 88.0),
                        ("dest_1", super::freyja_routing::DESTINATIONS, 104.0),
                        ("amount_0", &[][..], 55.0),
                        ("dest_2", super::freyja_routing::DESTINATIONS, 104.0),
                        ("amount_1", &[][..], 55.0),
                        ("scale", super::freyja_routing::SOURCES, 88.0),
                        ("amount_2", &[][..], 55.0),
                    ] {
                        if options.is_empty() {
                            ui.allocate_ui(vec2(width, 19.0), |ui| {
                                c.named(ui, &key(name), "", VIOLET, false)
                            });
                        } else {
                            c.choice(ui, &key(name), name, options, width);
                        }
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Clear this modulation row")
                        .clicked()
                    {
                        for field in [
                            "source", "dest_1", "dest_2", "scale", "amount_0", "amount_1",
                            "amount_2",
                        ] {
                            c.set(&key(field), 0.0);
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

fn arp(c: &mut Controls<'_>, ui: &mut Ui) {
    module(ui, "ARPEGGIATOR · STEP SEQUENCER", GOLD, |ui| {
        bank(c, ui, &["arp"], GOLD, |_| true);
        for first in [0, 8] {
            ui.columns(8, |cols| {
                for (offset, col) in cols.iter_mut().enumerate() {
                    let step = first + offset;
                    col.label(RichText::new(format!("{:02}", step + 1)).color(GOLD));
                    for (suffix, label) in [
                        ("on", "On"),
                        ("transpose", "Pitch"),
                        ("mod_1", "Mod 1"),
                        ("mod_2", "Mod 2"),
                    ] {
                        c.named(col, &format!("step_{step}_{suffix}"), label, GOLD, false);
                    }
                }
            });
        }
    });
}

// The same logical coordinates as symp-freyja/studio/freyja.js. This is a vector
// instrument, including the keybed. Only pointer and preset events cross the rack boundary.
#[derive(Clone, Default)]
pub(crate) struct FreyjaDeck {
    pub preset: String,
    pub previous: bool,
    pub next: bool,
    pub browse: bool,
    pub note: Option<u8>,
    pub bend: f32,
    pub modulation: f32,
}

const PINK: Color32 = Color32::from_rgb(232, 121, 249);
const MUTED: Color32 = Color32::from_rgb(155, 170, 195);

#[derive(Clone, Copy)]
pub(super) struct Surface {
    pub(super) origin: Pos2,
    pub(super) scale: f32,
}

impl Surface {
    pub(super) fn p(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }
    pub(super) fn rect(self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(self.p(x, y), vec2(w, h) * self.scale)
    }
    pub(super) fn shifted(self, x: f32, y: f32) -> Self {
        Self {
            origin: self.p(x, y),
            ..self
        }
    }
    pub(super) fn label(self, ui: &Ui, x: f32, y: f32, text: &str, size: f32, ink: Color32) {
        ui.painter().text(
            self.p(x, y),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional((size * self.scale).max(8.0)),
            ink,
        );
    }
    pub(super) fn knob(
        self,
        ui: &mut Ui,
        xy: [f32; 2],
        size: f32,
        label: &str,
        col: Color32,
        key: &str,
        t: f32,
        neutral: f32,
        tip: String,
    ) -> Option<f32> {
        let [x, y] = xy;
        let r = size * 0.5;
        let center = self.p(x, y);
        let response = ui.interact(
            self.rect(x - 1.22 * r, y - 1.22 * r, 2.44 * r, 2.44 * r),
            ui.make_persistent_id(("fj-dial", key)),
            Sense::click_and_drag(),
        );
        let p = ui.painter();
        let angle = |n: f32| std::f32::consts::PI * (0.75 + n * 1.5);
        let ray = |n: f32| vec2(angle(n).cos(), angle(n).sin()) * r * self.scale;
        let arc = |a: f32, b: f32, thickness: f32, color: Color32| {
            if (a - b).abs() < 0.001 {
                return;
            }
            let points = (0..=52)
                .map(|i| center + ray(egui::lerp(a..=b, i as f32 / 52.)) * 1.22)
                .collect();
            p.add(Shape::line(
                points,
                Stroke::new(thickness * self.scale, color),
            ));
        };
        let t = t.clamp(0., 1.);
        arc(0., 1., (0.2 * r).max(4.), Color32::from_rgb(4, 6, 10));
        for (width, a) in [(0.39, 0.085), (0.23, 0.19), (0.14, 1.)] {
            arc(neutral, t, (r * width).max(3.), col.gamma_multiply(a));
        }
        vector_knob_cap(ui, center, r * self.scale);
        let line = [center + ray(t) * 0.26, center + ray(t) * 0.78];
        p.line_segment(
            line,
            Stroke::new(r * 0.24 * self.scale, col.gamma_multiply(0.19)),
        );
        p.line_segment(line, Stroke::new((r * 0.1).max(2.5) * self.scale, col));
        if !label.is_empty() {
            self.label(
                ui,
                x,
                y + 1.22 * r + if size > 100. { 20. } else { 14. },
                label,
                if size < 60. { 12. } else { 13. },
                MUTED,
            );
        }
        let result = adjust(ui, &response, t, self.scale);
        response
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text(tip);
        result
    }
    fn lens(self, ui: &Ui, rect: egui::Rect, samples: &[f32], base: f32, light: f32) {
        let p = ui.painter_at(rect.expand(3.));
        p.rect_filled(rect.expand(3.), 10., Color32::from_rgb(4, 7, 11));
        p.rect_stroke(
            rect.expand(3.),
            10.,
            Stroke::new(1., EDGE),
            egui::StrokeKind::Outside,
        );
        p.rect_filled(rect, 8., Color32::from_rgb(5, 11, 18));
        paint_vgrad(
            ui,
            rect.shrink(2.),
            Color32::from_rgb(19, 29, 45),
            Color32::from_rgb(2, 8, 15),
        );
        for i in 1..10 {
            p.vline(
                rect.left() + rect.width() * i as f32 / 10.,
                rect.y_range(),
                Stroke::new(0.6, Color32::from_white_alpha(16)),
            );
        }
        for i in 1..5 {
            p.hline(
                rect.x_range(),
                rect.top() + rect.height() * i as f32 / 5.,
                Stroke::new(0.6, Color32::from_white_alpha(16)),
            );
        }
        let dy = rect.height() * 0.5 - 14. * self.scale;
        let pts: Vec<_> = samples
            .iter()
            .enumerate()
            .map(|(i, y)| {
                pos2(
                    rect.left()
                        + 11.2 * self.scale
                        + (rect.width() - 22.4 * self.scale) * i as f32
                            / (samples.len() - 1) as f32,
                    rect.top() + base * rect.height() - y * dy,
                )
            })
            .collect();
        for (off, width, color, alpha) in [
            (0., 14., VIOLET, 0.09),
            (0., 8., PINK, 0.23),
            (-2.25, 1.4, RED, 0.85),
            (-0.75, 1.4, GOLD, 0.9),
            (0.75, 1.4, CYAN, 0.9),
            (2.25, 1.4, VIOLET, 0.95),
            (0., 0.85, Color32::WHITE, 0.95),
        ] {
            p.add(Shape::line(
                pts.iter()
                    .map(|pt| *pt + vec2(0., off * self.scale))
                    .collect(),
                Stroke::new(width * self.scale, color.gamma_multiply(alpha * light)),
            ));
        }
        p.rect_filled(
            egui::Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * 0.34)),
            7.,
            Color32::from_white_alpha(6),
        );
    }
}

// Keep a continuous drag accumulator across frames, including when the output
// is quantized to semitones. Negative return means reset to the patch default.
fn adjust(ui: &Ui, r: &egui::Response, t: f32, scale: f32) -> Option<f32> {
    if r.double_clicked() {
        return Some(-1.);
    }
    if r.clicked() {
        r.request_focus();
    }
    let key = r.id.with("position");
    let precision = ui.input(|i| if i.modifiers.shift { 0.1 } else { 1. });
    let delta = if r.dragged() {
        let d = r.drag_delta();
        (d.x * 0.5 - d.y) / (240. * scale)
    } else if r.hovered() {
        ui.input_mut(|i| {
            let d = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta.y = 0.;
            d / 1100.
        })
    } else {
        0.
    };
    let keys = if r.has_focus() {
        ui.input(|i| {
            let up = i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight);
            let down = i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft);
            (up as i32 - down as i32) as f32 / 96.
        })
    } else {
        0.
    };
    let start = if r.dragged() && !r.drag_started() {
        ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(t)
    } else {
        t
    };
    let next = (start + (delta + keys) * precision).clamp(0., 1.);
    if r.dragged() {
        ui.data_mut(|d| d.insert_temp(key, next));
    }
    (delta != 0. || keys != 0.).then_some(next)
}

fn position(s: &ParamSpec, v: f32) -> f32 {
    if s.min > 0. && s.max / s.min >= 100. {
        (v.max(s.min) / s.min).ln() / (s.max / s.min).ln()
    } else {
        let t = ((v - s.min) / (s.max - s.min)).clamp(0., 1.);
        if s.min == -60. && s.max == 12. {
            t.powf(1.6)
        } else {
            t
        }
    }
}
fn reading(s: &ParamSpec, t: f32) -> f32 {
    s.clamp(if s.min > 0. && s.max / s.min >= 100. {
        s.min * (s.max / s.min).powf(t)
    } else {
        egui::lerp(
            s.min..=s.max,
            if s.min == -60. && s.max == 12. {
                t.powf(0.625)
            } else {
                t
            },
        )
    })
}

fn read_table(t: &[f32], phase: f32) -> f32 {
    let x = phase.rem_euclid(1.) * t.len() as f32;
    let i = x as usize;
    egui::lerp(t[i % t.len()]..=t[(i + 1) % t.len()], x.fract())
}
fn wave_table(index: usize) -> &'static [f32] {
    use moan_symp::freyja_tables::{Table, WtBank};
    // Play uses only subtable zero. Discard the other octave bands after construction.
    static TABLES: std::sync::OnceLock<Vec<Table>> = std::sync::OnceLock::new();
    &TABLES.get_or_init(|| {
        let bank = WtBank::new(44100.);
        (0..160).map(|i| *bank.get(i, 0)).collect()
    })[index % 160]
}

fn osc_samples(c: &Controls<'_>, index: usize, model: i32, offset: f32) -> Vec<f32> {
    let get = |suffix: &str| c.value(&format!("osc{}_{suffix}", index + 1));
    let shape = get("analog_wave") as i32;
    let duty = get("pulsewidth").clamp(0.02, 0.98);
    let row = wavetables::WT_2D[get("wavetable").clamp(1., 35.) as usize - 1];
    let pos = get(if model == 4 {
        "multi_position"
    } else {
        "position"
    })
    .clamp(0., 1.)
        * 3.;
    let i = (pos as usize).min(2);
    let x = get("vec_x");
    let y = get("vec_y");
    let tables =
        ["vec_a", "vec_b", "vec_c", "vec_d"].map(|s| wavetables::map_vector(get(s) as i32));
    let chip = wavetables::map_chiptune(get("chipwave") as i32);
    let carrier = wavetables::map_fm(get("carrier_wave") as i32);
    let modulator = wavetables::map_fm(get("modulator_wave") as i32);
    let cr = get("carrier_ratio").max(1.);
    let mr = get("modulator_ratio").max(1.);
    let amount = get("fm");
    let values = &c.values[odin::draw_range(index, model).unwrap_or(0..0)];
    let mut result: Vec<_> = (0..=360)
        .map(|j| {
            let ph = j as f32 / 120. + offset;
            let rd = |t| read_table(wave_table(t), ph);
            match model {
                2 if shape == 1 => {
                    let v = ph.fract();
                    if v < 0.012 {
                        v / 0.006 - 1.
                    } else if v < duty {
                        1.
                    } else if v < duty + 0.012 {
                        1. - (v - duty) / 0.006
                    } else {
                        -1.
                    }
                }
                2 => rd(match shape {
                    2 => 6,
                    3 => 0,
                    _ => 7,
                }),
                3 | 4 => egui::lerp(
                    rd(row[i] as usize)..=rd(row[i + 1] as usize),
                    pos - i as f32,
                ),
                5 => {
                    rd(tables[0]) * (1. - x) * (1. - y)
                        + rd(tables[1]) * x * (1. - y)
                        + rd(tables[2]) * x * y
                        + rd(tables[3]) * (1. - x) * y
                }
                6 => (rd(if chip < 160 { chip } else { 0 }) * 7.5).round() / 7.5,
                7 | 8 => read_table(
                    wave_table(carrier),
                    ph * cr + amount * 0.6 * read_table(wave_table(modulator), ph * mr),
                ),
                15 => (ph * 977.3 + (ph * 4111.7).sin() * 3.).sin(),
                20 => read_table(values, ph),
                21 => values[(ph.fract() * values.len() as f32) as usize % values.len()],
                22 => values
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v != 0.)
                    .map(|(h, v)| v * ((h + 1) as f32 * std::f32::consts::TAU * ph).sin())
                    .sum(),
                _ => 0.,
            }
        })
        .collect();
    let peak = result.iter().map(|v| v.abs()).fold(1e-6, f32::max);
    for v in &mut result {
        *v *= 0.92 * 0.95 / peak;
    }
    result
}









pub(super) fn keyboard(
    b: Surface,
    ui: &mut Ui,
    deck: &mut FreyjaDeck,
    octave: i32,
    w: f32,
    h: f32,
) {
    let action = ui.interact(
        b.rect(0., 0., w, h),
        ui.make_persistent_id("studio-keys"),
        Sense::drag(),
    );
    let point = action
        .interact_pointer_pos()
        .filter(|_| action.is_pointer_button_down_on());
    let width = w / 29.;
    let mut keys = Vec::with_capacity(49);
    for black in [false, true] {
        for i in 0..29 {
            if black && (!matches!(i % 7, 0 | 1 | 3 | 4 | 5) || i == 28) {
                continue;
            }
            let start = width * i as f32;
            let rect = if black {
                b.rect(start + width * 0.7, 0., width * 0.6, h * 66. / 106.)
            } else {
                b.rect(start + 0.6, 0., width - 1.2, h)
            };
            let pitch = 36
                + (octave + i / 7) * 12
                + [0, 2, 4, 5, 7, 9, 11][(i % 7) as usize]
                + black as i32;
            keys.push((rect, pitch as u8, black));
        }
    }
    deck.note = point.and_then(|p| {
        keys.iter()
            .rev()
            .find(|(r, _, _)| r.contains(p))
            .map(|(_, n, _)| *n)
    });
    for (r, n, black) in keys {
        let active = deck.note == Some(n);
        let (top, bot) = if black {
            (EDGE, Color32::from_rgb(5, 6, 9))
        } else {
            (
                Color32::from_rgb(168, 172, 182),
                Color32::from_rgb(245, 243, 234),
            )
        };
        if black {
            ui.painter().rect_filled(
                r.translate(vec2(2., 3.)),
                2.,
                Color32::from_black_alpha(135),
            );
        }
        ui.painter()
            .rect_filled(r, 2., if black { Color32::BLACK } else { MUTED });
        paint_vgrad(ui, r.shrink(0.8), top, if active { CYAN } else { bot });
        ui.painter().line_segment(
            [
                r.left_bottom() - vec2(-2., 4.),
                r.right_bottom() - vec2(2., 4.),
            ],
            Stroke::new(1., if black { EDGE } else { Color32::WHITE }),
        );
    }
}

fn instrument(c: &mut Controls<'_>, ui: &mut Ui, page: &mut usize) {
    let scale = (ui.available_width() / 1440.)
        .min(ui.available_height() / 1040.)
        .clamp(0.30, 1.35);
    let (rect, _) = ui.allocate_exact_size(vec2(1440., 1040.) * scale, Sense::hover());
    let b = Surface {
        origin: rect.min,
        scale,
    };
    let bridge = egui::Id::unique("freyja_deck");
    let mut deck = ui
        .data(|d| d.get_temp::<FreyjaDeck>(bridge))
        .unwrap_or_default();
    svg::panel(c, ui, page, &mut deck, rect, scale);
    if *page != 0 {
        let area = b.rect(84., 136., 1272., 744.);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .id_salt(("fj-details", *page)),
        );
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.set_min_width(830.);
                let page = *page;
                match page {
                    0 => ui.ctx().request_repaint(),
                    1 => oscillators(c, ui),
                    2 => {
                        filters(c, ui);
                        ui.columns(3, |cols| {
                            module(&mut cols[0], "AMPLIFIER", GREEN, |ui| {
                                bank(c, ui, &["amp"], GREEN, |_| true)
                            });
                            module(&mut cols[1], "DISTORTION", RED, |ui| {
                                bank(c, ui, &["dist"], RED, |_| true)
                            });
                            module(&mut cols[2], "XY", CYAN, |ui| {
                                ui.horizontal(|ui| xy(c, ui));
                            });
                        });
                    }
                    3 => {
                        for (groups, titles, accent) in [
                            (
                                ["env1", "env2", "env3", "env4"],
                                ["AMP ENV", "FILTER ENV", "MOD ENV", "GLOBAL ENV"],
                                GREEN,
                            ),
                            (
                                ["lfo1", "lfo2", "lfo3", "lfo4"],
                                ["LFO 1", "LFO 2", "LFO 3", "GLOBAL LFO"],
                                BLUE,
                            ),
                        ] {
                            ui.columns(4, |cols| {
                                for (i, col) in cols.iter_mut().enumerate() {
                                    module(col, titles[i], accent, |ui| {
                                        bank(c, ui, &[groups[i]], accent, |_| true)
                                    });
                                }
                            });
                        }
                        module(ui, "VOICE", CYAN, |ui| {
                            bank(
                                c,
                                ui,
                                &[
                                    "voice",
                                    "glide",
                                    "master",
                                    "unison",
                                    "modwheel",
                                    "pitchbend",
                                ],
                                CYAN,
                                |_| true,
                            )
                        });
                    }
                    4 => matrix(c, ui),
                    5 => arp(c, ui),
                    6 => fx(c, ui),
                    _ => {}
                }
            });
        ui.data_mut(|d| d.insert_temp(bridge, deck));
        return;
    }
    ui.data_mut(|d| d.insert_temp(bridge, deck));
}

pub(super) fn draw(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut c = Controls {
        specs,
        values,
        changed: false,
    };
    let page_id = ui.make_persistent_id("freyja_page");
    let mut page = ui
        .data(|d| d.get_temp::<usize>(page_id))
        .unwrap_or_default();
    instrument(&mut c, ui, &mut page);
    ui.data_mut(|d| d.insert_temp(page_id, page));
    c.changed
}

const VECTOR_WAVES: &[(i32, &str)] = &[
    (101, "Saw"),
    (102, "ChiptuneSquare50"),
    (103, "Triangle"),
    (104, "Sine"),
    (121, ",\n    "),
    (122, ",\n    "),
    (123, ",\n    "),
    (124, ",\n    "),
    (131, ",\n    "),
    (132, ",\n    "),
    (133, ",\n    "),
    (134, ",\n    "),
    (141, ",\n    "),
    (142, ",\n    "),
    (143, ",\n    "),
    (144, ",\n    "),
    (151, ",\n    "),
    (152, ",\n    "),
    (153, ",\n    "),
    (154, ",\n    "),
    (161, "BrokenSine1"),
    (162, "BrokenSine2"),
    (163, "BrokenSine3"),
    (164, "BrokenSine4"),
    (171, "Skyline1"),
    (172, "Skyline2"),
    (173, "Skyline3"),
    (174, "Skyline4"),
    (181, ",\n    "),
    (182, ",\n    "),
    (183, ",\n    "),
    (184, ",\n    "),
    (191, ",\n    "),
    (192, ",\n    "),
    (193, ",\n    "),
    (194, ",\n    "),
    (201, ",\n    "),
    (202, ",\n    "),
    (203, ",\n    "),
    (204, ",\n    "),
    (211, ",\n    "),
    (212, ",\n    "),
    (213, ",\n    "),
    (214, ",\n    "),
    (221, ",\n    "),
    (222, ",\n    "),
    (223, ",\n    "),
    (224, ",\n    "),
    (231, "Organ1"),
    (232, "Organ2"),
    (233, "Organ3"),
    (234, "Organ4"),
    (241, ",\n    "),
    (242, ",\n    "),
    (243, ",\n    "),
    (244, ",\n    "),
    (251, ",\n    "),
    (252, ",\n    "),
    (253, ",\n    "),
    (254, ",\n    "),
    (261, ",\n    "),
    (262, ",\n    "),
    (263, ",\n    "),
    (264, ",\n    "),
    (271, ",\n    "),
    (272, ",\n    "),
    (273, ",\n    "),
    (274, ",\n    "),
    (281, ",\n    "),
    (282, ",\n    "),
    (283, ",\n    "),
    (284, ",\n    "),
    (291, ",\n    "),
    (292, ",\n    "),
    (293, ",\n    "),
    (294, ",\n    "),
    (301, ",\n    "),
    (302, ",\n    "),
    (303, ",\n    "),
    (304, ",\n    "),
    (311, ",\n    "),
    (312, ",\n    "),
    (313, ",\n    "),
    (314, ",\n    "),
    (321, ",\n    "),
    (322, ",\n    "),
    (323, ",\n    "),
    (324, ",\n    "),
    (331, ",\n    "),
    (332, ",\n    "),
    (333, ",\n    "),
    (334, ",\n    "),
    (341, "Additive1"),
    (342, "Additive2"),
    (343, "Additive3"),
    (344, "Additive4"),
    (351, "Additive5"),
    (352, "Additive6"),
    (353, "Additive7"),
    (354, "Additive8"),
    (361, "Additive10"),
    (362, "Additive11"),
    (363, "Additive12"),
    (364, "Additive9"),
    (371, "Additive13"),
    (372, "Additive14"),
    (373, "Additive15"),
    (374, "Additive16"),
    (381, "Harmonics9"),
    (382, "Harmonics10"),
    (383, "Harmonics11"),
    (384, "Harmonics12"),
    (391, "Harmonics13"),
    (392, "Harmonics14"),
    (393, "Harmonics15"),
    (394, "Harmonics16"),
    (401, "Harmonics5"),
    (402, "Harmonics6"),
    (403, "Harmonics7"),
    (404, "Harmonics8"),
    (411, "Harmonics1"),
    (412, "Harmonics2"),
    (413, "Harmonics3"),
    (414, "Harmonics4"),
    (421, ",\n    "),
    (422, ",\n    "),
    (423, ",\n    "),
    (424, ",\n    "),
    (431, ",\n    "),
    (432, ",\n    "),
    (433, ",\n    "),
    (434, ",\n    "),
    (441, ",\n    "),
    (442, ",\n    "),
    (443, ",\n    "),
    (444, ",\n    "),
    (451, ",\n    "),
    (452, ",\n    "),
    (453, ",\n    "),
    (454, ",\n    "),
    (501, "ChiptuneSquare50"),
    (502, "ChiptuneSquare25"),
    (503, "ChiptuneSquare12_5"),
    (504, "ChiptuneTriangle"),
    (505, ",\n    "),
    (506, ",\n    "),
    (601, "Draw 2"),
    (602, "Draw 3"),
    (603, "Draw 1"),
    (701, "Draw 2"),
    (702, "Draw 3"),
    (703, "Draw 1"),
    (801, "Draw 2"),
    (802, "Draw 3"),
    (803, "Draw 1"),
];

#[cfg(test)]
mod play_tests {
    use super::*;

    fn frame(ctx: &egui::Context, values: &mut [f32], page: usize, pointer: Option<(Pos2, bool)>) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440., 1040.))),
            ..Default::default()
        };
        if let Some((pos, pressed)) = pointer {
            input.events.push(egui::Event::PointerMoved(pos));
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let mut output = ctx.run_ui(input, |ui| {
            let id = ui.make_persistent_id("freyja_page");
            ui.data_mut(|d| d.insert_temp(id, page));
            draw(ui, &odin::PARAM_SPECS, values);
            assert_eq!(
                ui.min_rect(),
                egui::Rect::from_min_size(Pos2::ZERO, vec2(1440., 1040.)),
                "page {page} changed rack size"
            );
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
        for primitive in ctx.tessellate(output.shapes, output.pixels_per_point) {
            if let egui::epaint::Primitive::Mesh(m) = primitive.primitive {
                assert!(m.is_valid() && m.vertices.iter().all(|v| v.pos.is_finite()));
            }
        }
    }

    #[test]
    fn native_pages_and_model_bindings() {
        let ctx = egui::Context::default();
        let mut values = odin::PARAM_SPECS
            .iter()
            .map(|s| s.default)
            .collect::<Vec<_>>();
        for page in 0..7 {
            frame(&ctx, &mut values, page, None);
        }
        for &(model, _) in OSC_MODELS {
            for i in 1..=3 {
                values[odin::param_index(&format!("osc{i}_type")).unwrap()] = model as f32;
            }
            let before = values.clone();
            frame(&ctx, &mut values, 0, None);
            assert_eq!(before, values, "passive rendering changed model {model}");
        }
        for &(model, _) in FILTER_MODELS {
            values[odin::param_index("fil1_type").unwrap()] = model as f32;
            frame(&ctx, &mut values, 0, None);
        }
        for wave in 0..=22 {
            values[odin::param_index("lfo1_wave").unwrap()] = wave as f32;
            frame(&ctx, &mut values, 0, None);
        }
    }
    #[test]
    fn controls_and_audition_use_real_bindings() {
        let ctx = egui::Context::default();
        let mut values = odin::PARAM_SPECS
            .iter()
            .map(|s| s.default)
            .collect::<Vec<_>>();
        let param = |name| odin::param_index(name).unwrap();
        values[param("osc1_type")] = 2.;
        frame(&ctx, &mut values, 0, None);
        for (p, k, v) in [
            (pos2(381., 160.), "osc1_analog_wave", 1.),
            (pos2(1031., 71.), "legato", 0.),
            (pos2(191., 824.), "lfo1_wave", 1.),
        ] {
            for pressed in [true, false] {
                frame(&ctx, &mut values, 0, Some((p, pressed)));
            }
            assert_eq!(values[param(k)], v, "{k}");
        }
        for pressed in [true, false] {
            frame(&ctx, &mut values, 0, Some((pos2(260., 990.), pressed)));
            let note = ctx
                .data(|d| d.get_temp::<FreyjaDeck>(egui::Id::unique("freyja_deck")))
                .unwrap()
                .note;
            assert_eq!(note, pressed.then_some(36));
        }
    }
}
