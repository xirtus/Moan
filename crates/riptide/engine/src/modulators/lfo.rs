// SPDX-License-Identifier: GPL-3.0-or-later
//! LFO / step sequencer / envelope / MSEG / formula modulator: port of Surge XT
//! `dsp/modulators/LFOModulationSource.cpp` (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team;
//! 2004-2018 Vember Audio).
use alloc::sync::Arc;
use symp_riptide_core::bb::rng::SurgeRng;
use symp_riptide_core::consts::{BLOCK_SIZE_OS, N_STEPSEQSTEPS};
use symp_riptide_core::params::{sid, PData, Parameter};
use symp_riptide_core::patchdata::{Mseg, StepSeq};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use super::mseg::{value_at as mseg_value_at, MsegEvaluatorState, MsegModel};
use crate::formula::{FormulaEvaluator, FormulaInputs, FormulaProgram, MAX_FORMULA_OUTPUTS};

pub const LT_SINE: i32 = 0;
pub const LT_TRI: i32 = 1;
pub const LT_SQUARE: i32 = 2;
pub const LT_RAMP: i32 = 3;
pub const LT_NOISE: i32 = 4;
pub const LT_SNH: i32 = 5;
pub const LT_ENVELOPE: i32 = 6;
pub const LT_STEPSEQ: i32 = 7;
pub const LT_MSEG: i32 = 8;
pub const LT_FORMULA: i32 = 9;

pub const LM_FREERUN: i32 = 0;
pub const LM_KEYTRIGGER: i32 = 1;
pub const LM_RANDOM: i32 = 2;

const TYPE_1: i32 = 0;
const TYPE_2: i32 = 1;
const TYPE_3: i32 = 2;

/// sst-waveshapers `wst_sine`.
const WST_SINE: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoEgState {
    Off = 0,
    Delay,
    Attack,
    Hold,
    Decay,
    Release,
    MsegRelease,
    Stuck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeRetriggerMode {
    FromZero,
    FromLast,
}

/// Everything the LFO reads but does not own, gathered per call (Surge keeps raw pointers).
pub struct LfoEnv<'a> {
    pub storage: &'a Storage,
    /// The scene parameter block (`sid` order).
    pub params: &'a [Parameter],
    /// The (possibly voice-modulated) local copy of the scene block.
    pub lc: &'a [PData],
    pub ss: &'a StepSeq,
    pub ms: &'a MsegModel,
    pub formula: Option<&'a Arc<FormulaProgram>>,
    /// Voice / scene data for formula `state`; LFO fields are filled in here.
    pub formula_inputs: Option<&'a FormulaInputs>,
    /// `LFOStorage::lfoExtraAmplitude == SCALED`.
    pub extra_amplitude_scaled: bool,
}

#[inline]
fn cubic_ipol(y0: f32, y1: f32, y2: f32, y3: f32, mu: f32) -> f32 {
    let mu2 = mu * mu;
    let a0 = y3 - y2 - y0 + y1;
    let a1 = y0 - y1 - a0;
    let a2 = y2 - y0;
    let a3 = y1;
    a0 * mu * mu2 + a1 * mu2 + a2 * mu + a3
}

#[inline]
fn quad_bspline(y0: f32, y1: f32, y2: f32, mu: f32) -> f32 {
    0.5 * (y2 * (mu * mu) + y1 * (-2.0 * mu * mu + 2.0 * mu + 1.0) + y0 * (mu * mu - 2.0 * mu + 1.0))
}

/// sst `correlated_noise_o2mk2_supplied_value`.
#[inline]
fn correlated_noise(lastval: &mut f32, lastval2: &mut f32, correlation: f32, rand11: f32) -> f32 {
    let mut wf = correlation;
    let mut wfabs = wf.abs() * 0.8;
    wfabs = 2.0 * wfabs - wfabs * wfabs;
    wf = if wf > 0.0 { wfabs } else { -wfabs };
    let m = 1.0 / (1.0 - wfabs).sqrt();
    *lastval2 = rand11 * (1.0 - wfabs) - wf * *lastval2;
    *lastval = *lastval2 * (1.0 - wfabs) - wf * *lastval;
    *lastval * m
}

#[inline]
fn value_to_normalized(p: &Parameter, f: f32) -> f32 {
    let d = p.val_max.f - p.val_min.f;
    if d == 0.0 { 0.0 } else { (f - p.val_min.f) / d }
}

