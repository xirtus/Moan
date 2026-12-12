// SPDX-License-Identifier: GPL-3.0-or-later
//! Sierra Harmonic VCO: port of VCV Befaco `EvenVCO`. Triangle, sine, saw, pulse and the
//! "even" wave (double saw plus sine), all anti-aliased with third-order differentiated
//! polynomial waveforms (DPW) and 1x-16x oversampling (4x by default); hard sync and FM
//! inputs are oversampled too. Polyphonic.
//!
//! Upstream upsamples the sync and FM inputs of voices 5-16 into the wrong oversampler
//! (index `c` instead of `c / 4`, out of bounds); here each block uses its own.

use alloc::vec::Vec;

use super::chowdsp::VariableOversampling;
use super::origin;
use crate::dsp::{simdmath, FREQ_C4};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.sierra.harmonic_vco",
    name: "Sierra Harmonic VCO",
    family: "Sierra",
    description: "Oscillator with triangle, sine, saw, pulse and an even-harmonic wave; oversampled, with sync and FM",
    tags: &["oscillator", "vco", "polyphonic"],
    hp: 8,
    params: &[
        ParamSpec::knob("Octave", -5.0, 4.0, 0.0).unit("'", 0.5, 1.0, 0.0).snapped(),
        ParamSpec::knob("Tune", -7.0, 7.0, 0.0).unit(" semitones", 0.0, 1.0, 0.0),
        ParamSpec::knob("Pulse width", -1.0, 1.0, 0.0),
    ],
    inputs: &["Pitch 1", "Pitch 2", "FM", "Hard sync", "Pulse width modulation"],
    outputs: &["Triangle", "Sine", "Even", "Sawtooth", "Square"],
    lights: 0,
    origin: Origin { model: "EvenVCO", ..origin("") },
};

const TRI: usize = 0;
const SINE: usize = 1;
const EVEN: usize = 2;
const SAW: usize = 3;
const SQUARE: usize = 4;
const FM_UP: usize = 0;
const SYNC_UP: usize = 1;

pub struct EvenVco {
    phase: [f32; 16],
    sync_high: [bool; 16],
    os_in: [Vec<VariableOversampling>; 2],
    os_out: [Vec<VariableOversampling>; 5],
    /// Remove the pulse wave's DC offset (menu option, default on).
    pub remove_pulse_dc: bool,
    /// Limit pulse width to 5-95% (menu option, default on).
    pub limit_pw: bool,
    /// Oversampling factor is 2^index (menu option, default 2 = 4x).
    pub oversampling_index: usize,
    sample_rate: f32,
}

impl Default for EvenVco {
    fn default() -> Self {
        let lanes = || (0..16).map(|_| VariableOversampling::new(6)).collect::<Vec<_>>();
        EvenVco {
            phase: [0.0; 16],
            sync_high: [true; 16],
            os_in: [lanes(), lanes()],
            os_out: [lanes(), lanes(), lanes(), lanes(), lanes()],
            remove_pulse_dc: true,
            limit_pw: true,
            oversampling_index: 2,
            sample_rate: 44100.0,
        }
    }
}

#[inline]
fn alias_tri(ph: &[f32; 3]) -> f32 {
    let mut t = [0.0f32; 3];
    for i in 0..3 {
        let p = 2.0 * ph[i] - 1.0;
        let s = 0.5 - libm::fabsf(p);
        t[i] = (s * s * s - 0.75 * s) / 3.0;
    }
    t[0] - 2.0 * t[1] + t[2]
}

#[inline]
fn alias_saw(ph: &[f32; 3]) -> f32 {
    let mut t = [0.0f32; 3];
    for i in 0..3 {
        let p = 2.0 * ph[i] - 1.0;
        t[i] = (p * p * p - p) / 6.0;
    }
    t[0] - 2.0 * t[1] + t[2]
}

#[inline]
fn alias_double_saw(ph: &[f32; 3]) -> f32 {
    let mut t = [0.0f32; 3];
    for i in 0..3 {
        let p = 4.0 * if ph[i] < 0.5 { ph[i] } else { ph[i] - 0.5 } - 1.0;
        t[i] = (p * p * p - p) / 24.0;
    }
    t[0] - 2.0 * t[1] + t[2]
}

#[inline]
fn alias_offset_saw(ph: &[f32; 3], pw: f32) -> f32 {
    let mut t = [0.0f32; 3];
    for i in 0..3 {
        let p = 2.0 * ph[i] - 1.0;
        let mut pwp = p + 2.0 * pw;
        pwp += if pwp > 1.0 { -2.0 } else { 0.0 };
        t[i] = (pwp * pwp * pwp - pwp) / 6.0;
    }
    t[0] - 2.0 * t[1] + t[2]
}

impl EvenVco {
    fn reset_oversampling(&mut self) {
        let sr = self.sample_rate;
        let idx = self.oversampling_index;
        for v in self.os_in.iter_mut().chain(self.os_out.iter_mut()) {
            for o in v.iter_mut() {
                o.idx = idx;
                o.reset(sr);
            }
        }
    }
}

