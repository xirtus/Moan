// SPDX-License-Identifier: GPL-3.0-or-later
//! Sine oscillator: port of Surge XT `src/common/dsp/oscillators/SineOscillator.cpp/.h`
//! (Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio).
//!
//! # Sine Oscillator Optimization Strategy (upstream notes)
//!
//! With Surge 1.9 the inner unison loop was SSE-ified over unison and the 32 shape modes became
//! compile-time templates, each written as an SSE operation on sin/cos. Here each mode is the
//! lane-wise scalar version of that SSE operation (same arithmetic, same comparisons), and the
//! unison loop runs over `[f32; 4]` groups exactly like the C++.

use crate::local_bb::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const SINE_SHAPE: usize = 0;
pub const SINE_FEEDBACK: usize = 1;
pub const SINE_FMMODE: usize = 2;
pub const SINE_LOWCUT: usize = 3;
pub const SINE_HIGHCUT: usize = 4;
pub const SINE_UNISON_DETUNE: usize = 5;
pub const SINE_UNISON_VOICES: usize = 6;

/// Number of shape modes (`ct_sineoscmode` max + 1).
pub const N_SINE_MODES: i32 = 32;

#[inline]
fn sel(m: bool, a: f32) -> f32 {
    // SSE `and_ps(mask, a)`
    if m {
        a
    } else {
        0.0
    }
}
#[inline]
fn blend(m: bool, a: f32, b: f32) -> f32 {
    // `add_ps(and_ps(m, a), andnot_ps(m, b))`
    sel(m, a) + sel(!m, b)
}
#[inline]
fn calcquadrant_sse(s: f32, c: f32) -> f32 {
    let slt = sel(s <= 0.0, 1.0);
    let clt = sel(c <= 0.0, 1.0);
    // quadrant
    // 1: sin > cos > so this is 0 + 0 - 0 + 1 = 1
    // 2: sin > cos < so this is 0 + 1 - 0 + 1 = 2
    // 3: sin < cos < so this is 3 + 1 - 2 + 1 = 3
    // 4: sin < cos > so this is 3 + 0 - 0 + 1 = 4
    let thsx = 3.0 * slt;
    let twsc = 2.0 * (slt * clt);
    (thsx + clt) + (1.0 - twsc)
}

