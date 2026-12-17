//! AAA Photorealistic Vector Hardware Faceplates for Project SYMP inside Moan Studio.
//!
//! Uses Halcyon/HexaFM-grade multi-stop vertex-colored `egui::Mesh` studio lighting,
//! anisotropic brushed metal micro-grain, off-center radial-lit fluted knobs, sculpted
//! concave faders, recessed OLED/VFD glass glare with multi-pass bloom, 3D walnut
//! wood-grain end-cheeks, 3D shaded ivory/ebony keybeds, and the sculpted anatomical
//! 3D wireframe MOAN-VOX (Chimera) vocal synthesizer panel.

pub(crate) mod hardware;
pub(crate) mod moan_vox;
pub(crate) mod swtd;
pub(crate) mod svg_art;
pub(crate) mod svg_layers;
pub(crate) mod halcyon;
mod riptide;
mod monolith;
pub(crate) mod hexafm;
pub(crate) use freyja::FreyjaDeck;
pub(crate) mod freyja;
mod freyja_routing;
use std::f32::consts::PI;

use egui::epaint::{Mesh, Vertex};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui};
use moan_symp::{FaceplateTheme, ParamSpec};

/// A still of the instrument's studio panel as one SVG document, for track headers and
/// folded workspace tiles. `None` where the faceplate is not drawn from studio SVG.
pub(crate) fn thumbnail_svg(id: &str) -> Option<std::borrow::Cow<'static, str>> {
    use std::borrow::Cow;
    use std::sync::OnceLock;
    static HEXA: OnceLock<String> = OnceLock::new();
    static FREYJA: OnceLock<String> = OnceLock::new();
    match id {
        "org.symp.hexafm" => Some(Cow::Borrowed(HEXA.get_or_init(hexafm::thumbnail).as_str())),
        "org.symp.freyja" => Some(Cow::Borrowed(FREYJA.get_or_init(freyja::thumbnail).as_str())),
        "org.symp.halcyon" => halcyon::thumbnail().map(Cow::Borrowed),
        _ => None,
    }
}

/// Dispatches to a bespoke AAA photorealistic vector faceplate if `id` has one.
pub fn draw_bespoke_faceplate(
    ui: &mut Ui,
    id: &str,
    _theme: &FaceplateTheme,
    preset: &str,
    specs: &[ParamSpec],
    values: &mut [f32],
    time_sec: f32,
) -> Option<bool> {
    if specs.len() != values.len() {
        return None;
    }
    if !specs.is_empty() && swtd::panel(id).is_some() {
        let drums = moan_symp::find_entry(id).is_some_and(|entry| entry.category == "Drums");
        return Some(swtd::draw(ui, id, specs, values, drums));
    }
    match id {
        "org.symp.freyja" if specs.len() == moan_symp::freyja_controls::PARAM_COUNT => {
            Some(freyja::draw(ui, specs, values))
        }
        "org.symp.riptide" if specs.len() == moan_symp::riptide_controls::PARAM_COUNT => Some(riptide::draw(ui, specs, values, preset)),
        "org.symp.monolith" if specs.len() == 96 => Some(monolith::draw(ui, specs, values, preset)),
        "org.symp.poly60" | "org.symp.poly5" | "org.symp.obx" | "org.symp.sub37"
        | "org.symp.fm4" | "org.symp.dualis" | "org.symp.horizon" | "org.symp.swarmsaw" | "org.symp.binaura"
            if !specs.is_empty() =>
        {
            Some(hardware::classic(ui, id, specs, values, preset))
        }
        "org.symp.monod" => Some(draw_monod_exact(ui, specs, values)),
        "org.symp.korg20" => Some(draw_korg20_exact(ui, specs, values)),
        "org.symp.acidic" => Some(draw_acidic303_exact(ui, specs, values, time_sec)),
        "org.symp.proone" => Some(draw_proone_exact(ui, specs, values)),
        "org.symp.sh101" => Some(draw_sh101_exact(ui, specs, values)),
        "org.symp.matrix15" => Some(draw_matrix15_exact(ui, specs, values)),
        "org.symp.crystal4" => Some(draw_crystal4_exact(ui, specs, values)),
        "org.symp.virusv" if specs.len() == 39 => Some(hardware::dense::draw(ui, id, specs, values, preset)),
        "org.symp.drums808" if specs.len() == 30 => Some(hardware::dense::draw(ui,id,specs,values,preset)),
        "org.symp.drums909" | "org.symp.drums606" if specs.len() == 12 => {
            Some(hardware::rhythm(ui, id, specs, values))
        }
        "org.symp.hexafm" if specs.len() == 180 => Some(hexafm::draw(ui, specs, values, preset)),
        "org.symp.fm6" if specs.len() == 12 => Some(hardware::fm(ui, id, specs, values, preset)),
        "org.symp.sp12" => Some(draw_sp12_faceplate(ui, specs, values, time_sec)),
        "org.symp.bsrack" => Some(draw_bsrack_faceplate(ui, specs, values)),
        "org.symp.chimera" => Some(moan_vox::draw(ui, specs, values)),
        _ => None,
    }
}

/// Interactive collapsible compact keyboard strip (shared by all keyboard synths).
fn draw_collapsible_keyboard(ui: &mut Ui, id_salt: &str, width: f32) {
    let key_id = ui.make_persistent_id(id_salt).with("kbd_open");
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(key_id).unwrap_or(false));
    ui.horizontal(|ui| {
        let lbl = if open { "Hide keyboard" } else { "Show keyboard" };
        if ui.small_button(lbl).clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(key_id, open));
        }
    });
    if open {
        let (krect, _) = ui.allocate_exact_size(vec2(width.max(480.0), 56.0), Sense::hover());
        draw_mini_keyboard(ui, krect);
    }
}

/// Tactile vintage hardware rocker switch (Minimoog blue/red/tan, Pro-One, SH-101).
fn draw_rocker(ui: &Ui, rect: Rect, color: Color32, on: bool, label: &str) {
    let g = ui.painter();
    g.rect_filled(rect.expand(1.5), CornerRadius::same(2), Color32::from_rgb(8, 10, 12));
    paint_vgrad(
        ui,
        rect,
        color,
        Color32::from_rgb(
            (color.r() as u16 * 6 / 10) as u8,
            (color.g() as u16 * 6 / 10) as u8,
            (color.b() as u16 * 6 / 10) as u8,
        ),
    );
    let bar = if on {
        Rect::from_min_max(rect.center_top(), rect.right_bottom())
    } else {
        Rect::from_min_max(rect.left_top(), rect.center_bottom())
    };
    g.rect_filled(
        bar,
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, 42),
    );
    g.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
        StrokeKind::Inside,
    );
    if !label.is_empty() {
        g.text(
            pos2(rect.center().x, rect.min.y - 3.0),
            Align2::CENTER_BOTTOM,
            label,
            FontId::proportional(7.2),
            Color32::from_rgb(220, 224, 232),
        );
    }
}

/// Large tactile hardware square button with optional glowing red LED (Xpander, Virus C, TB-303).
fn draw_hw_btn(ui: &Ui, rect: Rect, label: &str, fill_top: Color32, _fill_bot: Color32, led_on: Option<bool>) {
    let g = ui.painter();
    g.rect_filled(
        rect.translate(vec2(1.0, 2.0)),
        CornerRadius::same(3),
        Color32::from_rgba_unmultiplied(0, 0, 0, 130),
    );
    hardware::part(ui, 2, rect, fill_top);
    g.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
        StrokeKind::Inside,
    );
    if let Some(on) = led_on {
        let lp = pos2(rect.center().x, rect.min.y - 6.0);
        if on {
            g.circle_filled(lp, 6.0, Color32::from_rgba_unmultiplied(255, 58, 42, 90));
            g.circle_filled(lp, 3.2, Color32::from_rgb(255, 118, 96));
        } else {
            g.circle_filled(lp, 2.8, Color32::from_rgb(48, 18, 18));
        }
    }
    if !label.is_empty() {
        g.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(7.5),
            if fill_top.g() > 150 {
                Color32::BLACK
            } else {
                Color32::WHITE
            },
        );
    }
}

/// Helper to bind a knob to `specs[idx]` / `values[idx]` if available, or draw a decorative hardware knob.
fn draw_bound_or_static_knob(
    ui: &mut Ui,
    rect: Rect,
    specs: &[ParamSpec],
    values: &mut [f32],
    idx: usize,
    fallback_label: &str,
    fallback_norm: f32,
    kc: KnobColors,
    radius: f32,
) -> bool {
    if let (Some(spec), Some(val)) = (specs.get(idx), values.get_mut(idx)) {
        draw_hw_knob(ui, rect, spec, val, kc, radius)
    } else {
        // Inactive panel markings have no hit target or numeric value.
        let c = pos2(rect.center().x, rect.top() + radius + 15.);
        hardware::dial(
            ui,
            c,
            radius,
            Color32::from_gray(155),
            kc.cap.map(|col| col.gamma_multiply(0.6)),
        );
        let a = (fallback_norm * 1.5 + 0.75) * PI;
        ui.painter().line_segment(
            [c, c + vec2(a.cos(), a.sin()) * radius * 0.85],
            Stroke::new(1.4, kc.pointer),
        );
        ui.painter().text(
            rect.center_top(),
            Align2::CENTER_TOP,
            fallback_label,
            FontId::proportional(7.6),
            kc.label,
        );
        false
    }
}

