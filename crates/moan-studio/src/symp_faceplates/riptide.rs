//! Riptide Studio's responsive, two-scene native control panel.
//! Browser reference: crates/riptide/studio/{index.html,riptide.css,riptide.js}.
use super::{
    freyja::{keyboard, FreyjaDeck, Surface},
    paint_vgrad,
};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Shape, Stroke, Ui};
use moan_symp::{riptide_controls as rt, ParamSpec};
use std::f32::consts::{PI, TAU};
const GOLD: Color32 = Color32::from_rgb(242, 181, 68);
const CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const TEAL: Color32 = Color32::from_rgb(45, 212, 191);
const CORAL: Color32 = Color32::from_rgb(251, 113, 133);
const PINK: Color32 = Color32::from_rgb(244, 114, 182);
const INK: Color32 = Color32::from_rgb(225, 231, 241);
const FAINT: Color32 = Color32::from_rgb(150, 163, 183);
const EDGE: Color32 = Color32::from_rgb(47, 57, 72);
const DARK: Color32 = Color32::from_rgb(7, 11, 17);
const SCENE_SELECT: usize = 79;
const OSC: &[&str] = &[
    "Classic",
    "Sine",
    "Wavetable",
    "S&H Noise",
    "Audio In",
    "FM3",
    "FM2",
    "Window",
    "Modern",
    "String",
    "Twist",
    "Alias",
];
const FX: &[&str] = &[
    "Off",
    "Delay",
    "Reverb 1",
    "Phaser",
    "Rotary",
    "Distortion",
    "EQ",
    "Freq Shift",
    "Conditioner",
    "Chorus",
    "Vocoder",
    "Reverb 2",
    "Flanger",
    "Ring Mod",
    "Airwindows",
    "Neuron",
    "Graphic EQ",
    "Resonator",
    "CHOW",
    "Exciter",
    "Ensemble",
    "Combulator",
    "Nimbus",
    "Tape",
    "Treemonster",
    "Waveshaper",
    "Mid-Side Tool",
    "Spring Reverb",
    "Bonsai",
    "Audio Input",
    "Floaty Delay",
    "Convolution",
];
const LFO: &[&str] = &[
    "Sine", "Triangle", "Square", "Ramp", "Noise", "S&H", "Envelope", "Step Seq", "MSEG", "Formula",
];
const MODES: &[&str] = &["Poly", "Mono", "Mono ST", "Mono FP", "Mono ST+FP", "Latch"];
const FM: &[&str] = &["FM Off", "2 → 1", "3 → 2 → 1", "2 & 3 → 1"];
const ROUTES: &[&str] = &[
    "Serial 1", "Serial 2", "Serial 3", "Dual 1", "Dual 2", "Stereo", "Ring", "Wide",
];

struct Controls<'a> {
    specs: &'a [ParamSpec],
    values: &'a mut [f32],
    scene: usize,
    changed: bool,
}
impl Controls<'_> {
    // Indices in the UI refer to scene A. Effects and macro addresses are global.
    fn index(&self, id: usize) -> usize {
        match id {
            9..=42 => id + 36 * self.scene,
            80..=121 => id + rt::EXTRA_STRIDE * self.scene,
            _ => id,
        }
    }
    fn get(&self, id: usize) -> f32 {
        self.values[self.index(id)]
    }
    fn set(&mut self, id: usize, v: f32) {
        let j = self.index(id);
        let next = self.specs[j].clamp(v);
        if self.values[j] != next {
            self.values[j] = next;
            self.changed = true;
        }
    }
    fn select(&mut self, ui: &mut Ui, r: Rect, id: usize, options: &[&str]) -> bool {
        let prev = self.get(id) as usize;
        let a = ui.interact(
            r,
            ui.make_persistent_id(("rt-menu", self.index(id))),
            Sense::click(),
        );
        let p = ui.painter();
        p.rect_filled(r, 4., DARK);
        p.rect_stroke(
            r,
            4.,
            Stroke::new(1., if a.hovered() { GOLD } else { EDGE }),
            egui::StrokeKind::Inside,
        );
        text(
            ui,
            r.shrink2(vec2(5., 0.)).translate(vec2(-5., 0.)),
            options.get(prev).copied().unwrap_or("—"),
            11.,
            INK,
        );
        let pt = r.right_center() - vec2(9., 0.);
        p.add(Shape::convex_polygon(
            vec![pt + vec2(-3., -1.5), pt + vec2(3., -1.5), pt + vec2(0., 2.)],
            FAINT,
            Stroke::NONE,
        ));
        egui::Popup::menu(&a).show(|ui| {
            egui::ScrollArea::vertical()
                .max_height(265.)
                .show(ui, |ui| {
                    for (i, label) in options.iter().enumerate() {
                        if ui.selectable_label(prev == i, *label).clicked() {
                            self.set(id, i as f32);
                            ui.close();
                        }
                    }
                });
        });
        self.get(id) as usize != prev
    }

    fn dial(&mut self, ui: &mut Ui, r: Rect, id: usize, label: &str, col: Color32) {
        let spec = &self.specs[self.index(id)];
        let bi = matches!(
            id,
            10 | 12 | 14 | 24 | 27 | 37 | 114 | 116 | 118 | 120 | 121
        );
        self.dynamic(
            ui,
            r,
            id,
            col,
            rt::StudioParam {
                label: spec.name,
                default: spec.default,
                bipolar: bi,
                disabled: false,
                steps: 0,
            },
            label,
        )
    }
    fn dynamic(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        id: usize,
        col: Color32,
        meta: rt::StudioParam,
        label: &str,
    ) {
        let t = self.get(id);
        let diameter = (r.width() - 10.).min(r.height() - 22.).clamp(18., 48.);
        let center = pos2(r.center().x, r.top() + (r.height() - 13.) * 0.5);
        let b = Surface {
            origin: center,
            scale: 1.,
        };
        let name = if label.is_empty() { "—" } else { label };
        let val = if meta.bipolar {
            format!("{:+.0}%", 200. * t - 100.)
        } else {
            format!("{:.0}%", 100. * t)
        };
        let key = format!("rt-{}", self.index(id));
        if meta.disabled {
            ui.painter()
                .circle(center, diameter * 0.46, DARK, Stroke::new(1., EDGE));
            ui.painter().line_segment(
                [center - vec2(3., 0.), center + vec2(3., 0.)],
                Stroke::new(1., EDGE),
            );
        } else if let Some(v) = b.knob(
            ui,
            [0., 0.],
            diameter,
            "",
            col,
            &key,
            t,
            if meta.bipolar { 0.5 } else { 0. },
            format!("{name}  {val}"),
        ) {
            let v = if v < 0. {
                meta.default
            } else if meta.steps > 0 {
                (v * meta.steps as f32).round() / meta.steps as f32
            } else {
                v
            };
            self.set(id, v);
        }
        text(
            ui,
            Rect::from_min_size(r.left_bottom() - vec2(0., 13.), vec2(r.width(), 13.)),
            name,
            10.,
            if meta.disabled { EDGE } else { FAINT },
        );
    }
    fn slider(&mut self, ui: &mut Ui, r: Rect, id: usize, label: &str, col: Color32) {
        let track = r.shrink2(vec2(0., 10.)).translate(vec2(0., -3.));
        let action = ui.interact(
            r,
            ui.make_persistent_id(("rt-slide", self.index(id))),
            Sense::click_and_drag(),
        );
        if action.double_clicked() {
            self.set(id, self.specs[self.index(id)].default);
        } else if let Some(p) = action
            .interact_pointer_pos()
            .filter(|_| action.dragged() || action.clicked())
        {
            self.set(id, (track.bottom() - p.y) / track.height());
        }
        let value = self.get(id);
        let x = track.center().x;
        let y = track.bottom() - track.height() * value;
        let p = ui.painter();
        for k in 0..=10 {
            let yp = track.top() + k as f32 * track.height() / 10.;
            p.line_segment(
                [pos2(x - 10., yp), pos2(x + 10., yp)],
                Stroke::new(0.65, EDGE),
            );
        }
        p.vline(x, track.y_range(), Stroke::new(6., DARK));
        p.vline(x, y..=track.bottom(), Stroke::new(2., col));
        let cap = Rect::from_center_size(pos2(x, y), vec2((r.width() - 3.).min(27.), 12.));
        p.rect_filled(cap.expand(1.), 3., Color32::BLACK);
        paint_vgrad(ui, cap, Color32::from_rgb(113, 126, 149), EDGE);
        p.hline(cap.x_range(), y, Stroke::new(1.5, col));
        text(
            ui,
            Rect::from_min_size(r.left_bottom() - vec2(0., 12.), vec2(r.width(), 12.)),
            label,
            10.,
            INK,
        );
        action.on_hover_text(format!(
            "{}  {:.1}%",
            self.specs[self.index(id)].name,
            value * 100.
        ));
    }
}

