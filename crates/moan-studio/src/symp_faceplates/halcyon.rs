//! Halcyon's studio SVG and control coordinates, backed by the native SYMP engine.

use super::svg_art::SvgArt;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui};
use moan_symp::ParamSpec;
use roxmltree::Node;
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../../../symp-halcyon/studio/index.html");
const SIZE: egui::Vec2 = vec2(1600.0, 1000.0);
const VFD: Color32 = Color32::from_rgb(111, 245, 228);
const AMBER: Color32 = Color32::from_rgb(245, 185, 90);
const ADVANCED: [usize; 5] = [17, 26, 28, 38, 43];

#[derive(Default)]
pub(crate) struct Deck {
    pub(crate) preset: String,
    pub(crate) index: usize,
    pub(crate) previous: bool,
    pub(crate) next: bool,
    pub(crate) load: bool,
    pub(crate) note: Option<u8>,
    pub(crate) bend: f32,
    pub(crate) modulation: f32,
}

/// The studio's whole panel SVG, controls included: a still for track headers and tiles.
pub(crate) fn thumbnail() -> Option<&'static str> {
    let start = SOURCE.find("<svg id=\"panel\"")?;
    let end = SOURCE[start..].find("</svg>")? + start + "</svg>".len();
    Some(&SOURCE[start..end])
}

struct Panel {
    art: SvgArt,
    controls: Vec<Control>,
    keys: Vec<(Rect, u8)>,
}

enum Control {
    Knob {
        index: usize,
        center: Pos2,
        radius: f32,
        value_label: Option<Pos2>,
    },
    Fader {
        index: usize,
        x: f32,
        top: f32,
        height: f32,
    },
    Button {
        index: usize,
        value: f32,
        rect: Rect,
        led: Pos2,
        color: Color32,
    },
}

fn has_class(node: Node<'_, '_>, class: &str) -> bool {
    node.attribute("class")
        .is_some_and(|s| s.split_whitespace().any(|c| c == class))
}

fn attr<T: std::str::FromStr>(node: Node<'_, '_>, name: &str) -> Option<T> {
    node.attribute(name)?.parse().ok()
}

fn xy(node: Node<'_, '_>, x: &str, y: &str) -> Option<Pos2> {
    Some(pos2(attr(node, x)?, attr(node, y)?))
}

fn rect(node: Node<'_, '_>) -> Option<Rect> {
    Some(Rect::from_min_size(
        xy(node, "x", "y")?,
        vec2(attr(node, "width")?, attr(node, "height")?),
    ))
}

