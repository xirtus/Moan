// SPDX-License-Identifier: GPL-3.0-or-later
//! Amp / filter envelope: port of Surge XT `dsp/modulators/ADSRModulationSource.h`
//! (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team; 2004-2018 Vember Audio).
use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::params::{sid, PData, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdsrState {
    Attack = 0,
    Decay,
    Sustain,
    Release,
    UberRelease,
    IdleWait1,
    Idle,
}

/// Index set of one envelope's params inside the scene block.
#[derive(Clone, Copy, Debug)]
pub struct AdsrIds {
    pub a: usize,
    pub a_s: usize,
    pub d: usize,
    pub d_s: usize,
    pub s: usize,
    pub r: usize,
    pub r_s: usize,
    pub mode: usize,
}
impl AdsrIds {
    pub const fn for_env(e: usize) -> Self {
        let b = sid::env(e);
        AdsrIds {
            a: b + sid::ENV_A,
            a_s: b + sid::ENV_A_S,
            d: b + sid::ENV_D,
            d_s: b + sid::ENV_D_S,
            s: b + sid::ENV_S,
            r: b + sid::ENV_R,
            r_s: b + sid::ENV_R_S,
            mode: b + sid::ENV_MODE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AdsrModulationSource {
    pub ids: AdsrIds,
    pub output: f32,
    phase: f32,
    sustain: f32,
    scalestage: f32,
    idlecount: i32,
    pub envstate: AdsrState,
    v_c1: f32,
    v_c1_delayed: f32,
    discharge: bool,
    ungate_hold: f32,
    pub correct_analog_mode: bool,
    corr_v_c1: f32,
    corr_v_c1_delayed: f32,
    corr_discharge: bool,
}

impl AdsrModulationSource {
    pub fn new(env: usize) -> Self {
        AdsrModulationSource {
            ids: AdsrIds::for_env(env),
            output: 0.0,
            phase: 0.0,
            sustain: 0.0,
            scalestage: 1.0,
            idlecount: 0,
            envstate: AdsrState::Attack,
            v_c1: 0.0,
            v_c1_delayed: 0.0,
            discharge: false,
            ungate_hold: 0.0,
            correct_analog_mode: false,
            corr_v_c1: 0.0,
            corr_v_c1_delayed: 0.0,
            corr_discharge: false,
        }
    }

    pub fn retrigger(&mut self, params: &[Parameter], lc: &[PData]) {
        self.retrigger_from(params, lc, 0.0);
    }
    pub fn retrigger_from(&mut self, params: &[Parameter], lc: &[PData], start: f32) {
        if self.envstate < AdsrState::Release {
            self.attack_from(params, lc, start);
        }
    }
    pub fn attack(&mut self, params: &[Parameter], lc: &[PData]) {
        self.attack_from(params, lc, 0.0);
    }
    pub fn attack_from(&mut self, params: &[Parameter], lc: &[PData], start: f32) {
        self.phase = 0.0;
        self.output = 0.0;
        self.idlecount = 0;
        self.scalestage = 1.0;
        if start > 0.0 {
            self.output = start;
            self.phase = match lc[self.ids.a_s].i {
                0 => self.output * self.output,
                1 => self.output,
                2 => self.output.sqrt(),
                _ => self.phase,
            };
        }
        self.v_c1 = start;
        self.v_c1_delayed = start;
        self.discharge = false;
        self.ungate_hold = 0.0;
        self.envstate = AdsrState::Attack;
        if (lc[self.ids.a].f - params[self.ids.a].val_min.f) < 0.01 {
            self.envstate = AdsrState::Decay;
            self.output = 1.0;
            self.phase = 1.0;
        }
    }
    pub fn release(&mut self) {
        self.scalestage = self.output;
        self.phase = 1.0;
        self.envstate = AdsrState::Release;
    }
    pub fn uber_release(&mut self) {
        self.scalestage = self.output;
        self.phase = 1.0;
        self.envstate = AdsrState::UberRelease;
    }
    pub fn is_idle(&self) -> bool {
        self.envstate == AdsrState::Idle && self.idlecount > 0
    }
    #[inline]
    pub fn get_output(&self) -> f32 {
        self.output
    }

    fn coeffs(&self, storage: &Storage, params: &[Parameter], lc: &[PData]) -> (f32, f32, f32) {
        let coeff_offset = 2.0 - (storage.samplerate / BLOCK_SIZE as f32).ln() / 2f32.ln();
        let ts = |id: usize| if params[id].temposync { storage.temposyncratio } else { 1.0 };
        let coef_a = 2f32.powf((coeff_offset - lc[self.ids.a].f * ts(self.ids.a)).min(0.0));
        let coef_d = 2f32.powf((coeff_offset - lc[self.ids.d].f * ts(self.ids.d)).min(0.0));
        let coef_r = if self.envstate == AdsrState::UberRelease {
            6.0
        } else {
            2f32.powf((coeff_offset - lc[self.ids.r].f * ts(self.ids.r)).min(0.0))
        };
        (coef_a, coef_d, coef_r)
    }

    pub fn process_block(&mut self, storage: &Storage, params: &[Parameter], lc: &[PData]) {
        let ids = self.ids;
        let r_gated = params[ids.r].deform_type != 0;
        if lc[ids.mode].i != 0 {
            // "analog" mode: charge / discharge a capacitor with a gate.
            if self.correct_analog_mode {
                self.do_correct_analog_mode(storage, params, lc);
                return;
            }
            let v_cc = 1.5f32;
            let gate = matches!(self.envstate, AdsrState::Attack | AdsrState::Decay);
            let v_gate = if gate { v_cc } else { 0.0 };
            let v_is_gate = v_gate > 0.0;
            self.discharge = (self.v_c1_delayed > 1.0 || self.discharge) && v_is_gate;
            self.v_c1_delayed = self.v_c1;
            let sparm = limit_range(lc[ids.s].f, 0.0, 1.0);
            let s2 = sparm * sparm;
            let v_attack = if self.discharge { 0.0 } else { v_gate };
            let v_decay = if self.discharge { s2 } else { v_cc };
            let v_release = v_gate;
            let diff_v_a = (v_attack - self.v_c1).max(0.0);
            let diff_vd_kernel = v_decay - self.v_c1;
            let dis_and_gate = self.discharge && v_is_gate;
            let diff_v_d = if dis_and_gate { diff_vd_kernel } else { diff_vd_kernel.min(0.0) };
            let diff_v_r = (v_release - self.v_c1).min(0.0);
            let (coef_a, coef_d, coef_r) = self.coeffs(storage, params, lc);
            self.v_c1 += diff_v_a * coef_a;
            self.v_c1 += diff_v_d * coef_d;
            self.v_c1 += diff_v_r * coef_r;
            self.output = self.v_c1;
            if gate {
                self.ungate_hold = self.output;
            } else if r_gated {
                self.output = self.ungate_hold;
            }
            const SILENCE_THRESHOLD: f32 = 1e-6;
            if !gate && !self.discharge && self.v_c1 < SILENCE_THRESHOLD {
                self.envstate = AdsrState::Idle;
                self.output = 0.0;
                self.idlecount += 1;
            }
        } else {
            let ts = |id: usize| if params[id].temposync { storage.temposyncratio } else { 1.0 };
            match self.envstate {
                AdsrState::Attack => {
                    self.phase += storage.envelope_rate_linear_nowrap(lc[ids.a].f) * ts(ids.a);
                    if self.phase >= 1.0 {
                        self.phase = 1.0;
                        self.envstate = AdsrState::Decay;
                        self.sustain = lc[ids.s].f;
                    }
                    match lc[ids.a_s].i {
                        0 => self.output = self.phase.sqrt(),
                        1 => self.output = self.phase,
                        2 => self.output = self.phase * self.phase,
                        _ => {}
                    }
                }
                AdsrState::Decay => {
                    let rate = storage.envelope_rate_linear_nowrap(lc[ids.d].f) * ts(ids.d);
                    let phase = self.phase;
                    let (mut l_lo, l_hi);
                    match lc[ids.d_s].i {
                        1 => {
                            let sx = phase.sqrt();
                            l_lo = phase - 2.0 * sx * rate + rate * rate;
                            l_hi = phase + 2.0 * sx * rate + rate * rate;
                            if (lc[ids.s].f < 1e-3 && phase < 1e-4) || (lc[ids.s].f == 0.0 && lc[ids.d].f < -7.0) {
                                l_lo = 0.0;
                            }
                            if rate > 1.0 && l_lo > lc[ids.s].f {
                                l_lo = lc[ids.s].f;
                            }
                        }
                        2 => {
                            let sx = phase.powf(0.3333333);
                            l_lo = phase - 3.0 * sx * sx * rate + 3.0 * sx * rate * rate - rate * rate * rate;
                            l_hi = phase + 3.0 * sx * sx * rate + 3.0 * sx * rate * rate + rate * rate * rate;
                        }
                        _ => {
                            l_lo = phase - rate;
                            l_hi = phase + rate;
                        }
                    }
                    // limit_range(x, lo, hi) with possibly lo > hi: C++ semantics (min then max)
                    let s = lc[ids.s].f;
                    self.phase = if s < l_lo { l_lo } else if s > l_hi { l_hi } else { s };
                    self.output = self.phase;
                }
                AdsrState::Release | AdsrState::UberRelease => {
                    if self.envstate == AdsrState::Release {
                        self.phase -= storage.envelope_rate_linear_nowrap(lc[ids.r].f) * ts(ids.r);
                    } else {
                        self.phase -= storage.envelope_rate_linear_nowrap(-6.5);
                    }
                    if !r_gated {
                        let mut o = self.phase;
                        for _ in 0..lc[ids.r_s].i {
                            o *= self.phase;
                        }
                        self.output = o * self.scalestage;
                    }
                    if self.phase < 0.0 {
                        self.envstate = AdsrState::Idle;
                        self.output = 0.0;
                    }
                }
                AdsrState::Idle => {
                    self.idlecount += 1;
                }
                _ => {}
            }
            self.output = limit_range(self.output, 0.0, 1.0);
        }
    }

    fn do_correct_analog_mode(&mut self, storage: &Storage, params: &[Parameter], lc: &[PData]) {
        let (coef_a, mut coef_d, coef_r) = self.coeffs(storage, params, lc);
        let v_cc = 1.01f32;
        let gate = matches!(self.envstate, AdsrState::Attack | AdsrState::Decay);
        let v_gate = if gate { v_cc } else { 0.0 };
        self.corr_discharge = (self.corr_v_c1_delayed >= 1.0 || self.corr_discharge) && gate;
        self.corr_v_c1_delayed = self.corr_v_c1;
        let s = limit_range(lc[self.ids.s].f, 0.0, 1.0);
        let norm_d = (1.0 - s).max(0.05);
        coef_d /= norm_d;
        let v_attack = if self.corr_discharge { 0.0 } else { v_gate };
        let v_decay = if self.corr_discharge { s } else { v_cc };
        let v_release = v_gate;
        let diff_v_a = (v_attack - self.corr_v_c1).max(0.0);
        let diff_v_d = if self.corr_discharge && gate { v_decay - self.corr_v_c1 } else { (v_decay - self.corr_v_c1).min(0.0) };
        let diff_v_r = (v_release - self.corr_v_c1).min(0.0);
        self.corr_v_c1 += diff_v_a * coef_a;
        self.corr_v_c1 += diff_v_d * coef_d;
        self.corr_v_c1 += diff_v_r * coef_r;
        self.output = self.corr_v_c1;
        if !gate && !self.corr_discharge && self.corr_v_c1 < 1e-6 {
            self.output = 0.0;
        }
    }
}