fn text(ui: &Ui, r: Rect, value: &str, size: f32, col: Color32) {
    let p = ui.painter_at(r);
    let mut job =
        egui::text::LayoutJob::simple_singleline(value.to_owned(), FontId::proportional(size), col);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    p.galley(r.center() - g.size() * 0.5, g, col);
}
fn button(
    ui: &mut Ui,
    r: Rect,
    key: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    lit: bool,
    col: Color32,
) -> bool {
    let response = ui.interact(r, ui.make_persistent_id(("rt-button", key)), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 5., if lit { col.gamma_multiply(0.19) } else { DARK });
    p.rect_stroke(
        r,
        5.,
        Stroke::new(1., if lit || response.hovered() { col } else { EDGE }),
        egui::StrokeKind::Inside,
    );
    text(ui, r.shrink(2.), label, 11., if lit { col } else { INK });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn panel(ui: &Ui, r: Rect, label: &str, col: Color32) {
    let p = ui.painter();
    p.rect_filled(
        r.translate(vec2(0., 2.)),
        7.,
        Color32::from_black_alpha(120),
    );
    p.rect_filled(r, 7., Color32::from_rgb(21, 26, 35));
    p.rect_stroke(r, 7., Stroke::new(1., EDGE), egui::StrokeKind::Inside);
    paint_vgrad(
        ui,
        Rect::from_min_size(r.min + vec2(2., 2.), vec2(r.width() - 4., 27.)),
        Color32::from_rgb(36, 43, 55),
        Color32::from_rgb(25, 31, 42),
    );
    p.hline(r.x_range(), r.top() + 30., Stroke::new(1., DARK));
    let center = r.min + vec2(11., 15.);
    p.circle_filled(center, 6., col.gamma_multiply(0.11));
    p.circle_filled(center, 2.8, col);
    p.text(
        center + vec2(8., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.),
        INK,
    );
}

fn cell(r: Rect, i: usize, n: usize) -> Rect {
    let w = r.width() / n as f32;
    Rect::from_min_size(r.min + vec2(i as f32 * w, 0.), vec2(w, r.height()))
}
fn area(r: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(r.min + vec2(x, y), vec2(w, h))
}
fn glass(ui: &Ui, r: Rect) {
    let p = ui.painter();
    p.rect_filled(r.expand(1.), 5., Color32::BLACK);
    paint_vgrad(ui, r, Color32::from_rgb(15, 23, 34), DARK);
    for i in 1..16 {
        p.vline(
            r.left() + r.width() * i as f32 / 16.,
            r.y_range(),
            Stroke::new(0.6, Color32::from_white_alpha(16)),
        );
    }
    for i in 1..6 {
        p.hline(
            r.x_range(),
            r.top() + r.height() * i as f32 / 6.,
            Stroke::new(0.6, Color32::from_white_alpha(16)),
        );
    }
    p.hline(r.x_range(), r.center().y, Stroke::new(0.8, EDGE));
}
fn trace(ui: &Ui, r: Rect, col: Color32, sample: impl Fn(f32) -> f32) {
    let p = ui.painter_at(r);
    let n = (r.width() as usize).clamp(120, 640);
    let pts: Vec<_> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            pos2(
                r.left() + 3. + (r.width() - 6.) * t,
                r.center().y - r.height() * 0.41 * sample(t).clamp(-1., 1.),
            )
        })
        .collect();
    let mut fill = egui::epaint::Mesh::default();
    for (i, &point) in pts.iter().enumerate() {
        fill.colored_vertex(point, col.gamma_multiply(0.23));
        fill.colored_vertex(pos2(point.x, r.center().y), col.gamma_multiply(0.015));
        let j = i as u32 * 2;
        if j > 0 {
            fill.add_triangle(j - 2, j - 1, j);
            fill.add_triangle(j - 1, j, j + 1);
        }
    }
    p.add(Shape::mesh(fill));
    for (w, color) in [
        (7., col.gamma_multiply(0.10)),
        (3.8, col.gamma_multiply(0.25)),
        (1.6, col),
        (0.65, Color32::from_white_alpha(100)),
    ] {
        p.add(Shape::line(pts.clone(), Stroke::new(w, color)));
    }
}
fn osc_wave(kind: usize, shape: f32, x: f32) -> f32 {
    let t = x.fract();
    let phase = TAU * t;
    let saw = 1. - 2. * t;
    let sq = if t < 0.5 { 1. } else { -1. };
    match kind {
        0 => {
            if shape < 0. {
                saw * (1. + shape) - sq * shape
            } else {
                saw * (1. - shape) + (1. - 2. * (t * 2.).fract()) * shape
            }
        }
        1 => phase.sin(),
        2 => (phase + 0.9 * (phase * 2.).sin() * (0.4 + 0.6 * shape.abs())).sin(),
        3 => ((t * 12.).floor() * 12.9898 + 3.1).sin() * 0.9,
        4 => 0.25 * (phase * 7.).sin() * phase.sin(),
        5 => (phase + 1.6 * (phase * 3.).sin() + 0.6 * (phase * 5.).sin()).sin(),
        6 => (phase + 2.2 * (phase * 2.).sin()).sin(),
        7 => {
            let u = (t - 0.5) * 10. * PI;
            if u == 0. {
                1.
            } else {
                u.sin() / u * ((t - 0.5) * PI).cos().powi(2)
            }
        }
        8 => saw * 0.7 + sq * 0.3,
        9 => (-3. * t).exp() * (3. * phase).sin() * (1. + 0.3 * (11. * phase).sin()),
        10 => ((1. - 4. * (t - 0.5).abs()) * (1.5 + 2. * shape.abs()) * PI / 2.).sin(),
        _ => (saw * 4.).round() / 4.,
    }
}