/// Parameter indices of one LFO inside the scene block.
#[derive(Clone, Copy, Debug)]
struct Ids {
    shape: usize,
    rate: usize,
    startphase: usize,
    magn: usize,
    deform: usize,
    trigmode: usize,
    unipolar: usize,
    delay: usize,
    attack: usize,
    hold: usize,
    decay: usize,
    sustain: usize,
    release: usize,
}
impl Ids {
    const fn new(l: usize) -> Self {
        let b = sid::lfo(l);
        Ids {
            shape: b + sid::LFO_SHAPE,
            rate: b + sid::LFO_RATE,
            startphase: b + sid::LFO_PHASE,
            magn: b + sid::LFO_MAGNITUDE,
            deform: b + sid::LFO_DEFORM,
            trigmode: b + sid::LFO_TRIGMODE,
            unipolar: b + sid::LFO_UNIPOLAR,
            delay: b + sid::LFO_DELAY,
            attack: b + sid::LFO_ATTACK,
            hold: b + sid::LFO_HOLD,
            decay: b + sid::LFO_DECAY,
            sustain: b + sid::LFO_SUSTAIN,
            release: b + sid::LFO_RELEASE,
        }
    }
}

#[derive(Debug)]
pub struct LfoModulationSource {
    ids: Ids,
    pub lfo_index: usize,
    pub is_voice: bool,
    is_display: bool,
    pub env_retrig_mode: EnvelopeRetriggerMode,
    pub envelope_start: f32,
    pub env_val: f32,
    pub env_state: LfoEgState,
    pub retrigger_feg: bool,
    pub retrigger_aeg: bool,
    pub ever_attacked: bool,
    output_multi: [f32; MAX_FORMULA_OUTPUTS],
    pub msegstate: MsegEvaluatorState,
    pub formulastate: FormulaEvaluator,
    pub onepole_factor: f32,
    phase_initialized: bool,
    phase: f32,
    target: f32,
    noise: f32,
    noised1: f32,
    env_phase: f32,
    prior_phase: f32,
    unwrappedphase_intpart: i32,
    prior_step: i32,
    ratemult: f32,
    env_releasestart: f32,
    iout: f32,
    wf_history: [f32; 4],
    step: i32,
    shuffle_id: i32,
    onepole_state: [f32; 3],
    gen: SurgeRng,
}

impl LfoModulationSource {
    /// Surge `assign`. `lfo_index` is 0..12 within the scene.
    pub fn new(storage: &Storage, lfo_index: usize, is_display: bool) -> Self {
        let seed = if is_display { 46 } else { storage.rand_u32() };
        LfoModulationSource {
            ids: Ids::new(lfo_index),
            lfo_index,
            is_voice: lfo_index < symp_riptide_core::consts::N_LFOS_VOICE,
            is_display,
            env_retrig_mode: EnvelopeRetriggerMode::FromZero,
            envelope_start: 0.0,
            env_val: 0.0,
            env_state: LfoEgState::Stuck,
            retrigger_feg: false,
            retrigger_aeg: false,
            ever_attacked: false,
            output_multi: [0.0; MAX_FORMULA_OUTPUTS],
            msegstate: MsegEvaluatorState::with_seed(if is_display { 2112 } else { 1 }),
            formulastate: FormulaEvaluator::new(),
            onepole_factor: 0.0,
            phase_initialized: false,
            phase: 0.0,
            target: 0.0,
            noise: 0.0,
            noised1: 0.0,
            env_phase: 0.0,
            prior_phase: -1000.0,
            unwrappedphase_intpart: 0,
            prior_step: -1,
            ratemult: 1.0,
            env_releasestart: 0.0,
            iout: 0.0,
            wf_history: [0.0; 4],
            step: 0,
            shuffle_id: 0,
            onepole_state: [0.0; 3],
            gen: SurgeRng::new(seed.max(1)),
        }
    }

    #[inline]
    fn urng(&self) -> f32 {
        self.gen.unifpm1()
    }

    pub fn get_active_outputs(&self, params: &[Parameter]) -> usize {
        if params[self.ids.shape].val.i == LT_FORMULA { MAX_FORMULA_OUTPUTS } else { 3 }
    }
    #[inline]
    pub fn get_output(&self, which: usize) -> f32 {
        self.output_multi[which]
    }
    #[inline]
    pub fn get_phase(&self) -> f32 {
        self.phase
    }
    #[inline]
    pub fn get_int_phase(&self) -> i32 {
        self.unwrappedphase_intpart
    }
    #[inline]
    pub fn get_step(&self) -> i32 {
        self.step
    }

    fn bend1(&self, lc: &[PData], mut x: f32) -> f32 {
        let a = 0.5 * limit_range(lc[self.ids.deform].f, -3.0, 3.0);
        x = x - a * x * x + a;
        x = x - a * x * x + a;
        x
    }
    fn bend2(&self, lc: &[PData], mut x: f32) -> f32 {
        let a = lc[self.ids.deform].f;
        let tp = 2.0 * core::f32::consts::PI;
        x += 4.5 * a * (x * tp).sin() / tp;
        x
    }
    fn bend3(&self, lc: &[PData], mut x: f32) -> f32 {
        let a = lc[self.ids.deform].f;
        let tp = 2.0 * core::f32::consts::PI;
        x += 0.25;
        x += 4.5 * a * (x * tp).sin() / tp;
        x -= 0.25 + (a / tp);
        x
    }

