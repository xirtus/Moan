// SPDX-License-Identifier: GPL-3.0-or-later
//! Modern oscillator: port of Surge XT `dsp/oscillators/ModernOscillator.cpp/.h`.
//! Copyright 2018-2026 the Surge Synth Team. GPL-3.0-or-later.
//!
//! The "Modern" oscillator is based on differentiated polynomial waveforms (DPW), described in
//! "Alias-Suppressed Oscillators Based on Differentiated Polynomial Waveforms". The idea: create
//! a polynomial which is the n-th integral of the desired function, differentiate it n times
//! numerically, output that; the numerical derivative averages over the discontinuities and
//! greatly reduces aliasing. We use the cubic representation (second anti-derivative) and take
//! the numerical second derivative, with phase normalised to -1..1:
//!
//! - Sawtooth: `g = (p^3 - p) / 6`.
//! - Square: `g = (Q p^2 + p) / 2` with `Q = p < 0 ? -1 : 1`.
//! - Pulse: two sawtooths phase shifted by the pulse width, subtracted.
//! - "Sine": a normalised parabola pair (see `dpw_multi_comp`).
//!
//! Because Surge can radically modulate pitch, at every sample we figure out the frequency
//! desired at that sample and evaluate the generators at phases (p, p-dp, p-2dp), using
//! `(u_i - 2 u_i-1 + u_i-2) / dt^2`. FM is a phase shift, sync runs two clocks and resets.
use crate::local_bb::{CharacterFilterF64, DriftLfo, LagF64, LipolOsF64, UnisonSetup};
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const MO_SAW_MIX: usize = 0;
pub const MO_PULSE_MIX: usize = 1;
pub const MO_TRI_MIX: usize = 2;
pub const MO_PULSE_WIDTH: usize = 3;
pub const MO_SYNC: usize = 4;
pub const MO_UNISON_DETUNE: usize = 5;
pub const MO_UNISON_VOICES: usize = 6;

/// `mo_multitypes`: what the third ("Triangle") slider plays. Stored in the low 4 bits of
/// the tri-mix parameter's `deform_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoMultitype {
    Triangle = 0,
    Square = 1,
    Sine = 2,
}

/// `mo_submask` deform flags on the tri-mix parameter.
pub const MO_SUBONE: i32 = 1 << 10;
pub const MO_SUBSKIPSYNC: i32 = 1 << 11;
pub const MO_SUBDOWNTWO: i32 = 1 << 12;

/// `mo_multitype_names`.
pub const MO_MULTITYPE_NAMES: [&str; 3] = ["Triangle", "Square", "Sine"];

/// The dynamic name of the tri-mix parameter (Surge `ModernTriName`): e.g. "Square Sub".
pub fn tri_mix_name(deform_type: i32) -> (&'static str, bool) {
    let mt = (deform_type & 0xF) as usize;
    (MO_MULTITYPE_NAMES[mt.min(2)], deform_type & MO_SUBONE != 0)
}

const DPW_ONE_OVER_SIX: f64 = 1.0 / 6.0;

#[inline]
fn b2f(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}

/// Cubic saw generator (p^3 - p)/6, phase p01 in [0,1) mapped to [-1,1].
#[inline]
fn dpw_saw_gen(p01: f64) -> f64 {
    let p = (p01 - 0.5) * 2.0;
    (p * p * p - p) * DPW_ONE_OVER_SIX
}

/// DPW saw component value at phase p (in [0,1)) with per-sample phase increment dp, using the
/// backward 3-point stencil (p, p-dp, p-2dp) centered at p-dp. Away from the wrap the numerical
/// second difference of the cubic is exactly the analytic saw at the lagged stencil centre.
#[inline]
fn dpw_saw_comp(p: f64, dp: f64, force_numeric: bool) -> f64 {
    if !force_numeric && p >= 3.0 * dp {
        let pc = p - dp; // lagged stencil center, still in [0,1) here
        return (pc - 0.5) * 2.0;
    }
    let mut p1 = p - dp;
    p1 += b2f(p1 < 0.0);
    let mut p2 = p - 2.0 * dp;
    p2 += b2f(p2 < 0.0);
    (dpw_saw_gen(p) + dpw_saw_gen(p2) - 2.0 * dpw_saw_gen(p1)) * (0.25 / (dp * dp))
}