fn oscillator(c: &mut Controls<'_>, ui: &mut Ui, r: Rect, i: usize) {
    let col = [CYAN, VIOLET, TEAL][i];
    panel(ui, r, ["Osc 1", "Osc 2", "Osc 3"][i], col);
    let w = r.width();
    let extra = rt::EXTRA_BASE + i * 8;
    for (x, dir, label) in [(62., -1., "−"), (120., 1., "+")] {
        if button(
            ui,
            area(r, x, 5., 18., 21.),
            ("oct", i, label),
            label,
            false,
            col,
        ) {
            c.set(extra, c.get(extra) + dir);
        }
    }
    text(
        ui,
        area(r, 80., 4., 40., 23.),
        &format!("Oct {:+.0}", c.get(extra)),
        10.,
        INK,
    );
    let model = 9 + i * 2;
    let reset = c.select(ui, area(r, 142., 4., w - 148., 22.), model, OSC);
    let kind = c.get(model) as i32;
    let id = ui.make_persistent_id(("rt-osc", i, c.scene, kind));
    let meta = ui
        .data(|d| d.get_temp::<[rt::StudioParam; 7]>(id))
        .unwrap_or_else(|| {
            let m = rt::osc_controls(c.scene, i, kind);
            ui.data_mut(|d| d.insert_temp(id, m));
            m
        });
    if reset {
        for (j, v) in meta.iter().enumerate() {
            c.set(extra + 1 + j, v.default);
        }
    }
    let scope = area(r, 8., 36., w - 16., 49.);
    glass(ui, scope);
    let p0 = c.get(extra + 1);
    trace(ui, scope, col, |x| {
        osc_wave(
            kind as usize,
            if meta[0].bipolar { p0 * 2. - 1. } else { p0 },
            2. * x,
        )
    });
    let top = area(r, 4., 90., w - 8., 54.);
    let bottom = area(r, 4., 145., w - 8., 54.);
    c.dial(ui, cell(top, 0, 4), model + 1, "Pitch", col);
    for (j, &m) in meta.iter().enumerate() {
        c.dynamic(
            ui,
            cell(if j < 3 { top } else { bottom }, (j + 1) % 4, 4),
            extra + 1 + j,
            col,
            m,
            m.label,
        );
    }
}
fn mixer(c: &mut Controls<'_>, ui: &mut Ui, r: Rect) {
    panel(ui, r, "Mixer", GREEN);
    c.select(ui, area(r, r.width() - 113., 4., 106., 22.), 15, FM);
    let row = area(r, 6., 42., r.width() - 12., 113.);
    for (i, (id, label)) in [
        (17, "Osc 1"),
        (18, "Osc 2"),
        (19, "Osc 3"),
        (104, "1 × 2"),
        (105, "2 × 3"),
        (20, "Noise"),
    ]
    .into_iter()
    .enumerate()
    {
        let track = cell(row, i, 6);
        c.slider(ui, track, id, label, GREEN);
        let mute = 106 + i;
        let on = c.get(mute) > 0.;
        let led = Rect::from_center_size(track.center_bottom() + vec2(0., 15.), vec2(23., 17.));
        if button(ui, led, ("mute", mute), "M", on, CORAL) {
            c.set(mute, if on { 0. } else { 1. });
        }
    }
    let rect = area(r, 11., r.height() - 23., r.width() - 22., 17.);
    let a = ui.interact(
        rect,
        ui.make_persistent_id("rt-fm"),
        Sense::click_and_drag(),
    );
    if let Some(p) = a
        .interact_pointer_pos()
        .filter(|_| a.clicked() || a.dragged())
    {
        c.set(16, (p.x - rect.left()) / rect.width());
    }
    ui.painter().rect_filled(rect, 4., DARK);
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width() * c.get(16), rect.height())),
        4.,
        GREEN.gamma_multiply(0.28),
    );
    text(
        ui,
        rect,
        &format!("FM Depth  {:.0}%", 100. * c.get(16)),
        10.,
        INK,
    );
}
fn filters(c: &mut Controls<'_>, ui: &mut Ui, r: Rect) {
    panel(ui, r, "Filters", GOLD);
    c.select(ui, area(r, r.width() - 107., 4., 100., 22.), 21, ROUTES);
    let wide = r.width() >= 370.;
    let w = (r.width() - 12.) / if wide { 3. } else { 2. };
    for (i, col) in [GOLD, CYAN, CORAL].into_iter().enumerate() {
        let sub = if !wide && i == 2 {
            area(r, 6., 221., 2. * w, 68.)
        } else {
            area(r, 6. + i as f32 * w, 33., w, 174.)
        };
        let inline = !wide && i == 2;
        let x = if inline { w } else { 0. };
        text(
            ui,
            area(sub, 0., 1., w, 16.),
            ["Filter 1", "Filter 2", "Shaper"][i],
            11.,
            col,
        );
        c.select(
            ui,
            area(sub, 4., 20., w - 8., 22.),
            [112, 113, 115][i],
            if i == 2 {
                &rt::WST_NAMES
            } else {
                &rt::FILTER_TYPE_NAMES
            },
        );
        let controls: &[(usize, &str)] = match i {
            0 => &[(22, "Cutoff"), (23, "Res"), (24, "Env Amt")],
            1 => &[(25, "Cutoff"), (26, "Res"), (114, "Env Amt")],
            _ => &[(27, "Drive"), (116, "Feedback")],
        };
        for (j, &(id, name)) in controls.iter().enumerate() {
            let y = if inline {
                0.
            } else if j == 2 {
                109.
            } else {
                46.
            };
            let row = area(sub, x, y, w, 60.);
            c.dial(
                ui,
                if j == 2 { row } else { cell(row, j, 2) },
                id,
                name,
                col,
            );
        }
    }
}

