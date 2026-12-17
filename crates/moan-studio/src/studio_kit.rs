// SPDX-License-Identifier: GPL-3.0-or-later
//! Moan's studio controls: the SYMP studios' graphite keyface buttons, VFD readouts and
//! pill tabs, drawn natively so the generic controls around an instrument match its panel.
//! `apply_studio_style` restyles egui's own widgets (buttons, combo boxes, text fields,
//! sliders) inside a scope to the same palette.

use egui::{
    epaint::{Mesh, Vertex},
    text::{LayoutJob, TextFormat},
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Galley, Painter, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

pub const INK: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf6);
pub const INK_SOFT: Color32 = Color32::from_rgb(0xc7, 0xd0, 0xde);
pub const INK_DIM: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xad);
pub const LABEL: Color32 = Color32::from_rgb(0x7c, 0x8a, 0xa3);
pub const KEY_TOP: Color32 = Color32::from_rgb(0x3a, 0x3d, 0x40);
pub const KEY_BOT: Color32 = Color32::from_rgb(0x22, 0x24, 0x27);
pub const KEY_EDGE: Color32 = Color32::from_rgb(0x0e, 0x0f, 0x10);
pub const WELL: Color32 = Color32::from_rgb(0x0b, 0x0f, 0x16);
pub const WELL_EDGE: Color32 = Color32::from_rgb(0x26, 0x2e, 0x3b);
pub const PANEL_TOP: Color32 = Color32::from_rgb(0x1a, 0x20, 0x2b);
pub const PANEL_BOT: Color32 = Color32::from_rgb(0x0f, 0x13, 0x1a);
pub const VFD_PINK: Color32 = Color32::from_rgb(0xf5, 0xb8, 0xff);
pub const VFD_AMBER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x4a);
pub const LED_OFF: Color32 = Color32::from_rgb(0x2a, 0x20, 0x30);

/// Set by `theme::apply` once the Geist weights are registered; until then (tests, other
/// contexts) the studio fonts fall back to the proportional family.
pub static WEIGHTS_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn weight(name: &str, size: f32) -> FontId {
    if WEIGHTS_READY.load(std::sync::atomic::Ordering::Relaxed) {
        FontId::new(size, FontFamily::Name(name.into()))
    } else {
        FontId::proportional(size)
    }
}
/// Geist SemiBold.
pub fn semi(size: f32) -> FontId {
    weight("GeistSemi", size)
}
/// Geist Bold.
pub fn bold(size: f32) -> FontId {
    weight("GeistBold", size)
}

/// Text with the studios' letter spacing (tracking in points).
pub fn spaced(painter: &Painter, text: &str, font: FontId, color: Color32, tracking: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, TextFormat { font_id: font, color, extra_letter_spacing: tracking, ..Default::default() });
    painter.layout_job(job)
}

/// Draws `galley` with its anchor at `pos`; the trailing letter space is ignored when centring.
pub fn place(painter: &Painter, galley: Arc<Galley>, pos: Pos2, align: Align2, tracking: f32, color: Color32) {
    let size = galley.size() - Vec2::new(tracking, 0.0);
    let rect = align.anchor_size(pos, size);
    painter.galley(rect.min, galley, color);
}