// ============================================================================
// Halcyon-Grade Photorealistic Mesh Shading & Hardware Primitives
// ============================================================================

/// Paints a smooth vertical linear gradient quad using GPU vertex interpolation.
fn paint_vgrad(ui: &Ui, rect: Rect, top: Color32, bot: Color32) {
    let mut mesh = Mesh::default();
    let uv = Pos2::ZERO;
    mesh.vertices.push(Vertex {
        pos: rect.left_top(),
        uv,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_top(),
        uv,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_bottom(),
        uv,
        color: bot,
    });
    mesh.vertices.push(Vertex {
        pos: rect.left_bottom(),
        uv,
        color: bot,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

/// Paints a smooth horizontal linear gradient quad (used for curved walnut/metal cheeks).
fn paint_hgrad(ui: &Ui, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = Mesh::default();
    let uv = Pos2::ZERO;
    mesh.vertices.push(Vertex {
        pos: rect.left_top(),
        uv,
        color: left,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_top(),
        uv,
        color: right,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_bottom(),
        uv,
        color: right,
    });
    mesh.vertices.push(Vertex {
        pos: rect.left_bottom(),
        uv,
        color: left,
    });
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

/// Paints a Halcyon-style anisotropic brushed metal chassis with overhead studio lighting,
/// top specular chamfer, bottom shadow lip, and recessed corner mounting screws.
fn paint_studio_chassis(ui: &Ui, rect: Rect, top_col: Color32, bot_col: Color32, border: Color32, light: bool) {
    let g = ui.painter();
    g.rect_filled(
        rect.translate(vec2(0.0, 4.0)),
        CornerRadius::same(9),
        Color32::from_rgba_unmultiplied(0, 0, 0, 140),
    );
    paint_vgrad(ui, rect.shrink(1.0), top_col, bot_col);
    g.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.4, border),
        StrokeKind::Inside,
    );

    hardware::grain(ui, rect.shrink(2.));
    // Overhead studio top highlight bevel & bottom recessed edge
    g.line_segment(
        [
            pos2(rect.min.x + 8.0, rect.min.y + 1.5),
            pos2(rect.max.x - 8.0, rect.min.y + 1.5),
        ],
        Stroke::new(
            1.2,
            Color32::from_rgba_unmultiplied(255, 255, 255, if light { 150 } else { 58 }),
        ),
    );
    g.line_segment(
        [
            pos2(rect.min.x + 8.0, rect.max.y - 1.5),
            pos2(rect.max.x - 8.0, rect.max.y - 1.5),
        ],
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(0, 0, 0, 120)),
    );

    // 4 Corner machined hex/slotted chassis screws
    for sc in [
        pos2(rect.min.x + 11.0, rect.min.y + 11.0),
        pos2(rect.max.x - 11.0, rect.min.y + 11.0),
        pos2(rect.min.x + 11.0, rect.max.y - 11.0),
        pos2(rect.max.x - 11.0, rect.max.y - 11.0),
    ] {
        hardware::part(ui, 3, Rect::from_center_size(sc, vec2(13., 13.)), Color32::WHITE);
    }
}

/// Paints a recessed glass display well with diagonal glass glare and subtle CRT/OLED mesh.
fn paint_glass_well(ui: &Ui, rect: Rect, top: Color32, bot: Color32, glow_border: Color32) {
    let g = ui.painter();
    g.rect_filled(
        rect.expand(1.5),
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(0, 0, 0, 160),
    );
    paint_vgrad(ui, rect, top, bot);
    // Subtle 4px CRT/OLED subpixel grid
    let grid = Color32::from_rgba_unmultiplied(0, 0, 0, 55);
    let mut y = rect.min.y + 4.0;
    while y < rect.max.y {
        g.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], Stroke::new(0.6, grid));
        y += 4.0;
    }
    // Diagonal studio glass glare triangle
    let mut glare = Mesh::default();
    let uv = Pos2::ZERO;
    glare.vertices.push(Vertex {
        pos: rect.left_top(),
        uv,
        color: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
    });
    glare.vertices.push(Vertex {
        pos: pos2(rect.min.x + rect.width() * 0.65, rect.min.y),
        uv,
        color: Color32::from_rgba_unmultiplied(255, 255, 255, 6),
    });
    glare.vertices.push(Vertex {
        pos: pos2(rect.min.x, rect.min.y + rect.height() * 0.65),
        uv,
        color: Color32::TRANSPARENT,
    });
    glare.add_triangle(0, 1, 2);
    g.add(Shape::mesh(glare));
    g.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.1, glow_border),
        StrokeKind::Inside,
    );
}

/// Paints a 3D curved walnut wood cheek with organic wood-grain splines.
fn paint_walnut_cheek(ui: &Ui, rect: Rect) {
    let mid = rect.center().x;
    paint_hgrad(
        ui,
        Rect::from_min_max(rect.min, pos2(mid, rect.max.y)),
        Color32::from_rgb(46, 24, 12),
        Color32::from_rgb(104, 58, 30),
    );
    paint_hgrad(
        ui,
        Rect::from_min_max(pos2(mid, rect.min.y), rect.max),
        Color32::from_rgb(104, 58, 30),
        Color32::from_rgb(38, 19, 9),
    );
    let g = ui.painter();
    let grain = Color32::from_rgba_unmultiplied(28, 12, 5, 95);
    for i in 0..4 {
        let gx = rect.min.x + 3.0 + i as f32 * (rect.width() - 6.0) / 3.0;
        let pts = vec![
            pos2(gx, rect.min.y + 2.0),
            pos2(gx + 1.5, rect.min.y + rect.height() * 0.33),
            pos2(gx - 1.2, rect.min.y + rect.height() * 0.66),
            pos2(gx + 0.8, rect.max.y - 2.0),
        ];
        g.add(Shape::line(pts, Stroke::new(1.0, grain)));
    }
    g.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 200, 150, 35)),
        StrokeKind::Inside,
    );
}

#[derive(Clone, Copy)]
struct KnobColors {
    cap: Option<Color32>,
    pointer: Color32,
    ring_glow: Color32,
    tick: Color32,
    label: Color32,
    val_fg: Color32,
}

// Keep fractional travel between frames even if the engine rounds to a switch position.
pub(crate) fn drag_position(ui: &Ui, resp: &egui::Response, start: f32, delta: f32) -> f32 {
    let id = resp.id.with("travel");
    ui.data_mut(|d| {
        let prev = if resp.drag_started() {
            start
        } else {
            d.get_temp::<f32>(id).unwrap_or(start)
        };
        let norm = (prev + delta).clamp(0., 1.);
        d.insert_temp(id, norm);
        norm
    })
}

fn draw_hw_knob(ui: &Ui, rect: Rect, spec: &ParamSpec, value: &mut f32, colors: KnobColors, radius: f32) -> bool {
    draw_hw_knob_with_cap(ui, rect, spec, value, colors, radius, |ui, center, radius| {
        hardware::dial(ui, center, radius, Color32::WHITE, colors.cap);
    })
}

fn draw_hw_knob_with_cap(
    ui: &Ui, rect: Rect, spec: &ParamSpec, value: &mut f32, colors: KnobColors, radius: f32,
    cap: impl FnOnce(&Ui, Pos2, f32),
) -> bool {
    let mut changed = false;
    let resp = ui.interact(
        rect,
        ui.make_persistent_id((spec.id, rect.min.x as i32, rect.min.y as i32)),
        Sense::click_and_drag(),
    );
    let span = (spec.max - spec.min).max(1e-6);

    if resp.dragged() {
        let dy = -resp.drag_delta().y;
        let sens = if ui.input(|i| i.modifiers.shift) { 0.0015 } else { 0.005 };
        let norm = drag_position(ui, &resp, (*value - spec.min) / span, dy * sens);
        let next = spec.clamp(spec.min + norm * span);
        if (next - *value).abs() > 1e-6 {
            *value = next;
            changed = true;
        }
    }
    if resp.double_clicked() {
        *value = spec.default;
        changed = true;
    }

    let norm = ((*value - spec.min) / span).clamp(0.0, 1.0);
    let g = ui.painter();
    let c = pos2(rect.center().x, rect.min.y + radius + 16.0);

    let label = match spec.name {
        "Kick Tune" | "Snare Tune" => "Tune",
        "Kick Decay" => "Decay",
        "Kick Tone" | "Snare Tone" => "Tone",
        "Kick Punch" => "Punch",
        "Kick Attack" => "Attack",
        "Snare Snappy" => "Snappy",
        "Open Hat Decay" => "OH Decay",
        "Cymbal Decay" => "CY Decay",
        "Hat Crunch (6-bit)" => "Crunch",
        "Analog Drive" | "Punch Drive" => "Drive",
        "Master Level" => "Level",
        "Env -> Filter" => "Env Depth",
        _ => spec.name,
    }
    .to_uppercase();
    let size = ((rect.width() - 3.) / (0.61 * label.len() as f32)).clamp(6.8, 10.);
    g.text(
        pos2(c.x, rect.min.y),
        Align2::CENTER_TOP,
        label,
        FontId::proportional(size),
        colors.label,
    );
    resp.on_hover_text(format!("{} · {}{}", spec.name, value, spec.unit));

    // 11 radial calibration ticks + illuminated value arc
    let a0 = -2.356_194_5_f32;
    let sweep = 4.712_389_f32;
    for t in 0..=10 {
        let ang = a0 + (t as f32 / 10.0) * sweep - PI * 0.5;
        let r_in = radius + 3.0;
        let r_out = radius + if t % 5 == 0 { 6.8 } else { 4.5 };
        g.line_segment(
            [
                pos2(c.x + ang.cos() * r_in, c.y + ang.sin() * r_in),
                pos2(c.x + ang.cos() * r_out, c.y + ang.sin() * r_out),
            ],
            Stroke::new(if t % 5 == 0 { 1.3 } else { 0.8 }, colors.tick),
        );
    }

    // Glowing active arc around well (like SYMP Offworld / Halcyon)
    if norm > 0.01 {
        let segs = 20usize;
        let arc_pts: Vec<Pos2> = (0..=segs)
            .map(|i| {
                let ang = a0 + (i as f32 / segs as f32) * (norm * sweep) - PI * 0.5;
                pos2(c.x + ang.cos() * (radius + 2.2), c.y + ang.sin() * (radius + 2.2))
            })
            .collect();
        g.add(Shape::line(
            arc_pts.clone(),
            Stroke::new(
                3.5,
                Color32::from_rgba_unmultiplied(
                    colors.ring_glow.r(),
                    colors.ring_glow.g(),
                    colors.ring_glow.b(),
                    55,
                ),
            ),
        ));
        g.add(Shape::line(arc_pts, Stroke::new(1.5, colors.ring_glow)));
    }

    cap(ui, c, radius);

    // Crisp pointer indicator
    let ang = a0 + norm * sweep - PI * 0.5;
    let p_in = pos2(c.x + ang.cos() * (radius * 0.22), c.y + ang.sin() * (radius * 0.22));
    let p_out = pos2(c.x + ang.cos() * (radius * 0.94), c.y + ang.sin() * (radius * 0.94));
    g.line_segment([p_in, p_out], Stroke::new(2.4, colors.pointer));

    let txt = hardware::readout(spec, *value);
    g.text(
        pos2(c.x, c.y + radius + 7.5),
        Align2::CENTER_TOP,
        txt,
        FontId::monospace(8.2),
        colors.val_fg,
    );
    changed
}