fn envelope(c: &Controls<'_>, base: usize, t: f32) -> f32 {
    let seconds = |offset| (13. * c.get(base + offset) - 8.).exp2();
    let (a, d, s, r) = (seconds(0usize), seconds(1), c.get(base + 2), seconds(3));
    let time = t * (a + d + 0.35 + r);
    let decay = |t: f32| (-4. * t).exp() * (1. - t);
    let v = if time < a {
        (time / a).powf(0.6)
    } else if time < a + d {
        s + (1. - s) * decay((time - a) / d)
    } else if time < a + d + 0.35 {
        s
    } else {
        s * decay((time - a - d - 0.35) / r)
    };
    v * 2. - 1.
}
fn env(c: &mut Controls<'_>, ui: &mut Ui, r: Rect, i: usize) {
    let base = 28 + 4 * i;
    let col = [GOLD, PINK][i];
    panel(ui, r, ["Amp Envelope", "Filter Envelope"][i], col);
    let scope = area(r, 8., 37., r.width() - 16., 48.);
    glass(ui, scope);
    trace(ui, scope, col, |t| envelope(c, base, t));
    for (j, label) in ["A", "D", "S", "R"].iter().enumerate() {
        c.slider(
            ui,
            cell(area(r, 7., 93., r.width() - 14., r.height() - 101.), j, 4),
            base + j,
            label,
            col,
        );
    }
}

