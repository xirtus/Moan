// SPDX-License-Identifier: GPL-3.0-or-later
//! Freyja's panel as the web studio draws it (crates/symp-freyja/studio/freyja.js), rendered
//! as SVG layers. The studio's own `<defs>` and its widget markup are reused, so Moan shows
//! the same art as the browser. Input is handled first in each frame, then the layers paint.

use super::{
    osc_samples, position, read_table, reading, wave_name, wave_table, wavetables, Controls, FreyjaDeck,
};
use crate::symp_faceplates::freyja_routing::{DESTINATIONS, SOURCES};
use crate::symp_faceplates::svg_layers::{Scene, Svg, A};
use egui::{pos2, vec2, CursorIcon, Pos2, Rect, Sense, Ui};
use moan_symp::{freyja_controls as odin, ParamSpec};
use std::f32::consts::PI;
use std::sync::OnceLock;

const W: f32 = 1440.;
const H: f32 = 1040.;
const RB: [&str; 8] = ["#f43f5e", "#fb923c", "#facc15", "#34d399", "#22d3ee", "#60a5fa", "#a78bfa", "#e879f9"];
const OSC_C: [&str; 3] = ["#f43f5e", "#facc15", "#22d3ee"];
const FIL_C: [&str; 2] = ["#fb923c", "#a78bfa"];
const AMP_C: &str = "#34d399";
const LFO_C: &str = "#60a5fa";
const VFD_C: &str = "#f5b8ff";
const VX: f32 = 468.;
const VW: f32 = 440.;
const VY: f32 = 38.;
const DECK_Y: f32 = 898.;
const KX: f32 = 244.;
const KY: f32 = DECK_Y + 6.;
const KW: f32 = 1130.;
const KH: f32 = 106.;
/// Page names down the walnut cheek, in the studio's order, with Moan's page number for each.
const PAGES: [(&str, usize); 7] = [("PLAY", 0), ("OSC", 1), ("FILTER", 2), ("MOD", 4), ("ENV", 3), ("ARP", 5), ("FX", 6)];
/// The studio's short type names (freyja.js OSC_TYPES / FIL_TYPES).
const OSC_NAMES: [(i32, &str); 12] = [(2, "ANALOG"), (3, "WAVETABLE"), (4, "MULTI"), (5, "VECTOR"), (6, "CHIPTUNE"), (7, "FM"), (8, "PM"), (15, "NOISE"), (20, "WAVE DRAW"), (21, "CHIP DRAW"), (22, "SPECTRAL"), (1, "OFF")];
const FIL_NAMES: [(i32, &str); 14] = [(2, "LP 24"), (3, "LP 12"), (4, "BP 24"), (5, "BP 12"), (6, "HP 24"), (7, "HP 12"), (15, "SEM"), (19, "DIODE"), (24, "SK LP"), (25, "SK HP"), (30, "COMB"), (35, "FORMANT"), (40, "RING"), (1, "OFF")];
const ENV_NAMES: [&str; 4] = ["AMP ENV", "FILTER ENV", "MOD ENV", "GLOBAL ENV"];
const FX: [(&str, &str, &str, &str); 5] = [
    ("DRIVE", "dist_on", "dist_boost", RB[0]),
    ("PHASE", "phaser_on", "phaser_drywet", RB[2]),
    ("CHORUS", "chorus_on", "chorus_drywet", RB[3]),
    ("DELAY", "delay_on", "delay_wet", RB[5]),
    ("PLATE", "reverb_on", "rev_drywet", RB[7]),
];

const STUDIO: &str = include_str!("../../../symp-freyja/studio/index.html");

fn head() -> &'static str {
    static HEAD: OnceLock<String> = OnceLock::new();
    HEAD.get_or_init(|| {
        let defs = STUDIO
            .find("<defs>")
            .and_then(|a| STUDIO[a..].find("</defs>").map(|b| &STUDIO[a..a + b + 7]))
            .unwrap_or("<defs/>");
        // The studio's classes with `font` shorthands and em spacing expanded for usvg.
        let style = "<style>\
text{font-family:Geist}\
.lb{font-weight:600;font-size:10.5px;letter-spacing:1.68px;fill:#7c8aa3;text-anchor:middle}\
.lbs{font-weight:600;font-size:9.5px;letter-spacing:1.14px;fill:#6b7890;text-anchor:middle}\
.ttl{font-weight:700;font-size:12px;letter-spacing:2.4px;fill:#c7d0de}\
.typ{font-weight:600;font-size:10.5px;letter-spacing:1.47px;fill:#8fa0bb}\
.brand{font-weight:700;font-size:24px;letter-spacing:9px;fill:#d4d7dc}\
.tagl{font-weight:500;font-size:9.5px;letter-spacing:2.4px;fill:#9a9ea3}\
.symp{font-weight:800;font-size:12px;letter-spacing:5px;fill:#d4d7dc}\
.vfd{font-weight:500;font-size:19px;letter-spacing:2px;fill:#f5b8ff;filter:url(#vfdglow)}\
.vfdn{font-weight:400;font-size:19px;letter-spacing:3.5px;fill:#f5b8ff;filter:url(#vfdglow)}\
.vfda{font-weight:500;font-size:9px;letter-spacing:2px;fill:#ffb44a;text-anchor:end;filter:url(#vfdglow)}\
.seg{font-weight:600;font-size:10.5px;letter-spacing:1.4px;fill:#9aa0ad;text-anchor:middle}\
.segon{font-weight:600;font-size:10.5px;letter-spacing:1.4px;fill:#eef1f6;text-anchor:middle}\
.jl{font-weight:600;font-size:8.5px;letter-spacing:.85px;fill:#7c8aa3;text-anchor:middle}\
.pg{font-weight:700;font-size:10px;letter-spacing:2.8px;text-anchor:middle}\
</style>";
        format!("{defs}{style}")
    })
}

fn n(v: f32) -> A<'static> {
    A::N(v)
}
fn s(v: &str) -> A<'_> {
    A::S(v)
}

// ------------------------------------------------------------------ widgets (ports of freyja.js)

/// The concept knob: graphite cap on a dark skirt, a glowing value arc and indicator.
#[allow(clippy::too_many_arguments)]
fn knob(svg: &mut Svg, cx: f32, cy: f32, size: f32, color: &str, t: f32, bipolar: bool, enabled: bool, label: Option<&str>) {
    let r = size / 2.;
    let ra = r * 1.22;
    let pt = |a: f32, rr: f32| (cx + rr * a.cos(), cy + rr * a.sin());
    let (x0, y0) = pt(PI * 0.75, ra);
    let (x1, y1) = pt(PI * 2.25, ra);
    svg.el("path", &[("d", format!("M{x0} {y0} A{ra} {ra} 0 1 1 {x1} {y1}").into()), ("fill", s("none")), ("stroke", s("#05070b")), ("stroke-width", n((r * 0.2).max(4.))), ("stroke-linecap", s("round"))]);
    let t = t.clamp(0., 1.);
    let a1 = PI * 0.75 + PI * 1.5 * t;
    let (xv, yv) = pt(a1, ra);
    let d = if bipolar {
        let (xm, ym) = pt(PI * 1.5, ra);
        ((t - 0.5).abs() > 0.004).then(|| format!("M{xm} {ym} A{ra} {ra} 0 0 {} {xv} {yv}", (t > 0.5) as u8))
    } else {
        (t > 0.004).then(|| format!("M{x0} {y0} A{ra} {ra} 0 {} 1 {xv} {yv}", (t > 2. / 3.) as u8))
    };
    let c = if enabled { color } else { "#3a4252" };
    if let Some(d) = d {
        svg.el("path", &[("d", d.into()), ("fill", s("none")), ("stroke", s(c)), ("stroke-width", n((r * 0.14).max(3.))), ("stroke-linecap", s("round")), ("filter", s("url(#glow)"))]);
    }
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r)), ("fill", s("url(#kskirt)")), ("filter", s("url(#fdrop)"))]);
    svg.el("circle", &[("cx", n(cx)), ("cy", n(cy)), ("r", n(r * 0.756)), ("fill", s("url(#kcap)"))]);
    svg.el("ellipse", &[("cx", n(cx)), ("cy", n(cy - r * 0.31)), ("rx", n(r * 0.53)), ("ry", n(r * 0.34)), ("fill", s("url(#kshine)"))]);
    let (ix, iy) = pt(a1, r * 0.7);
    let (jx, jy) = pt(a1, r * 0.3);
    // usvg drops a filter on a zero-width shape, so keep a dead-straight line a hair off axis.
    let ix = if (ix - jx).abs() < 0.01 { jx + 0.02 } else { ix };
    let iy = if (iy - jy).abs() < 0.01 { jy + 0.02 } else { iy };
    svg.el("line", &[("x1", n(jx)), ("y1", n(jy)), ("x2", n(ix)), ("y2", n(iy)), ("stroke", s(c)), ("stroke-width", n((r * 0.1).max(2.5))), ("stroke-linecap", s("round")), ("filter", s("url(#glowS)"))]);
    if let Some(label) = label {
        let y = cy + ra + if size > 100. { 26. } else { 20. };
        svg.text(&[("x", n(cx)), ("y", n(y)), ("class", s(if size < 60. { "lbs" } else { "lb" }))], label);
    }
}

