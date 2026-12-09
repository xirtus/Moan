//! The Audio FX plug-in picker (Logic: the insert slot's plug-in menu): a search field, the
//! categories as submenus, and a flat result list while a search is typed.
//!
//! The categories are Logic's, in its order, so the menu reads the same as a Logic channel
//! strip's. Categories with no effect yet are shown disabled rather than hidden, which keeps
//! the list stable as effects are added. Installed third-party plug-ins (CLAP, VST3, Audio Units)
//! follow in a submenu for each format, from the catalog in `crate::plugins`.
use crate::hosted_plugins::{Format, PluginInfo, Scan};
use crate::i18n::tr;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui};
use prowave_engine::FxKind;

/// Logic's Audio FX categories, in the order of its menu.
pub const CATEGORIES: [&str; 14] = [
    "Amps and Pedals",
    "Delay",
    "Distortion",
    "Dynamics",
    "EQ",
    "Filter",
    "Imaging",
    "Metering",
    "Modulation",
    "Multi Effects",
    "Pitch",
    "Reverb",
    "Specialized",
    "Utility",
];

/// Curated accent colour for each Audio FX category (used for badges, card rails and glyphs).
pub fn category_color(cat: &str) -> Color32 {
    match cat {
        "EQ" => Color32::from_rgb(0x2d, 0xb8, 0xb8),
        "Dynamics" => Color32::from_rgb(0xf2, 0xa8, 0x2c),
        "Reverb" => Color32::from_rgb(0x9b, 0x62, 0xeb),
        "Delay" => Color32::from_rgb(0x3a, 0x9b, 0xff),
        "Distortion" => Color32::from_rgb(0xec, 0x52, 0x4b),
        "Amps and Pedals" => Color32::from_rgb(0xe8, 0x76, 0x32),
        "Modulation" => Color32::from_rgb(0xd8, 0x54, 0xc0),
        "Filter" => Color32::from_rgb(0x38, 0xc9, 0x7c),
        "Imaging" => Color32::from_rgb(0x52, 0x9e, 0xe8),
        "Metering" => Color32::from_rgb(0x64, 0xd4, 0x64),
        "Multi Effects" => Color32::from_rgb(0x7c, 0x78, 0xf2),
        "Pitch" => Color32::from_rgb(0xe6, 0x8a, 0xc2),
        "Utility" => Color32::from_rgb(0x88, 0x94, 0xa8),
        _ => Color32::from_rgb(0x6b, 0x8a, 0xd6),
    }
}

/// Curated badge colour for a plug-in format label ("Built-in", "Audio Unit", "CLAP", "VST3",
/// "LADSPA", "Vamp").
pub fn format_badge_color(format: &str) -> Color32 {
    match format {
        "Built-in" => Color32::from_rgb(0x3a, 0x8a, 0xf2),
        "Audio Unit" | "AU" => Color32::from_rgb(0x9b, 0x5d, 0xe5),
        "CLAP" => Color32::from_rgb(0x00, 0xc2, 0xa8),
        "VST3" => Color32::from_rgb(0xf5, 0x9e, 0x0b),
        "LADSPA" => Color32::from_rgb(0x38, 0xc9, 0x7c),
        "Vamp" => Color32::from_rgb(0xec, 0x5a, 0x64),
        _ => Color32::from_rgb(0x78, 0x82, 0x96),
    }
}

/// Short descriptive subtitle for built-in Moan/ProWave effects shown on preview cards.
pub fn effect_tagline(kind: FxKind) -> &'static str {
    match kind {
        FxKind::Amp => "Guitar amp & cabinet modeller",
        FxKind::Delay => "Stereo tape & sync echo",
        FxKind::Overdrive => "Warm analog saturation",
        FxKind::Decimator => "Bitcrusher & sample-rate reducer",
        FxKind::LoFi => "Vintage grit & vinyl warmth",
        FxKind::Compressor => "Studio VCA dynamics processor",
        FxKind::MultiComp => "4-band split dynamics",
        FxKind::Gate => "Precision noise gate",
        FxKind::Limiter => "Brickwall mastering limiter",
        FxKind::ChannelEq => "5-band parametric channel EQ",
        FxKind::MultiEq => "8-band graphic/parametric EQ",
        FxKind::PultEq => "Tube passive program EQ",
        FxKind::KestrelEq => "Sculpting resonant EQ",
        FxKind::Filter => "Resonant multimode filter",
        FxKind::Chorus => "Lush stereo modulation",
        FxKind::Phaser => "Multi-stage swept phaser",
        FxKind::Reverb => "Convolution & hall reverb",
        FxKind::Plugin => "External LADSPA processor",
    }
}

