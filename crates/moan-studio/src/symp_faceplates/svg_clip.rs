//! Clip the coloured mesh against a tessellated SVG silhouette at load time.
//! The PMS plates use one closed path per clip, including concave violin bodies.
use super::{draw_group, sk, Mesh, Pos2, Rect};
use egui::epaint::Vertex;

fn side(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn cut(poly: &[Vertex], out: &mut [Vertex], a: Pos2, b: Pos2) -> usize {
    let mut n = 0;
    let mut prev = poly[poly.len() - 1];
    let mut d = side(a, b, prev.pos);
    for &v in poly {
        let e = side(a, b, v.pos);
        if (e > 0. && d < 0.) || (e < 0. && d > 0.) {
            let t = (d / (d - e)).clamp(0., 1.);
            out[n] = Vertex {
                pos: prev.pos.lerp(v.pos, t),
                color: prev.color.lerp_to_gamma(v.color, t),
                uv: prev.uv,
            };
            n += 1;
        }
        if e >= 0. {
            out[n] = v;
            n += 1;
        }
        d = e;
        prev = v;
    }
    n
}

pub(super) fn apply(
    source: &Mesh,
    clip: &usvg::ClipPath,
    transform: sk::Transform,
    out: &mut Mesh,
) {
    let mut mask = Mesh::default();
    draw_group(clip.root(), 1., &mut mask, true);
    let xform = transform.pre_concat(clip.transform());
    let clips: Vec<_> = mask
        .indices
        .chunks_exact(3)
        .filter_map(|index| {
            let [a, mut b, mut c] = [index[0], index[1], index[2]].map(|i| {
                let pos = mask.vertices[i as usize].pos;
                let mut p = sk::Point::from_xy(pos.x, pos.y);
                xform.map_point(&mut p);
                egui::pos2(p.x, p.y)
            });
            let area = side(a, b, c);
            if area.abs() < 1e-6 {
                return None;
            }
            if area < 0. {
                std::mem::swap(&mut b, &mut c);
            }
            let mut bounds = Rect::from_two_pos(a, b);
            bounds.extend_with(c);
            Some((bounds, [a, b, c]))
        })
        .collect();
    let mut intermediate = Mesh::default();
    let dest = if clip.clip_path().is_some() {
        &mut intermediate
    } else {
        &mut *out
    };
    for tri in source.indices.chunks_exact(3) {
        let input = [tri[0], tri[1], tri[2]].map(|i| source.vertices[i as usize]);
        let mut bounds = Rect::from_two_pos(input[0].pos, input[1].pos);
        bounds.extend_with(input[2].pos);
        for &(bbox, [a, b, c]) in &clips {
            if !bounds.intersects(bbox) {
                continue;
            }
            // Each half-plane adds at most one vertex to a convex polygon.
            let mut first = [input[0]; 6];
            let mut second = [input[0]; 6];
            let n = cut(&input, &mut first, a, b);
            if n < 3 {
                continue;
            }
            let n = cut(&first[..n], &mut second, b, c);
            if n < 3 {
                continue;
            }
            let n = cut(&second[..n], &mut first, c, a);
            if n < 3 {
                continue;
            }
            let start = dest.vertices.len() as u32;
            dest.vertices.extend_from_slice(&first[..n]);
            for i in 2..(n as u32) {
                dest.add_triangle(start, start + i - 1, start + i);
            }
        }
    }
    if let Some(next) = clip.clip_path() {
        apply(&intermediate, next, transform, out);
    }
}

#[test]
fn clips_transformed_gradient_to_triangle() {
    let svg = r##"<svg viewBox="0 0 40 40" xmlns="http://www.w3.org/2000/svg"><defs>
        <linearGradient id="wood"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>
        <clipPath id="mask"><path d="M0 0H10L0 10Z"/></clipPath></defs>
        <g transform="translate(5 8)" clip-path="url(#mask)"><rect width="24" height="24" fill="url(#wood)"/></g>
        </svg>"##;
    let art = super::SvgArt::parse_clipped(svg).unwrap();
    let mut area = 0.;
    for t in art.mesh.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| art.mesh.vertices[i as usize].pos);
        area += side(a, b, c).abs() * 0.5;
        for p in [a, b, c] {
            assert!(p.x >= 4.999 && p.y >= 7.999 && p.x + p.y <= 23.001, "{p:?}");
        }
    }
    assert!((area - 50.).abs() < 0.01, "{area}");
}