fn fader(svg: &mut Svg, x: f32, y: f32, h: f32, color: &str, t: f32, label: &str) {
    svg.el("rect", &[("x", n(x - 3.)), ("y", n(y)), ("width", n(6.)), ("height", n(h)), ("rx", n(3.)), ("fill", s("#05070a")), ("stroke", s("#262e3b"))]);
    for i in 0..=8 {
        let yy = y + h * i as f32 / 8.;
        svg.el("line", &[("x1", n(x - 16.)), ("x2", n(x - 11.)), ("y1", n(yy)), ("y2", n(yy)), ("stroke", s("#3a4252"))]);
    }
    let yy = y + h * (1. - t.clamp(0., 1.));
    if y + h - yy > 0.5 {
        svg.el("rect", &[("x", n(x - 2.)), ("y", n(yy)), ("width", n(4.)), ("height", n(y + h - yy)), ("rx", n(2.)), ("fill", s(color)), ("filter", s("url(#glowS)"))]);
    }
    svg.open("g", &[("transform", format!("translate(0 {})", super::super::svg_layers::num(yy)).into())]);
    svg.el("rect", &[("x", n(x - 19.)), ("y", n(-14.)), ("width", n(38.)), ("height", n(28.)), ("rx", n(4.)), ("fill", s("#000")), ("opacity", n(0.5)), ("filter", s("url(#soft)"))]);
    svg.el("rect", &[("x", n(x - 19.)), ("y", n(-14.)), ("width", n(38.)), ("height", n(28.)), ("rx", n(4.)), ("fill", s("url(#fadercap)")), ("stroke", s("#05070a"))]);
    svg.el("line", &[("x1", n(x - 15.)), ("x2", n(x + 15.)), ("y1", n(0.)), ("y2", n(0.02)), ("stroke", s(color)), ("stroke-width", n(1.5)), ("filter", s("url(#glowS)"))]);
    svg.close("g");
    svg.text(&[("x", n(x)), ("y", n(y + h + 30.)), ("class", s("lb"))], label);
}

fn card(svg: &mut Svg, x: f32, y: f32, w: f32, h: f32) {
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(14.)), ("fill", s("url(#panelA)")), ("stroke", s("#262e3b"))]);
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(14.)), ("fill", s("url(#brush)"))]);
    svg.el("line", &[("x1", n(x + 14.)), ("y1", n(y + 1.)), ("x2", n(x + w - 14.)), ("y2", n(y + 1.)), ("stroke", s("#fff")), ("stroke-opacity", n(0.08))]);
}

fn title(svg: &mut Svg, x: f32, y: f32, text: &str, color: Option<&str>) {
    if let Some(c) = color {
        svg.el("circle", &[("cx", n(x + 5.)), ("cy", n(y - 4.)), ("r", n(4.5)), ("fill", s(c)), ("filter", s("url(#glowS)"))]);
    }
    svg.text(&[("x", n(x + if color.is_some() { 17. } else { 0. })), ("y", n(y)), ("class", s("ttl"))], text);
}

/// The glass well behind a waveform (everything of the studio's `lens` but the ribbon).
fn lens(svg: &mut Svg, x: f32, y: f32, w: f32, h: f32) {
    svg.el("rect", &[("x", n(x - 3.)), ("y", n(y - 3.)), ("width", n(w + 6.)), ("height", n(h + 6.)), ("rx", n(15.)), ("fill", s("#05070b")), ("stroke", s("#2a3242"))]);
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(12.)), ("fill", s("url(#glass)"))]);
    svg.open("g", &[("opacity", n(0.5))]);
    for i in 1..8 {
        let gx = x + w * i as f32 / 8.;
        svg.el("line", &[("x1", n(gx)), ("x2", n(gx)), ("y1", n(y + 4.)), ("y2", n(y + h - 4.)), ("stroke", s("#16233a"))]);
    }
    for i in 1..4 {
        let gy = y + h * i as f32 / 4.;
        svg.el("line", &[("x1", n(x + 4.)), ("x2", n(x + w - 4.)), ("y1", n(gy)), ("y2", n(gy)), ("stroke", s("#16233a"))]);
    }
    svg.close("g");
    svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(12.)), ("fill", s("url(#glassHi)"))]);
}

/// The rainbow laser ribbon: halo, four strands and a white core, clipped to the lens.
/// `ys` are evenly spaced samples in -1..1 (already scaled by the studio's gain).
#[allow(clippy::too_many_arguments)]
fn laser(svg: &mut Svg, uid: &str, x: f32, y: f32, w: f32, h: f32, ys: &[f32], base: f32, bright: f32) {
    if ys.len() < 2 {
        return;
    }
    let pad = 7.;
    let amp = h / 2. - pad * 2.;
    let mid = y + base;
    let last = (ys.len() - 1) as f32;
    let mut points = String::with_capacity(ys.len() * 14);
    for (i, v) in ys.iter().enumerate() {
        let px = x + pad * 1.6 + i as f32 / last * (w - pad * 3.2);
        points.push_str(&format!("{:.2},{:.2} ", px, mid - v * amp));
    }
    svg.0.push_str(&format!(
        "<clipPath id=\"c{uid}\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"/></clipPath><linearGradient id=\"g{uid}\" gradientUnits=\"userSpaceOnUse\" x1=\"{x}\" x2=\"{}\">",
        x + W
    ));
    for (i, c) in RB.iter().enumerate() {
        svg.0.push_str(&format!("<stop offset=\"{:.4}\" stop-color=\"{c}\"/>", i as f32 / 7.));
    }
    svg.0.push_str("</linearGradient>");
    let grad = format!("url(#g{uid})");
    svg.open("g", &[("clip-path", format!("url(#c{uid})").into()), ("fill", s("none")), ("stroke-linejoin", s("round")), ("stroke-linecap", s("round"))]);
    // usvg drops filters on zero-height shapes (a flat line), so a flat halo goes unblurred.
    let (lo, hi) = ys.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let mut halo = vec![("points", s(&points)), ("stroke", s(&grad)), ("stroke-width", n(4.5)), ("opacity", n(0.45 * bright))];
    if hi - lo > 1e-3 {
        halo.push(("filter", s("url(#glowBig)")));
    }
    svg.el("polyline", &halo);
    for off in [-2.25, -0.75, 0.75, 2.25] {
        svg.el("polyline", &[("points", s(&points)), ("stroke", s(&grad)), ("stroke-width", n(1.1)), ("opacity", n(0.7 * bright)), ("transform", format!("translate(0 {off})").into())]);
    }
    svg.el("polyline", &[("points", s(&points)), ("stroke", s("#fff")), ("stroke-width", n(0.8)), ("opacity", n(0.75 * bright))]);
    svg.close("g");
}

/// The studio's dark keyface button with a LED above it.
fn led_key(svg: &mut Svg, bx: f32, by: f32, bw: f32, bh: f32, label: &str, on: bool, led: &str) {
    let mut a = vec![("cx", n(bx + bw / 2.)), ("cy", n(by - 7.)), ("r", n(2.8)), ("fill", s(if on { led } else { "#2a2030" }))];
    if on {
        a.push(("filter", s("url(#glowS)")));
    }
    svg.el("circle", &a);
    svg.el("rect", &[("x", n(bx)), ("y", n(by + 3.)), ("width", n(bw)), ("height", n(bh)), ("rx", n(2.)), ("fill", s("#000")), ("opacity", n(0.5)), ("filter", s("url(#soft)"))]);
    svg.el("rect", &[("x", n(bx)), ("y", n(by)), ("width", n(bw)), ("height", n(bh)), ("rx", n(2.)), ("fill", s("url(#keyface)")), ("stroke", s("#0e0f10")), ("stroke-width", n(0.8))]);
    svg.el("rect", &[("x", n(bx + 1.)), ("y", n(by + 1.)), ("width", n(bw - 2.)), ("height", n(1.2)), ("fill", s("#fff")), ("opacity", n(0.12))]);
    svg.text(&[("x", n(bx + bw / 2.)), ("y", n(by + bh / 2. + 4.)), ("class", s(if on { "segon" } else { "seg" }))], label);
}

/// Round tab ("1 2 3 G") as on the ENV and LFO cards.
fn tab(svg: &mut Svg, bx: f32, by: f32, w: f32, h: f32, label: &str, on: bool, color: &str) {
    svg.el("rect", &[("x", n(bx)), ("y", n(by)), ("width", n(w)), ("height", n(h)), ("rx", n(h / 2.)), ("fill", s("#0b0f16")), ("stroke", s(if on { color } else { "#262e3b" }))]);
    svg.text(&[("x", n(bx + w / 2.)), ("y", n(by + h / 2. + 4.)), ("class", s(if on { "segon" } else { "seg" }))], label);
}

/// A type name followed by the studio's small ▾.
fn type_text(svg: &mut Svg, x: f32, y: f32, text: &str, middle: bool) {
    let anchor = if middle { " text-anchor=\"middle\"" } else { "" };
    svg.0.push_str(&format!(
        "<text x=\"{x}\" y=\"{y}\" class=\"typ\"{anchor}>{}<tspan dx=\"4\" font-size=\"7\" letter-spacing=\"0\">▼</tspan></text>",
        text.replace('&', "&amp;").replace('<', "&lt;")
    ));
}

// ------------------------------------------------------------------ static art

