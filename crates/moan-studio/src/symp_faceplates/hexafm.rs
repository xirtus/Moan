// SPDX-License-Identifier: GPL-3.0-or-later
//! HexaFM inside Moan, drawn from the same SVG as the browser studio
//! (crates/hexafm/studio/hexafm.js + index.html). The panel geometry below is a line-by-line
//! port of `buildPanel`, `knob`, `fader`, `envEditor`, `drawAlgorithm` and `keyboard`, and the
//! gradients and filters are read from the studio's own `<defs>`, so both draw the same art.
//! The six operators are presented OP1 first, while the DX patch stores OP6 first.
use super::freyja::FreyjaDeck;
use super::svg_layers::{num, Scene, Svg, A};
use egui::{pos2, vec2, CursorIcon, Pos2, Rect, Sense, Ui};
use moan_symp::{ParamSpec, HEXA_ALGORITHMS};
use std::f32::consts::PI;
use std::sync::OnceLock;

const W: f32 = 1440.;
const H: f32 = 1040.;
const OPC: [&str; 6] = ["#ff3b5c", "#ff9f1c", "#ffe14d", "#3ef08a", "#33c9ff", "#a77bff"];
const NOTE: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const X0: f32 = 84.;
const X1: f32 = W - 84.;
const HY: f32 = 30.;
const R1Y: f32 = 114.;
const R1H: f32 = 280.;
const AX: f32 = X0;
const AW: f32 = 530.;
const SX: f32 = AX + AW + 16.;
const SW: f32 = 440.;
const MX: f32 = SX + SW + 16.;
const MW: f32 = X1 - MX;
const R2Y: f32 = 408.;
const R2H: f32 = 372.;
const GAP: f32 = 12.;
const TW: f32 = (X1 - X0 - GAP * 5.) / 6.;
const R3Y: f32 = 794.;
const R3H: f32 = 214.;
const VX: f32 = 462.;
const VW: f32 = 418.;
const VY: f32 = 30.;
const KX: f32 = X0 + 140.;
const KY: f32 = R3Y + 18.;
const KW: f32 = 812.;
const KH: f32 = 178.;
const RX: f32 = X0 + 140. + 812. + 30.;

const STUDIO: &str = include_str!("../../../hexafm/studio/index.html");

/// The studio's `<defs>` plus its text classes, spelled out for usvg.
fn head() -> &'static str {
    static HEAD: OnceLock<String> = OnceLock::new();
    HEAD.get_or_init(|| {
        let defs = STUDIO
            .find("<defs>")
            .and_then(|a| STUDIO[a..].find("</defs>").map(|b| &STUDIO[a..a + b + 7]))
            .unwrap_or("<defs/>");
        let style = "<style>\
text{font-family:Geist}\
.lb{font-weight:600;font-size:9.5px;letter-spacing:1.14px;fill:#9aa0ad;text-anchor:middle}\
.vl{font-weight:500;font-size:11px;fill:#d8dde6;text-anchor:middle}\
.tag{font-weight:700;font-size:10px;letter-spacing:2.4px;fill:#e8eaee}\
.brand{font-weight:700;font-size:24px;letter-spacing:9px;fill:#d4d7dc}\
.tagl{font-weight:500;font-size:9.5px;letter-spacing:2.4px;fill:#9a9ea3}\
.symp{font-weight:800;font-size:12px;letter-spacing:5px;fill:#d4d7dc}\
.vfd{font-weight:500;font-size:19px;letter-spacing:2px;fill:#7dffd4;filter:url(#vfdglow)}\
.vfdn{font-weight:400;font-size:19px;letter-spacing:3.5px;fill:#7dffd4;filter:url(#vfdglow)}\
.vfda{font-weight:500;font-size:9px;letter-spacing:2px;fill:#ffb44a;text-anchor:end;filter:url(#vfdglow)}\
.seg{font-weight:600;font-size:10.5px;letter-spacing:1.4px;fill:#9aa0ad;text-anchor:middle}\
.node{font-weight:800;font-size:20px;text-anchor:middle}\
.opn{font-weight:800;font-size:34px}\
.big{font-weight:700;font-size:20px;text-anchor:middle;fill:#eef1f6;letter-spacing:.4px}\
</style>";
        format!("{defs}{style}")
    })
}

fn n(v: f32) -> A<'static> {
    A::N(v)
}

// ------------------------------------------------------------------ widgets (ports of hexafm.js)

struct KnobArt<'a> {
    cx: f32,
    cy: f32,
    s: f32,
    color: &'a str,
    label: Option<&'a str>,
    value: Option<String>,
    t: f32,
}

fn knob(svg: &mut Svg, k: KnobArt<'_>) {
    let (cx, cy) = (k.cx, k.cy);
    let r = k.s / 2.;
    let ra = r * 0.92;
    let pt = |a: f32, rr: f32| (cx + rr * a.cos(), cy + rr * a.sin());
    svg.el("ellipse", &[("cx", n(cx)), ("cy", n(cy + r * 0.16)), ("rx", n(r * 0.82)), ("ry", n(r * 0.78)), ("fill", "#000".into()), ("opacity", n(0.55)), ("filter", "url(#soft)".into())]);
    let (x0, y0) = pt(PI * 0.75, ra);
    let (x1, y1) = pt(PI * 2.25, ra);
    let track = format!("M{} {} A{} {} 0 1 1 {} {}", num(x0), num(y0), num(ra), num(ra), num(x1), num(y1));
    svg.el("path", &[("d", track.into()), ("fill", "none".into()), ("stroke", "#06070a".into()), ("stroke-width", n(r * 0.1)), ("stroke-linecap", "round".into())]);
    let t = k.t.clamp(0., 1.);
    let a1 = PI * 0.75 + PI * 1.5 * t;
    if t > 0.005 {
        let (xv, yv) = pt(a1, ra);
        let d = format!("M{} {} A{} {} 0 {} 1 {} {}", num(x0), num(y0), num(ra), num(ra), if t > 2. / 3. { 1 } else { 0 }, num(xv), num(yv));
        svg.el("path", &[("fill", "none".into()), ("stroke-width", n(r * 0.1)), ("stroke-linecap", "round".into()), ("filter", "url(#glow)".into()), ("opacity", n(0.9)), ("d", d.clone().into()), ("stroke", k.color.into())]);
        svg.el("path", &[("fill", "none".into()), ("stroke", "#fff".into()), ("stroke-width", n(r * 0.025)), ("stroke-linecap", "round".into()), ("opacity", n(0.55)), ("d", d.into())]);
    }
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r * 0.74)), ("fill", "url(#skirt)".into())]);
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r * 0.70)), ("fill", "none".into()), ("stroke", "#000".into()), ("stroke-opacity", n(0.55)), ("stroke-width", n(r * 0.07)), ("stroke-dasharray", format!("{} {}", num(r * 0.035), num(r * 0.05)).into())]);
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r * 0.56)), ("fill", "url(#cap)".into()), ("stroke", "#0b0c0f".into())]);
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r * 0.56)), ("fill", "url(#brush)".into()), ("opacity", n(0.35))]);
    svg.el("ellipse", &[("cx", n(cx - r * 0.14)), ("cy", n(cy - r * 0.2)), ("rx", n(r * 0.3)), ("ry", n(r * 0.16)), ("fill", "#fff".into()), ("opacity", n(0.28))]);
    let (ix, iy) = pt(a1, r * 0.5);
    let (jx, jy) = pt(a1, r * 0.2);
    svg.el("line", &[("stroke-width", n((r * 0.08).max(2.))), ("stroke-linecap", "round".into()), ("filter", "url(#glowS)".into()), ("x1", n(jx)), ("y1", n(jy)), ("x2", n(ix)), ("y2", n(iy)), ("stroke", k.color.into())]);
    if let Some(label) = k.label {
        svg.text(&[("x", n(cx)), ("y", n(cy + r + 14.)), ("class", "lb".into())], label);
    }
    if let Some(value) = k.value {
        let y = cy + r + if k.label.is_some() { 27. } else { 14. };
        svg.text(&[("x", n(cx)), ("y", n(y)), ("class", "vl".into())], &value);
    }
}

