// SPDX-License-Identifier: GPL-3.0-only
//! Twenty-band analysis/synthesis vocoder. Internal carrier follows an
//! automatable pitch. Split input accepts a live carrier on the right.
#[cfg(not(feature = "std"))]
use crate::no_std_math::FloatExt;
use core::f32::consts::PI;
use symp_model::{ParamSpec, PresetMeta, SympEffect};
const BANDS: usize = 20;
const N: usize = 12;
const PATCHES: [[f32; N]; 4] = [
    [
        45., 0., 0.66, 0.38, 0.14, 0.26, 0., 0.42, 0.56, 0.45, 1., 0.8,
    ],
    [
        36., 0., 0.95, 0.85, 0.06, 0.5, -2.5, 0.58, 0.43, 0.82, 1., 0.78,
    ],
    [
        57., 0., 0.45, 0.52, 0.24, 0.22, 2., 0.30, 0.76, 0.45, 0.86, 0.76,
    ],
    [45., 1., 0., 0., 0.12, 0.31, 0., 0.44, 0.57, 0.5, 1., 0.8],
];
const fn params() -> [ParamSpec; N] {
    let names = [
        "Pitch",
        "Split input",
        "Fifth",
        "Detune",
        "Attack",
        "Release",
        "Formant shift",
        "Focus",
        "Consonants",
        "Width",
        "Mix",
        "Output",
    ];
    let mut out = [ParamSpec::new(0, "", "", 0., 1., 0., "", false); N];
    let mut i = 0;
    while i < N {
        let (lo, hi, unit) = match i {
            0 => (24., 81., "MIDI"),
            6 => (-5., 5., "bands"),
            _ => (0., 1., ""),
        };
        out[i] = ParamSpec::new(
            i as u32,
            names[i],
            if i < 4 {
                "Carrier"
            } else if i < 9 {
                "Analysis"
            } else {
                "Output"
            },
            lo,
            hi,
            PATCHES[0][i],
            unit,
            i == 1,
        );
        i += 1;
    }
    out
}
static PARAMS: [ParamSpec; N] = params();