fn draw_hw_fader(
    ui: &mut Ui,
    rect: Rect,
    spec: &ParamSpec,
    value: &mut f32,
    led_col: Color32,
    label_fg: Color32,
) -> bool {
    let mut changed = false;
    let resp = ui.interact(
        rect,
        ui.make_persistent_id((spec.id, rect.min.x as i32, rect.min.y as i32)),
        Sense::click_and_drag(),
    );
    let span = (spec.max - spec.min).max(1e-6);

    if resp.dragged() {
        let dy = -resp.drag_delta().y;
        let track_h = (rect.height() - 47.0).max(20.0);
        let norm = drag_position(ui, &resp, (*value - spec.min) / span, dy / track_h);
        let next = spec.clamp(spec.min + norm * span);
        if (next - *value).abs() > 1e-6 {
            *value = next;
            changed = true;
        }
    }
    if resp.double_clicked() {
        *value = spec.default;
        changed = true;
    }

    let norm = ((*value - spec.min) / span).clamp(0.0, 1.0);
    let g = ui.painter();
    let cx = rect.center().x;

    let label = match spec.name {
        "Saw Level" => "Saw",
        "Pulse Level" => "Pulse",
        "Noise Level" => "Noise",
        "Sub Level" => "Sub",
        "Pulse Width" => "Width",
        "Sub Mode (-1/-2)" => "Octave",
        "Resonance" => "Res",
        "Env -> Filter" => "Env",
        "Attack" => "Atk",
        "Decay" => "Dec",
        "Sustain" => "Sus",
        "Release" => "Rel",
        _ => spec.name,
    };
    let font = (rect.width() / (label.len() as f32 * 0.63)).clamp(6.5, 9.5);
    g.text(
        pos2(cx, rect.min.y + 2.0),
        Align2::CENTER_TOP,
        label.to_uppercase(),
        FontId::proportional(font),
        label_fg,
    );
    resp.on_hover_text(format!("{} · {}{}", spec.name, value, spec.unit));

    let slot_top = rect.min.y + 23.0;
    let slot_bot = rect.max.y - 24.0;
    let slot_rect = Rect::from_min_max(pos2(cx - 3.2, slot_top), pos2(cx + 3.2, slot_bot));
    g.rect_filled(slot_rect, CornerRadius::same(2), Color32::from_rgb(6, 8, 11));
    g.rect_stroke(
        slot_rect,
        CornerRadius::same(2),
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 38)),
        StrokeKind::Inside,
    );

    for i in 0..=10 {
        let y = slot_top + (i as f32 / 10.0) * (slot_bot - slot_top);
        let len = if i % 5 == 0 { 8.5 } else { 4.8 };
        g.line_segment(
            [pos2(cx - 4.8 - len, y), pos2(cx - 4.8, y)],
            Stroke::new(0.9, Color32::from_rgba_unmultiplied(230, 236, 244, 130)),
        );
        g.line_segment(
            [pos2(cx + 4.8, y), pos2(cx + 4.8 + len, y)],
            Stroke::new(0.9, Color32::from_rgba_unmultiplied(230, 236, 244, 130)),
        );
    }

    // Halcyon sculpted concave fader cap (upper highlight half + lower shadow half + glowing LED groove)
    let cap_y = slot_bot - norm * (slot_bot - slot_top);
    let cap_rect = Rect::from_center_size(pos2(cx, cap_y), vec2(23.0, 15.0));
    g.rect_filled(
        cap_rect.translate(vec2(1.5, 3.2)),
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(0, 0, 0, 150),
    );
    paint_vgrad(
        ui,
        Rect::from_min_max(cap_rect.min, pos2(cap_rect.max.x, cap_y)),
        Color32::from_rgb(82, 86, 94),
        Color32::from_rgb(40, 42, 46),
    );
    paint_vgrad(
        ui,
        Rect::from_min_max(pos2(cap_rect.min.x, cap_y), cap_rect.max),
        Color32::from_rgb(24, 26, 30),
        Color32::from_rgb(54, 58, 64),
    );
    g.rect_stroke(
        cap_rect,
        CornerRadius::same(2),
        Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 75)),
        StrokeKind::Inside,
    );
    // Glowing center LED stripe
    g.line_segment(
        [pos2(cap_rect.min.x + 2.0, cap_y), pos2(cap_rect.max.x - 2.0, cap_y)],
        Stroke::new(
            3.8,
            Color32::from_rgba_unmultiplied(led_col.r(), led_col.g(), led_col.b(), 75),
        ),
    );
    g.line_segment(
        [pos2(cap_rect.min.x + 2.0, cap_y), pos2(cap_rect.max.x - 2.0, cap_y)],
        Stroke::new(1.8, led_col),
    );

    g.text(
        pos2(cx, rect.max.y - 12.0),
        Align2::CENTER_TOP,
        hardware::readout(spec, *value),
        FontId::monospace(7.8),
        label_fg,
    );
    changed
}

/// Paints a Halcyon-grade 3D shaded 3-octave ivory & ebony keybed with recessed keybed lip shadow.
fn draw_mini_keyboard(ui: &Ui, rect: Rect) {
    let g = ui.painter();
    g.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(10, 12, 16));
    let num_white = 21usize;
    let inner = rect.shrink(3.0);
    let ww = inner.width() / num_white as f32;

    for i in 0..num_white {
        let kr = Rect::from_min_size(
            pos2(inner.min.x + i as f32 * ww + 0.6, inner.min.y),
            vec2(ww - 1.2, inner.height()),
        );
        paint_vgrad(
            ui,
            kr,
            Color32::from_rgb(212, 218, 222),
            Color32::from_rgb(246, 248, 248),
        );
        paint_vgrad(
            ui,
            Rect::from_min_max(pos2(kr.min.x, kr.max.y - 7.0), kr.max),
            Color32::from_rgb(232, 236, 238),
            Color32::from_rgb(184, 190, 196),
        );
        g.rect_stroke(
            kr,
            CornerRadius::same(2),
            Stroke::new(0.6, Color32::from_rgb(138, 144, 152)),
            StrokeKind::Inside,
        );
    }
    // Top keybed shadow cast from panel overhang
    paint_vgrad(
        ui,
        Rect::from_min_max(inner.min, pos2(inner.max.x, inner.min.y + 8.0)),
        Color32::from_rgba_unmultiplied(0, 0, 0, 115),
        Color32::TRANSPARENT,
    );

    let has_black = [true, true, false, true, true, true, false];
    for i in 0..(num_white - 1) {
        if has_black[i % 7] {
            let bx = inner.min.x + (i as f32 + 1.0) * ww;
            let br = Rect::from_min_size(
                pos2(bx - ww * 0.30, inner.min.y),
                vec2(ww * 0.60, inner.height() * 0.60),
            );
            g.rect_filled(
                br.translate(vec2(1.4, 2.5)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0, 0, 0, 135),
            );
            paint_vgrad(ui, br, Color32::from_rgb(12, 14, 18), Color32::from_rgb(48, 56, 64));
            let bevel = Rect::from_min_max(
                pos2(br.min.x + 1.5, br.max.y - 6.0),
                pos2(br.max.x - 1.5, br.max.y - 1.5),
            );
            g.rect_filled(bevel, CornerRadius::same(1), Color32::from_rgb(72, 82, 92));
            g.rect_stroke(
                br,
                CornerRadius::same(2),
                Stroke::new(0.7, Color32::from_rgb(8, 10, 14)),
                StrokeKind::Inside,
            );
        }
    }
}

