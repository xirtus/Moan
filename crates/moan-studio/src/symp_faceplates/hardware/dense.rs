//! SVG control positions and static hardware are compiled from the same faceplate.
use super::*;
use crate::symp_faceplates::svg_art::SvgArt;
use moan_symp::{SympEvent, SympEventKind};
use std::sync::OnceLock;

struct Anchor {
    kind: &'static str,
    i: usize,
    x: f32,
    y: f32,
    r: f32,
}
pub(super) const NOTES_808: [u8; 11] = [36, 38, 41, 45, 48, 37, 39, 56, 49, 46, 42];

#[derive(Clone, Copy)]
pub(crate) struct Beat {
    pub(super) steps: [[u16; 12]; 3],
    lane: usize,
    pub(super) bank: usize,
    bpm: f32,
    pub(super) accent: f32,
    copy: Option<u16>,
    detail: bool,
}
impl Default for Beat {
    fn default() -> Self {
        let mut steps = [[0; 12]; 3];
        steps[0] = [0x0101, 0x1111, 0x1010, 0, 0, 0, 0, 0, 0, 0, 0x4000, 0x1555];
        Self {
            steps,
            lane: 1,
            bank: 0,
            bpm: 120.,
            accent: 0.6,
            copy: None,
            detail: false,
        }
    }
}
pub(crate) fn beat(ctx: &Context) -> Beat {
    ctx.data(|d| d.get_temp(Id::unique("808-machine")))
        .unwrap_or_default()
}
impl Beat {
    pub(super) fn velocity(&self, step: usize) -> f32 {
        if self.steps[self.bank][0] & (1 << (step % 16)) != 0 {
            0.75 + 0.25 * self.accent
        } else {
            0.75
        }
    }
    pub(crate) fn schedule(
        &self,
        start: usize,
        end: usize,
        sr: usize,
        events: &mut Vec<SympEvent>,
    ) {
        // Absolute sixteenth positions avoid accumulating rounding error between blocks.
        let interval = 15. * sr as f64 / self.bpm as f64;
        let lanes = self.steps[self.bank];
        let mut step = (start as f64 / interval).floor() as usize;
        loop {
            let at = (interval * step as f64).round() as usize;
            if at >= end {
                break;
            }
            if at >= start {
                let mask = 1 << (step % 16);
                let velocity = self.velocity(step);
                for (&note, &bits) in NOTES_808.iter().zip(&lanes[1..]) {
                    if bits & mask != 0 {
                        events.push(SympEvent {
                            sample_offset: (at - start) as u32,
                            kind: SympEventKind::NoteOn { note, velocity },
                        });
                    }
                }
            }
            step += 1;
        }
    }
}
#[derive(Clone, Default)]
struct Panel {
    part: usize,
    slots: [Vec<f32>; 4],
    copy: Vec<f32>,
    undo: Vec<f32>,
    op: usize,
    view: usize,
    page: usize,
    focus: Option<usize>,
}
macro_rules! plate {
    ($name:literal,$height:expr) => {
        (
            $name,
            $height,
            include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".png")).as_slice(),
            include!(concat!(env!("OUT_DIR"), "/", $name, ".rs")) as &[Anchor],
        )
    };
}

fn panel_art(svg: &str) -> SvgArt {
    let base = svg.split_once("<g id=\"preview\">").unwrap().0.to_owned() + "</svg>";
    // usvg's absolute transforms double-apply translations on directly
    // transformed <use> elements. Put the transform on their group.
    let doc = roxmltree::Document::parse(&base).unwrap();
    let mut normalized = base.clone();
    for node in doc
        .descendants()
        .filter(|n| n.has_tag_name("use") && n.has_attribute("transform"))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let transform = node.attribute("transform").unwrap();
        let href = node
            .attribute(("http://www.w3.org/1999/xlink", "href"))
            .unwrap();
        normalized.replace_range(
            node.range(),
            &format!(r#"<g transform="{transform}"><use xlink:href="{href}"/></g>"#),
        );
    }
    SvgArt::parse(&normalized).expect("embedded SYMP hardware geometry")
}

