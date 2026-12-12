// SPDX-License-Identifier: GPL-3.0-or-later
//! Nimbus Cloud Oscillator: 2, 4 or 8 detuned sine and saw oscillators summed into one
//! voice, with tuned spread (fourths or fifths) and filtered-noise pitch "chaos".
//! Port of VCV E340 Cloud Generator.
//!
//! Upstream's per-channel loops run `j` up to the oscillator count inside each block of four,
//! so at density 8 they read and write past the four lanes of a SIMD vector (undefined
//! behaviour, in practice adding stray stack values to the output and running channels 4..7's
//! noise filters twice). Here each block covers its own four lanes, as intended.

use alloc::sync::Arc;

use crate::dsp::minblep::MinBlepGenerator;
use crate::dsp::simdmath::pow_scalar_base;
use crate::dsp::{RcFilter, Random, FREQ_C4, FREQ_SEMITONE};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const MAX: usize = 8;

const COARSE: usize = 0;
const FINE: usize = 1;
const FM: usize = 2;
const SPREAD: usize = 3;
const CHAOS: usize = 4;
const CHAOS_BW: usize = 5;
const DENSITY: usize = 6;

const PITCH_IN: usize = 0;
const FM_IN: usize = 1;
const SYNC_IN: usize = 2;
const SPREAD_IN: usize = 3;
const CHAOS_IN: usize = 4;
const CHAOS_BW_IN: usize = 5;

const SAW_OUT: usize = 0;
const SINE_OUT: usize = 1;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.nimbus.cloud_oscillator",
    name: "Nimbus Cloud Oscillator",
    family: "Nimbus",
    description: "Up to eight detuned sine/saw oscillators per voice with tuned spread and pitch chaos",
    tags: &["oscillator", "polyphonic"],
    hp: 10,
    params: &[
        ParamSpec::knob("Coarse frequency", -48.0, 48.0, 0.0).unit(" Hz", FREQ_SEMITONE, FREQ_C4, 0.0),
        ParamSpec::knob("Fine frequency", -1.0, 1.0, 0.0).unit("", 0.0, 5.0, 5.0),
        ParamSpec::knob("Frequency modulation", 0.0, 1.0, 0.0).unit("", 0.0, 10.0, 0.0),
        ParamSpec::knob("Spread", 0.0, 1.0, 0.0).unit("", 0.0, 10.0, 0.0),
        ParamSpec::knob("Chaos", 0.0, 1.0, 0.0).unit("", 0.0, 10.0, 0.0),
        ParamSpec::knob("Chaos bandwidth", 0.0, 1.0, 0.5).unit("", 0.0, 10.0, 0.0),
        ParamSpec::switch("Density", 0.0, 2.0, 2.0, &["2", "4", "8"]),
    ],
    inputs: &["1V/oct", "FM", "Sync", "Spread", "Chaos", "Chaos bandwidth"],
    outputs: &["Sawtooth", "Sine"],
    lights: 0,
    origin: super::origin("E340"),
};

/// Rack `simd::pow(T, int)` (binary exponentiation).
fn ipow(mut a: f32, b: i32) -> f32 {
    let mut p = 1.0f32;
    let mut i = 1;
    while i <= b {
        if i & b != 0 {
            p *= a;
        }
        a *= a;
        i *= 2;
    }
    p
}

fn sin2pi_pade(x: f32) -> f32 {
    let x = x - 0.5;
    (-6.283185307f32 * x + 33.19863968f32 * ipow(x, 3) - 32.44191367f32 * ipow(x, 5))
        / (1.0 + 1.296008659f32 * ipow(x, 2) + 0.7028072946f32 * ipow(x, 4))
}

fn saw(phase: f32) -> f32 {
    let mut x = phase + 0.5;
    x -= libm::truncf(x);
    2.0 * x - 1.0
}