fn quad_bezier_line(p0: Pos2, p1: Pos2, p2: Pos2, stroke: Stroke) -> Shape {
    let pts: Vec<Pos2> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            pos2(
                u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
                u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
            )
        })
        .collect();
    Shape::line(pts, stroke)
}

fn draw_section_box(
    ui: &Ui,
    rect: Rect,
    title: &str,
    bg_top: Color32,
    bg_bot: Color32,
    header_col: Color32,
    border: Color32,
    title_fg: Color32,
) {
    paint_vgrad(ui, rect, bg_top, bg_bot);
    let g = ui.painter();
    g.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.1, border),
        StrokeKind::Inside,
    );
    let hdr = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + 18.0));
    g.rect_filled(hdr, CornerRadius::same(4), header_col);
    g.line_segment(
        [
            pos2(hdr.min.x + 2.0, hdr.min.y + 1.0),
            pos2(hdr.max.x - 2.0, hdr.min.y + 1.0),
        ],
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
    );
    g.text(
        hdr.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(9.2),
        title_fg,
    );
}

// ============================================================================
// 2. SP-1200 / K-20 / SH-101 / Pro-One / Matrix-15 / Bass Station / Virus-V
// ============================================================================

fn draw_sp12_faceplate(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32], time_sec: f32) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(640.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 336.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(52, 56, 64),
        Color32::from_rgb(28, 30, 36),
        Color32::from_rgb(244, 152, 56),
        false,
    );

    let fader_area = Rect::from_min_size(
        pos2(panel.min.x + 18.0, panel.min.y + 18.0),
        vec2(panel.width() - 36.0, 200.0),
    );
    let fw = fader_area.width() / specs.len().max(1) as f32;
    for (idx, spec) in specs.iter().enumerate() {
        if let Some(val) = values.get_mut(idx) {
            let r = Rect::from_min_size(
                pos2(fader_area.min.x + idx as f32 * fw, fader_area.min.y),
                vec2(fw, fader_area.height()),
            );
            if draw_hw_fader(
                ui,
                r,
                spec,
                val,
                Color32::from_rgb(244, 152, 56),
                Color32::from_rgb(232, 236, 242),
            ) {
                changed = true;
            }
        }
    }

    let pad_y = panel.min.y + 232.0;
    let pad_w = (panel.width() - 36.0 - 7.0 * 8.0) / 8.0;
    let active = ((time_sec * 6.0) as usize) % 8;
    let pad_names = ["KICK", "SNARE", "CLAP", "TOM L", "TOM H", "CH", "OH", "CYM"];
    for i in 0..8 {
        let pr = Rect::from_min_size(
            pos2(panel.min.x + 18.0 + i as f32 * (pad_w + 8.0), pad_y),
            vec2(pad_w, 82.0),
        );
        ui.painter().rect_filled(
            pr.translate(vec2(1.5, 3.0)),
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0, 0, 0, 140),
        );
        paint_vgrad(ui, pr, Color32::from_rgb(76, 80, 90), Color32::from_rgb(48, 52, 58));
        let g = ui.painter();
        g.rect_stroke(
            pr,
            CornerRadius::same(4),
            Stroke::new(
                1.2,
                if i == active {
                    Color32::from_rgb(244, 152, 56)
                } else {
                    Color32::from_rgb(108, 114, 124)
                },
            ),
            StrokeKind::Inside,
        );
        g.circle_filled(
            pos2(pr.center().x, pr.min.y + 14.0),
            3.8,
            if i == active {
                Color32::from_rgb(255, 168, 64)
            } else {
                Color32::from_rgb(36, 24, 18)
            },
        );
        g.text(
            pr.center() + vec2(0.0, 10.0),
            Align2::CENTER_CENTER,
            pad_names[i],
            FontId::proportional(9.5),
            Color32::from_rgb(236, 240, 244),
        );
    }
    changed
}

// ============================================================================
// 2. EXACT 1:1 REFERENCE LAYOUTS (Minimoog, MS-20, TB-303, Pro-One, SH-101,
//    Xpander/Matrix-15, Korg M1 / Crystal-4, Access Virus C / Virus-V)
// ============================================================================