/// Draws a crisp vector glyph for an Audio FX category at `c` (approx 14×14 px).
pub fn draw_category_glyph(g: &Painter, c: Pos2, cat: &str, col: Color32) {
    let s = Stroke::new(1.3, col);
    match cat {
        "EQ" => {
            // Smooth bell/shelf EQ curve.
            let pts = vec![
                c + vec2(-6.0, 2.0),
                c + vec2(-3.0, 1.5),
                c + vec2(-1.0, -3.8),
                c + vec2(1.5, -3.5),
                c + vec2(3.5, 2.8),
                c + vec2(6.0, 1.0),
            ];
            g.add(Shape::line(pts, s));
            g.circle_filled(c + vec2(0.2, -3.6), 1.4, col);
        }
        "Dynamics" => {
            // Transfer curve with knee.
            g.add(Shape::line(
                vec![c + vec2(-5.5, 5.0), c + vec2(0.0, -1.0), c + vec2(5.5, -2.6)],
                s,
            ));
            g.circle_filled(c + vec2(0.0, -1.0), 1.5, col);
        }
        "Reverb" => {
            // Decaying impulse tail bars.
            for (i, h) in [5.0f32, 3.8, 2.6, 1.6, 0.9].into_iter().enumerate() {
                let x = c.x - 5.0 + i as f32 * 2.5;
                g.line_segment([pos2(x, c.y + 4.5), pos2(x, c.y + 4.5 - h * 1.7)], s);
            }
        }
        "Delay" => {
            // Three echoing pulses shrinking right.
            for (dx, r, alpha) in [(-4.0f32, 2.4f32, 240u8), (0.5, 1.8, 175), (4.5, 1.3, 115)] {
                g.circle_filled(
                    c + vec2(dx, 0.0),
                    r,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha),
                );
            }
        }
        "Distortion" => {
            // Hard-clipped waveform.
            g.add(Shape::line(
                vec![
                    c + vec2(-6.0, 0.0),
                    c + vec2(-4.0, -4.0),
                    c + vec2(-1.0, -4.0),
                    c + vec2(1.0, 4.0),
                    c + vec2(4.0, 4.0),
                    c + vec2(6.0, 0.0),
                ],
                s,
            ));
        }
        "Amps and Pedals" => {
            // Amp cabinet + speaker cone.
            let box_r = Rect::from_center_size(c, vec2(11.0, 9.0));
            g.rect_stroke(box_r, 1.5, s, StrokeKind::Middle);
            g.circle_stroke(c + vec2(0.0, 0.8), 2.5, s);
        }
        "Modulation" => {
            // Sweeping LFO sine wave.
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let x = c.x - 5.5 + t * 11.0;
                    let y = c.y - (t * std::f32::consts::TAU).sin() * 3.8;
                    pos2(x, y)
                })
                .collect();
            g.add(Shape::line(pts, s));
        }
        "Filter" => {
            // Low-pass filter slope with resonant peak.
            g.add(Shape::line(
                vec![
                    c + vec2(-6.0, -1.0),
                    c + vec2(-1.0, -1.0),
                    c + vec2(0.8, -4.2),
                    c + vec2(2.6, 0.0),
                    c + vec2(5.5, 4.5),
                ],
                s,
            ));
        }
        _ => {
            // Plug / audio jack diamond.
            g.circle_stroke(c, 4.2, s);
            g.circle_filled(c, 1.6, col);
        }
    }
}

/// Draws a crisp magnifying glass search icon at `c`.
pub fn draw_search_glyph(g: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3, col);
    g.circle_stroke(c + vec2(-1.2, -1.2), 3.6, s);
    g.line_segment([c + vec2(1.4, 1.4), c + vec2(4.5, 4.5)], Stroke::new(1.5, col));
}