fn lfo(c: &mut Controls<'_>, ui: &mut Ui, r: Rect) {
    panel(ui, r, "LFO 1", CYAN);
    c.select(ui, area(r, r.width() - 103., 4., 97., 22.), 117, LFO);
    let preview = area(r, 8., 38., r.width() - 16., r.height() - 117.);
    glass(ui, preview);
    let shape = c.get(117) as usize;
    let deform = c.get(118) * 2. - 1.;
    let amount = c.get(37) * 2. - 1.;
    trace(ui, preview, CYAN, |v| {
        let x = 2. * v;
        let t = x.fract();
        let wave = match shape {
            0 => (TAU * t).sin(),
            1 => 1. - 4. * (t - 0.5).abs(),
            2 => {
                if t < 0.5 + deform * 0.45 {
                    1.
                } else {
                    -1.
                }
            }
            3 => 1. - 2. * t,
            4 => {
                let k = (x * 8.).floor();
                (k * 78.233).sin() * (k * 1.7).cos()
            }
            5 => ((x * 8.).floor() * 12.9898 + 1.).sin() * 0.9,
            6 => {
                if x < 0.15 {
                    x / 0.15
                } else if x < 0.45 {
                    1. - (x - 0.15) * 1.2
                } else {
                    (0.64 - (x - 1.5).max(0.) * 1.3).max(0.)
                }
            }
            7 => [
                1., 0.4, 0.7, -0.2, 0.9, 0.1, -0.5, 0.3, 0.8, -0.6, 0.2, 0.5, -0.3, 0.6, 0., -0.8,
            ][(t * 16.) as usize],
            _ => (TAU * t).sin() * (3. * TAU * t).cos(),
        };
        wave * amount
    });
    let row = area(r, 4., r.height() - 73., r.width() - 8., 67.);
    for (i, (id, name)) in [(36, "Rate"), (37, "Amount"), (118, "Deform")]
        .into_iter()
        .enumerate()
    {
        c.dial(ui, cell(row, i, 3), id, name, CYAN);
    }
}
fn macros(c: &mut Controls<'_>, ui: &mut Ui, r: Rect) {
    panel(ui, r, "Macros", PINK);
    text(
        ui,
        area(r, r.width() - 142., 3., 136., 24.),
        "Shared by both scenes",
        10.,
        FAINT,
    );
    let height = (r.height() - 42.) / 2.;
    for (i, col) in [GOLD, CYAN, VIOLET, PINK, GREEN, TEAL, CORAL, GOLD]
        .into_iter()
        .enumerate()
    {
        c.dial(
            ui,
            cell(
                area(
                    r,
                    6.,
                    36. + height * (i / 4) as f32,
                    r.width() - 12.,
                    height,
                ),
                i % 4,
                4,
            ),
            i + 1,
            &format!("Macro {}", i + 1),
            col,
        );
    }
}
fn effect(c: &mut Controls<'_>, ui: &mut Ui, r: Rect, slot: usize) {
    let base = rt::FX_BASE + slot * rt::FX_STRIDE;
    panel(
        ui,
        r,
        ["Insert A1", "Insert A2", "Send 1", "Send 2"][slot],
        VIOLET,
    );
    let reset = c.select(ui, area(r, 86., 4., r.width() - 92., 22.), base, FX);
    let kind = c.get(base) as i32;
    let id = ui.make_persistent_id(("rt-fx", kind));
    let meta = ui
        .data(|d| d.get_temp::<[rt::StudioParam; 12]>(id))
        .unwrap_or_else(|| {
            let m = rt::fx_controls(kind);
            ui.data_mut(|d| d.insert_temp(id, m));
            m
        });
    if reset {
        for (j, m) in meta.iter().enumerate() {
            c.set(base + j + 1, m.default);
        }
    }
    let row = area(r, 5., 36., r.width() - 10., 61.);
    let n = if slot < 2 { 4 } else { 3 };
    if kind == 0 {
        text(ui, row, "Empty slot · choose an effect", 11., FAINT);
    } else {
        for (j, (i, &m)) in meta
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.label.is_empty())
            .take(n)
            .enumerate()
        {
            c.dynamic(ui, cell(row, j, n), base + 1 + i, VIOLET, m, m.label);
        }
    }
    if slot >= 2 {
        let row = row.translate(vec2(0., 64.));
        c.dial(ui, cell(row, 0, 2), 41 + slot - 2, "Send", GOLD);
        c.dial(ui, cell(row, 1, 2), 43 + slot - 2, "Return", GOLD);
    }
    if kind != 0 {
        let expand = area(r, r.width() - 19., r.height() - 19., 16., 16.);
        let response = ui.interact(
            expand,
            ui.make_persistent_id(("rt-all-fx", slot)),
            Sense::click(),
        );
        text(ui, expand, "+", 15., VIOLET);
        egui::Popup::menu(&response).show(|ui| {
            ui.label(FX[kind as usize]);
            for (j, m) in meta.iter().enumerate().filter(|(_, m)| !m.label.is_empty()) {
                let id = base + j + 1;
                let mut v = c.get(id);
                if ui
                    .add_enabled(
                        !m.disabled,
                        egui::Slider::new(&mut v, 0.0..=1.0).text(m.label),
                    )
                    .changed()
                {
                    if m.steps > 0 {
                        v = (v * m.steps as f32).round() / m.steps as f32;
                    }
                    c.set(id, v);
                }
            }
        });
    }
}

use std::sync::{mpsc, Arc, OnceLock};
#[derive(Clone, Default, PartialEq)]
struct Patch {
    values: Vec<f32>,
    preset: usize,
    note: u8,
    bend: f32,
    modulation: f32,
}
#[derive(Clone, Default)]
struct Preview {
    samples: Vec<f32>,
    peaks: [f32; 2],
}
fn render(engine: &mut dyn moan_symp::SympInstrument, p: &Patch) -> Preview {
    use moan_symp::{SympEvent, SympEventKind::*};
    engine.load_preset(p.preset);
    for (i, &value) in p.values.iter().enumerate() {
        engine.set_param(i as u32, value);
    }
    let mut l = vec![0.; 6144];
    let mut r = l.clone();
    let events = [
        PitchBend {
            semitones: 2. * p.bend,
        },
        ControlChange {
            cc: 1,
            value: p.modulation,
        },
        NoteOn {
            note: p.note,
            velocity: 0.8,
        },
    ]
    .map(|kind| SympEvent {
        sample_offset: 0,
        kind,
    });
    engine.process(&events, &mut l, &mut r);
    let peak = |wave: &[f32]| wave.iter().map(|s| s.abs()).fold(0., f32::max);
    let peaks = [peak(&l), peak(&r)];
    let start = (2049..5000)
        .find(|&i| l[i - 1] < 0. && l[i] >= 0.)
        .unwrap_or(2048);
    let samples = l[start..start + 1024]
        .iter()
        .map(|v| if v.is_finite() { *v } else { 0. })
        .collect();
    Preview { samples, peaks }
}
struct Job {
    ctx: egui::Context,
    id: egui::Id,
    patch: Arc<Patch>,
}
// A bounded worker keeps preset decoding, effect allocation and preview DSP
// off the editor thread. It never touches the live track instrument.
fn preview(ui: &Ui, c: &Controls<'_>, deck: &FreyjaDeck) -> Arc<Preview> {
    static WORKER: OnceLock<Option<mpsc::SyncSender<Job>>> = OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Job>(1);
        std::thread::Builder::new()
            .name("riptide-preview".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let mut engine = rt::Riptide::with_library(48000.);
                while let Ok(job) = rx.recv() {
                    engine.synth_mut().all_sound_off();
                    let result = Arc::new(render(&mut engine, &job.patch));
                    job.ctx.data_mut(|d| {
                        if d.get_temp::<Arc<Patch>>(job.id).as_deref() == Some(job.patch.as_ref()) {
                            d.insert_temp(job.id.with("wave"), result);
                        }
                    });
                    job.ctx.request_repaint();
                }
            })
            .ok()
            .map(|_| tx)
    });
    let id = ui.make_persistent_id("rt-preview");
    let preset = ui
        .data(|d| d.get_temp::<usize>(egui::Id::unique("riptide_preset_index")))
        .unwrap_or(0);
    let note = deck.note.unwrap_or(60);
    let old = ui.data(|d| d.get_temp::<Arc<Patch>>(id));
    if !old.is_some_and(|p| {
        p.preset == preset
            && p.note == note
            && p.values.as_slice() == c.values
            && p.bend == deck.bend
            && p.modulation == deck.modulation
    }) {
        if let Some(sender) = tx {
            let patch = Arc::new(Patch {
                values: c.values.to_vec(),
                preset,
                note,
                bend: deck.bend,
                modulation: deck.modulation,
            });
            let job = Job {
                ctx: ui.ctx().clone(),
                id,
                patch: patch.clone(),
            };
            ui.data_mut(|d| match sender.try_send(job) {
                Ok(()) => {
                    d.insert_temp(id, patch);
                }
                Err(mpsc::TrySendError::Full(_)) => (),
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    d.insert_temp(id, patch);
                }
            });
        }
    }
    ui.data(|d| d.get_temp::<Arc<Preview>>(id.with("wave")))
        .unwrap_or_default()
}