fn fader(svg: &mut Svg, x: f32, y: f32, h: f32, color: &str, t: f32, value: Option<String>) {
    svg.el("rect", &[("x", n(x - 4.)), ("y", n(y)), ("width", n(8.)), ("height", n(h)), ("rx", n(4.)), ("fill", "#050608".into()), ("stroke", "#2a2d35".into())]);
    let fy = y + h * (1. - t.clamp(0., 1.));
    svg.el("rect", &[("x", n(x - 2.)), ("width", n(4.)), ("rx", n(2.)), ("filter", "url(#glow)".into()), ("y", n(fy)), ("height", n((y + h - fy).max(0.))), ("fill", color.into())]);
    for i in 0..=10 {
        let yy = y + h * i as f32 / 10.;
        svg.el("line", &[("x1", n(x + 9.)), ("x2", n(x + if i % 5 != 0 { 12. } else { 15. })), ("y1", n(yy)), ("y2", n(yy)), ("stroke", "#596070".into())]);
    }
    svg.open("g", &[("transform", format!("translate(0 {})", num(fy)).into())]);
    svg.el("rect", &[("x", n(x - 13.)), ("y", n(-9.)), ("width", n(26.)), ("height", n(26.)), ("rx", n(4.)), ("fill", "#000".into()), ("opacity", n(0.5)), ("filter", "url(#soft)".into())]);
    svg.el("rect", &[("x", n(x - 13.)), ("y", n(-13.)), ("width", n(26.)), ("height", n(26.)), ("rx", n(3.)), ("fill", "url(#fblack)".into()), ("stroke", "#000".into())]);
    for ly in [-8., 8.] {
        svg.el("line", &[("x1", n(x - 9.)), ("x2", n(x + 9.)), ("y1", n(ly)), ("y2", n(ly)), ("stroke", "#fff".into()), ("stroke-opacity", n(0.08))]);
    }
    svg.el("line", &[("x1", n(x - 10.)), ("x2", n(x + 10.)), ("y1", n(0.)), ("y2", n(0.)), ("stroke-width", n(2.)), ("stroke", color.into())]);
    svg.close("g");
    if let Some(v) = value {
        svg.text(&[("x", n(x)), ("y", n(y + h + 24.)), ("class", "vl".into())], &v);
    }
}

fn glass(svg: &mut Svg, x: f32, y: f32, w: f32, h: f32) {
    svg.el("rect", &[("x", n(x - 3.)), ("y", n(y - 3.)), ("width", n(w + 6.)), ("height", n(h + 6.)), ("rx", n(3.)), ("fill", "url(#bezel)".into())]);
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(2.)), ("fill", "url(#crt)".into()), ("stroke", "#000".into()), ("stroke-width", n(2.))]);
    svg.el("rect", &[("x", n(x + 1.5)), ("y", n(y + 1.5)), ("width", n(w - 3.)), ("height", n(h - 3.)), ("rx", n(2.)), ("fill", "none".into()), ("stroke", "#fff".into()), ("stroke-opacity", n(0.06))]);
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(2.)), ("fill", "url(#gridp)".into()), ("opacity", n(0.5))]);
    let d = format!("M{} {} H{} Q{} {} {} {} Z", num(x + 14.), num(y + 6.), num(x + w * 0.6), num(x + w * 0.3), num(y + h * 0.18), num(x + 10.), num(y + h * 0.35));
    svg.el("path", &[("d", d.into()), ("fill", "#fff".into()), ("opacity", n(0.035))]);
}

const ENV_PAD: f32 = 8.;
fn env_seg(r: f32) -> f32 {
    ((100. - r) / 100.).powf(1.6) + 0.04
}
/// Envelope points and the four handle positions (DX7 four rates / four levels).
fn env_points(x: f32, y: f32, w: f32, h: f32, rates: [f32; 4], levels: [f32; 4]) -> (Vec<(f32, f32)>, [(f32, f32); 4]) {
    let (iw, ih) = (w - ENV_PAD * 2., h - ENV_PAD * 2.);
    let s = [env_seg(rates[0]), env_seg(rates[1]), env_seg(rates[2]), 0.55, env_seg(rates[3])];
    let tot: f32 = s.iter().sum();
    let ly = |l: f32| y + ENV_PAD + ih * (1. - l / 99.);
    let mut cx = x + ENV_PAD;
    let mut pts = vec![(cx, ly(levels[3]))];
    for (i, si) in s.iter().enumerate() {
        cx += iw * si / tot;
        let lv = if i < 3 { levels[i] } else if i == 3 { levels[2] } else { levels[3] };
        pts.push((cx, ly(lv)));
    }
    let handles = [pts[1], pts[2], pts[3], pts[5]];
    (pts, handles)
}

#[allow(clippy::too_many_arguments)]
fn env_curve(svg: &mut Svg, x: f32, y: f32, w: f32, h: f32, color: &str, rates: [f32; 4], levels: [f32; 4], pitch: bool) {
    let (pts, handles) = env_points(x, y, w, h, rates, levels);
    let join = |sep: &str, pair: &str| pts.iter().map(|(a, b)| format!("{}{pair}{}", num(*a), num(*b))).collect::<Vec<_>>().join(sep);
    let area = format!("M{} {} L{} L{} {} Z", num(x + ENV_PAD), num(y + h - ENV_PAD), join(" L", " "), num(x + w - ENV_PAD), num(y + h - ENV_PAD));
    svg.el("path", &[("fill", color.into()), ("opacity", n(0.12)), ("d", area.into())]);
    svg.el("polyline", &[("fill", "none".into()), ("stroke", color.into()), ("stroke-width", n(2.)), ("filter", "url(#glowS)".into()), ("points", join(" ", ",").into())]);
    if pitch {
        let ly = y + ENV_PAD + (h - ENV_PAD * 2.) * (1. - 50. / 99.);
        svg.el("line", &[("x1", n(x + 6.)), ("x2", n(x + w - 6.)), ("stroke", "#fff".into()), ("stroke-opacity", n(0.08)), ("y1", n(ly)), ("y2", n(ly))]);
    }
    for (hx, hy) in handles {
        svg.el("circle", &[("r", n(4.2)), ("fill", "#0a0e10".into()), ("stroke", color.into()), ("stroke-width", n(2.)), ("cx", n(hx)), ("cy", n(hy))]);
    }
}

fn sine_path(x0: f32, y0: f32, x1: f32, y1: f32, cycles: f32, amp: f32, phase: f32) -> String {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let l = dx.hypot(dy).max(1e-6);
    let (nx, ny) = (-dy / l, dx / l);
    let f1 = |v: f32| (v * 10.).round() / 10.;
    let mut s = String::new();
    for i in 0..=60 {
        let t = i as f32 / 60.;
        let a = amp * (PI * t).sin() * (2. * PI * cycles * t + phase).sin();
        s.push_str(if i > 0 { " L" } else { "M" });
        s.push_str(&format!("{} {}", num(f1(x0 + dx * t + nx * a)), num(f1(y0 + dy * t + ny * a))));
    }
    s
}

// ------------------------------------------------------------------ algorithm graph

struct Graph {
    edges: Vec<(usize, usize)>,
    carriers: Vec<usize>,
    fb: Option<usize>,
    depth: [usize; 7],
}

/// `algGraph` from hexafm.js, ops numbered 1..=6.
fn graph(alg: usize) -> Graph {
    let flags = HEXA_ALGORITHMS[alg.min(31)];
    let mut writers: [Vec<usize>; 3] = Default::default();
    let (mut edges, mut carriers, mut fb) = (Vec::new(), Vec::new(), None);
    for (k, &fl) in flags.iter().enumerate() {
        let op = 6 - k;
        let (inb, outb, add) = (((fl >> 4) & 3) as usize, (fl & 3) as usize, fl & 4 != 0);
        if inb != 0 {
            edges.extend(writers[inb].iter().map(|&m| (m, op)));
        }
        if fl & 0xc0 == 0xc0 {
            fb = Some(op);
        }
        if outb == 0 {
            carriers.push(op);
        } else if add {
            writers[outb].push(op);
        } else {
            writers[outb] = vec![op];
        }
    }
    fn d(op: usize, edges: &[(usize, usize)], carriers: &[usize], memo: &mut [Option<usize>; 7]) -> usize {
        if let Some(v) = memo[op] {
            return v;
        }
        let v = if carriers.contains(&op) {
            0
        } else {
            edges.iter().filter(|e| e.0 == op).map(|e| d(e.1, edges, carriers, memo) + 1).max().unwrap_or(0)
        };
        memo[op] = Some(v);
        v
    }
    let mut memo = [None; 7];
    let mut depth = [0; 7];
    for op in 1..=6 {
        depth[op] = d(op, &edges, &carriers, &mut memo);
    }
    Graph { edges, carriers, fb, depth }
}