/// 1. Minimoog Model D (org.symp.monod) — Exact 5-Section Walnut & Black Panel
fn draw_monod_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(780.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 300.0), Sense::hover());

    // Walnut cabinet surround
    paint_walnut_cheek(ui, Rect::from_min_max(panel.min, pos2(panel.min.x + 18.0, panel.max.y)));
    paint_walnut_cheek(ui, Rect::from_min_max(pos2(panel.max.x - 18.0, panel.min.y), panel.max));
    paint_vgrad(
        ui,
        Rect::from_min_max(
            pos2(panel.min.x + 18.0, panel.min.y),
            pos2(panel.max.x - 18.0, panel.min.y + 12.0),
        ),
        Color32::from_rgb(104, 58, 30),
        Color32::from_rgb(52, 28, 14),
    );
    paint_vgrad(
        ui,
        Rect::from_min_max(
            pos2(panel.min.x + 18.0, panel.max.y - 26.0),
            pos2(panel.max.x - 18.0, panel.max.y),
        ),
        Color32::from_rgb(104, 58, 30),
        Color32::from_rgb(48, 25, 12),
    );

    let face = Rect::from_min_max(
        pos2(panel.min.x + 18.0, panel.min.y + 12.0),
        pos2(panel.max.x - 18.0, panel.max.y - 26.0),
    );
    paint_studio_chassis(
        ui,
        face,
        Color32::from_rgb(32, 34, 38),
        Color32::from_rgb(16, 17, 20),
        Color32::from_rgb(190, 194, 200),
        false,
    );

    // 5 White vertical dividers matching Minimoog Model D proportions
    let fracs = [0.0, 0.16, 0.39, 0.62, 0.85, 1.0];
    let titles = ["CONTROLLERS", "OSCILLATOR BANK", "MIXER", "MODIFIERS", "OUTPUT"];
    {
        let g = ui.painter();
        for i in 1..5 {
            let x = face.min.x + face.width() * fracs[i];
            g.line_segment(
                [pos2(x, face.min.y + 4.0), pos2(x, face.max.y - 4.0)],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(230, 234, 240, 165)),
            );
        }
        for i in 0..5 {
            let cx = face.min.x + face.width() * (fracs[i] + fracs[i + 1]) * 0.5;
            g.text(
                pos2(cx, face.max.y - 10.0),
                Align2::CENTER_CENTER,
                titles[i],
                FontId::proportional(10.5),
                Color32::from_rgb(238, 240, 244),
            );
        }
        // Horizontal divider inside Modifiers (Filter vs Loudness Contour)
        let mx0 = face.min.x + face.width() * fracs[3];
        let mx1 = face.min.x + face.width() * fracs[4];
        g.line_segment(
            [pos2(mx0 + 6.0, face.min.y + 162.0), pos2(mx1 - 6.0, face.min.y + 162.0)],
            Stroke::new(0.8, Color32::from_rgba_unmultiplied(230, 234, 240, 140)),
        );
    }

    let kc = KnobColors {
        cap: Some(Color32::from_rgb(218, 224, 232)),
        pointer: Color32::from_rgb(18, 20, 24),
        ring_glow: Color32::from_rgb(245, 178, 72),
        tick: Color32::from_rgba_unmultiplied(238, 242, 248, 175),
        label: Color32::from_rgb(232, 236, 242),
        val_fg: Color32::from_rgb(180, 196, 214),
    };
    let blue_r = Color32::from_rgb(58, 146, 214);
    let red_r = Color32::from_rgb(216, 52, 42);

    // Section 1: CONTROLLERS
    let x0 = face.min.x + 8.0;
    let w0 = face.width() * 0.16 - 12.0;
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x0 + w0 * 0.08, face.min.y + 18.0), vec2(66.0, 76.0)),
        specs,
        values,
        0,
        "TUNE",
        0.5,
        kc,
        20.5,
    );
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x0, face.min.y + 108.0), vec2(60.0, 76.0)),
        specs,
        values,
        1,
        "GLIDE",
        0.2,
        kc,
        19.5,
    );
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x0 + w0 * 0.50, face.min.y + 108.0), vec2(60.0, 76.0)),
        specs,
        values,
        2,
        "MOD MIX",
        0.3,
        kc,
        19.5,
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x0 + w0 * 0.62, face.min.y + 56.0), vec2(36.0, 18.0)),
        red_r,
        true,
        "OSC MOD",
    );

    // Section 2: OSCILLATOR BANK (3 rows: Range / Freq / Waveform)
    let x1 = face.min.x + face.width() * fracs[1] + 6.0;
    let w1 = face.width() * (fracs[2] - fracs[1]) - 12.0;
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x1 + 2.0, face.min.y + 162.0), vec2(16.0, 34.0)),
        red_r,
        true,
        "OSC3",
    );
    for row in 0..3 {
        let ry = face.min.y + 10.0 + row as f32 * 78.0;
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x1 + 16.0, ry), vec2(w1 * 0.30, 74.0)),
            specs,
            values,
            3 + row * 3,
            "RANGE",
            0.5,
            kc,
            19.0,
        );
        if row > 0 {
            changed |= draw_bound_or_static_knob(
                ui,
                Rect::from_min_size(pos2(x1 + w1 * 0.36, ry), vec2(w1 * 0.32, 74.0)),
                specs,
                values,
                4 + row * 3,
                "FREQ",
                0.5,
                kc,
                21.0,
            );
        }
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x1 + w1 * 0.68, ry), vec2(w1 * 0.30, 74.0)),
            specs,
            values,
            5 + row * 3,
            "WAVE",
            0.4,
            kc,
            19.0,
        );
    }

    // Section 3: MIXER (3 Vol knobs + 4 Blue Rockers + Ext In + Noise)
    let x2 = face.min.x + face.width() * fracs[2] + 8.0;
    let w2 = face.width() * (fracs[3] - fracs[2]) - 14.0;
    for row in 0..3 {
        let ry = face.min.y + 10.0 + row as f32 * 78.0;
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x2, ry), vec2(62.0, 74.0)),
            specs,
            values,
            12 + row,
            "VOL",
            0.7,
            kc,
            19.5,
        );
        draw_rocker(
            ui,
            Rect::from_min_size(pos2(x2 + 64.0, ry + 20.0), vec2(36.0, 17.0)),
            blue_r,
            row < 2,
            "ON",
        );
    }
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x2 + 64.0, face.min.y + 68.0), vec2(36.0, 17.0)),
        blue_r,
        false,
        "",
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x2 + 64.0, face.min.y + 148.0), vec2(36.0, 17.0)),
        blue_r,
        false,
        "",
    );
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x2 + w2 * 0.54, face.min.y + 46.0), vec2(62.0, 74.0)),
        specs,
        values,
        15,
        "EXT IN",
        0.2,
        kc,
        19.5,
    );
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x2 + w2 * 0.54, face.min.y + 128.0), vec2(62.0, 74.0)),
        specs,
        values,
        16,
        "NOISE",
        0.15,
        kc,
        19.5,
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x2 + w2 - 22.0, face.min.y + 138.0), vec2(17.0, 34.0)),
        blue_r,
        true,
        "W/P",
    );

    // Section 4: MODIFIERS (Filter + Filter Env + Loudness Contour)
    let x3 = face.min.x + face.width() * fracs[3] + 6.0;
    let w3 = face.width() * (fracs[4] - fracs[3]) - 12.0;
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x3, face.min.y + 36.0), vec2(30.0, 16.0)),
        red_r,
        true,
        "MOD",
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x3, face.min.y + 72.0), vec2(30.0, 16.0)),
        red_r,
        true,
        "KBD1",
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x3, face.min.y + 96.0), vec2(30.0, 16.0)),
        red_r,
        false,
        "KBD2",
    );
    let mw = (w3 - 34.0) / 3.0;
    for (ci, lbl) in ["CUTOFF", "EMPH", "CONTOUR"].iter().enumerate() {
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x3 + 32.0 + ci as f32 * mw, face.min.y + 10.0), vec2(mw, 72.0)),
            specs,
            values,
            17 + ci,
            lbl,
            0.5,
            kc,
            19.0,
        );
    }
    for (ci, lbl) in ["F.ATK", "F.DEC", "F.SUS"].iter().enumerate() {
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x3 + 32.0 + ci as f32 * mw, face.min.y + 86.0), vec2(mw, 72.0)),
            specs,
            values,
            20 + ci,
            lbl,
            0.4,
            kc,
            19.0,
        );
    }
    for (ci, lbl) in ["A.ATK", "A.DEC", "A.SUS"].iter().enumerate() {
        changed |= draw_bound_or_static_knob(
            ui,
            Rect::from_min_size(pos2(x3 + 32.0 + ci as f32 * mw, face.min.y + 166.0), vec2(mw, 72.0)),
            specs,
            values,
            23 + ci,
            lbl,
            0.5,
            kc,
            19.0,
        );
    }

    // Section 5: OUTPUT + Power Jewel LED
    let x4 = face.min.x + face.width() * fracs[4] + 8.0;
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x4, face.min.y + 14.0), vec2(60.0, 74.0)),
        specs,
        values,
        26,
        "MAIN",
        0.8,
        kc,
        20.0,
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x4 + 62.0, face.min.y + 32.0), vec2(34.0, 17.0)),
        blue_r,
        true,
        "OUT",
    );
    draw_rocker(
        ui,
        Rect::from_min_size(pos2(x4 + 14.0, face.min.y + 110.0), vec2(34.0, 17.0)),
        blue_r,
        false,
        "A-440",
    );
    changed |= draw_bound_or_static_knob(
        ui,
        Rect::from_min_size(pos2(x4, face.min.y + 160.0), vec2(60.0, 74.0)),
        specs,
        values,
        27,
        "PHONES",
        0.6,
        kc,
        19.5,
    );
    let g = ui.painter();
    let pwr = pos2(face.max.x - 20.0, face.min.y + 142.0);
    g.circle_filled(pwr, 9.0, Color32::from_rgba_unmultiplied(255, 62, 42, 110));
    g.circle_filled(pwr, 4.5, Color32::from_rgb(255, 130, 108));

    draw_collapsible_keyboard(ui, "monod", w);
    changed
}

/// 2. Korg MS-20 (org.symp.korg20) — Exact Reference Layout + 35-Jack Patchbay + ESP
fn draw_korg20_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(780.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 336.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(42, 46, 54),
        Color32::from_rgb(22, 24, 30),
        Color32::from_rgb(210, 216, 224),
        false,
    );

    let kc = KnobColors {
        cap: Some(Color32::from_rgb(64, 68, 76)),
        pointer: Color32::from_rgb(240, 244, 248),
        ring_glow: Color32::from_rgb(230, 236, 244),
        tick: Color32::from_rgba_unmultiplied(228, 232, 240, 155),
        label: Color32::from_rgb(228, 232, 240),
        val_fg: Color32::from_rgb(168, 184, 204),
    };

    // Left 58%: Exact VCO1 | VCO2 | MIXER | HPF | LPF | MG | EG1 | EG2 columns
    let left_w = (panel.width() - 28.0) * 0.58;
    let patch_x = panel.min.x + 14.0 + left_w + 8.0;
    let patch_w = panel.max.x - 14.0 - patch_x;

    let cw = left_w / 7.0;
    let labels_grid: [[(&str, usize); 4]; 7] = [
        [("VCO1 WV", 0), ("PW", 1), ("SCALE", 2), ("PORTA", 14)],
        [("VCO2 WV", 1), ("PITCH", 2), ("SCALE", 3), ("TUNE", 15)],
        [("VCO1 LV", 3), ("VCO2 LV", 4), ("FM MG", 15), ("FM EG1", 9)],
        [("HPF CUT", 5), ("HPF PK", 6), ("HP MG", 15), ("HP EG2", 9)],
        [("LPF CUT", 7), ("LPF PK", 8), ("LP MG", 15), ("LP EG2", 9)],
        [("MG WAVE", 14), ("MG FREQ", 14), ("EG1 DLY", 10), ("EG1 REL", 13)],
        [("EG2 HLD", 10), ("EG2 ATK", 10), ("EG2 DEC", 11), ("EG2 SUS", 12)],
    ];
    for col in 0..7 {
        let cx = panel.min.x + 14.0 + col as f32 * cw;
        ui.painter().line_segment(
            [pos2(cx, panel.min.y + 12.0), pos2(cx, panel.max.y - 12.0)],
            Stroke::new(0.7, Color32::from_rgba_unmultiplied(210, 218, 228, 85)),
        );
        for row in 0..4 {
            let (lbl, p_idx) = labels_grid[col][row];
            let r = Rect::from_min_size(
                pos2(cx + 2.0, panel.min.y + 12.0 + row as f32 * 78.0),
                vec2(cw - 4.0, 76.0),
            );
            changed |= draw_bound_or_static_knob(ui, r, specs, values, p_idx, lbl, 0.45, kc, 19.5);
        }
    }

    // Right 42%: Oversized 24-Jack Metallic Hex-Nut Patchbay + Bottom ESP (5 large knobs)
    let pbox = Rect::from_min_max(
        pos2(patch_x, panel.min.y + 14.0),
        pos2(patch_x + patch_w, panel.min.y + 220.0),
    );
    draw_section_box(
        ui,
        pbox,
        "PATCH PANEL · SIGNAL FLOW",
        Color32::from_rgb(28, 32, 38),
        Color32::from_rgb(18, 20, 26),
        Color32::from_rgb(56, 62, 72),
        Color32::from_rgb(180, 188, 198),
        Color32::WHITE,
    );
    let g = ui.painter();
    let jcols = 6usize;
    let jrows = 4usize;
    let jw = (pbox.width() - 12.0) / jcols as f32;
    let jh = (pbox.height() - 24.0) / jrows as f32;
    let mut jacks = Vec::new();
    for r in 0..jrows {
        for c in 0..jcols {
            let jc = pos2(
                pbox.min.x + 6.0 + (c as f32 + 0.5) * jw,
                pbox.min.y + 22.0 + (r as f32 + 0.5) * jh,
            );
            jacks.push(jc);
            g.circle_filled(jc + vec2(1.5, 2.5), 14.5, Color32::from_rgba_unmultiplied(0, 0, 0, 145));
            g.circle_filled(jc, 13.5, Color32::from_rgb(196, 202, 210));
            g.circle_stroke(jc, 13.5, Stroke::new(1.3, Color32::from_rgb(82, 88, 96)));
            g.circle_filled(jc, 7.6, Color32::from_rgb(8, 10, 14));
        }
    }
    if jacks.len() >= 18 {
        g.add(quad_bezier_line(
            jacks[6],
            jacks[6].lerp(jacks[3], 0.5) + vec2(0.0, 32.0),
            jacks[3],
            Stroke::new(5.2, Color32::from_rgb(255, 136, 48)),
        ));
        g.add(quad_bezier_line(
            jacks[14],
            jacks[14].lerp(jacks[4], 0.5) + vec2(14.0, 26.0),
            jacks[4],
            Stroke::new(5.2, Color32::from_rgb(74, 196, 248)),
        ));
    }

    // Bottom ESP (External Signal Processor — 5 large knobs)
    let esp = Rect::from_min_max(
        pos2(patch_x, panel.min.y + 226.0),
        pos2(patch_x + patch_w, panel.max.y - 10.0),
    );
    draw_section_box(
        ui,
        esp,
        "EXTERNAL SIGNAL PROCESSOR",
        Color32::from_rgb(28, 32, 38),
        Color32::from_rgb(20, 22, 28),
        Color32::from_rgb(56, 62, 72),
        Color32::from_rgb(160, 168, 178),
        Color32::WHITE,
    );
    let ew = (esp.width() - 8.0) / 5.0;
    for (i, lbl) in ["SIG LVL", "LOW CUT", "HI CUT", "CV ADJ", "THRESH"].iter().enumerate() {
        let r = Rect::from_min_size(pos2(esp.min.x + 4.0 + i as f32 * ew, esp.min.y + 20.0), vec2(ew, 74.0));
        changed |= draw_bound_or_static_knob(ui, r, specs, values, 4 + i, lbl, 0.35, kc, 18.5);
    }

    draw_collapsible_keyboard(ui, "korg20", w);
    changed
}

