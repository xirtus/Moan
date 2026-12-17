//! Shared die-cast controls. Only the moving pointer and the scale need vector geometry.
use super::*;
use egui::{Context, Id, TextureHandle, TextureOptions};

const PAPER: Color32 = Color32::from_rgb(242, 233, 212);
const ORANGE: Color32 = Color32::from_rgb(255, 135, 39);
const INK: Color32 = Color32::from_rgb(31, 30, 31);
const TEAL: Color32 = Color32::from_rgb(113, 201, 199);
const PLUM: Color32 = Color32::from_rgb(195, 171, 204);

fn texture(ui: &Ui, key: &'static str, make: impl FnOnce() -> egui::ColorImage) -> TextureHandle {
    let id = Id::unique(key);
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let t = ui.ctx().load_texture(key, make(), TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    t
}
pub(super) fn part(ui: &Ui, cell: u8, rect: Rect, tint: Color32) {
    let atlas = texture(ui, "symp-hardware", || {
        let png = image::load_from_memory(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/symp-hardware.png"
        )))
        .unwrap()
        .to_rgba8();
        egui::ColorImage::from_rgba_unmultiplied(
            [png.width() as usize, png.height() as usize],
            &png,
        )
    });
    let uv = if cell == 6 {
        Rect::from_min_max(pos2(0., 0.55), pos2(0.57, 0.94))
    } else {
        Rect::from_min_size(pos2(cell as f32 / 6., 0.), vec2(1. / 6., 0.5))
    };
    ui.painter().image(atlas.id(), rect, uv, tint);
}

pub(super) fn grain(ui: &Ui, r: Rect) {
    let grain = texture(ui, "symp-powder", || {
        let mut seed = 31415u32;
        let mut pixels = Vec::with_capacity(512 * 256);
        for _ in 0..512 * 256 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let a = (seed >> 28) as u8;
            pixels.push(if seed & 256 == 0 {
                Color32::from_black_alpha(a * 2)
            } else {
                Color32::from_white_alpha(a / 2)
            });
        }
        egui::ColorImage::new([512, 256], pixels)
    });
    ui.painter().image(
        grain.id(),
        r,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}