/// A still of the PLAY page for track headers and folded tiles: no live parts.
pub(super) fn thumbnail() -> String {
    let mut svg = Svg::new();
    keyboard_layer(&mut svg, 0, None);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{}{}{}{}</svg>"#,
        head(),
        chrome(),
        play_static(),
        svg.0
    )
}

/// Backdrop, walnut case, brushed face, nameplate and VFD bezel: never changes.
fn chrome() -> &'static str {
    static BG: OnceLock<String> = OnceLock::new();
    BG.get_or_init(|| {
        let mut g = Svg::new();
        g.el("rect", &[("width", n(W)), ("height", n(H)), ("fill", s("#05070a"))]);
        g.el("ellipse", &[("cx", n(720.)), ("cy", n(520.)), ("rx", n(760.)), ("ry", n(480.)), ("fill", s("#16233a")), ("opacity", n(0.35)), ("filter", s("url(#glowBig)"))]);
        for fill in ["url(#walnut)", "url(#wgrain)", "url(#grain)"] {
            let mut a = vec![("x", n(14.)), ("y", n(12.)), ("width", n(1412.)), ("height", n(1016.)), ("rx", n(26.)), ("fill", s(fill))];
            if fill == "url(#walnut)" {
                a.push(("filter", s("url(#fdrop)")));
            }
            g.el("rect", &a);
        }
        g.el("rect", &[("x", n(54.)), ("y", n(22.)), ("width", n(1332.)), ("height", n(866.)), ("rx", n(14.)), ("fill", s("url(#brushed)")), ("stroke", s("#000"))]);
        g.el("rect", &[("x", n(54.)), ("y", n(22.)), ("width", n(1332.)), ("height", n(866.)), ("rx", n(14.)), ("fill", s("url(#brush)"))]);
        g.el("line", &[("x1", n(68.)), ("y1", n(23.)), ("x2", n(1372.)), ("y2", n(23.)), ("stroke", s("#fff")), ("stroke-opacity", n(0.1))]);
        for (sx, sy) in [(70., 38.), (1370., 38.), (70., 872.), (1370., 872.)] {
            g.el("circle", &[("cx", n(sx)), ("cy", n(sy)), ("r", n(5.)), ("fill", s("url(#jack)"))]);
            g.el("line", &[("x1", n(sx - 3.)), ("y1", n(sy)), ("x2", n(sx + 3.)), ("y2", n(sy)), ("stroke", s("#222")), ("stroke-width", n(1.4))]);
        }
        g.text(&[("x", n(92.)), ("y", n(66.)), ("class", s("brand"))], "FREYJA");
        g.text(&[("x", n(93.)), ("y", n(88.)), ("class", s("tagl"))], "POLYPHONIC SYNTHESIZER  ·  FJ-3");
        g.text(&[("x", n(392.)), ("y", n(64.)), ("class", s("symp"))], "SYMP");
        for (i, c) in OSC_C.iter().enumerate() {
            g.el("circle", &[("cx", n(396. + i as f32 * 9.)), ("cy", n(84.)), ("r", n(2.6)), ("fill", s(c)), ("filter", s("url(#glowS)"))]);
        }
        g.el("rect", &[("x", n(VX)), ("y", n(VY)), ("width", n(VW)), ("height", n(56.)), ("rx", n(3.)), ("fill", s("#121416"))]);
        g.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", s("url(#vfdglass)"))]);
        g.text(&[("x", n(1232.)), ("y", n(112.)), ("class", s("lbs"))], "GLIDE");
        g.text(&[("x", n(1316.)), ("y", n(112.)), ("class", s("lbs"))], "MASTER");
        for (i, c) in RB.iter().enumerate() {
            g.el("rect", &[("x", n(86.)), ("y", n(118. + i as f32 * 1.3)), ("width", n(1268.)), ("height", n(0.8)), ("fill", s(c)), ("opacity", n(0.75))]);
        }
        // keyboard deck housing, wheel wells and octave keys
        g.el("rect", &[("x", n(54.)), ("y", n(DECK_Y)), ("width", n(1332.)), ("height", n(118.)), ("rx", n(10.)), ("fill", s("#07090d")), ("stroke", s("#000"))]);
        for wx in [74., 128.] {
            g.el("rect", &[("x", n(wx)), ("y", n(DECK_Y + 10.)), ("width", n(40.)), ("height", n(98.)), ("rx", n(6.)), ("fill", s("#050608")), ("stroke", s("#2a2e35"))]);
            g.el("rect", &[("x", n(wx + 6.)), ("y", n(DECK_Y + 16.)), ("width", n(28.)), ("height", n(86.)), ("rx", n(5.)), ("fill", s("url(#wheel)"))]);
        }
        for (i, t) in ["−", "+"].into_iter().enumerate() {
            let (bx, by) = (182., DECK_Y + 16. + i as f32 * 46.);
            g.el("rect", &[("x", n(bx)), ("y", n(by)), ("width", n(34.)), ("height", n(34.)), ("rx", n(2.)), ("fill", s("url(#keyface)")), ("stroke", s("#0e0f10"))]);
            g.text(&[("x", n(bx + 17.)), ("y", n(by + 23.)), ("class", s("seg")), ("style", s("font-size:18px"))], t);
        }
        g.0
    })
}

/// The PLAY page's cards and glass wells (what doesn't move).
fn play_static() -> &'static str {
    static BG: OnceLock<String> = OnceLock::new();
    BG.get_or_init(|| {
        let mut g = Svg::new();
        for o in 0..3 {
            let (x, y) = (86. + o as f32 * 432., 136.);
            card(&mut g, x, y, 408., 312.);
            title(&mut g, x + 16., y + 28., &format!("OSC {}", o + 1), Some(OSC_C[o]));
            lens(&mut g, x + 14., y + 48., 380., 128.);
        }
        for f in 0..2 {
            let (x, y) = (86. + f as f32 * 432., 466.);
            card(&mut g, x, y, 408., 254.);
            title(&mut g, x + 16., y + 28., &format!("FILTER {}", f + 1), Some(FIL_C[f]));
            lens(&mut g, x + 14., y + 44., 230., 112.);
        }
        card(&mut g, 950., 466., 408., 254.);
        lens(&mut g, 950. + 228., 466. + 44., 166., 140.);
        card(&mut g, 86., 740., 296., 140.);
        title(&mut g, 102., 766., "LFO", Some(LFO_C));
        lens(&mut g, 100., 782., 182., 84.);
        card(&mut g, 400., 740., 528., 140.);
        g.text(&[("x", n(420.)), ("y", n(766.)), ("class", s("ttl"))], "MOD");
        card(&mut g, 946., 740., 412., 140.);
        g.text(&[("x", n(966.)), ("y", n(766.)), ("class", s("ttl"))], "FX");
        g.0
    })
}

// ------------------------------------------------------------------ dials and input