/// Draws a compact rounded format/count pill badge aligned to `right_center`.
pub fn draw_badge_pill(g: &Painter, right_center: Pos2, text: &str, col: Color32) -> f32 {
    let font = FontId::proportional(9.5);
    let tw = g
        .layout_no_wrap(text.to_string(), font.clone(), col)
        .size()
        .x;
    let w = (tw + 10.0).max(24.0);
    let r = Rect::from_min_size(pos2(right_center.x - w, right_center.y - 7.5), vec2(w, 15.0));
    g.rect_filled(
        r,
        7.5,
        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36),
    );
    g.rect_stroke(
        r,
        7.5,
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150)),
        StrokeKind::Inside,
    );
    g.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        col.lerp_to_gamma(Color32::WHITE, 0.45),
    );
    w
}

/// Renders a visual plug-in preview card (category accent rail, vector icon tile, title,
/// subtitle, format pill badge) and returns its click response.
pub fn plugin_preview_card(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    cat: &str,
    badge: &str,
    badge_col: Color32,
) -> egui::Response {
    let h = 34.0;
    let w = ui.available_width().max(240.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let g = ui.painter();
    let cat_col = category_color(cat);
    let hot = resp.hovered();
    let bg = if hot {
        Color32::from_rgb(0x2d, 0x31, 0x3c)
    } else {
        Color32::from_rgb(0x21, 0x22, 0x28)
    };
    g.rect_filled(rect, 5.0, bg);
    g.rect_stroke(
        rect,
        5.0,
        Stroke::new(
            1.0,
            if hot {
                cat_col.lerp_to_gamma(Color32::WHITE, 0.15)
            } else {
                Color32::from_rgb(0x31, 0x32, 0x3b)
            },
        ),
        StrokeKind::Inside,
    );
    // Left category accent bar.
    let rail = Rect::from_min_size(rect.min + vec2(0.5, 4.0), vec2(3.0, h - 8.0));
    g.rect_filled(rail, 1.5, cat_col);

    // Tinted icon tile.
    let tile = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(22.0, 22.0));
    g.rect_filled(
        tile,
        4.5,
        Color32::from_rgba_unmultiplied(cat_col.r(), cat_col.g(), cat_col.b(), 34),
    );
    draw_category_glyph(g, tile.center(), cat, cat_col.lerp_to_gamma(Color32::WHITE, 0.35));

    // Format badge on the right.
    let badge_w = draw_badge_pill(g, pos2(rect.right() - 6.0, rect.center().y), badge, badge_col);

    // Title + subtitle.
    let text_left = tile.right() + 8.0;
    let max_text_w = (rect.right() - badge_w - 14.0 - text_left).max(40.0);
    let title_font = FontId::proportional(11.5);
    let sub_font = FontId::proportional(9.5);
    let shown_title = crate::mixer::elide(g, title, &title_font, max_text_w);
    let shown_sub = crate::mixer::elide(g, subtitle, &sub_font, max_text_w);
    g.text(
        pos2(text_left, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        shown_title,
        title_font,
        if hot { Color32::WHITE } else { Color32::from_rgb(0xe6, 0xe6, 0xec) },
    );
    g.text(
        pos2(text_left, rect.bottom() - 9.5),
        Align2::LEFT_CENTER,
        shown_sub,
        sub_font,
        Color32::from_rgb(0x8e, 0x90, 0x9e),
    );
    resp
}

/// What the user chose in the picker.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Pick {
    Effect(FxKind),
    /// A LADSPA plug-in found on this computer.
    Plugin(crate::plugins::PluginId),
    /// An installed CLAP, VST3 or Audio Unit plug-in.
    Hosted(crate::hosted_plugins::PluginInfo),
    /// A built-in Project SYMP pure-Rust stereo studio effect (`moan_symp::CATALOG` ID).
    SympFx(&'static str),
}

/// The formats of hosted plug-ins, in the order of the picker's submenus (Logic has one,
/// "Audio Units").
const FORMATS: [Format; 3] = [Format::AudioUnit, Format::Clap, Format::Vst3];

/// The category Logic files `kind` under.
pub fn category(kind: FxKind) -> &'static str {
    match kind {
        FxKind::Amp => "Amps and Pedals",
        FxKind::Delay => "Delay",
        FxKind::Overdrive | FxKind::Decimator | FxKind::LoFi => "Distortion",
        FxKind::Compressor | FxKind::MultiComp | FxKind::Gate | FxKind::Limiter => "Dynamics",
        FxKind::ChannelEq | FxKind::MultiEq | FxKind::PultEq | FxKind::KestrelEq => "EQ",
        FxKind::Filter => "Filter",
        FxKind::Chorus | FxKind::Phaser => "Modulation",
        FxKind::Reverb => "Reverb",
        FxKind::Plugin => "Specialized",
    }
}