fn algorithm_layer(svg: &mut Svg, alg: usize, on: [bool; 6], amp: f32, t: f32) {
    let g = graph(alg);
    let max_d = g.depth[1..].iter().copied().max().unwrap_or(0);
    let rows = max_d + 1;
    let y_of = |d: usize| R1Y + 200. - d as f32 * if rows > 1 { (168. / (rows - 1) as f32).min(62.) } else { 0. };
    let mut x_of = [0f32; 7];
    for dep in 0..=max_d {
        let mut list: Vec<usize> = (1..=6).filter(|&op| g.depth[op] == dep).collect();
        if dep > 0 {
            let avg = |op: usize| {
                let t: Vec<f32> = g.edges.iter().filter(|e| e.0 == op).map(|e| x_of[e.1]).collect();
                if t.is_empty() {
                    0.
                } else {
                    t.iter().sum::<f32>() / t.len() as f32
                }
            };
            list.sort_by(|a, b| avg(*a).total_cmp(&avg(*b)));
        }
        let len = list.len();
        for (i, op) in list.into_iter().enumerate() {
            x_of[op] = AX + AW * (i + 1) as f32 / (len + 1) as f32;
        }
    }
    let bus_y = y_of(0) + 38.;
    svg.el("rect", &[("x", n(AX + 60.)), ("y", n(bus_y - 1.5)), ("width", n(AW - 120.)), ("height", n(3.)), ("rx", n(1.5)), ("fill", "url(#rainbow)".into()), ("filter", "url(#glowL)".into()), ("opacity", n(0.9))]);
    let phase = t * 6. * (0.3 + amp);
    for &op in &g.carriers {
        let (x, y) = (x_of[op], y_of(0));
        let d = sine_path(x, y + 22., x, bus_y, 2.5, 6. * (0.35 + 0.9 * amp), phase);
        svg.el("path", &[("d", d.into()), ("stroke", OPC[op - 1].into()), ("stroke-width", n(2.)), ("fill", "none".into()), ("filter", "url(#glowS)".into())]);
    }
    for &(m, c) in &g.edges {
        let d = sine_path(x_of[m], y_of(g.depth[m]) + 24., x_of[c], y_of(g.depth[c]) - 24., 4., 9. * (0.35 + 0.9 * amp), phase);
        svg.el("path", &[("stroke", OPC[m - 1].into()), ("stroke-width", n(7.)), ("fill", "none".into()), ("opacity", n(0.25)), ("filter", "url(#soft)".into()), ("d", d.clone().into())]);
        svg.el("path", &[("stroke", OPC[m - 1].into()), ("stroke-width", n(2.4)), ("fill", "none".into()), ("filter", "url(#glowS)".into()), ("d", d.clone().into()), ("opacity", n(0.45 + 0.55 * amp))]);
        svg.el("path", &[("stroke", "#fff".into()), ("stroke-width", n(0.8)), ("fill", "none".into()), ("opacity", n(0.7)), ("d", d.into())]);
    }
    if let Some(fb) = g.fb {
        let (x, y) = (x_of[fb], y_of(g.depth[fb]));
        let d = format!("M{} {} C{} {} {} {} {} {}", num(x + 22.), num(y - 10.), num(x + 70.), num(y - 60.), num(x + 70.), num(y + 50.), num(x + 24.), num(y + 12.));
        svg.el("path", &[("d", d.into()), ("stroke", OPC[fb - 1].into()), ("stroke-width", n(2.4)), ("fill", "none".into()), ("filter", "url(#glowS)".into()), ("stroke-dasharray", "5 4".into())]);
    }
    let f1 = |v: f32| (v * 10.).round() / 10.;
    for op in 1..=6 {
        let (x, y, c) = (x_of[op], y_of(g.depth[op]), OPC[op - 1]);
        let hex = (0..6)
            .map(|k| {
                let a = (60. * k as f32 + 30.) * PI / 180.;
                format!("{},{}", num(f1(x + 25. * a.cos())), num(f1(y + 25. * a.sin())))
            })
            .collect::<Vec<_>>()
            .join(" ");
        svg.el("polygon", &[("points", hex.clone().into()), ("fill", c.into()), ("opacity", n(0.1 + 0.6 * amp)), ("filter", "url(#glowL)".into())]);
        svg.el("polygon", &[("points", hex.into()), ("fill", "#0a0e10".into()), ("stroke", c.into()), ("stroke-width", n(2.5)), ("filter", "url(#glowS)".into()), ("opacity", n(if on[op - 1] { 1. } else { 0.3 }))]);
        svg.text(&[("x", n(x)), ("y", n(y + 7.)), ("class", "node".into()), ("fill", c.into())], &op.to_string());
    }
    for i in 0..32 {
        let sel = i == alg;
        svg.el("rect", &[("x", n(AX + 18. + i as f32 * 15.6)), ("y", n(R1Y + R1H - 26.)), ("width", n(13.)), ("height", n(13.)), ("rx", n(3.)), ("fill", if sel { "#e8ecf3" } else { "#11161a" }.into()), ("stroke", if sel { "#fff" } else { "#26303a" }.into())]);
    }
}

/// A still of the panel for track headers and folded tiles: chassis and keys, no live parts.
pub(crate) fn thumbnail() -> String {
    let mut svg = Svg::new();
    keyboard_layer(&mut svg, None);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{}{}{}</svg>"#,
        head(),
        background(),
        svg.0
    )
}

// ------------------------------------------------------------------ static chassis