impl Panel {
    fn load() -> Option<Self> {
        let start = SOURCE.find("<svg id=\"panel\"")?;
        let end = SOURCE[start..].find("</svg>")? + start + "</svg>".len();
        let svg = &SOURCE[start..end];
        let tree = roxmltree::Document::parse(svg).ok()?;
        let mut omitted = Vec::new();
        let mut controls = Vec::new();
        let mut keys = Vec::new();
        for node in tree.descendants().filter(Node::is_element) {
            if matches!(
                node.attribute("id"),
                Some(
                    "pnum"
                        | "pname"
                        | "vmode"
                        | "chlbl"
                        | "d2lbl"
                        | "env1shape"
                        | "env2shape"
                        | "bendind"
                        | "modind"
                )
            ) {
                omitted.push(node.range());
            }
            if has_class(node, "key") {
                let key = node.children().find(|n| n.has_tag_name("rect"))?;
                keys.push((rect(key)?, attr(node, "data-note")?));
            }
            let Some(index) = attr(node, "data-p") else {
                continue;
            };
            if has_class(node, "knob") {
                // The fluted skirt is rotationally symmetric. Only the pointer moves.
                if let Some(pointer) = node.children().filter(|n| has_class(*n, "rot")).last() {
                    omitted.push(pointer.range());
                }
                let value_label = tree
                    .descendants()
                    .find(|label| has_class(*label, "kv") && attr(*label, "data-p") == Some(index))
                    .and_then(|n| xy(n, "x", "y"));
                controls.push(Control::Knob {
                    index,
                    center: xy(node, "data-cx", "data-cy")?,
                    radius: attr(node, "data-r")?,
                    value_label,
                });
            } else if has_class(node, "fader") {
                let cap = node.children().find(|n| has_class(*n, "cap"))?;
                omitted.push(cap.range());
                let target = rect(node.children().find(|n| n.has_tag_name("rect"))?)?;
                controls.push(Control::Fader {
                    index,
                    x: target.center().x,
                    top: attr(node, "data-top")?,
                    height: attr(node, "data-h")?,
                });
            } else if has_class(node, "btn") {
                let face = node.children().find(|n| has_class(*n, "face"))?;
                let led = node.children().find(|n| has_class(*n, "led"))?;
                let rgb =
                    u32::from_str_radix(led.attribute("data-on")?.strip_prefix('#')?, 16).ok()?;
                controls.push(Control::Button {
                    index,
                    value: attr(node, "data-v")?,
                    rect: rect(face)?,
                    led: xy(led, "cx", "cy")?,
                    color: Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
                });
            }
        }
        omitted.sort_unstable_by_key(|range| range.start);
        let mut background = String::with_capacity(svg.len());
        let mut cursor = 0;
        for range in omitted {
            if cursor <= range.start {
                background.push_str(&svg[cursor..range.start]);
                cursor = range.end;
            }
        }
        background.push_str(&svg[cursor..]);
        Some(Self {
            art: SvgArt::parse(&background)?,
            controls,
            keys,
        })
    }
}

fn norm(value: f32, spec: &ParamSpec) -> f32 {
    ((value - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0)
}

fn set(value: &mut f32, target: f32, spec: &ParamSpec) -> bool {
    let target = target.clamp(spec.min, spec.max);
    let target = if spec.is_stepped {
        target.round()
    } else {
        target
    };
    if *value == target {
        return false;
    }
    *value = target;
    true
}

#[derive(Clone, Copy)]
struct Surface {
    origin: Pos2,
    scale: f32,
}

impl Surface {
    fn at(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }
    fn map(self, p: Pos2) -> Pos2 {
        self.at(p.x, p.y)
    }
    fn rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.map(r.min), self.map(r.max))
    }
    fn text(
        self,
        painter: &Painter,
        pos: Pos2,
        size: f32,
        value: impl ToString,
        color: Color32,
        anchor: Align2,
    ) {
        painter.text(
            self.map(pos),
            anchor,
            value,
            FontId::monospace(size * self.scale),
            color,
        );
    }
}

