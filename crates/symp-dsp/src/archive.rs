// SPDX-License-Identifier: GPL-3.0-only
//! Original SYMP tape, sample, resynthesis and matrix voices. The immutable
//! bank is rendered by moan-symp/examples/strip_bank from our own engines.
#[cfg(not(feature = "std"))]
use crate::no_std_math::FloatExt;
use core::f32::consts::{PI, TAU};
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind as E, SympInstrument};
const BANK: &[u8; 1728000] = include_bytes!("strip-bank.pcm");
#[derive(Clone, Copy, PartialEq)]
pub enum Model {
    Spool,
    Mosaic,
    Folio,
    Pinfield,
}
use Model::*;
const N: usize = 24;
type Params = [f32; N];
struct Design {
    id: &'static str,
    name: &'static str,
    patch: [&'static str; 3],
    spec: [ParamSpec; N],
    bank: [Params; 3],
}
const fn design(
    id: &'static str,
    name: &'static str,
    patch: [&'static str; 3],
    labels: [&'static str; 10],
    bank: [Params; 3],
    model: Model,
) -> Design {
    let mut spec = [ParamSpec::new(0, "", "", 0., 1., 0., "", false); N];
    let mut i = 0;
    while i < N {
        let label = if i < 10 {
            labels[i]
        } else if i < 16 {
            [
                "Attack",
                "Release",
                "Brightness",
                "Resonance",
                "Spread",
                "Output",
            ][i - 10]
        } else {
            [
                "Step 1", "Step 2", "Step 3", "Step 4", "Step 5", "Step 6", "Step 7", "Step 8",
            ][i - 16]
        };
        let source = i == 0 && !matches!(model, Pinfield);
        spec[i] = ParamSpec::new(
            i as u32,
            label,
            if i < 10 {
                "Engine"
            } else if i < 16 {
                "Voice"
            } else {
                "Sequence"
            },
            0.,
            if source { 5. } else { 1. },
            bank[0][i],
            "",
            source,
        );
        i += 1;
    }
    Design {
        id,
        name,
        patch,
        spec,
        bank,
    }
}
const fn patch(p: [f32; 16]) -> Params {
    let mut a = [0.; N];
    let mut i = 0;
    while i < 16 {
        a[i] = p[i];
        i += 1;
    }
    while i < N {
        a[i] = [1., 0.2, 0.6, 0.3, 0.8, 0.4, 0.2, 0.65][i - 16];
        i += 1;
    }
    a
}
static DESIGNS: [Design; 4] = [
    design(
        "org.symp.spool",
        "SYMP Spool",
        ["Salt Strings", "Chapel Air", "Return Motor"],
        [
            "Strip",
            "Adjacent blend",
            "Wow",
            "Flutter",
            "Head wear",
            "Motor rise",
            "Rewind",
            "Head drive",
            "Pulse depth",
            "Pulse speed",
        ],
        [
            patch([
                0., 0.2, 0.4, 0.3, 0.28, 0.25, 0.65, 0.3, 0., 0.5, 0.24, 0.43, 0.63, 0.2, 0.7, 0.72,
            ]),
            patch([
                1., 0., 0.66, 0.38, 0.24, 0.48, 0.5, 0.4, 0., 0.4, 0.3, 0.5, 0.54, 0.25, 0.6, 0.79,
            ]),
            patch([
                5., 0.42, 0.85, 0.51, 0.6, 0.75, 0.15, 0.58, 0.32, 0.26, 0.08, 0.16, 0.5, 0.5,
                0.52, 0.78,
            ]),
        ],
        Spool,
    ),
    design(
        "org.symp.mosaic",
        "SYMP Mosaic",
        ["Crushed Reed", "Palm Mute", "Granite Chimes"],
        [
            "Source",
            "Start",
            "Loop length",
            "Loop enable",
            "Companding",
            "Converter bits",
            "Clock",
            "Preamp",
            "Pulse depth",
            "Pulse speed",
        ],
        [
            patch([
                2., 0., 0.8, 0., 0.7, 0.52, 0.65, 0.34, 0., 0.5, 0.01, 0.26, 0.63, 0.4, 0.56, 0.82,
            ]),
            patch([
                3., 0., 0.42, 0., 0.95, 0.25, 0.24, 0.6, 0., 0.5, 0., 0.08, 0.8, 0.34, 0.55, 0.7,
            ]),
            patch([
                4., 0.03, 0.62, 1., 0.6, 0.45, 0.38, 0.3, 0.32, 0.32, 0.05, 0.44, 0.71, 0.33, 0.5,
                0.75,
            ]),
        ],
        Mosaic,
    ),
    design(
        "org.symp.folio",
        "SYMP Folio",
        ["Paper Bells", "Green Cursor", "Page Turner"],
        [
            "Source",
            "Resynthesis",
            "Frame",
            "Scan",
            "Harmonic tilt",
            "Stretch",
            "Crossfade",
            "Gain",
            "Pulse depth",
            "Pulse speed",
        ],
        [
            patch([
                4., 0.66, 0.14, 0.35, 0.75, 0.09, 0.32, 0.33, 0.15, 0.5, 0.06, 0.54, 0.8, 0.19,
                0.69, 0.73,
            ]),
            patch([
                0., 0.87, 0.42, 0.56, 0.5, 0.05, 0.68, 0.5, 0.89, 0.375, 0.13, 0.3, 0.78, 0.18,
                0.5, 0.75,
            ]),
            patch([
                3., 0.4, 0., 0.07, 0.64, 0.45, 0.68, 0.24, 0.72, 0.55, 0.04, 0.36, 0.6, 0.28, 0.8,
                0.69,
            ]),
        ],
        Folio,
    ),
    design(
        "org.symp.pinfield",
        "SYMP Pinfield",
        ["Hot Pins", "Seismograph", "Slope Detector"],
        [
            "A to mix",
            "B to mix",
            "Ring to mix",
            "B to A FM",
            "C to A FM",
            "C to filter",
            "B tuning",
            "Spring send",
            "Pulse depth",
            "Pulse speed",
        ],
        [
            patch([
                0.78, 0.4, 0.19, 0.12, 0.2, 0.31, 0.502, 0.3, 0., 0.5, 0.04, 0.23, 0.45, 0.52, 0.6,
                0.75,
            ]),
            patch([
                0.48, 0.4, 0.75, 0.35, 0.12, 0.78, 0.792, 0.58, 0.58, 0.38, 0.18, 0.67, 0.57, 0.68,
                0.67, 0.72,
            ]),
            patch([
                0.93, 0.48, 0.2, 0., 0.38, 0.78, 0., 0.46, 0.26, 0.58, 0.06, 0.3, 0.48, 0.6, 0.52,
                0.71,
            ]),
        ],
        Pinfield,
    ),
];
fn pcm(source: usize, zone: usize, idx: usize) -> f32 {
    let j = ((source * 3 + zone) * 48000 + idx.min(47999)) * 2;
    i16::from_le_bytes([BANK[j], BANK[j + 1]]) as f32 / 32768.
}
fn read(source: usize, zone: usize, t: f32) -> f32 {
    let i = t as usize;
    let x = pcm(source, zone, i);
    x + (pcm(source, zone, i + 1) - x) * t.fract()
}
fn sample(source: usize, zone: usize, t: f32, end: f32, fade: f32, start: f32) -> f32 {
    let x = read(source, zone, t);
    let u = t - (end - fade);
    if u < 0. {
        x
    } else {
        x + (read(source, zone, start + u) - x) * (u / fade).min(1.)
    }
}
type Frames = [[[f32; 12]; 12]; 6];
// Windowed quadrature projection at construction. No transforms in the callback.
fn analyse() -> Frames {
    let mut out = [[[0.; 12]; 12]; 6];
    for (src, frames) in out.iter_mut().enumerate() {
        for (j, frame) in frames.iter_mut().enumerate() {
            for (k, a) in frame.iter_mut().enumerate() {
                let w = TAU * 261.62557 * (k + 1) as f32 / 24000.;
                let (mut x, mut y) = (0., 0.);
                for i in 0..1024 {
                    let u = pcm(src, 1, j * 3900 + i) * (1. - (TAU * i as f32 / 1024.).cos());
                    let (s, c) = (w * i as f32).sin_cos();
                    x += c * u;
                    y += s * u;
                }
                *a = (x * x + y * y).sqrt() / 512.;
            }
        }
    }
    out
}
#[derive(Default, Clone, Copy)]
struct Voice {
    key: u8,
    active: bool,
    held: bool,
    down: bool,
    age: f32,
    source: usize,
    zone: usize,
    speed: f32,
    vel: f32,
    gain: f32,
    tail: f32,
    last: f32,
    pos: f32,
    hz: f32,
    phase: f32,
    b: f32,
    clock: f32,
    held_sample: f32,
    lo: f32,
    bp: f32,
    pressure: f32,
    bend: f32,
    partials: [f32; 12],
}
pub struct Archive {
    sr: f32,
    model: Model,
    p: Params,
    target: Params,
    voices: [Voice; 16],
    frames: Frames,
    // Absolute winding distance avoids scanning 128 inactive keys per sample.
    rewind: f64,
    transport: [f64; 128],
    bend: f32,
    vol: f32,
    expression: f32,
    pedal: bool,
    wheel: f32,
    step: f32,
    lfo: f32,
    flutter: f32,
    level: f32,
    spring: [f32; 8192],
    ap: [f32; 8],
    idx: usize,
    loss: f32,
}
impl Archive {
    pub fn new(sr: f32, model: Model) -> Self {
        let p = DESIGNS[model as usize].bank[0];
        Self {
            sr: sr.clamp(16000., 192000.),
            model,
            p,
            target: p,
            voices: [Voice::default(); 16],
            frames: if model == Folio {
                analyse()
            } else {
                [[[0.; 12]; 12]; 6]
            },
            rewind: 0.,
            transport: [0.; 128],
            bend: 1.,
            vol: 1.,
            expression: 1.,
            pedal: false,
            wheel: 0.,
            step: 0.,
            lfo: 0.,
            flutter: 0.,
            level: 1.,
            spring: [0.; 8192],
            ap: [0.; 8],
            idx: 0,
            loss: 0.,
        }
    }
    fn design(&self) -> &'static Design {
        &DESIGNS[self.model as usize]
    }
    fn release(&mut self, key: u8) {
        for v in &mut self.voices {
            if v.key == key {
                v.down = false;
                v.held = self.pedal && v.held;
            }
        }
    }
    fn event(&mut self, e: E) {
        match e {
            E::NoteOn { note, velocity } if note < 128 && velocity > 0. => {
                let zone = ((note.saturating_sub(42) / 12) as usize).min(2);
                let root = 48. + 12. * zone as f32;
                let mut slot = 0;
                let mut min = 10.;
                for (i, v) in self.voices.iter().enumerate() {
                    if v.active && v.key == note {
                        slot = i;
                        break;
                    }
                    let cost = if !v.active {
                        -1.
                    } else {
                        v.gain + if v.held { 2. } else { 0. }
                    };
                    if cost < min {
                        min = cost;
                        slot = i;
                    }
                }
                if !self.voices.iter().any(|v| v.held) {
                    self.step = 0.;
                }
                self.voices[slot] = Voice {
                    tail: self.voices[slot].last,
                    key: note,
                    active: true,
                    down: true,
                    held: true,
                    zone,
                    source: self.target[0].round() as usize,
                    hz: 440. * ((note as f32 - 69.) / 12.).exp2(),
                    speed: ((note as f32 - root) / 12.).exp2(),
                    vel: velocity.min(1.),
                    pos: match self.model {
                        Spool => (self.transport[note as usize] - self.rewind).max(0.) as f32,
                        Mosaic => self.p[1] * 12000.,
                        _ => 0.,
                    },
                    bend: 1.,
                    clock: 1.,
                    ..Voice::default()
                };
            }
            E::NoteOn { note, .. } | E::NoteOff { note } => self.release(note),
            E::PitchBend { semitones } => self.bend = (semitones.clamp(-24., 24.) / 12.).exp2(),
            E::NotePitchOffset { note, semitones } => {
                for v in &mut self.voices {
                    if v.key == note {
                        v.bend = (semitones.clamp(-24., 24.) / 12.).exp2();
                    }
                }
            }
            E::PolyPressure { note, pressure } => {
                for v in &mut self.voices {
                    if v.key == note {
                        v.pressure = pressure.clamp(0., 1.);
                    }
                }
            }
            E::ChannelPressure { pressure } => {
                for v in &mut self.voices {
                    v.pressure = pressure.clamp(0., 1.);
                }
            }
            E::ControlChange { cc, value } => match cc {
                1 => self.wheel = value.clamp(0., 1.),
                7 => self.vol = value.clamp(0., 1.),
                11 => self.expression = value.clamp(0., 1.),
                64 => {
                    self.pedal = value >= 0.5;
                    if !self.pedal {
                        for v in &mut self.voices {
                            v.held = v.down;
                        }
                    }
                }
                120 => self.reset(),
                123 => {
                    for v in &mut self.voices {
                        v.held = false;
                        v.down = false;
                    }
                }
                _ => {}
            },
            E::ParamSet { id, norm } => {
                if let Some(s) = self.design().spec.get(id as usize) {
                    self.set_param(id as u32, s.max * norm);
                }
            }
            _ => {}
        }
    }
    fn tick(&mut self) -> (f32, f32) {
        let dt = 1. / self.sr;
        for (x, t) in self.p.iter_mut().zip(self.target) {
            *x += (t - *x) * (dt * 340.);
        }
        let p = &self.p;
        self.lfo = (self.lfo + dt * 0.61).fract();
        self.flutter = (self.flutter + dt * 6.93).fract();
        self.step = (self.step + dt * (1. + 8. * p[9])) % 8.;
        let pulse = 1. - p[8] * (1. - p[16 + self.step as usize]);
        let c = (TAU * self.lfo).sin();
        let f = (TAU * self.flutter).sin();
        let attack = dt / (0.001 + 0.52 * p[10] * p[10]);
        let release = dt / (0.004 + 0.85 * p[11] * p[11]);
        let mut l = 0.;
        let mut r = 0.;
        if self.model == Spool {
            self.rewind += (dt * (1. + p[6] * 15.) * 24000.) as f64;
        }
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            v.age += dt;
            v.gain += if v.held {
                (1. - v.gain) * attack
            } else {
                -v.gain * release
            };
            if v.gain < 0.00001 && !v.held {
                v.active = false;
                continue;
            }
            let pitch = self.bend * v.bend * (1. + 0.012 * f * self.wheel);
            let hz = v.hz * pitch;
            let src = v.source;
            let z = v.zone;
            let mut cutoff = p[12] + 0.19 * v.pressure + 0.16 * (v.vel - 0.6);
            let x = match self.model {
                Pinfield => {
                    let b = (TAU * v.b).sin();
                    v.b = (v.b + dt * hz * ((p[6] - 0.5) * 2.).exp2()).fract();
                    let h = (hz * (1. + p[3] * b * 0.81 + p[4] * c * 0.058) * dt).min(0.43);
                    v.phase = (v.phase + h).fract();
                    let u = v.phase;
                    let blep = if u < h {
                        let a = u / h;
                        2. * a - a * a - 1.
                    } else if u > 1. - h {
                        let a = (u - 1.) / h;
                        a * a + 2. * a + 1.
                    } else {
                        0.
                    };
                    let saw = 2. * u - 1. - blep;
                    cutoff += 0.34 * p[5] * c;
                    p[0] * saw + p[1] * b + p[2] * 2. * saw * b
                }
                _ => {
                    let start = if self.model == Mosaic {
                        p[1] * 12000.
                    } else {
                        8500.
                    };
                    let end = if self.model == Mosaic {
                        start + 3000. + p[2] * 32000.
                    } else {
                        47998.
                    };
                    let fade = if self.model == Mosaic { 560. } else { 3600. };
                    let mut increment = 24000. * pitch * v.speed * dt;
                    if self.model == Spool {
                        let motor = 1. - p[5] * 0.11 * (-v.age * 58.).exp();
                        increment *= motor * (1. + p[2] * 0.013 * c + p[3] * 0.006 * f);
                        let head = &mut self.transport[v.key as usize];
                        if v.held {
                            let travel = (dt * 24000.) as f64;
                            *head = head
                                .max(self.rewind - (dt * (1. + p[6] * 15.) * 24000.) as f64)
                                + travel
                                + (dt * (1. + p[6] * 15.) * 24000.) as f64;
                            if *head - self.rewind >= 192000. {
                                v.held = false;
                                v.down = false;
                            }
                        }
                        cutoff -= p[4] * 0.3;
                    }
                    let span = end - start - fade;
                    if v.pos >= end {
                        if self.model == Mosaic && p[3] < 0.5 {
                            v.held = false;
                            v.down = false;
                            v.pos = end;
                        } else {
                            v.pos = start + fade + (v.pos - end) % span;
                        }
                    }
                    let mut x = sample(src, z, v.pos, end, fade, start);
                    if self.model == Mosaic && p[3] < 0.5 {
                        x = read(src, z, v.pos) * ((end - v.pos) / fade).clamp(0., 1.);
                    }
                    v.pos += increment;
                    match self.model {
                        Spool => {
                            let y = sample((src + 1) % 6, z, v.pos - increment, end, fade, start);
                            ((x + (y - x) * p[1]) * (1. + p[7] * 3.)).tanh()
                        }
                        Mosaic => {
                            if v.clock >= 1. {
                                v.clock = v.clock.fract();
                                let q = 2f32.powf(4. + 9. * p[5]);
                                let a = 1. + p[4] * 127.;
                                let code =
                                    ((1. + a * x.abs()).ln() / (1. + a).ln() * q).round() / q;
                                v.held_sample = x.signum() * ((1. + a).powf(code) - 1.) / a;
                            }
                            v.clock += dt * (4000. + p[6] * 32000.);
                            (v.held_sample * (1. + p[7] * 3.)).tanh()
                        }
                        Folio => {
                            let frame = (p[2] * 11. + p[3] * 5. * c).clamp(0., 10.999);
                            let i = frame as usize;
                            let u = frame.fract();
                            let mut y = 0.;
                            for (k, ph) in v.partials.iter_mut().enumerate() {
                                let h = (k + 1) as f32;
                                let freq = hz * h * (1. + p[5] * 0.00007 * h * h);
                                if freq > self.sr * 0.46 {
                                    break;
                                }
                                *ph = (*ph + dt * freq).fract();
                                let a = self.frames[src][i][k];
                                let b = self.frames[src][i + 1][k];
                                let tilt = 1. + (p[4] - 0.5) * k as f32 * 0.16;
                                y += (TAU * *ph).sin() * (a + (b - a) * u) * tilt;
                            }
                            let mix = (p[1] + p[6] * 0.3 * f).clamp(0., 1.);
                            ((x + (y - x) * mix) * (1. + p[7] * 3.)).tanh()
                        }
                        _ => unreachable!(),
                    }
                }
            };
            // Topology-preserving state variable lowpass with per-key pressure.
            let g = (PI * (140. * (6.5 * cutoff.clamp(0., 1.)).exp2() * dt).min(0.43)).tan();
            let d = 1.9 - 1.69 * p[13];
            let bp = (v.bp + g * (x - v.lo)) / (1. + g * (g + d));
            let lo = v.lo + g * bp;
            v.bp = 2. * bp - v.bp;
            v.lo = 2. * lo - v.lo;
            v.tail *= 1. - dt * 1220.;
            let y = lo * v.gain * v.vel * (1. + 0.18 * v.pressure) + v.tail;
            v.last = y;
            let pan = p[14] * (((v.key as f32 - 60.) / 42.).clamp(-0.52, 0.52) + 0.12 * c);
            l += y * (1. - pan);
            r += y * (1. + pan);
        }
        if self.model == Pinfield {
            let j = self.idx.wrapping_sub((0.037 * self.sr) as usize) & 8191;
            let mut z = self.spring[j];
            for s in &mut self.ap {
                let o = *s - 0.71 * z;
                *s = z + 0.71 * o;
                z = o;
            }
            self.loss += 0.6 * (z - self.loss);
            self.spring[self.idx] = (0.4 * (l + r) + 0.74 * self.loss).tanh();
            self.idx = (self.idx + 1) & 8191;
            l += p[7] * z;
            r += p[7] * self.spring[(j + 173) & 8191];
        }
        let target = p[15] * self.vol * self.expression * pulse;
        self.level += (target - self.level) * dt * 490.;
        (
            0.9 * (l * self.level * 0.38).tanh(),
            0.9 * (r * self.level * 0.38).tanh(),
        )
    }
}
impl SympInstrument for Archive {
    fn instrument_id(&self) -> &'static str {
        self.design().id
    }
    fn display_name(&self) -> &'static str {
        self.design().name
    }
    fn category(&self) -> &'static str {
        if self.model == Pinfield {
            "Synth"
        } else {
            "Keys"
        }
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &self.design().spec
    }
    fn get_param(&self, id: u32) -> f32 {
        self.target.get(id as usize).copied().unwrap_or(0.)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = self.design().spec.get(id as usize) {
            if value.is_finite() {
                self.target[id as usize] = spec.clamp(value);
            }
        }
    }
    fn preset_count(&self) -> usize {
        3
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let index = index.min(2);
        PresetMeta {
            index,
            name: self.design().patch[index],
            category: self.category(),
            author: "SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        self.target = self.design().bank[index.min(2)];
        if !self.voices.iter().any(|v| v.active) {
            self.p = self.target;
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(16_000., 192_000.);
        self.reset();
    }
    fn reset(&mut self) {
        self.voices.fill(Voice::default());
        self.p = self.target;
        self.spring.fill(0.);
        self.ap.fill(0.);
        self.idx = 0;
        self.loss = 0.;
        self.rewind = 0.;
        self.transport.fill(0.);
        self.bend = 1.;
        self.vol = 1.;
        self.expression = 1.;
        self.level = 1.;
        self.pedal = false;
        self.wheel = 0.;
        self.step = 0.;
        self.lfo = 0.;
        self.flutter = 0.;
    }
    fn process(&mut self, events: &[SympEvent], l: &mut [f32], r: &mut [f32]) {
        let mut j = 0;
        for (i, (left, right)) in l.iter_mut().zip(r).enumerate() {
            while j < events.len() && events[j].sample_offset <= i as u32 {
                self.event(events[j].kind);
                j += 1;
            }
            (*left, *right) = self.tick();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn note(sample_offset: u32) -> SympEvent {
        SympEvent {
            sample_offset,
            kind: E::NoteOn {
                note: 60,
                velocity: 0.79,
            },
        }
    }
    #[test]
    fn bank_and_callback() {
        for model in [Spool, Mosaic, Folio, Pinfield] {
            let mut s = Archive::new(48000., model);
            for sr in [16000., 44100., 48000., 96000., 192000.] {
                for i in 0..3 {
                    s.load_preset(i);
                    s.set_sample_rate(sr);
                    let (mut l, mut r) = ([0.; 4096], [0.; 4096]);
                    s.process(&[note(23)], &mut l, &mut r);
                    assert_eq!(&l[..23], &[0.; 23]);
                    assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 1.));
                    assert!(
                        l.iter().any(|x| x.abs() > 0.0001),
                        "{} {} {}",
                        s.display_name(),
                        i,
                        sr
                    );
                    let reference = l;
                    s.reset();
                    s.process(&[note(23)], &mut l[..127], &mut r[..127]);
                    s.process(&[], &mut l[127..], &mut r[127..]);
                    assert_eq!(reference, l);
                    s.event(E::ControlChange { cc: 120, value: 0. });
                    s.process(&[], &mut l, &mut r);
                    assert_eq!(l, [0.; 4096]);
                }
            }
        }
    }
    #[test]
    fn tape_rewind_and_end_stop() {
        let mut s = Archive::new(16000., Spool);
        let (mut l, mut r) = ([0.; 1024], [0.; 1024]);
        s.process(&[note(0)], &mut l, &mut r);
        let head = (s.transport[60] - s.rewind) as f32;
        assert!((head - 1536.).abs() < 1.);
        s.release(60);
        s.process(&[], &mut l[..40], &mut r[..40]);
        s.event(note(0).kind);
        assert!(s.voices[0].pos > 0. && s.voices[0].pos < head);
        for _ in 0..126 {
            s.process(&[], &mut l, &mut r);
        }
        assert!(!s.voices[0].held);
        s.process(&[], &mut l, &mut r);
        for _ in 0..14 {
            s.process(&[], &mut l, &mut r);
        }
        s.event(note(0).kind);
        assert_eq!(s.voices[0].pos, 0.);
    }
    #[test]
    fn sampler_stop_and_loop() {
        let mut s = Archive::new(16000., Mosaic);
        let (mut l, mut r) = ([0.; 1024], [0.; 1024]);
        for patch in [0, 2] {
            s.load_preset(patch);
            s.reset();
            s.event(note(0).kind);
            for _ in 0..32 {
                s.process(&[], &mut l, &mut r);
            }
            assert_eq!(s.voices[0].held, patch == 2);
        }
    }
}