fn background() -> &'static str {
    static BG: OnceLock<String> = OnceLock::new();
    BG.get_or_init(|| {
        let mut s = Svg::new();
        s.el("rect", &[("x", n(0.)), ("y", n(0.)), ("width", n(W)), ("height", n(H)), ("fill", "#0a0b0e".into())]);
        for cx in [10., W - 54.] {
            s.el("rect", &[("x", n(cx)), ("y", n(12.)), ("width", n(44.)), ("height", n(H - 24.)), ("rx", n(6.)), ("fill", "url(#cheek)".into()), ("stroke", "#000".into()), ("stroke-width", n(2.))]);
            s.el("rect", &[("x", n(cx + if cx < 100. { 12. } else { 29. })), ("y", n(40.)), ("width", n(3.)), ("height", n(H - 80.)), ("rx", n(1.5)), ("fill", "#000".into()), ("opacity", n(0.6))]);
        }
        s.el("rect", &[("x", n(54.)), ("y", n(12.)), ("width", n(W - 108.)), ("height", n(H - 24.)), ("rx", n(2.)), ("fill", "url(#metal)".into()), ("stroke", "#000".into()), ("stroke-width", n(2.))]);
        s.el("rect", &[("x", n(54.)), ("y", n(12.)), ("width", n(W - 108.)), ("height", n(H - 24.)), ("rx", n(2.)), ("fill", "url(#brushed)".into())]);
        s.el("rect", &[("x", n(55.)), ("y", n(13.)), ("width", n(W - 110.)), ("height", n(1.5)), ("fill", "#fff".into()), ("opacity", n(0.12))]);
        for (i, c) in OPC.iter().enumerate() {
            s.el("rect", &[("x", n(84.)), ("y", n(99. + i as f32 * 1.5)), ("width", n(W - 168.)), ("height", n(0.9)), ("fill", (*c).into()), ("opacity", n(0.85))]);
        }
        for sx in [64., W - 74.] {
            for sy in [24., H - 34.] {
                s.el("circle", &[("cx", n(sx + 5.)), ("cy", n(sy + 5.)), ("r", n(4.5)), ("fill", "url(#cap)".into())]);
                s.el("path", &[("d", format!("M{} {}h6", num(sx + 2.), num(sy + 5.)).into()), ("stroke", "#333".into()), ("stroke-width", n(1.2))]);
            }
        }
        s.text(&[("x", n(84.)), ("y", n(55.)), ("class", "brand".into())], "HEXAFM");
        s.text(&[("x", n(85.)), ("y", n(77.)), ("class", "tagl".into())], "SIX OPERATOR FM SYNTHESIZER  ·  HX-6");
        s.text(&[("x", n(392.)), ("y", n(53.)), ("class", "symp".into())], "SYMP");
        for (i, c) in OPC.iter().enumerate() {
            s.el("circle", &[("cx", n(395. + i as f32 * 7.6)), ("cy", n(73.)), ("r", n(2.3)), ("fill", (*c).into()), ("filter", "url(#glowS)".into())]);
        }
        s.el("rect", &[("x", n(VX)), ("y", n(VY)), ("width", n(VW)), ("height", n(56.)), ("rx", n(3.)), ("fill", "#121416".into())]);
        s.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", "url(#vfdglass)".into())]);
        glass(&mut s, AX, R1Y, AW, R1H);
        s.text(&[("x", n(AX + 18.)), ("y", n(R1Y + 26.)), ("class", "tag".into())], "ALGORITHM");
        glass(&mut s, SX, R1Y, SW, R1H);
        s.text(&[("x", n(SX + 18.)), ("y", n(R1Y + 26.)), ("class", "tag".into())], "OUTPUT");
        s.el("rect", &[("x", n(MX)), ("y", n(R1Y)), ("width", n(MW)), ("height", n(R1H)), ("rx", n(2.)), ("fill", "url(#panel)".into()), ("stroke", "#000".into()), ("stroke-width", n(1.5))]);
        s.text(&[("x", n(MX + 16.)), ("y", n(R1Y + 24.)), ("class", "tag".into())], "LFO");
        s.el("line", &[("x1", n(MX + 14.)), ("x2", n(MX + MW - 14.)), ("y1", n(R1Y + 160.)), ("y2", n(R1Y + 160.)), ("stroke", "#000".into()), ("stroke-opacity", n(0.6))]);
        s.text(&[("x", n(MX + 16.)), ("y", n(R1Y + 182.)), ("class", "tag".into())], "PITCH ENV");
        glass(&mut s, MX + 16., R1Y + 192., MW - 32., 76.);
        for i in 0..6 {
            let x = X0 + i as f32 * (TW + GAP);
            s.el("rect", &[("x", n(x)), ("y", n(R2Y)), ("width", n(TW)), ("height", n(R2H)), ("rx", n(2.)), ("fill", "url(#panel)".into()), ("stroke", "#000".into()), ("stroke-width", n(1.5))]);
            glass(&mut s, x + 12., R2Y + 60., TW - 24., 74.);
        }
        s.el("rect", &[("x", n(X0)), ("y", n(R3Y)), ("width", n(X1 - X0)), ("height", n(R3H)), ("rx", n(2.)), ("fill", "url(#panel)".into()), ("stroke", "#000".into()), ("stroke-width", n(1.5))]);
        for (wx, lab) in [(X0 + 26., "PITCH"), (X0 + 84., "MOD")] {
            s.el("rect", &[("x", n(wx)), ("y", n(R3Y + 22.)), ("width", n(40.)), ("height", n(150.)), ("rx", n(6.)), ("fill", "#050608".into()), ("stroke", "#2a2e35".into())]);
            s.el("rect", &[("x", n(wx + 6.)), ("y", n(R3Y + 28.)), ("width", n(28.)), ("height", n(138.)), ("rx", n(5.)), ("fill", "url(#wheel)".into())]);
            s.text(&[("x", n(wx + 20.)), ("y", n(R3Y + 192.)), ("class", "lb".into())], lab);
        }
        s.el("rect", &[("x", n(KX - 6.)), ("y", n(KY - 6.)), ("width", n(KW + 12.)), ("height", n(KH + 12.)), ("rx", n(4.)), ("fill", "#050608".into())]);
        s.el("rect", &[("x", n(KX)), ("y", n(KY)), ("width", n(KW)), ("height", n(6.)), ("fill", "#7a1a2a".into())]);
        s.text(&[("x", n(RX + 60.)), ("y", n(R3Y + 174.)), ("class", "lb".into())], "FEEDBACK");
        s.0
    })
}

// ------------------------------------------------------------------ patch access

struct Patch<'a> {
    specs: &'a [ParamSpec],
    v: &'a mut [f32],
    changed: bool,
}
impl Patch<'_> {
    fn index(&self, id: u32) -> Option<usize> {
        self.specs.binary_search_by_key(&id, |s| s.id).ok()
    }
    fn get(&self, id: u32) -> f32 {
        self.index(id).map_or(0., |i| self.v[i])
    }
    fn set(&mut self, id: u32, value: f32) {
        let Some(i) = self.index(id) else { return };
        let v = self.specs[i].clamp(value);
        if self.v[i] != v {
            self.v[i] = v;
            self.changed = true;
        }
    }
}

/// A knob's binding: which parameter, its range and how its value reads.
#[derive(Clone, Copy)]
struct Dial {
    id: u32,
    cx: f32,
    cy: f32,
    s: f32,
    min: f32,
    max: f32,
    step: f32,
    def: f32,
    label: Option<&'static str>,
    fmt: Fmt,
}
#[derive(Clone, Copy, PartialEq)]
enum Fmt {
    None,
    Round,
    Percent,
    Note,
    Porta,
}
impl Dial {
    fn get(&self, c: &Patch<'_>) -> f32 {
        if self.id == 325 && c.get(324) == 0. {
            0.
        } else {
            c.get(self.id)
        }
    }
    fn set(&self, c: &mut Patch<'_>, v: f32) {
        c.set(self.id, v);
        match self.id {
            305 => c.set(306, v),
            325 => c.set(324, if v > 0. { 1. } else { 0. }),
            _ => {}
        }
    }
    fn text(&self, v: f32) -> Option<String> {
        Some(match self.fmt {
            Fmt::None => return None,
            Fmt::Round => format!("{}", v.round() as i64),
            Fmt::Percent => format!("{}", (v * 100.).round() as i64),
            Fmt::Note => {
                let v = v.round() as i64;
                format!("{}{}", NOTE[v.rem_euclid(12) as usize], v.div_euclid(12) + 1)
            }
            Fmt::Porta => {
                if v.round() > 0. {
                    format!("{}", v.round() as i64)
                } else {
                    "OFF".into()
                }
            }
        })
    }
    fn art<'a>(&self, c: &Patch<'_>, color: &'a str) -> KnobArt<'a> {
        let v = self.get(c);
        KnobArt { cx: self.cx, cy: self.cy, s: self.s, color, label: self.label, value: self.text(v), t: (v - self.min) / (self.max - self.min) }
    }
}

#[allow(clippy::too_many_arguments)]
fn dial(id: u32, cx: f32, cy: f32, s: f32, min: f32, max: f32, step: f32, def: f32, label: Option<&'static str>, fmt: Fmt) -> Dial {
    Dial { id, cx, cy, s, min, max, step, def, label, fmt }
}

fn op_base(i: usize) -> u32 {
    (5 - i as u32) * 21
}
fn op_x(i: usize) -> f32 {
    X0 + i as f32 * (TW + GAP)
}