pub(crate) fn draw(
    ui: &mut Ui,
    specs: &[ParamSpec],
    values: &mut [f32],
    deck: &mut Deck,
) -> Option<bool> {
    static PANEL: OnceLock<Option<Panel>> = OnceLock::new();
    let panel = PANEL.get_or_init(Panel::load).as_ref()?;
    if specs.len() != 50 || values.len() != specs.len() {
        return None;
    }
    let scale = (ui.available_width() / SIZE.x).clamp(0.28, 1.0);
    let (rect, _) = ui.allocate_exact_size(SIZE * scale, Sense::hover());
    let s = Surface {
        origin: rect.min,
        scale,
    };
    let paint = ui.painter_at(rect);
    panel.art.paint(&paint, rect);
    let mut changed = false;
    for (control_index, control) in panel.controls.iter().enumerate() {
        let id = ui.scope_id().with(("halcyon_svg", control_index));
        match *control {
            Control::Knob {
                index,
                center,
                radius,
                value_label,
            } => {
                let spec = &specs[index];
                let c = s.map(center);
                let r = radius * scale;
                let response = ui.interact(
                    Rect::from_center_size(c, vec2(r, r) * 2.6),
                    id,
                    Sense::click_and_drag(),
                );
                let mut target = values[index];
                if response.dragged() {
                    let fine = ui.input(|i| i.modifiers.shift);
                    let sensitivity = if fine { 0.0012 } else { 0.005 };
                    target -= response.drag_motion().y * sensitivity * (spec.max - spec.min);
                }
                if response.hovered() {
                    let wheel = ui.input(|i| i.smooth_scroll_delta.y.signum());
                    if spec.is_stepped {
                        target += wheel;
                    } else {
                        target += wheel * (spec.max - spec.min) / 127.0;
                    }
                }
                if response.double_clicked() {
                    target = spec.default;
                }
                changed |= set(&mut values[index], target, spec);
                let phase = (-135.0 + 270.0 * norm(values[index], spec)).to_radians();
                let direction = vec2(phase.sin(), -phase.cos());
                if radius >= 40.0 {
                    paint.circle_filled(
                        c + direction * r * 0.7,
                        r * 0.08,
                        Color32::from_rgb(255, 59, 47),
                    );
                } else {
                    paint.line_segment(
                        [c + direction * r * 0.35, c + direction * r * 0.85],
                        Stroke::new(
                            (radius * 0.07).max(1.6) * scale,
                            Color32::from_rgb(233, 236, 239),
                        ),
                    );
                }
                if let Some(label) = value_label {
                    s.text(
                        &paint,
                        label,
                        10.0,
                        format!("{:.0}", values[index]),
                        Color32::from_gray(139),
                        Align2::CENTER_BOTTOM,
                    );
                }
                response.on_hover_text(format!("{} · {:.0}", spec.name, values[index]));
            }
            Control::Fader {
                index,
                x,
                top,
                height,
            } => {
                let target = Rect::from_min_size(
                    s.at(x - 22.0, top - 10.0),
                    vec2(44.0, height + 20.0) * scale,
                );
                let response = ui.interact(target, id, Sense::click_and_drag());
                let spec = &specs[index];
                if response.double_clicked() {
                    changed |= set(&mut values[index], spec.default, spec);
                } else if response.clicked() || response.dragged() {
                    if let Some(p) = response.interact_pointer_pos() {
                        let t = 1.0 - (p.y - s.at(x, top).y) / (height * scale);
                        changed |=
                            set(&mut values[index], egui::lerp(spec.min..=spec.max, t), spec);
                    }
                }
                let y = top + height * (1.0 - norm(values[index], spec));
                let cap = Rect::from_center_size(s.at(x, y), vec2(30.0, 22.0) * scale);
                paint.rect_filled(
                    cap.translate(vec2(0.0, 3.0) * scale),
                    2.0,
                    Color32::from_black_alpha(140),
                );
                paint.rect_filled(cap, 2.0, Color32::from_rgb(43, 46, 51));
                paint.line_segment(
                    [cap.left_center(), cap.right_center()],
                    Stroke::new(2.0 * scale, Color32::from_gray(230)),
                );
                response.on_hover_text(format!("{} · {:.0}", spec.name, values[index]));
            }
            Control::Button {
                index,
                value,
                rect,
                led,
                color,
            } => {
                let rect = s.rect(rect);
                if ui
                    .interact(rect, id, Sense::click())
                    .on_hover_text(specs[index].name)
                    .clicked()
                {
                    changed |= set(&mut values[index], value, &specs[index]);
                }
                if values[index].round() == value {
                    paint.rect_filled(
                        rect.shrink(scale),
                        2.0,
                        Color32::from_rgba_unmultiplied(43, 156, 195, 52),
                    );
                    paint.circle_filled(s.map(led), 5.0 * scale, color.linear_multiply(0.25));
                    paint.circle_filled(s.map(led), 2.6 * scale, color);
                }
            }
        }
    }
    let hit = |x, y, w, h| Rect::from_min_size(s.at(x, y), vec2(w, h) * scale);
    let display = ui.scope_id().with("halcyon_display");
    deck.previous = ui
        .interact(
            hit(562.0, 47.0, 70.0, 46.0),
            display.with(0),
            Sense::click(),
        )
        .on_hover_text("Previous preset")
        .clicked();
    deck.next = ui
        .interact(
            hit(632.0, 47.0, 358.0, 46.0),
            display.with(1),
            Sense::click(),
        )
        .on_hover_text("Next preset")
        .clicked();
    deck.load = ui
        .interact(
            hit(1390.0, 58.0, 120.0, 38.0),
            display.with(2),
            Sense::click(),
        )
        .on_hover_text("Load Halcyon SysEx tones")
        .clicked();
    let bank = if deck.index < 16 { 'A' } else { 'U' };
    let number = if deck.index < 16 {
        deck.index + 1
    } else {
        deck.index - 15
    };
    s.text(
        &paint,
        pos2(580.0, 74.0),
        19.0,
        format!("{bank}-{number:02}"),
        VFD,
        Align2::LEFT_CENTER,
    );
    s.text(
        &paint,
        pos2(650.0, 74.0),
        19.0,
        deck.preset
            .chars()
            .take(24)
            .collect::<String>()
            .to_uppercase(),
        VFD,
        Align2::LEFT_CENTER,
    );
    let voice_mode = ["POLY", "UNISON", "SOLO"]
        .get(values[44] as usize)
        .unwrap_or(&"POLY");
    s.text(
        &paint,
        pos2(970.0, 61.0),
        9.0,
        voice_mode,
        AMBER,
        Align2::RIGHT_CENTER,
    );
    let chorus = ["CHORUS OFF", "CHORUS I", "CHORUS II"]
        .get(values[30] as usize)
        .unwrap_or(&"CHORUS OFF");
    s.text(
        &paint,
        pos2(1486.0, 141.0),
        10.0,
        chorus,
        AMBER,
        Align2::RIGHT_CENTER,
    );
    let mode = ["DCO 2", "DCO 2 · SYNC", "DCO 2 · SYNC 2", "DCO 2 · X-MOD"]
        .get(values[7] as usize)
        .unwrap_or(&"DCO 2");
    s.text(
        &paint,
        pos2(114.0, 228.0),
        10.0,
        mode,
        VFD,
        Align2::LEFT_CENTER,
    );
    waveforms(&paint, s, values);
    envelope(&paint, s, &values[34..38], 1128.0);
    envelope(&paint, s, &values[39..43], 1334.0);
    let keys = ui.interact(
        hit(222.0, 812.0, 1286.0, 140.0),
        ui.scope_id().with("halcyon_keys"),
        Sense::click_and_drag(),
    );
    deck.note = if keys.is_pointer_button_down_on() {
        keys.interact_pointer_pos()
            .and_then(|p| {
                panel
                    .keys
                    .iter()
                    .rev()
                    .find(|(r, _)| s.rect(*r).contains(p))
            })
            .map(|&(_, note)| note)
    } else {
        None
    };
    if let Some((shape, _)) = panel
        .keys
        .iter()
        .find(|&&(_, note)| Some(note) == deck.note)
    {
        paint.rect_filled(s.rect(*shape).shrink(scale), 2.0, VFD.linear_multiply(0.45));
    }
    for (i, (x, value)) in [(116.0, &mut deck.bend), (168.0, &mut deck.modulation)]
        .into_iter()
        .enumerate()
    {
        let wheel = hit(x, 822.0, 34.0, 120.0);
        let response = ui.interact(
            wheel,
            ui.scope_id().with(("halcyon_wheel", i)),
            Sense::click_and_drag(),
        );
        if let Some(p) = response
            .interact_pointer_pos()
            .filter(|_| response.is_pointer_button_down_on())
        {
            let vertical = (1.0 - (p.y - wheel.top()) / wheel.height()).clamp(0.0, 1.0);
            *value = if i == 0 {
                vertical * 2.0 - 1.0
            } else {
                vertical
            };
        } else if i == 0 {
            *value = 0.0;
        }
        let fraction = if i == 0 { (*value + 1.0) * 0.5 } else { *value };
        let center = s.at(x + 17.0, 930.0 - fraction * 96.0);
        paint.rect_filled(
            Rect::from_center_size(center, vec2(24.0, 4.0) * scale),
            1.0,
            Color32::from_gray(217),
        );
    }
    ui.collapsing("Advanced voice controls", |ui| {
        ui.horizontal_wrapped(|ui| {
            for index in ADVANCED {
                let spec = &specs[index];
                let response = ui.add(
                    egui::Slider::new(&mut values[index], spec.min..=spec.max)
                        .step_by(1.0)
                        .text(spec.name),
                );
                changed |= response.changed();
            }
        });
    });
    Some(changed)
}