fn filter_response(name: &str, cut: f32, q: f32, t: f32) -> f32 {
    let x = 20. * 1000f32.powf(t) / (440. * ((cut * 130. - 60.) / 12.).exp2());
    let slope = if ["24", "4-Pole", "Ladder", "Diode"]
        .iter()
        .any(|s| name.contains(s))
    {
        2
    } else {
        1
    };
    let peak = 1. + q * q * 7. * (-(3. * x.log2()).powi(2)).exp();
    let m = if name.contains("HP") || name.contains("Highpass") {
        (x * x / (1. + x * x)).powi(slope) * peak
    } else if name.starts_with("BP") || name.contains("Band") {
        2. * x / (1. + x * x) * peak
    } else if name.starts_with("N ") || name.contains("Notch") {
        (1. - x * x).abs() / ((1. - x * x).powi(2) + (x / (0.5 + q)).powi(2)).sqrt()
    } else if name.contains("Comb") {
        0.55 + 0.45 * (TAU * x).cos() * (0.4 + q * 0.6)
    } else if name.contains("AP") || name.contains("Allpass") {
        1.
    } else {
        (1. / (1. + x * x)).powi(slope) * peak
    };
    m.clamp(0., 1.6) * 1.25 - 1.
}
fn display(ui: &mut Ui, c: &Controls<'_>, r: Rect, p: &Preview) {
    panel(ui, r, "", GOLD);
    let id = ui.make_persistent_id("rt-tab");
    let mut tab = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or_default();
    for (i, (title, x, w)) in [
        ("Scope", 20., 53.),
        ("Filter", 77., 51.),
        ("Envelopes", 132., 77.),
    ]
    .into_iter()
    .enumerate()
    {
        if button(
            ui,
            area(r, x, 4., w, 22.),
            ("tab", i),
            title,
            i == tab,
            GOLD,
        ) {
            tab = i;
            ui.data_mut(|d| d.insert_temp(id, i));
        }
    }
    if r.width() > 362. {
        text(
            ui,
            area(r, r.width() - 152., 3., 148., 24.),
            "PATCH PREVIEW · 48 kHz",
            10.,
            GOLD,
        );
    }
    let graph = area(r, 8., 37., r.width() - 16., r.height() - 45.);
    glass(ui, graph);
    match tab {
        1 => {
            for (i, col) in [GOLD, CYAN].into_iter().enumerate() {
                let name = rt::FILTER_TYPE_NAMES
                    .get(c.get(112 + i) as usize)
                    .copied()
                    .unwrap_or("Off");
                if name != "Off" {
                    trace(ui, graph, col, |t| {
                        filter_response(name, c.get([22, 25][i]), c.get([23, 26][i]), t)
                    });
                }
            }
        }
        2 => {
            for (i, col) in [GOLD, PINK].into_iter().enumerate() {
                trace(ui, graph, col, |t| envelope(c, 28 + 4 * i, t));
            }
        }
        _ => {
            if !p.samples.is_empty() {
                let gain = 0.9 / p.peaks[0].max(0.01);
                trace(ui, graph, GOLD, |t| {
                    gain * p.samples[(t * (p.samples.len() - 1) as f32) as usize]
                });
            }
        }
    }
}