fn header_dials() -> [Dial; 2] {
    [
        dial(300, 1222., HY + 26., 40., 0., 1., 0., 1., Some("VOLUME"), Fmt::None),
        dial(301, 1290., HY + 26., 40., 0., 1., 0., 1., Some("CUTOFF"), Fmt::None),
    ]
}
fn lfo_dials() -> [Dial; 5] {
    let lk = [("SPEED", 137), ("DELAY", 138), ("PITCH", 139), ("AMP", 140), ("SENS", 143)];
    let mut out = [header_dials()[0]; 5];
    for (i, (lab, id)) in lk.into_iter().enumerate() {
        let max = if id == 143 { 7. } else { 99. };
        out[i] = dial(id, MX + 16. + (MW - 32.) / 10. + i as f32 * (MW - 32.) / 5., R1Y + 100., 40., 0., max, 1., if id == 143 { 3. } else { 0. }, Some(lab), Fmt::Round);
    }
    out
}
fn op_dials(i: usize) -> [Dial; 5] {
    let (x, b) = (op_x(i), op_base(i));
    let small = [("FINE", 19, 0., 99., 0.), ("DETUNE", 20, 0., 14., 7.), ("VELO", 15, 0., 7., 0.), ("RATE KS", 13, 0., 7., 0.)];
    let s = |j: usize| {
        let (lab, f, mn, mx, df) = small[j];
        dial(b + f, x + 26. + j as f32 * (TW - 52.) / 3., R2Y + 322., 32., mn, mx, 1., df, Some(lab), Fmt::None)
    };
    [dial(b + 18, x + TW * 0.38, R2Y + 196., 92., 0., 31., 1., 1., None, Fmt::None), s(0), s(1), s(2), s(3)]
}
fn perf_dials() -> [Dial; 5] {
    [
        dial(135, RX + 60., R3Y + 80., 104., 0., 7., 1., 0., None, Fmt::None),
        dial(302, RX + 160., R3Y + 52., 46., 0., 1., 0., 0., Some("RESO"), Fmt::Percent),
        dial(144, RX + 236., R3Y + 52., 46., 0., 48., 1., 24., Some("TRANSPOSE"), Fmt::Note),
        dial(305, RX + 160., R3Y + 140., 46., 0., 12., 1., 2., Some("BEND"), Fmt::Round),
        dial(325, RX + 236., R3Y + 140., 46., 0., 127., 1., 0., Some("PORTA"), Fmt::Porta),
    ]
}

// ------------------------------------------------------------------ interaction

#[derive(Clone, Copy)]
struct Frame {
    origin: Pos2,
    scale: f32,
}
impl Frame {
    fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.origin + vec2(x, y) * self.scale, vec2(w, h) * self.scale)
    }
    fn panel(self, p: Pos2) -> Pos2 {
        pos2((p.x - self.origin.x) / self.scale, (p.y - self.origin.y) / self.scale)
    }
}

/// Mouse-wheel notches this frame (positive = away from the user), as the browser's `wheel`.
fn wheel_delta(ui: &Ui) -> f32 {
    ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                _ => None,
            })
            .sum()
    })
}

fn drive_dial(ui: &mut Ui, f: Frame, c: &mut Patch<'_>, d: &Dial) {
    let r = d.s / 2.;
    let hit = f.rect(d.cx - r, d.cy - r, d.s, d.s);
    let id = ui.make_persistent_id(("hexafm-dial", d.id));
    let resp = ui.interact(hit, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let range = d.max - d.min;
    let snap = |v: f32| if d.step > 0. { (v / d.step).round() * d.step } else { v };
    if resp.drag_started() {
        let v = d.get(c);
        ui.data_mut(|m| m.insert_temp(id, v));
    }
    if resp.dragged() {
        let mut acc = ui.data(|m| m.get_temp::<f32>(id)).unwrap_or_else(|| d.get(c));
        let delta = resp.drag_delta();
        let fine = ui.input(|i| i.modifiers.shift);
        acc = (acc + (-delta.y + delta.x * 0.3) * range / if fine { 900. } else { 180. }).clamp(d.min, d.max);
        ui.data_mut(|m| m.insert_temp(id, acc));
        let v = snap(acc);
        if v != d.get(c) {
            d.set(c, v);
        }
    }
    if resp.double_clicked() {
        d.set(c, d.def);
    }
    if resp.hovered() {
        let wheel = wheel_delta(ui);
        if wheel != 0. {
            let step = if d.step > 0. { d.step } else { range / 100. };
            d.set(c, snap((d.get(c) + wheel.signum() * step).clamp(d.min, d.max)));
        }
    }
    if let Some(spec) = c.index(d.id).map(|i| &c.specs[i]) {
        let label = d.label.unwrap_or(spec.name);
        let v = d.get(c);
        resp.on_hover_text(format!("{label}  {}", d.text(v).unwrap_or_else(|| format!("{v:.2}"))));
    }
}

fn drive_fader(ui: &mut Ui, f: Frame, c: &mut Patch<'_>, id: u32, x: f32, y: f32, h: f32) {
    let hit = f.rect(x - 14., y - 14., 28., h + 28.);
    let key = ui.make_persistent_id(("hexafm-fader", id));
    let resp = ui.interact(hit, key, Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    if resp.drag_started() {
        let v = c.get(id);
        ui.data_mut(|m| m.insert_temp(key, v));
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let mut acc = ui.data(|m| m.get_temp::<f32>(key)).unwrap_or_else(|| c.get(id));
        acc = (acc - resp.drag_delta().y / f.scale * 99. / if fine { h * 4. } else { h }).clamp(0., 99.);
        ui.data_mut(|m| m.insert_temp(key, acc));
        c.set(id, acc.round());
    }
    if resp.double_clicked() {
        c.set(id, 99.);
    }
    if resp.hovered() {
        let wheel = wheel_delta(ui);
        if wheel != 0. {
            c.set(id, (c.get(id) + wheel.signum()).clamp(0., 99.));
        }
    }
    resp.on_hover_text(format!("LEVEL  {}", c.get(id).round()));
}

#[allow(clippy::too_many_arguments)]
fn drive_env(ui: &mut Ui, f: Frame, c: &mut Patch<'_>, ids: [u32; 8], x: f32, y: f32, w: f32, h: f32) {
    let rates = [0, 1, 2, 3].map(|i| c.get(ids[i]));
    let levels = [4, 5, 6, 7].map(|i| c.get(ids[i]));
    let (_, handles) = env_points(x, y, w, h, rates, levels);
    let ih = h - ENV_PAD * 2.;
    for (i, (hx, hy)) in handles.into_iter().enumerate() {
        let key = ui.make_persistent_id(("hexafm-env", ids[i]));
        let resp = ui.interact(f.rect(hx - 11., hy - 11., 22., 22.), key, Sense::drag()).on_hover_cursor(CursorIcon::Move);
        if resp.drag_started() {
            let start = (c.get(ids[i]), c.get(ids[4 + i]));
            ui.data_mut(|m| m.insert_temp(key, start));
        }
        if resp.dragged() {
            let (mut ar, mut al) = ui.data(|m| m.get_temp::<(f32, f32)>(key)).unwrap_or((rates[i], levels[i]));
            let d = resp.drag_delta() / f.scale;
            ar = (ar - d.x * 0.5).clamp(0., 99.);
            al = (al - d.y * 99. / ih).clamp(0., 99.);
            ui.data_mut(|m| m.insert_temp(key, (ar, al)));
            c.set(ids[i], ar.round());
            c.set(ids[4 + i], al.round());
        }
        resp.on_hover_text(format!("RATE {}  ·  LEVEL {}", rates[i], levels[i]));
    }
}

fn click(ui: &mut Ui, f: Frame, key: impl std::hash::Hash + std::fmt::Debug, r: [f32; 4], tip: &str) -> bool {
    let resp = ui
        .interact(f.rect(r[0], r[1], r[2], r[3]), ui.make_persistent_id(("hexafm", key)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let clicked = resp.clicked();
    if !tip.is_empty() {
        resp.on_hover_text(tip);
    }
    clicked
}

/// Keys in paint order (white, then black), as in the studio's `keyboard`.
fn key_rects() -> Vec<(Rect, u8, bool)> {
    let ww = KW / 29.;
    let white_semis = [0, 2, 4, 5, 7, 9, 11];
    let mut keys = Vec::new();
    let mut blacks = Vec::new();
    for k in 0..29usize {
        let note = 36 + (k / 7) as u8 * 12 + white_semis[k % 7];
        let x = KX + k as f32 * ww;
        keys.push((Rect::from_min_size(pos2(x + 0.6, KY + 6.), vec2(ww - 1.2, KH - 8.)), note, false));
        if [0, 1, 3, 4, 5].contains(&(k % 7)) && k < 28 {
            blacks.push((Rect::from_min_size(pos2(KX + (k + 1) as f32 * ww - ww * 0.3, KY + 6.), vec2(ww * 0.6, KH * 0.6)), note + 1, true));
        }
    }
    keys.extend(blacks);
    keys
}

fn keyboard_layer(svg: &mut Svg, held: Option<u8>) {
    for (r, note, black) in key_rects() {
        let down = held == Some(note);
        if down {
            svg.open("g", &[("transform", "translate(0 2)".into())]);
        }
        let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
        let led = OPC[note as usize % 6];
        if black {
            svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(2.5)), ("fill", "url(#black)".into()), ("stroke", "#000".into())]);
            svg.el("rect", &[("x", n(x + 2.)), ("y", n(KY + 8.)), ("width", n(w - 4.)), ("height", n(h - 14.)), ("rx", n(2.)), ("fill", "#fff".into()), ("opacity", n(0.06))]);
            if down {
                svg.el("rect", &[("x", n(x + 3.)), ("y", n(KY + KH * 0.6 - 4.)), ("width", n(w - 6.)), ("height", n(3.)), ("rx", n(1.5)), ("filter", "url(#glow)".into()), ("fill", led.into())]);
            }
        } else {
            svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(3.)), ("fill", "url(#white)".into()), ("stroke", "#8d8f95".into()), ("stroke-width", n(0.6))]);
            if down {
                svg.el("rect", &[("x", n(x + 3.4)), ("y", n(KY + KH - 22.)), ("width", n(w - 6.8)), ("height", n(4.)), ("rx", n(2.)), ("filter", "url(#glow)".into()), ("fill", led.into())]);
            }
        }
        if down {
            svg.close("g");
        }
    }
}

