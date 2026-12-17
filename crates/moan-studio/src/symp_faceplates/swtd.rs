use super::{draw_hw_fader, draw_hw_knob, hardware, paint_vgrad, paint_walnut_cheek, KnobColors};
use egui::{
    pos2, vec2, Align2, Button, Color32, Context, FontId, Id, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui,
};
use moan_symp::ParamSpec;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Desktop,
    Modular,
    Console,
    Channels,
    VoiceRows,
    Pads,
}

#[derive(Clone, Copy)]
pub(crate) struct Panel {
    pub(crate) back: Color32,
    pub(crate) accent: Color32,
    mark: Color32,
    cap: Color32,
    wood: bool,
    layout: Layout,
}

pub(crate) fn panel(id: &str) -> Option<Panel> {
    use Layout::*;
    // Paint and control choices are based on the reference instruments' visual
    // families. Geometry and controls follow the native parameter set.
    let (back, accent, mark, cap, wood, layout) = match id.strip_prefix("org.symp.")? {
        "ba55" => (0x1e2224, 0x76dce2, 0x75939a, 0x242526, false, Desktop),
        "matratze" => (0x47494d, 0x75ddeb, 0xb5c0bd, 0xc1c6c8, false, Modular),
        "holzweg" => (0x282522, 0xff8a57, 0x8e8677, 0xc4bdb1, true, Modular),
        "reeves" => (0x272420, 0x7ee0e9, 0xc4a36b, 0x383838, false, Desktop),
        "f1ve" => (0x424b54, 0x67e0c7, 0x94a4a4, 0x929590, false, Desktop),
        "pipapo" => (0x2d354e, 0xf3c975, 0xcebb78, 0xc4c4cc, false, Console),
        "holymoly" => (0x3c3865, 0x91c4ff, 0x9689ce, 0x303141, true, Modular),
        "treegone" => (0x2e2d28, 0x7adbcf, 0xb9a982, 0x383735, true, Desktop),
        "hartermist" => (0x212223, 0x9ee2c3, 0xb79f7f, 0x494544, false, Console),
        "herrin" => (0x352921, 0x93d6af, 0xb69272, 0x332c28, false, Console),
        "fr4nky" => (0x3c3932, 0xe4ba75, 0xac9874, 0xb7a485, false, Modular),
        "fikhst" => (0x19181b, 0xf07061, 0xac5e53, 0x272629, false, Desktop),
        "dr34mless" => (0x2b373c, 0x99d0cf, 0x769794, 0x3d5559, false, Console),
        "schultz" => (0x3b4147, 0x6bdbed, 0xeab15b, 0xadb1b1, false, Console),
        "problem12" => (0x252521, 0xffbb71, 0xc9a75e, 0x363735, false, Modular),
        "unfassbar" => (0x23528c, 0xffa086, 0xc9ddf5, 0xbbbfc4, false, Desktop),
        "kirre" => (0x244145, 0xffce8a, 0x89b2ac, 0xd4d7d2, true, Desktop),
        "franzbaer" => (0xb6b8b5, 0xefa268, 0x4c5353, 0x202421, true, Channels),
        "drumfruit" => (0xd3cec0, 0xc7acef, 0x546570, 0xc0bdaf, false, Channels),
        "hexenkessel" => (0xd6a62d, 0xffd352, 0x634a1d, 0x272522, false, Channels),
        "hd0815" => (0xcfc9b9, 0xf57454, 0x65605b, 0x262826, false, VoiceRows),
        "dampf" => (0x383a37, 0x9be377, 0xa6a599, 0x252723, true, Modular),
        "pilsner23" => (0x8a3029, 0xf4bb77, 0xe9a99a, 0xe4d7bd, false, Channels),
        "t000r" => (0x353148, 0x89e5ef, 0xf07d79, 0xa9afb8, false, Console),
        "herzrasen" => (0x292a2f, 0x70dbef, 0xbb9de4, 0x272a32, false, Pads),
        _ => return None,
    };
    Some(Panel {
        back: rgb(back),
        accent: rgb(accent),
        mark: rgb(mark),
        cap: rgb(cap),
        wood,
        layout,
    })
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const DRUM_STEPS: [u16; 12] = [0x4141, 0x1010, 0x5555, 0x8080, 0, 0, 0, 0, 0, 0, 0, 0];

fn pattern_id(id: &str) -> Id {
    Id::unique(("symp-demo-beat", id))
}

pub(crate) fn drum_lanes(id: &str) -> &'static [(&'static str, u8)] {
    match id {
        "org.symp.herzrasen" => &[
            ("Kick", 36),
            ("Snare", 38),
            ("CH", 42),
            ("OH", 46),
            ("Rim", 37),
            ("Clap", 39),
            ("Bass Tom", 41),
            ("Low Tom", 43),
            ("Mid Tom", 47),
            ("High Tom", 50),
            ("Cymbal", 49),
            ("Cowbell", 56),
        ],
        "org.symp.hd0815" => &[
            ("Voice 1", 36),
            ("Voice 2", 38),
            ("Voice 3", 41),
            ("Voice 4", 42),
        ],
        "org.symp.dampf" => &[("C2", 36), ("C3", 48), ("A3", 57), ("A4", 69)],
        _ => &[
            ("Kick", 36),
            ("Snare", 38),
            ("Closed hat", 42),
            ("Open hat", 46),
        ],
    }
}