/// DPW multitype (triangle / square / sine) component value. Triangle and square generators
/// are degree <= 3, so the analytic second derivative at the lagged center is exact away from
/// their corners. The sine generator is a quartic, so it always takes the numerical path.
#[inline]
fn dpw_multi_comp(mt: MoMultitype, p: f64, dp: f64, force_numeric: bool) -> f64 {
    let mut numeric = force_numeric || mt == MoMultitype::Sine;

    if !numeric {
        // Fall back to numerical near a generator corner / wrap.
        if mt == MoMultitype::Square {
            numeric = (p < 3.0 * dp) || ((p - 0.5).abs() < 3.0 * dp);
        }
        if mt == MoMultitype::Triangle {
            numeric = ((p - 0.25).abs() < 3.0 * dp) || ((p - 0.75).abs() < 3.0 * dp);
        }
    }

    if !numeric {
        let mut pc = p - dp;
        pc += b2f(pc < 0.0);
        let x = (pc - 0.5) * 2.0;
        if mt == MoMultitype::Square {
            return b2f(x < 0.0) * 2.0 - 1.0;
        }
        if mt == MoMultitype::Triangle {
            let mut tp = x + 0.5;
            tp -= b2f(tp > 1.0) * 2.0;
            let q = 1.0 - b2f(tp < 0.0) * 2.0;
            return 1.0 - 2.0 * q * tp;
        }
    }

    // Numerical second difference of the generator.
    let ph0 = p;
    let mut ph1 = p - dp;
    ph1 += b2f(ph1 < 0.0);
    let mut ph2 = p - 2.0 * dp;
    ph2 += b2f(ph2 < 0.0);

    let phs = [ph0, ph1, ph2];
    let mut g = [0.0f64; 3];
    for s in 0..3 {
        let pp = (phs[s] - 0.5) * 2.0;
        g[s] = multi_gen(mt, pp);
    }
    (g[0] + g[2] - 2.0 * g[1]) * (0.25 / (dp * dp))
}

/// The multitype generators at normalised phase `pp` in [-1, 1].
#[inline]
fn multi_gen(mt: MoMultitype, pp: f64) -> f64 {
    let p3 = pp * pp * pp;
    match mt {
        MoMultitype::Square => {
            let q = b2f(pp < 0.0) * 2.0 - 1.0;
            pp * (q * pp + 1.0) * 0.5
        }
        MoMultitype::Sine => {
            // -((1 - 2 * pos) * p4 + 2 * p3 - p) / 3 where (1 - 2 * pos) == 2 * signbit - 1
            let modpos = 2.0 * b2f(pp < 0.0) - 1.0;
            let p4 = p3 * pp;
            const OO3: f64 = 1.0 / 3.0;
            -(modpos * p4 + 2.0 * p3 - pp) * OO3
        }
        MoMultitype::Triangle => {
            let mut tp = pp + 0.5;
            tp -= b2f(tp > 1.0) * 2.0;
            let q = 1.0 - b2f(tp < 0.0) * 2.0;
            (2.0 + tp * tp * (3.0 - 2.0 * q * tp)) * DPW_ONE_OVER_SIX
        }
    }
}

#[allow(dead_code)]
pub struct ModernOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    /// Global patch Character, see [`crate::ClassicOscillator::character`].
    pub character: i32,
    pub multitype: MoMultitype,

    sawmix: LagF64,
    trimix: LagF64,
    sqrmix: LagF64,
    pwidth: LagF64,
    sync: LagF64,
    detune: LagF64,
    fmdepth: LagF64,
    dpbase: [LipolOsF64; MAX_UNISON],
    dspbase: [LipolOsF64; MAX_UNISON],
    subdpbase: LipolOsF64,
    subdspbase: LipolOsF64,

    char_filt: CharacterFilterF64,

    n_unison: i32,
    starting: bool,
    phase: [f64; MAX_UNISON],
    sphase: [f64; MAX_UNISON],
    sprior: [f64; MAX_UNISON],
    s_turn_frac: [f64; MAX_UNISON],
    s_turn_val: [f64; MAX_UNISON],
    subphase: f64,
    subsphase: f64,
    s_reset: [bool; MAX_UNISON],
    sub_reset: bool,
    unison_offsets: [f64; MAX_UNISON],
    mix_l: [f64; MAX_UNISON],
    mix_r: [f64; MAX_UNISON],
    drift_lfo: [DriftLfo; MAX_UNISON],
    cached_deform: i32,
}

