//! Tessellate studio SVG art into native egui geometry.

use egui::{epaint::Mesh, pos2, vec2, Color32, Painter, Pos2, Rect};
use lyon_tessellation::{
    geom::point, BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};
use std::sync::OnceLock;
#[path = "svg_clip.rs"]
mod clip;
use usvg::{tiny_skia_path as sk, Group, Node, Paint, Stop};

pub(crate) struct SvgArt {
    size: egui::Vec2,
    /// Tessellated geometry, kept for geometry tests; the screen uses `tree`.
    #[allow(dead_code)]
    mesh: Mesh,
    /// The vector scene, rasterised by resvg at the exact on-screen pixel size, so
    /// gradients, filters, glows and Geist text match the browser studio.
    tree: usvg::Tree,
    cache: std::sync::Mutex<Option<([u32; 2], egui::TextureHandle)>>,
}

impl SvgArt {
    pub(crate) fn parse(svg: &str) -> Option<Self> {
        Self::parse_impl(svg, false)
    }

    /// Clip artwork with SVG path silhouettes, e.g. instrument grain and reflections.
    pub(crate) fn parse_clipped(svg: &str) -> Option<Self> {
        Self::parse_impl(svg, true)
    }

    fn parse_impl(svg: &str, clipping: bool) -> Option<Self> {
        static FONTS: OnceLock<usvg::Options<'static>> = OnceLock::new();
        let options = FONTS.get_or_init(|| {
            let mut options = usvg::Options {
                font_family: "Geist".into(),
                ..Default::default()
            };
            let fonts = options.fontdb_mut();
            fonts.load_font_data(include_bytes!("../../assets/Geist-Regular.ttf").to_vec());
            fonts.load_font_data(include_bytes!("../../assets/GeistMono-Regular.ttf").to_vec());
            fonts.set_sans_serif_family("Geist");
            fonts.set_monospace_family("Geist Mono");
            options
        });
        let tree = usvg::Tree::from_str(svg, options).ok()?;
        let mut mesh = Mesh::default();
        draw_group(tree.root(), 1.0, &mut mesh, clipping);
        (!mesh.is_empty()).then_some(Self {
            size: vec2(tree.size().width(), tree.size().height()),
            mesh,
            tree,
            cache: std::sync::Mutex::new(None),
        })
    }

    pub(crate) fn aspect_ratio(&self) -> f32 {
        self.size.x / self.size.y
    }