pub(crate) fn beat(ctx: &Context, id: &str) -> [u16; 12] {
    ctx.data(|data| data.get_temp(pattern_id(id)).unwrap_or(DRUM_STEPS))
}

pub(crate) fn bass_steps(ctx: &Context) -> u16 {
    ctx.data(|data| data.get_temp(pattern_id("org.symp.ba55")).unwrap_or(0xad57))
}

fn step_keys(ui: &mut Ui, accent: Color32, steps: &mut u16) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 60.0) / 16.0;
        for i in 0..16 {
            let active = *steps & (1 << i) != 0;
            let off = if i % 4 == 0 {
                rgb(0x434750)
            } else {
                rgb(0x30333a)
            };
            let fill = if active { accent } else { off };
            let ink = if active { rgb(0x171917) } else { rgb(0xe5e8ec) };
            let label = RichText::new(format!("{:02}", i + 1))
                .monospace()
                .size(10.0)
                .color(ink);
            if ui
                .add_sized([w, 27.0], Button::new(label).fill(fill))
                .clicked()
            {
                *steps ^= 1 << i;
            }
        }
    });
}

pub(super) fn draw(
    ui: &mut Ui,
    id: &str,
    specs: &[ParamSpec],
    values: &mut [f32],
    drums: bool,
) -> bool {
    let Some(panel) = panel(id) else { return false };
    let light = panel.back.r() > 157 && panel.back.g() > 132;
    let ink = if light { rgb(0x222629) } else { rgb(0xf0eee5) };
    let width = ui.available_width().clamp(680.0, 866.0);
    let casing = ui.painter().add(egui::Shape::Noop);
    let resp = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(
            if panel.wood { 23 } else { 11 },
            11,
        ))
        .show(ui, |ui| {
            ui.set_width(width - if panel.wood { 46.0 } else { 22.0 });
            let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
            for (index, spec) in specs.iter().enumerate() {
                if let Some((_, cells)) = groups.iter_mut().find(|(name, _)| *name == spec.group) {
                    cells.push(index);
                } else {
                    groups.push((spec.group, vec![index]));
                }
            }

            let focus_id = ui.make_persistent_id(("swtd-readout", id));
            let mut focus = ui
                .data(|data| data.get_temp::<usize>(focus_id))
                .unwrap_or_else(|| {
                    specs
                        .iter()
                        .position(|spec| spec.name == "Cutoff")
                        .unwrap_or(0)
                })
                .min(specs.len() - 1);
            let mut changed = false;
            ui.horizontal(|ui| {
                if let Some(entry) = moan_symp::find_entry(id) {
                    let title = entry.name.trim_start_matches("SYMP ").to_uppercase();
                    ui.vertical(|ui| {
                        ui.set_min_width(143.0);
                        ui.label(
                            RichText::new(title)
                                .monospace()
                                .strong()
                                .size(17.0)
                                .color(ink),
                        );
                        ui.label(
                            RichText::new("SYMP")
                                .monospace()
                                .strong()
                                .size(9.0)
                                .color(ink),
                        );
                    });
                }
                let (display, _) = ui.allocate_exact_size(vec2(224.0, 38.0), Sense::hover());
                paint_vgrad(ui, display, rgb(0x101617), rgb(0x080c0d));
                ui.painter().rect_stroke(
                    display,
                    2.0,
                    Stroke::new(1.1, panel.mark),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    display.left_center() + vec2(10.0, 0.0),
                    Align2::LEFT_CENTER,
                    specs[focus].name.to_uppercase(),
                    FontId::monospace(10.0),
                    panel.accent,
                );
                ui.painter().text(
                    display.right_center() - vec2(10.0, 0.0),
                    Align2::RIGHT_CENTER,
                    hardware::readout(&specs[focus], values[focus]),
                    FontId::monospace(13.0),
                    panel.accent,
                );
                if id == "org.symp.matratze" {
                    ui.label(
                        RichText::new("SIGNAL ROUTE")
                            .monospace()
                            .size(10.0)
                            .color(ink),
                    );
                    if let Some(index) = specs.iter().position(|spec| spec.name == "Filter Routing")
                    {
                        for (route, label) in
                            ["A → B", "A ＋ B", "A / B stereo"].into_iter().enumerate()
                        {
                            if ui
                                .add(Button::selectable(values[index] as usize == route, label))
                                .clicked()
                            {
                                changed |= values[index] != route as f32;
                                values[index] = route as f32;
                                focus = index;
                            }
                        }
                    }
                }
            });
            ui.add_space(4.0);

            if panel.layout == Layout::Pads {
                draw_drum_pattern(ui, id, panel, ink);
                ui.add_space(5.0);
            }

            let channels = panel.layout == Layout::Channels;
            let mut start = 0;
            while start < groups.len() {
                let mut end = start;
                let mut size = 0;
                let capacity = match panel.layout {
                    Layout::Channels => groups.len(),
                    Layout::Desktop => 12,
                    Layout::VoiceRows | Layout::Modular | Layout::Console | Layout::Pads => 10,
                };
                while let Some((_, cells)) = groups.get(end) {
                    let units = if channels { 1 } else { cells.len().max(2) };
                    if size > 0 && size + units > capacity {
                        break;
                    }
                    size += units;
                    end += 1;
                }
                let band = &groups[start..end];
                let band_height = if channels {
                    24.0 + 57.0
                        * band.iter().map(|(_, cells)| cells.len()).max().unwrap_or(1) as f32
                } else if panel.layout == Layout::Console {
                    119.0
                } else {
                    96.0
                };
                let (rail, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), band_height), Sense::hover());
                let unit = (rail.width() - (band.len() - 1) as f32 * 4.0) / size as f32;
                let mut x = rail.left();
                for (group, cells) in band {
                    let section_width = unit
                        * if channels {
                            1.0
                        } else {
                            cells.len().max(2) as f32
                        };
                    let section = Rect::from_min_size(
                        pos2(x, rail.top()),
                        vec2(section_width, rail.height()),
                    );
                    x += section_width + 4.0;
                    let inset = if light {
                        Color32::from_white_alpha(25)
                    } else {
                        Color32::from_black_alpha(65)
                    };
                    ui.painter().rect_filled(section, 2.0, inset);
                    ui.painter().rect_stroke(
                        section,
                        2.0,
                        Stroke::new(0.8, panel.mark),
                        StrokeKind::Inside,
                    );
                    let strip = Rect::from_min_size(section.min, vec2(section.width(), 18.0));
                    ui.painter().rect_filled(
                        strip.shrink(1.0),
                        1.0,
                        Color32::from_black_alpha(if light { 34 } else { 88 }),
                    );
                    let label = group_name(group);
                    ui.painter().text(
                        strip.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::monospace(10.0),
                        ink,
                    );
                    for (column, &index) in cells.iter().enumerate() {
                        let spec = &specs[index];
                        let rect = if channels {
                            Rect::from_min_size(
                                section.min + vec2(2.0, 21.0 + column as f32 * 57.0),
                                vec2(section.width() - 4.0, 56.0),
                            )
                        } else {
                            let cell = section.width() / cells.len() as f32;
                            Rect::from_min_size(
                                section.min + vec2(column as f32 * cell, 23.0),
                                vec2(cell, band_height - 23.0),
                            )
                        };
                        let value = &mut values[index];
                        let new_value = if spec.is_stepped && spec.min == 0.0 && spec.max == 1.0 {
                            let text = RichText::new(spec.name).size(9.0).color(ink);
                            let response = ui.put(
                                rect.shrink2(vec2(5.0, 13.0)),
                                Button::selectable(*value >= 0.5, text),
                            );
                            if response.clicked() {
                                *value = if *value >= 0.5 { 0.0 } else { 1.0 };
                            }
                            response.clicked()
                        } else if !spec.is_stepped && uses_fader(id, spec.group) {
                            draw_hw_fader(ui, rect, spec, value, panel.accent, ink)
                        } else {
                            let colors = KnobColors {
                                cap: Some(panel.cap),
                                pointer: if panel.cap.r() >= 150 {
                                    rgb(0x202326)
                                } else {
                                    rgb(0xf3f4ed)
                                },
                                ring_glow: panel.accent,
                                tick: panel.mark,
                                label: ink,
                                val_fg: ink,
                            };
                            draw_hw_knob(
                                ui,
                                rect,
                                spec,
                                value,
                                colors,
                                if channels { 11.5 } else { 15.0 },
                            )
                        };
                        if new_value {
                            focus = index;
                            changed = true;
                        }
                    }
                }
                start = end;
            }

            if drums && panel.layout != Layout::Pads {
                egui::Frame::new()
                    .fill(rgb(0x22252b))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| draw_drum_pattern(ui, id, panel, rgb(0xeae9e5)));
            } else if id == "org.symp.ba55" {
                let mut steps = bass_steps(ui.ctx());
                ui.label(
                    RichText::new("DEMO GATES")
                        .monospace()
                        .size(10.0)
                        .color(ink),
                );
                step_keys(ui, panel.accent, &mut steps);
                ui.data_mut(|data| data.insert_temp(pattern_id(id), steps));
            }
            ui.data_mut(|data| data.insert_temp(focus_id, focus));
            changed
        });
    let rect = resp.response.rect;
    let layer = ui.painter().add(egui::Shape::Noop);
    // Paint the metal behind the controls on a clipped, ordered painter.
    ui.painter()
        .set(casing, egui::Shape::rect_filled(rect, 5.0, panel.back));
    ui.painter().set(
        layer,
        egui::Shape::rect_stroke(rect, 5.0, Stroke::new(1.3, panel.mark), StrokeKind::Inside),
    );
    if panel.wood {
        for x in [rect.left(), rect.right() - 14.0] {
            paint_walnut_cheek(
                ui,
                Rect::from_min_size(pos2(x, rect.top()), vec2(14.0, rect.height())),
            );
        }
    }
    resp.inner
}

