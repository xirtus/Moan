//! Moan-Vox. The editor owns the camera, the host owns all 14 audio controls.
mod gpu;
mod software;
use egui::{
    pos2, vec2, Align, Align2, Color32 as C, FontId, Layout, Rect, RichText, Sense, Ui, UiBuilder,
    Vec2,
};
pub(crate) use gpu::init;
use moan_symp::{chimera_bridge::vowel_controls, ParamSpec};
use std::sync::OnceLock;

const GOLD: C = C::from_rgb(255, 204, 133);
const INK: C = C::from_rgb(218, 228, 242);
const SUB: C = C::from_rgb(142, 160, 183);
struct Model {
    name: String,
    hair: usize,
    shape: [f32; 8],
    rgb: [f32; 3],
    voice: [f32; 6],
}
fn models() -> &'static [Model] {
    static MODELS: OnceLock<Vec<Model>> = OnceLock::new();
    MODELS.get_or_init(|| {
        let data: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("moan_vox/models.json")).unwrap();
        data.into_iter()
            .map(|m| Model {
                name: m["name"].as_str().unwrap().to_owned(),
                hair: m["hair"].as_u64().unwrap() as usize,
                shape: serde_json::from_value(m["shape"].clone()).unwrap(),
                rgb: serde_json::from_value(m["rgb"].clone()).unwrap(),
                voice: serde_json::from_value(m["voice"].clone()).unwrap(),
            })
            .collect()
    })
}

impl Model {
    fn apply(&self, v: &mut [f32]) {
        // Use measured vibrato, breath and nasality directly. Map length and
        // glottal shape Rd into the closest body mix and source tension.
        let [cm, nasal, breath, rd, depth, rate] = self.voice;
        v[0] = ((17.5 - cm) / 3.).clamp(0., 1.);
        v[1] = ((14.5 - cm) / 3.).clamp(0., 1.);
        v[7] = nasal;
        v[8] = breath;
        v[9] = ((2.7 - rd) / 2.4).clamp(0., 1.);
        v[12] = depth;
        v[13] = rate;
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Scene {
    size: [u32; 2],
    hair: usize,
    inside: bool,
    uniform: [f32; 28],
}

#[derive(Clone)]
struct View {
    model: usize,
    inside: bool,
    expanded: bool,
    yaw: f32,
    pitch: f32,
    pan: Vec2,
    zoom: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            model: 0,
            inside: false,
            expanded: false,
            yaw: 0.875,
            pitch: -0.048,
            pan: Vec2::ZERO,
            zoom: 1.,
        }
    }
}
impl View {
    fn reset(&mut self) {
        self.pan = Vec2::ZERO;
        (self.yaw, self.pitch, self.zoom) = if self.inside {
            (1.49, 0., 1.78)
        } else {
            (0.875, -0.048, 1.)
        };
    }
    fn radius(&self, aspect: f32) -> f32 {
        let m = &models()[self.model];
        (1.68 + (m.shape[1] - 1.).max(0.) * 1.5).max(
            if m.hair == 0 && !self.inside {
                1.56
            } else {
                1.435
            } / aspect,
        ) / self.zoom
    }
    fn scene(&self, size: [u32; 2], v: &[f32]) -> Scene {
        let model = &models()[self.model];
        let [r, g, b] = model.rgb;
        let [w, h] = size.map(|x| x as f32);
        let radius = self.radius(w / h);
        let focus = ((self.zoom - 1.) / 1.5).clamp(0., 1.);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let (dx, y, z) = if self.inside {
            (0., -6.38, -1.013)
        } else {
            (
                0.105 * sy.powi(5) * (1. - focus),
                -7.035 + 0.53 * focus,
                -0.45 - 0.69 * focus,
            )
        };
        let mut uniform = [0.; 28];
        uniform[..8].copy_from_slice(&model.shape);
        let open = (v[2] * 0.55 + v[5] * 0.45).clamp(0., 1.);
        let jaw = 0.218 * v[2].powf(1.45) + 0.011 * v[5];
        uniform[8..].copy_from_slice(&[
            r,
            g,
            b,
            v[7],
            sy,
            cy,
            sp,
            cp,
            h / (radius * w),
            1. / radius,
            self.pan.x + dx,
            self.pan.y,
            y,
            z,
            jaw,
            0.107 * v[6],
            1. - open.powf(1.42) / 0.67,
            v[6],
            v[3] - 0.45,
            v[4] - 0.4,
        ]);
        Scene {
            size,
            hair: model.hair,
            inside: self.inside,
            uniform,
        }
    }
}