/// One lane of `valueFromSinAndCosForMode<mode>`: the shape for a given sin/cos pair.
#[inline]
pub fn value_from_sin_and_cos(s: f32, c: f32, mode: i32) -> f32 {
    match mode {
        // mode zero is just sine obviously
        0 => s,
        1 => {
            let h1 = s >= 0.0;
            let c2x = 1.0 - 2.0 * (s * s);
            let uh = 0.5 * (1.0 - c2x);
            let lh = 0.5 * (c2x - 1.0);
            blend(h1, uh, lh)
        }
        // First half of sine.
        2 => sel(s >= 0.0, s),
        3 => {
            let h1 = s >= 0.0;
            let c2x = 1.0 - 2.0 * (s * s);
            let uh = 0.5 * (1.0 - c2x);
            sel(h1, uh)
        }
        // Sine 2x in first half
        4 => {
            let s2x = 2.0 * (s * c);
            sel(s >= 0.0, s2x)
        }
        // This is basically a double frequency shape 0 in the first half only
        5 => {
            let s2x = 2.0 * (s * c);
            let c2x = 1.0 - 2.0 * (s * s);
            let v1 = value_from_sin_and_cos(s2x, c2x, 1);
            sel(s >= 0.0, v1)
        }
        // abs(Sine 2x in first half)
        6 => value_from_sin_and_cos(s, c, 4).abs(),
        7 => value_from_sin_and_cos(s, c, 5).abs(),
        // 2 * First half of sin - 1
        8 => {
            let fhs = sel(s >= 0.0, s);
            2.0 * fhs - 1.0
        }
        // zero out quadrant 1 and 3 which are quadrants where C and S have the same sign
        9 => sel((s * c) <= 0.0, s),
        // zero out quadrant 2 and 3 which are quadrants where C and S have the different sign
        10 => sel((s * c) >= 0.0, s),
        11 => {
            let q = value_from_sin_and_cos(s, c, 3);
            2.0 * q - 1.0
        }
        // Flip sign of sin2x in quadrant 2 or 3 (when cosine is negative)
        12 => {
            let s2x = 2.0 * (s * c);
            let q23 = c >= 0.0;
            let mul = blend(q23, 1.0, -1.0);
            s2x * mul
        }
        // Flip sign of sin2x in quadrant 3  (when sine is negative)
        // and zero it in quadrant 2 and 4 (when sine and cos have different signs or s2x is negative)
        13 => {
            let s2x = 2.0 * (s * c);
            let q13 = s2x >= 0.0;
            let q2 = s <= 0.0;
            let signflip = 1.0 - sel(q2, 2.0);
            sel(q13, signflip * s2x)
        }
        // abs of cos2x in the first half
        14 => {
            let c2x = 1.0 - 2.0 * (s * s);
            sel(s >= 0.0, c2x.abs())
        }
        // 1 - sinx in quadrant 1, -1-sinx in quadrant 4, zero otherwise
        15 => {
            let h1 = s >= 0.0;
            let sig = blend(h1, 1.0 - s, -1.0 - s);
            sel(c >= 0.0, sig)
        }
        // 1 - sinx in quadrant 1, cosx - 1 in quadrant 4, zero otherwise
        16 => {
            let h1 = s >= 0.0;
            let sig = blend(h1, 1.0 - s, c - 1.0);
            sel(c >= 0.0, sig)
        }
        // 1-sinx in 1,2; -1-sinx in 3,4
        17 => {
            let h1 = s >= 0.0;
            let sw = sel(h1, 1.0) - sel(!h1, 1.0); // this is now 1 1 -1 -1
            sw - s
        }
        // sin2x in 1, cosx in 23, -sin2x in 4
        18 => {
            let h1 = s >= 0.0;
            let sw = sel(h1, 1.0) - sel(!h1, 1.0);
            let s2x = 2.0 * (s * c);
            let q23 = c <= 0.0;
            blend(q23, c, sw * s2x)
        }
        19 => {
            let s2x = 2.0 * (s * c);
            let c2x = 1.0 - 2.0 * (s * s);
            let s4x = 2.0 * (s2x * c2x);
            let h1 = s >= 0.0;
            let q23 = c >= 0.0;
            let fh = sel(q23, s2x) - sel(!q23, s4x);
            blend(h1, fh, s)
        }
        // Sine in quadrants 2 and 4; +/-1 in quadrants 1 and 3.
        20 => {
            let q13 = (s * c) >= 0.0;
            let h12 = s >= 0.0;
            let mv = sel(h12, 1.0) - sel(!h12, 1.0);
            sel(!q13, mv) + sel(q13, s)
        }
        21 => {
            let q13 = (s * c) >= 0.0;
            let h12 = s >= 0.0;
            let mv = sel(h12, 1.0) - sel(!h12, 1.0);
            sel(q13, mv) + sel(!q13, s)
        }
        22 => sel(c >= 0.0, s),
        23 => sel(c <= 0.0, s),
        24 => {
            let onems = 1.0 - s;
            let sp = s >= 0.0;
            sel(sp, onems) + sel(!sp, s)
        }
        25 => {
            let s2x = 2.0 * (s * c);
            let qv = calcquadrant_sse(s, c);
            sel(s >= 0.0, s2x / qv)
        }
        // Zero out sine in quadrant 3 (which is cos and sin are both negative)
        26 => sel(!(s <= 0.0 && c <= 0.0), s),
        27 => {
            let s2x = 2.0 * (s * c);
            let qv = calcquadrant_sse(s, c);
            s2x / qv
        }
        // quadrant 1: 1 - cosx; 2: 1 + cosx; 3: -1 - cosx; 4: -1 + cosx
        28 => {
            let h1 = s >= 0.0;
            let sw = sel(h1, 1.0) - sel(!h1, 1.0); // this is now 1 1 -1 -1
            let q24 = (s * c) < 0.0;
            let pm = sel(q24, 1.0) - sel(!q24, 1.0); // this is -1 1 -1 1
            sw + pm * c
        }
        // 1 -/+ cosx in first half only
        29 => {
            let h1 = s >= 0.0;
            let q2 = h1 && c <= 0.0;
            let fh = sel(h1, 1.0);
            let cx = fh * (c * (-1.0 + 2.0 * sel(q2, 1.0)));
            fh + cx
        }
        30 => {
            let s2x = 2.0 * (s * c);
            let c2x = 1.0 - 2.0 * (s * s);
            let v1 = value_from_sin_and_cos(s2x, c2x, 28);
            sel(s >= 0.0, v1)
        }
        31 => value_from_sin_and_cos(s, c, 30).abs(),
        _ => 0.0,
    }
}