/// Vertical gradient fill (a two-colour mesh), inset so rounded corners stay clean.
pub fn vgrad(painter: &Painter, rect: Rect, top: Color32, bot: Color32) {
    let mut mesh = Mesh::default();
    for (pos, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bot), (rect.left_bottom(), bot)] {
        mesh.vertices.push(Vertex { pos, uv: Pos2::ZERO, color });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// A glowing LED dot.
pub fn led(painter: &Painter, center: Pos2, r: f32, color: Color32, on: bool) {
    if on {
        painter.circle_filled(center, r * 2.6, color.gamma_multiply(0.12));
        painter.circle_filled(center, r * 1.7, color.gamma_multiply(0.25));
        painter.circle_filled(center, r, color);
    } else {
        painter.circle_filled(center, r, LED_OFF);
    }
}

/// The studios' dark keyface: soft drop shadow, graphite gradient, hairline highlight.
pub fn paint_key(painter: &Painter, rect: Rect, hovered: bool, pressed: bool) {
    let r = CornerRadius::same(2);
    painter.rect_filled(rect.translate(Vec2::new(0.0, 2.0)).expand(1.0), 3, Color32::from_black_alpha(110));
    painter.rect_filled(rect, r, KEY_EDGE);
    let inner = rect.shrink(0.8);
    let (top, bot) = if pressed {
        (KEY_BOT, Color32::from_rgb(0x2c, 0x2f, 0x33))
    } else if hovered {
        (Color32::from_rgb(0x46, 0x4a, 0x4f), Color32::from_rgb(0x28, 0x2a, 0x2e))
    } else {
        (KEY_TOP, KEY_BOT)
    };
    vgrad(painter, inner, top, bot);
    painter.line_segment(
        [inner.left_top() + Vec2::new(1.0, 0.6), inner.right_top() + Vec2::new(-1.0, 0.6)],
        Stroke::new(1.0, Color32::from_white_alpha(28)),
    );
}

/// A keyface button laid out like `ui.button`. `led` adds a status LED at the left that
/// lights in that colour while `on`.
pub fn key_button(ui: &mut Ui, label: &str, on: bool, led_color: Option<Color32>) -> Response {
    let font = semi(10.5);
    let tracking = 1.2;
    let text = label.to_uppercase();
    let galley = spaced(ui.painter(), &text, font, INK, tracking);
    let pad = if led_color.is_some() { 24.0 } else { 14.0 };
    let size = Vec2::new(galley.size().x - tracking + pad + 12.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    key_in(ui, rect, &resp, &text, on, led_color, 10.5);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A keyface button in a given rectangle (for panels that place their own controls).
pub fn key_at(ui: &mut Ui, rect: Rect, id: egui::Id, label: &str, on: bool, led_color: Option<Color32>) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let size = (rect.height() * 0.44).clamp(7.5, 11.0);
    key_in(ui, rect, &resp, &label.to_uppercase(), on, led_color, size);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn key_in(ui: &Ui, rect: Rect, resp: &Response, text: &str, on: bool, led_color: Option<Color32>, size: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    paint_key(p, rect, resp.hovered(), resp.is_pointer_button_down_on());
    let tracking = size * 0.11;
    let ink = if on { INK } else if resp.hovered() { INK_SOFT } else { INK_DIM };
    let mut center = rect.center() + Vec2::new(0.0, 0.5);
    if let Some(c) = led_color {
        led(p, egui::pos2(rect.left() + 10.0, rect.center().y), 2.4, c, on);
        center.x += 5.0;
    } else if on {
        // without a LED, an engaged key shows a glowing underline in the studio pink
        let y = rect.bottom() - 3.0;
        p.line_segment([egui::pos2(rect.left() + 6.0, y), egui::pos2(rect.right() - 6.0, y)], Stroke::new(1.6, VFD_PINK));
    }
    // shrink long labels to fit
    let mut font = semi(size);
    let mut galley = spaced(p, text, font.clone(), ink, tracking);
    let room = rect.width() - if led_color.is_some() { 22.0 } else { 8.0 };
    if galley.size().x > room && galley.size().x > 0.0 {
        font.size = (size * room / galley.size().x).max(6.5);
        galley = spaced(p, text, font, ink, tracking * room / galley.size().x);
    }
    place(p, galley, center, Align2::CENTER_CENTER, tracking, ink);
}

/// A panel key that lights up in its section colour while on (lit cap, dark legend),
/// graphite keyface while off.
pub fn lit_key_at(ui: &mut Ui, rect: Rect, id: egui::Id, label: &str, on: bool, color: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if on {
            p.rect_filled(rect.expand(2.0), CornerRadius::same(4), color.gamma_multiply(0.18));
            p.rect_filled(rect, CornerRadius::same(2), KEY_EDGE);
            let top = color.lerp_to_gamma(Color32::WHITE, 0.25);
            let bot = color.lerp_to_gamma(Color32::BLACK, 0.18);
            vgrad(p, rect.shrink(0.8), top, bot);
            p.line_segment([rect.left_top() + Vec2::new(2.0, 1.4), rect.right_top() + Vec2::new(-2.0, 1.4)], Stroke::new(1.0, Color32::from_white_alpha(90)));
        } else {
            paint_key(p, rect, resp.hovered(), resp.is_pointer_button_down_on());
        }
        let text = label.to_uppercase();
        let size = (rect.height() * 0.42).clamp(7.0, 11.0);
        let ink = if on { Color32::from_rgb(0x0b, 0x0e, 0x14) } else if resp.hovered() { INK } else { INK_SOFT };
        let tracking = size * 0.1;
        let mut g = spaced(p, &text, semi(size), ink, tracking);
        let room = rect.width() - 6.0;
        if g.size().x > room && g.size().x > 0.0 {
            let k = room / g.size().x;
            g = spaced(p, &text, semi((size * k).max(6.0)), ink, tracking * k);
        }
        place(p, g, rect.center() + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, tracking, ink);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A rounded tab ("1 2 3 G", page tabs) as on the studios' ENV and LFO cards.
pub fn pill(ui: &mut Ui, label: &str, on: bool, accent: Color32) -> Response {
    let font = semi(9.5);
    let text = label.to_uppercase();
    let galley = spaced(ui.painter(), &text, font, INK, 1.1);
    let size = Vec2::new((galley.size().x + 16.0).max(24.0), 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(10), WELL);
        let edge = if on { accent } else if resp.hovered() { Color32::from_rgb(0x3a, 0x42, 0x52) } else { WELL_EDGE };
        if on {
            p.rect_stroke(rect.expand(1.5), CornerRadius::same(11), Stroke::new(2.0, accent.gamma_multiply(0.25)), StrokeKind::Inside);
        }
        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, edge), StrokeKind::Inside);
        let ink = if on { INK } else { INK_DIM };
        let g = spaced(p, &text, semi(9.5), ink, 1.1);
        place(p, g, rect.center() + Vec2::new(0.0, 0.5), Align2::CENTER_CENTER, 1.1, ink);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// What a click on the VFD did.
pub enum VfdClick {
    Previous,
    Next,
    /// The middle (name) zone, as a response so a menu can hang off it.
    Name(Response),
}

/// The SYMP family VFD: number, name and two amber status lines, with previous / next
/// zones at the ends, as every studio's header display.
pub fn vfd(ui: &mut Ui, width: f32, number: &str, name: &str, top: &str, bottom: &str, glow: Color32) -> VfdClick {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
    let id = ui.id().with(("studio-vfd", ui.next_auto_id()));
    let prev = ui.interact(Rect::from_min_size(rect.min, Vec2::new(34.0, rect.height())), id.with(0), Sense::click());
    let next = ui.interact(Rect::from_min_max(rect.right_top() - Vec2::new(34.0, 0.0), rect.max), id.with(2), Sense::click());
    let mid = ui.interact(Rect::from_min_max(rect.min + Vec2::new(34.0, 0.0), rect.max - Vec2::new(34.0, 0.0)), id.with(1), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(0x12, 0x14, 0x16));
        let glass = rect.shrink2(Vec2::new(5.0, 4.0));
        p.rect_filled(glass, CornerRadius::same(2), Color32::from_rgb(0x07, 0x06, 0x0b));
        vgrad(p, glass.shrink(0.5), Color32::from_rgb(0x0b, 0x08, 0x12), Color32::from_rgb(0x06, 0x05, 0x0a));
        let glow_text = |g: Arc<Galley>, at: Pos2, align: Align2, tracking: f32, color: Color32| {
            let size = g.size() - Vec2::new(tracking, 0.0);
            let r = align.anchor_size(at, size);
            for (dx, dy) in [(-0.6, 0.0), (0.6, 0.0), (0.0, -0.6), (0.0, 0.6)] {
                p.galley(r.min + Vec2::new(dx, dy), g.clone(), color.gamma_multiply(0.22));
            }
            p.galley(r.min, g, color);
        };
        let cy = glass.center().y + 1.0;
        let chevron = |x: f32, dir: f32, hot: bool| {
            let c = if hot { INK } else { glow.gamma_multiply(0.7) };
            p.line_segment([egui::pos2(x + 3.0 * dir, cy - 6.0), egui::pos2(x - 3.0 * dir, cy)], Stroke::new(1.8, c));
            p.line_segment([egui::pos2(x - 3.0 * dir, cy), egui::pos2(x + 3.0 * dir, cy + 6.0)], Stroke::new(1.8, c));
        };
        chevron(glass.left() + 14.0, 1.0, prev.hovered());
        chevron(glass.right() - 14.0, -1.0, next.hovered());
        let num = spaced(p, number, FontId::proportional(17.0), glow, 2.0);
        let num_w = num.size().x;
        glow_text(num, egui::pos2(glass.left() + 30.0, cy), Align2::LEFT_CENTER, 2.0, glow);
        let status_w = [top, bottom]
            .iter()
            .map(|t| spaced(p, &t.to_uppercase(), semi(8.5), VFD_AMBER, 1.6).size().x)
            .fold(0.0f32, f32::max);
        let name_x = glass.left() + 30.0 + num_w + 12.0;
        let room = (glass.right() - 34.0 - status_w - 10.0 - name_x).max(40.0);
        let mut chars: Vec<char> = name.to_uppercase().chars().collect();
        let mut text: String = chars.iter().collect();
        let mut g = spaced(p, &text, FontId::proportional(17.0), glow, 3.0);
        while g.size().x > room && chars.len() > 4 {
            chars.pop();
            while chars.last() == Some(&' ') {
                chars.pop();
            }
            text = chars.iter().collect::<String>() + "…";
            g = spaced(p, &text, FontId::proportional(17.0), glow, 3.0);
        }
        glow_text(g, egui::pos2(name_x, cy), Align2::LEFT_CENTER, 3.0, if mid.hovered() { INK } else { glow });
        for (t, dy) in [(top, -7.0), (bottom, 7.0)] {
            let g = spaced(p, &t.to_uppercase(), semi(8.5), VFD_AMBER, 1.6);
            glow_text(g, egui::pos2(glass.right() - 32.0, cy + dy), Align2::RIGHT_CENTER, 1.6, VFD_AMBER);
        }
        // mesh and glare over the glass
        let mut y = glass.top() + 2.0;
        while y < glass.bottom() {
            p.line_segment([egui::pos2(glass.left(), y), egui::pos2(glass.right(), y)], Stroke::new(0.5, Color32::from_black_alpha(70)));
            y += 3.0;
        }
        p.line_segment([glass.left_top() + Vec2::new(2.0, 1.0), glass.right_top() + Vec2::new(-2.0, 1.0)], Stroke::new(1.0, Color32::from_white_alpha(16)));
    }
    for r in [&prev, &mid, &next] {
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    if prev.clicked() {
        VfdClick::Previous
    } else if next.clicked() {
        VfdClick::Next
    } else {
        VfdClick::Name(mid)
    }
}

/// Restyles egui's own widgets inside a scope to the studio palette: graphite keys,
/// dark wells for text and combo boxes, pink selection, Geist SemiBold on buttons.
pub fn apply_studio_style(style: &mut egui::Style) {
    let v = &mut style.visuals;
    let r = CornerRadius::same(3);
    v.panel_fill = Color32::from_rgb(0x0f, 0x13, 0x1a);
    v.window_fill = Color32::from_rgb(0x10, 0x14, 0x1b);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x26, 0x2e, 0x3b));
    v.extreme_bg_color = Color32::from_rgb(0x05, 0x07, 0x0b);
    v.faint_bg_color = Color32::from_rgb(0x14, 0x18, 0x20);
    v.override_text_color = None;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xd5, 0x8b, 0xff, 70);
    v.selection.stroke = Stroke::new(1.0, VFD_PINK);
    v.hyperlink_color = Color32::from_rgb(0x8f, 0xe4, 0xff);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.55 };
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = Color32::from_rgb(0x14, 0x18, 0x20);
    w.noninteractive.weak_bg_fill = Color32::from_rgb(0x14, 0x18, 0x20);
    w.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x1f, 0x25, 0x30));
    w.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(0xa9, 0xb3, 0xc4));
    w.inactive.bg_fill = Color32::from_rgb(0x2b, 0x2e, 0x32);
    w.inactive.weak_bg_fill = Color32::from_rgb(0x2b, 0x2e, 0x32);
    w.inactive.bg_stroke = Stroke::new(0.8, KEY_EDGE);
    w.inactive.fg_stroke = Stroke::new(1.0, INK_SOFT);
    w.hovered.bg_fill = Color32::from_rgb(0x38, 0x3c, 0x42);
    w.hovered.weak_bg_fill = Color32::from_rgb(0x38, 0x3c, 0x42);
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x4a, 0x52, 0x62));
    w.hovered.fg_stroke = Stroke::new(1.2, INK);
    w.active.bg_fill = Color32::from_rgb(0x1c, 0x1e, 0x22);
    w.active.weak_bg_fill = Color32::from_rgb(0x1c, 0x1e, 0x22);
    w.active.bg_stroke = Stroke::new(1.0, VFD_PINK);
    w.active.fg_stroke = Stroke::new(1.5, INK);
    w.open = w.active;
    for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.corner_radius = r;
        s.expansion = 0.0;
    }
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.interact_size.y = 22.0;
    style.spacing.slider_rail_height = 5.0;
    style.text_styles.insert(egui::TextStyle::Button, semi(11.5));
    style.text_styles.insert(egui::TextStyle::Small, semi(9.5));
}