pub(crate) fn dial(ui: &Ui, c: Pos2, r: f32, tint: Color32, cap: Option<Color32>) {
    let rect = Rect::from_center_size(c, vec2(2.86 * r, 2.86 * r));
    part(ui, 0, rect, tint);
    if let Some(color) = cap {
        part(ui, 1, rect, color);
    }
}
pub(super) fn readout(spec: &ParamSpec, value: f32) -> String {
    if matches!(spec.name, "Algorithm" | "Filter Mode") && spec.min == 0. && spec.is_stepped {
        format!("{:02}", value.round() as i32 + 1)
    } else if spec.unit == "s" && value < 1. {
        format!("{:.0}ms", value * 1000.)
    } else if spec.is_stepped || spec.unit == "Hz" && value >= 100. {
        format!("{value:.0}{}", spec.unit)
    } else {
        format!("{value:.2}{}", spec.unit)
    }
}
fn text(ui: &Ui, p: Pos2, s: impl ToString, size: f32, col: Color32) {
    ui.painter()
        .text(p, Align2::CENTER_CENTER, s, FontId::proportional(size), col);
}
fn led(ui: &Ui, p: Pos2, on: bool) {
    if on {
        ui.painter()
            .circle_filled(p, 7., Color32::from_rgba_unmultiplied(251, 28, 8, 48));
    }
    part(
        ui,
        if on { 4 } else { 5 },
        Rect::from_center_size(p, vec2(11., 11.)),
        Color32::WHITE,
    );
}
fn key(ui: &Ui, id: Id, r: Rect, title: &str, color: Color32, on: bool) -> bool {
    let response = ui.interact(r, id, Sense::click());
    key_surface(ui, &response, r, title, color, on);
    response.clicked()
}
fn key_surface(ui: &Ui, response: &egui::Response, r: Rect, title: &str, color: Color32, on: bool) {
    let down = response.is_pointer_button_down_on();
    let face = r.translate(vec2(0., if down { 2. } else { 0. }));
    part(
        ui,
        2,
        face,
        if down {
            color.gamma_multiply(0.84)
        } else {
            color
        },
    );
    if on || response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            face,
            3.,
            Stroke::new(1., if on { PAPER } else { Color32::GRAY }),
            StrokeKind::Inside,
        );
    }
    text(ui, face.center() - vec2(0., 1.), title, 10., INK);
}
fn lcd(ui: &Ui, r: Rect, a: &str, b: &str, green: bool) {
    let (back, ink) = if green {
        (
            Color32::from_rgb(128, 217, 138),
            Color32::from_rgb(15, 46, 26),
        )
    } else {
        (Color32::from_rgb(71, 7, 9), Color32::from_rgb(255, 100, 77))
    };
    let g = ui.painter();
    g.rect_filled(r.expand(6.), 4., Color32::from_gray(12));
    g.rect_stroke(
        r.expand(6.),
        4.,
        Stroke::new(1., Color32::from_gray(98)),
        StrokeKind::Inside,
    );
    paint_vgrad(ui, r, back.gamma_multiply(0.72), back);
    for i in 0..(r.height() / 2.) as i32 {
        let y = r.top() + 2. * i as f32;
        g.line_segment(
            [pos2(r.left(), y), pos2(r.right(), y)],
            Stroke::new(0.6, Color32::from_black_alpha(24)),
        );
    }
    for (s, dy) in [(a, -10.), (b, 10.)] {
        let size = ((r.width() - 14.) / (s.chars().count().max(1) as f32 * 0.62)).min(15.);
        g.text(
            r.left_center() + vec2(7., dy),
            Align2::LEFT_CENTER,
            s,
            FontId::monospace(size),
            ink,
        );
    }
}
fn section(ui: &Ui, r: Rect, title: &str, ink: Color32) {
    let g = ui.painter();
    let mut path = vec![
        r.left_top() + vec2(9., 0.),
        r.left_top(),
        r.left_bottom(),
        r.right_bottom(),
        r.right_top(),
    ];
    let label = g.text(
        r.left_top() + vec2(13., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(10.),
        ink,
    );
    path.push(pos2(label.right() + 5., r.top()));
    g.add(Shape::line(path, Stroke::new(0.9, ink.gamma_multiply(0.7))));
}
fn brand(ui: &Ui, r: Rect, title: &str, color: Color32, ink: Color32) {
    let w = (r.width() * 0.69).min(132.);
    part(ui, 6, Rect::from_min_size(r.min, vec2(w, w * 0.23)), ink);
    let font = (r.width() / (0.66 * title.len() as f32)).min(21.);
    ui.painter().text(
        r.min + vec2(1., w * 0.23 + 3.),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(font),
        color,
    );
}
fn control(
    ui: &Ui,
    r: Rect,
    spec: &ParamSpec,
    val: &mut f32,
    cap: Color32,
    ink: Color32,
    radius: f32,
) -> bool {
    let color = KnobColors {
        cap: (cap != INK).then_some(cap),
        pointer: if cap.r() > 185 { INK } else { PAPER },
        ring_glow: if cap == INK {
            Color32::from_gray(146)
        } else {
            cap
        },
        tick: ink,
        label: ink,
        val_fg: ink,
    };
    draw_hw_knob(ui, r, spec, val, color, radius)
}
fn panel(ui: &mut Ui, back: Color32, h: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(660.), h), Sense::hover());
    paint_studio_chassis(
        ui,
        r,
        back,
        back.gamma_multiply(0.64),
        back.gamma_multiply(1.35),
        back.r() > 150,
    );
    r.shrink2(vec2(24., 20.))
}

pub(crate) mod dense;
mod rhythm_track;
pub(crate) use rhythm_track::rhythm_track;

pub(crate) const NOTES: [u8; 4] = [36, 38, 42, 46];
#[derive(Clone, Copy)]
struct Rhythm {
    lane: usize,
    steps: [u16; 4],
}
impl Default for Rhythm {
    fn default() -> Self {
        Self {
            lane: 0,
            steps: [0x1111, 0x1010, 0x5555, 0x4040],
        }
    }
}
pub(crate) fn pattern(ctx: &Context, id: &str) -> [u16; 4] {
    ctx.data(|d| {
        d.get_temp::<Rhythm>(Id::unique(("symp-rhythm", id)))
            .unwrap_or_default()
    })
    .steps
}
pub(super) fn rhythm(ui: &mut Ui, id: &str, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    // Scale paint and hit testing together for a tiled instrument. Keep the
    // original 320-point panel geometry and control labels in its own layer.
    let width = ui.available_width().max(1.);
    if width >= 720. {
        return rhythm_panel(ui, id, specs, values);
    }
    let scale = width / 720.;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 320. * scale), Sense::hover());
    let layer = egui::LayerId::new(ui.layer_id().order, ui.scope_id().with(("rhythm-fit", id)));
    let transform = egui::emath::TSTransform::new(rect.min.to_vec2(), scale);
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    ui.ctx().set_transform_layer(layer, transform);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .layer_id(layer)
            .max_rect(Rect::from_min_size(Pos2::ZERO, vec2(720., 320.))),
    );
    child.set_clip_rect(transform.inverse() * rect.intersect(ui.clip_rect()));
    rhythm_panel(&mut child, id, specs, values)
}