/// Whether `kind` matches a search: its name, ignoring case and surrounding spaces. An empty
/// search matches everything.
pub fn matches(kind: FxKind, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || kind.name().to_lowercase().contains(&query)
}

/// The tallest a list in a menu may be: about as tall as the main menu (the categories), and
/// never more than three quarters of the window. A submenu with hundreds of plug-ins (one
/// vendor's whole bundle) scrolls instead of running off the screen, and a small window gets a
/// short list rather than a cut-off one.
const LIST_HEIGHT: f32 = 360.0;

fn list_height(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() * 0.75).clamp(120.0, LIST_HEIGHT)
}

/// The look of the picker's menus: egui's menu style, but with no space above the first row and
/// below the last. A submenu opens with its top at the top of the row that opened it, so with
/// the usual 6-point margin its first row sat 7 points lower than the name it belongs to.
pub fn popup_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.menu_margin = egui::Margin::symmetric(4, 0);
}

/// The popup of a slot's plug-in menu: it closes when the user clicks outside it or chooses
/// something (the caller closes it then), not when the user clicks inside, which used to close
/// it as soon as the search field was clicked.
pub fn popup(slot: &egui::Response) -> egui::Popup<'_> {
    egui::Popup::menu(slot)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .style(popup_style)
}

/// Runs `add_rows` inside a vertical scroll area as tall as the window allows. The area
/// shrinks to its content, so a short list is as tall as its rows.
fn scrolled<R>(ui: &mut Ui, add_rows: impl FnOnce(&mut Ui) -> R) -> R {
    let height = list_height(ui);
    egui::ScrollArea::vertical()
        .max_height(height)
        .auto_shrink([true, true])
        .show(ui, add_rows)
        .inner
}

/// Quick-filter category pills shown at the top of the browser when search is empty.
const QUICK_CATS: [(&str, &str); 6] = [
    ("EQ", "EQ"),
    ("Dyn", "Dynamics"),
    ("Verb", "Reverb"),
    ("Dly", "Delay"),
    ("Dist", "Distortion"),
    ("Mod", "Modulation"),
];