    pub(crate) fn paint(&self, painter: &Painter, rect: Rect) {
        let scale = (rect.width() / self.size.x).min(rect.height() / self.size.y);
        if !(scale.is_finite() && scale > 0.0) {
            return;
        }
        let origin = rect.center() - self.size * (scale * 0.5);
        let target = Rect::from_min_size(origin, self.size * scale);
        let ppp = painter.ctx().pixels_per_point();
        let px = [
            ((target.width() * ppp).round() as u32).clamp(1, 8192),
            ((target.height() * ppp).round() as u32).clamp(1, 8192),
        ];
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let stale = cache.as_ref().is_none_or(|(have, _)| *have != px);
        if stale {
            if let Some(image) = self.rasterise(px) {
                let name = format!("svg-art-{:p}", self as *const Self);
                match cache.as_mut() {
                    Some((have, texture)) => {
                        texture.set(image, egui::TextureOptions::LINEAR);
                        *have = px;
                    }
                    None => {
                        let texture = painter.ctx().load_texture(name, image, egui::TextureOptions::LINEAR);
                        *cache = Some((px, texture));
                    }
                }
            }
        }
        if let Some((_, texture)) = cache.as_ref() {
            painter.image(
                texture.id(),
                target,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    fn rasterise(&self, px: [u32; 2]) -> Option<egui::ColorImage> {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(px[0], px[1])?;
        let transform = resvg::tiny_skia::Transform::from_scale(
            px[0] as f32 / self.size.x,
            px[1] as f32 / self.size.y,
        );
        resvg::render(&self.tree, transform, &mut pixmap.as_mut());
        Some(egui::ColorImage::from_rgba_premultiplied(
            [px[0] as usize, px[1] as usize],
            pixmap.data(),
        ))
    }
}

fn draw_group(group: &Group, alpha: f32, mesh: &mut Mesh, clipping: bool) {
    if clipping {
        if let Some(path) = group.clip_path() {
            let mut layer = Mesh::default();
            draw_children(group, alpha, &mut layer, true);
            clip::apply(&layer, path, group.abs_transform(), mesh);
            return;
        }
    }
    draw_children(group, alpha, mesh, clipping);
}

fn draw_children(group: &Group, alpha: f32, mesh: &mut Mesh, clipping: bool) {
    let alpha = alpha * group.opacity().get();
    if alpha == 0.0 {
        return;
    }
    for node in group.children() {
        match node {
            Node::Group(child) => draw_group(child, alpha, mesh, clipping),
            Node::Text(text) => draw_group(text.flattened(), alpha, mesh, clipping),
            Node::Path(path) if path.is_visible() => {
                let transform = path.abs_transform();
                let fill = |mesh: &mut Mesh| {
                    if let Some(fill) = path.fill() {
                        draw_path(
                            path.data(),
                            transform,
                            fill.rule(),
                            fill.paint(),
                            alpha * fill.opacity().get(),
                            mesh,
                        );
                    }
                };
                let stroke = |mesh: &mut Mesh| {
                    if let Some(stroke) = path.stroke() {
                        let style = stroke.to_tiny_skia();
                        let outline = match &style.dash {
                            Some(dash) => path
                                .data()
                                .dash(dash, 1.0)
                                .and_then(|p| p.stroke(&style, 1.0)),
                            None => path.data().stroke(&style, 1.0),
                        };
                        if let Some(outline) = outline {
                            draw_path(
                                &outline,
                                transform,
                                usvg::FillRule::NonZero,
                                stroke.paint(),
                                alpha * stroke.opacity().get(),
                                mesh,
                            );
                        }
                    }
                };
                match path.paint_order() {
                    usvg::PaintOrder::FillAndStroke => {
                        fill(mesh);
                        stroke(mesh);
                    }
                    usvg::PaintOrder::StrokeAndFill => {
                        stroke(mesh);
                        fill(mesh);
                    }
                }
            }
            // These assets use vector geometry. Raster SVG image nodes are not painted.
            _ => {}
        }
    }
}

fn lyon_path(path: &sk::Path) -> lyon_tessellation::path::Path {
    let mut builder = lyon_tessellation::path::Path::builder();
    let mut open = false;
    for segment in path.segments() {
        let pt = |p: sk::Point| point(p.x, p.y);
        match segment {
            sk::PathSegment::MoveTo(p) => {
                if open {
                    builder.end(false);
                }
                builder.begin(pt(p));
                open = true;
            }
            sk::PathSegment::LineTo(p) => {
                builder.line_to(pt(p));
            }
            sk::PathSegment::QuadTo(c, p) => {
                builder.quadratic_bezier_to(pt(c), pt(p));
            }
            sk::PathSegment::CubicTo(a, b, p) => {
                builder.cubic_bezier_to(pt(a), pt(b), pt(p));
            }
            sk::PathSegment::Close => {
                builder.end(true);
                open = false;
            }
        }
    }
    if open {
        builder.end(false);
    }
    builder.build()
}

fn draw_path(
    path: &sk::Path,
    transform: sk::Transform,
    rule: usvg::FillRule,
    paint: &Paint,
    alpha: f32,
    mesh: &mut Mesh,
) {
    if alpha == 0.0 || matches!(paint, Paint::Pattern(_)) {
        return;
    }
    let mut geometry: VertexBuffers<Pos2, u32> = VertexBuffers::new();
    let rule = match rule {
        usvg::FillRule::NonZero => FillRule::NonZero,
        usvg::FillRule::EvenOdd => FillRule::EvenOdd,
    };
    let result = FillTessellator::new().tessellate_path(
        &lyon_path(path),
        &FillOptions::default()
            .with_fill_rule(rule)
            .with_tolerance(0.2),
        &mut BuffersBuilder::new(&mut geometry, |v: FillVertex<'_>| {
            let p = v.position();
            pos2(p.x, p.y)
        }),
    );
    if result.is_err() {
        return;
    }
    let map = |p: Pos2| {
        let mut p = sk::Point::from_xy(p.x, p.y);
        transform.map_point(&mut p);
        pos2(p.x, p.y)
    };
    if let Paint::Color(color) = *paint {
        let first = mesh.vertices.len() as u32;
        let color = solid(color, alpha);
        for p in geometry.vertices {
            mesh.colored_vertex(map(p), color);
        }
        mesh.indices
            .extend(geometry.indices.into_iter().map(|i| first + i));
        return;
    }
    let gradient = Gradient::new(paint, alpha);
    for triangle in geometry.indices.chunks_exact(3) {
        let [a, b, c] =
            [triangle[0], triangle[1], triangle[2]].map(|i| geometry.vertices[i as usize]);
        let spread = a.distance(b).max(b.distance(c)).max(a.distance(c));
        let depth = if spread > 200.0 {
            4
        } else if spread > 60.0 {
            3
        } else {
            2
        };
        emit_gradient(mesh, [a, b, c], depth, &gradient, &map);
    }
}

fn emit_gradient(
    mesh: &mut Mesh,
    [a, b, c]: [Pos2; 3],
    depth: u8,
    gradient: &Gradient<'_>,
    map: &impl Fn(Pos2) -> Pos2,
) {
    if depth == 0 {
        let i = mesh.vertices.len() as u32;
        for p in [a, b, c] {
            mesh.colored_vertex(map(p), gradient.at(p));
        }
        mesh.add_triangle(i, i + 1, i + 2);
        return;
    }
    let ab = a.lerp(b, 0.5);
    let bc = b.lerp(c, 0.5);
    let ca = c.lerp(a, 0.5);
    for tri in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
        emit_gradient(mesh, tri, depth - 1, gradient, map);
    }
}

fn solid(c: usvg::Color, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.red, c.green, c.blue, (255.0 * alpha).round() as u8)
}

