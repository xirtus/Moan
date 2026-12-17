//! Instrument-specific PMS Studio controls. The web schema's NRPN MSB 0
//! addresses the current instrument's control table. The common Suite
//! parameters are CLAP indexes 0..=14 and never use this private range.
use super::*;
use std::sync::OnceLock;
pub(super) const BASE: usize = 128;

pub(super) struct Control {
    id: String,
    name: String,
    group: String,
    pub(super) default: f32,
    easy: String,
    bipolar: bool,
}

pub(super) fn controls(i: usize) -> &'static [Control] {
    static BANK: OnceLock<Vec<Vec<Control>>> = OnceLock::new();
    &BANK.get_or_init(|| {
        type Rows = Vec<Vec<(String, String, String, f32, String, bool)>>;
        let rows: Rows = serde_json::from_str(include_str!("../assets/pms/controls.json"))
            .expect("verified PMS Studio schema");
        rows.into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(id, name, group, default, easy, bipolar)| Control {
                        id,
                        name,
                        group,
                        default,
                        easy,
                        bipolar,
                    })
                    .collect()
            })
            .collect()
    })[i]
}
pub(super) fn find(program: usize, id: &str) -> Option<usize> {
    controls(program)
        .iter()
        .position(|c| c.id == id)
        .map(|n| BASE + n)
}
pub(super) fn room_param(i: usize) -> (usize, &'static str) {
    for (id, label) in [
        ("distance", "Distance"),
        ("mic_distance", "Mic distance"),
        ("room_level", "Room level"),
    ] {
        if let Some(n) = find(i, id) {
            return (n, label);
        }
    }
    (3, "Room depth")
}
pub(super) fn microphone(i: usize) -> Option<(usize, &'static str)> {
    [
        ("mic_spread", "Mic spread"),
        ("mic_width", "Mic width"),
        ("overhead_level", "Overhead"),
    ]
    .into_iter()
    .find_map(|(key, label)| find(i, key).map(|index| (index, label)))
}
pub(super) fn macro_index(program: usize, index: usize) -> usize {
    if index < BASE {
        return index;
    }
    match controls(program)[index - BASE].id.as_str() {
        "room" | "room_mix" | "reverb" | "reverb_mix" => 3,
        _ => index,
    }
}

pub(super) fn editor(ui: &mut Ui, t: &mut Track) -> bool {
    let program = program(t);
    let controls = controls(program);
    let key = ui.scope_id().with(("pms_tab", program));
    let mut group = ui
        .data(|d| d.get_temp::<String>(key))
        .unwrap_or_else(|| "Easy".to_string());
    ui.horizontal(|ui| {
        title(ui, "MODEL");
        egui::ComboBox::from_id_salt("model_group")
            .width(146.)
            .selected_text(group.as_str())
            .show_ui(ui, |ui| {
                for g in [
                    "Easy",
                    "All controls",
                    "Performance",
                    "Excitation",
                    "Resonator",
                    "Mechanics",
                    "Space",
                    "Tuning",
                ] {
                    if matches!(g, "Easy" | "All controls") || controls.iter().any(|c| c.group == g)
                    {
                        ui.selectable_value(&mut group, g.to_owned(), g);
                    }
                }
            });
        ui.label(
            RichText::new(format!("{} controls", controls.len()))
                .color(DIM)
                .size(11.),
        );
    });
    let mut changed = false;
    ui.spacing_mut().slider_width = 170.;
    egui::ScrollArea::vertical()
        .id_salt(("model_params", program, &group))
        .max_height(155.)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new(("model_values", program, &group))
                .min_col_width(152.)
                .spacing([8., 4.])
                .show(ui, |ui| {
                    for (n, c) in controls.iter().enumerate() {
                        if !(group == "All controls"
                            || c.group == group
                            || (group == "Easy" && !c.easy.is_empty()))
                        {
                            continue;
                        }
                        let label = if group == "Easy" { &c.easy } else { &c.name };
                        let idx = BASE + n;
                        let value = value(t, idx);
                        let mut display = if c.bipolar {
                            value * 200. - 100.
                        } else {
                            value * 100.
                        };
                        ui.add_sized(
                            [155., 19.],
                            egui::Label::new(RichText::new(label).size(12.)).truncate(),
                        )
                        .on_hover_text(format!("{} · NRPN {n}", c.name));
                        let response = ui.add(
                            egui::Slider::new(
                                &mut display,
                                if c.bipolar {
                                    -100.0..=100.0
                                } else {
                                    0.0..=100.0
                                },
                            )
                            .fixed_decimals(1)
                            .suffix("%"),
                        );
                        if response.double_clicked() {
                            set(
                                t,
                                idx,
                                if macro_index(program, idx) == 3 {
                                    DEFAULTS[3]
                                } else {
                                    c.default
                                },
                            );
                            changed = true;
                        } else if response.changed() {
                            set(
                                t,
                                idx,
                                if c.bipolar {
                                    display / 200. + 0.5
                                } else {
                                    display / 100.
                                },
                            );
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
        });
    ui.data_mut(|d| d.insert_temp(key, group));
    changed
}