pub struct SineOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    sine: [SurgeQuadrOsc; MAX_UNISON],
    phase: [f64; MAX_UNISON],
    omega_prior: [f64; MAX_UNISON],
    omega_prior_valid: bool,
    drift_lfo: [DriftLfo; MAX_UNISON],
    char_filt: CharacterFilter,
    fb_val: f32,
    playingramp: [f32; MAX_UNISON],
    dplaying: f32,
    fm_depth: LagF64,
    fb: LagF64,
    n_unison: usize,
    out_attenuation: f32,
    out_attenuation_inv: f32,
    detune_bias: f32,
    detune_offset: f32,
    pan_l: [f32; MAX_UNISON],
    pan_r: [f32; MAX_UNISON],
    lastvalue: [[f32; MAX_UNISON]; 2],
    firstblock: bool,
    lp: BiquadFilter,
    hp: BiquadFilter,
    /// Patch "Character" (Surge `storage->getPatch().character`), read at `init`. 1 = neutral.
    pub character: i32,
}

impl SineOscillator {
    pub fn new(_storage: &Storage) -> Self {
        SineOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            sine: [SurgeQuadrOsc::new(); MAX_UNISON],
            phase: [0.0; MAX_UNISON],
            omega_prior: [0.0; MAX_UNISON],
            omega_prior_valid: false,
            drift_lfo: [DriftLfo::new(); MAX_UNISON],
            char_filt: CharacterFilter::new(),
            fb_val: 0.0,
            playingramp: [0.0; MAX_UNISON],
            dplaying: 0.0,
            fm_depth: LagF64::new(),
            fb: LagF64::new(),
            n_unison: 1,
            out_attenuation: 1.0,
            out_attenuation_inv: 1.0,
            detune_bias: 1.0,
            detune_offset: 0.0,
            pan_l: [0.0; MAX_UNISON],
            pan_r: [0.0; MAX_UNISON],
            lastvalue: [[0.0; MAX_UNISON]; 2],
            firstblock: true,
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            character: 1,
        }
    }

    fn prepare_unison(&mut self, voices: usize, storage: &Storage) {
        let us = UnisonSetup::new(voices as i32);
        self.out_attenuation_inv = us.attenuation_inv();
        self.out_attenuation = 1.0f32 / self.out_attenuation_inv;
        self.detune_bias = us.detune_bias();
        self.detune_offset = us.detune_offset();
        for v in 0..voices {
            let (l, r) = us.pan_law(v as i32);
            self.pan_l[v] = l;
            self.pan_r[v] = r;
        }
        // normalize to be sample rate independent amount of time for 50 44.1k samples
        self.dplaying = (1.0 / 50.0 * 44100.0 / storage.samplerate as f64) as f32;
        self.playingramp[0] = 1.0;
        for i in 1..voices {
            self.playingramp[i] = 0.0;
        }
    }

    #[inline]
    fn pitch_to_omega(storage: &Storage, x: f32) -> f64 {
        2.0 * PI_F64 * MIDI_0_FREQ * storage.note_to_pitch(x) as f64 * storage.dsamplerate_os_inv
    }

    fn unison_detune(&self, ctx: &OscCtx, l: usize, pitch: f32) -> f64 {
        let p = ctx.osc.p(SINE_UNISON_DETUNE);
        let ud = p.get_extended(ctx.osc.f(SINE_UNISON_DETUNE));
        if p.absolute {
            ((ud * ctx
                .storage
                .note_to_pitch_inv_ignoring_tuning(pitch.min(148.0))
                * 16.0) as f64
                / 0.9443)
                * (self.detune_bias * l as f32 + self.detune_offset) as f64
        } else {
            (ud * (self.detune_bias * l as f32 + self.detune_offset)) as f64
        }
    }

    fn apply_filter(&mut self, ctx: &OscCtx) {
        let st = ctx.storage;
        let lc = ctx.osc.p(SINE_LOWCUT);
        let hc = ctx.osc.p(SINE_HIGHCUT);
        if !lc.deactivated {
            let pv = limit_range(ctx.osc.f(SINE_LOWCUT), lc.val_min.f, lc.val_max.f);
            self.hp.coeff_hp(
                BiquadFilter::calc_omega(st, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        if !hc.deactivated {
            let pv = limit_range(ctx.osc.f(SINE_HIGHCUT), hc.val_min.f, hc.val_max.f);
            self.lp.coeff_lp2b(
                BiquadFilter::calc_omega(st, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        for k in (0..BLOCK_SIZE_OS).step_by(BLOCK_SIZE) {
            if !lc.deactivated {
                self.hp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            if !hc.deactivated {
                self.lp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
        }
    }

    fn process_block_internal(
        &mut self,
        ctx: &OscCtx,
        mode: i32,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth: f32,
    ) {
        let st = ctx.storage;
        let nu = self.n_unison;
        let mut omega = [0.0f64; MAX_UNISON];
        for l in 0..nu {
            let mut detune = (drift * self.drift_lfo[l].next(st)) as f64;
            if nu > 1 {
                detune += self.unison_detune(ctx, l, pitch);
            }
            omega[l] = PI_F64.min(Self::pitch_to_omega(st, (pitch as f64 + detune) as f32));
        }

        // Pitch only arrives once per block. Holding omega constant across the block steps the
        // instantaneous frequency at the block rate, which puts sidebands at multiples of the
        // block rate around the fundamental whenever pitch is modulated (see issue #3784). So
        // ramp the phase increment across the block instead, with the slope of the change since
        // the prior block. The ramp is centered on this block's omega rather than running from
        // the prior one, so the phase advance over the whole block is exactly what it was with
        // a constant omega.
        if !self.omega_prior_valid {
            self.omega_prior[..nu].copy_from_slice(&omega[..nu]);
            self.omega_prior_valid = true;
        }
        let mut omega_curr = [0.0f64; MAX_UNISON];
        let mut omega_step = [0.0f64; MAX_UNISON];
        for l in 0..nu {
            omega_step[l] = (omega[l] - self.omega_prior[l]) * BLOCK_SIZE_OS_INV as f64;
            omega_curr[l] = omega[l] - omega_step[l] * 0.5 * (BLOCK_SIZE_OS - 1) as f64;
            self.omega_prior[l] = omega[l];
        }

        let mut fv = (32.0 * PI_F64 * fmdepth as f64 * fmdepth as f64 * fmdepth as f64) as f32;
        // See issue 2619. At worst case we move phase by fv * 1. Since we need phase to be in
        // -Pi,Pi, that means if fv / Pi > 1e5 or so we have float precision problems. So lets
        // clamp fv.
        fv = limit_range(fv, -1.0e6, 1.0e6);
        self.fm_depth.new_value(fv as f64);
        self.fb.new_value(self.fb_val as f64);

        let mut playramp = [[0.0f32; 4]; 4];
        let mut dramp = [[0.0f32; 4]; 4];
        if self.firstblock {
            for i in 0..4 {
                playramp[i] = [0.0; 4];
                dramp[i] = [BLOCK_SIZE_OS_INV; 4];
            }
            playramp[0][0] = 1.0;
            dramp[0][0] = 0.0;
        } else {
            for i in 0..4 {
                playramp[i] = [1.0; 4];
                dramp[i] = [0.0; 4];
            }
        }
        self.firstblock = false;

        let fb_mode = ctx.osc.p(SINE_FEEDBACK).deform_type;
        let (fb0weight, fb1weight) = if fb_mode == 1 {
            (0.5f32, 0.5f32)
        } else {
            (0.0f32, 1.0f32)
        };

        let mut olv = [0.0f32; MAX_UNISON];
        let mut orv = [0.0f32; MAX_UNISON];

        for k in 0..BLOCK_SIZE_OS {
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;
            let fmpd = match fm {
                Some(m) => (self.fm_depth.v * m[k] as f64) as f32,
                None => 0.0,
            };
            let fbv = self.fb.v.abs() as f32;
            let fbneg = (self.fb.v as f32) < 0.0;

            let mut u = 0;
            while u < nu {
                for j in 0..4 {
                    let ui = u + j;
                    let ph = self.phase[ui] as f32;
                    let lv0 = self.lastvalue[0][ui];
                    let lv1 = self.lastvalue[1][ui];
                    let lv = lv0 * fb0weight + lv1 * fb1weight;
                    let fba = (sel(fbneg, lv * lv) + sel(!fbneg, lv)) * fbv;
                    let mut x = (ph + fba) + fmpd;
                    x = clamp_to_pi_range_sse(x);
                    let sxl = fastsin(x);
                    let cxl = fastcos(x);
                    let out_local = value_from_sin_and_cos(sxl, cxl, mode);
                    let ramp = playramp[u >> 2][j];
                    let olpr = out_local * ramp;
                    playramp[u >> 2][j] += dramp[u >> 2][j];
                    olv[ui] = (self.pan_l[ui] * olpr) * self.out_attenuation;
                    orv[ui] = (self.pan_r[ui] * olpr) * self.out_attenuation;
                    self.lastvalue[0][ui] = lv1;
                    self.lastvalue[1][ui] = out_local;
                }
                u += 4;
            }

            for u in 0..nu {
                out_l += olv[u];
                out_r += orv[u];
                // These are doubles and need to be so keep it unrolled
                self.phase[u] += omega_curr[u];
                self.phase[u] -= (self.phase[u] > PI_F64) as i32 as f64 * 2.0 * PI_F64;
                omega_curr[u] += omega_step[u];
            }

            self.fm_depth.process();
            self.fb.process();

            if stereo {
                self.output[k] = out_l;
                self.output_r[k] = out_r;
            } else {
                self.output[k] = (out_l + out_r) / 2.0;
            }
        }
        self.apply_filter(ctx);
    }

    fn process_block_legacy(
        &mut self,
        ctx: &OscCtx,
        mode: i32,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth: f32,
    ) {
        let st = ctx.storage;
        let nu = self.n_unison;
        let mut omega = [0.0f64; MAX_UNISON];

        // the non-legacy path's omega ramp must not start from a stale value if behavior is
        // switched
        self.omega_prior_valid = false;

        if let Some(master) = fm {
            for l in 0..nu {
                let mut detune = (drift * self.drift_lfo[l].next(st)) as f64;
                if nu > 1 {
                    detune += self.unison_detune(ctx, l, pitch);
                }
                omega[l] = PI_F64.min(Self::pitch_to_omega(st, (pitch as f64 + detune) as f32));
            }
            self.fm_depth.new_value(fmdepth as f64);

            for k in 0..BLOCK_SIZE_OS {
                let mut out_l = 0.0f32;
                let mut out_r = 0.0f32;
                for u in 0..nu {
                    let ph = self.phase[u] as f32;
                    let out_local = value_from_sin_and_cos(fastsin(ph), fastcos(ph), mode);
                    out_l +=
                        (self.pan_l[u] * out_local) * self.out_attenuation * self.playingramp[u];
                    out_r +=
                        (self.pan_r[u] * out_local) * self.out_attenuation * self.playingramp[u];
                    if self.playingramp[u] < 1.0 {
                        self.playingramp[u] += self.dplaying;
                    }
                    if self.playingramp[u] > 1.0 {
                        self.playingramp[u] = 1.0;
                    }
                    self.phase[u] += omega[u] + master[k] as f64 * self.fm_depth.v;
                    self.phase[u] = clamp_to_pi_range(self.phase[u] as f32) as f64;
                }
                self.fm_depth.process();
                if stereo {
                    self.output[k] = out_l;
                    self.output_r[k] = out_r;
                } else {
                    self.output[k] = (out_l + out_r) / 2.0;
                }
            }
        } else {
            for l in 0..nu {
                let mut detune = (drift * self.drift_lfo[l].next(st)) as f64;
                if nu > 1 {
                    let ud = ctx
                        .osc
                        .p(SINE_UNISON_DETUNE)
                        .get_extended(ctx.osc.f(SINE_UNISON_DETUNE));
                    detune += (ud * (self.detune_bias * l as f32 + self.detune_offset)) as f64;
                }
                omega[l] = PI_F64.min(Self::pitch_to_omega(st, (pitch as f64 + detune) as f32));
                self.sine[l].set_rate(omega[l] as f32);
            }
            for k in 0..BLOCK_SIZE_OS {
                let mut out_l = 0.0f32;
                let mut out_r = 0.0f32;
                for u in 0..nu {
                    self.sine[u].process();
                    let sinx = self.sine[u].r;
                    let cosx = self.sine[u].i;
                    let out_local = value_from_sin_and_cos(sinx, cosx, mode);
                    out_l +=
                        (self.pan_l[u] * out_local) * self.out_attenuation * self.playingramp[u];
                    out_r +=
                        (self.pan_r[u] * out_local) * self.out_attenuation * self.playingramp[u];
                    if self.playingramp[u] < 1.0 {
                        self.playingramp[u] += self.dplaying;
                    }
                    if self.playingramp[u] > 1.0 {
                        self.playingramp[u] = 1.0;
                    }
                }
                if stereo {
                    self.output[k] = out_l;
                    self.output_r[k] = out_r;
                } else {
                    self.output[k] = (out_l + out_r) / 2.0;
                }
            }
        }
    }

    fn run_char_filter(&mut self, stereo: bool) {
        if self.char_filt.do_filter {
            if stereo {
                self.char_filt
                    .process_block_stereo(&mut self.output, &mut self.output_r);
            } else {
                self.char_filt.process_block(&mut self.output);
            }
        }
    }
}

impl Oscillator for SineOscillator {
    fn init(&mut self, ctx: &OscCtx, _pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let st = ctx.storage;
        let o = &ctx.osc;
        self.n_unison =
            limit_range_i(o.static_i(SINE_UNISON_VOICES), 1, MAX_UNISON as i32) as usize;
        if is_display {
            self.n_unison = 1;
        }
        self.prepare_unison(self.n_unison, st);
        for i in 0..self.n_unison {
            // phase in range -PI to PI
            self.phase[i] = if o.retrigger() || is_display {
                0.0
            } else {
                2.0 * PI_F64 * st.rand_01() as f64 - PI_F64
            };
            self.lastvalue[0][i] = 0.0;
            self.lastvalue[1][i] = 0.0;
            self.drift_lfo[i].init(nonzero_init_drift, st);
            self.sine[i].set_phase(self.phase[i] as f32);
        }
        self.firstblock = o.retrigger() || is_display;
        self.omega_prior_valid = false;
        self.fb_val = 0.0;

        self.hp.coeff_instantize();
        self.lp.coeff_instantize();
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(st, o.p(SINE_LOWCUT).val.f as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(st, o.p(SINE_HIGHCUT).val.f as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );

        self.char_filt.init(self.character, st);
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fm_depth: f32,
    ) {
        let mode = ctx.osc.i(SINE_SHAPE);
        // the C++ mode switches have no default case: an out-of-range mode leaves the output
        // as it was (but the filters still run)
        let valid = (0..N_SINE_MODES).contains(&mode);
        if ctx.osc.i(SINE_FMMODE) == 0 {
            if valid {
                self.process_block_legacy(ctx, mode, pitch, drift, stereo, fm, fm_depth);
            }
            self.apply_filter(ctx);
            self.run_char_filter(stereo);
            return;
        }
        self.fb_val = ctx
            .osc
            .p(SINE_FEEDBACK)
            .get_extended(ctx.osc.f(SINE_FEEDBACK));
        if valid {
            self.process_block_internal(ctx, mode, pitch, drift, stereo, fm, fm_depth);
        }
        self.run_char_filter(stereo);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for SineOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[SINE_SHAPE].set_type_with_label(Ct::sineoscmode, "Shape");
        p[SINE_FEEDBACK].set_type_with_label(Ct::osc_feedback_negative, "Feedback");
        p[SINE_FMMODE].set_type_with_label(Ct::sinefmlegacy, "Behavior");
        p[SINE_LOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[SINE_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[SINE_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[SINE_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[SINE_SHAPE].val.i = 0;
        p[SINE_FEEDBACK].val.f = 0.0;
        p[SINE_FMMODE].val.i = 1;
        // low cut at the bottom
        p[SINE_LOWCUT].val.f = p[SINE_LOWCUT].val_min.f;
        p[SINE_LOWCUT].deactivated = true;
        // high cut at the top
        p[SINE_HIGHCUT].val.f = p[SINE_HIGHCUT].val_max.f;
        p[SINE_HIGHCUT].deactivated = true;
        p[SINE_UNISON_DETUNE].val.f = 0.1;
        p[SINE_UNISON_VOICES].val.i = 1;
    }

    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current_revision: i32,
    ) {
        {
            let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
            if streaming_revision <= 9 {
                p[SINE_SHAPE].val.i = p[SINE_SHAPE].val_min.i;
            }
            if streaming_revision <= 10 {
                p[SINE_FEEDBACK].val.f = 0.0;
                p[SINE_FMMODE].val.i = 0;
            }
            if streaming_revision <= 12 {
                // low cut at the bottom
                p[SINE_LOWCUT].val.f = p[SINE_LOWCUT].val_min.f;
                p[SINE_LOWCUT].deactivated = true;
                // high cut at the top
                p[SINE_HIGHCUT].val.f = p[SINE_HIGHCUT].val_max.f;
                p[SINE_HIGHCUT].deactivated = true;
                p[SINE_FEEDBACK].set_type(Ct::osc_feedback);

                const WAVE_REMAP: [i32; 20] = [
                    0, 8, 9, 10, 1, 11, 4, 12, 13, 2, 3, 5, 6, 7, 14, 15, 16, 17, 18, 19,
                ];
                // range checking for garbage data
                let v = p[SINE_SHAPE].val.i;
                if v < 0 || v as usize >= WAVE_REMAP.len() {
                    p[SINE_SHAPE].val.i = p[SINE_SHAPE].val_min.i;
                } else {
                    // make sure old patches still point to the correct waveforms
                    p[SINE_SHAPE].val.i = WAVE_REMAP[v as usize];
                }
            }
        }
        if streaming_revision <= 15 {
            params[sid::OSC_RETRIGGER].val.i = 1;
            // The C++ also sets `charFilt.doFilter = false` on the temporary oscillator instance
            // SurgePatch spawns for this call; that instance is discarded, so it has no effect.
        }
    }
}