#[derive(Clone, Copy)]
enum Kind {
    Param,
    /// Oscillator octave + semitone as one ±48 st knob.
    Pitch(usize),
    /// An effect's amount knob that also switches the effect on and off.
    Fx(&'static str),
}

struct Dial {
    key: String,
    cx: f32,
    cy: f32,
    size: f32,
    color: &'static str,
    label: Option<String>,
    kind: Kind,
}

fn spec(key: &str) -> ParamSpec {
    odin::PARAM_SPECS[odin::param_index(key).expect("Freyja control map")]
}

impl Dial {
    fn new(key: impl Into<String>, cx: f32, cy: f32, size: f32, color: &'static str, label: Option<&str>) -> Self {
        Self { key: key.into(), cx, cy, size, color, label: label.map(str::to_owned), kind: Kind::Param }
    }
    fn t(&self, c: &Controls<'_>) -> f32 {
        match self.kind {
            Kind::Param => position(&spec(&self.key), c.value(&self.key)),
            Kind::Pitch(o) => {
                let k = |s: &str| format!("osc{}_{s}", o + 1);
                (c.value(&k("oct")) * 12. + c.value(&k("semi")) + 48.) / 96.
            }
            Kind::Fx(on) => {
                if c.value(on) > 0.5 {
                    position(&spec(&self.key), c.value(&self.key))
                } else {
                    0.
                }
            }
        }
    }
    fn bipolar(&self) -> bool {
        match self.kind {
            Kind::Pitch(_) => true,
            Kind::Fx(_) => false,
            Kind::Param => {
                let s = spec(&self.key);
                s.min == -s.max
            }
        }
    }
    fn commit(&self, c: &mut Controls<'_>, t: f32) {
        let t = t.clamp(0., 1.);
        match self.kind {
            Kind::Param => c.set(&self.key, reading(&spec(&self.key), t)),
            Kind::Pitch(o) => {
                let k = |s: &str| format!("osc{}_{s}", o + 1);
                let v = (t * 96. - 48.).round();
                let mut oc = (v / 12.).round();
                let mut se = v - oc * 12.;
                if oc.abs() > 4. {
                    oc = oc.signum() * 4.;
                    se = (v - oc * 12.).clamp(-12., 12.);
                }
                c.set(&k("oct"), oc);
                c.set(&k("semi"), se);
            }
            Kind::Fx(on) => {
                if t <= 0.001 {
                    c.set(on, 0.);
                } else {
                    c.set(on, 1.);
                    c.set(&self.key, reading(&spec(&self.key), t));
                }
            }
        }
    }
    fn reset(&self, c: &mut Controls<'_>) {
        match self.kind {
            Kind::Param => c.set(&self.key, spec(&self.key).default),
            Kind::Pitch(_) => self.commit(c, 0.5),
            Kind::Fx(on) => c.set(on, 0.),
        }
    }
    fn tip(&self, c: &Controls<'_>) -> String {
        let name = self.label.clone().unwrap_or_else(|| spec(&self.key).name.to_owned());
        match self.kind {
            Kind::Pitch(o) => {
                let k = |s: &str| format!("osc{}_{s}", o + 1);
                format!("{name}  {:+} st", c.value(&k("oct")) * 12. + c.value(&k("semi")))
            }
            Kind::Fx(on) if c.value(on) < 0.5 => format!("{name}  off"),
            _ => {
                let sp = spec(&self.key);
                format!("{name}  {:.3} {}", c.value(&self.key), sp.unit)
            }
        }
    }
    fn art(&self, svg: &mut Svg, c: &Controls<'_>, enabled: bool) {
        knob(svg, self.cx, self.cy, self.size, self.color, self.t(c), self.bipolar(), enabled, self.label.as_deref());
    }
}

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

/// The studio's knob gestures: drag up / right, Shift for fine, wheel steps, double-click resets.
fn drive_dial(ui: &mut Ui, f: Frame, c: &mut Controls<'_>, d: &Dial) {
    let ra = d.size / 2. * 1.22;
    let id = ui.make_persistent_id(("freyja-dial", &d.key));
    let resp = ui
        .interact(f.rect(d.cx - ra, d.cy - ra, ra * 2., ra * 2.), id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    if resp.drag_started() {
        let t = d.t(c);
        ui.data_mut(|m| m.insert_temp(id, t));
    }
    if resp.dragged() {
        let delta = resp.drag_delta() / f.scale;
        let fine = ui.input(|i| i.modifiers.shift);
        let mut acc = ui.data(|m| m.get_temp::<f32>(id)).unwrap_or_else(|| d.t(c));
        acc = (acc + (-delta.y + delta.x * 0.25) / if fine { 900. } else { 220. }).clamp(0., 1.);
        ui.data_mut(|m| m.insert_temp(id, acc));
        d.commit(c, acc);
    }
    if resp.double_clicked() {
        d.reset(c);
    }
    if resp.hovered() {
        let wheel = wheel_delta(ui);
        if wheel != 0. {
            d.commit(c, d.t(c) + wheel.signum() * 0.01);
        }
    }
    resp.on_hover_text(d.tip(c));
}

fn drive_fader(ui: &mut Ui, f: Frame, c: &mut Controls<'_>, key: &str, x: f32, y: f32, h: f32) {
    let id = ui.make_persistent_id(("freyja-fader", key));
    let resp = ui
        .interact(f.rect(x - 16., y - 8., 32., h + 16.), id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical);
    let sp = spec(key);
    if resp.drag_started() {
        let t = position(&sp, c.value(key));
        ui.data_mut(|m| m.insert_temp(id, t));
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let mut acc = ui.data(|m| m.get_temp::<f32>(id)).unwrap_or_else(|| position(&sp, c.value(key)));
        acc = (acc - resp.drag_delta().y / f.scale / if fine { h * 4. } else { h }).clamp(0., 1.);
        ui.data_mut(|m| m.insert_temp(id, acc));
        c.set(key, reading(&sp, acc));
    }
    if resp.double_clicked() {
        c.set(key, sp.default);
    }
    if resp.hovered() {
        let wheel = wheel_delta(ui);
        if wheel != 0. {
            c.set(key, reading(&sp, position(&sp, c.value(key)) + wheel.signum() * 0.02));
        }
    }
    resp.on_hover_text(format!("{}  {:.3} {}", sp.name, c.value(key), sp.unit));
}

fn click(ui: &mut Ui, f: Frame, key: impl std::hash::Hash + std::fmt::Debug, r: [f32; 4], tip: &str) -> egui::Response {
    let resp = ui
        .interact(f.rect(r[0], r[1], r[2], r[3]), ui.make_persistent_id(("freyja", key)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    }
}

fn menu(c: &mut Controls<'_>, resp: &egui::Response, key: &str, options: &[(i32, &str)]) {
    let val = c.value(key) as i32;
    egui::Popup::menu(resp).show(|ui| {
        for &(id, label) in options {
            if ui.selectable_label(id == val, label.to_uppercase()).clicked() {
                c.set(key, id as f32);
                ui.close();
            }
        }
    });
}

// ------------------------------------------------------------------ the oscillator, filter, env, lfo data

fn osc_dials(o: usize, c: &Controls<'_>) -> [Dial; 3] {
    let (x, y) = (86. + o as f32 * 432., 136.);
    let k = |s: &str| format!("osc{}_{s}", o + 1);
    let (shape, label) = osc_shape(c, o);
    let mut pitch = Dial::new(k("oct"), x + 72., y + 240., 80., OSC_C[o], Some("PITCH"));
    pitch.kind = Kind::Pitch(o);
    [pitch, Dial::new(k(shape), x + 204., y + 240., 80., OSC_C[o], Some(label)), Dial::new(k("vol"), x + 336., y + 240., 80., OSC_C[o], Some("LEVEL"))]
}

fn osc_shape(c: &Controls<'_>, o: usize) -> (&'static str, &'static str) {
    let k = |s: &str| format!("osc{}_{s}", o + 1);
    match c.value(&k("type")) as i32 {
        2 if c.value(&k("analog_wave")) as i32 == 1 => ("pulsewidth", "WIDTH"),
        2 => ("drift", "DRIFT"),
        3 => ("position", "POSITION"),
        4 => ("multi_position", "MORPH"),
        5 => ("vec_x", "VECTOR"),
        6 => ("arp_speed", "SPEED"),
        7 => ("fm", "FM"),
        8 => ("fm", "PM"),
        15 => ("lp", "TONE"),
        _ => ("fine", "FINE"),
    }
}

fn fil_dials(f: usize) -> [Dial; 4] {
    let (x, y) = (86. + f as f32 * 432., 466.);
    let k = |s: &str| format!("fil{}_{s}", f + 1);
    let c = FIL_C[f];
    [
        Dial::new(k("freq"), x + 326., y + 128., 128., c, Some("CUTOFF")),
        Dial::new(k("res"), x + 48., y + 200., 44., c, Some("RES")),
        Dial::new(k("saturation"), x + 128., y + 200., 44., c, Some("DRIVE")),
        Dial::new(k("env"), x + 208., y + 200., 44., c, Some("ENV")),
    ]
}

fn fx_dials() -> Vec<Dial> {
    FX.iter()
        .enumerate()
        .map(|(i, &(lab, on, amt, col))| {
            let mut d = Dial::new(amt, 946. + 52. + i as f32 * 77., 740. + 74., 52., col, Some(lab));
            d.kind = Kind::Fx(on);
            d
        })
        .collect()
}

fn header_dials() -> [Dial; 2] {
    [Dial::new("glide", 1232., 66., 40., "#22d3ee", None), Dial::new("master", 1316., 66., 52., "#e6eefb", None)]
}

/// The filter's magnitude response as the studio's `filterPts` (display only).
fn filter_curve(c: &Controls<'_>, f: usize) -> Vec<f32> {
    let k = |s: &str| format!("fil{}_{s}", f + 1);
    let model = c.value(&k("type")) as i32;
    let cutoff = c.value(&k("freq")).max(20.);
    let res = c.value(&k("res"));
    let q = 0.55 + res * res * 9.;
    (0..=200)
        .map(|i| {
            let t = i as f32 / 200.;
            let w = 20. * 1000f32.powf(t) / cutoff;
            let lp = 1. / ((1. - w * w).powi(2) + (w / q).powi(2)).sqrt();
            let hp = w * w * lp;
            let bp = w / q * lp;
            let band = |f: f32| 1. / (1. + ((w - f) / (f * 0.12)).powi(2)).sqrt();
            let m = match model {
                2 | 19 => lp * lp / (q * 0.6).max(1.),
                3 | 24 | 15 => lp,
                4 => bp * bp * q * 0.6,
                5 => bp,
                6 => hp * hp / (q * 0.6).max(1.),
                7 | 25 => hp,
                30 => 0.55 + 0.45 * (std::f32::consts::TAU * w).cos() * (0.4 + res * 0.6),
                35 => 0.25 + band(0.7) + 0.7 * band(1.9),
                40 => 0.7 + 0.3 * (t * 30.).cos(),
                _ => 1.,
            };
            ((20. * m.max(1e-4).log10() + 6.) / 30.).clamp(-1., 1.1) * 0.95
        })
        .collect()
}

/// The envelope's shape as the studio's `drawStatic` (log-warped times, a held sustain).
fn env_curve(c: &Controls<'_>, sel: usize) -> Vec<f32> {
    let k = |s: &str| c.value(&format!("env{}_{s}", sel + 1));
    let tw = |t: f32| 0.06 + 0.94 * (1. + t * 100.).log10() / 1001f32.log10();
    let (ta, td, s, tr) = (tw(k("attack")), tw(k("decay")), k("sustain"), tw(k("release")));
    let hold = 0.5;
    let tot = ta + td + hold + tr;
    let tail = s + (1. - s) * (-4f32).exp();
    (0..=160)
        .map(|i| {
            let t = i as f32 / 160. * tot;
            let v = if t < ta {
                (t / ta).powf(0.7)
            } else if t < ta + td {
                s + (1. - s) * (-4. * (t - ta) / td).exp()
            } else if t < ta + td + hold {
                tail
            } else {
                tail * (-5. * (t - ta - td - hold) / tr).exp()
            };
            (v * 2. - 1.) * 0.9
        })
        .collect()
}

/// One LFO cycle window as the studio's animate(): factory tables, pulses and S&H.
fn lfo_curve(c: &Controls<'_>, sel: usize, offset: f32) -> Vec<f32> {
    let wave = c.value(&format!("lfo{}_wave", sel + 1)).round().max(0.) as usize;
    let data = include_bytes!("../../../symp-freyja/data/lfo_tables.bin");
    let custom = match wave {
        3..=6 => Some(wave + 6),
        8..=16 => Some(wave - 8),
        _ => None,
    };
    (0..=160)
        .map(|i| {
            let phase = i as f32 / 80. + offset;
            let value = if wave == 7 {
                let v = ((i as f32 / 160. * 6. + offset * 6.).floor() * 91.7).sin() * 43758.5;
                (v - v.floor()) * 2. - 1.
            } else if let Some(index) = custom {
                let x = phase.rem_euclid(1.) * 512.;
                let read = |j: usize| {
                    let start = (512 * index + (j % 512)) * 4;
                    f32::from_le_bytes(data[start..start + 4].try_into().unwrap())
                };
                egui::lerp(read(x as usize)..=read(x as usize + 1), x.fract())
            } else {
                read_table(wave_table(match wave {
                    1 => 5,
                    2 => 6,
                    _ => 0,
                }), phase)
            };
            value * 0.855
        })
        .collect()
}

// ------------------------------------------------------------------ mod constellation

struct Wire {
    row: usize,
    d: usize,
    a: Pos2,
    z: Pos2,
    color: &'static str,
    amount: f32,
}
impl Wire {
    fn bezier(&self) -> [Pos2; 4] {
        let (x1, y1, x2, y2) = (self.a.x, self.a.y, self.z.x, self.z.y);
        let sag = y1.max(y2) + 22. + (x2 - x1).abs() * 0.08;
        [self.a, pos2(x1 + (x2 - x1) * 0.25, sag), pos2(x2 - (x2 - x1) * 0.25, sag), self.z]
    }
    fn d(&self) -> String {
        let [a, b, c, z] = self.bezier();
        format!("M{} {} C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, c.x, c.y, z.x, z.y)
    }
}

/// Routings in the order the studio draws them, with source and destination jack positions.
fn mod_layout(c: &Controls<'_>) -> (Vec<Wire>, Vec<(i32, Pos2)>, Vec<(i32, Pos2)>) {
    let (x, y, w) = (400., 740., 528.);
    let mut rows = vec![];
    for r in 0..9 {
        let src = c.value(&format!("source_row_{r}")) as i32;
        if src == 0 {
            continue;
        }
        for d in 1..=2usize {
            let dst = c.value(&format!("dest_{d}_row_{r}")) as i32;
            if dst != 0 {
                rows.push((r, d, src, dst, c.value(&format!("amount_{}_row_{r}", d - 1))));
            }
        }
    }
    let mut srcs: Vec<i32> = vec![];
    let mut dsts: Vec<i32> = vec![];
    for &(_, _, s, d, _) in &rows {
        if !srcs.contains(&s) {
            srcs.push(s);
        }
        if !dsts.contains(&d) {
            dsts.push(d);
        }
    }
    let place = |list: &[i32], x0: f32, x1: f32| -> Vec<(i32, Pos2)> {
        list.iter()
            .enumerate()
            .map(|(i, &code)| {
                let t = if list.len() == 1 { 0.5 } else { i as f32 / (list.len() - 1) as f32 };
                (code, pos2(x0 + (x1 - x0) * t, y + 62. + if i % 2 == 1 { 26. } else { 0. }))
            })
            .collect()
    };
    let sp = place(&srcs, x + 50., x + if dsts.is_empty() { w - 50. } else { 220. });
    let dp = place(&dsts, x + 290., x + w - 46.);
    let at = |set: &[(i32, Pos2)], code: i32| set.iter().find(|p| p.0 == code).map(|p| p.1).unwrap_or_default();
    let wires = rows
        .iter()
        .map(|&(row, d, src, dst, amount)| Wire { row, d, a: at(&sp, src), z: at(&dp, dst), color: RB[(row * 3 + d) % 8], amount })
        .collect();
    (wires, sp, dp)
}

fn cubic(p: [Pos2; 4], t: f32) -> Pos2 {
    let u = 1. - t;
    let v = p[0].to_vec2() * u * u * u + p[1].to_vec2() * 3. * u * u * t + p[2].to_vec2() * 3. * u * t * t + p[3].to_vec2() * t * t * t;
    v.to_pos2()
}

fn mod_layer(svg: &mut Svg, wires: &[Wire], sp: &[(i32, Pos2)], dp: &[(i32, Pos2)]) {
    if wires.is_empty() {
        for i in 0..6 {
            let (jx, jy) = (400. + 70. + i as f32 * 78., 740. + 84. + if i % 2 == 1 { 16. } else { -10. });
            svg.el("circle", &[("cx", n(jx)), ("cy", n(jy)), ("r", n(9.)), ("fill", s("url(#jack)")), ("stroke", s("#000")), ("opacity", n(0.45))]);
            svg.el("circle", &[("cx", n(jx)), ("cy", n(jy)), ("r", n(3.5)), ("fill", s("#05070a"))]);
        }
        return;
    }
    for w in wires {
        let d = w.d();
        let a = w.amount.abs();
        svg.el("path", &[("d", s(&d)), ("fill", s("none")), ("stroke", s("#000")), ("stroke-width", n(7.)), ("stroke-opacity", n(0.55)), ("filter", s("url(#cdrop)"))]);
        svg.el("path", &[("d", s(&d)), ("fill", s("none")), ("stroke", s(w.color)), ("stroke-width", n(3. + a * 2.5)), ("stroke-linecap", s("round")), ("opacity", n(0.45 + a * 0.55)), ("filter", s("url(#glowS)"))]);
        svg.el("path", &[("d", s(&d)), ("fill", s("none")), ("stroke", s("#fff")), ("stroke-width", n(1.)), ("stroke-opacity", n(0.35)), ("transform", s("translate(0 -1)"))]);
    }
    for (set, names) in [(sp, SOURCES), (dp, DESTINATIONS)] {
        for &(code, p) in set {
            svg.el("circle", &[("cx", n(p.x)), ("cy", n(p.y)), ("r", n(10.)), ("fill", s("url(#jack)")), ("stroke", s("#000"))]);
            svg.el("circle", &[("cx", n(p.x)), ("cy", n(p.y)), ("r", n(4.)), ("fill", s("#05070a"))]);
            let name = names.iter().find(|q| q.0 == code).map_or_else(|| code.to_string(), |q| q.1.to_owned());
            svg.text(&[("x", n(p.x)), ("y", n(p.y - 16.)), ("class", s("jl"))], &name);
        }
    }
}

// ------------------------------------------------------------------ keyboard deck

fn key_rects(octave: i32) -> Vec<(Rect, u8, bool)> {
    let ww = KW / 29.;
    let semis = [0, 2, 4, 5, 7, 9, 11];
    let mut keys = vec![];
    let mut blacks = vec![];
    for k in 0..29usize {
        let note = (36 + (octave + (k / 7) as i32) * 12 + semis[k % 7]).clamp(0, 126) as u8;
        let x = KX + k as f32 * ww;
        keys.push((Rect::from_min_size(pos2(x + 0.6, KY), vec2(ww - 1.2, KH)), note, false));
        if [0, 1, 3, 4, 5].contains(&(k % 7)) && k < 28 {
            blacks.push((Rect::from_min_size(pos2(KX + (k + 1) as f32 * ww - ww * 0.3, KY), vec2(ww * 0.6, KH * 0.62)), note + 1, true));
        }
    }
    keys.extend(blacks);
    keys
}

fn keyboard_layer(svg: &mut Svg, octave: i32, held: Option<u8>) {
    for (r, note, black) in key_rects(octave) {
        let down = held == Some(note);
        if down {
            svg.open("g", &[("transform", s("translate(0 2)"))]);
        }
        let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
        let led = RB[note as usize % 8];
        if black {
            svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(2.5)), ("fill", s("url(#black)")), ("stroke", s("#000"))]);
            svg.el("rect", &[("x", n(x + 2.)), ("y", n(y + 2.)), ("width", n(w - 4.)), ("height", n(h - 12.)), ("rx", n(2.)), ("fill", s("#fff")), ("opacity", n(0.06))]);
            if down {
                svg.el("rect", &[("x", n(x + 3.)), ("y", n(y + h - 7.)), ("width", n(w - 6.)), ("height", n(3.)), ("rx", n(1.5)), ("filter", s("url(#glowS)")), ("fill", s(led))]);
            }
        } else {
            svg.el("rect", &[("x", n(x)), ("y", n(y)), ("width", n(w)), ("height", n(h)), ("rx", n(3.)), ("fill", s("url(#white)")), ("stroke", s("#6b7080")), ("stroke-width", n(0.6))]);
            if down {
                svg.el("rect", &[("x", n(x + 4.4)), ("y", n(y + h - 14.)), ("width", n(w - 8.8)), ("height", n(4.)), ("rx", n(2.)), ("filter", s("url(#glowS)")), ("fill", s(led))]);
            }
        }
        if down {
            svg.close("g");
        }
    }
    svg.el("rect", &[("x", n(KX)), ("y", n(KY)), ("width", n(KW)), ("height", n(3.)), ("fill", s("#000")), ("opacity", n(0.6))]);
}

fn wheel_art(svg: &mut Svg, wx: f32, pos: f32, spring: bool) {
    let wy = DECK_Y + 10.;
    for k in 0..12 {
        let yy = wy + 9. + (k as f32 * 7.4 + pos * 40.) % 82.;
        svg.el("line", &[("x1", n(wx + 8.)), ("x2", n(wx + 32.)), ("y1", n(yy)), ("y2", n(yy)), ("stroke", s("#000")), ("stroke-opacity", n(0.5))]);
    }
    svg.el("rect", &[("x", n(wx + 6.)), ("y", n(wy + 6. + 86. * (1. - pos) - 2.5)), ("width", n(28.)), ("height", n(5.)), ("rx", n(2.)), ("fill", s(if spring { "#e6eefb" } else { "#e879f9" })), ("filter", s("url(#glowS)"))]);
}

// ------------------------------------------------------------------ the panel

/// Draws the whole panel: chrome, header, page markers and keyboard deck always, and the
/// PLAY page when `page` is 0. Returns the panel frame so other pages can lay out inside it.
pub(super) fn panel(c: &mut Controls<'_>, ui: &mut Ui, page: &mut usize, deck: &mut FreyjaDeck, rect: Rect, scale: f32) {
    let f = Frame { origin: rect.min, scale };
    let env_id = ui.make_persistent_id("freyja-env-sel");
    let lfo_id = ui.make_persistent_id("freyja-lfo-sel");
    let oct_id = ui.make_persistent_id("freyja-octave");
    let mut env_sel = ui.data(|d| d.get_temp::<usize>(env_id)).unwrap_or_default();
    let mut lfo_sel = ui.data(|d| d.get_temp::<usize>(lfo_id)).unwrap_or_default();
    let mut octave = ui.data(|d| d.get_temp::<i32>(oct_id)).unwrap_or_default();
    let preset_index = ui.data(|d| d.get_temp::<usize>(egui::Id::unique("freyja_preset_index")));

    // ---- input first, so this frame already shows the new values
    for d in header_dials() {
        drive_dial(ui, f, c, &d);
    }
    for (i, (zx, zw, tip)) in [(VX + 6., 76., "Previous patch"), (VX + 82., VW - 150., "Open the patch library"), (VX + VW - 68., 62., "Next patch")].into_iter().enumerate() {
        if click(ui, f, ("vfd", i), [zx, VY + 5., zw, 46.], tip).clicked() {
            match i {
                0 => deck.previous = true,
                1 => deck.browse = true,
                _ => deck.next = true,
            }
        }
    }
    for (i, (name, mode)) in [("POLY", 1.), ("LEGATO", 0.), ("RETRIG", 2.), ("ARP", -1.)].into_iter().enumerate() {
        let tip = if mode < 0. { "Arpeggiator".to_owned() } else { format!("{name} play mode") };
        if click(ui, f, ("mode", i), [930. + i as f32 * 70., 54., 62., 34.], &tip).clicked() {
            if mode < 0. {
                c.set("arp_on", if c.value("arp_on") > 0.5 { 0. } else { 1. });
            } else {
                c.set("legato", mode);
            }
        }
    }
    for (i, (name, target)) in PAGES.into_iter().enumerate() {
        if click(ui, f, ("page", i), [14., 170. + i as f32 * 112. - 50., 40., 100.], &format!("{name} page")).clicked() {
            *page = target;
        }
    }
    let current = PAGES.iter().position(|p| p.1 == *page).unwrap_or_default();
    for (d, cy) in [(-1isize, 400.), (1, 640.)] {
        let next = current as isize + d;
        if click(ui, f, ("arrow", d), [1388., cy - 60., 36., 120.], if d < 0 { "Previous page" } else { "Next page" }).clicked() && (0..7).contains(&next) {
            *page = PAGES[next as usize].1;
        }
    }
    // wheels: bend springs back, mod stays
    for (i, (wx, key)) in [(74., "pitchbend"), (128., "modwheel")].into_iter().enumerate() {
        let resp = ui
            .interact(f.rect(wx, DECK_Y + 10., 40., 98.), ui.make_persistent_id(("freyja-wheel", i)), Sense::drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        let spring = i == 0;
        let pos = if spring { (c.value(key) + 1.) / 2. } else { c.value(key) };
        if resp.dragged() {
            let p = (pos - resp.drag_delta().y / f.scale / 86.).clamp(0., 1.);
            c.set(key, if spring { p * 2. - 1. } else { p });
        }
        if resp.drag_stopped() && spring {
            c.set(key, 0.);
        }
    }
    deck.bend = c.value("pitchbend");
    deck.modulation = c.value("modwheel");
    for (i, d) in [-1, 1].into_iter().enumerate() {
        if click(ui, f, ("octave", i), [182., DECK_Y + 16. + i as f32 * 46., 34., 34.], if d < 0 { "Octave down" } else { "Octave up" }).clicked() {
            octave = (octave + d).clamp(-2, 2);
        }
    }
    let keys = ui.interact(f.rect(KX, KY, KW, KH), ui.make_persistent_id("studio-keys"), Sense::drag());
    deck.note = keys
        .interact_pointer_pos()
        .filter(|_| keys.is_pointer_button_down_on())
        .map(|p| f.panel(p))
        .and_then(|p| key_rects(octave).into_iter().rev().find(|(r, _, _)| r.contains(p)).map(|(_, n, _)| n));

    let play = *page == 0;
    let mut wires = vec![];
    let (mut sp, mut dp) = (vec![], vec![]);
    if play {
        play_input(ui, f, c, page, &mut env_sel, &mut lfo_sel);
        (wires, sp, dp) = mod_layout(c);
        mod_input(ui, f, c, page, &wires);
    }

    // ---- paint
    let scene = Scene::new(ui.painter_at(rect), "freyja", head(), rect.min, scale);
    scene.layer("chrome", Rect::from_min_size(Pos2::ZERO, vec2(W, H)), chrome());
    let time = ui.input(|i| i.time) as f32;
    let playing = deck.note.is_some();

    // VFD
    let mut g = Svg::new();
    let (idx, name, cat) = match preset_index.filter(|i| *i < moan_symp::FREYJA_FACTORY.len()) {
        Some(i) => {
            let (cat, name, _) = moan_symp::FREYJA_FACTORY[i];
            (format!("{:03}", i + 1), name.to_owned(), cat.to_uppercase())
        }
        None => ("USR".to_owned(), if deck.preset.is_empty() { "INIT".into() } else { deck.preset.clone() }, "USER PATCH".to_owned()),
    };
    let name = name.split(" [").next().unwrap_or_default().trim().to_uppercase();
    let name = if name.chars().count() > 14 { format!("{}…", name.chars().take(13).collect::<String>().trim_end()) } else { name };
    g.text(&[("x", n(VX + 22.)), ("y", n(VY + 36.)), ("class", s("vfd"))], &idx);
    g.text(&[("x", n(VX + 92.)), ("y", n(VY + 36.)), ("class", s("vfdn"))], &name);
    g.text(&[("x", n(VX + VW - 20.)), ("y", n(VY + 22.)), ("class", s("vfda"))], &cat);
    let total = moan_symp::FREYJA_FACTORY.len();
    let state = if playing { "PLAYING" } else { "READY" };
    let at = preset_index.filter(|i| *i < total).map_or("—".to_owned(), |i| (i + 1).to_string());
    g.text(&[("x", n(VX + VW - 20.)), ("y", n(VY + 41.)), ("class", s("vfda"))], &format!("{state}  ·  {at} / {total}"));
    g.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", s("url(#mesh)")), ("opacity", n(0.5))]);
    g.el("rect", &[("x", n(VX + 6.)), ("y", n(VY + 5.)), ("width", n(VW - 12.)), ("height", n(46.)), ("rx", n(2.)), ("fill", s("url(#vglare)"))]);
    scene.layer("vfd", Rect::from_min_size(pos2(VX, VY), vec2(VW, 56.)), &g.0);

    // play-mode keys, glide and master
    let mut g = Svg::new();
    for (i, (name, mode)) in [("POLY", 1.), ("LEGATO", 0.), ("RETRIG", 2.), ("ARP", -1.)].into_iter().enumerate() {
        let on = if mode < 0. { c.value("arp_on") > 0.5 } else { c.value("legato").round() == mode };
        led_key(&mut g, 930. + i as f32 * 70., 54., 62., 34., name, on, VFD_C);
    }
    for d in header_dials() {
        d.art(&mut g, c, true);
    }
    scene.layer("head", Rect::from_min_max(pos2(916., 36.), pos2(1364., 104.)), &g.0);

    // page markers and arrows
    let mut g = Svg::new();
    for (i, (name, target)) in PAGES.into_iter().enumerate() {
        let on = target == *page;
        let cy = 170. + i as f32 * 112.;
        let mut led = vec![("cx", n(34.)), ("cy", n(cy - 36.)), ("r", n(3.4)), ("fill", s(if on { VFD_C } else { "#1b0e07" }))];
        if on {
            led.push(("filter", s("url(#glowS)")));
        }
        g.el("circle", &led);
        g.text(
            &[("x", n(34.)), ("y", n(cy + 8.)), ("transform", format!("rotate(-90 34 {})", cy + 8.).into()), ("class", s("pg")), ("fill", s(if on { "#f6dcc0" } else { "#c49a72" })), ("opacity", n(if on { 1. } else { 0.55 }))],
            name,
        );
    }
    scene.layer("nav", Rect::from_min_max(pos2(14., 110.), pos2(54., 900.)), &g.0);
    let mut g = Svg::new();
    for (d, cy) in [(-1isize, 400.), (1, 640.)] {
        let live = (0..7).contains(&(current as isize + d));
        g.open("g", &[("opacity", n(if live { 1. } else { 0.25 }))]);
        g.el("path", &[("d", s(if d < 0 { "M0 10 L9 0 L18 10" } else { "M0 0 L9 10 L18 0" })), ("transform", format!("translate(1397 {})", cy - 5.).into()), ("fill", s("none")), ("stroke", s("#e9c9a0")), ("stroke-width", n(2.4)), ("stroke-linecap", s("round")), ("stroke-linejoin", s("round")), ("opacity", n(0.75))]);
        g.close("g");
    }
    scene.layer("arrows", Rect::from_min_max(pos2(1388., 380.), pos2(1424., 660.)), &g.0);

    // deck: wheels, octave LEDs, keyboard
    let mut g = Svg::new();
    wheel_art(&mut g, 74., (c.value("pitchbend") + 1.) / 2., true);
    wheel_art(&mut g, 128., c.value("modwheel"), false);
    for i in 0..5 {
        let on = i == octave + 2;
        let mut a = vec![("cx", n(228.)), ("cy", n(DECK_Y + 22. + i as f32 * 19.)), ("r", n(3.)), ("fill", s(if on { VFD_C } else { "#1a1f29" }))];
        if on {
            a.push(("filter", s("url(#glowS)")));
        }
        g.el("circle", &a);
    }
    scene.layer("wheels", Rect::from_min_max(pos2(70., DECK_Y + 6.), pos2(240., DECK_Y + 112.)), &g.0);
    let mut g = Svg::new();
    keyboard_layer(&mut g, octave, deck.note);
    scene.layer("keys", Rect::from_min_max(pos2(KX - 2., KY - 2.), pos2(KX + KW + 2., KY + KH + 8.)), &g.0);

    if play {
        scene.layer("play", Rect::from_min_max(pos2(54., 126.), pos2(1386., 888.)), play_static());
        // oscillators
        for o in 0..3 {
            let (x, y) = (86. + o as f32 * 432., 136.);
            let k = |s: &str| format!("osc{}_{s}", o + 1);
            let model = c.value(&k("type")) as i32;
            let mut g = Svg::new();
            let tname = OSC_NAMES.iter().find(|m| m.0 == model).map_or("OFF", |m| m.1);
            type_text(&mut g, x + 96., y + 28., &tname, false);
            if model == 2 {
                let icons = ["M3 16 L15 4 L15 16 L27 4", "M3 16 V5 H15 V16 H27 V5", "M3 16 L9 4 L21 16 L27 4", "M3 10 C7 0 11 0 15 10 C19 20 23 20 27 10"];
                let wave = c.value(&k("analog_wave")) as usize;
                for (i, d) in icons.into_iter().enumerate() {
                    let (bx, by) = (x + 408. - 170. + i as f32 * 40., y + 12.);
                    let on = wave == i;
                    let mut a = vec![("x", n(bx)), ("y", n(by)), ("width", n(34.)), ("height", n(24.)), ("rx", n(12.)), ("fill", s("#0b0f16")), ("stroke", s(if on { OSC_C[o] } else { "#262e3b" }))];
                    if on {
                        a.push(("filter", s("url(#glowS)")));
                    }
                    g.el("rect", &a);
                    g.el("path", &[("d", s(d)), ("transform", format!("translate({} {})", bx + 2., by + 2.).into()), ("fill", s("none")), ("stroke", s(if on { OSC_C[o] } else { "#8fa0bb" })), ("stroke-width", n(1.6)), ("stroke-linejoin", s("round"))]);
                }
            } else if (3..=8).contains(&model) {
                let label = match model {
                    3 | 4 => {
                        let row = wavetables::WT_2D[(c.value(&k("wavetable")).round() as usize).clamp(1, 35) - 1];
                        wave_name(row[0] as usize).replace('_', " ").trim_end_matches(|ch: char| ch.is_ascii_digit()).trim().to_owned()
                    }
                    6 => format!("CHIP {}", c.value(&k("chipwave")).round()),
                    5 => "VECTOR".into(),
                    _ => format!("{} : {}", c.value(&k("carrier_ratio")), c.value(&k("modulator_ratio"))),
                };
                let label: String = label.to_uppercase().chars().take(14).collect();
                g.text(&[("x", n(x + 408. - 86.)), ("y", n(y + 28.)), ("class", s("typ")), ("text-anchor", s("middle"))], &label);
                for (bx, d) in [(x + 408. - 172., "M8 4 L2 10 L8 16"), (x + 408. - 22., "M2 4 L8 10 L2 16")] {
                    g.el("path", &[("d", s(d)), ("transform", format!("translate({bx} {})", y + 13.).into()), ("fill", s("none")), ("stroke", s("#c7d0de")), ("stroke-width", n(2.)), ("stroke-linecap", s("round"))]);
                }
            }
            let live = playing || model == 15;
            let offset = if live { (time * 30.).floor() / 30. * 0.245 * (o + 1) as f32 } else { 0. };
            let samples = osc_samples(c, o, model, offset);
            let bright = if model == 1 { 0.25 } else if c.value(&k("vol")) <= -59.9 { 0.3 } else if playing { 0.9 } else { 0.8 };
            laser(&mut g, &format!("o{o}"), x + 14., y + 48., 380., 128., &samples, 64., bright);
            for d in osc_dials(o, c) {
                d.art(&mut g, c, model != 1);
            }
            scene.layer(&format!("osc{o}"), Rect::from_min_max(pos2(x - 6., y + 6.), pos2(x + 414., y + 318.)), &g.0);
        }
        // filters
        for fi in 0..2 {
            let (x, y) = (86. + fi as f32 * 432., 466.);
            let model = c.value(&format!("fil{}_type", fi + 1)) as i32;
            let mut g = Svg::new();
            let tname = FIL_NAMES.iter().find(|m| m.0 == model).map_or("—", |m| m.1);
            type_text(&mut g, x + 182., y + 28., &tname, true);
            laser(&mut g, &format!("f{fi}"), x + 14., y + 44., 230., 112., &filter_curve(c, fi), 112. * 0.62, if model == 1 { 0.35 } else { 1. });
            for d in fil_dials(fi) {
                d.art(&mut g, c, model != 1);
            }
            scene.layer(&format!("fil{fi}"), Rect::from_min_max(pos2(x - 6., y + 6.), pos2(x + 414., y + 260.)), &g.0);
        }
        // envelope
        let (x, y) = (950., 466.);
        let mut g = Svg::new();
        title(&mut g, x + 16., y + 28., ENV_NAMES[env_sel], Some(AMP_C));
        for (i, (id, lab)) in [("attack", "A"), ("decay", "D"), ("sustain", "S"), ("release", "R")].into_iter().enumerate() {
            let key = format!("env{}_{id}", env_sel + 1);
            fader(&mut g, x + 44. + i as f32 * 44., y + 50., 140., AMP_C, position(&spec(&key), c.value(&key)), lab);
        }
        laser(&mut g, "env", x + 228., y + 44., 166., 140., &env_curve(c, env_sel), 70., 1.);
        for (i, t) in ["1", "2", "3", "G"].into_iter().enumerate() {
            tab(&mut g, x + 236. + i as f32 * 40., y + 204., 32., 28., t, env_sel == i, AMP_C);
        }
        scene.layer("env", Rect::from_min_max(pos2(x + 4., y + 8.), pos2(x + 404., y + 250.)), &g.0);
        // LFO (always moving, as in the studio)
        let mut g = Svg::new();
        for (i, t) in ["1", "2", "3", "G"].into_iter().enumerate() {
            tab(&mut g, 86. + 70. + i as f32 * 34., 750., 28., 22., t, lfo_sel == i, LFO_C);
        }
        let rate = c.value(&format!("lfo{}_freq", lfo_sel + 1));
        let frame_t = (time * 30.).floor() / 30.;
        laser(&mut g, "lfo", 100., 782., 182., 84., &lfo_curve(c, lfo_sel, frame_t * rate.min(4.) * 0.5), 42., 1.);
        Dial::new(format!("lfo{}_freq", lfo_sel + 1), 86. + 248., 740. + 84., 58., LFO_C, Some("RATE")).art(&mut g, c, true);
        scene.layer("lfo", Rect::from_min_max(pos2(92., 746.), pos2(378., 886.)), &g.0);
        // mod constellation
        let mut g = Svg::new();
        mod_layer(&mut g, &wires, &sp, &dp);
        scene.layer("mod", Rect::from_min_max(pos2(404., 770.), pos2(924., 878.)), &g.0);
        // effects
        let mut g = Svg::new();
        for (i, d) in fx_dials().into_iter().enumerate() {
            let (_, on, _, col) = FX[i];
            let lit = c.value(on) > 0.5;
            let mut a = vec![("cx", n(d.cx + 30.)), ("cy", n(d.cy - 32.)), ("r", n(3.)), ("fill", s(if lit { col } else { "#1a1f29" }))];
            if lit {
                a.push(("filter", s("url(#glowS)")));
            }
            g.el("circle", &a);
            d.art(&mut g, c, true);
        }
        scene.layer("fx", Rect::from_min_max(pos2(950., 770.), pos2(1354., 878.)), &g.0);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }

    ui.data_mut(|d| {
        d.insert_temp(env_id, env_sel);
        d.insert_temp(lfo_id, lfo_sel);
        d.insert_temp(oct_id, octave);
    });
}

fn play_input(ui: &mut Ui, f: Frame, c: &mut Controls<'_>, page: &mut usize, env_sel: &mut usize, lfo_sel: &mut usize) {
    // card titles open their detail pages
    for (i, (r, target)) in [
        ([96., 146., 76., 26.], 1),
        ([528., 146., 76., 26.], 1),
        ([960., 146., 76., 26.], 1),
        ([96., 476., 104., 26.], 2),
        ([528., 476., 104., 26.], 2),
        ([960., 476., 140., 26.], 3),
        ([96., 748., 52., 26.], 3),
        ([412., 748., 60., 26.], 4),
        ([958., 748., 40., 26.], 6),
    ]
    .into_iter()
    .enumerate()
    {
        if click(ui, f, ("title", i), r, "Open detail page").clicked() {
            *page = target;
        }
    }
    for o in 0..3 {
        let (x, y) = (86. + o as f32 * 432., 136.);
        let k = |s: &str| format!("osc{}_{s}", o + 1);
        let resp = click(ui, f, ("osc-type", o), [x + 90., y + 12., 120., 24.], &format!("Oscillator {} type", o + 1));
        menu(c, &resp, &k("type"), &OSC_NAMES);
        let model = c.value(&k("type")) as i32;
        if model == 2 {
            for (i, name) in ["Saw", "Pulse", "Triangle", "Sine"].into_iter().enumerate() {
                if click(ui, f, ("wave", o, i), [x + 408. - 170. + i as f32 * 40., y + 12., 34., 24.], name).clicked() {
                    c.set(&k("analog_wave"), i as f32);
                }
            }
        } else if (3..=8).contains(&model) {
            for (dir, bx) in [(-1i32, x + 408. - 172.), (1, x + 408. - 22.)] {
                if click(ui, f, ("step", o, dir), [bx - 6., y + 10., 24., 26.], if dir < 0 { "Previous wave" } else { "Next wave" }).clicked() {
                    step_wave(c, o, dir);
                }
            }
        }
        // dragging across the lens scrubs the shape
        let (shape, label) = osc_shape(c, o);
        let key = k(shape);
        let sp = spec(&key);
        let lens = ui
            .interact(f.rect(x + 14., y + 48., 380., 128.), ui.make_persistent_id(("freyja-scrub", o)), Sense::drag())
            .on_hover_cursor(CursorIcon::Grab);
        if lens.dragged() {
            let d = lens.drag_delta() / f.scale;
            c.set(&key, reading(&sp, (position(&sp, c.value(&key)) - d.y / 300. + d.x / 600.).clamp(0., 1.)));
        }
        lens.on_hover_text(format!("Drag to adjust {label}"));
        for d in osc_dials(o, c) {
            drive_dial(ui, f, c, &d);
        }
    }
    for fi in 0..2 {
        let (x, y) = (86. + fi as f32 * 432., 466.);
        let resp = click(ui, f, ("fil-type", fi), [x + 120., y + 12., 124., 24.], &format!("Filter {} type", fi + 1));
        menu(c, &resp, &format!("fil{}_type", fi + 1), &FIL_NAMES);
        for d in fil_dials(fi) {
            drive_dial(ui, f, c, &d);
        }
    }
    for (i, id) in ["attack", "decay", "sustain", "release"].into_iter().enumerate() {
        drive_fader(ui, f, c, &format!("env{}_{id}", *env_sel + 1), 950. + 44. + i as f32 * 44., 516., 140.);
    }
    for i in 0..4 {
        if click(ui, f, ("env-tab", i), [950. + 236. + i as f32 * 40., 670., 32., 28.], ENV_NAMES[i]).clicked() {
            *env_sel = i;
        }
        if click(ui, f, ("lfo-tab", i), [156. + i as f32 * 34., 750., 28., 22.], if i < 3 { "LFO" } else { "Global LFO" }).clicked() {
            *lfo_sel = i;
        }
    }
    if click(ui, f, "lfo-wave", [100., 782., 182., 84.], "Next LFO wave (Shift: previous)").clicked() {
        let key = format!("lfo{}_wave", *lfo_sel + 1);
        let back = ui.input(|i| i.modifiers.shift);
        c.set(&key, ((c.value(&key).round() as i32 + if back { -1 } else { 1 } + 23) % 23) as f32);
    }
    drive_dial(ui, f, c, &Dial::new(format!("lfo{}_freq", *lfo_sel + 1), 334., 824., 58., LFO_C, Some("RATE")));
    for d in fx_dials() {
        drive_dial(ui, f, c, &d);
    }
}

fn step_wave(c: &mut Controls<'_>, o: usize, dir: i32) {
    let k = |s: &str| format!("osc{}_{s}", o + 1);
    let cycle = |list: &[i32], cur: i32| {
        let i = list.iter().position(|v| *v == cur).unwrap_or(0) as i32;
        list[((i + dir).rem_euclid(list.len() as i32)) as usize] as f32
    };
    match c.value(&k("type")) as i32 {
        3 | 4 => c.set(&k("wavetable"), ((c.value(&k("wavetable")).round() as i32 - 1 + dir + 35) % 35 + 1) as f32),
        6 => c.set(&k("chipwave"), ((c.value(&k("chipwave")).round() as i32 - 1 + dir + 12) % 12 + 1) as f32),
        7 | 8 => {
            let v = cycle(&[1, 101, 102, 103, 104], c.value(&k("carrier_wave")) as i32);
            c.set(&k("carrier_wave"), v);
        }
        5 => {
            let v = cycle(&[101, 102, 103, 104], c.value(&k("vec_a")) as i32);
            c.set(&k("vec_a"), v);
        }
        _ => {}
    }
}

/// Cables: drag one up or down to set its amount, double-click to unplug, click the card to open MOD.
fn mod_input(ui: &mut Ui, f: Frame, c: &mut Controls<'_>, page: &mut usize, wires: &[Wire]) {
    let hit = ui.interact(f.rect(406., 775., 516., 102.), ui.make_persistent_id("freyja-wires"), Sense::click_and_drag());
    let drag_id = hit.id.with("route");
    let hover = hit.hover_pos().map(|p| f.panel(p)).and_then(|m| {
        let mut best = (8., None);
        for w in wires {
            let b = w.bezier();
            for i in 0..=64 {
                let dist = cubic(b, i as f32 / 64.).distance(m);
                if dist < best.0 {
                    best = (dist, Some((w.row, w.d)));
                }
            }
        }
        best.1
    });
    if hit.drag_started() {
        ui.data_mut(|d| d.insert_temp(drag_id, hover));
    }
    let selected = if hit.dragged() { ui.data(|d| d.get_temp::<Option<(usize, usize)>>(drag_id)).flatten() } else { hover };
    if let Some((row, d)) = selected {
        let k = format!("amount_{}_row_{row}", d - 1);
        if hit.double_clicked() {
            c.set(&format!("dest_{d}_row_{row}"), 0.);
        }
        if hit.dragged() {
            let v = (c.value(&k) - hit.drag_delta().y / f.scale / 160.).clamp(-1., 1.);
            c.set(&k, v);
        }
        let name = |set: &[(i32, &str)], code: i32| set.iter().find(|q| q.0 == code).map_or_else(|| code.to_string(), |q| q.1.to_owned());
        let src = name(SOURCES, c.value(&format!("source_row_{row}")) as i32);
        let dst = name(DESTINATIONS, c.value(&format!("dest_{d}_row_{row}")) as i32);
        hit.on_hover_cursor(CursorIcon::ResizeVertical)
            .on_hover_text(format!("{src} → {dst}  {:+.0}%", c.value(&k) * 100.));
    } else if hit.clicked() {
        *page = 4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_layers_parse() {
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(W, H));
        for body in [chrome(), play_static()] {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 1040">{}{body}</svg>"#, head());
            assert!(usvg::Tree::from_str(&svg, crate::symp_faceplates::svg_layers::svg_options()).is_ok());
        }
        let mut g = Svg::new();
        knob(&mut g, 100., 100., 80., RB[0], 0.7, true, true, Some("PITCH"));
        laser(&mut g, "t", 10., 10., 200., 100., &[0., 0.5, -0.5, 0.], 50., 1.);
        type_text(&mut g, 10., 10., "ANALOG", false);
        assert!(crate::symp_faceplates::svg_layers::rasterise(head(), bounds, &g.0, [144, 104]).is_some());
    }
}