pub(crate) fn draw(
    ui: &mut Ui,
    id: &str,
    specs: &[ParamSpec],
    v: &mut [f32],
    preset: &str,
) -> bool {
    let (name, h, png, anchors) = match id {
        "org.symp.virusv" => (
            "virusv",
            390.,
            &[][..],
            include!(concat!(env!("OUT_DIR"), "/virusv.rs")) as &[Anchor],
        ),
        "org.symp.drums808" => (
            "drums808",
            378.,
            &[][..],
            include!(concat!(env!("OUT_DIR"), "/drums808.rs")) as &[Anchor],
        ),
        _ => plate!("hexafm", 305.),
    };
    let hexa = name == "hexafm";
    let drums = name == "drums808";
    let w = ui.available_width().max(if hexa { 950. } else { 1. });
    let k = w / 1448.;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h * k), Sense::hover());
    let p = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    let paint = ui.painter();
    if !hexa {
        static DRUM: OnceLock<SvgArt> = OnceLock::new();
        static VIRUS: OnceLock<SvgArt> = OnceLock::new();
        let art = if drums {
            DRUM.get_or_init(|| panel_art(include_str!("../../../assets/symp-drums808.svg")))
        } else {
            VIRUS.get_or_init(|| panel_art(include_str!("../../../assets/symp-virusv.svg")))
        };
        art.paint(paint, rect);
    } else {
        let tex = texture(ui, name, || {
            let mut img = image::load_from_memory(png).unwrap().into_rgba8();
            // Fine powder coat at artwork resolution, generated once per texture.
            let mut seed = 0xb145deadu32;
            for pixel in img.pixels_mut() {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = (seed >> 28) as i16 - 8;
                for channel in &mut pixel.0[..3] {
                    *channel = (*channel as i16 + noise).clamp(0, 255) as u8;
                }
            }
            egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            )
        });
        paint.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
    let lamp = |c| {
        if !hexa {
            paint.circle_filled(c, 6. * k, Color32::from_rgb(200, 27, 8));
            paint.circle_filled(c, 4.1 * k, Color32::from_rgb(255, 158, 110));
            paint.circle_filled(c - vec2(0.5, 0.9) * k, 2.9 * k, Color32::WHITE);
            paint.circle_stroke(
                c,
                7. * k,
                Stroke::new(3. * k, Color32::from_rgba_unmultiplied(255, 38, 12, 48)),
            );
            return;
        }
        for (r, a) in [(14., 13), (10., 28), (7., 48)] {
            paint.circle_filled(c, r * k, Color32::from_rgba_unmultiplied(255, 22, 9, a));
        }
        part(
            ui,
            4,
            Rect::from_center_size(c, vec2(21., 21.) * k),
            Color32::WHITE,
        )
    };
    let key = ui.make_persistent_id(("panel", id));
    let mut state = ui.data(|d| d.get_temp::<Panel>(key)).unwrap_or_default();
    let mut seq = beat(ui.ctx());
    let mut changed = false;
    let mut info = None;
    let mut lcd = None;
    let alg_base = if hexa {
        ((v[134] as usize / 6) * 6).min(26)
    } else {
        0
    };
    for &Anchor { kind, i, x, y, r } in anchors {
        let c = p(x, y);
        let (dx, width, height) = match kind {
            "step" => (0., 55., 54.),
            "level" | "param" | "ratio" | "output" | "voice" | "tempo" => {
                (0., 2. * r + 12., 2. * r + 11.)
            }
            "edit" | "bank" | "view" | "fx" | "filter" => {
                (34., 86., if kind == "fx" { 18. } else { 21. })
            }
            "part" | "patch" | "enable" => (20., 58., 23.),
            "lane" => (-8., 64., 22.),
            "algorithm" => (0., 72., 84.),
            "page" => (0., 76., 36.),
            "operator" => (0., 39., 34.),
            "lcd" => (0., 2. * r, 60.),
            "slider" => (0., 168., 34.),
            "toggle" if i == 19 => (0., 30., 48.),
            "toggle" if i == 36 => (0., 58., 19.),
            _ => (0., 28., 24.),
        };
        let area = Rect::from_center_size(c + vec2(dx * k, 0.), vec2(width, height) * k);
        let idx = match kind {
            "param" | "voice" => Some(i),
            "level" if i > 0 => Some(11 + i),
            "ratio" => Some(fm_bank(i).start + 18),
            "output" => Some(fm_bank(i).start + 16),
            "slider" => Some(state.focus.unwrap_or(134)),
            _ => None,
        };
        let dial = idx.is_some() || matches!(kind, "tempo" | "level");
        let resp = ui.interact(
            area,
            key.with((kind, i)),
            if dial || kind == "step" {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        let click = resp.clicked();
        if resp.hovered() || resp.dragged() {
            paint.rect_stroke(
                area,
                4.,
                Stroke::new(1., PAPER.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
        }
        if dial {
            let (val, min, max, default, title) = if let Some(j) = idx {
                let s = &specs[j];
                (&mut v[j], s.min, s.max, s.default, s.name)
            } else if kind == "tempo" {
                (&mut seq.bpm, 40., 200., 120., "Tempo")
            } else {
                (&mut seq.accent, 0., 1., 0.6, "Accent")
            };
            let span = max - min;
            let logarithmic = name == "virusv" && idx == Some(3);
            let normalize = |value: f32| {
                if logarithmic {
                    (value / min).ln() / (max / min).ln()
                } else {
                    (value - min) / span
                }
            };
            let mut norm = normalize(*val);
            if resp.dragged() || click || resp.double_clicked() {
                if let Some(j) = idx {
                    state.focus = Some(j);
                }
                if kind == "slider" {
                    norm = ((resp.interact_pointer_pos().unwrap_or(c).x - area.left())
                        / area.width())
                    .clamp(0., 1.);
                } else if resp.dragged() {
                    let sens = if ui.input(|s| s.modifiers.shift) {
                        0.001
                    } else {
                        0.005
                    };
                    norm = drag_position(ui, &resp, norm, -resp.drag_delta().y * sens);
                }
                let target = if resp.double_clicked() {
                    default
                } else if logarithmic {
                    min * (max / min).powf(norm)
                } else {
                    min + span * norm
                };
                if let Some(j) = idx {
                    let next = specs[j].clamp(target);
                    if next != *val {
                        *val = next;
                        changed = true;
                        if !hexa && !drums && (26..30).contains(&j) {
                            v[36] = 1.;
                        }
                    }
                } else {
                    *val = if kind == "tempo" {
                        target.round()
                    } else {
                        target
                    };
                }
            }
            if resp.hovered() || resp.dragged() {
                let desc = if let Some(j) = idx {
                    format!("{}  {}", title, readout(&specs[j], v[j]))
                } else if kind == "tempo" {
                    format!("{} BPM", seq.bpm)
                } else {
                    format!("Accent {:.0}%", seq.accent * 100.)
                };
                info = Some(desc.clone());
                resp.on_hover_text(desc);
            }
            let norm = idx.map(|j| normalize(v[j])).unwrap_or(if kind == "tempo" {
                (seq.bpm - 40.) / 160.
            } else {
                seq.accent
            });
            if kind == "slider" {
                let mid = c + vec2((norm - 0.5) * 138. * k, 0.);
                for (w, col) in [(44., 20), (38., 46), (26., 35), (11., 21), (4., 237)] {
                    paint.rect_filled(
                        Rect::from_center_size(mid, vec2(w, 34.) * k),
                        2.,
                        Color32::from_gray(col),
                    );
                }
            } else {
                let a = (0.75 + norm * 1.5) * PI;
                let line = [c, c + vec2(a.cos(), a.sin()) * r * 0.88 * k];
                paint.line_segment(line, Stroke::new(3. * k, Color32::from_black_alpha(85)));
                paint.line_segment(
                    line,
                    Stroke::new((r * 0.083).clamp(1.6, 3.) * k, Color32::WHITE),
                );
            }
            continue;
        }
        match kind {
            "lcd" => {
                lcd = Some(area);
                if click {
                    let j = if hexa { 134 } else { 5 };
                    v[j] = (v[j] + 1.) % (specs[j].max + 1.);
                    state.focus = Some(j);
                    changed = true;
                }
                resp.on_hover_text(if hexa {
                    "Next algorithm • use DATA to select 1–32"
                } else {
                    "Next filter mode • 15 modes"
                });
            }
            "toggle" | "enable" | "fx" | "filter" => {
                let j = match kind {
                    "enable" => 145 + i,
                    "fx" => 35,
                    "filter" => 5,
                    _ => i,
                };
                let radio = matches!(kind, "fx" | "filter");
                if click {
                    v[j] = if radio { i as f32 } else { 1. - v[j] };
                    changed = true;
                }
                if if radio {
                    v[j] as usize == i
                } else {
                    v[j] > 0.5
                } {
                    lamp(if j == 19 {
                        p(955., 61.)
                    } else if j == 36 {
                        p(717., 278.)
                    } else {
                        c
                    });
                }
                resp.on_hover_text(specs[j].name);
            }
            "part" => {
                if click && state.part != i {
                    state.slots[state.part] = v.to_vec();
                    state.part = i;
                    if !state.slots[i].is_empty() {
                        state.undo = v.to_vec();
                        v.copy_from_slice(&state.slots[i]);
                        changed = true;
                    }
                }
                if state.part == i {
                    lamp(c);
                }
                resp.on_hover_text("Switch patch snapshot");
            }
            "patch" if click => match i {
                0 => {
                    state.undo = v.to_vec();
                    for (val, s) in v.iter_mut().zip(specs) {
                        *val = s.default;
                    }
                    changed = true;
                }
                1 => state.copy = v.to_vec(),
                2 if !state.copy.is_empty() => {
                    state.undo = v.to_vec();
                    v.copy_from_slice(&state.copy);
                    changed = true;
                }
                3 if !state.undo.is_empty() => {
                    v.swap_with_slice(&mut state.undo);
                    changed = true;
                }
                _ => {}
            },
            "lane" => {
                if click {
                    seq.lane = i;
                }
                if seq.lane == i {
                    lamp(p(x - 26., 60.));
                }
                resp.on_hover_text("Select step lane");
            }
            "bank" => {
                if click {
                    seq.bank = i;
                }
                if seq.bank == i {
                    lamp(c);
                }
            }
            "step" => {
                let bits = &mut seq.steps[seq.bank][seq.lane];
                edit_step(ui, &resp, bits, i, 66.65 * k);
                if *bits & (1 << i) != 0 {
                    lamp(p(x, 282.));
                }
            }
            "edit" => {
                let bits = &mut seq.steps[seq.bank][seq.lane];
                if click {
                    match i {
                        0 => seq.detail ^= true,
                        1 => seq.copy = Some(*bits),
                        2 => {
                            if let Some(b) = seq.copy {
                                *bits = b
                            }
                        }
                        _ => *bits = 0,
                    }
                }
                if (i == 0 && seq.detail) || resp.is_pointer_button_down_on() {
                    lamp(c);
                }
            }
            "algorithm" => {
                let a = alg_base + i;
                if click {
                    v[134] = a as f32;
                    state.focus = Some(134);
                    changed = true;
                }
                algorithm(ui, c, k, a, v[134] as usize == a);
            }
            "operator" | "view" | "page" => {
                if click {
                    match kind {
                        "operator" => {
                            state.op = i;
                            if state.page == 3 {
                                state.page = 0;
                            }
                        }
                        "page" => {
                            state.page = i;
                            state.view = 3;
                        }
                        _ => state.view = i,
                    }
                    state.focus = Some(match state.view {
                        1 => 161,
                        2 => 145,
                        _ => match state.page {
                            3 => 137,
                            page => fm_bank(state.op).start + [18, 0, 16][page],
                        },
                    });
                }
                if (kind == "operator" && i == state.op)
                    || (kind == "page" && state.view == 3 && i == state.page)
                {
                    paint.rect_stroke(area, 4., Stroke::new(1.5 * k, PAPER), StrokeKind::Inside);
                }
                if kind == "view" && state.view == i {
                    lamp(c);
                }
            }
            "adjust" if click => {
                let j = state.focus.unwrap_or(134);
                let s = &specs[j];
                let delta = if s.is_stepped {
                    1.
                } else {
                    (s.max - s.min) * 0.01
                };
                v[j] = s.clamp(v[j] + if i == 0 { -delta } else { delta });
                changed = true;
            }
            _ => {}
        }
    }
    if let Some(screen) = lcd {
        let color = if hexa {
            Color32::from_rgb(9, 46, 18)
        } else {
            Color32::from_rgb(255, 77, 60)
        };
        let detail = info.unwrap_or_else(|| {
            if hexa {
                match state.focus {
                    Some(j) if j != 134 => {
                        format!("{} {}", specs[j].name, readout(&specs[j], v[j]))
                    }
                    _ => format!("ALG {:02}   FB {:.0}", v[134] as usize + 1, v[135]),
                }
            } else {
                format!(
                    "Part {}  F{:02}  {:.0}Hz",
                    state.part + 1,
                    v[5] as usize + 1,
                    v[3]
                )
            }
        });
        for (dy, s) in [(-14., preset), (14., detail.as_str())] {
            paint.text(
                screen.left_center() + vec2(6., dy) * k,
                Align2::LEFT_CENTER,
                s.chars()
                    .take(if hexa { 18 } else { 22 })
                    .collect::<String>(),
                FontId::monospace(21. * k),
                color,
            );
        }
    }
    if drums {
        ui.data_mut(|d| d.insert_temp(Id::unique("808-machine"), seq));
    }
    let extra = if drums && seq.detail {
        vec![1, 2, 4, 5, 6, 9]
    } else if hexa {
        match state.view {
            1 => fm_bank(8).collect(),
            2 => fm_bank(7).collect(),
            3 => {
                if state.page == 3 {
                    fm_bank(6).collect()
                } else {
                    let start = fm_bank(state.op).start;
                    let range = match state.page {
                        0 => 17..21,
                        1 => 0..8,
                        _ => 8..17,
                    };
                    range.map(|i| start + i).collect()
                }
            }
            _ => vec![],
        }
    } else {
        vec![]
    };
    if !extra.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for j in extra {
                let s = &specs[j];
                let mut slider = egui::Slider::new(&mut v[j], s.min..=s.max)
                    .text(s.name)
                    .suffix(s.unit);
                if s.is_stepped {
                    slider = slider.integer();
                }
                let res = ui.add(slider);
                if res.changed() || res.clicked() {
                    state.focus = Some(j);
                    changed |= res.changed();
                }
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(key, state));
    if hexa {
        draw_collapsible_keyboard(ui, id, w);
    }
    changed
}

// Derive operator chains from the actual DX routing table.
fn algorithm(ui: &Ui, c: Pos2, k: f32, a: usize, selected: bool) {
    let flags = moan_symp::HEXA_ALGORITHMS[a];
    let mut buses = [0u8; 4];
    let mut inputs = [0u8; 6];
    for (i, &f) in flags.iter().enumerate() {
        let src = ((f >> 4) & 3) as usize;
        if src != 0 {
            inputs[i] = buses[src];
        }
        let out = (f & 3) as usize;
        if f & 4 == 0 {
            buses[out] = 0;
        }
        buses[out] |= 1 << i;
    }
    let mut depth = [0usize; 6];
    for i in (0..6).rev() {
        for j in 0..i {
            if inputs[i] & (1 << j) != 0 {
                depth[j] = depth[j].max(depth[i] + 1);
            }
        }
    }
    let mut pos = [c; 6];
    let paint = ui.painter();
    let line = Stroke::new(1.5 * k, PAPER);
    for i in 0..6 {
        let count = depth.iter().filter(|&&d| d == depth[i]).count();
        let index = depth[..i].iter().filter(|&&d| d == depth[i]).count();
        let spacing = (58. / count as f32).min(26.);
        pos[i] = c + vec2(
            (index as f32 - (count - 1) as f32 * 0.5) * spacing,
            13. - depth[i] as f32 * 13.,
        ) * k;
        for j in 0..i {
            if inputs[i] & (1 << j) != 0 {
                paint.line_segment([pos[j], pos[i]], line);
            }
        }
    }
    for (q, f) in pos.into_iter().zip(flags) {
        let r = Rect::from_center_size(q, vec2(8., 8.) * k);
        paint.rect_filled(
            r,
            0.,
            if f & 0x80 != 0 {
                PAPER
            } else {
                Color32::from_rgb(66, 43, 32)
            },
        );
        paint.rect_stroke(r, 0., line, StrokeKind::Middle);
    }
    paint.text(
        c + vec2(0., 31.) * k,
        Align2::CENTER_CENTER,
        format!("{:02}", a + 1),
        FontId::proportional(14. * k),
        PAPER,
    );
    if selected {
        paint.rect_stroke(
            Rect::from_center_size(c, vec2(69., 84.) * k),
            4.,
            line,
            StrokeKind::Inside,
        );
    }
}

#[test]
fn sequencer_preserves_tempo_bank_and_accent_across_blocks() {
    let mut beat = Beat {
        bank: 2,
        bpm: 137.,
        accent: 1.,
        ..Beat::default()
    };
    beat.steps[2][0] = 1;
    beat.steps[2][8] = 0xffff;
    let mut hits = Vec::new();
    for frame in (0..48000).step_by(128) {
        let mut events = Vec::new();
        beat.schedule(frame, frame + 128, 48000, &mut events);
        for e in events {
            let SympEventKind::NoteOn { note: 56, velocity } = e.kind else {
                panic!("wrong lane")
            };
            assert_eq!(velocity, if hits.is_empty() { 1. } else { 0.75 });
            hits.push(frame + e.sample_offset as usize);
        }
    }
    assert_eq!(
        hits,
        (0..10)
            .map(|i| (i as f64 * 720000. / 137.).round() as usize)
            .collect::<Vec<_>>()
    );
}

#[cfg(test)]
mod virus_tests {
    use super::*;

    #[test]
    fn authored_virus_controls_cover_all_engine_slots() {
        let anchors = include!(concat!(env!("OUT_DIR"), "/virusv.rs")) as &[Anchor];
        let mut bound = std::collections::BTreeSet::new();
        for a in anchors {
            let index = match a.kind {
                "param" | "toggle" => a.i,
                "fx" => 35,
                "filter" | "lcd" => 5,
                "patch" | "part" => continue,
                other => panic!("missing control {other}"),
            };
            bound.insert(index);
        }
        let engine = moan_symp::instantiate_instrument("org.symp.virusv", 48000.).unwrap();
        assert_eq!(
            bound,
            engine.param_specs().iter().map(|s| s.id as usize).collect()
        );
    }

    #[test]
    fn narrow_virus_filter_fx_sync_snapshots_and_cutoff() {
        let id = "org.symp.virusv";
        let engine = moan_symp::instantiate_instrument(id, 48000.).unwrap();
        let specs = engine.param_specs();
        let mut v = specs
            .iter()
            .map(|s| engine.get_param(s.id))
            .collect::<Vec<_>>();
        let width = 410.;
        let k = width / 1448.;
        let mut harness = crate::ui_test::Harness::new(width, 220.);
        let mut run = |ui: &mut Ui| {
            draw(ui, id, specs, &mut v, "HyperSaw Trance");
            assert!(ui.min_rect().width() <= width + 0.5);
            assert!((ui.min_rect().height() - 390. * k).abs() < 0.6);
        };
        let at = |x: f32, y: f32| pos2(x * k, y * k);
        harness.settle(&mut run);
        harness.click(at(973., 224.), &mut run); // BP12
        harness.click(at(1176., 352.), &mut run); // reverb
        harness.click(at(955., 90.), &mut run); // sync
        harness.click(at(87., 204.), &mut run); // copy
        harness.click(at(87., 174.), &mut run); // init
        harness.click(at(87., 234.), &mut run); // paste
        harness.click(at(181., 204.), &mut run); // part 2
        harness.click(at(976., 182.), &mut run); // LP24
        harness.click(at(181., 174.), &mut run); // part 1
        let knob = at(1097., 201.);
        harness.drag(
            &[knob, knob - vec2(0., 32.)],
            egui::PointerButton::Primary,
            &mut run,
        );
        assert_eq!(v[5], 8.);
        assert_eq!(v[35], 3.);
        assert_eq!(v[19], 1. - engine.get_param(19));
        assert!(v[3] > engine.get_param(3));
    }
}