/// 3. Roland TB-303 (org.symp.acidic) — Exact Silver Brushed Aluminum 303 Layout
fn draw_acidic303_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32], time_sec: f32) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(740.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 338.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(208, 210, 206),
        Color32::from_rgb(168, 170, 166),
        Color32::from_rgb(112, 116, 122),
        true,
    );

    let kc = KnobColors {
        cap: Some(Color32::from_rgb(238, 240, 244)),
        pointer: Color32::from_rgb(28, 30, 34),
        ring_glow: Color32::from_rgb(228, 62, 42),
        tick: Color32::from_rgb(38, 40, 44),
        label: Color32::from_rgb(34, 36, 40),
        val_fg: Color32::from_rgb(186, 44, 28),
    };

    // Top Row: 6 large iconic silver knobs
    let top_labels = ["TUNING", "CUT OFF FREQ", "RESONANCE", "ENV MOD", "DECAY", "ACCENT"];
    let tw = (panel.width() - 140.0) / 6.0;
    for (i, lbl) in top_labels.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(panel.min.x + 70.0 + i as f32 * tw, panel.min.y + 10.0),
            vec2(tw, 86.0),
        );
        changed |= draw_bound_or_static_knob(ui, r, specs, values, i, lbl, 0.5, kc, 23.0);
    }

    // Middle Row: Oversized TEMPO, TRACK/PATT GROUP, MODE, VOLUME
    let mid_y = panel.min.y + 100.0;
    let mid_pos = [
        (0.13, "TEMPO", 6),
        (0.32, "PATT GROUP", 7),
        (0.51, "MODE", 8),
        (0.87, "VOLUME", 9),
    ];
    for (fx, lbl, pid) in mid_pos {
        let r = Rect::from_min_size(pos2(panel.min.x + panel.width() * fx - 50.0, mid_y), vec2(100.0, 96.0));
        changed |= draw_bound_or_static_knob(ui, r, specs, values, pid, lbl, 0.5, kc, 29.0);
    }

    // Bottom Strip: 13-key silver step keyboard + RUN/STOP + TRANSPOSE/ACCENT/SLIDE/WRITE
    let bot = Rect::from_min_max(
        pos2(panel.min.x + 18.0, panel.min.y + 206.0),
        pos2(panel.max.x - 18.0, panel.max.y - 14.0),
    );
    ui.painter().rect_stroke(
        bot,
        CornerRadius::same(4),
        Stroke::new(1.2, Color32::from_rgb(64, 68, 74)),
        StrokeKind::Inside,
    );

    draw_hw_btn(
        ui,
        Rect::from_min_size(pos2(bot.min.x + 10.0, bot.min.y + 52.0), vec2(52.0, 44.0)),
        "RUN/STOP",
        Color32::from_rgb(220, 222, 226),
        Color32::from_rgb(176, 178, 184),
        Some(true),
    );
    let notes = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B", "C"];
    let active_step = ((time_sec * 6.0) as usize) % 13;
    let kx0 = bot.min.x + 84.0;
    let kw = (bot.width() - 250.0) / 13.0;
    for (i, nlbl) in notes.iter().enumerate() {
        let is_sharp = nlbl.contains('#');
        let y_off = if is_sharp { 16.0 } else { 54.0 };
        let br = Rect::from_min_size(
            pos2(kx0 + i as f32 * kw, bot.min.y + y_off),
            vec2((kw - 4.0).max(20.0), 38.0),
        );
        draw_hw_btn(
            ui,
            br,
            nlbl,
            Color32::from_rgb(228, 230, 234),
            Color32::from_rgb(178, 180, 186),
            Some(i == active_step),
        );
    }
    let rx = bot.max.x - 154.0;
    for (i, lbl) in ["DOWN", "UP", "ACC", "SLIDE"].iter().enumerate() {
        draw_hw_btn(
            ui,
            Rect::from_min_size(pos2(rx + i as f32 * 36.0, bot.min.y + 54.0), vec2(32.0, 38.0)),
            lbl,
            Color32::from_rgb(220, 222, 226),
            Color32::from_rgb(176, 178, 184),
            Some(i == 2),
        );
    }
    changed
}

/// 4. Sequential Pro-One (org.symp.proone) — Exact Walnut + Rounded White Section Outlines
fn draw_proone_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(780.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 300.0), Sense::hover());
    paint_walnut_cheek(ui, Rect::from_min_max(panel.min, pos2(panel.min.x + 18.0, panel.max.y)));
    paint_walnut_cheek(ui, Rect::from_min_max(pos2(panel.max.x - 18.0, panel.min.y), panel.max));
    let metal = Rect::from_min_max(
        pos2(panel.min.x + 18.0, panel.min.y),
        pos2(panel.max.x - 18.0, panel.max.y),
    );
    paint_studio_chassis(
        ui,
        metal,
        Color32::from_rgb(30, 31, 35),
        Color32::from_rgb(14, 15, 18),
        Color32::from_rgb(232, 228, 216),
        false,
    );

    let kc = KnobColors {
        cap: Some(Color32::from_rgb(236, 228, 212)),
        pointer: Color32::from_rgb(18, 20, 24),
        ring_glow: Color32::from_rgb(236, 78, 72),
        tick: Color32::from_rgba_unmultiplied(236, 228, 212, 165),
        label: Color32::from_rgb(236, 228, 212),
        val_fg: Color32::from_rgb(236, 92, 84),
    };

    // Rounded white section outlines matching Pro-One reference
    let boxes = [
        (0.02, 0.04, 0.16, 0.90, "MODULATION"),
        (0.20, 0.04, 0.27, 0.30, "OSCILLATOR A"),
        (0.49, 0.04, 0.17, 0.30, "MIXER"),
        (0.68, 0.04, 0.24, 0.58, "FILTER"),
        (0.20, 0.37, 0.33, 0.26, "OSCILLATOR B"),
        (0.55, 0.37, 0.11, 0.26, "GLIDE"),
        (0.20, 0.66, 0.15, 0.28, "LFO/CLOCK"),
        (0.37, 0.66, 0.15, 0.28, "SEQ / ARP"),
        (0.54, 0.66, 0.12, 0.28, "MODE"),
        (0.68, 0.65, 0.24, 0.29, "AMPLIFIER"),
    ];
    for (fx, fy, fw, fh, title) in boxes {
        let br = Rect::from_min_size(
            pos2(metal.min.x + metal.width() * fx, metal.min.y + metal.height() * fy),
            vec2(metal.width() * fw, metal.height() * fh),
        );
        ui.painter().rect_stroke(
            br,
            CornerRadius::same(7),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(236, 232, 220, 150)),
            StrokeKind::Inside,
        );
        ui.painter().text(
            pos2(br.center().x, br.min.y + 6.0),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(8.2),
            Color32::from_rgb(236, 232, 220),
        );
    }

    // Populate exact Pro-One knobs inside their boxes
    let placements = [
        (0.06, 0.16, 4, "FIL ENV"),
        (0.06, 0.44, 5, "OSC B"),
        (0.06, 0.72, 4, "LFO"),
        (0.24, 0.12, 0, "FREQ"),
        (0.31, 0.12, 1, "OCT"),
        (0.41, 0.12, 1, "PW"),
        (0.52, 0.12, 0, "OSC A"),
        (0.58, 0.12, 2, "OSC B"),
        (0.63, 0.12, 3, "NOISE"),
        (0.71, 0.12, 6, "CUTOFF"),
        (0.77, 0.12, 7, "RES"),
        (0.83, 0.12, 8, "ENV"),
        (0.89, 0.12, 8, "KBD"),
        (0.71, 0.38, 9, "F.ATK"),
        (0.77, 0.38, 10, "F.DEC"),
        (0.83, 0.38, 11, "F.SUS"),
        (0.89, 0.38, 14, "F.REL"),
        (0.24, 0.43, 2, "B FREQ"),
        (0.31, 0.43, 3, "B OCT"),
        (0.43, 0.43, 2, "B PW"),
        (0.60, 0.43, 3, "RATE"),
        (0.71, 0.72, 12, "A.ATK"),
        (0.77, 0.72, 13, "A.DEC"),
        (0.83, 0.72, 11, "A.SUS"),
        (0.89, 0.72, 14, "A.REL"),
        (0.955, 0.40, 2, "TUNE"),
        (0.955, 0.72, 0, "VOL"),
    ];
    for (fx, fy, pid, lbl) in placements {
        let r = Rect::from_min_size(
            pos2(
                metal.min.x + metal.width() * fx - 28.0,
                metal.min.y + metal.height() * fy,
            ),
            vec2(56.0, 68.0),
        );
        changed |= draw_bound_or_static_knob(ui, r, specs, values, pid, lbl, 0.5, kc, 18.5);
    }

    draw_collapsible_keyboard(ui, "proone", w);
    changed
}