struct Oscillator {
    spread_tunings: [f32; MAX],
    sin_enabled: bool,
    saw_enabled: bool,
    sync_enabled: bool,
    channels: usize,
    pitch: f32,
    spread: f32,
    chaos: f32,
    chaos_bandwidth: f32,
    phases: [f32; MAX],
    delta_phases: [f32; MAX],
    sin_bleps: [MinBlepGenerator; MAX],
    saw_bleps: [MinBlepGenerator; MAX],
    last_sync: f32,
    sin_filter: RcFilter,
    saw_filter: RcFilter,
    noise_filters: [RcFilter; MAX],
    sin_output: f32,
    saw_output: f32,
}

impl Oscillator {
    fn new(rng: &mut Random, impulse: &Arc<[f32]>) -> Self {
        let mut phases = [0.0; MAX];
        for p in phases.iter_mut() {
            *p = rng.uniform();
        }
        let mut o = Oscillator {
            spread_tunings: [0.0; MAX],
            sin_enabled: false,
            saw_enabled: false,
            sync_enabled: false,
            channels: 1,
            pitch: 0.0,
            spread: 0.0,
            chaos: 0.0,
            chaos_bandwidth: 0.0,
            phases,
            delta_phases: [0.0; MAX],
            sin_bleps: core::array::from_fn(|_| MinBlepGenerator::with_impulse(16, 32, impulse.clone())),
            saw_bleps: core::array::from_fn(|_| MinBlepGenerator::with_impulse(16, 32, impulse.clone())),
            last_sync: 0.0,
            sin_filter: RcFilter::default(),
            saw_filter: RcFilter::default(),
            noise_filters: [RcFilter::default(); MAX],
            sin_output: 0.0,
            saw_output: 0.0,
        };
        o.set_spread_tuning(0);
        o
    }

    fn set_spread_tuning(&mut self, mode: i64) {
        let t: [f32; MAX] = match mode {
            0 => [-21.0, 21.0, -9.0, 9.0, -3.0, 3.0, -15.0, 15.0],
            1 => [-24.0, 24.0, -12.0, 12.0, -5.0, 7.0, -17.0, 19.0],
            _ => return,
        };
        for k in 0..MAX {
            self.spread_tunings[k] = t[k] / 12.0;
        }
    }

    fn process(&mut self, rng: &mut Random, dt: f32, sync_value: f32) {
        if !self.sin_enabled && !self.saw_enabled {
            return;
        }
        let n = self.channels;
        let lanes = ((n + 3) / 4 * 4).min(MAX);
        let noise_cutoff = self.chaos_bandwidth * dt;
        // Upstream advances whole blocks of four lanes; only the first `n` lanes are heard.
        for k in 0..lanes {
            let mut sp = self.pitch;
            sp += self.spread_tunings[k] * self.spread;
            if self.chaos > 0.0 {
                let mut noise = 0.0;
                if k < n {
                    noise = 2.0 * rng.uniform() - 1.0;
                    self.noise_filters[k].set_cutoff_freq(noise_cutoff);
                    self.noise_filters[k].process(noise);
                    noise = self.noise_filters[k].lowpass();
                }
                sp += noise * self.chaos;
            }
            let freq = FREQ_C4 * pow_scalar_base(2.0, sp);
            let d = (freq * dt).clamp(1e-6, 0.35);
            self.delta_phases[k] = d;
            self.phases[k] += d;
            self.phases[k] -= libm::floorf(self.phases[k]);
            if self.saw_enabled && k < n {
                let half = (0.5 - (self.phases[k] - d)) / d;
                if 0.0 < half && half <= 1.0 {
                    self.saw_bleps[k].insert_discontinuity(half - 1.0, -2.0);
                }
            }
        }

        if self.sync_enabled {
            let delta = sync_value - self.last_sync;
            let crossing = -self.last_sync / delta;
            self.last_sync = sync_value;
            if 0.0 < crossing && crossing <= 1.0 && sync_value >= 0.0 {
                let p = crossing - 1.0;
                // Every lane of a running block syncs.
                for k in 0..lanes {
                    let new_phase = crossing * self.delta_phases[k];
                    if self.saw_enabled {
                        self.saw_bleps[k].insert_discontinuity(p, saw(new_phase) - saw(self.phases[k]));
                    }
                    if self.sin_enabled {
                        self.sin_bleps[k].insert_discontinuity(p, sin2pi_pade(new_phase) - sin2pi_pade(self.phases[k]));
                    }
                    self.phases[k] = new_phase;
                }
            }
        }

        let f = 20.0 * dt;
        if self.sin_enabled {
            let mut total = 0.0f32;
            for k in 0..lanes {
                // The minBLEP buffers of every lane in a block advance together.
                let v = sin2pi_pade(self.phases[k]) + self.sin_bleps[k].process();
                if k < n {
                    total += v;
                }
            }
            total /= n as f32;
            self.sin_filter.set_cutoff_freq(f);
            self.sin_filter.process(total);
            self.sin_output = self.sin_filter.highpass();
        }
        if self.saw_enabled {
            let mut total = 0.0f32;
            for k in 0..lanes {
                let v = saw(self.phases[k]) + self.saw_bleps[k].process();
                if k < n {
                    total += v;
                }
            }
            total /= n as f32;
            self.saw_filter.set_cutoff_freq(f);
            self.saw_filter.process(total);
            self.saw_output = self.saw_filter.highpass();
        }
    }
}

