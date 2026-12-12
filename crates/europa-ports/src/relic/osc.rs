// SPDX-License-Identifier: GPL-3.0-or-later
//! Relic oscillators: ports of MockbaModular `CZOsc` and its fixed-wave variants (phase
//! distortion in the style of mid-80s Japanese home synths: saw, square, pulse, double sine,
//! saw-pulse and three resonant waves) and `MaugOsc` with its fixed variants (vintage
//! curved triangle, shark, saw, three pulse widths, inverted saw; minBLEP-corrected).
//! Polyphonic (blocks of four lanes, as upstream).
//!
//! Kept from upstream: only the first block of four voices gets the analog detune spread; the
//! fixed-wave pulse modules keep the last pulse width when switched (setWave's default case is
//! a no-op).

use alloc::sync::Arc;

use super::{detune4, fmax4, fmin4, fmod4, mm_cos4, origin, quadratic_bipolar, sgn4};
use crate::dsp::minblep::MinBlepGenerator;
use crate::dsp::{exp2_taylor5, FREQ_C4, FREQ_SEMITONE};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const M_2PI: f32 = 6.28318530717958647692;

#[inline]
fn set_pitch(pitch: f32, detune: f32) -> f32 {
    FREQ_C4 * exp2_taylor5(pitch + 30.0) / 1073741824.0 * (1.0 + detune * 1.0)
}

#[inline]
fn clamp4(x: f32, lo: f32, hi: f32) -> f32 {
    // simd::clamp = fmin(fmax(x, lo), hi)
    fmin4(fmax4(x, lo), hi)
}

// ---------------------------------------------------------------------------------------------
// Phase-distortion oscillators (CZOsc family)

fn cz_wave(wave: i32, phase: f32, shape: f32) -> f32 {
    match wave {
        0 => {
            let a = 0.5 - shape / 2.0;
            let b = phase * ((0.5 - a) / a);
            let c = (-phase + 1.0) * ((0.5 - a) / (1.0 - a));
            let d = phase + fmin4(b, c);
            mm_cos4(d * M_2PI)
        }
        1 => {
            let a = sgn4(0.5 - phase);
            let b = fmod4(2.0 * phase, 1.0);
            let c = (1.0 - b) * (shape / (1.0 - shape));
            let d = 0.5 * (b - fmin4(b, c));
            mm_cos4(d * M_2PI) * a
        }
        2 => {
            let a = (1.0 - phase) / (1.0 - shape);
            let b = 1.0 - a;
            let c = fmax4(b, 0.0);
            let d = fmin4(a, c);
            mm_cos4(d * M_2PI)
        }
        3 => {
            let a = 0.5 - (shape * 0.5);
            let b = phase * ((0.5 - a) / a);
            let c = (1.0 - phase) * ((0.5 - a) / (1.0 - a));
            let d = phase + fmin4(b, c);
            mm_cos4(2.0 * d * M_2PI)
        }
        4 => {
            let a = -2.0 * phase + 2.0;
            let b = (1.0 - a) * (shape / (1.0 - shape));
            let c = 0.5 * (a - fmin4(a, b));
            let d = fmin4(c, phase);
            mm_cos4(d * M_2PI)
        }
        5 => {
            let a = 1.0 - phase;
            let b = phase * (0.0625 + shape) * 16.0;
            mm_cos4(b * M_2PI) * a + phase
        }
        6 => {
            let a = 2.0 * phase;
            let b = 2.0 - a;
            let c = fmin4(a, b);
            let d = fmod4(phase * (0.0625 + shape) * 16.0, 1.0);
            mm_cos4(d * M_2PI) * c + (1.0 - c)
        }
        7 => {
            let a = 2.0 - 2.0 * phase;
            let b = fmin4(a, 1.0);
            let c = phase * (0.0625 + shape) * 16.0;
            mm_cos4(c * M_2PI) * b + (1.0 - b)
        }
        _ => 0.0,
    }
}

struct CzKind {
    /// Fixed wave, or -1 for the selectable `CZOsc`.
    wave: i32,
    lfo: bool,
    /// Has the "DC block" menu option (resonant waves).
    dc_block: bool,
}

static CZ_KINDS: [CzKind; 9] = [
    CzKind { wave: -1, lfo: true, dc_block: false },
    CzKind { wave: 0, lfo: true, dc_block: false },
    CzKind { wave: 1, lfo: true, dc_block: false },
    CzKind { wave: 2, lfo: true, dc_block: false },
    CzKind { wave: 3, lfo: false, dc_block: false },
    CzKind { wave: 4, lfo: false, dc_block: false },
    CzKind { wave: 5, lfo: false, dc_block: true },
    CzKind { wave: 6, lfo: false, dc_block: true },
    CzKind { wave: 7, lfo: false, dc_block: true },
];