fn rhythm_panel(ui: &mut Ui, id: &str, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let dark = id.ends_with("808");
    let silver = id.ends_with("606");
    let back = if dark {
        Color32::from_rgb(54, 53, 52)
    } else if silver {
        Color32::from_rgb(207, 210, 211)
    } else {
        Color32::from_rgb(232, 225, 209)
    };
    let ink = if dark { PAPER } else { INK };
    let orange = if dark {
        ORANGE
    } else {
        Color32::from_rgb(166, 57, 20)
    };
    let r = panel(ui, back, 320.);
    let w = r.width();
    let colors = [
        Color32::from_rgb(239, 69, 41),
        ORANGE,
        Color32::from_rgb(255, 210, 51),
        PAPER,
    ];
    let group = w / 4.;
    brand(
        ui,
        Rect::from_min_size(r.min, vec2(group, 50.)),
        &format!("RHYTHM {}", &id[id.len() - 3..]),
        orange,
        ink,
    );
    let g = ui.painter();
    g.rect_filled(
        Rect::from_min_size(r.min + vec2(group + 10., 3.), vec2(w - group - 10., 5.)),
        2.,
        orange,
    );
    let rid = Id::unique(("symp-rhythm", id));
    let mut seq = ui
        .ctx()
        .data(|d| d.get_temp::<Rhythm>(rid))
        .unwrap_or_default();
    for (i, label) in ["KICK", "SNARE", "CLOSED HAT", "OPEN HAT"]
        .iter()
        .enumerate()
    {
        let b = Rect::from_min_size(
            r.min + vec2(group + 12. + (group * 0.75 - 3.) * i as f32, 18.),
            vec2(group * 0.75 - 8., 29.),
        );
        if key(
            ui,
            rid.with(("lane", i)),
            b,
            label,
            if i == seq.lane {
                ORANGE
            } else {
                Color32::from_gray(182)
            },
            i == seq.lane,
        ) {
            seq.lane = i;
        }
    }
    let mut changed = false;
    for (i, name) in ["BASS DRUM", "SNARE DRUM", "METAL", "TOM   /   MASTER"]
        .iter()
        .enumerate()
    {
        let area = Rect::from_min_size(
            r.min + vec2(i as f32 * group + 2., 73.),
            vec2(group - 5., 92.),
        );
        section(ui, area, name, ink);
        let dw = area.width() / 3.;
        for k in 0..3 {
            let idx = 3 * i + k;
            let slot = Rect::from_min_size(area.min + vec2(dw * k as f32, 12.), vec2(dw, 76.));
            let cap = if dark {
                colors[i]
            } else if k == 0 {
                ORANGE
            } else {
                Color32::from_gray(79)
            };
            changed |= control(
                ui,
                slot,
                &specs[idx],
                &mut values[idx],
                cap,
                ink,
                (dw * 0.3).min(19.),
            );
        }
    }
    let rail = Rect::from_min_max(r.min + vec2(0., 186.), r.max);
    section(ui, rail, "PATTERN    /    BAKE 4s DEMO", orange);
    let pitch = (w - 16.) / 16.;
    for i in 0..16 {
        let pos = rail.min + vec2(8. + pitch * (i as f32 + 0.5), 18.);
        let active = seq.steps[seq.lane] & (1 << i) != 0;
        led(ui, pos, active);
        let b = Rect::from_center_size(pos + vec2(0., 37.), vec2(pitch - 4., 49.));
        let tint = if dark {
            colors[i / 4]
        } else if i % 4 == 0 {
            ORANGE
        } else {
            PAPER
        };
        let resp = ui.interact(b, rid.with(i), Sense::click_and_drag());
        edit_step(ui, &resp, &mut seq.steps[seq.lane], i, pitch);
        key_surface(ui, &resp, b, &(i + 1).to_string(), tint, active);
    }
    ui.ctx().data_mut(|d| d.insert_temp(rid, seq));
    changed
}