/// Draws the picker into `ui` and returns the choice, if the user made one. `search` is kept
/// by the caller so the field survives the frames the menu is open.
pub fn show(ui: &mut Ui, search: &mut String) -> Option<Pick> {
    // The first time a picker opens, the installed plug-ins are listed in the background.
    crate::hosted_plugins::scan(false);
    let catalog = crate::hosted_plugins::catalog();
    ui.set_min_width(280.0);

    // Sleek search row: stays at the very top so keyboard & hit-test focus are immediate.
    ui.horizontal(|ui| {
        let (icon_r, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
        draw_search_glyph(ui.painter(), icon_r.center(), Color32::from_gray(0x9a));
        let edit_w = if search.is_empty() {
            (ui.available_width()).max(140.0)
        } else {
            (ui.available_width() - 24.0).max(120.0)
        };
        ui.add(
            egui::TextEdit::singleline(search)
                .hint_text(tr("Search"))
                .desired_width(edit_w),
        );
        if !search.is_empty() && ui.small_button("×").clicked() {
            search.clear();
        }
    });

    let filter_id = ui.scope_id().with("picker_cat_filter");
    let mut active_cat: Option<&'static str> = ui.ctx().data(|d| d.get_temp(filter_id));

    let mut picked = None;
    if search.trim().is_empty() {
        // Quick category filter pills row (macOS/KDE pill chips with category dot).
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (short, full) in QUICK_CATS {
                let on = active_cat == Some(full);
                let col = category_color(full);
                let font = FontId::proportional(10.0);
                let tw = ui
                    .painter()
                    .layout_no_wrap(short.to_string(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                let (r, resp) = ui.allocate_exact_size(vec2(tw + 18.0, 18.0), Sense::click());
                let g = ui.painter();
                let bg = if on {
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 64)
                } else if resp.hovered() {
                    Color32::from_rgb(0x32, 0x33, 0x3c)
                } else {
                    Color32::from_rgb(0x23, 0x24, 0x2a)
                };
                g.rect_filled(r, 9.0, bg);
                g.rect_stroke(
                    r,
                    9.0,
                    Stroke::new(
                        1.0,
                        if on {
                            col
                        } else {
                            Color32::from_rgb(0x38, 0x39, 0x44)
                        },
                    ),
                    StrokeKind::Inside,
                );
                g.circle_filled(pos2(r.left() + 7.5, r.center().y), 2.5, col);
                g.text(
                    pos2(r.left() + 13.5, r.center().y),
                    Align2::LEFT_CENTER,
                    short,
                    font,
                    if on { Color32::WHITE } else { Color32::from_gray(0xc8) },
                );
                if resp.clicked() {
                    active_cat = if on { None } else { Some(full) };
                }
            }
        });
        ui.ctx().data_mut(|d| {
            if let Some(cat) = active_cat {
                d.insert_temp(filter_id, cat);
            } else {
                d.remove::<&'static str>(filter_id);
            }
        });
        ui.add_space(3.0);

        if let Some(cat_name) = active_cat {
            // Visual preview cards for the selected category chip.
            scrolled(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for kind in FxKind::ALL.iter().copied().filter(|k| category(*k) == cat_name) {
                    if plugin_preview_card(
                        ui,
                        kind.name(),
                        effect_tagline(kind),
                        cat_name,
                        "Built-in",
                        format_badge_color("Built-in"),
                    )
                    .clicked()
                    {
                        picked = Some(Pick::Effect(kind));
                    }
                }
                for fx in moan_symp::effects().filter(|e| e.category == cat_name) {
                    if plugin_preview_card(
                        ui,
                        fx.name,
                        fx.tagline,
                        cat_name,
                        "SYMP",
                        crate::symp_ui::ACCENT_SYMP,
                    )
                    .clicked()
                    {
                        picked = Some(Pick::SympFx(fx.id));
                    }
                }
            });
        } else {
            for name in CATEGORIES {
                let kinds: Vec<FxKind> = FxKind::ALL
                    .iter()
                    .copied()
                    .filter(|kind| category(*kind) == name)
                    .collect();
                let count = kinds.len();
                let cat_col = category_color(name);
                ui.add_enabled_ui(!kinds.is_empty(), |ui| {
                    let row_resp = ui.horizontal(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                        let glyph_col = if count > 0 {
                            cat_col
                        } else {
                            Color32::from_gray(0x52)
                        };
                        draw_category_glyph(ui.painter(), icon_r.center(), name, glyph_col);
                        ui.menu_button(tr(name), |ui| {
                            ui.set_min_width(270.0);
                            scrolled(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for kind in kinds {
                                    if plugin_preview_card(
                                        ui,
                                        kind.name(),
                                        effect_tagline(kind),
                                        name,
                                        "Built-in",
                                        format_badge_color("Built-in"),
                                    )
                                    .clicked()
                                    {
                                        picked = Some(Pick::Effect(kind));
                                    }
                                }
                            });
                        });
                    });
                    if count > 0 {
                        draw_badge_pill(
                            ui.painter(),
                            pos2(row_resp.response.rect.right() - 4.0, row_resp.response.rect.center().y),
                            &count.to_string(),
                            cat_col,
                        );
                    }
                });
            }
            picked = picked.or(symp_fx_menu(ui));
            picked = picked.or(plugin_menu(ui));
            hosted_menus(ui, &catalog, &mut picked);
        }
    } else {
        let mut any = false;
        let query = search.trim().to_lowercase();
        // Every match is listed as a visual preview card in a scrollable list.
        scrolled(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for fx in moan_symp::effects() {
                if fx.name.to_lowercase().contains(&query)
                    || fx.tagline.to_lowercase().contains(&query)
                    || fx.category.to_lowercase().contains(&query)
                {
                    any = true;
                    if plugin_preview_card(
                        ui,
                        fx.name,
                        fx.tagline,
                        fx.category,
                        "SYMP",
                        crate::symp_ui::ACCENT_SYMP,
                    )
                    .clicked()
                    {
                        picked = Some(Pick::SympFx(fx.id));
                    }
                }
            }
            for info in crate::plugins::catalog().effects() {
                if info.name.to_lowercase().contains(&query) {
                    any = true;
                    let maker = if info.maker.is_empty() { "LADSPA" } else { info.maker.as_str() };
                    if plugin_preview_card(
                        ui,
                        &info.name,
                        maker,
                        "Specialized",
                        "LADSPA",
                        format_badge_color("LADSPA"),
                    )
                    .clicked()
                    {
                        picked = Some(Pick::Plugin(crate::plugins::intern(&info.plugin_ref())));
                    }
                }
            }
            for kind in FxKind::ALL {
                let cat = category(kind);
                if matches(kind, search) || cat.to_lowercase().contains(&query) {
                    any = true;
                    if plugin_preview_card(
                        ui,
                        kind.name(),
                        effect_tagline(kind),
                        cat,
                        "Built-in",
                        format_badge_color("Built-in"),
                    )
                    .clicked()
                    {
                        picked = Some(Pick::Effect(kind));
                    }
                }
            }
            for info in catalog.iter().filter(|info| {
                info.name.to_lowercase().contains(&query)
                    || info.vendor.to_lowercase().contains(&query)
            }) {
                any = true;
                let vendor = if info.vendor.is_empty() { "—" } else { info.vendor.as_str() };
                let fmt = info.format.name();
                if plugin_preview_card(
                    ui,
                    &info.name,
                    vendor,
                    "Specialized",
                    fmt,
                    format_badge_color(fmt),
                )
                .clicked()
                {
                    picked = Some(Pick::Hosted(info.clone()));
                }
            }
        });
        if !any {
            ui.weak(tr("No plug-ins match"));
        }
    }
    picked
}