const CZ_WAVES: &[&str] = &["Saw", "Square", "Pulse", "Double sine", "Saw-pulse", "Reso 1", "Reso 2", "Reso 3"];
const ON_OFF: &[&str] = &["Off", "On"];

const P_FREQ: ParamSpec = ParamSpec::knob("Frequency", -54.0, 54.0, 0.0).unit(" Hz", FREQ_SEMITONE, FREQ_C4, 0.0);
const P_LFO: ParamSpec = ParamSpec::switch("LFO mode", 0.0, 1.0, 0.0, ON_OFF);
const P_SHAPE: ParamSpec = ParamSpec::knob("Shape", 0.0, 1.0, 0.0);

static CZ_P_SELECT: [ParamSpec; 5] = [
    ParamSpec::switch("Wave", 0.0, 7.0, 0.0, CZ_WAVES),
    P_LFO,
    P_FREQ,
    ParamSpec::knob("Fine frequency / LFO offset", -1.0, 1.0, 0.0),
    P_SHAPE,
];
static CZ_P_LFO: [ParamSpec; 4] = [P_LFO, P_FREQ, ParamSpec::knob("Fine frequency", -1.0, 1.0, 0.0), P_SHAPE];
static CZ_P_LFO_OFS: [ParamSpec; 4] = [P_LFO, P_FREQ, ParamSpec::knob("Fine frequency / LFO offset", -1.0, 1.0, 0.0), P_SHAPE];
static CZ_P_PLAIN: [ParamSpec; 3] = [P_FREQ, ParamSpec::knob("Fine frequency", -1.0, 1.0, 0.0), P_SHAPE];
static CZ_IN: [&str; 2] = ["Pitch (V/oct)", "Shape CV"];
static WAVE_OUT: [&str; 1] = ["Wave"];

macro_rules! cz_spec {
    ($name:ident, $id:literal, $title:literal, $desc:literal, $model:literal, $p:expr) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Relic",
            description: $desc,
            tags: &["oscillator", "vco", "lfo", "polyphonic"],
            hp: 3,
            params: $p,
            inputs: &CZ_IN,
            outputs: &WAVE_OUT,
            lights: 0,
            origin: Origin { model: $model, ..origin("") },
        };
    };
}

cz_spec!(PHASE_SPEC, "europa.relic.phase", "Relic Phase", "Phase-distortion oscillator with eight selectable waves and a shape control", "CZOsc", &CZ_P_SELECT);
cz_spec!(PHASE_SAW_SPEC, "europa.relic.phase_saw", "Relic Phase Saw", "Phase-distortion saw (sine to saw by shape)", "CZSaw", &CZ_P_LFO_OFS);
cz_spec!(PHASE_SQUARE_SPEC, "europa.relic.phase_square", "Relic Phase Square", "Phase-distortion square (sine to square by shape)", "CZSquare", &CZ_P_LFO);
cz_spec!(PHASE_PULSE_SPEC, "europa.relic.phase_pulse", "Relic Phase Pulse", "Phase-distortion pulse", "CZPulse", &CZ_P_LFO);
cz_spec!(PHASE_DOUBLE_SINE_SPEC, "europa.relic.phase_double_sine", "Relic Phase Double Sine", "Phase-distortion double sine", "CZDblSine", &CZ_P_PLAIN);
cz_spec!(PHASE_SAW_PULSE_SPEC, "europa.relic.phase_saw_pulse", "Relic Phase Saw-Pulse", "Phase-distortion saw-pulse", "CZSawPulse", &CZ_P_PLAIN);
cz_spec!(PHASE_RESO1_SPEC, "europa.relic.phase_reso1", "Relic Phase Reso Saw", "Resonant phase-distortion wave, saw window", "CZReso1", &CZ_P_PLAIN);
cz_spec!(PHASE_RESO2_SPEC, "europa.relic.phase_reso2", "Relic Phase Reso Triangle", "Resonant phase-distortion wave, triangle window", "CZReso2", &CZ_P_PLAIN);
cz_spec!(PHASE_RESO3_SPEC, "europa.relic.phase_reso3", "Relic Phase Reso Trapezoid", "Resonant phase-distortion wave, trapezoid window", "CZReso3", &CZ_P_PLAIN);