// Latch the first key's intended state for the entire stroke. Fill skipped
// keys during fast pointer movement and never invert a key twice on a return drag.
fn edit_step(ui: &Ui, response: &egui::Response, bits: &mut u16, i: usize, pitch: f32) {
    if response.clicked() {
        *bits ^= 1 << i;
    } else if response.secondary_clicked() {
        *bits &= !(1 << i);
    } else if response.dragged() || response.drag_stopped() {
        let Some(pos) = response.interact_pointer_pos() else {
            return;
        };
        let at = (i as f32 + (pos.x - response.rect.center().x) / pitch)
            .round()
            .clamp(0., 15.) as usize;
        let key = response.id.with("step-stroke");
        let draw = *bits & (1 << i) == 0 && !response.dragged_by(egui::PointerButton::Secondary);
        let on = ui.data_mut(|d| {
            if response.drag_started() {
                d.insert_temp(key, draw);
            }
            d.get_temp::<bool>(key).unwrap_or(draw)
        });
        for step in i.min(at)..=i.max(at) {
            if on {
                *bits |= 1 << step;
            } else {
                *bits &= !(1 << step);
            }
        }
    }
}

fn fm_bank(bank: usize) -> std::ops::Range<usize> {
    // The parameter table stores OP6 first. The panel reads from OP1 to OP6.
    match bank {
        0..=5 => (5 - bank) * 21..(6 - bank) * 21,
        6 => 126..145,
        7 => 145..161,
        _ => 161..180,
    }
}

pub(super) fn fm(
    ui: &mut Ui,
    id: &str,
    specs: &[ParamSpec],
    values: &mut [f32],
    preset: &str,
) -> bool {
    let hexa = id == "org.symp.hexafm";
    let r = panel(ui, Color32::from_rgb(79, 56, 46), 337.);
    let w = r.width();
    let sel = ui.make_persistent_id(("fm-page", id));
    let (mut bank, mut page, mut focus) = ui
        .data(|d| d.get_temp::<(usize, usize, usize)>(sel))
        .unwrap_or((6, 0, 0));
    let mut changed = false;
    brand(
        ui,
        Rect::from_min_size(r.min + vec2(1., 7.), vec2(w * 0.19, 61.)),
        if hexa { "HEXAFM" } else { "FM-6" },
        PAPER,
        PAPER,
    );
    let screen = Rect::from_min_size(r.min + vec2(w * 0.21, 9.), vec2(w * 0.26, 49.));
    let alg = if hexa { 134 } else { 0 };
    let fb = if hexa { 135 } else { 1 };
    lcd(
        ui,
        screen,
        &preset.chars().take(16).collect::<String>(),
        &format!("ALG {:02}  FB {:.2}", values[alg] as i32 + 1, values[fb]),
        true,
    );
    let menu = Rect::from_min_size(r.min + vec2(w * 0.5, 5.), vec2(w * 0.5, 62.));
    if hexa {
        section(ui, menu, "OPERATOR   /   EDIT", PAPER);
        let dx = (menu.width() - 12.) / 9.;
        for (i, s) in ["1", "2", "3", "4", "5", "6", "EG", "SYS", "CTL"]
            .iter()
            .enumerate()
        {
            let b =
                Rect::from_min_size(menu.min + vec2(6. + i as f32 * dx, 16.), vec2(dx - 2., 33.));
            if key(
                ui,
                sel.with(i),
                b,
                s,
                if i < 6 { TEAL } else { PLUM },
                bank == i,
            ) {
                bank = i;
                page = 0;
                focus = 0;
            }
        }
    } else {
        section(ui, menu, "ALGORITHM", PAPER);
        for i in 0..4 {
            let b = Rect::from_min_size(
                menu.min + vec2(5. + i as f32 * menu.width() / 4., 16.),
                vec2(menu.width() / 4. - 10., 33.),
            );
            if key(
                ui,
                sel.with(i),
                b,
                &format!("{:02}", i + 1),
                TEAL,
                values[0] as usize == i,
            ) {
                values[0] = i as f32;
                changed = true;
            }
        }
    }
    let range = if hexa { fm_bank(bank) } else { 0..specs.len() };
    let title = if hexa {
        [
            "OPERATOR 1",
            "OPERATOR 2",
            "OPERATOR 3",
            "OPERATOR 4",
            "OPERATOR 5",
            "OPERATOR 6",
            "PITCH EG   /   VOICE   /   LFO",
            "OPERATORS   /   MASTER",
            "CONTROLLERS",
        ][bank]
    } else {
        "VOICE   /   MODULATION   /   OUTPUT"
    };
    let deck = Rect::from_min_max(r.min + vec2(0., 90.), r.max);
    let left = deck.width() * 0.2;
    section(ui, deck, title, PAPER);
    if hexa {
        for p in 0..2 {
            let b = Rect::from_min_size(
                deck.min + vec2(10. + (left - 15.) * p as f32 / 2., 17.),
                vec2((left - 19.) / 2., 28.),
            );
            if key(
                ui,
                sel.with(("page", p)),
                b,
                if p == 0 { "A" } else { "B" },
                PLUM,
                page == p,
            ) {
                page = p;
                focus = 0;
            }
        }
    }
    let first = range.start + page * 12;
    let count = (range.end - first).min(12);
    focus = focus.min(count - 1);
    let pitch = (deck.width() - left - 8.) / 6.;
    for j in 0..count {
        let i = first + j;
        let area = Rect::from_min_size(
            deck.min + vec2(left + pitch * (j % 6) as f32, 20. + 89. * (j / 6) as f32),
            vec2(pitch, 79.),
        );
        if ui.rect_contains_pointer(area) && ui.input(|input| input.pointer.any_pressed()) {
            focus = j;
        }
        if j == focus {
            led(ui, area.center_top() - vec2(0., 6.), true);
        }
        changed |= control(ui, area, &specs[i], &mut values[i], INK, PAPER, 18.);
    }
    let i = first + focus;
    let slider = Rect::from_min_size(deck.min + vec2(11., 58.), vec2(left - 22., 133.));
    ui.push_id("fm-data", |ui| {
        changed |= draw_hw_fader(ui, slider, &specs[i], &mut values[i], TEAL, PAPER);
    });
    ui.data_mut(|d| d.insert_temp(sel, (bank, page, focus)));
    draw_collapsible_keyboard(ui, id, r.width() + 48.);
    changed
}

