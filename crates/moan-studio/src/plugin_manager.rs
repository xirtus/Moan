//! Window > Plugin Manager (Logic Pro: Settings > Plug-in Manager), laid out as Logic's: the
//! manufacturers in a list on the left ("Show All" first), the plug-ins of the chosen one in a
//! table (Name, Type, Manufacturer), a search field at the top right, and the scan and Done
//! buttons along the bottom. Type is the plug-in's format (Logic has only Audio Units, and
//! shows their kind there). The Latency column is the delay a plug-in in use adds, in samples.
//!
//! Hosted CLAP, VST3 and Audio Unit plug-ins and LADSPA effects are listed together; a LADSPA
//! library that could not be read, or that was left alone after failing three times, is listed
//! at the bottom with the folders the scan looks in.
//!
//! Not done: Logic's Version, Compatibility and Use columns (turning single plug-ins off).
use crate::hosted_plugins::{self, Scan};
use crate::i18n::{tr, trf};
use crate::mixer::PLUGIN_NOT_FOUND;
use crate::model::Project;
use crate::plugin_picker::{
    category, category_color, draw_badge_pill, draw_category_glyph, draw_search_glyph,
    effect_tagline, format_badge_color,
};
use crate::plugin_ui_prefs::PluginUiMode;
use crate::plugins;
use crate::vamp;
use crate::UiState;
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind};
use prowave_engine::FxKind;

const CARD_ROW: f32 = 38.0;

/// Format filter pills in the Plugin Manager browser.
const FORMAT_FILTERS: [&str; 7] = [
    "All",
    "Built-in",
    "Audio Unit",
    "CLAP",
    "VST3",
    "LADSPA",
    "Vamp",
];

/// Draws one visual plug-in card row in the Plugin Manager browser.
fn plugin_card_row(ui: &mut egui::Ui, info: &Entry, selected: bool) -> egui::Response {
    let w = ui.available_width().max(260.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_ROW - 4.0), Sense::click());
    let g = ui.painter();
    let cat_col = category_color(&info.category);
    let fmt_col = format_badge_color(&info.format);
    let hot = resp.hovered();
    let bg = if selected {
        Color32::from_rgb(0x2c, 0x35, 0x48)
    } else if hot {
        Color32::from_rgb(0x28, 0x2a, 0x33)
    } else {
        Color32::from_rgb(0x1f, 0x20, 0x26)
    };
    g.rect_filled(rect, 6.0, bg);
    g.rect_stroke(
        rect,
        6.0,
        Stroke::new(
            1.0,
            if selected {
                fmt_col
            } else if hot {
                Color32::from_rgb(0x42, 0x46, 0x54)
            } else {
                Color32::from_rgb(0x2c, 0x2d, 0x36)
            },
        ),
        StrokeKind::Inside,
    );
    // Left category accent stripe.
    g.rect_filled(
        Rect::from_min_size(rect.min + vec2(0.5, 4.0), vec2(3.0, rect.height() - 8.0)),
        1.5,
        cat_col,
    );
    // Tinted vector category glyph tile.
    let tile = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(24.0, 24.0));
    g.rect_filled(
        tile,
        5.0,
        Color32::from_rgba_unmultiplied(cat_col.r(), cat_col.g(), cat_col.b(), 34),
    );
    draw_category_glyph(
        g,
        tile.center(),
        &info.category,
        cat_col.lerp_to_gamma(Color32::WHITE, 0.35),
    );

    // Right badges: format pill + optional latency pill.
    let mut rx = rect.right() - 8.0;
    let fmt_w = draw_badge_pill(g, pos2(rx, rect.center().y), &info.format, fmt_col);
    rx -= fmt_w + 6.0;
    if !info.latency.is_empty() {
        let lat_label = format!("{} smp", info.latency);
        let lat_w = draw_badge_pill(
            g,
            pos2(rx, rect.center().y),
            &lat_label,
            Color32::from_rgb(0x74, 0x82, 0x9c),
        );
        rx -= lat_w + 6.0;
    }

    // Name & subtitle (vendor · category/description).
    let tx = tile.right() + 9.0;
    let max_w = (rx - tx - 6.0).max(60.0);
    let title_font = FontId::proportional(12.0);
    let sub_font = FontId::proportional(10.0);
    let shown_name = crate::mixer::elide(g, &info.name, &title_font, max_w);
    let sub_text = if info.summary.is_empty() {
        if info.vendor.is_empty() {
            info.category.clone()
        } else {
            format!("{}  ·  {}", info.vendor, info.category)
        }
    } else {
        format!("{}  ·  {}", info.vendor, info.summary)
    };
    let shown_sub = crate::mixer::elide(g, &sub_text, &sub_font, max_w);
    g.text(
        pos2(tx, rect.top() + 11.5),
        Align2::LEFT_CENTER,
        shown_name,
        title_font,
        Color32::from_rgb(0xed, 0xed, 0xf2),
    );
    g.text(
        pos2(tx, rect.bottom() - 9.5),
        Align2::LEFT_CENTER,
        shown_sub,
        sub_font,
        Color32::from_rgb(0x90, 0x92, 0xa0),
    );
    resp
}

