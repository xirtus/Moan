//! Port of symp/docs/monolith/index.html. The narrow deck pages the nine modules
//! while preserving the keyboard, sequencer and jack selection between pages.
use super::{
    freyja::{keyboard, Surface},
    *,
};
use Color32 as C;
const fn rgb(h: u32) -> C {
    C::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
const SKY: C = rgb(0x8fd8e8);
const BLACK: C = rgb(0x14161a);
const WHITE: C = rgb(0xeeebe2);
const GREEN: C = rgb(0x74d680);
const AMBER: C = rgb(0xffba26);
const PANELS: [(&str, u32, u32, f32); 9] = [
    ("ARP / SEQ", 0xf2f285, 0xe4e46c, 108.),
    ("MODULATION", 0x1a1d23, 0x111317, 112.),
    ("UTILITIES 1", 0x1a1d23, 0x111317, 86.),
    ("OSCILLATORS 1 – 4", 0x9ce0ef, 0x80cde0, 285.),
    ("MIXER CP3", 0x1a1d23, 0x111317, 118.),
    ("DUAL STEREO FILTERS", 0x83e08e, 0x65c972, 185.),
    ("ENVELOPE GENERATORS", 0x1a1d23, 0x111317, 168.),
    ("STEREO BBD DELAY", 0xd1a9f7, 0xb988ea, 146.),
    ("OUTPUT", 0x1a1d23, 0x111317, 116.),
];
const COLORS: [C; 8] = [
    rgb(0xe84545),
    rgb(0xf5a623),
    rgb(0x20c997),
    rgb(0x339af0),
    rgb(0xcc5de8),
    rgb(0xff6b6b),
    rgb(0xfcc419),
    rgb(0x51cf66),
];
// Positive sockets are PatchSrc. Negative sockets are PatchDst. Native DSP has
// no Rate/Decay CV inputs, so their places expose additional native outputs.
const JACKS: [&[i8]; 9] = [
    &[10, 11],
    &[5, 14],
    &[6, 12],
    &[1, 2, -1, -2, -5, -6],
    &[9, -10],
    &[-7, -8, -9],
    &[7, 8, 13],
    &[-11, -13],
    &[-14, -15],
];
const SRC: [&str; 16] = [
    "Off", "OSC 1", "OSC 2", "OSC 3", "OSC 4", "LFO", "S&H", "ENV 1", "ENV 2", "NOISE", "PTCH",
    "VEL", "KBD", "VEL IN", "WHEEL", "VCF 1",
];
const DST: [&str; 16] = [
    "Off", "O1 PT", "O2 PT", "O3 PT", "O4 PT", "O2 FM", "PWM", "CUT 1", "CUT 2", "RES", "DRIVE",
    "TIME", "FBK", "SPRG", "VCA", "PAN",
];

struct Patch<'a> {
    s: &'a [ParamSpec],
    v: &'a mut [f32],
    changed: bool,
}
impl Patch<'_> {
    fn set(&mut self, i: usize, v: f32) {
        let v = self.s[i].clamp(v);
        self.changed |= self.v[i] != v;
        self.v[i] = v;
    }
    fn clear(&mut self, k: usize) {
        for i in k..k + 3 {
            self.set(i, 0.);
        }
    }
    fn connect(&mut self, src: i8, dst: i8) {
        let slots = (32..56).step_by(3);
        if let Some(k) = slots
            .clone()
            .find(|&k| self.v[k] == src as f32 && self.v[k + 1] == -dst as f32)
        {
            self.clear(k);
        } else if let Some(k) = slots
            .into_iter()
            .find(|&k| self.v[k] == 0. || self.v[k + 1] == 0.)
        {
            self.set(k, src as f32);
            self.set(k + 1, -dst as f32);
            self.set(k + 2, 0.5);
        }
    }
}
fn pad(ui: &mut Ui, r: Rect, label: &str, on: bool, color: C) -> egui::Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    crate::studio_kit::lit_key_at(ui, r, id, label, on, color)
}
fn choices(
    b: Surface,
    ui: &mut Ui,
    c: &mut Patch,
    i: usize,
    x: f32,
    y: f32,
    w: f32,
    labels: &[&str],
) {
    let cell = w / labels.len() as f32;
    for (j, label) in labels.iter().enumerate() {
        let v = c.s[i].min + j as f32;
        if pad(
            ui,
            b.rect(x + j as f32 * cell, y, cell - 1., 23.),
            label,
            c.v[i] == v,
            SKY,
        )
        .clicked()
        {
            c.set(i, v);
        }
    }
}
fn dial(
    b: Surface,
    ui: &mut Ui,
    c: &mut Patch,
    i: usize,
    x: f32,
    y: f32,
    d: f32,
    label: &str,
    ink: C,
    accent: C,
) {
    let s = &c.s[i];
    let center = b.p(x, y);
    let r = d * b.scale / 48.;
    let log = matches!(i, 15 | 21..=24 | 25 | 29 | 85 | 86 | 89 | 94);
    let norm = |v: f32| {
        if log {
            (v / s.min).ln() / (s.max / s.min).ln()
        } else {
            (v - s.min) / (s.max - s.min)
        }
    };
    let a = ui.interact(
        b.rect(x - d / 2., y - d / 2., d, d + 18.),
        ui.make_persistent_id(("m4", i)),
        Sense::click_and_drag(),
    );
    let mut n = norm(c.v[i]).clamp(0., 1.);
    if a.dragged() {
        n = (n - a.drag_delta().y
            * if ui.input(|i| i.modifiers.shift) {
                0.0008
            } else {
                0.006
            })
        .clamp(0., 1.);
        c.set(
            i,
            if log {
                s.min * (s.max / s.min).powf(n)
            } else {
                s.min + (s.max - s.min) * n
            },
        );
    }
    if a.double_clicked() {
        c.set(i, s.default);
        n = norm(s.default);
    }
    a.on_hover_text(format!(
        "{}  {:.3}{}\nDrag vertically · Shift for fine adjustment · Double-click to reset",
        s.name, c.v[i], s.unit
    ));
    let p = ui.painter();
    let pt = |v: f32, k: f32| center + egui::Vec2::angled((v * 1.5 - 1.25) * PI) * (k * r);
    for (from, to, col) in [
        (0., 1., ink.gamma_multiply(0.28)),
        (if s.min < 0. { 0.5 } else { 0. }, n, accent),
    ] {
        p.add(Shape::line(
            (0..=32)
                .map(|j| pt(from + (to - from) * j as f32 / 32., 20.5))
                .collect(),
            Stroke::new(2.6 * r, col),
        ));
    }
    p.circle(
        center,
        16.5 * r,
        rgb(0x0c0e12),
        Stroke::new(r, rgb(0x3d4454)),
    );
    for j in (0..=12).rev() {
        let t = j as f32 / 12.;
        p.circle_filled(
            center - vec2(3.8, 4.8) * r * (1. - t),
            13.8 * r * t,
            rgb(0x4e5462).lerp_to_gamma(rgb(0x0d0f14), t.sqrt()),
        );
    }
    p.line_segment([center, pt(n, 13.)], Stroke::new(2.4 * r, WHITE));
    b.label(ui, x, y + d / 2. + 3., label, 10., ink);
    let v = c.v[i];
    let txt = if v.abs() >= 1000. {
        format!("{:.1}k", v / 1000.)
    } else if v.abs() >= 10. {
        format!("{v:.0}")
    } else if s.unit == "s" && v < 0.1 {
        format!("{:.0}ms", v * 1000.)
    } else {
        format!("{v:.2}")
    };
    b.label(ui, x, y + d / 2. + 15., &txt, 10., ink);
}