/// 5. Roland SH-101 (org.symp.sh101) — Exact 6-Section Slate Fader Layout + Seq/Arp Strip
fn draw_sh101_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(780.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 290.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(102, 106, 110),
        Color32::from_rgb(72, 76, 80),
        Color32::from_rgb(180, 186, 192),
        false,
    );

    // 6 white-bordered section headers matching SH-101 reference
    let secs = [
        (0.10, 0.21, "MODULATOR"),
        (0.21, 0.39, "VCO"),
        (0.39, 0.57, "SOURCE MIXER"),
        (0.57, 0.74, "VCF"),
        (0.74, 0.98, "ENV"),
    ];
    {
        let g = ui.painter();
        for (x0, x1, title) in secs {
            let sr = Rect::from_min_max(
                pos2(panel.min.x + panel.width() * x0, panel.min.y + 18.0),
                pos2(panel.min.x + panel.width() * x1, panel.min.y + 216.0),
            );
            g.rect_stroke(
                sr,
                CornerRadius::same(2),
                Stroke::new(0.9, Color32::from_rgba_unmultiplied(230, 234, 240, 140)),
                StrokeKind::Inside,
            );
            g.text(
                pos2(sr.center().x, sr.min.y + 9.0),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(9.5),
                Color32::from_rgb(236, 240, 244),
            );
        }
    }

    hardware::part(
        ui,
        6,
        Rect::from_min_size(panel.min + vec2(15., 47.), vec2(58., 14.)),
        Color32::WHITE,
    );
    ui.painter().text(
        panel.min + vec2(15., 70.),
        Align2::LEFT_TOP,
        "MONO-101",
        FontId::proportional(11.),
        Color32::WHITE,
    );

    // Exact SH-101 fader positions & green/orange LED cap colors
    let faders: [(f32, usize, Color32); 14] = [
        (0.11, 13, Color32::from_rgb(74, 222, 128)),
        (0.22, 2, Color32::from_rgb(255, 148, 56)),
        (0.32, 4, Color32::from_rgb(255, 148, 56)),
        (0.40, 1, Color32::from_rgb(74, 222, 128)),
        (0.44, 0, Color32::from_rgb(74, 222, 128)),
        (0.48, 3, Color32::from_rgb(74, 222, 128)),
        (0.53, 5, Color32::from_rgb(74, 222, 128)),
        (0.58, 6, Color32::from_rgb(255, 148, 56)),
        (0.62, 7, Color32::from_rgb(255, 148, 56)),
        (0.66, 8, Color32::from_rgb(255, 148, 56)),
        (0.75, 9, Color32::from_rgb(255, 148, 56)),
        (0.81, 10, Color32::from_rgb(255, 148, 56)),
        (0.93, 12, Color32::from_rgb(255, 148, 56)),
        (0.87, 11, Color32::from_rgb(255, 148, 56)),
    ];
    for (fx, pid, led) in faders {
        if let (Some(spec), Some(val)) = (specs.get(pid), values.get_mut(pid)) {
            let r = Rect::from_min_size(
                pos2(panel.min.x + panel.width() * fx, panel.min.y + 38.0),
                vec2(30.0, 168.0),
            );
            if draw_hw_fader(ui, r, spec, val, led, Color32::from_rgb(238, 242, 246)) {
                changed = true;
            }
        }
    }

    // Sequencer / Arpeggio button strip below
    let strip_labels = ["LOAD", "PLAY", "DOWN", "U&D", "UP", "HOLD", "TRANS"];
    for (i, lbl) in strip_labels.iter().enumerate() {
        let bx = panel.min.x + 128.0 + i as f32 * 48.0;
        draw_hw_btn(
            ui,
            Rect::from_min_size(pos2(bx, panel.min.y + 236.0), vec2(36.0, 22.0)),
            lbl,
            Color32::from_rgb(218, 220, 224),
            Color32::from_rgb(170, 174, 180),
            Some(i == 1),
        );
    }

    draw_collapsible_keyboard(ui, "sh101", w);
    changed
}