/// Draws a rounded vendor sidebar row with an accent dot and plug-in count pill.
fn vendor_row(ui: &mut egui::Ui, label: &str, count: usize, chosen: bool) -> egui::Response {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    let g = ui.painter();
    let accent = Color32::from_rgb(0x3a, 0x8a, 0xf2);
    if chosen {
        g.rect_filled(rect, 5.0, Color32::from_rgb(0x2b, 0x3b, 0x56));
        g.rect_stroke(rect, 5.0, Stroke::new(1.0, accent), StrokeKind::Inside);
    } else if resp.hovered() {
        g.rect_filled(rect, 5.0, Color32::from_rgb(0x28, 0x2a, 0x32));
    }
    g.circle_filled(
        pos2(rect.left() + 9.0, rect.center().y),
        2.5,
        if chosen { accent } else { Color32::from_gray(0x64) },
    );
    let badge_w = draw_badge_pill(
        g,
        pos2(rect.right() - 5.0, rect.center().y),
        &count.to_string(),
        if chosen { accent } else { Color32::from_gray(0x6e) },
    );
    let font = FontId::proportional(11.5);
    let tx = rect.left() + 17.0;
    let max_w = (rect.right() - badge_w - 10.0 - tx).max(32.0);
    let shown = crate::mixer::elide(g, label, &font, max_w);
    g.text(
        pos2(tx, rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        if chosen { Color32::WHITE } else { Color32::from_gray(0xd4) },
    );
    resp
}

/// The plug-ins the project uses that are not installed here, once each: name and format.
fn not_found(p: &Project) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let inserts = p
        .tracks
        .iter()
        .flat_map(|t| t.inserts.iter())
        .chain(p.master_inserts.iter());
    for insert in inserts {
        let used = if insert.hosted != 0 && hosted_plugins::missing(insert.hosted) {
            hosted_plugins::info(insert.hosted).map(|i| (i.name, i.format.name().to_string()))
        } else if let Some(id) = insert.plugin {
            plugins::lookup(id)
                .filter(|r| plugins::resolve_library(r).is_none())
                .map(|r| (r.name, "LADSPA".to_string()))
        } else {
            None
        };
        if let Some(used) = used {
            if !found.contains(&used) {
                found.push(used);
            }
        }
    }
    found
}

/// One plug-in of the browser, whatever its format.
struct Entry {
    name: String,
    format: String,
    vendor: String,
    latency: String,
    category: String,
    summary: String,
}