struct Gradient<'a> {
    paint: &'a Paint,
    transform: sk::Transform,
    stops: &'a [Stop],
    spread: usvg::SpreadMethod,
    alpha: f32,
}

impl<'a> Gradient<'a> {
    fn new(paint: &'a Paint, alpha: f32) -> Self {
        let base: &usvg::BaseGradient = match paint {
            Paint::LinearGradient(g) => g,
            Paint::RadialGradient(g) => g,
            _ => unreachable!("only linear and radial gradients reach tessellation"),
        };
        Self {
            paint,
            transform: base.transform().invert().unwrap_or_default(),
            stops: base.stops(),
            spread: base.spread_method(),
            alpha,
        }
    }

    fn at(&self, p: Pos2) -> Color32 {
        let mut p = sk::Point::from_xy(p.x, p.y);
        self.transform.map_point(&mut p);
        let t = match self.paint {
            Paint::LinearGradient(g) => {
                let delta = vec2(g.x2() - g.x1(), g.y2() - g.y1());
                vec2(p.x - g.x1(), p.y - g.y1()).dot(delta) / delta.length_sq()
            }
            Paint::RadialGradient(g) => {
                let ray = vec2(p.x - g.fx(), p.y - g.fy());
                let focus = vec2(g.fx() - g.cx(), g.fy() - g.cy());
                let a = ray.length_sq();
                if a <= f32::EPSILON {
                    0.0
                } else {
                    let b = ray.dot(focus);
                    let c = focus.length_sq() - g.r().get().powi(2);
                    a / ((b * b - a * c).max(0.0).sqrt() - b).max(f32::EPSILON)
                }
            }
            _ => unreachable!(),
        };
        let t = match self.spread {
            usvg::SpreadMethod::Pad => t.clamp(0.0, 1.0),
            usvg::SpreadMethod::Repeat => t.rem_euclid(1.0),
            usvg::SpreadMethod::Reflect => 1.0 - (t.rem_euclid(2.0) - 1.0).abs(),
        };
        let upper = self
            .stops
            .partition_point(|stop| stop.offset().get() < t)
            .min(self.stops.len() - 1);
        let a = self.stops[upper.saturating_sub(1)];
        let b = self.stops[upper];
        let t = ((t - a.offset().get()) / (b.offset().get() - a.offset().get()).max(f32::EPSILON))
            .clamp(0.0, 1.0);
        let (ca, cb) = (a.color(), b.color());
        let mix = |a: u8, b: u8| egui::lerp(f32::from(a)..=f32::from(b), t).round() as u8;
        let alpha = egui::lerp(a.opacity().get()..=b.opacity().get(), t) * self.alpha;
        Color32::from_rgba_unmultiplied(
            mix(ca.red, cb.red),
            mix(ca.green, cb.green),
            mix(ca.blue, cb.blue),
            (alpha * 255.0).round() as u8,
        )
    }
}