impl ModernOscillator {
    pub fn new(_storage: &Storage) -> Self {
        ModernOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            character: 1,
            multitype: MoMultitype::Triangle,
            sawmix: LagF64::new(true),
            trimix: LagF64::new(true),
            sqrmix: LagF64::new(true),
            pwidth: LagF64::new(true),
            sync: LagF64::new(true),
            detune: LagF64::new(true),
            fmdepth: LagF64::new(true),
            dpbase: [LipolOsF64::new(); MAX_UNISON],
            dspbase: [LipolOsF64::new(); MAX_UNISON],
            subdpbase: LipolOsF64::new(),
            subdspbase: LipolOsF64::new(),
            char_filt: CharacterFilterF64::new(),
            n_unison: 1,
            starting: true,
            phase: [0.0; MAX_UNISON],
            sphase: [0.0; MAX_UNISON],
            sprior: [0.0; MAX_UNISON],
            s_turn_frac: [0.0; MAX_UNISON],
            s_turn_val: [0.0; MAX_UNISON],
            subphase: 0.0,
            subsphase: 0.0,
            s_reset: [false; MAX_UNISON],
            sub_reset: false,
            unison_offsets: [0.0; MAX_UNISON],
            mix_l: [1.0; MAX_UNISON],
            mix_r: [1.0; MAX_UNISON],
            drift_lfo: [DriftLfo::new(); MAX_UNISON],
            cached_deform: -1,
        }
    }

    pub fn set_character(&mut self, c: i32) {
        self.character = c;
    }

    /// `Oscillator::pitch_to_dphase`.
    #[inline]
    fn pitch_to_dphase(storage: &Storage, x: f32) -> f64 {
        MIDI_0_FREQ * storage.note_to_pitch(x) as f64 * storage.dsamplerate_os_inv
    }
    /// `Oscillator::pitch_to_dphase_with_absolute_offset`.
    #[inline]
    fn pitch_to_dphase_with_absolute_offset(storage: &Storage, x: f32, off: f32) -> f64 {
        (1.0f64).max(MIDI_0_FREQ * storage.note_to_pitch(x) as f64 + off as f64)
            * storage.dsamplerate_os_inv
    }

    fn process_sblk(
        &mut self,
        ctx: &OscCtx,
        mtype: MoMultitype,
        sub_octave: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm_depth: f32,
        saw_active: bool,
        pulse_active: bool,
        third_active: bool,
        need_saw: bool,
    ) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let mut submul = 1.0f32;
        let mut num_unison_voices = self.n_unison as usize;

        if sub_octave {
            let subdowntwo = o.p(MO_TRI_MIX).deform_type & MO_SUBDOWNTWO != 0;
            submul = 0.5f32 - (0.25f32 * if subdowntwo { 1.0 } else { 0.0 });
            if !need_saw {
                num_unison_voices = 1;
            }
        }

        let ud_p = o.p(MO_UNISON_DETUNE);
        let mut ud = ud_p.get_extended(o.f(MO_UNISON_DETUNE));
        // Pitch is used as given: smoothing it here would show up as portamento (#7224).
        let base_pitch = pitch as f64;

        self.sync.new_value(o.f(MO_SYNC).max(0.0) as f64);

        let mut abs_off = 0.0f32;
        if ud_p.absolute {
            abs_off = ud * 16.0;
            ud = 0.0;
        }

        for u in 0..num_unison_voices {
            let dval = self.drift_lfo[u].next(storage);
            let lfodetune = drift * dval;

            let pa = base_pitch + lfodetune as f64 + ud as f64 * self.unison_offsets[u];
            let offa = abs_off as f64 * self.unison_offsets[u];
            self.dpbase[u].new_value((0.5f64).min(Self::pitch_to_dphase_with_absolute_offset(
                storage,
                pa as f32,
                offa as f32,
            )));
            let pb =
                base_pitch + lfodetune as f64 + self.sync.v + ud as f64 * self.unison_offsets[u];
            self.dspbase[u].new_value((0.5f64).min(Self::pitch_to_dphase_with_absolute_offset(
                storage,
                pb as f32,
                offa as f32,
            )));
        }

        let subdt = drift * self.drift_lfo[0].val();

        self.subdpbase.new_value((0.5f64).min(
            Self::pitch_to_dphase(storage, (base_pitch + subdt as f64) as f32) * submul as f64,
        ));
        self.subdspbase.new_value((0.5f64).min(
            Self::pitch_to_dphase(storage, (base_pitch + subdt as f64 + self.sync.v) as f32)
                * submul as f64,
        ));
        self.sync.process();

        // Let people modulate outside the sliders a bit. but not catastrophically
        self.sawmix
            .new_value(b2f(saw_active) * 0.5 * limit_range(o.f(MO_SAW_MIX), -2.0, 2.0) as f64);
        self.sqrmix
            .new_value(b2f(pulse_active) * 0.5 * limit_range(o.f(MO_PULSE_MIX), -2.0, 2.0) as f64);
        self.trimix
            .new_value(b2f(third_active) * 0.5 * limit_range(o.f(MO_TRI_MIX), -2.0, 2.0) as f64);

        // Since we always use this multiplied by 2, put the mul here to save it later
        self.pwidth
            .new_value((2.0f32 * limit_range(1.0f32 - o.f(MO_PULSE_WIDTH), 0.01, 0.99)) as f64);

        let fv = (16.0f32 * fm_depth * fm_depth * fm_depth) as f64;
        self.fmdepth.new_value(fv);

        // Sync forces the full numerical path; away from sync the shortcut is exact.
        let sync_active = self.sync.v > 1e-4;

        let subsyncskip = o.p(MO_TRI_MIX).deform_type & MO_SUBSKIPSYNC != 0;

        for i in 0..BLOCK_SIZE_OS {
            let mut v_l = 0.0f64;
            let mut v_r = 0.0f64;
            let mut fm_phase_shift = 0.0f64;

            if let Some(master_osc) = fm {
                fm_phase_shift = 1.0 * self.fmdepth.v * master_osc[i] as f64;
            }

            // pwidth.v is already pulse width * 2; halve it back to a [0,1) phase offset
            let pw_half = self.pwidth.v * 0.5;

            for u in 0..num_unison_voices {
                let dp = self.dpbase[u].v;
                let dsp = self.dspbase[u].v;
                let mut pfm = self.sphase[u];

                if fm.is_some() {
                    pfm += fm_phase_shift;
                    // Have to use floor/ceil here because FM could be big
                    if pfm > 1.0 {
                        pfm -= pfm.floor();
                    } else if pfm < 0.0 {
                        pfm += -pfm.ceil() + 1.0;
                    }
                }

                let mut res: f64;

                if sync_active {
                    // Under sync use one shared stencil for all three components (the
                    // original fused form).
                    let denom = 0.25 / (dsp * dsp);
                    let phs = [
                        pfm,
                        pfm - dsp + b2f(pfm < dsp),
                        pfm - 2.0 * dsp + b2f(pfm < 2.0 * dsp),
                    ];
                    let mut s_b = [0.0f64; 3];
                    let mut o_b = [0.0f64; 3];
                    let mut t_b = [0.0f64; 3];

                    for s in 0..3 {
                        let p = (phs[s] - 0.5) * 2.0;
                        let p3 = p * p * p;
                        s_b[s] = (p3 - p) * DPW_ONE_OVER_SIX;

                        let mut pwp = p + self.pwidth.v;
                        pwp += if pwp > 1.0 { -2.0 } else { 0.0 };
                        o_b[s] = (pwp * pwp * pwp - pwp) * DPW_ONE_OVER_SIX;

                        t_b[s] = if sub_octave || !third_active {
                            0.0
                        } else {
                            multi_gen(mtype, p)
                        };
                    }

                    let saw = s_b[0] + s_b[2] - 2.0 * s_b[1];
                    let sawoff = o_b[0] + o_b[2] - 2.0 * o_b[1];
                    let tri = t_b[0] + t_b[2] - 2.0 * t_b[1];
                    let sqr = sawoff - saw;

                    // super important - you have to mix after differentiating to avoid zipper noise
                    res = (self.sawmix.v * saw + self.trimix.v * tri + self.sqrmix.v * sqr) * denom;
                } else {
                    // Saw: analytic away from the wrap, numerical near it.
                    let sawv = dpw_saw_comp(pfm, dsp, false);

                    // Pulse = saw(phase) - saw(phase + width)
                    let mut poff = pfm + pw_half;
                    poff -= b2f(poff >= 1.0);
                    let sqrv = dpw_saw_comp(poff, dsp, false) - sawv;

                    let triv = if sub_octave || !third_active {
                        0.0
                    } else {
                        dpw_multi_comp(mtype, pfm, dsp, false)
                    };

                    res = self.sawmix.v * sawv + self.trimix.v * triv + self.sqrmix.v * sqrv;
                }

                res = res * (1.0 - self.s_turn_frac[u]) + self.s_turn_frac[u] * self.s_turn_val[u];

                v_l += res * self.mix_l[u];
                v_r += res * self.mix_r[u];

                // we know phase is in 0,1 and dp is in 0,0.5
                self.phase[u] += dp;
                self.sphase[u] += dsp;
                self.s_turn_frac[u] = 0.0;

                if self.phase[u] > 1.0 {
                    self.phase[u] -= 1.0;

                    if self.s_reset[u] {
                        self.sphase[u] = self.phase[u] * dsp / dp;
                        self.sphase[u] -= self.sphase[u].floor(); // just in case we have a very high sync

                        // A little compensating turnover: linearly interpolate the prior phase
                        // forward one sample (sTurnVal) and average it into the next sample.
                        if self.sync.v > 1e-4 {
                            self.s_turn_frac[u] = 0.5;
                        }
                        self.s_turn_val[u] = res + (self.sprior[u] - res) * dsp;
                    }

                    self.s_reset[u] = !self.s_reset[u];
                }

                self.sprior[u] = res;

                self.sphase[u] -= b2f(self.sphase[u] > 1.0) * 1.0;

                self.dpbase[u].process();
                self.dspbase[u].process();
            }

            if sub_octave && third_active {
                let dp = self.subdpbase.v;
                let ss = b2f(subsyncskip);
                let dsp = ((1.0 - ss) * self.subdspbase.v) + (ss * dp);

                // FM can be large, so wrap the base phase into [0,1) first.
                let mut sub_p = self.subsphase + fm_phase_shift;
                sub_p -= sub_p.floor();

                let sub = dpw_multi_comp(mtype, sub_p, dsp, sync_active);

                v_l += self.trimix.v * sub;
                v_r += self.trimix.v * sub;

                self.subphase += dp;
                self.subsphase += dsp;

                if self.subphase > 1.0 {
                    self.subphase -= self.subphase.floor();
                    self.subsphase = self.subphase * dsp / dp;
                }
                if self.subsphase > 1.0 {
                    self.subsphase -= self.subsphase.floor();
                }
            }

            self.output[i] = v_l as f32;
            self.output_r[i] = v_r as f32;

            self.sawmix.process();
            self.trimix.process();
            self.sqrmix.process();
            self.pwidth.process();
            self.fmdepth.process();
            self.subdpbase.process();
            self.subdspbase.process();
        }

        if !stereo {
            for s in 0..BLOCK_SIZE_OS {
                self.output[s] = (0.5 * (self.output[s] + self.output_r[s]) as f64) as f32;
            }
        }
        if self.char_filt.do_filter {
            if stereo {
                self.char_filt
                    .process_block_stereo(&mut self.output, &mut self.output_r);
            } else {
                self.char_filt.process_block(&mut self.output);
            }
        }

        self.starting = false;
    }
}