#[derive(Default, Copy, Clone)]
struct Resonator {
    s1: f32,
    s2: f32,
}
impl Resonator {
    // TPT state-variable band pass, normalized at each centre frequency.
    fn bp(&mut self, x: f32, g: f32, k: f32, inv: f32) -> f32 {
        let v = (self.s1 + g * (x - self.s2)) * inv;
        let low = self.s2 + g * v;
        self.s1 = 2. * v - self.s1 + 1e-22;
        self.s2 = 2. * low - self.s2;
        k * v
    }
}
#[derive(Default, Copy, Clone)]
struct Band {
    analysis: [Resonator; 2],
    synthesis: Resonator,
    env: f32,
}
pub struct Vocoder {
    sr: f32,
    bands: [Band; BANDS],
    g: [f32; BANDS],
    target: [f32; N],
    p: [f32; N],
    phase: [f32; 3],
    air_lp: [f32; 2],
    age: u32,
}
fn saw(ph: &mut f32, dt: f32) -> f32 {
    let t = *ph;
    *ph = (t + dt).fract();
    let step = if t < dt {
        let x = t / dt - 1.;
        -x * x
    } else if t > 1. - dt {
        let x = (t - 1.) / dt + 1.;
        x * x
    } else {
        0.
    };
    2. * t - 1. - step
}
impl Vocoder {
    pub fn new(sr: f32) -> Self {
        let mut v = Self {
            sr: 48000.,
            bands: [Band::default(); BANDS],
            g: [0.; BANDS],
            target: PATCHES[0],
            p: PATCHES[0],
            phase: [0.; 3],
            air_lp: [0.; 2],
            age: 0,
        };
        v.set_sample_rate(sr);
        v
    }
    fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dt = 1. / self.sr;
        self.age = self.age.saturating_add(1);
        for (x, t) in self.p.iter_mut().zip(self.target) {
            *x += (t - *x) * (dt * 220.);
        }
        let p = self.p;
        let split = p[1];
        let inputs = [left, right + (left - right) * split];
        let step = symp_model::midi_note_to_hz(p[0]) * dt;
        let a = saw(&mut self.phase[0], step);
        let b = saw(&mut self.phase[1], step * (1. + 0.014 * p[3]));
        let c = saw(&mut self.phase[2], step * 1.5);
        let internal = (a + b + p[2] * c) / (2. + p[2]);
        let carrier = internal + (right - internal) * split;
        let k = 1. / (2.2 + 5.3 * p[7]);
        let attack = dt / (0.001 + 0.035 * p[4] * p[4]);
        let release = dt / (0.008 + 0.48 * p[5] * p[5]);
        let mut high = 0.;
        let mut total = 0.;
        let mut gains = [0.; BANDS];
        for (j, band) in self.bands.iter_mut().enumerate() {
            let g = self.g[j];
            let inv = 1. / (1. + g * (g + k));
            gains[j] = inv;
            let m = band.analysis[0].bp(inputs[0], g, k, inv).abs()
                + band.analysis[1].bp(inputs[1], g, k, inv).abs();
            let delta = 0.5 * m - band.env;
            band.env += delta * if delta > 0. { attack } else { release };
            total += band.env;
            if j >= 14 {
                high += band.env;
            }
        }
        let (mut mid, mut side) = (0., 0.);
        for j in 0..BANDS {
            let pos = (j as f32 - p[6]).clamp(0., (BANDS - 1) as f32);
            let lo = pos as usize;
            let env = self.bands[lo].env
                + (self.bands[(lo + 1).min(BANDS - 1)].env - self.bands[lo].env) * pos.fract();
            let y = self.bands[j].synthesis.bp(carrier, self.g[j], k, gains[j]);
            // A gradual tilt compensates for the carrier's falling harmonic levels.
            let out = y * env * (4.5 + 0.69 * j as f32);
            mid += out;
            side += if j % 2 == 0 { out } else { -out };
        }
        let air = p[8] * (3.5 * high / (0.0001 + total)).min(1.);
        let pole = 1. - (-2. * PI * 3400. * dt).exp();
        let mut output = [0.; 2];
        for ch in 0..2 {
            self.air_lp[ch] += pole * (inputs[ch] - self.air_lp[ch]);
            let s = if ch == 0 { 1. } else { -1. };
            let wet = (mid + side * s * p[9] * 0.6 + air * (inputs[ch] - self.air_lp[ch])).tanh();
            output[ch] = (inputs[ch] * (1. - p[10]) + wet * p[10]) * p[11];
        }
        (output[0], output[1])
    }
}
impl SympEffect for Vocoder {
    fn effect_id(&self) -> &'static str {
        "org.symp.fx.relay"
    }
    fn display_name(&self) -> &'static str {
        "SYMP Relay"
    }
    fn category(&self) -> &'static str {
        "Filter"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAMS
    }
    fn get_param(&self, id: u32) -> f32 {
        self.target.get(id as usize).copied().unwrap_or(0.)
    }
    fn set_param(&mut self, id: u32, value: f32) {
        if let Some(spec) = PARAMS.get(id as usize) {
            if value.is_finite() {
                self.target[id as usize] = spec.clamp(value);
                if self.age == 0 {
                    self.p = self.target;
                }
            }
        }
    }
    fn preset_count(&self) -> usize {
        PATCHES.len()
    }
    fn preset_meta(&self, index: usize) -> PresetMeta {
        let index = index.min(PATCHES.len() - 1);
        PresetMeta {
            index,
            name: [
                "Air Traffic",
                "Night Pilot",
                "Silver Choir",
                "External Line",
            ][index],
            category: "Vocoder",
            author: "SYMP",
        }
    }
    fn load_preset(&mut self, index: usize) {
        self.target = PATCHES[index.min(PATCHES.len() - 1)];
        if self.age == 0 {
            self.p = self.target;
        }
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr.clamp(16000., 192000.);
        let top = (self.sr * 0.42).min(10500.);
        self.g = core::array::from_fn(|i| {
            let f = 90. * (top / 90.).powf(i as f32 / (BANDS - 1) as f32);
            (PI * f / self.sr).tan()
        });
        self.reset();
    }
    fn reset(&mut self) {
        self.bands.fill(Band::default());
        self.air_lp = [0.; 2];
        self.phase = [0.; 3];
        self.age = 0;
        self.p = self.target;
    }
    fn process_stereo(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (x, y) in l.iter_mut().zip(r) {
            (*x, *y) = self.tick(*x, *y);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carrier_is_gated_and_consonants_can_pass() {
        for sr in [16000., 44100., 48000., 96000., 192000.] {
            let mut s = Vocoder::new(sr);
            let mut peak = 0f32;
            for _ in 0..4096 {
                peak = peak.max(s.tick(0., 0.).0.abs())
            }
            assert!(peak < 1e-8);
            let run = |s: &mut Vocoder, carrier: bool, freq: f32| {
                let mut power = 0.;
                for i in 0..(sr as usize / 5) {
                    let t = i as f32 / sr;
                    let (l, r) = s.tick(
                        (2. * PI * freq * t).sin() * 0.35,
                        if carrier {
                            (2. * PI * 440. * t).sin() * 0.4
                        } else {
                            0.
                        },
                    );
                    assert!(l.is_finite() && r.is_finite() && l.abs() <= 1. && r.abs() <= 1.);
                    power += l * l;
                }
                power / sr
            };
            assert!(run(&mut s, false, 440.) > 0.00001);
            s.load_preset(3);
            s.set_param(8, 0.);
            s.reset();
            assert!(run(&mut s, false, 440.) < 1e-12);
            assert!(run(&mut s, true, 440.) > 0.0001);
            s.set_param(8, 1.);
            s.reset();
            assert!(run(&mut s, false, 5800.) > 0.0001);
        }
    }
    #[test]
    fn fully_dry_is_identity() {
        let mut s = Vocoder::new(48000.);
        s.set_param(10, 0.);
        s.set_param(11, 1.);
        for _ in 0..256 {
            assert_eq!(s.tick(-0.125, 0.25), (-0.125, 0.25));
        }
    }
}