pub struct E340 {
    rng: Random,
    oscillators: alloc::vec::Vec<Oscillator>,
    pub spread_tuning: i64,
}

impl Default for E340 {
    fn default() -> Self {
        let mut rng = Random::default();
        let impulse = MinBlepGenerator::new(16, 32).impulse();
        let oscillators = (0..16).map(|_| Oscillator::new(&mut rng, &impulse)).collect();
        E340 { rng, oscillators, spread_tuning: 0 }
    }
}

impl E340 {
    pub fn set_spread_tuning(&mut self, mode: i64) {
        self.spread_tuning = mode;
        for o in self.oscillators.iter_mut() {
            o.set_spread_tuning(mode);
        }
    }
}

impl RackModule for E340 {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[PITCH_IN].channels().max(1);
        let pr = &io.params;
        for c in 0..channels {
            let osc = &mut self.oscillators[c];
            osc.sin_enabled = io.outputs[SINE_OUT].is_connected();
            osc.saw_enabled = io.outputs[SAW_OUT].is_connected();
            osc.sync_enabled = io.inputs[SYNC_IN].is_connected();
            osc.channels = match pr[DENSITY] as i32 {
                0 => 2,
                1 => 4,
                _ => 8,
            };
            let mut pitch = pr[COARSE] / 12.0 + io.inputs[PITCH_IN].voltage(c);
            if io.inputs[FM_IN].is_connected() {
                pitch += pr[FM] / 4.0 * io.inputs[FM_IN].poly_voltage(c);
            }
            pitch += pr[FINE] / 12.0;
            osc.pitch = pitch;
            let spread = (pr[SPREAD] + io.inputs[SPREAD_IN].poly_voltage(c) / 10.0).clamp(0.0, 1.0);
            osc.spread = libm::pow(spread as f64, 3.0) as f32;
            let chaos = (pr[CHAOS] + io.inputs[CHAOS_IN].poly_voltage(c) / 10.0).clamp(0.0, 1.0);
            osc.chaos = 8.0 * libm::pow(chaos as f64, 3.0) as f32;
            let bw = (pr[CHAOS_BW] + io.inputs[CHAOS_BW_IN].poly_voltage(c) / 10.0).clamp(0.0, 1.0);
            osc.chaos_bandwidth = 0.1 * libm::pow((bw + 1.0) as f64, 6.0) as f32;
            let sync = io.inputs[SYNC_IN].poly_voltage(c);
            osc.process(&mut self.rng, args.sample_time, sync);
            io.outputs[SINE_OUT].set_voltage(5.0 * osc.sin_output, c);
            io.outputs[SAW_OUT].set_voltage(5.0 * osc.saw_output, c);
        }
        io.outputs[SINE_OUT].set_channels(channels);
        io.outputs[SAW_OUT].set_channels(channels);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.set_spread_tuning(0);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "spreadTuning": self.spread_tuning }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("spreadTuning") {
            self.set_spread_tuning(v.as_i64().unwrap_or(0));
        }
    }
}