impl Oscillator for ModernOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        self.pwidth.set_rate(0.001); // 4x slower
        self.sync.set_rate(0.001 * BLOCK_SIZE_OS as f64);

        self.n_unison = if is_display {
            1
        } else {
            limit_range_i(o.static_i(MO_UNISON_VOICES), 1, MAX_UNISON as i32)
        };

        let us = UnisonSetup::new(self.n_unison);

        for u in 0..self.n_unison as usize {
            self.unison_offsets[u] = us.detune(u as i32);
            let (l, r) = us.attenuated_pan_law_f64(u as i32);
            self.mix_l[u] = l;
            self.mix_r[u] = r;

            self.phase[u] = if o.retrigger() || is_display {
                Self::pitch_to_dphase(storage, pitch)
            } else {
                storage.rand_01() as f64
            };
            self.sphase[u] = self.phase[u];
            self.s_turn_frac[u] = 0.0;
            self.sprior[u] = 0.0;
            self.s_turn_val[u] = 0.0;

            self.drift_lfo[u].init(storage, nonzero_init_drift);

            self.s_reset[u] = false;
        }

        self.subphase = 0.0;
        self.subsphase = 0.0;

        // This is the same implementation as ClassicOscillator, just as doubles
        self.char_filt.init(storage, self.character);
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth_v: f32,
    ) {
        let o = &ctx.osc;
        let dt = o.p(MO_TRI_MIX).deform_type;
        if dt != self.cached_deform {
            self.cached_deform = dt;
            self.multitype = match self.cached_deform & 0xF {
                1 => MoMultitype::Square,
                2 => MoMultitype::Sine,
                // values outside the enum fall through every switch case in Surge and render
                // nothing; triangle is the closest well-defined behaviour.
                _ => MoMultitype::Triangle,
            };
        }

        let sub_oct = self.cached_deform & MO_SUBONE != 0;

        let saw_active = !o.p(MO_SAW_MIX).deactivated;
        let pulse_active = !o.p(MO_PULSE_MIX).deactivated;
        let third_active = !o.p(MO_TRI_MIX).deactivated;
        let need_saw = saw_active || pulse_active;

        let mt = self.multitype;
        self.process_sblk(
            ctx,
            mt,
            sub_oct,
            fm,
            pitch,
            drift,
            stereo,
            fmdepth_v,
            saw_active,
            pulse_active,
            third_active,
            need_saw,
        );
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for ModernOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[MO_SAW_MIX].set_type_with_label(Ct::percent_bipolar_deactivatable, "Sawtooth");
        p[MO_PULSE_MIX].set_type_with_label(Ct::percent_bipolar_deactivatable, "Pulse");
        // Dynamic name in Surge (see `tri_mix_name`): "Triangle", "Square Sub", ...
        p[MO_TRI_MIX].set_type_with_label(Ct::modern_trimix, "Triangle");
        p[MO_PULSE_WIDTH].set_type_with_label(Ct::percent, "Width");
        p[MO_PULSE_WIDTH].val_default.f = 0.5;
        p[MO_SYNC].set_type_with_label(Ct::syncpitch, "Sync");
        p[MO_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[MO_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
    }
    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[MO_SAW_MIX].val.f = 0.5;
        p[MO_SAW_MIX].deactivated = false;
        p[MO_PULSE_MIX].val.f = 0.0;
        p[MO_PULSE_MIX].deactivated = false;
        p[MO_TRI_MIX].val.f = 0.0;
        p[MO_TRI_MIX].deform_type = 0;
        p[MO_TRI_MIX].deactivated = false;
        p[MO_PULSE_WIDTH].val.f = 0.5;
        p[MO_SYNC].val.f = 0.0;
        p[MO_UNISON_DETUNE].val.f = 0.2;
        p[MO_UNISON_VOICES].val.i = 1;
    }
    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current: i32,
    ) {
        if streaming_revision <= 29 {
            let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
            p[MO_SAW_MIX].deactivated = false;
            p[MO_PULSE_MIX].deactivated = false;
            p[MO_TRI_MIX].deactivated = false;
        }
    }
}

/// Surge `ModernDynamicDeact`: the pulse width slider is deactivated whenever the pulse mix is.
pub fn pulse_width_deactivated(params: &[Parameter]) -> bool {
    params[sid::OSC_P0 + MO_PULSE_MIX].deactivated
}
