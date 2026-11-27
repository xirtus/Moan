//! Logic Noir dark studio look for Moan Studio.
use egui::{Color32, CornerRadius, Stroke};

pub const BG: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1f);
pub const PANEL: Color32 = Color32::from_rgb(0x24, 0x24, 0x28);
pub const PANEL_RAISED: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x33);
pub const GRID_BG: Color32 = Color32::from_rgb(0x13, 0x13, 0x16);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xeb);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x94, 0x94, 0x9e);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x2d, 0x7a, 0xff);
pub const ACCENT_MUSE: Color32 = Color32::from_rgb(0x9b, 0x5d, 0xe5);
pub const ACCENT_ARIEL: Color32 = Color32::from_rgb(0x00, 0xc2, 0xa8);
pub const ACCENT_RACK: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);

const GEIST_REGULAR: &[u8] = include_bytes!("../assets/Geist-Regular.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../assets/GeistMono-Regular.ttf");

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Geist".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(GEIST_REGULAR)),
    );
    fonts.font_data.insert(
        "GeistMono".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(GEIST_MONO)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "Geist".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "GeistMono".to_owned());
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = GRID_BG;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x32, 0x32, 0x38);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x32, 0x32, 0x38);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x40, 0x40, 0x48);
    v.widgets.active.weak_bg_fill = ACCENT_BLUE;
    v.selection.bg_fill = ACCENT_BLUE;
    let r = CornerRadius::same(4);
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.corner_radius = r;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x11, 0x11, 0x14));
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x40));
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 2.0);
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(12.5));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(12.5));
    });
}