/// Everything installed: hosted plug-ins, LADSPA effects and Vamp analysers, by manufacturer.
fn entries(
    hosted: &[hosted_plugins::PluginInfo],
    ladspa: &plugins::Catalog,
    vamp_catalog: &vamp::Catalog,
) -> Vec<Entry> {
    let loaded = hosted_plugins::loaded();
    let mut all: Vec<Entry> = hosted
        .iter()
        .map(|info| Entry {
            latency: loaded
                .iter()
                .find(|(name, format, _)| name == &info.name && *format == info.format)
                .map_or(String::new(), |(_, _, samples)| samples.to_string()),
            name: info.name.clone(),
            format: info.format.name().to_string(),
            vendor: info.vendor.clone(),
            category: "Specialized".to_string(),
            summary: String::new(),
        })
        .collect();
    all.extend(ladspa.effects().map(|info| Entry {
        name: info.name.clone(),
        format: "LADSPA".to_string(),
        vendor: info.maker.clone(),
        latency: String::new(),
        category: "Specialized".to_string(),
        summary: String::new(),
    }));
    all.extend(vamp_catalog.plugins.iter().map(|info| Entry {
        name: info.name.clone(),
        format: "Vamp".to_string(),
        vendor: info.maker.clone(),
        latency: String::new(),
        category: "Metering".to_string(),
        summary: info.description.clone(),
    }));
    all.sort_by_cached_key(|e| (e.vendor.to_lowercase(), e.name.to_lowercase()));
    all
}

/// Built-in Moan Studio DSP effects plus every installed third-party plug-in.
fn browser_entries(
    hosted: &[hosted_plugins::PluginInfo],
    ladspa: &plugins::Catalog,
    vamp_catalog: &vamp::Catalog,
) -> Vec<Entry> {
    let mut all: Vec<Entry> = FxKind::ALL
        .iter()
        .copied()
        .filter(|k| *k != FxKind::Plugin)
        .map(|kind| Entry {
            name: kind.name().to_string(),
            format: "Built-in".to_string(),
            vendor: "Moan Studio".to_string(),
            latency: "0".to_string(),
            category: category(kind).to_string(),
            summary: effect_tagline(kind).to_string(),
        })
        .collect();
    all.extend(entries(hosted, ladspa, vamp_catalog));
    all.sort_by_cached_key(|e| (e.vendor.to_lowercase(), e.name.to_lowercase()));
    all
}

/// Filters browser entries by manufacturer, format chip and search text.
fn filter_entries<'a>(
    catalog: &'a [Entry],
    vendor: Option<&str>,
    format_filter: &str,
    search: &str,
) -> Vec<&'a Entry> {
    let query = search.trim().to_lowercase();
    catalog
        .iter()
        .filter(|info| vendor.is_none_or(|v| v.eq_ignore_ascii_case(&info.vendor)))
        .filter(|info| format_filter == "All" || info.format.eq_ignore_ascii_case(format_filter))
        .filter(|info| {
            query.is_empty()
                || info.name.to_lowercase().contains(&query)
                || info.vendor.to_lowercase().contains(&query)
                || info.category.to_lowercase().contains(&query)
                || info.format.to_lowercase().contains(&query)
        })
        .collect()
}

/// The LADSPA libraries that could not be read, and where they are looked for.
fn ladspa_problems(ui: &mut egui::Ui, ladspa: &plugins::Catalog) {
    if !ladspa.failed.is_empty() {
        ui.strong(tr("Could not be read"));
        for (path, why) in &ladspa.failed {
            ui.label(format!("{} — {why}", path.display()));
        }
    }
    if !ladspa.skipped.is_empty() {
        ui.strong(tr("Left alone after failing three times"));
        for path in &ladspa.skipped {
            ui.label(path.display().to_string());
        }
    }
    ui.strong(tr("Plug-in folders"));
    for dir in plugins::search_paths() {
        ui.weak(dir.display().to_string());
    }
}

/// The Vamp libraries that could not be read, and where analysers are looked for.
fn vamp_problems(ui: &mut egui::Ui, vamp_catalog: &vamp::Catalog) {
    if !vamp_catalog.failed.is_empty() {
        ui.strong(tr("Could not be read"));
        for (path, why) in &vamp_catalog.failed {
            ui.label(format!("{} — {why}", path.display()));
        }
    }
    if !vamp_catalog.skipped.is_empty() {
        ui.strong(tr("Left alone after failing three times"));
        for path in &vamp_catalog.skipped {
            ui.label(path.display().to_string());
        }
    }
    ui.strong(tr("Plug-in folders"));
    for dir in vamp::search_paths() {
        ui.weak(dir.display().to_string());
    }
}