// Each bank edits a contiguous slice of the engine table, including short final pages.
pub(super) fn classic(
    ui: &mut Ui,
    id: &str,
    specs: &[ParamSpec],
    values: &mut [f32],
    preset: &str,
) -> bool {
    let (back, accent, wood, sliders) = match id {
        "org.symp.poly60" => ([42, 49, 62], [247, 92, 62], false, true),
        "org.symp.obx" => ([36, 43, 59], [111, 179, 247], true, false),
        "org.symp.poly5" => ([54, 47, 42], [243, 141, 83], true, false),
        "org.symp.fm4" => ([57, 44, 48], [124, 206, 203], false, false),
        "org.symp.monolith" | "org.symp.sub37" => ([44, 42, 41], [253, 179, 72], true, false),
        "org.symp.dualis" => ([35, 42, 43], [135, 205, 171], false, true),
        "org.symp.swarmsaw" => ([45, 48, 61], [242, 113, 99], false, true),
        "org.symp.binaura" => ([40, 40, 54], [185, 159, 223], false, false),
        _ => ([38, 45, 55], [236, 160, 87], true, false),
    };
    let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let accent = color(accent);
    let r = panel(ui, color(back), 345.);
    let w = r.width();
    if wood {
        for x in [r.left() - 24., r.right() + 9.] {
            paint_walnut_cheek(
                ui,
                Rect::from_min_size(pos2(x, r.top() - 20.), vec2(15., r.height() + 40.)),
            );
        }
    }
    let title = moan_symp::find_entry(id)
        .unwrap()
        .name
        .trim_start_matches("SYMP ")
        .to_uppercase();
    brand(
        ui,
        Rect::from_min_size(r.min, vec2(w * 0.25, 54.)),
        &title,
        accent,
        PAPER,
    );
    let key_id = ui.make_persistent_id(("bank", id));
    let mut page = ui.data(|d| d.get_temp::<usize>(key_id)).unwrap_or_default();
    let width = if sliders { 10 } else { 16 };
    let pages = specs.len().div_ceil(width);
    page = page.min(pages - 1);
    for (i, label) in ["-", "+"].iter().enumerate() {
        let b = Rect::from_min_size(
            pos2(r.right() - 87. + i as f32 * 43., r.top() + 11.),
            vec2(39., 35.),
        );
        if pages > 1 && key(ui, key_id.with(i), b, label, accent, false) {
            page = if i == 0 {
                (page + pages - 1) % pages
            } else {
                (page + 1) % pages
            };
            ui.data_mut(|d| d.insert_temp(key_id, page));
        }
    }
    let first = page * width;
    let n = width.min(specs.len() - first);
    let group = specs[first].group;
    let screen = Rect::from_min_size(r.min + vec2(w * 0.32, 7.), vec2(w * 0.37, 46.));
    lcd(
        ui,
        screen,
        &preset.chars().take(21).collect::<String>(),
        &format!("{}   {:02}/{:02}", group, page + 1, pages),
        id == "org.symp.fm4",
    );
    let deck = Rect::from_min_max(r.min + vec2(0., 84.), r.max);
    ui.painter().rect_filled(
        Rect::from_min_size(deck.min, vec2(deck.width(), 4.)),
        1.,
        accent,
    );
    let cols = if sliders { n } else { n.div_ceil(2) };
    let pitch = deck.width() / cols as f32;
    let mut changed = false;
    for k in 0..n {
        let i = first + k;
        let at = deck.min + vec2(pitch * (k % cols) as f32, 22. + 98. * (k / cols) as f32);
        let r = Rect::from_min_size(at, vec2(pitch, if sliders { 182. } else { 86. }));
        if sliders {
            changed |= draw_hw_fader(ui, r, &specs[i], &mut values[i], accent, PAPER);
        } else {
            changed |= control(
                ui,
                r,
                &specs[i],
                &mut values[i],
                if specs[i].is_stepped { accent } else { INK },
                PAPER,
                21.,
            );
        }
    }
    draw_collapsible_keyboard(ui, id, w + 48.);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hexa_pages_cover_each_parameter_once() {
        let engine = moan_symp::instantiate_instrument("org.symp.hexafm", 48000.).unwrap();
        let mut all = (0..9).flat_map(fm_bank).collect::<Vec<_>>();
        all.sort_unstable();
        assert_eq!(all, (0..engine.param_specs().len()).collect::<Vec<_>>());
        for op in 0..6 {
            assert_eq!(
                engine.param_specs()[fm_bank(op).start].group,
                format!("OP{}", op + 1)
            );
        }
    }

    #[test]
    fn rack_widths_and_live_controls() {
        let ctx = Context::default();
        for name in [
            "virusv", "drums808", "drums909", "drums606", "hexafm", "fm6", "poly5", "poly60",
            "obx", "monolith", "sub37", "fm4", "horizon", "swarmsaw", "dualis", "binaura", "sh101",
            "acidic", "bsrack", "korg20", "sp12", "monod", "matrix15", "proone", "crystal4",
        ] {
            let id = format!("org.symp.{name}");
            let inst = moan_symp::instantiate_instrument(&id, 48000.).unwrap();
            let specs = inst.param_specs();
            let theme =
                moan_symp::lookup_faceplate(&id).unwrap_or(&moan_symp::SYMP_FACEPLATE_CATALOG[0]);
            let mut values = specs
                .iter()
                .map(|s| inst.get_param(s.id))
                .collect::<Vec<_>>();
            let mut frame = |width: f32, events: Vec<egui::Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.))),
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    ui.set_width(width);
                    assert!(
                        draw_bespoke_faceplate(ui, &id, theme, "Preset", specs, &mut values, 0.)
                            .is_some(),
                        "{name}"
                    );
                    assert!(ui.min_rect().is_finite());
                });
                output.textures_delta.clear();
                assert!(!output.shapes.is_empty());
            };
            frame(660., vec![]);
            frame(950., vec![]);
            let mut click = |pos: Pos2| {
                for pressed in [true, false] {
                    frame(
                        950.,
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
            if name == "drums808" {
                let before = dense::beat(&ctx).steps[0][1];
                click(pos2(283., 211.));
                assert_eq!(dense::beat(&ctx).steps[0][1], before ^ 2);
            }
            if name == "virusv" {
                click(pos2(630., 133.));
                assert_eq!(values[5], 2.);
            }
        }
    }
}