static CZ_SPECS: [&ModuleSpec; 9] = [
    &PHASE_SPEC, &PHASE_SAW_SPEC, &PHASE_SQUARE_SPEC, &PHASE_PULSE_SPEC, &PHASE_DOUBLE_SINE_SPEC,
    &PHASE_SAW_PULSE_SPEC, &PHASE_RESO1_SPEC, &PHASE_RESO2_SPEC, &PHASE_RESO3_SPEC,
];

pub type Phase = Cz<0>;
pub type PhaseSaw = Cz<1>;
pub type PhaseSquare = Cz<2>;
pub type PhasePulse = Cz<3>;
pub type PhaseDoubleSine = Cz<4>;
pub type PhaseSawPulse = Cz<5>;
pub type PhaseReso1 = Cz<6>;
pub type PhaseReso2 = Cz<7>;
pub type PhaseReso3 = Cz<8>;

pub struct Cz<const K: usize> {
    phase: [f32; 16],
    detune: [f32; 4],
    dc_x: [f32; 16],
    dc_y: [f32; 16],
    /// DC blocker on (resonant waves' menu option).
    pub dc_block: bool,
}

impl<const K: usize> Default for Cz<K> {
    fn default() -> Self {
        // Upstream onAdd: osc->init() (first block only).
        Cz { phase: [0.0; 16], detune: detune4(), dc_x: [0.0; 16], dc_y: [0.0; 16], dc_block: false }
    }
}

impl<const K: usize> RackModule for Cz<K> {
    fn spec(&self) -> &'static ModuleSpec {
        CZ_SPECS[K]
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.detune = detune4();
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        if CZ_KINDS[K].dc_block {
            Some(serde_json::json!({ "dcBlock": self.dc_block as i64 }))
        } else {
            None
        }
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if CZ_KINDS[K].dc_block {
            if let Some(v) = super::json_int_flag(j, "dcBlock") {
                self.dc_block = v;
            }
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let kind = &CZ_KINDS[K];
        let mut p = 0;
        let wave = if kind.wave < 0 {
            p += 1;
            io.params[0] as i32
        } else {
            kind.wave
        };
        let lfo = if kind.lfo {
            p += 1;
            io.params[p - 1]
        } else {
            0.0
        };
        let (freq_p, fine_p, shape_p) = (io.params[p], io.params[p + 1], io.params[p + 2]);
        let mut freq_param = freq_p / 12.0;
        if lfo != 0.0 {
            freq_param = (freq_param * 2.0) - 5.0;
        }
        freq_param += quadratic_bipolar(fine_p) * 3.0 / 12.0;
        let channels = io.inputs[0].channels().max(1);
        let mods = io.inputs[1].is_connected();
        let off = lfo * fine_p * 5.0;
        let mut c = 0;
        while c < channels {
            for k in 0..4 {
                let ch = c + k;
                let pitch = freq_param + io.inputs[0].voltages[ch];
                let detune = if c == 0 { self.detune[k] } else { 0.0 };
                let freq = set_pitch(pitch, detune);
                let mut shape = shape_p;
                if mods {
                    shape *= io.inputs[1].voltages[ch] / 10.0;
                }
                let shape = clamp4(shape, 0.01, 0.99);
                let dp = clamp4(freq * args.sample_time, 1e-6, 0.35);
                let mut ph = self.phase[ch] + dp;
                ph -= libm::floorf(ph);
                self.phase[ch] = ph;
                let mut o = cz_wave(wave, ph, shape);
                if kind.dc_block && self.dc_block {
                    let y = o - self.dc_x[ch] + 0.995 * self.dc_y[ch];
                    self.dc_x[ch] = o;
                    self.dc_y[ch] = y;
                    o = y;
                }
                io.outputs[0].voltages[ch] = 5.0 * o + if kind.lfo { off } else { 0.0 };
            }
            c += 4;
        }
        io.outputs[0].set_channels(channels);
    }
}

// ---------------------------------------------------------------------------------------------
// Vintage oscillators (MaugOsc family)

#[inline]
fn exp_curve(x: f32) -> f32 {
    // expCurve(x, EXP_FACTOR = -4)
    (3.0 + x * ((-13.0 - -4.0) + 5.0 * x)) / (3.0 + (2.0 + -4.0) * x)
}

struct MaugBlock {
    phase: [f32; 4],
    pulse_width: [f32; 4],
    sqr_x: [f32; 4],
    sqr_y: [f32; 4],
    saw_blep: [MinBlepGenerator; 4],
    sqr_blep: [MinBlepGenerator; 4],
    saw: [f32; 4],
    sqr: [f32; 4],
    tri: [f32; 4],
    shark: [f32; 4],
}