    fn start_phase_clamped(&self, env: &LfoEnv) -> f32 {
        let s = env.params[self.ids.shape].val.i;
        let v = env.lc[self.ids.startphase].f;
        if s == LT_STEPSEQ || s == LT_FORMULA || s == LT_ENVELOPE || s == LT_MSEG {
            return v;
        }
        let max_phase = 1.0 - (1.0 / 360.0);
        v.clamp(0.0, max_phase)
    }

    fn mseg_envelope_phase_adjustment(&mut self, env: &LfoEnv) {
        if env.params[self.ids.shape].val.i == LT_MSEG
            && env.ms.edit_mode == Mseg::EDIT_ENVELOPE
            && env.ms.total_duration > 1.0
        {
            let p = self.phase as f64 * env.ms.total_duration as f64;
            let epi = p.trunc();
            self.phase = (p - epi) as f32;
            self.unwrappedphase_intpart = epi as i32;
        }
    }

    fn init_phase_from_start_phase(&mut self, env: &LfoEnv) {
        self.phase = self.start_phase_clamped(env);
        self.phase_initialized = true;
        let p = env.params;
        if p[self.ids.shape].val.i == LT_TRI && p[self.ids.rate].deactivated && !p[self.ids.unipolar].val.b() {
            self.phase += 0.25;
        }
        while self.phase < 0.0 {
            self.phase += 1.0;
        }
        while self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.unwrappedphase_intpart = 0;
        self.mseg_envelope_phase_adjustment(env);
    }

    fn formula_inputs(&self, env: &LfoEnv, released: bool) -> FormulaInputs {
        let p = env.params;
        let lc = env.lc;
        let id = self.ids;
        let mut fi = env.formula_inputs.cloned().unwrap_or_default();
        fi.released = released;
        fi.del = value_to_normalized(&p[id.delay], lc[id.delay].f);
        fi.a = value_to_normalized(&p[id.attack], lc[id.attack].f);
        fi.h = value_to_normalized(&p[id.hold], lc[id.hold].f);
        fi.dec = value_to_normalized(&p[id.decay], lc[id.decay].f);
        fi.s = value_to_normalized(&p[id.sustain], lc[id.sustain].f);
        fi.r = value_to_normalized(&p[id.release], lc[id.release].f);
        fi.rate = lc[id.rate].f;
        fi.amp = lc[id.magn].f;
        fi.phase = lc[id.startphase].f;
        fi.deform = lc[id.deform].f;
        fi.tempo = env.storage.temposyncratio * 120.0;
        fi.songpos = env.storage.songpos;
        fi.is_playing = env.storage.is_playing;
        fi.is_voice = self.is_voice;
        fi.lfo_id = self.lfo_index as i32;
        fi
    }

    fn shuffle_ratemult(&mut self, env: &LfoEnv) {
        let id = self.ids;
        let shuffle_val =
            limit_range(env.params[id.startphase].get_extended(env.lc[id.startphase].f), -1.99, 1.99);
        self.shuffle_id = (self.shuffle_id + 1) & 1;
        self.ratemult = if self.shuffle_id != 0 {
            1.0 / (1.0 - 0.5 * shuffle_val)
        } else {
            1.0 / (1.0 + 0.5 * shuffle_val)
        };
    }

    fn eg_skip_to_first_stage(&mut self, env: &LfoEnv) {
        let p = env.params;
        let lc = env.lc;
        let id = self.ids;
        if lc[id.delay].f == p[id.delay].val_min.f {
            self.env_state = LfoEgState::Attack;
            if lc[id.attack].f == p[id.attack].val_min.f {
                self.env_state = LfoEgState::Hold;
                self.env_val = 1.0;
                if lc[id.hold].f == p[id.hold].val_min.f {
                    self.env_state = LfoEgState::Decay;
                }
            }
        }
    }

    pub fn attack(&mut self, env: &LfoEnv) {
        self.attack_from(env, 0.0);
    }

