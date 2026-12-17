// SPDX-License-Identifier: GPL-3.0-only
//! Keyboard registrations. Oscillator, key contact and modulation paths differ
//! by model. A shared voice allocator and block clock keep automation coherent.
#[cfg(not(feature = "std"))]
use crate::no_std_math::FloatExt;
use core::f32::consts::TAU;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind as Event, SympInstrument};

#[derive(Clone, Copy, PartialEq)]
pub enum Model {
    Wheel,
    Bars,
    Tabs,
    Strings,
    Phase,
    Reed,
    Clav,
}
use Model::*;

const N: usize = 14;
struct Design {
    id: &'static str,
    name: &'static str,
    patches: [&'static str; 3],
    specs: [ParamSpec; N],
    banks: [[f32; N]; 3],
}
const fn controls(names: [&'static str; 9], defaults: [f32; N], tabs: bool) -> [ParamSpec; N] {
    let shared = ["Attack", "Release", "Motion", "Drive", "Output"];
    let mut p = [ParamSpec::new(0, "", "", 0., 1., 0., "", false); N];
    let mut i = 0;
    while i < N {
        p[i] = ParamSpec::new(
            i as u32,
            if i < 9 { names[i] } else { shared[i - 9] },
            if i < 9 { "Voice" } else { "Performance" },
            0.,
            1.,
            defaults[i],
            "",
            i < 9 && tabs,
        );
        i += 1;
    }
    p
}
macro_rules! design {
    ($id:literal,$name:literal,$labels:expr,$patches:expr,$tabs:expr,$a:expr,$b:expr,$c:expr) => {
        Design {
            id: concat!("org.symp.", $id),
            name: concat!("SYMP ", $name),
            patches: $patches,
            specs: controls($labels, $a, $tabs),
            banks: [$a, $b, $c],
        }
    };
}
static DESIGNS: [Design; 7] = [
    design!(
        "flywheel",
        "Flywheel",
        ["16 ft", "5 1/3 ft", "8 ft", "4 ft", "2 2/3 ft", "2 ft", "1 3/5 ft", "1 1/3 ft", "1 ft"],
        ["Midnight Trio", "Chapel Swell", "Full Console"],
        false,
        [1., 1., 1., 0., 0., 0., 0., 0., 0., 0., 0.05, 0.28, 0.33, 0.75],
        [0.6, 0., 1., 0.7, 0., 0.4, 0., 0.2, 0.1, 0.08, 0.25, 0.65, 0.12, 0.72],
        [1., 1., 1., 1., 1., 1., 1., 1., 1., 0., 0.04, 0.94, 0.55, 0.5]
    ),
    design!(
        "boardwalk",
        "Boardwalk",
        ["16 ft", "8 ft", "4 ft", "Mutation", "Reed", "Flute", "Bass", "Edge", "Leakage"],
        ["Promenade", "Bright Room", "Sundown"],
        false,
        [0.4, 1., 0.8, 0.5, 0.75, 0.5, 0.15, 0.6, 0.05, 0.02, 0.04, 0.6, 0.3, 0.74],
        [0., 1., 1., 0.9, 1., 0.2, 0., 1., 0.1, 0., 0.08, 0.8, 0.45, 0.64],
        [0.6, 1., 0.3, 0., 0.1, 1., 0.4, 0.2, 0., 0.12, 0.2, 0.25, 0.12, 0.7]
    ),
    design!(
        "arcade",
        "Arcade",
        [
            "Bass 16",
            "Flute 8",
            "Oboe 8",
            "Strings 8",
            "Flute 4",
            "Piccolo 2",
            "Fifth",
            "Bright",
            "Boost"
        ],
        ["Night Bus", "Neon Reeds", "Soft Stops"],
        true,
        [1., 1., 1., 0., 1., 0., 0., 1., 0., 0.01, 0.04, 0.65, 0.28, 0.76],
        [0., 0., 1., 1., 1., 1., 1., 1., 1., 0., 0.02, 0.8, 0.32, 0.56],
        [1., 1., 0., 0., 1., 0., 0., 0., 0., 0.07, 0.18, 0.33, 0.22, 0.8]
    ),
    design!(
        "gossamer",
        "Gossamer",
        [
            "Contra",
            "Cello",
            "Viola",
            "Violin",
            "Trumpet",
            "Horn",
            "Brilliance",
            "Slow depth",
            "Fast depth"
        ],
        ["Silver Thread", "Low Section", "Brass and Silk"],
        false,
        [0.3, 0.6, 0.9, 0.8, 0., 0., 0.55, 0.85, 0.65, 0.44, 0.58, 0.78, 0.16, 0.72],
        [1., 0.9, 0.52, 0.05, 0., 0.3, 0.25, 0.65, 0.48, 0.6, 0.72, 0.68, 0.12, 0.7],
        [0.2, 0., 0.65, 0.4, 1., 0.75, 0.92, 0.7, 0.45, 0.12, 0.38, 0.55, 0.33, 0.7]
    ),
    design!(
        "kink",
        "Kink",
        [
            "Bend A",
            "Bend B",
            "Line mix",
            "Detune",
            "DCW envelope",
            "DCW decay",
            "Sub",
            "Octave B",
            "Velocity depth"
        ],
        ["Glass Wire", "Bite", "Twin Lines"],
        false,
        [0.18, 0.55, 0.45, 0.45, 0.84, 0.37, 0., 1., 0.85, 0.01, 0.3, 0.16, 0.14, 0.7],
        [0.62, 0.42, 0.64, 0.3, 0.43, 0.21, 0.45, 0., 0.75, 0., 0.15, 0.07, 0.42, 0.65],
        [0.25, 0.75, 0.55, 0.8, 0.22, 0.78, 0.12, 0., 0.38, 0.32, 0.62, 0.7, 0.18, 0.7]
    ),
    design!(
        "sparrow",
        "Sparrow",
        [
            "Hammer",
            "Pickup distance",
            "Pickup bias",
            "Reed decay",
            "Bell",
            "Upper mode",
            "Damping",
            "Cabinet",
            "Bark"
        ],
        ["Velvet Reed", "Hot Lugs", "Quiet Hammers"],
        false,
        [0.62, 0.32, 0.4, 0.58, 0.58, 0.43, 0.3, 0.64, 0.76, 0.02, 0.14, 0.21, 0.31, 0.8],
        [0.95, 0.15, 0.74, 0.5, 0.72, 0.55, 0.25, 0.8, 1., 0., 0.07, 0.38, 0.48, 0.72],
        [0.3, 0.7, 0.2, 0.76, 0.22, 0.14, 0.6, 0.3, 0.21, 0.04, 0.28, 0.48, 0.18, 0.84]
    ),
    design!(
        "tangent",
        "Tangent",
        [
            "Strike point",
            "Neck pickup",
            "Bridge pickup",
            "Pickup polarity",
            "String decay",
            "Hardness",
            "Damper",
            "Stiffness",
            "Tone"
        ],
        ["Bristle", "Wire Funk", "Hushed"],
        false,
        [0.22, 0.86, 0.65, 0., 0.6, 0.68, 0.28, 0.31, 0.62, 0., 0.06, 0.04, 0.24, 0.82],
        [0.08, 0.56, 1., 1., 0.42, 0.92, 0.44, 0.35, 0.95, 0., 0.04, 0.24, 0.56, 0.8],
        [0.6, 1., 0.32, 0., 0.3, 0.24, 0.78, 0.21, 0.42, 0.02, 0.08, 0.31, 0.2, 0.82]
    ),
];

#[derive(Default, Clone, Copy)]
struct Voice {
    note: u8,
    held: bool,
    sustained: bool,
    age: u64,
    hz: f32,
    env: f32,
    vel: f32,
    p: f32,
    q: f32,
    transient: f32,
    modes: [f32; 12],
    amplitude: [f32; 12],
    dc: f32,
}
pub struct Registers {
    model: Model,
    sr: f32,
    voices: [Voice; 16],
    age: u64,
    sine: [f32; 2049],
    target: [f32; N],
    p: [f32; N],
    ring: [f32; 4096],
    write: usize,
    rotor: f32,
    slow: f32,
    fast: f32,
    speed: f32,
    low: f32,
    high: f32,
    wheel: f32,
    bend: f32,
    pressure: f32,
    pedal: bool,
    volume: f32,
    expression: f32,
    level: f32,
}
impl Registers {
    pub fn new(sr: f32, model: Model) -> Self {
        let p = DESIGNS[model as usize].banks[0];
        Self {
            model,
            sr: sr.clamp(16_000., 192_000.),
            voices: [Voice::default(); 16],
            age: 0,
            sine: core::array::from_fn(|i| (TAU * i as f32 / 2048.).sin()),
            target: p,
            p,
            ring: [0.; 4096],
            write: 0,
            rotor: 0.,
            slow: 0.,
            fast: 0.,
            speed: 0.75,
            low: 0.,
            high: 0.,
            wheel: 0.,
            bend: 0.,
            pressure: 0.,
            pedal: false,
            volume: 1.,
            expression: 1.,
            level: 1.,
        }
    }
    fn design(&self) -> &'static Design {
        &DESIGNS[self.model as usize]
    }
    fn event(&mut self, e: Event) {
        #[allow(unreachable_patterns)]
        match e {
            Event::NoteOn { note, velocity } if velocity > 0. => {
                let slot = self
                    .voices
                    .iter()
                    .position(|v| v.held && v.note == note)
                    .or_else(|| self.voices.iter().position(|v| v.age == 0))
                    .unwrap_or_else(|| {
                        self.voices
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, v)| (v.held, v.age))
                            .unwrap()
                            .0
                    });
                self.age += 1;
                let old = self.voices[slot];
                let p = if old.note == note { old.p } else { 0. };
                self.voices[slot] = Voice {
                    note,
                    held: true,
                    sustained: false,
                    age: self.age,
                    hz: symp_model::midi_note_to_hz(note as f32 + self.bend),
                    env: if old.note == note { old.env } else { 0. },
                    vel: velocity.min(1.),
                    p,
                    q: p,
                    transient: 1.,
                    modes: [0.; 12],
                    amplitude: [1.; 12],
                    dc: 0.,
                };
            }
            Event::NoteOff { note } | Event::NoteOn { note, .. } => {
                for v in &mut self.voices {
                    if v.note == note && v.held {
                        v.sustained = self.pedal;
                        v.held = false;
                    }
                }
            }
            Event::ControlChange { cc, value } => match cc {
                1 => self.wheel = value.clamp(0., 1.),
                7 => self.volume = value.clamp(0., 1.),
                11 => self.expression = value.clamp(0., 1.),
                64 => {
                    self.pedal = value >= 0.5;
                    if !self.pedal {
                        for v in &mut self.voices {
                            v.sustained = false;
                        }
                    }
                }
                120 => {
                    self.voices.fill(Voice::default());
                    self.ring.fill(0.);
                    self.low = 0.;
                    self.high = 0.;
                }
                123 => {
                    self.pedal = false;
                    for v in &mut self.voices {
                        v.sustained = false;
                        v.held = false;
                    }
                }
                20..=28 => self.set_param((cc - 20) as u32, value),
                _ => {}
            },
            Event::PitchBend { semitones } => {
                self.bend = semitones.clamp(-48., 48.);
                for v in &mut self.voices {
                    v.hz = symp_model::midi_note_to_hz(v.note as f32 + self.bend);
                }
            }
            Event::ChannelPressure { pressure } => self.pressure = pressure.clamp(0., 1.),
            Event::ParamSet { id, norm } => self.set_param(id as u32, norm),
            _ => {}
        }
    }
    fn tap(&self, ms: f32) -> f32 {
        let d = ms * self.sr * 0.001;
        let i = self.write.wrapping_sub(d as usize) & 4095;
        let a = self.ring[i];
        a + (self.ring[i.wrapping_sub(1) & 4095] - a) * d.fract()
    }
    fn tick(&mut self) -> (f32, f32) {
        let dt = 1. / self.sr;
        for (x, t) in self.p.iter_mut().zip(self.target) {
            *x += (t - *x) * (250. * dt);
        }
        let p = &self.p;
        let motion = (p[11] + self.wheel * 0.7 + self.pressure * 0.25).min(1.);
        self.speed += ((0.75 + motion * 5.6) - self.speed) * (dt * 2.1);
        self.rotor = (self.rotor + dt * self.speed).fract();
        self.slow = (self.slow + dt * 0.63).fract();
        self.fast = (self.fast + dt * 6.1).fract();
        let sin = |ph: f32| {
            let phase = ph.fract() * 2048.;
            let k = phase as usize;
            self.sine[k] + (self.sine[k + 1] - self.sine[k]) * phase.fract()
        };
        let attack = dt / (0.0008 + 0.48 * p[9] * p[9]);
        let release = dt / (0.002 + 0.89 * p[10] * p[10]);
        let mut sum = 0.;
        for v in &mut self.voices {
            if v.age == 0 {
                continue;
            }
            if v.held || v.sustained {
                v.env += (1. - v.env) * attack;
            } else {
                v.env *= 1. - release;
                if v.env < 0.00001 {
                    *v = Voice::default();
                    continue;
                }
            }
            let step = (v.hz * dt).min(0.49);
            v.p = (v.p + step * 0.5).fract();
            let t = v.p * 2.;
            let h = |ratio: f32| sin(t * ratio) * ((0.48 - step * ratio) * 24.).clamp(0., 1.);
            let tone = match self.model {
                Wheel => {
                    let mut x = 0.;
                    for (j, r) in [0.5, 1.5, 1., 2., 3., 4., 5., 6., 8.]
                        .into_iter()
                        .enumerate()
                    {
                        x += p[j] * p[j] * h(r);
                    }
                    0.33 * x + 0.18 * h(3.) * v.transient
                }
                Bars => {
                    let rank = |r: f32| {
                        (p[5] + p[4]) * h(r)
                            + p[4] * (0.33 * h(3. * r) + 0.2 * h(5. * r) + 0.14 * p[7] * h(7. * r))
                    };
                    0.36 * (p[0] * rank(0.5)
                        + p[1] * rank(1.)
                        + p[2] * rank(2.)
                        + 0.55 * p[3] * (rank(3.) + 0.7 * rank(4.))
                        + p[6] * h(0.5)
                        + 0.08 * p[8] * h(6.))
                }
                Tabs => {
                    let reed = h(1.) + 0.65 * h(3.) + 0.38 * h(5.) + 0.22 * h(7.);
                    let string = h(1.) - 0.5 * h(2.) + 0.33 * h(3.) - 0.25 * h(4.) + 0.2 * h(5.);
                    0.29 * (1. + 0.45 * p[8])
                        * (p[0] * h(0.5)
                            + p[1] * h(1.)
                            + p[2] * reed
                            + p[3] * string
                            + p[4] * h(2.)
                            + p[5] * h(4.)
                            + p[6] * h(3.)
                            + p[7] * 0.22 * (h(6.) + h(8.)))
                }
                Strings => {
                    let saw = |r: f32| {
                        let mut x = h(r);
                        for n in 2..=12 {
                            x += p[6] * h(r * n as f32) / n as f32;
                        }
                        x
                    };
                    0.36 * (p[0] * saw(0.5)
                        + p[1] * (h(1.) + 0.32 * h(2.))
                        + p[2] * saw(1.)
                        + p[3] * saw(2.)
                        + p[4] * (h(1.) - 0.7 * h(2.) + 0.4 * h(3.))
                        + p[5] * (h(1.) + 0.25 * h(3.)))
                }
                Reed => {
                    // Flexural modes of a clamped reed. The pickup sees
                    // asymmetric plate spacing, then a DC-blocking coupler.
                    let mut x = 0.;
                    let hardness = p[0] * v.vel;
                    for (i, ratio) in [1., 6.267, 17.55].into_iter().enumerate() {
                        let inc = step * ratio;
                        v.modes[i] = (v.modes[i] + inc).fract();
                        let weight = [1., 0.47 * p[4] * hardness, 0.25 * p[5] * hardness][i];
                        let loss = [1. / (0.25 + p[3] * 2.6), 8. + 21. * p[6], 19. + 50. * p[6]][i];
                        v.amplitude[i] *= 1. - dt * loss;
                        x += weight
                            * v.amplitude[i]
                            * sin(v.modes[i])
                            * ((0.48 - inc) * 20.).clamp(0., 1.);
                    }
                    let displacement = x * v.vel * (0.72 + 0.28 * p[0]);
                    let curvature = 0.44 * (1. - p[1]) * p[2] * (1. - step * 6.).max(0.);
                    let pickup = displacement / (1. - curvature * displacement).max(0.4);
                    v.dc += (pickup - v.dc) * dt * 95.;
                    let bark = 1. + p[8] * hardness * 2.5;
                    ((pickup - v.dc) * bark).tanh() / bark.sqrt()
                }
                Clav => {
                    // Strike and pickups sample different points of each
                    // standing mode. Reverse one coil to move spectral nulls.
                    let mut x = 0.;
                    for j in 0..12 {
                        let n = (j + 1) as f32;
                        let inc = step * n * (1. + 0.00005 * p[7] * (n * n - 1.));
                        if inc > 0.49 {
                            break;
                        }
                        let attack = sin(n * (0.033 + 0.157 * p[0]));
                        let pickup =
                            p[1] * sin(n * 0.143) + p[2] * (1. - 2. * p[3]) * sin(n * 0.047);
                        let loss =
                            1. / (0.15 + 2. * p[4]) + p[6] * 5. + (0.06 + 0.16 * p[6]) * n * n;
                        v.amplitude[j] *= 1. - dt * loss;
                        v.modes[j] = (v.modes[j] + inc).fract();
                        let tilt = 1. + (1. - v.vel * p[5]) * (n - 1.) * 0.27;
                        x += attack
                            * pickup
                            * sin(v.modes[j])
                            * v.amplitude[j]
                            * ((0.48 - inc) * 30.).clamp(0., 1.)
                            / (n * tilt);
                    }
                    x * v.vel * 1.8
                }
                Phase => {
                    // Two phase-distorted cosine lines. The bend breakpoint moves
                    // toward the centre at high pitch to limit folded harmonics.
                    let step_b = (step * (1. + p[7]) * (1. + 0.008 * p[3])).min(0.48);
                    v.q = (v.q + step_b).fract();
                    let env = p[4] * v.transient * (1. - p[8] * (1. - v.vel));
                    let pd = |phase: f32, slope: f32, inc: f32| {
                        let pivot = 0.5 - 0.46 * (slope + env).min(1.) * (1. - inc * 8.).max(0.);
                        let sample = |x: f32| {
                            sin(0.25
                                + if x < pivot {
                                    0.5 * x / pivot
                                } else {
                                    0.5 + 0.5 * (x - pivot) / (1. - pivot)
                                })
                        };
                        0.5 * (sample(phase) + sample((phase + 0.5 * inc).fract()))
                    };
                    ((1. - p[2]) * pd(t.fract(), p[0], step)
                        + p[2] * pd(v.q, p[1], step_b)
                        + p[6] * 0.5 * h(0.5))
                        * v.vel
                }
            };
            sum += v.env * tone;
            v.transient *= 1.
                - dt / (if self.model == Phase {
                    0.018 + 1.25 * p[5] * p[5]
                } else {
                    0.068
                });
            if v.transient < 1e-12 {
                v.transient = 0.;
            }
        }
        let gain = 1. + p[12] * 3.;
        let dry = (sum * gain * 0.38).tanh() / gain.sqrt();
        let cutoff = if self.model == Reed {
            1100. + 5300. * p[7]
        } else if self.model == Clav {
            900. + 8000. * p[8]
        } else if self.model == Tabs {
            1200. + 5200. * p[7]
        } else {
            6800.
        };
        self.low += (dry - self.low) * (TAU * cutoff * dt / (1. + TAU * cutoff * dt));
        self.high += (self.low - self.high) * (TAU * 720. * dt / (1. + TAU * 720. * dt));
        self.ring[self.write] = self.low;
        let (l, r) = match self.model {
            Reed => {
                let tremolo = self.low * 0.65 * sin(self.fast);
                (self.low + tremolo, self.low - tremolo)
            }
            Wheel => {
                let horn = sin(self.rotor);
                let drum = sin(self.slow);
                let side = |k: f32| {
                    self.tap(2.4 + k * 0.34 * horn) * (1. + 0.37 * k * horn)
                        + self.high * k * (0.12 * drum - 0.37 * horn)
                };
                (side(1.), side(-1.))
            }
            Strings => {
                // Three BBD taps with 120 degree offsets at both modulation rates.
                let tap = |k: f32| {
                    self.tap(
                        7.5 + 2.5 * p[7] * sin(self.slow + k)
                            + 0.46 * p[8] * sin(self.fast + 2. * k),
                    )
                };
                let (a, b, c) = (tap(0.), tap(1. / 3.), tap(2. / 3.));
                ((a + 0.5 * b) / 1.5, (c + 0.5 * b) / 1.5)
            }
            _ => {
                let vib = sin(self.fast);
                (self.tap(3.8 + 0.46 * vib), self.tap(3.8 - 0.46 * vib))
            }
        };
        self.write = (self.write + 1) & 4095;
        self.level += (self.volume * self.expression - self.level) * 250. * dt;
        let out =
            |wet: f32| ((self.low + motion * (wet - self.low)) * p[13] * self.level * 1.55).tanh();
        (out(l), out(r))
    }
}
impl SympInstrument for Registers {
    fn instrument_id(&self) -> &'static str {
        self.design().id
    }
    fn display_name(&self) -> &'static str {
        self.design().name
    }
    fn category(&self) -> &'static str {
        if self.model == Phase {
            "Synth"
        } else {
            "Keys"
        }
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &self.design().specs
    }
    fn get_param(&self, id: u32) -> f32 {
        self.target.get(id as usize).copied().unwrap_or(0.)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = self.design().specs.get(id as usize) {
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
            name: self.design().patches[index],
            category: self.category(),
            author: "SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        self.target = self.design().banks[index.min(2)];
        if self.age == 0 {
            self.p = self.target;
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(16_000., 192_000.);
        self.reset();
    }
    fn reset(&mut self) {
        self.voices.fill(Voice::default());
        self.age = 0;
        self.p = self.target;
        self.ring.fill(0.);
        self.write = 0;
        self.rotor = 0.;
        self.slow = 0.;
        self.fast = 0.;
        self.speed = 0.75;
        self.low = 0.;
        self.high = 0.;
        self.bend = 0.;
        self.pressure = 0.;
        self.wheel = 0.;
        self.pedal = false;
        self.volume = 1.;
        self.expression = 1.;
        self.level = 1.;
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
    const MODELS: [Model; 7] = [Wheel, Bars, Tabs, Strings, Phase, Reed, Clav];
    #[test]
    fn banks_are_audible_and_reset_repeatably() {
        for model in MODELS {
            let mut engine = Registers::new(48000., model);
            for rate in [16000., 44100., 48000., 96000., 192000.] {
                for patch in 0..3 {
                    engine.set_sample_rate(rate);
                    engine.load_preset(patch);
                    let play = |s: &mut Registers| {
                        let (mut l, mut r) = ([0.; 4096], [0.; 4096]);
                        let events = [
                            SympEvent {
                                sample_offset: 64,
                                kind: Event::NoteOn {
                                    note: 60,
                                    velocity: 0.88,
                                },
                            },
                            SympEvent {
                                sample_offset: 1350,
                                kind: Event::ControlChange { cc: 1, value: 0.65 },
                            },
                            SympEvent {
                                sample_offset: 2048,
                                kind: Event::PitchBend { semitones: 2. },
                            },
                        ];
                        s.process(&events, &mut l, &mut r);
                        assert!(l[..64].iter().all(|v| *v == 0.));
                        assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.));
                        assert!(l.iter().any(|v| v.abs() > 0.0001));
                        l
                    };
                    let a = play(&mut engine);
                    engine.reset();
                    assert_eq!(a, play(&mut engine));
                }
            }
        }
    }
    #[test]
    fn channel_volume_and_panic() {
        for model in MODELS {
            let mut s = Registers::new(48000., model);
            s.event(Event::NoteOn {
                note: 69,
                velocity: 1.,
            });
            s.event(Event::ControlChange { cc: 7, value: 0. });
            for _ in 0..4000 {
                s.tick();
            }
            assert!(s.tick().0.abs() < 1e-6);
            s.event(Event::ControlChange { cc: 120, value: 0. });
            for _ in 0..4096 {
                assert_eq!(s.tick(), (0., 0.));
            }
        }
    }
    #[test]
    fn electric_keys_decay_and_keep_mono_body() {
        for model in [Reed, Clav] {
            let mut s = Registers::new(48000., model);
            s.set_param(11, 1.);
            s.event(Event::NoteOn {
                note: 60,
                velocity: 0.85,
            });
            let mut energy = [0.; 2];
            for i in 0..48000 {
                let (l, r) = s.tick();
                if i < 4800 || i >= 43200 {
                    energy[usize::from(i >= 43200)] += (l + r) * (l + r);
                }
            }
            assert!(energy[0] > 1. && energy[1] < energy[0]);
        }
    }

    #[test]
    fn isolated_eight_foot_drawbar_sounds_at_requested_frequency() {
        let mut s = Registers::new(48000., Wheel);
        for id in 0..14 {
            s.set_param(id, 0.);
        }
        s.set_param(2, 1.);
        s.set_param(13, 0.8);
        s.reset();
        s.event(Event::NoteOn {
            note: 69,
            velocity: 1.,
        });
        let mut previous = 0.;
        let mut crossings = 0;
        for i in 0..48000 {
            let sample = s.tick().0;
            if i >= 24000 && previous < 0. && sample >= 0. {
                crossings += 1;
            }
            previous = sample;
        }
        assert_eq!(crossings, 220);
    }
}
