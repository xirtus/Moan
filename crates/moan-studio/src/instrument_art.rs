//! Symbolic instrument art for track headers and the workspace's folded tiles: the SYMP
//! instrument's own studio panel (rendered from its SVG), the PMS instrument's photoreal plate,
//! or, for SYMP instruments without studio SVG, a small nameplate in the family style.

use crate::model::Track;
use egui::{pos2, vec2, Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, TextureHandle};
use std::collections::HashMap;

/// What the track plays, as far as its art goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Art {
    Symp(&'static str),
    Pms(usize),
}

pub fn art_for(t: &Track) -> Option<Art> {
    if t.icon.is_some() {
        return None;
    }
    if let Some(i) = crate::pms_routing::stage::plate_index(t) {
        return Some(Art::Pms(i));
    }
    let symp = t.symp.as_ref()?;
    moan_symp::find_entry(&symp.id).map(|entry| Art::Symp(entry.id))
}

/// The width the art wants for a given height (studio panels and plates are landscape).
pub fn width_for(art: Art, height: f32) -> f32 {
    match art {
        Art::Symp(_) => height * 1.45,
        Art::Pms(_) => height * 1.6,
    }
}

/// A short label for the instrument: "HexaFM", "Concert Grand".
pub fn label(art: Art) -> String {
    match art {
        Art::Symp(id) => moan_symp::find_entry(id)
            .map(|e| e.name.trim_start_matches("SYMP ").to_string())
            .unwrap_or_default(),
        Art::Pms(i) => crate::pms_routing::stage::plate_name(i).to_string(),
    }
}

/// Paints the track's instrument art into `r`. Returns false when the track has none, so the
/// caller can draw its usual icon.
pub fn paint(g: &Painter, r: Rect, t: &Track) -> bool {
    match art_for(t) {
        Some(art) => {
            paint_art(g, r, art);
            true
        }
        None => false,
    }
}

pub fn paint_art(g: &Painter, r: Rect, art: Art) {
    let radius = CornerRadius::same(4);
    match art {
        Art::Pms(i) => {
            g.rect_filled(r, radius, Color32::from_rgb(16, 17, 20));
            crate::pms_routing::stage::paint_plate_thumb(g, r.shrink(1.0), i);
        }
        Art::Symp(id) => {
            if !panel_still(g, r, id) {
                nameplate(g, r, id);
            }
        }
    }
    g.rect_stroke(r, radius, Stroke::new(1.0, Color32::from_black_alpha(200)), StrokeKind::Inside);
}

type Stills = HashMap<(&'static str, [u32; 2]), Option<TextureHandle>>;

/// The studio panel's still, cropped to its top (nameplate and controls) to fill `r`.
fn panel_still(g: &Painter, r: Rect, id: &'static str) -> bool {
    let Some(svg) = crate::symp_faceplates::thumbnail_svg(id) else {
        return false;
    };
    let ppp = g.ctx().pixels_per_point();
    // Rasterise the whole panel at the width of `r`, then show the part that fills `r`.
    let px_w = ((r.width() * ppp).round() as u32).clamp(8, 2048);
    let px = [px_w, (px_w as f32 * 0.72).round() as u32];
    let id_key = egui::Id::unique("instrument-art-stills");
    let ctx = g.ctx().clone();
    // Take the cache out of the context first: loading a texture locks the context too.
    let stills = ctx.data_mut(|d| d.get_temp_mut_or_default::<std::sync::Arc<std::sync::Mutex<Stills>>>(id_key).clone());
    let texture = {
        let mut stills = stills.lock().unwrap_or_else(|e| e.into_inner());
        stills
            .entry((id, px))
            .or_insert_with(|| {
                crate::symp_faceplates::svg_layers::rasterise_doc(&svg, px)
                    .map(|image| ctx.load_texture(format!("still:{id}:{}x{}", px[0], px[1]), image, egui::TextureOptions::LINEAR))
            })
            .clone()
    };
    let Some(texture) = texture else {
        return false;
    };
    let full_h = r.width() * px[1] as f32 / px[0] as f32;
    let v = (r.height() / full_h).min(1.0);
    g.rect_filled(r, CornerRadius::same(4), Color32::from_rgb(9, 10, 12));
    g.image(
        texture.id(),
        Rect::from_min_size(r.min, vec2(r.width(), r.height().min(full_h))),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, v)),
        Color32::WHITE,
    );
    true
}

/// Family-style nameplate: faded-black brushed face, letter-spaced brand, a VFD strip in the
/// instrument's colour and a row of keys.
fn nameplate(g: &Painter, r: Rect, id: &str) {
    let accent = crate::symp_ui::accent_for(id);
    let top = Color32::from_rgb(0x26, 0x28, 0x2c);
    let bottom = Color32::from_rgb(0x14, 0x15, 0x18);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), top);
    mesh.colored_vertex(r.right_top(), top);
    mesh.colored_vertex(r.right_bottom(), bottom);
    mesh.colored_vertex(r.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    g.add(mesh);
    let h = r.height();
    let name = moan_symp::find_entry(id)
        .map(|e| e.name.trim_start_matches("SYMP ").to_uppercase())
        .unwrap_or_default();
    let font = crate::studio_kit::bold((h * 0.2).clamp(6.0, 14.0));
    let job = egui::text::LayoutJob::single_section(
        name,
        egui::TextFormat {
            font_id: font,
            color: Color32::from_rgb(0xd4, 0xd7, 0xdc),
            extra_letter_spacing: h * 0.05,
            ..Default::default()
        },
    );
    let galley = g.layout_job(job);
    let clip = g.with_clip_rect(r.shrink(2.0));
    clip.galley(pos2(r.left() + h * 0.12, r.top() + h * 0.1), galley, Color32::WHITE);
    // VFD strip.
    let vfd = Rect::from_min_size(pos2(r.left() + h * 0.12, r.top() + h * 0.42), vec2(r.width() * 0.62, h * 0.2));
    g.rect_filled(vfd, CornerRadius::same(2), Color32::from_rgb(0x0a, 0x0f, 0x0d));
    let line = Rect::from_center_size(vfd.center(), vec2(vfd.width() * 0.8, (h * 0.035).max(1.0)));
    g.rect_filled(line, CornerRadius::ZERO, accent.gamma_multiply(0.85));
    // Keys with LEDs.
    let n = 4;
    let kw = r.width() * 0.13;
    for k in 0..n {
        let kx = r.left() + h * 0.12 + k as f32 * (kw + h * 0.06);
        let key = Rect::from_min_size(pos2(kx, r.top() + h * 0.72), vec2(kw, h * 0.16));
        g.rect_filled(key, CornerRadius::same(1), Color32::from_rgb(0x3a, 0x3d, 0x40));
        let led = if k == 0 { accent } else { Color32::from_rgb(0x3a, 0x2f, 0x2a) };
        g.circle_filled(pos2(key.center().x, key.top() - h * 0.05), (h * 0.025).max(0.8), led);
    }
}