fn row(ui: &mut Ui, rect: Rect, id: &str) -> Ui {
    ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    )
}
fn controls(ui: &mut Ui, rect: Rect, specs: &[ParamSpec], v: &mut [f32]) -> bool {
    let mut changed = false;
    super::paint_vgrad(ui, rect, C::from_rgb(29, 36, 46), C::from_rgb(12, 16, 22));
    let p = ui.painter().clone();
    let left = rect.left() + 16.;
    for (i, h) in [6., 13., 20., 13., 8., 4.].into_iter().enumerate() {
        let x = left + 4. * i as f32;
        p.line_segment(
            [
                pos2(x, rect.top() + 24. - h * 0.5),
                pos2(x, rect.top() + 24. + h * 0.5),
            ],
            (2., GOLD),
        );
    }
    p.text(
        pos2(left + 32., rect.top() + 23.),
        Align2::LEFT_CENTER,
        "Moan-Vox",
        FontId::proportional(21.),
        INK,
    );
    // The studio header's braided amber ribbon, entirely vector.
    for (phase, amplitude, alpha) in [(0., 6., 180), (1.7, 8., 95), (2.8, 5., 75)] {
        let points = (0..=110)
            .map(|i| {
                let t = i as f32 / 110.;
                pos2(
                    left + 143. + t * (rect.width() - 177.),
                    rect.top()
                        + 24.
                        + amplitude * (t * 15. + phase).sin() * (t * std::f32::consts::PI).sin(),
                )
            })
            .collect();
        p.add(egui::Shape::line(
            points,
            (0.9, C::from_rgba_unmultiplied(255, 218, 156, alpha)),
        ));
    }
    let mut y = rect.top() + 52.;
    for (i, spec) in specs.iter().enumerate() {
        if matches!(i, 0 | 2 | 8) {
            let label = spec.group.to_uppercase();
            p.text(
                pos2(left, y),
                Align2::LEFT_CENTER,
                label,
                FontId::monospace(11.),
                GOLD,
            );
            p.line_segment(
                [pos2(left + 54., y), pos2(rect.right() - 14., y)],
                (1., C::from_gray(55)),
            );
            y += 19.;
        }
        p.text(
            pos2(left, y),
            Align2::LEFT_CENTER,
            spec.name,
            FontId::proportional(12.),
            INK,
        );
        let range = spec.min..=spec.max;
        let track = Rect::from_min_max(
            pos2(left + 102., y - 10.),
            pos2(rect.right() - 73., y + 10.),
        );
        let mut strip = row(ui, track, spec.name);
        strip.spacing_mut().slider_width = track.width();
        // Keep Slider's accessibility, keyboard and drag behavior. Paint a
        // recessed scale with a pin highlight matching the studio console.
        strip.set_opacity(0.);
        let response = strip.add(
            egui::Slider::new(&mut v[i], range)
                .show_value(false)
                .trailing_fill(true),
        );
        changed |= response.changed();
        if response.double_clicked() {
            v[i] = spec.default;
            changed = true;
        }
        let normalized = ((v[i] - spec.min) / (spec.max - spec.min)).clamp(0., 1.);
        let rail = track.shrink2(vec2(7., 0.));
        let start = rail.left_center();
        let end = rail.right_center();
        let knob = rail.lerp_inside(vec2(normalized, 0.5));
        p.line_segment(
            [start + vec2(0., 1.), end + vec2(0., 1.)],
            (5., C::from_rgb(49, 56, 65)),
        );
        p.line_segment([start, end], (5., C::from_rgb(4, 7, 10)));
        p.line_segment([start, knob], (2., GOLD));
        p.circle_filled(knob + vec2(0., 1.5), 7., C::from_black_alpha(200));
        p.circle_filled(knob, 6.4, C::from_rgb(153, 117, 80));
        p.circle_filled(
            knob - vec2(0., 0.8),
            5.6,
            if response.hovered() || response.has_focus() {
                C::WHITE
            } else {
                GOLD
            },
        );
        p.circle_filled(knob - vec2(0., 1.8), 4., C::from_rgb(255, 227, 185));
        p.circle_filled(knob, 2.7, C::from_rgb(81, 55, 32));
        let label = if spec.unit.is_empty() {
            format!("{:.0}%", v[i] * 100.)
        } else {
            format!("{:.1} {}", v[i], spec.unit)
        };
        p.text(
            pos2(rect.right() - 14., y),
            Align2::RIGHT_CENTER,
            label,
            FontId::monospace(11.),
            GOLD,
        );
        y += 22.5;
    }
    changed
}