impl MaugBlock {
    fn new(imp: &Arc<[f32]>) -> Self {
        let g = || MinBlepGenerator::with_impulse(16, 16, imp.clone());
        MaugBlock {
            phase: [0.0; 4],
            pulse_width: [0.5; 4],
            sqr_x: [0.0; 4],
            sqr_y: [0.0; 4],
            saw_blep: [g(), g(), g(), g()],
            sqr_blep: [g(), g(), g(), g()],
            saw: [0.0; 4],
            sqr: [0.0; 4],
            tri: [0.0; 4],
            shark: [0.0; 4],
        }
    }
    fn out(&self, wave: i32, k: usize) -> f32 {
        match wave {
            0 => self.tri[k],
            1 => self.shark[k],
            2 => self.saw[k],
            3 => self.sqr[k],
            4 => self.sqr[k] - 0.4,
            5 => self.sqr[k] - 0.6,
            6 => -self.saw[k],
            _ => 0.0,
        }
    }
}

struct MaugKind {
    wave: i32,
}

static MAUG_KINDS: [MaugKind; 8] = [
    MaugKind { wave: -1 },
    MaugKind { wave: 0 },
    MaugKind { wave: 1 },
    MaugKind { wave: 2 },
    MaugKind { wave: 6 },
    MaugKind { wave: 3 },
    MaugKind { wave: 4 },
    MaugKind { wave: 5 },
];

const MAUG_WAVES: &[&str] = &["Triangle", "Shark", "Saw", "Square 48%", "Square 29%", "Square 17%", "Inverted saw"];
static MAUG_P_SELECT: [ParamSpec; 4] =
    [ParamSpec::switch("Wave", 0.0, 6.0, 0.0, MAUG_WAVES), P_LFO, P_FREQ, ParamSpec::knob("Fine frequency / LFO offset", -1.0, 1.0, 0.0)];
static MAUG_P: [ParamSpec; 3] = [P_LFO, P_FREQ, ParamSpec::knob("Fine frequency / LFO offset", -1.0, 1.0, 0.0)];
static MAUG_IN: [&str; 1] = ["Pitch (V/oct)"];

macro_rules! maug_spec {
    ($name:ident, $id:literal, $title:literal, $desc:literal, $model:literal, $p:expr) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Relic",
            description: $desc,
            tags: &["oscillator", "vco", "lfo", "polyphonic"],
            hp: 3,
            params: $p,
            inputs: &MAUG_IN,
            outputs: &WAVE_OUT,
            lights: 0,
            origin: Origin { model: $model, ..origin("") },
        };
    };
}

maug_spec!(VINTAGE_SPEC, "europa.relic.vintage", "Relic Vintage", "Vintage-curve oscillator: triangle, shark, saw, three pulse widths, inverted saw", "MaugOsc", &MAUG_P_SELECT);
maug_spec!(VINTAGE_TRIANGLE_SPEC, "europa.relic.vintage_triangle", "Relic Vintage Triangle", "Vintage curved triangle oscillator", "MaugTriangle", &MAUG_P);
maug_spec!(VINTAGE_SHARK_SPEC, "europa.relic.vintage_shark", "Relic Vintage Shark", "Vintage shark-fin oscillator", "MaugShark", &MAUG_P);
maug_spec!(VINTAGE_SAW_SPEC, "europa.relic.vintage_saw", "Relic Vintage Saw", "Vintage curved saw oscillator", "MaugSaw", &MAUG_P);
maug_spec!(VINTAGE_RAMP_SPEC, "europa.relic.vintage_ramp", "Relic Vintage Ramp", "Vintage inverted saw oscillator", "MaugSaw2", &MAUG_P);
maug_spec!(VINTAGE_SQUARE_SPEC, "europa.relic.vintage_square", "Relic Vintage Square", "Vintage square (48%)", "MaugSquare", &MAUG_P);
maug_spec!(VINTAGE_PULSE_SPEC, "europa.relic.vintage_pulse", "Relic Vintage Pulse", "Vintage pulse (29%)", "MaugSquare2", &MAUG_P);
maug_spec!(VINTAGE_NARROW_SPEC, "europa.relic.vintage_narrow", "Relic Vintage Narrow Pulse", "Vintage narrow pulse (17%)", "MaugSquare3", &MAUG_P);

static MAUG_SPECS: [&ModuleSpec; 8] = [
    &VINTAGE_SPEC, &VINTAGE_TRIANGLE_SPEC, &VINTAGE_SHARK_SPEC, &VINTAGE_SAW_SPEC, &VINTAGE_RAMP_SPEC,
    &VINTAGE_SQUARE_SPEC, &VINTAGE_PULSE_SPEC, &VINTAGE_NARROW_SPEC,
];

