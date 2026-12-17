//! Layered SVG scenes: a studio panel described as SVG fragments, rasterised by resvg at
//! the exact on-screen pixel size. Each layer is re-rendered only when its SVG text
//! changes, so a knob drag re-renders one knob, not the whole panel. Shared by every SYMP
//! instrument whose web studio is SVG, so Moan shows the same art as the browser.

use egui::{pos2, Color32, Painter, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Geist in every weight the studios use, loaded once for all SVG text.
pub(crate) fn svg_options() -> &'static usvg::Options<'static> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let mut options = usvg::Options {
            font_family: "Geist".into(),
            ..Default::default()
        };
        let fonts = options.fontdb_mut();
        for data in [
            &include_bytes!("../../assets/Geist-Regular.ttf")[..],
            &include_bytes!("../../assets/Geist-Medium.ttf")[..],
            &include_bytes!("../../assets/Geist-SemiBold.ttf")[..],
            &include_bytes!("../../assets/Geist-Bold.ttf")[..],
            &include_bytes!("../../assets/Geist-ExtraBold.ttf")[..],
            &include_bytes!("../../assets/GeistMono-Regular.ttf")[..],
        ] {
            fonts.load_font_data(data.to_vec());
        }
        fonts.set_sans_serif_family("Geist");
        fonts.set_monospace_family("Geist Mono");
        options
    })
}

struct Entry {
    source: String,
    px: [u32; 2],
    texture: TextureHandle,
}

#[derive(Default)]
struct Cache {
    layers: HashMap<String, Entry>,
}

/// One frame of a scene: maps panel units to screen points and paints layers in order.
pub(crate) struct Scene<'a> {
    painter: Painter,
    head: &'a str,
    origin: egui::Pos2,
    scale: f32,
    cache: Arc<Mutex<Cache>>,
    name: &'static str,
}

impl<'a> Scene<'a> {
    /// `head` holds the shared `<defs>` (gradients, filters, patterns) and `<style>`.
    pub(crate) fn new(painter: Painter, name: &'static str, head: &'a str, origin: egui::Pos2, scale: f32) -> Self {
        let id = egui::Id::unique(("svg-scene", name));
        let cache = painter
            .ctx()
            .data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(id).clone());
        Self { painter, head, origin, scale, cache, name }
    }

    pub(crate) fn to_screen(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.origin + r.min.to_vec2() * self.scale, self.origin + r.max.to_vec2() * self.scale)
    }

    /// Paints `body` (SVG elements in panel units) clipped to `bounds` (panel units).
    /// Leave room in `bounds` for blur filters: they are clipped like the browser's
    /// filter region would not be.
    pub(crate) fn layer(&self, key: &str, bounds: Rect, body: &str) {
        let screen = self.to_screen(bounds);
        let ppp = self.painter.ctx().pixels_per_point();
        let px = [
            ((screen.width() * ppp).round() as u32).clamp(1, 8192),
            ((screen.height() * ppp).round() as u32).clamp(1, 8192),
        ];
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = cache.layers.get(key).is_some_and(|e| e.px == px && e.source == body);
        if !fresh {
            if let Some(image) = rasterise(self.head, bounds, body, px) {
                match cache.layers.get_mut(key) {
                    Some(entry) => {
                        entry.texture.set(image, TextureOptions::LINEAR);
                        entry.px = px;
                        entry.source.clear();
                        entry.source.push_str(body);
                    }
                    None => {
                        let texture = self.painter.ctx().load_texture(
                            format!("{}:{key}", self.name),
                            image,
                            TextureOptions::LINEAR,
                        );
                        cache.layers.insert(key.to_owned(), Entry { source: body.to_owned(), px, texture });
                    }
                }
            }
        }
        if let Some(entry) = cache.layers.get(key) {
            self.painter.image(
                entry.texture.id(),
                screen,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}

pub(crate) fn rasterise(head: &str, bounds: Rect, body: &str, px: [u32; 2]) -> Option<egui::ColorImage> {
    let size: Vec2 = bounds.size();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">{head}{body}</svg>"#,
        x = bounds.min.x,
        y = bounds.min.y,
        w = size.x,
        h = size.y,
    );
    let tree = usvg::Tree::from_str(&svg, svg_options()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px[0], px[1])?;
    let transform = resvg::tiny_skia::Transform::from_scale(px[0] as f32 / size.x, px[1] as f32 / size.y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px[0] as usize, px[1] as usize], pixmap.data()))
}

/// Rasterises a whole SVG document, fitted to `px` (aspect kept, centred, transparent around).
pub(crate) fn rasterise_doc(svg: &str, px: [u32; 2]) -> Option<egui::ColorImage> {
    let tree = usvg::Tree::from_str(svg, svg_options()).ok()?;
    let size = tree.size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px[0], px[1])?;
    let k = (px[0] as f32 / size.width()).min(px[1] as f32 / size.height());
    let dx = (px[0] as f32 - size.width() * k) * 0.5;
    let dy = (px[1] as f32 - size.height() * k) * 0.5;
    let transform = resvg::tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px[0] as usize, px[1] as usize], pixmap.data()))
}

/// Minimal SVG writer: `el(&mut s, "rect", &[("x", 1.0.into()), ...])`.
pub(crate) struct Svg(pub String);

pub(crate) enum A<'s> {
    N(f32),
    S(&'s str),
    O(String),
}
impl From<f32> for A<'_> {
    fn from(v: f32) -> Self {
        A::N(v)
    }
}
impl<'s> From<&'s str> for A<'s> {
    fn from(v: &'s str) -> Self {
        A::S(v)
    }
}
impl From<String> for A<'_> {
    fn from(v: String) -> Self {
        A::O(v)
    }
}

/// Numbers as the browser serialises them, trimmed to 3 decimals.
pub(crate) fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

impl Svg {
    pub(crate) fn new() -> Self {
        Svg(String::with_capacity(4096))
    }
    fn attrs(&mut self, attrs: &[(&str, A<'_>)]) {
        for (k, v) in attrs {
            self.0.push(' ');
            self.0.push_str(k);
            self.0.push_str("=\"");
            match v {
                A::N(n) => self.0.push_str(&num(*n)),
                A::S(s) => self.0.push_str(&escape(s)),
                A::O(s) => self.0.push_str(&escape(s)),
            }
            self.0.push('"');
        }
    }
    pub(crate) fn el(&mut self, tag: &str, attrs: &[(&str, A<'_>)]) {
        self.0.push('<');
        self.0.push_str(tag);
        self.attrs(attrs);
        self.0.push_str("/>");
    }
    pub(crate) fn text(&mut self, attrs: &[(&str, A<'_>)], content: &str) {
        self.0.push_str("<text");
        self.attrs(attrs);
        self.0.push('>');
        self.0.push_str(&escape(content));
        self.0.push_str("</text>");
    }
    pub(crate) fn open(&mut self, tag: &str, attrs: &[(&str, A<'_>)]) {
        self.0.push('<');
        self.0.push_str(tag);
        self.attrs(attrs);
        self.0.push('>');
    }
    pub(crate) fn close(&mut self, tag: &str) {
        self.0.push_str("</");
        self.0.push_str(tag);
        self.0.push('>');
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