/// The Plugin Manager window, while `UiState::show_plugin_manager` is on.
pub fn show(ctx: &egui::Context, p: &Project, s: &mut UiState) {
    if !s.show_plugin_manager {
        return;
    }
    hosted_plugins::scan(false);
    plugins::ensure_scanned();
    vamp::ensure_scanned();
    let status = hosted_plugins::scan_status();
    let ladspa = plugins::catalog();
    let vamp_catalog = vamp::catalog();
    let catalog = browser_entries(&hosted_plugins::catalog(), &ladspa, &vamp_catalog);
    let in_use = not_found(p);
    let fmt_id = egui::Id::unique("plugin_manager_format_filter");
    let sel_id = egui::Id::unique("plugin_manager_selected_idx");
    let mut format_filter: &'static str = ctx.data(|d| d.get_temp(fmt_id).unwrap_or("All"));
    let mut selected_idx: Option<usize> = ctx.data(|d| d.get_temp(sel_id));
    let mut open = true;
    let mut done = false;
    egui::Window::new(tr("Plugin Manager"))
        .id(egui::Id::unique("plugin_manager_window"))
        .open(&mut open)
        .default_width(740.0)
        .default_height(480.0)
        .show(ctx, |ui| {
            // 1-Click Pure-Rust Ecosystem Installer (PMS + VRIL CLAPs)
            if crate::ecosystem::draw_ecosystem_bar(ui) {
                hosted_plugins::scan(true);
                plugins::rescan(false);
            }
            ui.add_space(6.0);
            // Top bar: live status badge pill + search bar with vector icon.
            ui.horizontal(|ui| {
                let scanning = matches!(status, Scan::Running(..))
                    || ladspa.scanning
                    || vamp_catalog.scanning;
                let (dot_r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                ui.painter().circle_filled(
                    dot_r.center(),
                    3.5,
                    if scanning {
                        Color32::from_rgb(0xf5, 0x9e, 0x0b)
                    } else {
                        Color32::from_rgb(0x38, 0xc9, 0x7c)
                    },
                );
                match status {
                    Scan::Running(done, total) => {
                        ui.weak(format!("{} {done} / {total}", tr("Scanning plug-ins…")));
                        ui.ctx().request_repaint();
                    }
                    _ if ladspa.scanning || vamp_catalog.scanning => {
                        ui.weak(tr("Scanning plug-ins…"));
                        ui.ctx().request_repaint();
                    }
                    _ => {
                        ui.weak(trf("{} plug-ins installed", &[&catalog.len()]));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !s.plugin_manager_search.is_empty() && ui.small_button("×").clicked() {
                        s.plugin_manager_search.clear();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut s.plugin_manager_search)
                            .hint_text(tr("Search"))
                            .desired_width(190.0),
                    );
                    let (sr, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                    draw_search_glyph(ui.painter(), sr.center(), Color32::from_gray(0x9a));
                });
            });
            ui.add_space(4.0);
            // Format filter pills row (macOS/KDE visual chips).
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                for fmt in FORMAT_FILTERS {
                    let on = format_filter == fmt;
                    let col = if fmt == "All" {
                        Color32::from_rgb(0x3a, 0x8a, 0xf2)
                    } else {
                        format_badge_color(fmt)
                    };
                    let font = FontId::proportional(10.5);
                    let tw = ui
                        .painter()
                        .layout_no_wrap(fmt.to_string(), font.clone(), Color32::WHITE)
                        .size()
                        .x;
                    let (r, resp) = ui.allocate_exact_size(vec2(tw + 20.0, 20.0), Sense::click());
                    let g = ui.painter();
                    let bg = if on {
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 64)
                    } else if resp.hovered() {
                        Color32::from_rgb(0x30, 0x32, 0x3b)
                    } else {
                        Color32::from_rgb(0x22, 0x23, 0x29)
                    };
                    g.rect_filled(r, 10.0, bg);
                    g.rect_stroke(
                        r,
                        10.0,
                        Stroke::new(
                            1.0,
                            if on {
                                col
                            } else {
                                Color32::from_rgb(0x36, 0x38, 0x42)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    g.circle_filled(pos2(r.left() + 8.0, r.center().y), 2.6, col);
                    g.text(
                        pos2(r.left() + 14.5, r.center().y),
                        Align2::LEFT_CENTER,
                        fmt,
                        font,
                        if on { Color32::WHITE } else { Color32::from_gray(0xc8) },
                    );
                    if resp.clicked() {
                        format_filter = fmt;
                        selected_idx = None;
                    }
                }
            });
            ui.separator();
            egui::Panel::bottom("plugin_manager_buttons").show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let scanning = matches!(status, Scan::Running(..))
                        || ladspa.scanning
                        || vamp_catalog.scanning;
                    if ui
                        .add_enabled(!scanning, egui::Button::new(tr("Rescan")))
                        .clicked()
                    {
                        hosted_plugins::scan(true);
                        plugins::rescan(false);
                        vamp::rescan(false);
                    }
                    if ui
                        .add_enabled(
                            !scanning
                                && (!ladspa.skipped.is_empty() || !vamp_catalog.skipped.is_empty()),
                            egui::Button::new(tr("Retry Failed Plug-ins")),
                        )
                        .clicked()
                    {
                        plugins::rescan(true);
                        vamp::rescan(true);
                    }
                    ui.label(tr("Plug-in UI:")).on_hover_text(tr(
                        "Sliders is the portable default. Editor uses the plug-in's own window where supported.",
                    ));
                    let sliders = ui
                        .selectable_label(
                            s.mixer.preferred_plugin_ui == PluginUiMode::Sliders,
                            tr("Sliders"),
                        )
                        .clicked();
                    let editor = ui
                        .selectable_label(
                            s.mixer.preferred_plugin_ui == PluginUiMode::Editor,
                            tr("Editor"),
                        )
                        .clicked();
                    if sliders || editor {
                        let mode = if sliders {
                            PluginUiMode::Sliders
                        } else {
                            PluginUiMode::Editor
                        };
                        s.mixer.preferred_plugin_ui = mode;
                        s.mixer.plugin_view_override = None;
                        crate::plugin_ui_prefs::save(mode);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Done")).clicked() {
                            done = true;
                        }
                    });
                });
            });
            // Manufacturer sidebar with visual count pills.
            let mut vendors: Vec<(&str, usize)> = Vec::new();
            for item in &catalog {
                if let Some((_, count)) = vendors
                    .iter_mut()
                    .find(|(v, _)| v.eq_ignore_ascii_case(&item.vendor))
                {
                    *count += 1;
                } else {
                    vendors.push((item.vendor.as_str(), 1));
                }
            }
            vendors.sort_by_key(|(v, _)| v.to_lowercase());
            egui::Panel::left("plugin_manager_vendors")
                .resizable(false)
                .exact_size(190.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("plugin_manager_vendor_list")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            let all = s.plugin_manager_vendor.is_none();
                            if vendor_row(ui, tr("Show All"), catalog.len(), all).clicked() {
                                s.plugin_manager_vendor = None;
                                selected_idx = None;
                            }
                            for (vendor, count) in vendors {
                                let chosen = s.plugin_manager_vendor.as_deref() == Some(vendor);
                                let label = if vendor.is_empty() { "—" } else { vendor };
                                if vendor_row(ui, label, count, chosen).clicked() {
                                    s.plugin_manager_vendor = Some(vendor.to_string());
                                    selected_idx = None;
                                }
                            }
                        });
                });
            egui::CentralPanel::default().show(ui, |ui| {
                // Missing plug-ins in the current project.
                if !in_use.is_empty() {
                    ui.weak(tr("In Use"));
                    for (name, format) in &in_use {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(name).color(PLUGIN_NOT_FOUND));
                            ui.weak(format);
                            ui.label(egui::RichText::new(tr("Not found")).color(PLUGIN_NOT_FOUND));
                        });
                    }
                    ui.separator();
                }
                let rows = filter_entries(
                    &catalog,
                    s.plugin_manager_vendor.as_deref(),
                    format_filter,
                    &s.plugin_manager_search,
                );
                ui.horizontal(|ui| {
                    ui.weak(format!("{} / {}", tr("Name"), tr("Manufacturer")));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(tr("Type"));
                        ui.add_space(10.0);
                        ui.weak(tr("Latency"));
                    });
                });
                ui.separator();
                if rows.is_empty()
                    && status == Scan::Done
                    && !ladspa.scanning
                    && !vamp_catalog.scanning
                {
                    ui.weak(tr("No plug-ins match"));
                }
                egui::ScrollArea::vertical()
                    .id_salt("plugin_manager_table")
                    .auto_shrink(false)
                    .show_rows(ui, CARD_ROW, rows.len(), |ui, range| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for idx in range {
                            let info = rows[idx];
                            if plugin_card_row(ui, info, selected_idx == Some(idx)).clicked() {
                                selected_idx = Some(idx);
                            }
                        }
                    });
                ui.add_space(6.0);
                egui::CollapsingHeader::new(tr("LADSPA scan"))
                    .id_salt("plugin_manager_ladspa")
                    .show(ui, |ui| ladspa_problems(ui, &ladspa));
                egui::CollapsingHeader::new(tr("Vamp scan"))
                    .id_salt("plugin_manager_vamp")
                    .show(ui, |ui| vamp_problems(ui, &vamp_catalog));
            });
        });
    ctx.data_mut(|d| {
        d.insert_temp(fmt_id, format_filter);
        if let Some(idx) = selected_idx {
            d.insert_temp(sel_id, idx);
        } else {
            d.remove::<usize>(sel_id);
        }
    });
    if !open || done {
        s.show_plugin_manager = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_include_vamp_analysers() {
        let mut vamp_catalog = vamp::Catalog::default();
        vamp_catalog.plugins.push(prowave_vamp::PluginInfo {
            api_version: 2,
            identifier: "vamp-example:rms".into(),
            name: "Test RMS".into(),
            description: "A test analyser".into(),
            maker: "Pro Wave".into(),
            plugin_version: 1,
            copyright: "CC0".into(),
            input_domain: prowave_vamp::InputDomain::Time,
            parameters: Vec::new(),
            programs: Vec::new(),
        });
        let found = entries(&[], &plugins::Catalog::default(), &vamp_catalog);
        assert!(
            found
                .iter()
                .any(|e| e.name == "Test RMS" && e.format == "Vamp"),
            "the analyser is in the catalog"
        );
    }

    #[test]
    fn the_window_opens_from_the_menu_and_closes_again() {
        let mut p = crate::model::Project::demo();
        let mut s = UiState::new();
        assert!(crate::menus::enabled("Plugin Manager", &p, &s));
        crate::menus::apply("Plugin Manager", &mut p, &mut s);
        assert!(s.show_plugin_manager);
        let mut h = crate::ui_test::Harness::new(900.0, 600.0);
        h.settle(|ui| show(ui.ctx(), &p, &mut s));
        assert!(s.show_plugin_manager, "drawing it does not close it");
        assert_eq!(
            hosted_plugins::scan_status(),
            Scan::Done,
            "the window starts the scan"
        );
    }

    #[test]
    fn browser_entries_include_builtin_effects_and_filter_by_format_and_query() {
        let all = browser_entries(&[], &plugins::Catalog::default(), &vamp::Catalog::default());
        assert!(
            all.iter()
                .any(|e| e.name == "Channel EQ" && e.format == "Built-in" && e.category == "EQ"),
            "built-in Channel EQ is listed in the browser"
        );
        let eq_only = filter_entries(&all, None, "Built-in", "eq");
        assert!(eq_only.iter().all(|e| e.format == "Built-in"));
        assert!(eq_only.iter().any(|e| e.name == "Channel EQ"));
        let none = filter_entries(&all, None, "VST3", "channel");
        assert!(none.is_empty());
    }
}