/// The "LADSPA Plug-ins" submenu: the effects the scan found, as visual cards.
fn plugin_menu(ui: &mut Ui) -> Option<Pick> {
    crate::plugins::ensure_scanned();
    let mut picked = None;
    ui.horizontal(|ui| {
        let (icon_r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
        draw_category_glyph(
            ui.painter(),
            icon_r.center(),
            "Specialized",
            format_badge_color("LADSPA"),
        );
        ui.menu_button(tr("LADSPA Plug-ins"), |ui| {
            ui.set_min_width(270.0);
            let catalog = crate::plugins::catalog();
            let mut any = false;
            scrolled(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for info in catalog.effects() {
                    any = true;
                    let maker = if info.maker.is_empty() { "LADSPA" } else { info.maker.as_str() };
                    if plugin_preview_card(
                        ui,
                        &info.name,
                        maker,
                        "Specialized",
                        "LADSPA",
                        format_badge_color("LADSPA"),
                    )
                    .clicked()
                    {
                        picked = Some(Pick::Plugin(crate::plugins::intern(&info.plugin_ref())));
                        ui.close();
                    }
                }
            });
            if !any {
                ui.add_enabled(
                    false,
                    egui::Label::new(if catalog.scanning || !catalog.scanned {
                        tr("Scanning for plug-ins…")
                    } else {
                        tr("No LADSPA plug-ins found")
                    }),
                );
            }
        });
    });
    picked
}

/// Built-in Project SYMP Studio FX submenu (11 pure-Rust zero-alloc stereo effects).
fn symp_fx_menu(ui: &mut Ui) -> Option<Pick> {
    let mut picked = None;
    ui.separator();
    let count = moan_symp::effects().count();
    let symp_col = crate::symp_ui::ACCENT_SYMP;
    let row_resp = ui.horizontal(|ui| {
        let (icon_r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
        draw_category_glyph(ui.painter(), icon_r.center(), "Modulation", symp_col);
        ui.menu_button("Project SYMP FX", |ui| {
            ui.set_min_width(290.0);
            scrolled(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for fx in moan_symp::effects() {
                    if plugin_preview_card(
                        ui,
                        fx.name,
                        fx.tagline,
                        fx.category,
                        "SYMP",
                        symp_col,
                    )
                    .clicked()
                    {
                        picked = Some(Pick::SympFx(fx.id));
                        ui.close();
                    }
                }
            });
        });
    });
    draw_badge_pill(
        ui.painter(),
        pos2(
            row_resp.response.rect.right() - 4.0,
            row_resp.response.rect.center().y,
        ),
        &count.to_string(),
        symp_col,
    );
    picked
}