    pub fn attack_from(&mut self, env: &LfoEnv, start: f32) {
        let p = env.params;
        let lc = env.lc;
        let id = self.ids;
        let storage = env.storage;
        let ss = env.ss;
        let shape = p[id.shape].val.i;
        let trigmode = p[id.trigmode].val.i;

        if !self.is_display {
            self.msegstate = MsegEvaluatorState::with_seed(storage.rand_u32());
        }
        if !self.phase_initialized {
            self.init_phase_from_start_phase(env);
        }
        self.env_state = LfoEgState::Delay;
        self.envelope_start = start;
        self.env_val = 0.0;
        self.env_phase = 0.0;
        self.ratemult = 1.0;
        let is_first_attack = !self.ever_attacked;
        self.ever_attacked = true;
        self.eg_skip_to_first_stage(env);

        if self.is_display {
            self.phase = self.start_phase_clamped(env);
            if shape == LT_STEPSEQ {
                self.phase = 0.0;
            }
            self.step = 0;
            self.mseg_envelope_phase_adjustment(env);
        } else {
            let mut phaseslider = if shape == LT_STEPSEQ { 0.0 } else { self.start_phase_clamped(env) };
            while phaseslider < 0.0 {
                phaseslider += 1.0;
            }
            while phaseslider >= 1.0 {
                phaseslider -= 1.0;
            }
            match trigmode {
                LM_KEYTRIGGER => {
                    self.phase = phaseslider;
                    self.unwrappedphase_intpart = 0;
                    self.step = 0;
                    self.mseg_envelope_phase_adjustment(env);
                }
                LM_RANDOM => {
                    self.phase = storage.rand_01();
                    self.unwrappedphase_intpart = 0;
                    self.mseg_envelope_phase_adjustment(env);
                    if ss.loop_end == 0 {
                        self.step = 0;
                    } else {
                        self.step = (storage.rand().rem_euclid(ss.loop_end)) & (N_STEPSEQSTEPS as i32 - 1);
                    }
                }
                LM_FREERUN => {
                    let mut lrate = 2.0f64.powf(lc[id.rate].f as f64) as f32;
                    if p[id.rate].temposync {
                        lrate *= storage.temposyncratio;
                    }
                    let time_passed = storage.songpos * storage.temposyncratio_inv as f64 * 0.5;
                    let mut start_phase = phaseslider;
                    if shape == LT_MSEG && env.ms.edit_mode == Mseg::EDIT_ENVELOPE && env.ms.total_duration > 1.0 {
                        start_phase *= env.ms.total_duration;
                    }
                    let total_phase = (start_phase as f64 + time_passed * lrate as f64) as f32;
                    let ipart = total_phase.trunc();
                    self.phase = total_phase - ipart;
                    self.unwrappedphase_intpart = ipart as i32;
                    let i = ipart as i32;
                    self.step = (i % (ss.loop_end - ss.loop_start + 1).max(1)) + ss.loop_start;
                }
                _ => {
                    self.step = 0;
                    self.phase = 0.0;
                    self.unwrappedphase_intpart = 0;
                }
            }
        }

        let nsm = N_STEPSEQSTEPS as i32 - 1;
        match shape {
            LT_SNH => {
                if is_first_attack || trigmode != LM_FREERUN {
                    self.noise = 0.0;
                    self.noised1 = 0.0;
                    self.target = 0.0;
                    if p[id.deform].deform_type == TYPE_2 {
                        for k in [3usize, 2, 1, 0] {
                            let r = self.urng();
                            self.wf_history[k] = correlated_noise(&mut self.target, &mut self.noised1, 0.0, r);
                        }
                        let r = self.urng();
                        self.iout = correlated_noise(&mut self.target, &mut self.noised1, 0.0, r);
                    } else {
                        let c = limit_range(lc[id.deform].f, -1.0, 1.0);
                        for _ in 0..3 {
                            let r = self.urng();
                            self.iout = correlated_noise(&mut self.target, &mut self.noised1, c, r);
                        }
                    }
                }
            }
            LT_STEPSEQ => {
                self.wf_history[1] = ss.steps[(self.step & nsm) as usize];
                self.wf_history[2] = ss.steps[((self.step + nsm) & nsm) as usize];
                self.wf_history[3] = ss.steps[((self.step + nsm - 1) & nsm) as usize];
                self.step += 1;
                if ss.loop_end >= ss.loop_start {
                    if self.step > ss.loop_end {
                        self.step = ss.loop_start;
                    }
                } else if self.step >= ss.loop_start {
                    self.step = ss.loop_end + 1;
                }
                self.shuffle_ratemult(env);
                self.wf_history[0] = ss.steps[(self.step & nsm) as usize];
            }
            LT_NOISE => {
                if is_first_attack || trigmode != LM_FREERUN {
                    let lid = limit_range(lc[id.deform].f, -1.0, 1.0);
                    self.noise = 0.0;
                    self.noised1 = 0.0;
                    self.target = 0.0;
                    for _ in 0..3 {
                        let r = self.urng();
                        self.wf_history[3] =
                            correlated_noise(&mut self.target, &mut self.noised1, lid, r) * self.phase;
                    }
                    for k in [2usize, 1, 0] {
                        let r = self.urng();
                        self.wf_history[k] =
                            correlated_noise(&mut self.target, &mut self.noised1, lid, r) * self.phase;
                    }
                    self.phase = 0.0;
                }
            }
            LT_TRI => {
                if !p[id.unipolar].val.b() {
                    self.phase += 0.25;
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                        self.unwrappedphase_intpart += 1;
                    }
                }
            }
            LT_SINE => {
                if p[id.unipolar].val.b() {
                    self.phase += 0.75;
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                        self.unwrappedphase_intpart += 1;
                    }
                }
            }
            LT_FORMULA => {
                let fi = self.formula_inputs(env, false);
                self.formulastate.prepare(env.formula.cloned(), &fi, self.is_display);
            }
            _ => {}
        }
    }

    pub fn release(&mut self, params: &[Parameter]) {
        let id = self.ids;
        let shape = params[id.shape].val.i;
        if params[id.release].val.f < params[id.release].val_max.f {
            self.env_releasestart = self.env_val;
            self.env_phase = 0.0;
            if self.env_retrig_mode == EnvelopeRetriggerMode::FromLast
                && self.envelope_start != 0.0
                && (self.env_state == LfoEgState::Attack || self.env_state == LfoEgState::Delay)
            {
                self.env_releasestart = self.env_releasestart * (1.0 - self.envelope_start) + self.envelope_start;
            }
            self.env_state = LfoEgState::Release;
        } else if shape == LT_MSEG || shape == LT_FORMULA {
            self.env_state = LfoEgState::MsegRelease;
        }
    }

    pub fn retrigger_envelope(&mut self, env: &LfoEnv) {
        self.attack_from(env, 0.0);
    }

    pub fn retrigger_envelope_from(&mut self, env: &LfoEnv, start: f32) {
        self.env_state = LfoEgState::Delay;
        self.env_phase = 0.0;
        self.envelope_start = start;
        self.eg_skip_to_first_stage(env);
    }

    pub fn process_block(&mut self, env: &LfoEnv) {
        let p = env.params;
        let lc = env.lc;
        let id = self.ids;
        let storage = env.storage;
        let ss = env.ss;
        let s = p[id.shape].val.i;
        let trigmode = p[id.trigmode].val.i;
        let nsm = N_STEPSEQSTEPS as i32 - 1;

        if !self.phase_initialized || (trigmode == LM_KEYTRIGGER && p[id.rate].deactivated) {
            self.init_phase_from_start_phase(env);
        }
        self.retrigger_feg = false;
        self.retrigger_aeg = false;

        let mut frate: f32 = if !p[id.rate].temposync {
            storage.envelope_rate_linear_nowrap(-lc[id.rate].f)
        } else {
            (BLOCK_SIZE_OS as f64 * storage.dsamplerate_os_inv * 2.0f64.powf(lc[id.rate].f as f64)) as f32
        };
        if p[id.rate].deactivated {
            frate = 0.0;
        }
        if p[id.rate].temposync {
            frate *= storage.temposyncratio;
        }
        self.phase += frate * self.ratemult;
        if frate == 0.0 && self.phase == 0.0 && s == LT_STEPSEQ {
            self.phase = 0.001;
        }

        if self.env_state != LfoEgState::Stuck && self.env_state != LfoEgState::MsegRelease {
            let stage = match self.env_state {
                LfoEgState::Delay => Some(id.delay),
                LfoEgState::Attack => Some(id.attack),
                LfoEgState::Hold => Some(id.hold),
                LfoEgState::Decay => Some(id.decay),
                LfoEgState::Release => Some(id.release),
                _ => None,
            };
            let mut envrate = 0.0f32;
            if let Some(ix) = stage {
                envrate = storage.envelope_rate_linear_nowrap(lc[ix].f);
                if p[ix].temposync {
                    envrate *= storage.temposyncratio;
                }
            }
            self.env_phase += envrate;
            let sustainlevel = lc[id.sustain].f;
            if self.env_phase > 1.0 {
                match self.env_state {
                    LfoEgState::Delay => {
                        self.env_state = LfoEgState::Attack;
                        self.env_phase = 0.0;
                    }
                    LfoEgState::Attack => {
                        self.env_state = LfoEgState::Hold;
                        self.env_phase = 0.0;
                    }
                    LfoEgState::Hold => {
                        self.env_state = LfoEgState::Decay;
                        self.env_phase = 0.0;
                    }
                    LfoEgState::Decay => {
                        self.env_state = LfoEgState::Stuck;
                        self.env_phase = 0.0;
                        self.env_val = sustainlevel;
                    }
                    LfoEgState::Release => {
                        self.env_state = LfoEgState::Stuck;
                        self.env_phase = 0.0;
                        self.env_val = 0.0;
                    }
                    _ => {}
                }
            }
            match self.env_state {
                LfoEgState::Delay => self.env_val = 0.0,
                LfoEgState::Attack => self.env_val = self.env_phase,
                LfoEgState::Hold => self.env_val = 1.0,
                LfoEgState::Decay => self.env_val = (1.0 - self.env_phase) + self.env_phase * sustainlevel,
                LfoEgState::Release => self.env_val = (1.0 - self.env_phase) * self.env_releasestart,
                _ => {}
            }
        }

        if self.phase >= 1.0 || self.phase < 0.0 {
            if self.phase >= 2.0 {
                let ipart = self.phase.trunc();
                self.phase -= ipart;
                self.unwrappedphase_intpart += ipart as i32;
            } else if self.phase < 0.0 {
                let pp = self.phase as i32 - 1;
                let np = -(pp as f32) + self.phase;
                if (0.0..1.0).contains(&np) {
                    self.phase = np;
                    self.unwrappedphase_intpart += pp;
                } else {
                    self.phase = 0.0;
                }
            } else {
                self.phase -= 1.0;
                self.unwrappedphase_intpart += 1;
            }

            match s {
                LT_SNH => {
                    if p[id.deform].deform_type == TYPE_2 {
                        self.wf_history[3] = self.wf_history[2];
                        self.wf_history[2] = self.wf_history[1];
                        self.wf_history[1] = self.wf_history[0];
                        let r = self.urng();
                        self.wf_history[0] = correlated_noise(&mut self.target, &mut self.noised1, 0.0, r);
                    } else {
                        let r = self.urng();
                        self.iout = correlated_noise(
                            &mut self.target,
                            &mut self.noised1,
                            limit_range(lc[id.deform].f, -1.0, 1.0),
                            r,
                        );
                    }
                }
                LT_NOISE => {
                    self.wf_history[3] = self.wf_history[2];
                    self.wf_history[2] = self.wf_history[1];
                    self.wf_history[1] = self.wf_history[0];
                    let r = self.urng();
                    self.wf_history[0] = correlated_noise(
                        &mut self.target,
                        &mut self.noised1,
                        limit_range(lc[id.deform].f, -1.0, 1.0),
                        r,
                    );
                }
                LT_STEPSEQ => {
                    let st = self.step as u32;
                    if ss.trigmask & (1u64 << (st & 63)) != 0 {
                        self.retrigger_feg = true;
                        self.retrigger_aeg = true;
                    }
                    if ss.trigmask & (1u64 << ((16 + st) & 63)) != 0 {
                        self.retrigger_feg = true;
                    }
                    if ss.trigmask & (1u64 << ((32 + st) & 63)) != 0 {
                        self.retrigger_aeg = true;
                    }
                    self.step += 1;
                    self.shuffle_ratemult(env);
                    if ss.loop_end >= ss.loop_start {
                        if self.step > ss.loop_end {
                            self.step = ss.loop_start;
                        }
                    } else if self.step >= ss.loop_start {
                        self.step = ss.loop_end + 1;
                    }
                    self.wf_history[3] = self.wf_history[2];
                    self.wf_history[2] = self.wf_history[1];
                    self.wf_history[1] = self.wf_history[0];
                    self.wf_history[0] = ss.steps[(self.step & nsm) as usize];
                }
                _ => {}
            }
        }

        let mut useenvval = self.env_val;
        if p[id.delay].deactivated {
            useenvval = 1.0;
        }
        let df = lc[id.deform].f;
        let dt = p[id.deform].deform_type;
        let phase = self.phase;
        let env_val = self.env_val;

        match s {
            LT_ENVELOPE => match dt {
                TYPE_1 => self.iout = (1.0 - df) + df * env_val,
                TYPE_2 => {
                    self.iout = if df > 0.0 {
                        env_val.powf(1.0 + 9.0 * df)
                    } else {
                        env_val.powf(1.0 / (1.0 + 4.0 * df.abs()))
                    };
                    if env_val != 0.0 {
                        self.iout /= env_val;
                    }
                }
                TYPE_3 => {
                    if df < 0.0 {
                        let r = self.urng();
                        self.iout = env_val
                            + correlated_noise(&mut self.target, &mut self.noised1, 1.0 - df.abs(), r) * 0.2;
                    } else {
                        let quant = df * 24.0;
                        self.iout = if quant > 1.0 { (env_val * quant).round() / quant } else { env_val };
                    }
                    if env_val != 0.0 {
                        self.iout /= env_val;
                    }
                }
                _ => {}
            },
            LT_SINE | LT_TRI | LT_RAMP => {
                let x = match s {
                    LT_SINE => storage.lookup_waveshape_warp(WST_SINE, 2.0 - 4.0 * phase),
                    LT_TRI => -1.0 + 4.0 * if phase > 0.5 { 1.0 - phase } else { phase },
                    _ => 1.0 - 2.0 * phase,
                };
                match dt {
                    TYPE_1 => self.iout = self.bend1(lc, x),
                    TYPE_2 => {
                        self.iout = if df >= -1.0 / 4.5 {
                            self.bend2(lc, x)
                        } else {
                            self.bend2(lc, x) / (1.0 - ((df + (1.0 / 4.5)) / 1.6))
                        };
                    }
                    TYPE_3 => {
                        self.iout = self.bend3(lc, x) / (1.0 + 0.5 * df.abs()) - 0.06 * df;
                    }
                    _ => {}
                }
            }
            LT_SQUARE => {
                self.iout = if phase > (0.5 + 0.5 * df) { -1.0 } else { 1.0 };
            }
            LT_SNH => {
                if dt == TYPE_2 {
                    let w = self.wf_history;
                    self.iout = if df > 0.5 {
                        let linear = (1.0 - phase) * w[2] + phase * w[1];
                        let cubic = cubic_ipol(w[3], w[2], w[1], w[0], phase);
                        (2.0 - 2.0 * df) * linear + (2.0 * df - 1.0) * cubic
                    } else if df > -0.0001 {
                        let cf = (phase / (2.0 * df + 0.00001)).min(1.0).max(0.0);
                        (1.0 - cf) * w[2] + cf * w[1]
                    } else if df > -0.5 {
                        let cf = ((1.0 - phase) / (-2.0 * df + 0.00001)).min(1.0).max(0.0);
                        cf * w[1]
                    } else {
                        let cf = (phase / (2.0 + 2.0 * df + 0.00001)).min(1.0).max(0.0);
                        (1.0 - cf) * w[1]
                    };
                }
            }
            LT_NOISE => {
                let w = self.wf_history;
                self.iout = cubic_ipol(w[3], w[2], w[1], w[0], phase);
            }
            LT_STEPSEQ => {
                let mut calc_phase = phase;
                if frate == 0.0 {
                    let p16 = phase * N_STEPSEQSTEPS as f32;
                    let mut pstep = (p16 as i32) & nsm;
                    let sphase = p16 - pstep as f32;
                    let last_step = ss.loop_end.max(ss.loop_start);
                    let loop_len = ((ss.loop_end - ss.loop_start).abs() + 1).max(1);
                    while pstep > last_step && pstep >= 0 {
                        pstep -= loop_len;
                    }
                    pstep &= nsm;
                    if pstep != self.prior_step {
                        self.prior_step = pstep;
                        let st = pstep as u32;
                        if ss.trigmask & (1u64 << st) != 0 {
                            self.retrigger_feg = true;
                            self.retrigger_aeg = true;
                        }
                        if ss.trigmask & (1u64 << (16 + st)) != 0 {
                            self.retrigger_feg = true;
                        }
                        if ss.trigmask & (1u64 << (32 + st)) != 0 {
                            self.retrigger_aeg = true;
                        }
                    }
                    if self.prior_phase != phase {
                        self.prior_phase = phase;
                        for i in 0..4 {
                            self.wf_history[i] =
                                ss.steps[((pstep + 1 + N_STEPSEQSTEPS as i32 - i as i32) & nsm) as usize];
                        }
                    }
                    calc_phase = sphase;
                }
                let w = self.wf_history;
                if dt == TYPE_2 {
                    self.iout = if df > 0.5 {
                        let linear = if calc_phase > 0.5 {
                            let ph = calc_phase - 0.5;
                            (1.0 - ph) * w[1] + ph * w[0]
                        } else {
                            let ph = calc_phase + 0.5;
                            (1.0 - ph) * w[2] + ph * w[1]
                        };
                        let qbs = quad_bspline(w[2], w[1], w[0], calc_phase);
                        (2.0 - 2.0 * df) * linear + (2.0 * df - 1.0) * qbs
                    } else if df > -0.0001 {
                        if calc_phase > 0.5 {
                            let cf = (0.5 - (calc_phase - 1.0) / (2.0 * df + 0.00001)).min(1.0).max(0.0);
                            (1.0 - cf) * w[0] + cf * w[1]
                        } else {
                            let cf = (0.5 - calc_phase / (2.0 * df + 0.00001)).min(1.0).max(0.0);
                            (1.0 - cf) * w[1] + cf * w[2]
                        }
                    } else if df > -0.5 {
                        let cf = ((1.0 - calc_phase) / (-2.0 * df + 0.00001)).min(1.0).max(0.0);
                        cf * w[1]
                    } else {
                        let cf = (calc_phase / (2.0 + 2.0 * df + 0.00001)).min(1.0).max(0.0);
                        (1.0 - cf) * w[1]
                    };
                } else {
                    self.iout = if df > 0.5 {
                        let linear = (1.0 - calc_phase) * w[2] + calc_phase * w[1];
                        let cubic = cubic_ipol(w[3], w[2], w[1], w[0], calc_phase);
                        (2.0 - 2.0 * df) * linear + (2.0 * df - 1.0) * cubic
                    } else if df > -0.0001 {
                        let cf = (calc_phase / (2.0 * df + 0.00001)).min(1.0).max(0.0);
                        (1.0 - cf) * w[2] + cf * w[1]
                    } else if df > -0.5 {
                        let cf = ((1.0 - calc_phase) / (-2.0 * df + 0.00001)).min(1.0).max(0.0);
                        cf * w[1]
                    } else {
                        let cf = (calc_phase / (2.0 + 2.0 * df + 0.00001)).min(1.0).max(0.0);
                        (1.0 - cf) * w[1]
                    };
                }
            }
            LT_MSEG => {
                self.msegstate.released =
                    self.env_state == LfoEgState::Release || self.env_state == LfoEgState::MsegRelease;
                self.iout = mseg_value_at(self.unwrappedphase_intpart, phase, df, env.ms, &mut self.msegstate, false);
                self.retrigger_feg = self.msegstate.retrigger_feg;
                self.retrigger_aeg = self.msegstate.retrigger_aeg;
            }
            LT_FORMULA => {
                let released =
                    self.env_state == LfoEgState::Release || self.env_state == LfoEgState::MsegRelease;
                let fi = self.formula_inputs(env, released);
                let mut tmpout = [0.0f32; MAX_FORMULA_OUTPUTS];
                self.formulastate.value_at(self.unwrappedphase_intpart, phase, &fi, &mut tmpout);
                if !self.formulastate.use_envelope {
                    useenvval = 1.0;
                }
                self.retrigger_aeg = self.formulastate.retrigger_aeg;
                self.retrigger_feg = self.formulastate.retrigger_feg;
                // Errors stay on the evaluator for the UI to collect (Surge reports them).
                let mut magnf = limit_range(p[id.magn].get_extended(lc[id.magn].f), -3.0, 3.0);
                if !self.formulastate.use_amplitude {
                    magnf = 1.0;
                }
                let uni = p[id.unipolar].val.b();
                for i in 0..self.formulastate.active_outputs.min(MAX_FORMULA_OUTPUTS) {
                    if uni {
                        tmpout[i] = 0.5 + 0.5 * tmpout[i];
                    }
                    self.output_multi[i] = useenvval * magnf * tmpout[i];
                }
                return;
            }
            _ => {}
        }

        let mut io2 = self.iout;
        if p[id.unipolar].val.b() {
            if s != LT_STEPSEQ {
                io2 = 0.5 + 0.5 * io2;
            } else if io2 < 0.0 {
                io2 = 0.0;
            }
        }
        let mut useenv0 = 0.0f32;
        let mut output_env_val = useenvval;
        let attacking = self.env_state == LfoEgState::Delay || self.env_state == LfoEgState::Attack;
        if self.env_retrig_mode == EnvelopeRetriggerMode::FromLast && attacking {
            let off = self.envelope_start;
            let scale = 1.0 - self.envelope_start;
            useenvval *= scale;
            useenv0 = off;
            output_env_val = useenvval;
        }
        let magnf = limit_range(p[id.magn].get_extended(lc[id.magn].f), -3.0, 3.0);
        self.output_multi[0] = (useenvval + useenv0) * magnf * io2;
        self.output_multi[1] = io2;
        self.output_multi[2] = output_env_val + useenv0;
        if env.extra_amplitude_scaled {
            self.output_multi[1] *= magnf;
            self.output_multi[2] *= magnf;
        }
        if s == LT_ENVELOPE {
            let es = self.envelope_start;
            if es != 1.0 && es != 0.0 && self.env_retrig_mode == EnvelopeRetriggerMode::FromLast && attacking {
                let mut os = es;
                let dv = df;
                if dt == TYPE_1 {
                    os = (1.0 - dv) * es + dv * es * es;
                } else if dt == TYPE_2 {
                    os = if dv > 0.0 { os.powf(1.0 + 9.0 * dv) } else { os.powf(1.0 / (1.0 - 4.0 * dv)) };
                }
                let scale = 1.0 - os;
                useenvval = useenvval * scale / (1.0 - es);
                useenv0 = os;
                self.output_multi[0] = useenvval * magnf * io2 + useenv0;
                self.output_multi[1] *= useenvval;
                self.output_multi[1] += useenv0;
            } else {
                self.output_multi[1] *= useenvval;
                self.output_multi[1] += useenv0;
            }
            if self.env_retrig_mode == EnvelopeRetriggerMode::FromLast && dt != TYPE_3 {
                let alpha = self.onepole_factor;
                self.output_multi[0] = (1.0 - alpha) * self.output_multi[0] + alpha * self.onepole_state[0];
                self.output_multi[1] = (1.0 - alpha) * self.output_multi[1] + alpha * self.onepole_state[1];
                self.onepole_state[0] = self.output_multi[0];
                self.onepole_state[1] = self.output_multi[1];
            }
        }
    }
}