fn master(ui: &mut Ui, c: &mut Controls<'_>, r: Rect, p: &Preview) {
    panel(ui, r, "Master", GOLD);
    let tall = r.height() > 300.;
    let w = if tall { r.width() } else { r.width() - 108. };
    for (i, (key, label)) in [(119, "Scene Vol"), (120, "Pan"), (121, "Width")]
        .into_iter()
        .enumerate()
    {
        c.dial(
            ui,
            cell(area(r, 2., 36., w - 4., 64.), i, 3),
            key,
            label,
            GOLD,
        );
    }
    c.dial(ui, area(r, 12., 110., w - 24., 68.), 38, "Drift", GOLD);
    let y = if tall { 195. } else { 39. };
    let x = if tall { r.width() / 2. - 50. } else { w + 6. };
    let h = r.height() - y - 13.;
    c.slider(ui, area(r, x, y, 41., h), 0, "Volume", GOLD);
    let meter = area(r, x + 51., y, 43., h - 11.);
    glass(ui, meter);
    let n = (h / 7.) as usize;
    for (j, &peak) in p.peaks.iter().enumerate() {
        for i in 0..n {
            let t = i as f32 / n as f32;
            let col = if t > 0.9 {
                CORAL
            } else if t > 0.7 {
                GOLD
            } else {
                GREEN
            };
            ui.painter().rect_filled(
                area(
                    meter,
                    4. + j as f32 * 19.,
                    meter.height() * (1. - t) - 5.,
                    16.,
                    3.2,
                ),
                1.,
                if peak.sqrt() > t { col } else { EDGE },
            );
        }
    }
}
fn header(c: &mut Controls<'_>, ui: &mut Ui, r: Rect, deck: &mut FreyjaDeck, preset: &str) -> bool {
    let w = r.width();
    let narrow = w < 760.;
    let tiny = w < 398.;
    let line = if narrow { 40. } else { 0. };
    if button(
        ui,
        area(r, 2., 4., 55., 27.),
        "library",
        "Library",
        false,
        GOLD,
    ) {
        deck.browse = true;
    }
    if !tiny {
        let line: Vec<_> = (0..=32)
            .map(|j| r.min + vec2(66. + j as f32 * 0.77, 18. - 4. * (j as f32 * 0.3).sin()))
            .collect();
        ui.painter().add(Shape::line(line, Stroke::new(1.7, GOLD)));
        text(ui, area(r, 94., 1., 81., 32.), "R I P T I D E", 13., INK);
    }
    let x = if tiny { 62. } else { 180. };
    let end = if narrow { w } else { w - 355. };
    if button(ui, area(r, x, 3., 22., 29.), "prev", "‹", false, GOLD) {
        deck.previous = true;
    }
    if button(
        ui,
        area(r, x + 24., 3., end - x - 48., 29.),
        "preset",
        preset,
        true,
        GOLD,
    ) {
        deck.browse = true;
    }
    if button(
        ui,
        area(r, end - 22., 3., 22., 29.),
        "next",
        "›",
        false,
        GOLD,
    ) {
        deck.next = true;
    }
    let left = if narrow { 2. } else { end + 7. };
    let scene_w = if tiny { 38. } else { 62. };
    for i in 0..2 {
        if button(
            ui,
            area(r, left + i as f32 * (scene_w + 3.), line + 4., scene_w, 26.),
            ("scene", i),
            if tiny {
                ["A", "B"][i]
            } else {
                ["Scene A", "Scene B"][i]
            },
            i == c.scene,
            GOLD,
        ) {
            c.set(SCENE_SELECT, i as f32);
            c.scene = i;
        }
    }
    let sel = left + 2. * (scene_w + 3.);
    c.select(ui, area(r, sel, line + 4., w - sel - 110., 26.), 40, MODES);
    c.dial(
        ui,
        area(r, w - 105., line - 2., 46., 44.),
        39,
        "Glide",
        GOLD,
    );
    button(
        ui,
        area(r, w - 54., line + 4., 52., 26.),
        "panic",
        "Panic",
        false,
        CORAL,
    )
}

fn deck(ui: &mut Ui, r: Rect, d: &mut FreyjaDeck) {
    let b = Surface {
        origin: r.min,
        scale: 1.,
    };
    let w = r.width();
    for (i, (x, label)) in [(4., "Pitch"), (31., "Mod")].into_iter().enumerate() {
        let rect = area(r, x, 5., 22., 71.);
        let a = ui.interact(rect, ui.make_persistent_id(("rt-wheel", i)), Sense::drag());
        let value = if i == 0 {
            &mut d.bend
        } else {
            &mut d.modulation
        };
        if a.drag_stopped() && i == 0 {
            *value = 0.;
        } else if let Some(m) = a.interact_pointer_pos().filter(|_| a.dragged()) {
            let t = ((rect.bottom() - m.y) / rect.height()).clamp(0., 1.);
            *value = if i == 0 { 2. * t - 1. } else { t };
        }
        paint_vgrad(ui, rect, EDGE, DARK);
        let t = if i == 0 { (*value + 1.) / 2. } else { *value };
        for j in 0..15 {
            ui.painter().rect_filled(
                area(rect, 2., 4. + 4.5 * j as f32, 18., 1.5),
                1.,
                Color32::from_white_alpha(30),
            );
        }
        ui.painter()
            .rect_filled(area(rect, 2., 66. - 64. * t, 18., 2.5), 1., GOLD);
        text(ui, area(r, x - 2., 77., 26., 14.), label, 9., FAINT);
    }
    let id = ui.make_persistent_id("rt-oct");
    let mut octave = ui.data(|data| data.get_temp::<i32>(id)).unwrap_or(1);
    for (i, (title, delta)) in [("−", -1), ("+", 1)].into_iter().enumerate() {
        if button(
            ui,
            area(r, w - 30., 4. + 60. * i as f32, 28., 26.),
            ("rt-shift", i),
            title,
            false,
            GOLD,
        ) {
            // Limit the top octave to keep all 49 keys inside MIDI 0..127.
            octave = (octave + delta).clamp(-2, 3);
            ui.data_mut(|data| data.insert_temp(id, octave));
        }
    }
    text(
        ui,
        area(r, w - 30., 33., 28., 24.),
        &format!("C{}", octave + 2),
        11.,
        GOLD,
    );
    keyboard(b.shifted(59., 4.), ui, d, octave, w - 95., 86.);
}