/// The installed plug-ins below the categories: a submenu for each format, then one for each
/// manufacturer, with visual preview cards inside.
fn hosted_menus(ui: &mut Ui, catalog: &[PluginInfo], picked: &mut Option<Pick>) {
    if matches!(crate::hosted_plugins::scan_status(), Scan::Running(..)) {
        ui.separator();
        ui.weak(tr("Scanning plug-ins…"));
    }
    if catalog.is_empty() {
        return;
    }
    ui.separator();
    for format in FORMATS {
        let of_format: Vec<&PluginInfo> = catalog.iter().filter(|i| i.format == format).collect();
        if of_format.is_empty() {
            continue;
        }
        let fmt_name = format.name();
        let fmt_col = format_badge_color(fmt_name);
        let row_resp = ui.horizontal(|ui| {
            let (icon_r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
            draw_category_glyph(ui.painter(), icon_r.center(), "Specialized", fmt_col);
            ui.menu_button(fmt_name, |ui| {
                scrolled(ui, |ui| {
                    for group in of_format.chunk_by(|a, b| a.vendor.eq_ignore_ascii_case(&b.vendor))
                    {
                        let vendor = match group[0].vendor.as_str() {
                            "" => "—",
                            vendor => vendor,
                        };
                        ui.menu_button(vendor, |ui| {
                            ui.set_min_width(270.0);
                            scrolled(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for info in group {
                                    if plugin_preview_card(
                                        ui,
                                        &info.name,
                                        vendor,
                                        "Specialized",
                                        fmt_name,
                                        fmt_col,
                                    )
                                    .clicked()
                                    {
                                        *picked = Some(Pick::Hosted((*info).clone()));
                                    }
                                }
                            });
                        });
                    }
                });
            });
        });
        draw_badge_pill(
            ui.painter(),
            pos2(row_resp.response.rect.right() - 4.0, row_resp.response.rect.center().y),
            &of_format.len().to_string(),
            fmt_col,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_in_a_category_of_the_menu() {
        for kind in FxKind::ALL {
            assert!(
                CATEGORIES.contains(&category(kind)),
                "{kind:?} is in {:?}, which the menu does not show",
                category(kind)
            );
        }
    }

    #[test]
    fn the_categories_follow_logics_menu() {
        assert_eq!(CATEGORIES[0], "Amps and Pedals");
        assert_eq!(CATEGORIES[1], "Delay");
        assert_eq!(CATEGORIES[4], "EQ");
        assert_eq!(CATEGORIES[11], "Reverb");
    }

    #[test]
    fn typing_a_search_lists_the_matching_effects() {
        use crate::ui_test::Harness;
        let mut h = Harness::new(400.0, 600.0);
        let mut search = String::new();
        let mut picked = None;
        let keep = |ui: &mut Ui, search: &mut String, picked: &mut Option<Pick>| {
            if let Some(found) = show(ui, search) {
                *picked = Some(found);
            }
        };
        h.frame(vec![], |ui| keep(ui, &mut search, &mut picked));
        // The search field is the first widget, at the top left.
        h.click(egui::pos2(80.0, 12.0), |ui| {
            keep(ui, &mut search, &mut picked)
        });
        h.frame(vec![egui::Event::Text("channel".to_string())], |ui| {
            keep(ui, &mut search, &mut picked)
        });
        assert_eq!(search, "channel", "the field keeps what was typed");
        assert_eq!(picked, None, "nothing is chosen yet");
        // The one result is the first row below the field; its exact band depends on the
        // text style, so try the few rows it can occupy.
        for y in [26.0, 30.0, 34.0, 38.0, 42.0, 46.0] {
            h.click(egui::pos2(80.0, y), |ui| keep(ui, &mut search, &mut picked));
            if picked.is_some() {
                break;
            }
        }
        assert_eq!(picked, Some(Pick::Effect(FxKind::ChannelEq)));
    }

    #[test]
    fn search_matches_a_name_ignoring_case_and_spaces() {
        assert!(matches(FxKind::ChannelEq, " channel "));
        assert!(matches(FxKind::ChannelEq, "EQ"));
        assert!(matches(FxKind::MultiComp, "band"));
        assert!(!matches(FxKind::Delay, "reverb"));
        assert!(matches(FxKind::Delay, ""), "an empty search shows all");
    }

    #[test]
    fn a_long_list_scrolls_instead_of_running_off_the_screen() {
        use crate::ui_test::Harness;
        // A bundle with hundreds of plug-ins (issue #163) in a 768-point-tall window.
        let mut h = Harness::new(1366.0, 768.0);
        let mut height = 0.0;
        h.settle(|ui| {
            let before = ui.cursor().top();
            scrolled(ui, |ui| {
                for n in 0..500 {
                    let _ = ui.button(format!("Plug-in {n}"));
                }
            });
            height = ui.cursor().top() - before;
        });
        assert!(
            height <= 768.0 * 0.75 + 8.0,
            "500 rows take {height} points, more than the window allows"
        );
        assert!(
            height > 300.0,
            "the list is still tall enough to use ({height})"
        );
    }

    #[test]
    fn a_short_list_is_only_as_tall_as_its_rows() {
        use crate::ui_test::Harness;
        let mut h = Harness::new(1366.0, 768.0);
        let mut height = 0.0;
        h.settle(|ui| {
            let before = ui.cursor().top();
            scrolled(ui, |ui| {
                for n in 0..3 {
                    let _ = ui.button(format!("Plug-in {n}"));
                }
            });
            height = ui.cursor().top() - before;
        });
        assert!(height < 120.0, "three rows take {height} points");
    }

    #[test]
    #[allow(deprecated)]
    fn clicking_the_search_field_keeps_the_menu_open() {
        use crate::ui_test::Harness;
        let mut h = Harness::new(600.0, 600.0);
        let mut search = String::new();
        let mut shown = 0;
        let frame = |ui: &mut Ui, search: &mut String, shown: &mut u32| {
            let slot = ui.interact(
                egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(120.0, 20.0)),
                egui::Id::new("slot"),
                egui::Sense::click(),
            );
            popup(&slot).show(|ui| {
                *shown += 1;
                ui.add(egui::TextEdit::singleline(search).desired_width(f32::INFINITY));
            });
        };
        h.click(egui::pos2(60.0, 30.0), |ui| {
            frame(ui, &mut search, &mut shown)
        });
        h.settle(|ui| frame(ui, &mut search, &mut shown));
        assert!(shown > 0, "the click on the slot opens the menu");
        // The field is the first row of the menu, just under the slot.
        for y in [46.0, 52.0, 58.0] {
            h.click(egui::pos2(70.0, y), |ui| frame(ui, &mut search, &mut shown));
        }
        shown = 0;
        h.settle(|ui| frame(ui, &mut search, &mut shown));
        assert!(shown > 0, "clicking inside the menu left it open");
    }

    #[test]
    fn every_effect_has_a_tagline_and_distinct_category_and_format_badges() {
        for kind in FxKind::ALL {
            let tag = effect_tagline(kind);
            assert!(!tag.is_empty(), "{kind:?} needs a descriptive tagline");
            let col = category_color(category(kind));
            assert!(col.r() > 0 || col.g() > 0 || col.b() > 0);
        }
        assert_ne!(format_badge_color("Built-in"), format_badge_color("Audio Unit"));
        assert_ne!(format_badge_color("CLAP"), format_badge_color("VST3"));
        assert_ne!(format_badge_color("LADSPA"), format_badge_color("Vamp"));
    }

    #[test]
    fn preview_card_renders_and_handles_clicks() {
        use crate::ui_test::Harness;
        let mut h = Harness::new(360.0, 200.0);
        let mut clicked = false;
        let draw = |ui: &mut Ui, clicked: &mut bool| {
            if plugin_preview_card(
                ui,
                "Channel EQ",
                effect_tagline(FxKind::ChannelEq),
                "EQ",
                "Built-in",
                format_badge_color("Built-in"),
            )
            .clicked()
            {
                *clicked = true;
            }
        };
        h.frame(vec![], |ui| draw(ui, &mut clicked));
        h.click(egui::pos2(80.0, 18.0), |ui| draw(ui, &mut clicked));
        assert!(clicked, "clicking a plug-in preview card triggers selection");
    }
}
