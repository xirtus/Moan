//! Logic Noir dark studio look for Moan Studio.
use egui::Color32;

pub const BG: Color32 = Color32::from_rgb(0x12, 0x16, 0x1d);
pub const PANEL: Color32 = Color32::from_rgb(0x17, 0x1c, 0x25);
pub const PANEL_RAISED: Color32 = Color32::from_rgb(0x1f, 0x25, 0x30);
pub const GRID_BG: Color32 = Color32::from_rgb(0x0b, 0x0e, 0x14);
pub const TEXT: Color32 = Color32::from_rgb(0xdd, 0xe3, 0xec);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x96, 0xab);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x2d, 0x7a, 0xff);
pub const ACCENT_MUSE: Color32 = Color32::from_rgb(0x9b, 0x5d, 0xe5);
pub const ACCENT_ARIEL: Color32 = Color32::from_rgb(0x00, 0xc2, 0xa8);
pub const ACCENT_RACK: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);

const GEIST_REGULAR: &[u8] = include_bytes!("../assets/Geist-Regular.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../assets/GeistMono-Regular.ttf");
const GEIST_SEMIBOLD: &[u8] = include_bytes!("../assets/Geist-SemiBold.ttf");
const GEIST_BOLD: &[u8] = include_bytes!("../assets/Geist-Bold.ttf");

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
    // Weights the studio controls use (`studio_kit::semi` / `bold`), Geist Regular behind them.
    for (name, data) in [("GeistSemi", GEIST_SEMIBOLD), ("GeistBold", GEIST_BOLD)] {
        fonts
            .font_data
            .insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_static(data)));
        let mut family = vec![name.to_owned()];
        family.extend(fonts.families[&egui::FontFamily::Proportional].iter().cloned());
        fonts.families.insert(egui::FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);
    crate::studio_kit::WEIGHTS_READY.store(true, std::sync::atomic::Ordering::Relaxed);

    // One studio look for the whole DAW: the SYMP studios' graphite keys, dark wells,
    // pink selection and Geist SemiBold controls (see `studio_kit`).
    ctx.global_style_mut(|s| {
        s.visuals = egui::Visuals::dark();
        crate::studio_kit::apply_studio_style(s);
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = PANEL;
        s.visuals.extreme_bg_color = GRID_BG;
        s.visuals.override_text_color = Some(TEXT);
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(12.5));
        s.text_styles.insert(egui::TextStyle::Button, crate::studio_kit::semi(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, crate::studio_kit::bold(15.0));
    });
}