/// 6. Oberheim Xpander (org.symp.matrix15) — Exact 3-VFD + Cornflower Blue Bars + Block Diagram
fn draw_matrix15_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(780.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 332.0), Sense::hover());
    paint_walnut_cheek(ui, Rect::from_min_max(panel.min, pos2(panel.min.x + 14.0, panel.max.y)));
    paint_walnut_cheek(ui, Rect::from_min_max(pos2(panel.max.x - 14.0, panel.min.y), panel.max));
    let face = Rect::from_min_max(
        pos2(panel.min.x + 14.0, panel.min.y),
        pos2(panel.max.x - 14.0, panel.max.y),
    );
    paint_studio_chassis(
        ui,
        face,
        Color32::from_rgb(56, 58, 64),
        Color32::from_rgb(36, 38, 42),
        Color32::from_rgb(86, 114, 178),
        false,
    );

    let ob_blue = Color32::from_rgb(76, 108, 178);
    let mode_names = [
        "4-POLE LP",
        "3-POLE LP",
        "2-POLE LP",
        "1-POLE LP",
        "3-POLE HP",
        "2-POLE HP",
        "1-POLE HP",
        "4-POLE BP",
        "2-POLE BP",
        "NOTCH",
        "NOTCH+LP",
        "4-POLE HP",
        "PHASE",
        "3-POLE BP",
        "2LP+NOTCH",
    ];
    let m_idx = values.first().copied().unwrap_or(0.0).round().clamp(0.0, 14.0) as usize;

    // Left Column: MASTER + PROGRAMMER (Green VFD + Red STORE + 3x4 Keypad)
    let lx = face.min.x + 14.0;
    let lw = face.width() * 0.27;
    {
        let g = ui.painter();
        g.rect_filled(
            Rect::from_min_size(pos2(lx, face.min.y + 18.0), vec2(lw, 8.0)),
            CornerRadius::same(1),
            ob_blue,
        );
        g.text(
            pos2(lx + 4.0, face.min.y + 22.0),
            Align2::LEFT_CENTER,
            "MASTER",
            FontId::proportional(8.5),
            Color32::WHITE,
        );
        g.rect_filled(
            Rect::from_min_size(pos2(lx, face.min.y + 92.0), vec2(lw, 8.0)),
            CornerRadius::same(1),
            ob_blue,
        );
        g.text(
            pos2(lx + 4.0, face.min.y + 96.0),
            Align2::LEFT_CENTER,
            "PROGRAMMER",
            FontId::proportional(8.5),
            Color32::WHITE,
        );
    }
    let vfd1 = Rect::from_min_size(pos2(lx, face.min.y + 108.0), vec2(lw, 32.0));
    paint_glass_well(
        ui,
        vfd1,
        Color32::from_rgb(10, 44, 28),
        Color32::from_rgb(6, 28, 18),
        Color32::from_rgb(62, 188, 124),
    );
    ui.painter().text(
        vfd1.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        format!("S23 STRINGS · {}", mode_names[m_idx]),
        FontId::monospace(10.5),
        Color32::from_rgb(118, 255, 178),
    );

    // Red STORE + 3x4 Numeric Keypad
    draw_hw_btn(
        ui,
        Rect::from_min_size(pos2(lx + 6.0, face.min.y + 196.0), vec2(32.0, 32.0)),
        "STORE",
        Color32::from_rgb(228, 64, 56),
        Color32::from_rgb(168, 36, 32),
        None,
    );
    let keys = ["7", "8", "9", "4", "5", "6", "1", "2", "3", "-", "0", "+"];
    for (i, k) in keys.iter().enumerate() {
        let kx = lx + 64.0 + (i % 3) as f32 * 30.0;
        let ky = face.min.y + 188.0 + (i / 3) as f32 * 28.0;
        draw_hw_btn(
            ui,
            Rect::from_min_size(pos2(kx, ky), vec2(26.0, 24.0)),
            k,
            Color32::from_rgb(48, 52, 58),
            Color32::from_rgb(28, 30, 34),
            None,
        );
    }

    // Center Column: PAGE MODIFIER (2 stacked Green VFDs + 6 Encoders)
    let cx = lx + lw + 16.0;
    let cw = face.width() * 0.34;
    let vfd2 = Rect::from_min_size(pos2(cx, face.min.y + 106.0), vec2(cw, 30.0));
    let vfd3 = Rect::from_min_size(pos2(cx, face.min.y + 178.0), vec2(cw, 30.0));
    paint_glass_well(
        ui,
        vfd2,
        Color32::from_rgb(10, 44, 28),
        Color32::from_rgb(6, 28, 18),
        Color32::from_rgb(62, 188, 124),
    );
    paint_glass_well(
        ui,
        vfd3,
        Color32::from_rgb(10, 44, 28),
        Color32::from_rgb(6, 28, 18),
        Color32::from_rgb(62, 188, 124),
    );
    ui.painter().text(
        vfd2.center(),
        Align2::CENTER_CENTER,
        "MODE   CUTOFF   RES   ENV   DET   PW",
        FontId::monospace(9.5),
        Color32::from_rgb(118, 255, 178),
    );
    ui.painter().text(
        vfd3.center(),
        Align2::CENTER_CENTER,
        format!(
            " {:02}    {:4.0}   {:.1}   {:.1}  {:.2}  {:.2}",
            m_idx + 1,
            values.get(1).copied().unwrap_or(1400.0),
            values.get(2).copied().unwrap_or(1.4),
            values.get(3).copied().unwrap_or(0.5),
            values.get(4).copied().unwrap_or(0.1),
            values.get(5).copied().unwrap_or(0.45)
        ),
        FontId::monospace(9.5),
        Color32::from_rgb(118, 255, 178),
    );

    let kc = KnobColors {
        cap: Some(Color32::from_rgb(28, 30, 36)),
        pointer: Color32::WHITE,
        ring_glow: Color32::from_rgb(118, 255, 178),
        tick: Color32::from_rgb(200, 210, 224),
        label: Color32::from_rgb(228, 234, 242),
        val_fg: Color32::from_rgb(118, 255, 178),
    };
    let ew = cw / 6.0;
    for i in 0..6 {
        let r = Rect::from_min_size(pos2(cx + i as f32 * ew, face.min.y + 232.0), vec2(ew, 86.0));
        changed |= draw_bound_or_static_knob(ui, r, specs, values, i, &format!("{}", i + 1), 0.5, kc, 22.0);
    }

    // Right Column: SINGLE/MULTI PATCH PAGE SELECT (White Signal-Flow Block Diagram)
    let rx = cx + cw + 16.0;
    let rw = face.max.x - 14.0 - rx;
    let blocks = [
        (0.0, 0.14, 0.48, 0.18, "VCO 1 · PWM · MIX"),
        (0.52, 0.14, 0.48, 0.18, "MULTIMODE VCF (15)"),
        (0.0, 0.36, 0.48, 0.18, "VCO 2 · SYNC · PAN"),
        (0.52, 0.36, 0.48, 0.18, "ENVELOPE GEN · VCA"),
        (0.0, 0.58, 0.48, 0.16, "FM / LAG · CV"),
        (0.52, 0.58, 0.48, 0.16, "LFO 1-5 · MOD"),
    ];
    for (bx, by, bw, bh, lbl) in blocks {
        let br = Rect::from_min_size(
            pos2(rx + rw * bx, face.min.y + face.height() * by),
            vec2(rw * bw, face.height() * bh),
        );
        ui.painter().rect_stroke(
            br,
            CornerRadius::same(3),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(228, 232, 240, 170)),
            StrokeKind::Inside,
        );
        ui.painter().text(
            br.center(),
            Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(8.2),
            Color32::from_rgb(232, 236, 244),
        );
    }
    draw_collapsible_keyboard(ui, "matrix15", w);
    changed
}

/// 7. Korg M1 (org.symp.crystal4) — Exact Matte-Black Workstation + Yellow-Green LCD + XY Joystick
fn draw_crystal4_exact(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(760.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 250.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(42, 42, 48),
        Color32::from_rgb(24, 24, 28),
        Color32::from_rgb(76, 80, 88),
        false,
    );

    // Center Backlit Yellow-Green LCD (M1-1 00 Universe)
    let lcd_w = panel.width() * 0.34;
    let lcd = Rect::from_center_size(pos2(panel.center().x, panel.min.y + 84.0), vec2(lcd_w, 56.0));
    paint_glass_well(
        ui,
        lcd,
        Color32::from_rgb(42, 48, 18),
        Color32::from_rgb(28, 34, 12),
        Color32::from_rgb(186, 206, 68),
    );
    ui.painter().text(
        lcd.left_center() + vec2(12.0, -8.0),
        Align2::LEFT_CENTER,
        "M1-1  00 Universe",
        FontId::monospace(12.5),
        Color32::from_rgb(228, 244, 88),
    );
    ui.painter().text(
        lcd.left_center() + vec2(12.0, 10.0),
        Align2::LEFT_CENTER,
        "C+63 F+63 L-00 R-00 V+63 A+63",
        FontId::monospace(9.5),
        Color32::from_rgb(200, 224, 72),
    );

    // Left Volume + Value Faders
    if let (Some(spec), Some(val)) = (specs.first(), values.first_mut()) {
        changed |= draw_hw_fader(
            ui,
            Rect::from_min_size(pos2(panel.min.x + 88.0, panel.min.y + 42.0), vec2(32.0, 146.0)),
            spec,
            val,
            Color32::from_rgb(68, 176, 255),
            Color32::from_rgb(220, 224, 232),
        );
    }
    if let (Some(spec), Some(val)) = (specs.get(1), values.get_mut(1)) {
        changed |= draw_hw_fader(
            ui,
            Rect::from_min_size(pos2(lcd.min.x - 42.0, panel.min.y + 42.0), vec2(32.0, 146.0)),
            spec,
            val,
            Color32::from_rgb(68, 176, 255),
            Color32::from_rgb(220, 224, 232),
        );
    }

    // Left Mode Buttons (with glowing orange active button) & Right 3x4 Numeric Bank
    for i in 0..8 {
        let bx = panel.min.x + 178.0 + (i % 2) as f32 * 30.0;
        let by = panel.min.y + 52.0 + (i / 2) as f32 * 30.0;
        let is_on = i == 4;
        let g = ui.painter();
        g.circle_filled(
            pos2(bx, by),
            9.0,
            if is_on {
                Color32::from_rgb(255, 118, 62)
            } else {
                Color32::from_rgb(38, 40, 46)
            },
        );
        g.circle_stroke(pos2(bx, by), 9.0, Stroke::new(1.0, Color32::from_rgb(110, 114, 124)));
    }
    for i in 0..12 {
        let bx = lcd.max.x + 56.0 + (i % 3) as f32 * 30.0;
        let by = panel.min.y + 52.0 + (i / 3) as f32 * 30.0;
        let g = ui.painter();
        g.circle_filled(pos2(bx, by), 9.0, Color32::from_rgb(38, 40, 46));
        g.circle_stroke(pos2(bx, by), 9.0, Stroke::new(1.0, Color32::from_rgb(110, 114, 124)));
    }
    // Circular XY Joystick well bottom-left
    let joy = pos2(panel.min.x + 86.0, panel.max.y - 36.0);
    ui.painter().circle_filled(joy, 24.0, Color32::from_rgb(18, 20, 24));
    ui.painter()
        .circle_stroke(joy, 24.0, Stroke::new(1.0, Color32::from_rgb(82, 86, 94)));
    ui.painter().circle_filled(joy, 7.0, Color32::from_rgb(48, 52, 58));

    draw_collapsible_keyboard(ui, "crystal4", w);
    changed
}

fn draw_bsrack_faceplate(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32]) -> bool {
    let mut changed = false;
    let w = ui.available_width().max(640.0);
    let (panel, _) = ui.allocate_exact_size(vec2(w, 246.0), Sense::hover());
    paint_studio_chassis(
        ui,
        panel,
        Color32::from_rgb(38, 44, 56),
        Color32::from_rgb(18, 22, 28),
        Color32::from_rgb(68, 176, 255),
        false,
    );
    let kc = KnobColors {
        cap: Some(Color32::from_rgb(68, 176, 255)),
        pointer: Color32::WHITE,
        ring_glow: Color32::from_rgb(68, 176, 255),
        tick: Color32::from_rgba_unmultiplied(68, 176, 255, 155),
        label: Color32::from_rgb(232, 238, 246),
        val_fg: Color32::from_rgb(248, 132, 48),
    };
    let cols = 6usize;
    let cw = (panel.width() - 32.0) / cols as f32;
    let ch = 104.0;
    for (idx, spec) in specs.iter().enumerate() {
        if let Some(val) = values.get_mut(idx) {
            let r = Rect::from_min_size(
                pos2(
                    panel.min.x + 16.0 + (idx % cols) as f32 * cw,
                    panel.min.y + 18.0 + (idx / cols) as f32 * ch,
                ),
                vec2(cw, ch),
            );
            if draw_hw_knob(ui, r, spec, val, kc, 18.5) {
                changed = true;
            }
        }
    }
    changed
}