fn module(
    b: Surface,
    ui: &mut Ui,
    c: &mut Patch,
    j: usize,
    selected: &mut i8,
    points: &mut [Option<Pos2>; 31],
) {
    let (title, top, bot, w) = PANELS[j];
    let x = w / 2.;
    let ink = if top == 0x1a1d23 { WHITE } else { BLACK };
    paint_vgrad(ui, b.rect(0., 0., w - 1., 382.), rgb(top), rgb(bot));
    for (ii, &jack) in JACKS[j].iter().enumerate() {
        let x = w * (ii as f32 + 0.5) / JACKS[j].len() as f32;
        let point = b.p(x, 31.);
        points[(15 + jack) as usize] = Some(point);
        let a = ui.interact(
            b.rect(x - 16., 4., 32., 42.),
            ui.make_persistent_id(("jack", jack)),
            Sense::click_and_drag(),
        );
        let name = if jack > 0 {
            SRC[jack as usize]
        } else {
            DST[(-jack) as usize]
        };
        b.label(ui, x, 9., name, 9., ink);
        if a.secondary_clicked() {
            for k in (32..56).step_by(3) {
                if c.v[k] == jack as f32 || c.v[k + 1] == -jack as f32 {
                    c.clear(k)
                }
            }
        }
        if a.clicked()
            || a.drag_started_by(egui::PointerButton::Primary)
            || (a.contains_pointer()
                && ui.input(|i| i.pointer.primary_released())
                && *selected * jack < 0)
        {
            if *selected * jack < 0 {
                c.connect((*selected).max(jack), (*selected).min(jack));
                *selected = 0;
            } else if a.clicked() && *selected == jack {
                *selected = 0
            } else {
                *selected = jack;
            }
        }
        a.on_hover_text(format!(
            "{name} {} · Click two jacks to patch · Right-click to unplug",
            if jack > 0 { "out" } else { "in" }
        ));
        for (r, col) in [
            (
                11.,
                if *selected == jack {
                    AMBER
                } else {
                    rgb(0x343842)
                },
            ),
            (9., rgb(0xc0c2c5)),
            (7., rgb(0x545764)),
            (5., C::BLACK),
        ] {
            ui.painter().circle_filled(point, r * b.scale, col);
        }
    }
    b.label(ui, x, 59., title, 11., ink);
    let accent = if ink == WHITE { SKY } else { BLACK };
    macro_rules! k {
        ($i:expr,$x:expr,$y:expr,$d:expr,$s:expr) => {
            dial(b, ui, c, $i, $x, $y, $d, $s, ink, accent)
        };
    }
    match j {
        0 => {
            k!(28, x, 106., 46., "RATE BPM");
            k!(93, x, 184., 42., "PITCH AMT");
            k!(94, x, 257., 42., "DFAM PUNCH");
            if pad(
                ui,
                b.rect(10., 320., w - 20., 35.),
                "SEQ RUN",
                c.v[27] > 0.,
                GREEN,
            )
            .clicked()
            {
                c.set(27, 1. - c.v[27])
            }
        }
        1 => {
            k!(25, x, 95., 38., "RATE");
            choices(b, ui, c, 81, 4., 138., w - 8., &["Tri", "Saw", "Sq", "S&H"]);
            k!(82, x, 186., 34., "PITCH AMT");
            k!(26, x, 251., 34., "CUTOFF AMT");
            k!(83, x, 315., 34., "PWM AMT");
        }
        2 => {
            k!(1, x, 119., 44., "GLIDE");
            k!(3, x, 207., 44., "PWM WIDTH");
            k!(2, x, 295., 44., "FM DEPTH");
        }
        3 => {
            for i in 0..4 {
                let x = w / 4. * (i as f32 + 0.5);
                b.label(ui, x, 86., &format!("OSC {}", i + 1), 12., ink);
                k!(if i == 0 { 80 } else { 7 + i }, x, 121., 40., "FREQ");
                for (k, name) in ["TRI", "SAW", "SQR", "PULSE"].iter().enumerate() {
                    if pad(
                        ui,
                        b.rect(x - 28., 170. + k as f32 * 24., 56., 22.),
                        name,
                        c.v[72 + i] == k as f32,
                        SKY,
                    )
                    .clicked()
                    {
                        c.set(72 + i, k as f32)
                    }
                }
                for (k, name) in ["16'", "8'", "4'", "2'"].iter().enumerate() {
                    if pad(
                        ui,
                        b.rect(
                            x - 28. + (k % 2) as f32 * 29.,
                            270. + (k / 2) as f32 * 25.,
                            27.,
                            23.,
                        ),
                        name,
                        c.v[76 + i] == k as f32 - 2.,
                        SKY,
                    )
                    .clicked()
                    {
                        c.set(76 + i, k as f32 - 2.)
                    }
                }
            }
            if pad(
                ui,
                b.rect(10., 332., w - 20., 32.),
                "SYNC ENABLE (1 → 2)",
                c.v[11] > 0.,
                AMBER,
            )
            .clicked()
            {
                c.set(11, 1. - c.v[11])
            }
        }
        4 => {
            for (i, l) in ["OSC 1", "OSC 2", "OSC 3", "OSC 4", "NOISE", "DRIVE"]
                .iter()
                .enumerate()
            {
                k!(
                    [4, 5, 6, 7, 12, 13][i],
                    w * (0.25 + 0.5 * (i % 2) as f32),
                    103. + (i / 2) as f32 * 75.,
                    40.,
                    l
                );
            }
            k!(95, x, 323., 37., "PINK NOISE");
        }
        5 => {
            k!(15, x, 107., 64., "CUTOFF");
            for (i, l) in [
                "RESONANCE 1",
                "RESONANCE 2",
                "SPACING",
                "ENV AMT",
                "KB TRACKING",
            ]
            .iter()
            .enumerate()
            {
                k!(
                    [17, 18, 16, 19, 20][i],
                    if i == 4 {
                        x
                    } else {
                        w * (0.25 + 0.5 * (i % 2) as f32)
                    },
                    182. + (i / 2) as f32 * 63.,
                    36.,
                    l
                );
            }
            choices(
                b,
                ui,
                c,
                14,
                5.,
                350.,
                w - 10.,
                &["HP → LP", "STEREO", "PAR"],
            );
        }
        6 => {
            for (row, ids) in [[21, 22, 84, 85], [23, 86, 87, 24]].into_iter().enumerate() {
                let y = 84. + row as f32 * 147.;
                b.label(
                    ui,
                    x,
                    y,
                    ["FILTER ENV", "AMPLITUDE ENV"][row],
                    11.,
                    if row == 0 { GREEN } else { SKY },
                );
                for (i, id) in ids.into_iter().enumerate() {
                    k!(
                        id,
                        w * (0.125 + i as f32 / 4.),
                        y + 38.,
                        37.,
                        ["A", "D", "SUS", "R"][i]
                    );
                }
                let col = if row == 0 { GREEN } else { SKY };
                let a = 35. * (c.v[ids[0]] / 4.).sqrt();
                let d = 36. * (c.v[ids[1]] / 5.).sqrt();
                let h = c.v[ids[2]] * 40.;
                ui.painter().add(Shape::line(
                    vec![
                        b.p(10., y + 129.),
                        b.p(10. + a, y + 89.),
                        b.p(12. + a + d, y + 129. - h),
                        b.p(108., y + 129. - h),
                        b.p(110. + 45. * (c.v[ids[3]] / 6.).sqrt(), y + 129.),
                    ],
                    Stroke::new(1.5, col),
                ));
            }
        }
        7 => {
            for (i, l) in ["TIME", "TONE", "FEEDBACK", "MIX", "SPRING", "DECAY"]
                .iter()
                .enumerate()
            {
                k!(
                    [29, 89, 88, 30, 31, 91][i],
                    w * (0.25 + 0.5 * (i % 2) as f32),
                    111. + (i / 2) as f32 * 83.,
                    44.,
                    l
                );
            }
            choices(b, ui, c, 90, 5., 339., w - 10., &["STEREO", "PING PONG"]);
        }
        _ => {
            k!(92, x, 136., 67., "MAIN VOLUME");
            b.label(ui, x, 223., "PARAPHONY", 11., WHITE);
            choices(b, ui, c, 0, 4., 238., w - 8., &["1", "2", "4", "UNI"]);
            b.label(ui, x, 313., "MONOLITH", 15., SKY);
            b.label(ui, x, 341., "4", 32., WHITE);
        }
    }
}
#[derive(Clone, Default)]
struct View {
    page: usize,
    selected: i8,
    patch: bool,
    dimmer: bool,
    preview: Vec<f32>,
    params: Vec<f32>,
    last_play: u8,
    preset: String,
}
fn scope(b: Surface, ui: &mut Ui, c: &Patch, view: &mut View, w: f32, note: u8, preset: &str) {
    if view.params != c.v || view.last_play != note || view.preset != preset {
        if let Some(mut inst) = moan_symp::instantiate_instrument("org.symp.monolith", 48000.) {
            if let Some(index) =
                (0..inst.preset_count()).find(|&i| inst.preset_meta(i).name == preset)
            {
                inst.load_preset(index);
            }
            view.preset = preset.into();
            for (s, &v) in c.s.iter().zip(c.v.iter()) {
                inst.set_param(s.id, v);
            }
            let mut l = [0.; 512];
            let mut r = [0.; 512];
            inst.process(
                &[moan_symp::SympEvent {
                    sample_offset: 0,
                    kind: moan_symp::SympEventKind::NoteOn {
                        note,
                        velocity: 0.88,
                    },
                }],
                &mut l,
                &mut r,
            );
            inst.process(&[], &mut l, &mut r);
            view.preview = l.to_vec();
            view.params = c.v.to_vec();
            view.last_play = note;
        }
    }
    let p = ui.painter();
    p.rect_filled(b.rect(7., 24., w - 14., 105.), 3., rgb(0x081416));
    b.label(
        ui,
        w / 2.,
        12.,
        "OSCILLOSCOPE    /    PATCH PREVIEW",
        12.,
        SKY,
    );
    for i in 0..=10 {
        let x = 8. + (w - 16.) * i as f32 / 10.;
        p.line_segment([b.p(x, 24.), b.p(x, 129.)], Stroke::new(1., rgb(0x183334)));
    }
    for i in 0..=4 {
        let y = 24. + 26. * i as f32;
        p.line_segment([b.p(8., y), b.p(w - 8., y)], Stroke::new(1., rgb(0x183334)));
    }
    let peak = view.preview.iter().fold(0.002_f32, |a, v| a.max(v.abs()));
    p.add(Shape::line(
        view.preview
            .iter()
            .enumerate()
            .map(|(i, v)| b.p(8. + i as f32 / 511. * (w - 16.), 76. - 47. * v / peak))
            .collect(),
        Stroke::new(1.3, SKY),
    ));
}
fn sequence(b: Surface, ui: &mut Ui, c: &mut Patch, w: f32) {
    let cell = w / 8.;
    for i in 0..8 {
        let x = cell * (i as f32 + 0.5);
        if pad(
            ui,
            b.rect(x - cell * 0.42, 6., cell * 0.84, 21.),
            &(i + 1).to_string(),
            c.v[64 + i] > 0.01,
            GREEN,
        )
        .on_hover_text("Mute or enable step")
        .clicked()
        {
            c.set(64 + i, if c.v[64 + i] > 0.01 { 0. } else { 0.85 })
        }
        for (idx, dx, col, name) in [(56 + i, -0.20, AMBER, "P"), (64 + i, 0.2, SKY, "V")] {
            let x = x + cell * dx;
            let s = c.s[idx];
            let r = b.rect(x - cell * 0.18, 30., cell * 0.36, 83.);
            let a = ui.interact(
                r,
                ui.make_persistent_id(("step", idx)),
                Sense::click_and_drag(),
            );
            if let Some(p) = a.interact_pointer_pos() {
                let v = s.min + (s.max - s.min) * (r.bottom() - p.y) / r.height();
                c.set(idx, if idx < 64 { v.round() } else { v });
            }
            a.on_hover_text(format!("{}  {}  {:.2}", s.group, s.name, c.v[idx]));
            let n = (c.v[idx] - s.min) / (s.max - s.min);
            ui.painter().rect_filled(r, 2., rgb(0x08090d));
            ui.painter().rect_filled(
                b.rect(x - 2., 34. + 75. * (1. - n), 4., 75. * n),
                1.,
                col.gamma_multiply(0.5),
            );
            ui.painter().rect_filled(
                b.rect(x - cell * 0.15, 31. + 75. * (1. - n), cell * 0.30, 6.),
                2.,
                col,
            );
            b.label(ui, x, 123., name, 10., col);
        }
    }
}
fn cable_editor(b: Surface, ui: &mut Ui, c: &mut Patch, w: f32) {
    for n in 0..8 {
        let k = 32 + n * 3;
        let width = w / 2.;
        let x = (n / 4) as f32 * width;
        let y = (n % 4) as f32 * 33. + 4.;
        for (offset, labels) in [SRC, DST].iter().enumerate() {
            let i = k + offset;
            let response = pad(
                ui,
                b.rect(
                    x + 3. + offset as f32 * width * 0.255,
                    y,
                    width * 0.248,
                    26.,
                ),
                labels[(c.v[i] as usize).min(15)],
                c.v[i] > 0.,
                COLORS[n],
            );
            egui::Popup::menu(&response).show(|ui| {
                for (j, &name) in labels.iter().enumerate() {
                    if ui.selectable_label(c.v[i] == j as f32, name).clicked() {
                        c.set(i, j as f32);
                        ui.close();
                    }
                }
            });
        }
        let r = b.rect(x + width * 0.53, y, width * 0.32, 26.);
        let a = ui.interact(
            r,
            ui.make_persistent_id(("depth", k)),
            Sense::click_and_drag(),
        );
        if let Some(p) = a.interact_pointer_pos() {
            c.set(k + 2, 2. * (p.x - r.left()) / r.width() - 1.);
        }
        ui.painter().rect_filled(r, 2., rgb(0x31343e));
        ui.painter().rect_filled(
            Rect::from_two_pos(
                r.center_top(),
                r.center_bottom() + vec2(c.v[k + 2] * r.width() / 2., 0.),
            ),
            0.,
            COLORS[n].gamma_multiply(0.5),
        );
        b.label(
            ui,
            x + width * 0.69,
            y + 13.,
            &format!("{:+.2}", c.v[k + 2]),
            12.,
            WHITE,
        );
        if pad(
            ui,
            b.rect(x + width * 0.87, y, width * 0.11, 26.),
            "×",
            false,
            WHITE,
        )
        .clicked()
        {
            c.clear(k)
        }
    }
}
fn wheels(b: Surface, ui: &mut Ui, d: &mut FreyjaDeck) {
    for i in 0..2 {
        let x = 22. + i as f32 * 40.;
        let r = b.rect(x - 13., 10., 26., 69.);
        let a = ui.interact(r, ui.make_persistent_id(("wheel", i)), Sense::drag());
        if let Some(p) = a.interact_pointer_pos() {
            let n = ((r.bottom() - p.y) / r.height()).clamp(0., 1.);
            if i == 0 {
                d.bend = n * 2. - 1.
            } else {
                d.modulation = n
            }
        }
        if i == 0 && !a.is_pointer_button_down_on() {
            d.bend = 0.
        }
        let n = if i == 0 {
            (d.bend + 1.) / 2.
        } else {
            d.modulation
        };
        ui.painter().rect_filled(r, 4., C::BLACK);
        for j in 0..13 {
            ui.painter().rect_filled(
                b.rect(x - 10., 15. + j as f32 * 4.8, 20., 2.),
                0.,
                rgb(0x4b5060),
            );
        }
        ui.painter()
            .rect_filled(b.rect(x - 11., 71. - 56. * n, 22., 5.), 2., SKY);
        b.label(ui, x, 90., ["PITCH", "MOD"][i], 10., WHITE);
    }
}
pub(super) fn draw(ui: &mut Ui, specs: &[ParamSpec], values: &mut [f32], preset: &str) -> bool {
    if specs.len() != 96 || values.len() != 96 {
        return false;
    }
    let mut c = Patch {
        s: specs,
        v: values,
        changed: false,
    };
    let bridge = egui::Id::unique("freyja_deck");
    let mut deck = ui
        .data(|d| d.get_temp::<FreyjaDeck>(bridge))
        .unwrap_or_default();
    let state = ui.make_persistent_id("monolith_deck");
    let mut view = ui
        .data_mut(|d| d.remove_temp::<View>(state))
        .unwrap_or_default();
    let width = ui.available_width();
    let compact = width < 915.;
    let w = if compact { 428. } else { 1324. };
    let scale = (width / w).min((ui.available_height() / 732.).clamp(0.88, 1.4));
    let (rect, _) = ui.allocate_exact_size(vec2(w, 732.) * scale, Sense::hover());
    let b = Surface {
        origin: rect.min,
        scale,
    };
    ui.painter().rect_filled(rect, 5., rgb(0x0d0f14));
    let left = if compact { 4. } else { 180. };
    if !compact {
        b.label(ui, 90., 22., "SYMP   MONOLITH 4", 16., WHITE);
    }
    deck.previous = pad(ui, b.rect(left, 6., 27., 31.), "◀", false, SKY).clicked();
    let title: String = preset.chars().take(if compact { 25 } else { 56 }).collect();
    let ew = if compact { 186. } else { 436. };
    deck.browse = pad(ui, b.rect(left + 30., 6., ew, 31.), &title, true, SKY)
        .on_hover_text("Browse 240 factory patches")
        .clicked();
    let x = left + ew + 33.;
    deck.next = pad(ui, b.rect(x, 6., 27., 31.), "▶", false, SKY).clicked();
    let audition =
        pad(ui, b.rect(x + 30., 6., 72., 31.), "Audition", false, SKY).is_pointer_button_down_on();
    let count = (32..56)
        .step_by(3)
        .filter(|&k| c.v[k] > 0. && c.v[k + 1] > 0.)
        .count();
    if pad(
        ui,
        b.rect(w - 96., 6., 91., 31.),
        &format!("Cables  {count} / 8"),
        view.patch,
        AMBER,
    )
    .clicked()
    {
        view.patch = !view.patch;
    }
    if !compact {
        if pad(
            ui,
            b.rect(w - 214., 6., 111., 31.),
            "Clear patch",
            false,
            SKY,
        )
        .clicked()
        {
            for k in (32..56).step_by(3) {
                c.clear(k)
            }
        }
        if pad(
            ui,
            b.rect(w - 337., 6., 116., 31.),
            "Dim cables",
            view.dimmer,
            SKY,
        )
        .clicked()
        {
            view.dimmer = !view.dimmer;
        }
    }
    let sw = if compact { 0. } else { 456. };
    wheels(b.shifted(0., 627.), ui, &mut deck);
    keyboard(b.shifted(85., 630.), ui, &mut deck, 0, w - 90., 96.);
    if audition {
        deck.note = Some(60);
    }
    if !compact {
        scope(
            b.shifted(0., 44.),
            ui,
            &c,
            &mut view,
            sw,
            deck.note.unwrap_or(60),
            preset,
        );
    }
    if view.patch {
        cable_editor(b.shifted(sw, 44.), ui, &mut c, w - sw);
    } else {
        sequence(b.shifted(sw, 44.), ui, &mut c, w - sw);
    }
    let (start, end) = if compact {
        for (i, label) in ["Seq / Mod", "Osc / Mixer", "Filter / Env", "Delay / Out"]
            .iter()
            .enumerate()
        {
            if pad(
                ui,
                b.rect(2. + 107. * i as f32, 182., 103., 26.),
                label,
                view.page == i,
                SKY,
            )
            .clicked()
            {
                view.page = i;
            }
        }
        [(0, 3), (3, 5), (5, 7), (7, 9)][view.page]
    } else {
        b.label(ui,w/2.,196.,"8-STEP ANALOG PITCH / VELOCITY SEQUENCER     •     P   PITCH      V   VELOCITY     •     SELECT A SOURCE AND A DESTINATION TO PATCH",12.,WHITE);
        (0, 9)
    };
    let mut points = [None; 31];
    let ratio = w / PANELS[start..end].iter().map(|x| x.3).sum::<f32>();
    let mut x = 0.;
    for j in start..end {
        let width = PANELS[j].3;
        let mut m = b.shifted(x, 214.);
        paint_vgrad(
            ui,
            m.rect(0., 0., width * ratio - 1., 382.),
            rgb(PANELS[j].1),
            rgb(PANELS[j].2),
        );
        m = m.shifted(width * (ratio - 1.) / 2., 0.);
        module(m, ui, &mut c, j, &mut view.selected, &mut points);
        x += width * ratio;
    }
    for n in 0..8 {
        let k = 32 + 3 * n;
        let src = c.v[k].clamp(0., 15.) as usize;
        let dst = c.v[k + 1].clamp(0., 15.) as usize;
        for a in [points[15 + src], points[15 - dst]].into_iter().flatten() {
            ui.painter().circle_filled(a, 5. * scale, COLORS[n]);
        }
        if let (Some(a), Some(z)) = (points[15 + src], points[15 - dst]) {
            let delta = vec2(0., scale * (26. + 4. * n as f32));
            ui.painter()
                .add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [a, a + delta, z + delta, z],
                    false,
                    C::TRANSPARENT,
                    Stroke::new(
                        3. * scale,
                        COLORS[n].gamma_multiply(if view.dimmer { 0.2 } else { 0.9 }),
                    ),
                ));
        }
    }
    paint_vgrad(ui, b.rect(0., 597., w, 28.), rgb(0x9ce0ef), rgb(0x7cc7d9));
    let caption = if view.selected != 0 {
        "SELECT THE OTHER JACK TO PATCH"
    } else if compact {
        "SYMP   MONOLITH 4    •    SEMI-MODULAR ANALOG"
    } else {
        "SYMP   MONOLITH 4      •      SEMI-MODULAR ANALOG SYNTHESIZER"
    };
    b.label(ui, w / 2., 611., caption, 13., BLACK);
    ui.data_mut(|d| {
        d.insert_temp(bridge, deck);
        d.insert_temp(state, view);
    });
    c.changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_test::Harness;
    #[test]
    fn tile_widths() {
        let inst = moan_symp::instantiate_instrument("org.symp.monolith", 48000.).unwrap();
        let specs = inst.param_specs();
        let mut values: Vec<f32> = specs.iter().map(|s| inst.get_param(s.id)).collect();
        for width in [450., 500., 600., 980., 1324.] {
            let mut h = Harness::new(width, 760.);
            h.settle(|ui| {
                draw(ui, specs, &mut values, "Monolith");
                assert!(ui.min_rect().width() <= width + 1.);
                assert!(ui.min_rect().height() <= 761.);
            });
        }
    }
    #[test]
    fn compact_keyboard_steps_patch_and_pages() {
        let inst = moan_symp::instantiate_instrument("org.symp.monolith", 48000.).unwrap();
        let specs = inst.param_specs();
        let mut values: Vec<f32> = specs.iter().map(|s| inst.get_param(s.id)).collect();
        values[32..56].fill(0.);
        values[27] = 0.;
        values[56] = -12.;
        let mut h = Harness::new(450., 810.);
        let mut draw_frame = |ui: &mut Ui| {
            ui.set_width(428.);
            draw(ui, specs, &mut values, "Monolith");
            assert!(ui.min_rect().width() <= 429.);
        };
        h.settle(&mut draw_frame);
        h.click(pos2(16., 82.), &mut draw_frame);
        h.click(pos2(75., 548.), &mut draw_frame);
        h.click(pos2(201., 245.), &mut draw_frame);
        h.click(pos2(265., 193.), &mut draw_frame);
        h.click(pos2(49., 245.), &mut draw_frame);
        h.press(
            pos2(210., 701.),
            egui::PointerButton::Primary,
            &mut draw_frame,
        );
        let held = || {
            h.ctx
                .data(|d| d.get_temp::<FreyjaDeck>(egui::Id::unique("freyja_deck")))
                .unwrap()
                .note
        };
        assert!(held().is_some());
        h.release(
            pos2(210., 701.),
            egui::PointerButton::Primary,
            &mut draw_frame,
        );
        assert_eq!(values[27], 1.);
        assert!(values[56] > 0.);
        assert_eq!(&values[32..35], &[5., 7., 0.5]);
    }
}