fn wheel_layer(svg: &mut Svg, wx: f32, pos: f32, spring: bool) {
    for k in 0..18 {
        let yy = R3Y + 32. + (k as f32 * 7.6 + pos * 60.) % 136.;
        svg.el("line", &[("x1", n(wx + 8.)), ("x2", n(wx + 32.)), ("y1", n(yy)), ("y2", n(yy)), ("stroke", "#000".into()), ("stroke-opacity", n(0.5))]);
    }
    svg.el("rect", &[("x", n(wx + 6.)), ("width", n(28.)), ("height", n(6.)), ("rx", n(2.)), ("fill", if spring { "#e8ecf3" } else { "#ff3b5c" }.into()), ("filter", "url(#glowS)".into()), ("y", n(R3Y + 28. + 138. * (1. - pos) - 3.))]);
}

// ------------------------------------------------------------------ scope (patch preview)

#[derive(Clone, Default)]
struct Preview {
    patch: Vec<f32>,
    note: u8,
    wave: Vec<f32>,
    peak: f32,
}
fn preview(c: &Patch<'_>, note: u8) -> Preview {
    use moan_symp::{instantiate_instrument, SympEvent, SympEventKind};
    let mut engine = instantiate_instrument("org.symp.hexafm", 48000.).expect("HexaFM");
    for (s, &v) in c.specs.iter().zip(c.v.iter()) {
        engine.set_param(s.id, v);
    }
    let mut samples = vec![0.; 6144];
    let mut right = vec![0.; samples.len()];
    engine.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note, velocity: 0.82 } }], &mut samples, &mut right);
    let start = (2049..5100).find(|&i| samples[i - 1] < 0. && samples[i] >= 0.).unwrap_or(2048);
    let wave = samples[start..start + 916].to_vec();
    let peak = wave.iter().map(|s| s.abs()).fold(0., f32::max);
    Preview { patch: c.v.to_vec(), note, wave, peak }
}

fn scope_layer(svg: &mut Svg, p: &Preview) {
    let (x, y, w, h) = (SX + 6., R1Y + 34., SW - 12., R1H - 40.);
    let gain = (0.42 / p.peak.max(0.02)).min(6.);
    for (k, col) in OPC.iter().enumerate() {
        let pts = (0..900)
            .step_by(3)
            .map(|i| {
                let s = p.wave.get(i + k * 3).copied().unwrap_or(0.);
                let py = y + h / 2. - s * gain * h * (0.46 - k as f32 * 0.035);
                format!("{},{}", num(x + w * i as f32 / 899.), num(py.clamp(y, y + h)))
            })
            .collect::<Vec<_>>()
            .join(" ");
        svg.el("polyline", &[("points", pts.into()), ("fill", "none".into()), ("stroke", (*col).into()), ("stroke-width", n(1.2)), ("opacity", n(0.85)), ("filter", "url(#glowS)".into())]);
    }
}

// ------------------------------------------------------------------ the faceplate