fn waveforms(paint: &Painter, s: Surface, values: &[f32]) {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(255, 61, 127),
        Color32::from_rgb(255, 154, 61),
        Color32::from_rgb(255, 228, 92),
        Color32::from_rgb(77, 255, 176),
        Color32::from_rgb(63, 201, 255),
        Color32::from_rgb(139, 107, 255),
    ];
    for (index, (wave, level, y, amplitude)) in [(1, 14, 186.0, 50.0), (6, 15, 264.0, 36.0)]
        .into_iter()
        .enumerate()
    {
        let mut lowpass = 0.0;
        let mut points = Vec::with_capacity(321);
        let cutoff = (0.05 + (values[20] / 127.0).powf(1.6)).min(0.95);
        let amplitude = amplitude * (0.4 + 0.6 * values[level] / 127.0);
        for i in 0..=320u32 {
            let t = i as f32 / 320.0;
            let phase = (t * (5.0 + index as f32)).fract();
            let sample = match values[wave] as u8 {
                0 => {
                    ((i.wrapping_mul(1664525).wrapping_add(1013904223) >> 11) & 255) as f32 / 127.5
                        - 1.0
                }
                1 => {
                    if phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                2 => {
                    if phase < 0.25 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                _ => phase * 2.0 - 1.0,
            };
            lowpass += (sample - lowpass) * cutoff;
            points.push(s.at(112.0 + t * 1116.0, y - amplitude * lowpass));
        }
        for (i, points) in points.windows(2).enumerate() {
            let color = COLORS[i * COLORS.len() / 320];
            paint.line_segment(
                [points[0], points[1]],
                Stroke::new(8.0 * s.scale, color.linear_multiply(0.11)),
            );
            paint.line_segment([points[0], points[1]], Stroke::new(3.0 * s.scale, color));
            paint.line_segment(
                [points[0], points[1]],
                Stroke::new(s.scale, Color32::WHITE.linear_multiply(0.60)),
            );
        }
    }
}

fn envelope(paint: &Painter, s: Surface, values: &[f32], start: f32) {
    let [a, d, level, r] = [values[0], values[1], values[2], values[3]].map(|v| v / 127.0);
    let (a, d, r) = (0.06 + a * 0.3, 0.06 + d * 0.3, 0.06 + r * 0.3);
    let factor = 162.0 / (a + d + r + 0.2);
    let y = 434.0 - level * 26.0;
    let points = [
        (start, 434.0),
        (start + a * factor, 408.0),
        (start + (a + d) * factor, y),
        (start + (a + d + 0.2) * factor, y),
        (start + 162.0, 434.0),
    ];
    paint.add(egui::Shape::line(
        points.map(|(x, y)| s.at(x, y)).to_vec(),
        Stroke::new(1.5 * s.scale, VFD),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_panel_contains_the_native_parameter_and_keyboard_maps() {
        let panel = Panel::load().expect("working web SVG must parse into native geometry");
        assert_eq!(panel.art.aspect_ratio(), 1.6);
        let mut parameters: Vec<_> = panel
            .controls
            .iter()
            .map(|control| match *control {
                Control::Knob { index, .. }
                | Control::Fader { index, .. }
                | Control::Button { index, .. } => index,
            })
            .collect();
        parameters.sort_unstable();
        parameters.dedup();
        assert!(ADVANCED.iter().all(|id| !parameters.contains(id)));
        parameters.extend(ADVANCED);
        parameters.sort_unstable();
        assert_eq!(parameters, (0..50).collect::<Vec<_>>());
        assert_eq!(panel.keys.first().map(|&(_, note)| note), Some(36));
        assert!(panel.keys.len() > 50);
    }
}
