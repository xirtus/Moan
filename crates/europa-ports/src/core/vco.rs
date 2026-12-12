// SPDX-License-Identifier: GPL-3.0-or-later
//! Core VCO: port of VCV Fundamental `VCO` 2.6 (GPL-3.0-or-later, (c) 2016-2023 VCV).
//! Sine / triangle / saw / square with minBLEP / minBLAMP anti-aliasing, soft and hard sync,
//! exponential or linear through-zero FM, up to 16 poly channels.

use alloc::sync::Arc;

use crate::dsp::minblep::{MinBlep, MinBlepBuffer};
use crate::dsp::{exp2_taylor5, ClockDivider, OnePoleLowpass, FREQ_C4, FREQ_SEMITONE};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

use super::FUNDAMENTAL;

/// Fundamental `sin_2pi_9`: sin(2 pi x) over [0, 1].
#[inline]
pub fn sin_2pi_9(x: f32) -> f32 {
    let x = 2.0 * x - 1.0;
    let x2 = x * x;
    x * (x2 - 1.0) * (3.1415211942925003 + x2 * (-2.0247734792732333 + x2 * (0.51749274223813413 + x2 * -0.063691093590695858)))
}

const Z: usize = 16;
const BUF: usize = 16 * 2;

struct Lane {
    phase: f32,
    sync_direction: f32,
    last_sync: f32,
    last_sqr: f32,
    dc: [f32; 4],
    sqr_mb: MinBlepBuffer,
    saw_mb: MinBlepBuffer,
    tri_mb: MinBlepBuffer,
    sin_mb: MinBlepBuffer,
}