pub(super) fn draw(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    if values.len() != 14 {
        return false;
    }
    let key = ui.scope_id().with("Moan-Vox camera");
    let mut view = ui
        .ctx()
        .data(|m| m.get_temp::<View>(key))
        .unwrap_or_default();
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        view.expanded = false;
    }
    let w = ui.available_width().max(310.);
    let narrow = w < 605. && !view.expanded;
    let height = if view.expanded {
        ui.available_height().clamp(426., 820.)
    } else {
        426.
    };
    let (panel, _) = ui.allocate_exact_size(
        vec2(w, if narrow { height + 426. } else { height }),
        Sense::hover(),
    );
    let mut canvas = panel;
    let mut changed = false;
    if !view.expanded {
        let mut console = panel;
        if narrow {
            canvas.max.y = panel.top() + height;
            console.min.y = canvas.bottom();
        } else {
            console.min.x = panel.right() - (w * 0.47).clamp(317., 445.);
            canvas.max.x = console.left();
        }
        changed |= controls(ui, console, specs, values);
    }
    let painter = ui
        .painter()
        .with_clip_rect(ui.clip_rect().intersect(canvas));
    painter.rect_filled(canvas, 0, C::from_rgb(1, 2, 4));
    let center = canvas.lerp_inside(vec2(0.47, 0.42));
    for n in (1..=36).rev() {
        let f = n as f32 / 36.;
        let k = (1. - f).powf(1.25);
        painter.circle_filled(
            center,
            f * canvas.size().length() * 0.54,
            C::from_rgb(1 + (k * 7.) as u8, 2 + (k * 16.) as u8, 4 + (k * 25.) as u8),
        );
    }
    let layer = painter.add(egui::Shape::Noop);
    let viewport = canvas.shrink2(vec2(0., 40.));
    let resp = ui.interact(viewport, key.with("orbit"), Sense::click_and_drag());
    if resp.dragged() {
        let d = resp.drag_delta();
        if ui.input(|i| i.modifiers.shift) || resp.dragged_by(egui::PointerButton::Secondary) {
            view.pan +=
                vec2(d.x, -d.y) * (2. * view.radius(canvas.aspect_ratio()) / canvas.height());
        } else {
            view.yaw += d.x * 0.009;
            view.pitch = (view.pitch + d.y * 0.009).clamp(-1.57, 1.57);
        }
    }
    if resp.double_clicked() {
        view.reset();
    }
    if resp.hovered() {
        view.zoom *= ui.ctx().input_mut(|i| {
            let d = std::mem::take(&mut i.smooth_scroll_delta.y);
            (d * 0.002).exp() * i.multi_touch().map_or(1., |m| m.zoom_delta)
        });
    }
    let mut top = row(
        ui,
        Rect::from_min_size(canvas.min + vec2(12., 9.), vec2(canvas.width() - 24., 25.)),
        "singers",
    );
    egui::ComboBox::from_id_salt("voice")
        .selected_text(RichText::new(&models()[view.model].name).color(GOLD))
        .width(155.)
        .height(315.)
        .show_ui(&mut top, |ui| {
            for (i, m) in models().iter().enumerate() {
                if let Some(section) = match i {
                    0 => Some("Singers"),
                    8 => Some("Physical presets"),
                    20 => Some("Ensemble"),
                    _ => None,
                } {
                    ui.label(RichText::new(section).color(SUB).size(11.));
                }
                if ui.selectable_value(&mut view.model, i, &m.name).clicked() {
                    m.apply(values);
                    changed = true;
                }
            }
        });
    top.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui
            .button(if view.expanded { "Collapse" } else { "Expand" })
            .clicked()
        {
            view.expanded = !view.expanded;
        }
    });
    let mut tools = row(
        ui,
        Rect::from_center_size(canvas.center_bottom() - vec2(0., 36.), vec2(243., 24.)),
        "lens",
    );
    tools.spacing_mut().item_spacing.x = 5.;
    tools.menu_button("Vowel", |ui| {
        for (ipa, label) in [
            ("a", "Ah"),
            ("i", "Ee"),
            ("e", "Eh"),
            ("o", "Oh"),
            ("u", "Oo"),
        ] {
            if ui.button(label).clicked() {
                if let Some(pose) = vowel_controls(ipa, values[0], values[1]) {
                    values[2..7].copy_from_slice(&pose);
                    changed = true;
                }
                ui.close();
            }
        }
    });
    if tools
        .selectable_label(view.inside, "Tract")
        .on_hover_text("Isolate the airway")
        .clicked()
    {
        view.inside = !view.inside;
        view.reset();
    }
    if tools.button("−").clicked() {
        view.zoom *= 0.8;
    }
    if tools.button("+").clicked() {
        view.zoom *= 1.25;
    }
    if tools.button("Reset").clicked() {
        view.reset();
    }
    view.zoom = view.zoom.clamp(0.6, 5.);
    let size = canvas.size() * ui.ctx().pixels_per_point().clamp(1.25, 2.);
    let scene = view.scene([size.x as u32, size.y as u32], values);
    if let Some(texture) = gpu::frame(scene) {
        painter.set(
            layer,
            egui::Shape::image(
                texture,
                canvas,
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                C::WHITE,
            ),
        );
    } else {
        painter.set(layer, software::project(ui, canvas, scene));
    }
    painter.text(
        canvas.center_bottom() - vec2(0., 11.),
        Align2::CENTER_CENTER,
        "Drag to rotate  ·  Scroll to zoom  ·  Shift-drag to pan",
        FontId::proportional(10.),
        SUB,
    );
    ui.ctx().data_mut(|m| m.insert_temp(key, view));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_drag_changes_host_parameter_and_software_mesh() {
        let mut harness = crate::ui_test::Harness::new(832., 426.);
        let specs = moan_symp::chimera_bridge::CHIMERA_PARAM_SPECS;
        let mut v = specs.map(|s| s.default);
        let mut changed = false;
        let mut run = |ui: &mut Ui| {
            changed |= draw(ui, &specs, &mut v);
        };
        harness.settle(&mut run);
        harness.drag(
            &[pos2(615., 158.), pos2(712., 158.)],
            egui::PointerButton::Primary,
            &mut run,
        );
        assert!(changed);
        assert!(v[3] > 0.70, "tongue front {}", v[3]);
    }
}