impl RackModule for EvenVco {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.reset_oversampling();
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "removePulseDC": self.remove_pulse_dc,
            "limitPW": self.limit_pw,
            "oversamplingIndex": self.os_out[0][0].idx,
        }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("removePulseDC") {
            self.remove_pulse_dc = v.as_bool() == Some(true);
        }
        if let Some(v) = j.get("limitPW") {
            self.limit_pw = v.as_bool() == Some(true);
        }
        if let Some(v) = j.get("oversamplingIndex") {
            // Out-of-range indices (undefined upstream) are clamped to 1x..16x.
            self.oversampling_index = v.as_i64().unwrap_or(0).clamp(0, 4) as usize;
            self.reset_oversampling();
        }
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let channels = io.inputs[0].channels().max(io.inputs[1].channels()).max(1);
        let pitch_knobs = 1.0 + libm::roundf(io.params[0]) + io.params[1] / 12.0;
        let ratio = self.os_out[0][0].ratio();
        let conn: [bool; 5] = core::array::from_fn(|o| io.outputs[o].is_connected());
        let sync_conn = io.inputs[3].is_connected();
        let fm_conn = io.inputs[2].is_connected();
        let poly = |io: &ModuleIo, i: usize, c: usize| -> f32 {
            let p = &io.inputs[i];
            if p.channels == 1 { p.voltages[0] } else { p.voltages[c] }
        };
        let blocks = (channels + 3) / 4 * 4;
        for c in 0..blocks {
            let mut pw = (io.params[2] + poly(io, 4, c) / 5.0).max(-1.0).min(1.0);
            pw = if self.limit_pw {
                0.05 + (pw - -1.0) / (1.0 - -1.0) * (0.95 - 0.05)
            } else {
                0.0 + (pw - -1.0) / (1.0 - -1.0) * (1.0 - 0.0)
            };
            let pitch = poly(io, 0, c) + poly(io, 1, c);
            let pulse_dc_offset = (!self.remove_pulse_dc as i32) as f32 * 2.0 * (0.5 - pw);
            if sync_conn {
                let x = poly(io, 3, c);
                self.os_in[SYNC_UP][c].active().upsample(x);
            } else {
                self.os_in[SYNC_UP][c].active().buf[..ratio].fill(0.0);
            }
            if fm_conn {
                let x = poly(io, 2, c);
                self.os_in[FM_UP][c].active().upsample(x);
            } else {
                self.os_in[FM_UP][c].active().buf[..ratio].fill(0.0);
            }
            for i in 0..ratio {
                let fm = self.os_in[FM_UP][c].active().buf[i] * 0.25;
                let freq = FREQ_C4 * simdmath::pow_scalar_base(2.0, pitch_knobs + pitch + fm);
                let dbp = (freq * args.sample_time / ratio as f32).max(1e-6).min(0.5);
                let low = libm::fabsf(dbp) < 1e-3;
                let den_inv = 0.25 / (dbp * dbp);
                let mut ph = self.phase[c] + dbp;
                ph -= libm::floorf(ph);
                // TSchmittTrigger<float_4> (starts high)
                let s = self.os_in[SYNC_UP][c].active().buf[i];
                let on = s >= 1.0;
                let off = s <= 0.0;
                let sync = !self.sync_high[c] && on;
                self.sync_high[c] = on || (self.sync_high[c] && !off);
                if sync {
                    ph = 0.5;
                }
                self.phase[c] = ph;
                let phases = [
                    ph - 2.0 * dbp + if ph < 2.0 * dbp { 1.0 } else { 0.0 },
                    ph - dbp + if ph < dbp { 1.0 } else { 0.0 },
                    ph,
                ];
                if conn[SINE] || conn[EVEN] {
                    let arg = core::f64::consts::PI as f32 + (2.0 * core::f64::consts::PI) as f32 * ph;
                    self.os_out[SINE][c].active().buf[i] = -simdmath::cos(arg);
                }
                if conn[TRI] {
                    let o1 = 1.0 - 2.0 * libm::fabsf(2.0 * ph - 1.0);
                    let o3 = alias_tri(&phases) * den_inv;
                    self.os_out[TRI][c].active().buf[i] = -(if low { o1 } else { o3 });
                }
                if conn[SAW] {
                    let o1 = 2.0 * ph - 1.0;
                    let o3 = alias_saw(&phases) * den_inv;
                    self.os_out[SAW][c].active().buf[i] = if low { o1 } else { o3 };
                }
                if conn[SQUARE] {
                    let mut o1 = if ph < pw { 1.0 } else { -1.0 };
                    o1 += if self.remove_pulse_dc { 2.0 * (0.5 - pw) } else { 0.0 };
                    let saw = alias_saw(&phases);
                    let saw_off = alias_offset_saw(&phases, pw);
                    let o3 = (saw - saw_off) * den_inv - pulse_dc_offset;
                    self.os_out[SQUARE][c].active().buf[i] = if low { o1 } else { o3 };
                }
                if conn[EVEN] {
                    let o1 = 4.0 * if ph < 0.5 { ph } else { ph - 0.5 } - 1.0;
                    let o3 = alias_double_saw(&phases) * den_inv;
                    let ds = if low { o1 } else { o3 };
                    let sin = self.os_out[SINE][c].active().buf[i];
                    self.os_out[EVEN][c].active().buf[i] = 0.55 * (ds + 1.27 * sin);
                }
            }
            for o in [SINE, TRI, SAW, SQUARE, EVEN] {
                if conn[o] {
                    let os = self.os_out[o][c].active();
                    let v = if ratio > 1 { os.downsample() } else { os.buf[0] };
                    io.outputs[o].voltages[c] = 5.0 * v;
                }
            }
        }
        for o in 0..5 {
            io.outputs[o].set_channels(channels);
        }
    }
}