impl Lane {
    fn new() -> Self {
        Lane {
            phase: 0.0,
            sync_direction: 1.0,
            last_sync: 0.0,
            last_sqr: 1.0,
            dc: [0.0; 4],
            sqr_mb: MinBlepBuffer::new(BUF),
            saw_mb: MinBlepBuffer::new(BUF),
            tri_mb: MinBlepBuffer::new(BUF),
            sin_mb: MinBlepBuffer::new(BUF),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Frame {
    soft: bool,
    sync_enabled: bool,
    sqr_en: bool,
    saw_en: bool,
    tri_en: bool,
    sin_en: bool,
    pulse_width: f32,
    sync: f32,
    freq: f32,
    sqr: f32,
    saw: f32,
    tri: f32,
    sin: f32,
}

#[inline]
fn sqr(phase: f32, pw: f32) -> f32 {
    if phase < pw {
        1.0
    } else {
        -1.0
    }
}
#[inline]
fn saw(phase: f32) -> f32 {
    let mut x = phase + 0.5;
    x -= libm::truncf(x);
    2.0 * x - 1.0
}
#[inline]
fn tri(phase: f32) -> f32 {
    1.0 - 4.0 * libm::fabsf(phase - 0.25).min(1.25 - phase)
}

/// Subsample where the phase crosses `threshold` (Fundamental `getCrossing`).
#[inline]
fn crossing(mut threshold: f32, start: f32, end: f32, s0: f32, s1: f32) -> f32 {
    let delta = end - start;
    let diff = threshold - start;
    threshold -= if delta >= 0.0 { libm::floorf(diff) } else { libm::ceilf(diff) };
    let p = (threshold - start) / delta;
    s0 + p * (s1 - s0)
}

impl Lane {
    #[allow(clippy::too_many_arguments)]
    fn crossings(&mut self, mb: &MinBlep, f: &Frame, pw: f32, dphase: f32, start: f32, end: f32, s0: f32, s1: f32) {
        let dir = self.sync_direction;
        if f.sqr_en {
            let w = crossing(1.0, start, end, s0, s1);
            if s0 < w && w <= s1 {
                mb.insert_discontinuity(w, 2.0 * dir, self.sqr_mb.start_data());
            }
            let p = crossing(pw, start, end, s0, s1);
            if s0 < p && p <= s1 {
                mb.insert_discontinuity(p, -2.0 * dir, self.sqr_mb.start_data());
            }
        }
        if f.saw_en {
            let s = crossing(0.5, start, end, s0, s1);
            if s0 < s && s <= s1 {
                mb.insert_discontinuity(s, -2.0 * dir, self.saw_mb.start_data());
            }
        }
        if f.tri_en {
            let t = crossing(0.25, start, end, s0, s1);
            if s0 < t && t <= s1 {
                mb.insert_slope_discontinuity(t, -8.0 * dphase * dir, self.tri_mb.start_data());
            }
            let t = crossing(0.75, start, end, s0, s1);
            if s0 < t && t <= s1 {
                mb.insert_slope_discontinuity(t, 8.0 * dphase * dir, self.tri_mb.start_data());
            }
        }
    }

    fn process(&mut self, mb: &MinBlep, dc: &OnePoleLowpass, f: &mut Frame, sample_time: f32) {
        let mut dphase = (f.freq * sample_time).clamp(0.0, 0.49);
        if f.soft {
            dphase *= self.sync_direction;
        } else {
            self.sync_direction = 1.0;
        }
        let prev = self.phase;
        let pw = f.pulse_width.clamp(0.01, 0.99);

        if f.sqr_en {
            let st = sqr(prev, pw);
            let mag = st - self.last_sqr;
            if mag != 0.0 {
                mb.insert_discontinuity(1e-6, mag, self.sqr_mb.start_data());
            }
        }

        let mut sync_occurred = false;
        if f.sync_enabled {
            let dsync = f.sync - self.last_sync;
            let sync_sub = -self.last_sync / dsync;
            self.last_sync = f.sync;
            sync_occurred = 0.0 < sync_sub && sync_sub <= 1.0 && dsync >= 0.0;
            if sync_occurred {
                let mut sync_phase = prev + dphase * sync_sub;
                self.crossings(mb, f, pw, dphase, prev, sync_phase, 0.0, sync_sub, );
                sync_phase -= libm::floorf(sync_phase);
                if f.soft {
                    if f.saw_en {
                        mb.insert_slope_discontinuity(sync_sub, -4.0 * dphase, self.saw_mb.start_data());
                    }
                    if f.tri_en {
                        let desc = 0.25 < sync_phase && sync_phase < 0.75;
                        let jump = if desc { 8.0 } else { -8.0 };
                        mb.insert_slope_discontinuity(sync_sub, jump * dphase, self.tri_mb.start_data());
                    }
                    self.sync_direction = -self.sync_direction;
                    dphase = -dphase;
                    let end = sync_phase + dphase * (1.0 - sync_sub);
                    self.crossings(mb, f, pw, dphase, sync_phase, end, sync_sub, 1.0);
                    self.phase = end;
                } else {
                    if f.sqr_en && sync_phase >= pw {
                        mb.insert_discontinuity(sync_sub, 2.0, self.sqr_mb.start_data());
                    }
                    if f.saw_en {
                        mb.insert_discontinuity(sync_sub, -saw(sync_phase), self.saw_mb.start_data());
                    }
                    if f.tri_en {
                        mb.insert_discontinuity(sync_sub, -tri(sync_phase), self.tri_mb.start_data());
                        if 0.25 < sync_phase && sync_phase < 0.75 {
                            mb.insert_slope_discontinuity(sync_sub, 8.0 * dphase, self.tri_mb.start_data());
                        }
                    }
                    if f.sin_en {
                        mb.insert_discontinuity(sync_sub, -sin_2pi_9(sync_phase), self.sin_mb.start_data());
                    }
                    let end = dphase * (1.0 - sync_sub);
                    self.crossings(mb, f, pw, dphase, 0.0, end, sync_sub, 1.0);
                    self.phase = end;
                }
            }
        }
        if !sync_occurred {
            let end = prev + dphase;
            self.crossings(mb, f, pw, dphase, prev, end, 0.0, 1.0);
            self.phase = end;
        }

        self.phase -= libm::floorf(self.phase);
        let p = self.phase;
        if f.saw_en {
            f.saw = dc.highpass(&mut self.dc[1], saw(p) + self.saw_mb.shift());
        }
        if f.sqr_en {
            let s = sqr(p, pw);
            self.last_sqr = s;
            f.sqr = dc.highpass(&mut self.dc[0], s + self.sqr_mb.shift());
        }
        if f.tri_en {
            f.tri = dc.highpass(&mut self.dc[2], tri(p) + self.tri_mb.shift());
        }
        if f.sin_en {
            f.sin = dc.highpass(&mut self.dc[3], sin_2pi_9(p) + self.sin_mb.shift());
        }
    }
}

mod id {
    pub const SYNC: usize = 1;
    pub const FREQ: usize = 2;
    pub const FM: usize = 4;
    pub const PW: usize = 5;
    pub const PW_CV: usize = 6;
    pub const LINEAR: usize = 7;
    pub const IN_PITCH: usize = 0;
    pub const IN_FM: usize = 1;
    pub const IN_SYNC: usize = 2;
    pub const IN_PW: usize = 3;
    pub const OUT_SIN: usize = 0;
    pub const OUT_TRI: usize = 1;
    pub const OUT_SAW: usize = 2;
    pub const OUT_SQR: usize = 3;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.core.vco",
    name: "Core VCO",
    family: "Core",
    description: "Alias-free analog-style oscillator with sine, triangle, saw and square, soft/hard sync and through-zero linear FM",
    tags: &["oscillator", "vco", "poly"],
    hp: 9,
    params: &[
        ParamSpec::knob("Mode (unused)", 0.0, 1.0, 1.0),
        ParamSpec::switch("Sync mode", 0.0, 1.0, 1.0, &["Soft", "Hard"]),
        ParamSpec::knob("Frequency", -76.0, 76.0, 0.0).unit(" Hz", FREQ_SEMITONE, FREQ_C4, 0.0),
        ParamSpec::knob("Fine (unused)", -1.0, 1.0, 0.0),
        ParamSpec::knob("Frequency modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pulse width", 0.01, 0.99, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pulse width modulation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("FM mode", 0.0, 1.0, 0.0, &["1V/octave", "Linear"]),
    ],
    inputs: &["1V/octave pitch", "Frequency modulation", "Sync", "Pulse width modulation"],
    outputs: &["Sine", "Triangle", "Sawtooth", "Square"],
    lights: 5,
    origin: Origin { plugin: "Fundamental", model: "VCO", ..FUNDAMENTAL },
};

pub struct Vco {
    mb: Arc<MinBlep>,
    lanes: alloc::vec::Vec<Lane>,
    dc: OnePoleLowpass,
    light_div: ClockDivider,
}

impl Vco {
    pub fn new() -> Self {
        Self::with_minblep(Arc::new(MinBlep::new(Z, 16)))
    }
    /// Share the (16x16) minBLEP tables between instances.
    pub fn with_minblep(mb: Arc<MinBlep>) -> Self {
        Vco { mb, lanes: (0..16).map(|_| Lane::new()).collect(), dc: OnePoleLowpass::default(), light_div: ClockDivider::new(16) }
    }
}

impl Default for Vco {
    fn default() -> Self {
        Self::new()
    }
}

impl RackModule for Vco {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }
    fn on_sample_rate_change(&mut self, sr: f32) {
        self.dc.set_cutoff_approx((20.0 / sr).min(0.4));
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let freq_param = io.param(id::FREQ) / 12.0;
        let fm_param = io.param(id::FM);
        let pw_param = io.param(id::PW);
        let pw_cv = io.param(id::PW_CV);
        let linear = io.param(id::LINEAR) > 0.0;
        let mut f = Frame {
            soft: io.param(id::SYNC) <= 0.0,
            sync_enabled: io.inputs[id::IN_SYNC].is_connected(),
            sqr_en: io.outputs[id::OUT_SQR].is_connected(),
            saw_en: io.outputs[id::OUT_SAW].is_connected(),
            tri_en: io.outputs[id::OUT_TRI].is_connected(),
            sin_en: io.outputs[id::OUT_SIN].is_connected(),
            ..Frame::default()
        };
        let channels = io.inputs[id::IN_PITCH].channels().max(1);
        for c in 0..channels {
            let mut pitch = freq_param + io.inputs[id::IN_PITCH].poly_voltage(c);
            let fm = io.inputs[id::IN_FM].poly_voltage(c);
            let freq = if !linear {
                pitch += fm * fm_param;
                FREQ_C4 * exp2_taylor5(pitch)
            } else {
                FREQ_C4 * exp2_taylor5(pitch) + FREQ_C4 * fm * fm_param
            };
            f.freq = freq.clamp(0.0, args.sample_rate / 2.0);
            f.pulse_width = pw_param + io.inputs[id::IN_PW].poly_voltage(c) / 10.0 * pw_cv;
            f.sync = io.inputs[id::IN_SYNC].poly_voltage(c);
            self.lanes[c].process(&self.mb, &self.dc, &mut f, args.sample_time);
            io.outputs[id::OUT_SQR].voltages[c] = 5.0 * f.sqr;
            io.outputs[id::OUT_SAW].voltages[c] = 5.0 * f.saw;
            io.outputs[id::OUT_TRI].voltages[c] = 5.0 * f.tri;
            io.outputs[id::OUT_SIN].voltages[c] = 5.0 * f.sin;
        }
        for o in [id::OUT_SIN, id::OUT_TRI, id::OUT_SAW, id::OUT_SQR] {
            io.outputs[o].set_channels(channels);
        }
        if self.light_div.process() {
            let dt = args.sample_time * self.light_div.division as f32;
            if channels == 1 {
                let l = sin_2pi_9(self.lanes[0].phase);
                io.set_smooth_light(0, -l, dt);
                io.set_smooth_light(1, l, dt);
                io.lights[2] = 0.0;
            } else {
                io.lights[0] = 0.0;
                io.lights[1] = 0.0;
                io.lights[2] = 1.0;
            }
            io.lights[3] = linear as u8 as f32;
            io.lights[4] = f.soft as u8 as f32;
        }
    }
}