fn draw_drum_pattern(ui: &mut Ui, id: &str, panel: Panel, ink: Color32) {
    let mut steps = beat(ui.ctx(), id);
    let key = pattern_id(id).with("voice");
    let lanes = drum_lanes(id);
    let mut selected = ui
        .data(|data| data.get_temp::<usize>(key))
        .unwrap_or(0)
        .min(lanes.len() - 1);
    ui.label(
        RichText::new("DEMO PATTERN")
            .monospace()
            .size(10.0)
            .color(ink),
    );

    if panel.layout == Layout::VoiceRows {
        for (i, (label, _)) in lanes.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [56.0, 27.0],
                    egui::Label::new(RichText::new(*label).monospace().size(10.0).color(ink)),
                );
                step_keys(ui, panel.accent, &mut steps[i]);
            });
        }
    } else {
        let pads = panel.layout == Layout::Pads;
        for (row, bank) in lanes.chunks(4).enumerate() {
            ui.horizontal(|ui| {
                for (column, (name, _)) in bank.iter().enumerate() {
                    let voice = row * 4 + column;
                    let fill = if voice == selected {
                        panel.accent
                    } else if pads {
                        panel.accent.gamma_multiply(0.30)
                    } else {
                        rgb(0x33373e)
                    };
                    let ink = if voice == selected {
                        rgb(0x15191b)
                    } else {
                        Color32::WHITE
                    };
                    let text = RichText::new(*name).size(10.0).color(ink);
                    if ui
                        .add(Button::new(text).fill(fill).min_size(vec2(
                            if pads { 86.0 } else { 64.0 },
                            if pads { 32.0 } else { 22.0 },
                        )))
                        .clicked()
                    {
                        selected = voice;
                    }
                }
            });
        }
        step_keys(ui, panel.accent, &mut steps[selected]);
    }
    ui.data_mut(|data| {
        data.insert_temp(pattern_id(id), steps);
        data.insert_temp(key, selected);
    });
}

fn group_name(group: &str) -> String {
    match group {
        "Osc" => "OSCILLATORS".into(),
        "Env" => "ENVELOPE".into(),
        "Mod" => "MODULATION".into(),
        "Out" => "OUTPUT".into(),
        "Seq" => "SEQUENCER".into(),
        _ => group.to_uppercase(),
    }
}

fn uses_fader(id: &str, group: &str) -> bool {
    match id {
        "org.symp.dr34mless" | "org.symp.schultz" => matches!(group, "Osc" | "Filter" | "Env"),
        "org.symp.hartermist" => matches!(group, "Osc" | "Filter" | "Env" | "Out"),
        "org.symp.pipapo" | "org.symp.herrin" => group == "Env",
        "org.symp.t000r" => matches!(group, "Decay" | "Out"),
        _ => false,
    }
}