pub(super) fn draw(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32], preset: &str) -> bool {
    let mut c = Patch { specs, v: values, changed: false };
    let scale = (ui.available_width() / W).min(ui.available_height() / H).clamp(0.30, 1.35);
    let (r, _) = ui.allocate_exact_size(vec2(W, H) * scale, Sense::hover());
    let f = Frame { origin: r.min, scale };
    let bridge = egui::Id::unique("freyja_deck");
    let mut deck = ui.data(|d| d.get_temp::<FreyjaDeck>(bridge)).unwrap_or_default();
    let preset_index = ui.data(|d| d.get_temp::<usize>(egui::Id::unique("hexafm_preset_index")));

    // ---- input first, so this frame already shows the new values
    for d in header_dials().iter().chain(lfo_dials().iter()).chain(perf_dials().iter()) {
        drive_dial(ui, f, &mut c, d);
    }
    for i in 0..6 {
        for d in op_dials(i) {
            drive_dial(ui, f, &mut c, &d);
        }
        let (x, b) = (op_x(i), op_base(i));
        drive_fader(ui, f, &mut c, b + 16, x + TW - 34., R2Y + 150., 120.);
        drive_env(ui, f, &mut c, [b, b + 1, b + 2, b + 3, b + 4, b + 5, b + 6, b + 7], x + 12., R2Y + 60., TW - 24., 74.);
        if click(ui, f, ("op-switch", i), [x + TW - 62., R2Y + 20., 46., 24.], "Operator on / off") {
            let on = c.get(200 + i as u32) > 0.5;
            c.set(200 + i as u32, if on { 0. } else { 1. });
        }
        if click(ui, f, ("op-mode", i), [x + TW * 0.38 - 44., R2Y + 244., 88., 36.], "Switch ratio / fixed frequency") {
            let m = c.get(b + 17);
            c.set(b + 17, if m > 0. { 0. } else { 1. });
        }
    }
    drive_env(ui, f, &mut c, [126, 127, 128, 129, 130, 131, 132, 133], MX + 16., R1Y + 192., MW - 32., 76.);
    for (i, name) in ["MODERN", "MARK I", "OPL", "MONO"].into_iter().enumerate() {
        if click(ui, f, ("engine", i), [898. + i as f32 * 74., 40., 66., 40.], name) {
            if i < 3 {
                c.set(303, i as f32);
            } else {
                let m = c.get(304);
                c.set(304, if m > 0. { 0. } else { 1. });
            }
        }
    }
    let bw = (MW - 32.) / 6.;
    for (i, name) in ["Triangle", "Saw down", "Saw up", "Square", "Sine", "Sample and hold"].into_iter().enumerate() {
        if click(ui, f, ("wave", i), [MX + 16. + i as f32 * bw, R1Y + 34., bw - 6., 26.], name) {
            c.set(142, i as f32);
        }
    }
    for i in 0..32 {
        if click(ui, f, ("alg", i), [AX + 18. + i as f32 * 15.6, R1Y + R1H - 26., 13., 13.], &format!("Algorithm {}", i + 1)) {
            c.set(134, i as f32);
        }
    }
    let alg_area = ui.interact(f.rect(AX, R1Y + 30., AW, R1H - 64.), ui.make_persistent_id("hexafm-alg-wheel"), Sense::hover());
    if alg_area.hovered() {
        let wheel = wheel_delta(ui);
        if wheel != 0. {
            let a = c.get(134) as i32;
            c.set(134, ((a + if wheel < 0. { 1 } else { 31 }) % 32) as f32);
        }
    }
    for (i, (zx, zw, tip)) in [(VX + 6., 86., "Previous voice"), (VX + 92., VW - 150., "Open the voice library"), (VX + VW - 58., 52., "Next voice")].into_iter().enumerate() {
        if click(ui, f, ("vfd", i), [zx, VY + 5., zw, 46.], tip) {
            match i {
                0 => deck.previous = true,
                1 => deck.browse = true,
                _ => deck.next = true,
            }
        }
    }
    for (i, wx) in [X0 + 26., X0 + 84.].into_iter().enumerate() {
        let resp = ui.interact(f.rect(wx, R3Y + 22., 40., 150.), ui.make_persistent_id(("hexafm-wheel", i)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if resp.dragged() {
            let d = resp.drag_delta().y / f.scale / 138.;
            if i == 0 {
                deck.bend = (deck.bend - d * 2.).clamp(-1., 1.);
            } else {
                deck.modulation = (deck.modulation - d).clamp(0., 1.);
            }
        }
        if resp.drag_stopped() && i == 0 {
            deck.bend = 0.;
        }
    }
    let keys = ui.interact(f.rect(KX, KY, KW, KH), ui.make_persistent_id("hexafm-keys"), Sense::drag());
    deck.note = keys
        .interact_pointer_pos()
        .filter(|_| keys.is_pointer_button_down_on())
        .map(|p| f.panel(p))
        .and_then(|p| key_rects().into_iter().rev().find(|(r, _, _)| r.contains(p)).map(|(_, n, _)| n));

    // ---- paint
    let scene = Scene::new(ui.painter_at(r), "hexafm", head(), r.min, scale);
    scene.layer("bg", Rect::from_min_size(Pos2::ZERO, vec2(W, H)), background());
    let on: [bool; 6] = std::array::from_fn(|i| c.get(200 + i as u32) > 0.5);
    let playing = deck.note.is_some();
    let time = ui.input(|i| i.time) as f32;
    // The lasers move while a key is down, 30 frames a second, as the studio's live amplitude does.
    let (amp, t) = if playing { (0.6, (time * 30.).floor() / 30.) } else { (0., 0.) };
    if playing {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }

    let mut s = Svg::new();
    let name: String = preset.to_uppercase().chars().take(18).collect();
    let idx = preset_index.map_or_else(|| "----".into(), |i| format!("{:04}", i + 1));
    let bank = preset_index.and_then(|i| moan_symp::HEXA_BANK_NAMES.get(i / 32).copied()).unwrap_or("HX-6");
    s.text(&[("x", n(VX + 22.)), ("y", n(VY + 37.)), ("class", "vfd".into())], &idx);
    s.text(&[("x", n(VX + 104.)), ("y", n(VY + 37.)), ("class", "vfdn".into())], &name);
    s.text(&[("x", n(VX + VW - 22.)), ("y", n(VY + 21.)), ("class", "vfda".into())], &bank.to_uppercase().chars().take(14).collect::<String>());
    s.text(&[("x", n(VX + VW - 22.)), ("y", n(VY + 42.)), ("class", "vfda".into())], &format!("ALG {}", c.get(134) as i32 + 1));
    s.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", "url(#mesh)".into()), ("opacity", n(0.5))]);
    s.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", "url(#vglare)".into())]);
    scene.layer("vfd", Rect::from_min_size(pos2(VX, VY), vec2(VW, 56.)), &s.0);

    // engine keys, volume / cutoff, VU
    let mut s = Svg::new();
    let (eng, mono) = (c.get(303) as usize, c.get(304) > 0.);
    for (i, name) in ["MODERN", "MARK I", "OPL", "MONO"].into_iter().enumerate() {
        let (bx, by, bw, bh) = (898. + i as f32 * 74., 46., 66., 34.);
        let lit = if i < 3 { i == eng } else { mono };
        let mut led = vec![("cx", n(bx + bw / 2.)), ("cy", n(by - 6.)), ("r", n(2.8)), ("fill", if lit { "#7dffd4" } else { "#1d2a27" }.into())];
        if lit {
            led.push(("filter", "url(#glowS)".into()));
        }
        s.el("circle", &led);
        s.el("rect", &[("x", n(bx)), ("y", n(by + 3.)), ("width", n(bw)), ("height", n(bh)), ("rx", n(2.)), ("fill", "#000".into()), ("opacity", n(0.5)), ("filter", "url(#soft)".into())]);
        s.el("rect", &[("x", n(bx)), ("y", n(by)), ("width", n(bw)), ("height", n(bh)), ("rx", n(2.)), ("fill", "url(#keyface)".into()), ("stroke", "#0e0f10".into()), ("stroke-width", n(0.8))]);
        s.el("rect", &[("x", n(bx + 1.)), ("y", n(by + 1.)), ("width", n(bw - 2.)), ("height", n(1.2)), ("fill", "#fff".into()), ("opacity", n(0.12))]);
        s.text(&[("x", n(bx + bw / 2.)), ("y", n(by + bh / 2. + 4.)), ("class", "seg".into()), ("style", format!("fill:{}", if lit { "#eef1f6" } else { "#9aa0ad" }).into())], name);
    }
    for d in header_dials() {
        knob(&mut s, d.art(&c, if d.id == 300 { "#e8ecf3" } else { "#33c9ff" }));
    }
    let preview_id = ui.make_persistent_id("hexafm-preview");
    let note = deck.note.unwrap_or(60);
    let mut cache = ui.data_mut(|d| d.remove_temp::<Preview>(preview_id)).unwrap_or_default();
    if cache.patch.as_slice() != &*c.v || note != cache.note {
        cache = preview(&c, note);
    }
    let peak = if playing { cache.peak } else { 0. };
    for i in 0..10 {
        let lit = peak > 10f32.powf((i as f32 - 9.) * 0.25);
        let col = if !lit {
            "#22252b"
        } else if i < 5 {
            "#3ef08a"
        } else if i < 8 {
            "#ffe14d"
        } else {
            "#ff3b5c"
        };
        s.el("rect", &[("x", n(1334.)), ("y", n(HY + 50. - i as f32 * 5.)), ("width", n(14.)), ("height", n(3.5)), ("rx", n(1.)), ("fill", col.into())]);
    }
    scene.layer("head", Rect::from_min_max(pos2(890., 20.), pos2(1370., 100.)), &s.0);

    // algorithm
    let mut s = Svg::new();
    algorithm_layer(&mut s, c.get(134) as usize, on, amp, t);
    scene.layer("alg", Rect::from_min_size(pos2(AX, R1Y), vec2(AW, R1H)), &s.0);

    // scope
    let mut s = Svg::new();
    scope_layer(&mut s, &cache);
    scene.layer("scope", Rect::from_min_size(pos2(SX + 6., R1Y + 34.), vec2(SW - 12., R1H - 40.)), &s.0);
    ui.data_mut(|d| d.insert_temp(preview_id, cache));

    // LFO + pitch EG
    let mut s = Svg::new();
    let waves = ["M0 8 L5 0 L10 8 L15 0", "M0 0 L10 8 V0", "M0 8 L10 0 V8", "M0 8 V0 H7 V8 H14 V0", "M0 4 C3 -2 5 -2 7 4 S11 10 14 4", "M0 6 H3 V1 H6 V7 H9 V3 H12 V5 H14"];
    let wv = c.get(142) as usize;
    for (i, d) in waves.iter().enumerate() {
        let bx = MX + 16. + i as f32 * bw;
        s.el("rect", &[("x", n(bx)), ("y", n(R1Y + 34.)), ("width", n(bw - 6.)), ("height", n(26.)), ("rx", n(2.)), ("stroke", "#000".into()), ("fill", if i == wv { "#1fb5a3" } else { "#121418" }.into())]);
        s.el("path", &[("d", (*d).into()), ("transform", format!("translate({},{})", num(bx + bw / 2. - 10.), num(R1Y + 43.)).into()), ("stroke-width", n(1.6)), ("fill", "none".into()), ("stroke", if i == wv { "#06201c" } else { "#9aa0ad" }.into())]);
    }
    for d in lfo_dials() {
        knob(&mut s, d.art(&c, "#33c9ff"));
    }
    env_curve(&mut s, MX + 16., R1Y + 192., MW - 32., 76., "#ffe14d", [126, 127, 128, 129].map(|i| c.get(i)), [130, 131, 132, 133].map(|i| c.get(i)), true);
    scene.layer("lfo", Rect::from_min_size(pos2(MX, R1Y), vec2(MW, R1H)), &s.0);

    // operators
    for i in 0..6 {
        let (x, b, col) = (op_x(i), op_base(i), OPC[i]);
        let cc = if on[i] { col } else { "#4a4f5a" };
        let mut s = Svg::new();
        s.el("rect", &[("x", n(x)), ("y", n(R2Y)), ("width", n(TW)), ("height", n(4.)), ("rx", n(2.)), ("fill", col.into()), ("filter", "url(#glowS)".into()), ("opacity", n(if on[i] { 0.95 } else { 0.25 }))]);
        s.text(&[("x", n(x + 16.)), ("y", n(R2Y + 44.)), ("class", "opn".into()), ("fill", cc.into())], &(i + 1).to_string());
        s.el("circle", &[("cx", n(x + TW - 74.)), ("cy", n(R2Y + 32.)), ("r", n(4.)), ("filter", "url(#glow)".into()), ("fill", if on[i] { col } else { "#2a2e35" }.into()), ("opacity", n(if playing && on[i] { 0.7 } else { 0.25 }))]);
        s.el("rect", &[("x", n(x + TW - 62.)), ("y", n(R2Y + 20.)), ("width", n(46.)), ("height", n(24.)), ("rx", n(12.)), ("fill", "#07080a".into()), ("stroke", "#2a2e35".into())]);
        s.el("circle", &[("cy", n(R2Y + 32.)), ("r", n(9.)), ("fill", "url(#cap)".into()), ("cx", n(if on[i] { x + TW - 28. } else { x + TW - 50. }))]);
        env_curve(&mut s, x + 12., R2Y + 60., TW - 24., 74., cc, [b, b + 1, b + 2, b + 3].map(|id| c.get(id)), [b + 4, b + 5, b + 6, b + 7].map(|id| c.get(id)), false);
        for d in op_dials(i) {
            knob(&mut s, d.art(&c, cc));
        }
        let (mode, co, fi) = (c.get(b + 17), c.get(b + 18), c.get(b + 19));
        let (txt, lab) = if mode > 0. {
            let hz = 10f32.powf((co as i32 & 3) as f32 + fi / 100.);
            let t = if hz >= 1000. {
                format!("{:.*}k", if hz >= 10000. { 1 } else { 2 }, hz / 1000.)
            } else {
                format!("{:.*}", if hz >= 100. { 0 } else { 2 }, hz)
            };
            (t, "FIXED HZ")
        } else {
            let r = if co == 0. { 0.5 } else { co } * (1. + fi / 100.);
            (if r >= 10. { format!("{r:.1}") } else { format!("{r:.2}") }, "RATIO")
        };
        s.text(&[("x", n(x + TW * 0.38)), ("y", n(R2Y + 262.)), ("class", "big".into()), ("fill", if on[i] { "#eef1f6" } else { "#5b616d" }.into())], &txt);
        s.text(&[("x", n(x + TW * 0.38)), ("y", n(R2Y + 277.)), ("class", "lb".into())], lab);
        let lv = c.get(b + 16);
        fader(&mut s, x + TW - 34., R2Y + 150., 120., cc, lv / 99., Some(format!("{}", lv.round() as i64)));
        scene.layer(&format!("op{i}"), Rect::from_min_size(pos2(x - 4., R2Y - 6.), vec2(TW + 8., R2H + 12.)), &s.0);
    }

    // performance row
    let mut s = Svg::new();
    wheel_layer(&mut s, X0 + 26., deck.bend / 2. + 0.5, true);
    wheel_layer(&mut s, X0 + 84., deck.modulation, false);
    scene.layer("wheels", Rect::from_min_size(pos2(X0 + 20., R3Y + 16.), vec2(112., 162.)), &s.0);
    let mut s = Svg::new();
    keyboard_layer(&mut s, deck.note);
    scene.layer("keys", Rect::from_min_size(pos2(KX - 2., KY), vec2(KW + 4., KH + 4.)), &s.0);
    let mut s = Svg::new();
    for (k, d) in perf_dials().iter().enumerate() {
        knob(&mut s, d.art(&c, if k == 0 { "#a77bff" } else if d.id == 302 { "#33c9ff" } else { "#e8ecf3" }));
    }
    s.text(&[("x", n(RX + 60.)), ("y", n(R3Y + 158.)), ("class", "big".into())], &format!("{}", c.get(135).round() as i64));
    scene.layer("perf", Rect::from_min_size(pos2(RX - 10., R3Y + 4.), vec2(X1 - RX + 8., R3H - 8.)), &s.0);

    ui.data_mut(|d| d.insert_temp(bridge, deck));
    ui.collapsing("All 180 parameters", |ui| {
        for (bank, title) in ["OP1", "OP2", "OP3", "OP4", "OP5", "OP6", "Pitch / LFO", "Voice", "Controllers"].iter().enumerate() {
            let range = match bank {
                0..=5 => (5 - bank) * 21..(6 - bank) * 21,
                6 => 126..145,
                7 => 145..161,
                _ => 161..180,
            };
            ui.collapsing(*title, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for i in range {
                        let spec = &specs[i];
                        let mut value = c.v[i];
                        if ui
                            .add(egui::DragValue::new(&mut value).prefix(format!("{} ", spec.name)).range(spec.min..=spec.max).speed(if spec.is_stepped { 1. } else { 0.01 }))
                            .changed()
                        {
                            c.set(spec.id, value);
                        }
                    }
                });
            });
        }
    });
    c.changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, specs: &[ParamSpec], v: &mut [f32], events: Vec<egui::Event>) {
        let mut out = ctx.run_ui(
            egui::RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 1120.))), ..Default::default() },
            |ui| {
                draw(ui, specs, v, "Preset");
            },
        );
        out.textures_delta.clear();
    }
    fn tap(ctx: &egui::Context, specs: &[ParamSpec], v: &mut [f32], pos: Pos2) {
        for pressed in [true, false] {
            frame(ctx, specs, v, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    }

    #[test]
    fn graph_matches_engine_buses() {
        for i in 0..32 {
            let g = graph(i);
            assert!(!g.carriers.is_empty());
            assert!(g.edges.iter().all(|&(m, c)| m > c), "alg {i}");
            assert_eq!(g.carriers.len(), HEXA_ALGORITHMS[i].iter().filter(|f| **f & 3 == 0).count());
        }
        assert_eq!(graph(31).carriers.len(), 6);
        assert!(graph(31).edges.is_empty());
    }

    #[test]
    fn studio_svg_parses() {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 1040">{}{}</svg>"#, head(), background());
        let tree = usvg::Tree::from_str(&svg, super::super::svg_layers::svg_options()).expect("panel svg");
        assert!(tree.root().has_children());
    }

    #[test]
    fn clicks_reach_the_right_parameters() {
        let mut inst = moan_symp::instantiate_instrument("org.symp.hexafm", 48000.).unwrap();
        inst.load_preset(11);
        let specs = inst.param_specs();
        let mut values = specs.iter().map(|s| inst.get_param(s.id)).collect::<Vec<_>>();
        let ctx = egui::Context::default();
        frame(&ctx, specs, &mut values, vec![]);
        for op in 0..6usize {
            let x = op_x(op);
            for (pos, id) in [(pos2(x + TW - 39., R2Y + 32.), 200 + op as u32), (pos2(x + TW * 0.38, R2Y + 258.), op_base(op) + 17)] {
                let mut expected = values.clone();
                let index = specs.iter().position(|s| s.id == id).unwrap();
                expected[index] = 1. - expected[index];
                tap(&ctx, specs, &mut values, pos);
                assert_eq!(expected, values, "OP {} control {id}", op + 1);
            }
        }
        for i in [0usize, 7, 31] {
            tap(&ctx, specs, &mut values, pos2(AX + 24.5 + i as f32 * 15.6, R1Y + R1H - 19.5));
            assert_eq!(values[specs.iter().position(|s| s.id == 134).unwrap()], i as f32);
        }
    }
}