fn layout(inner: f32) -> ([Rect; 15], f32) {
    let mut frames = [Rect::NOTHING; 15];
    let desktop = inner >= 1200.;
    let content = if desktop { inner - 182. } else { inner };
    let split = content >= 410.;
    let first = if inner < 760. { 87. } else { 52. };
    let mut y = first;
    let mut row = |idx: &[(usize, f32)], height: f32| {
        let mut x = 8.;
        for &(slot, portion) in idx {
            let width = (content + 8.) * portion - 8.;
            frames[slot] = Rect::from_min_size(pos2(x, y), vec2(width, height));
            x += width + 8.;
        }
        y += height + 8.;
    };
    row(&[(0, 1.)], 150.);
    if desktop {
        row(&[(1, 1. / 3.), (2, 1. / 3.), (3, 1. / 3.)], 211.);
        row(&[(4, 0.25), (5, 0.5), (6, 0.25)], 211.);
        row(&[(7, 0.25), (8, 0.25), (9, 0.5)], 184.);
    } else {
        if split {
            row(&[(1, 0.5), (2, 0.5)], 211.);
            row(&[(3, 0.5), (4, 0.5)], 211.);
        } else {
            for i in 1..=4 {
                row(&[(i, 1.)], 211.);
            }
        }
        if content >= 566. {
            row(&[(5, 2. / 3.), (6, 1. / 3.)], 211.);
        } else {
            row(&[(5, 1.)], if content < 370. { 300. } else { 211. });
            row(&[(6, 1.)], 185.);
        }
        if split {
            row(&[(7, 0.5), (8, 0.5)], 184.);
        } else {
            for i in 7..=8 {
                row(&[(i, 1.)], 184.);
            }
        }
        row(&[(9, 1.)], 184.);
    }
    if content >= 850. {
        row(&[(10, 0.25), (11, 0.25), (12, 0.25), (13, 0.25)], 172.);
    } else if split {
        row(&[(10, 0.5), (11, 0.5)], 109.);
        row(&[(12, 0.5), (13, 0.5)], 172.);
    } else {
        for i in 10..=13 {
            row(&[(i, 1.)], if i < 12 { 109. } else { 172. });
        }
    }
    if !desktop {
        row(&[(14, 1.)], 192.);
    }
    if desktop {
        frames[14] = Rect::from_min_size(pos2(16. + content, first), vec2(174., y - first - 8.));
    }
    (frames, y)
}

pub(super) fn draw(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32], preset: &str) -> bool {
    let mut c = Controls {
        specs,
        scene: (values[SCENE_SELECT] as usize).min(1),
        values,
        changed: false,
    };
    let width = ui.available_width().max(280.);
    let inner = width - 16.;
    let (frames, y) = layout(inner);
    let (r, _) = ui.allocate_exact_size(vec2(width, y + 105.), Sense::hover());
    ui.painter().rect_filled(r, 6., DARK);
    let f = frames.map(|v| v.translate(r.min.to_vec2()));
    let bridge = egui::Id::unique("freyja_deck");
    let mut d = ui
        .data(|data| data.get_temp::<FreyjaDeck>(bridge))
        .unwrap_or_default();
    let panic = header(
        &mut c,
        ui,
        area(r, 8., 4., inner, if inner < 760. { 83. } else { 45. }),
        &mut d,
        preset,
    );
    for i in 0..3 {
        oscillator(&mut c, ui, f[1 + i], i);
    }
    mixer(&mut c, ui, f[4]);
    filters(&mut c, ui, f[5]);
    lfo(&mut c, ui, f[6]);
    for i in 0..2 {
        env(&mut c, ui, f[7 + i], i);
    }
    macros(&mut c, ui, f[9]);
    for i in 0..4 {
        effect(&mut c, ui, f[10 + i], i);
    }
    deck(ui, area(r, 8., y, inner, 94.), &mut d);
    if panic {
        d.note = None;
        d.bend = 0.;
        d.modulation = 0.;
        ui.data_mut(|data| data.insert_temp(egui::Id::unique("riptide_panic"), true));
    }
    let sample = preview(ui, &c, &d);
    display(ui, &c, f[0], &sample);
    master(ui, &mut c, f[14], &sample);
    ui.data_mut(|data| data.insert_temp(bridge, d));
    c.changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use moan_symp::SympInstrument;

    #[test]
    fn responsive_panels_and_scene_input() {
        let engine = rt::Riptide::new(48000.);
        let specs = engine.param_specs();
        assert_eq!(specs.len(), rt::PARAM_COUNT);
        for width in [300., 450., 600., 940., 1440.] {
            let mut values = specs
                .iter()
                .map(|s| engine.get_param(s.id))
                .collect::<Vec<_>>();
            let orig = values.clone();
            let (frames, y) = layout(width - 16.);
            for (i, a) in frames.iter().enumerate() {
                assert!(a.width() > 0. && a.left() >= 0. && a.right() <= width && a.bottom() < y);
                for b in &frames[..i] {
                    assert!(!a.intersects(*b));
                }
            }
            let ctx = egui::Context::default();
            let frame = |values: &mut [f32], events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 3500.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        draw(ui, specs, values, "Init");
                        assert!(ui.min_rect().width() <= width + 0.1);
                    },
                );
                out.textures_delta.clear();
                for item in ctx.tessellate(out.shapes, out.pixels_per_point) {
                    if let egui::epaint::Primitive::Mesh(m) = item.primitive {
                        assert!(m.is_valid() && m.vertices.iter().all(|v| v.pos.is_finite()));
                    }
                }
            };
            frame(&mut values, vec![]);
            assert_eq!(values, orig);
            if width == 450. {
                let click = |values: &mut [f32], pos| {
                    for pressed in [true, false] {
                        frame(
                            values,
                            vec![
                                egui::Event::PointerMoved(pos),
                                egui::Event::PointerButton {
                                    pos,
                                    button: egui::PointerButton::Primary,
                                    pressed,
                                    modifiers: Default::default(),
                                },
                            ],
                        );
                    }
                };
                click(&mut values, pos2(106., 61.));
                assert_eq!(values[79], 1.);
                click(&mut values, frames[1].min + vec2(129., 15.));
                assert_eq!(values[122], orig[122] + 1.);
                click(
                    &mut values,
                    frames[4].min + vec2(6. + (frames[4].width() - 12.) / 12., 170.),
                );
                assert_ne!(values[148], orig[148]);
                assert_eq!(&values[80..122], &orig[80..122]);
                click(&mut values, pos2(416., 61.));
                assert_eq!(
                    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("riptide_panic"))),
                    Some(true)
                );
            }
        }
    }

    #[test]
    fn scope_samples_engine_output() {
        let mut engine = rt::Riptide::new(48000.);
        let p = render(
            &mut engine,
            &Patch {
                note: 60,
                ..Default::default()
            },
        );
        assert_eq!(p.samples.len(), 1024);
        assert!(p.peaks.iter().all(|p| p.is_finite() && *p > 0.));
    }
}