pub type Vintage = Maug<0>;
pub type VintageTriangle = Maug<1>;
pub type VintageShark = Maug<2>;
pub type VintageSaw = Maug<3>;
pub type VintageRamp = Maug<4>;
pub type VintageSquare = Maug<5>;
pub type VintagePulse = Maug<6>;
pub type VintageNarrow = Maug<7>;

pub struct Maug<const K: usize> {
    blocks: alloc::vec::Vec<MaugBlock>,
    detune: [f32; 4],
}

impl<const K: usize> Default for Maug<K> {
    fn default() -> Self {
        let imp = MinBlepGenerator::new(16, 16).impulse();
        Maug { blocks: (0..4).map(|_| MaugBlock::new(&imp)).collect(), detune: detune4() }
    }
}

impl<const K: usize> RackModule for Maug<K> {
    fn spec(&self) -> &'static ModuleSpec {
        MAUG_SPECS[K]
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.detune = detune4();
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let mut p = 0;
        let wave = if MAUG_KINDS[K].wave < 0 {
            p = 1;
            io.params[0] as i32
        } else {
            MAUG_KINDS[K].wave
        };
        let (lfo, freq_p, fine_p) = (io.params[p], io.params[p + 1], io.params[p + 2]);
        let mut freq_param = freq_p / 12.0;
        if lfo != 0.0 {
            freq_param = (freq_param * 2.0) - 5.0;
        }
        freq_param += quadratic_bipolar(fine_p) * 3.0 / 12.0;
        let channels = io.inputs[0].channels().max(1);
        let off = lfo * fine_p * 5.0;
        let dt = args.sample_time;
        // TRCFilter<float_4>::setCutoffFreq(20 * dt): 2*M_PI rounded to float, then float math.
        let rc = 2.0 / ((2.0 * core::f64::consts::PI) as f32 * (20.0 * dt));
        let mut c = 0;
        while c < channels {
            let b = &mut self.blocks[c / 4];
            let lanes = (channels - c).min(4);
            for k in 0..4 {
                let ch = c + k;
                // setWave
                match wave {
                    3 => b.pulse_width[k] = 0.48,
                    4 => b.pulse_width[k] = 0.29,
                    5 => b.pulse_width[k] = 0.17,
                    _ => {}
                }
                let detune = if c == 0 { self.detune[k] } else { 0.0 };
                let freq = set_pitch(freq_param + io.inputs[0].voltages[ch], detune);
                let dp = clamp4(freq * dt, 1e-6, 0.35);
                let mut ph = b.phase[k] + dp;
                ph -= libm::floorf(ph);
                b.phase[k] = ph;
                let prev = ph - dp;
                if k < lanes {
                    let wc = -prev / dp;
                    if 0.0 < wc && wc <= 1.0 {
                        b.sqr_blep[k].insert_discontinuity(wc - 1.0, 2.0);
                    }
                    let pc = (b.pulse_width[k] - prev) / dp;
                    if 0.0 < pc && pc <= 1.0 {
                        b.sqr_blep[k].insert_discontinuity(pc - 1.0, -2.0);
                    }
                    let hc = (0.5 - prev) / dp;
                    if 0.0 < hc && hc <= 1.0 {
                        b.saw_blep[k].insert_discontinuity(hc - 1.0, -2.0);
                    }
                }
                // Triangle
                let mut x = ph + 0.25;
                x -= libm::truncf(x);
                let half = x >= 0.5;
                x *= 2.0;
                x -= libm::truncf(x);
                b.tri[k] = exp_curve(x) * if half { 1.0 } else { -1.0 } + 0.0;
                // Shark
                let a = fmod4(3.0 * ph, 1.5) - 1.0;
                let bb = 1.0 - fmod4(4.0 * ph, 2.0);
                let cc = (bb * bb - 1.0) / 7.0;
                b.shark[k] = if ph < 0.5 { a - cc } else { bb + cc } + 0.0;
                // Saw
                let mut x = ph + 0.5;
                x -= libm::truncf(x);
                b.saw[k] = -exp_curve(x) + b.saw_blep[k].process();
                // Square, AC-coupled
                let sq = if ph < b.pulse_width[k] { 1.0 } else { -1.0 } + b.sqr_blep[k].process();
                let y = (sq + b.sqr_x[k] - b.sqr_y[k] * (1.0 - rc)) / (1.0 + rc);
                b.sqr_x[k] = sq;
                b.sqr_y[k] = y;
                b.sqr[k] = (sq - y) * 0.95;
                io.outputs[0].voltages[ch] = 5.0 * b.out(wave, k) + off;
            }
            c += 4;
        }
        io.outputs[0].set_channels(channels);
    }
}
