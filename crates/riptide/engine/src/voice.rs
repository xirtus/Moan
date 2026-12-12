// SPDX-License-Identifier: GPL-3.0-or-later
//! One synth voice: port of Surge XT `SurgeVoice` (`dsp/SurgeVoice.cpp`, `SurgeVoiceState.h`)
//! (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team and Claes Johanson / Vember Audio).
//!
//! Differences from upstream, all deliberate:
//! * Riptide is 12-TET only: no MTS-ESP, no scale retuning, no MIDI-channel-to-octave mapping
//!   and no MPE, so those branches of `getPitch`, `retriggerPortaIfKeyChanged`,
//!   `resetPortamentoFrom` and `applyModulationToLocalcopy` are the standard-tuning ones.
//! * Voices live in a preallocated pool; [`Voice::start`] is the constructor and never
//!   allocates. Oscillators sit inline in [`OscSlot`].
//! * The filter block is per voice (see [`crate::filter_chain`]), so `SetQFB`/`GetQFB` reduce
//!   to setting this voice's ramps and carrying the coefficient makers forward.
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::filter_chain::{ChainKernels, FilterChainState};
use crate::formula::{FormulaInputs, FormulaProgram};
use crate::modulators::adsr::AdsrModulationSource;
use crate::modulators::controller::{ms, ControllerModulationSource, SmoothingMode};
use crate::modulators::lfo::{LfoEnv, LfoModulationSource, LM_KEYTRIGGER, LT_FORMULA};
use crate::modulators::mseg::MsegModel;
use crate::osc_dispatch::OscSlot;
use crate::scene_mod::{Macros, Routing, SceneMod};
use crate::tilt_noise::TiltNoise;
use crate::wsbind::{self, WaveshaperState};
use symp_riptide_core::bb::basic_dsp::{megapan_l, megapan_r};
use symp_riptide_core::bb::block_ops::{accumulate_from_to, add_block, clear_block, mul_block};
use symp_riptide_core::bb::correlated_noise::correlated_noise_o2mk2_supplied_value;
use symp_riptide_core::bb::lipol::LipolPs;
use symp_riptide_core::consts::*;
use symp_riptide_core::osc::OscCtx;
use symp_riptide_core::params::{sid, OscParams, PData, Parameter, ValType};
use symp_riptide_core::patchdata::{SceneConfig, StepSeq};
use symp_riptide_core::storage::Storage;
use symp_riptide_core::util::*;
use symp_riptide_core::wavetable::Wavetable;
use symp_riptide_filters::{FilterCoefficientMaker, FilterType, FilterUnitState};

// lag_entries
const LE_OSC1: usize = 0;
const LE_OSC2: usize = 1;
const LE_OSC3: usize = 2;
const LE_NOISE: usize = 3;
const LE_RING12: usize = 4;
const LE_RING23: usize = 5;
const LE_PFG: usize = 6;
const LAG_ID: [usize; 7] = [sid::LEVEL_O1, sid::LEVEL_O2, sid::LEVEL_O3, sid::LEVEL_NOISE, sid::LEVEL_RING12, sid::LEVEL_RING23, sid::LEVEL_PFG];

// fm_switch
const FM_OFF: i32 = 0;
#[allow(dead_code)]
const FM_2TO1: i32 = 1;
const FM_3TO2TO1: i32 = 2;
const FM_2AND3TO1: i32 = 3;

// porta curves
const PORTA_LOG: i32 = -1;
const PORTA_EXP: i32 = 1;

// polymode
pub const PM_POLY: i32 = 0;
pub const PM_MONO: i32 = 1;
pub const PM_MONO_ST: i32 = 2;
pub const PM_MONO_FP: i32 = 3;
pub const PM_MONO_ST_FP: i32 = 4;
pub const PM_LATCH: i32 = 5;

// monoVoiceEnvelopeMode / polyVoiceRepeatedKeyMode
pub const RESTART_FROM_LATEST: i32 = 1;
pub const ONE_VOICE_PER_KEY: i32 = 1;

const OSC_PARAMS: usize = 12;
const MAX_POLY_PARAM_MODS: usize = 64;

/// Note expression slots (Surge `SurgeVoice::NoteExpressionType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteExpression {
    Volume = 0,
    Pan,
    Pitch,
    Timbre,
    Pressure,
}

/// Everything a voice reads from its scene for one call (the pointers Surge hands a voice).
pub struct SceneCtx<'a> {
    pub storage: &'a Storage,
    pub scene_id: usize,
    /// Scene params, `sid` order (static values, flags, ctrltypes).
    pub params: &'a [Parameter],
    /// Scene values after scene-level modulation (Surge `scenedata[scene]`).
    pub scenedata: &'a [PData],
    pub mod_voice: &'a [Routing],
    pub scene_mod: &'a SceneMod,
    pub macros: &'a Macros,
    pub config: &'a SceneConfig,
    pub stepseq: &'a [StepSeq; N_LFOS],
    pub msegs: &'a [MsegModel; N_LFOS],
    pub formulae: &'a [Option<Arc<FormulaProgram>>; N_LFOS],
    pub lfo_extra_amplitude: &'a [i32; N_LFOS],
    pub osc_extra: &'a [[f32; 16]; N_OSCS],
    pub osc_extra_n: &'a [i32; N_OSCS],
    pub wavetables: [Option<&'a Wavetable>; N_OSCS],
    /// Scene-level part of the formula state (`setupEvaluatorStateFrom(patch, scene)`).
    pub formula_base: &'a FormulaInputs,
    /// Surge `storage->poly_aftertouch[scene][channel][key]`.
    pub poly_aftertouch: &'a [[f32; 128]; 16],
    /// Channel pressure of each MIDI channel (Surge `channelState[ch].pressure`).
    pub channel_pressure: &'a [f32; 16],
    pub smoothing: SmoothingMode,
}

impl<'a> SceneCtx<'a> {
    #[inline]
    fn p(&self, id: usize) -> &'a Parameter {
        &self.params[id]
    }
    #[inline]
    fn osc_params(&self, o: usize) -> &'a [Parameter] {
        &self.params[sid::osc(o)..sid::osc(o) + OSC_PARAMS]
    }
}

/// Surge `SurgeVoiceState` (MPE / MTS fields dropped).
#[derive(Clone, Copy, Debug, Default)]
pub struct VoiceState {
    pub gate: bool,
    pub keep_playing: bool,
    pub uberrelease: bool,
    pub pitch: f32,
    pub scenepbpitch: f32,
    pub fvel: f32,
    pub pkey: f32,
    pub priorpkey: f32,
    pub detune: f32,
    pub freleasevel: f32,
    pub tunedkey: f32,
    pub key: i32,
    pub velocity: i32,
    pub channel: i32,
    pub scene_id: usize,
    pub releasevelocity: i32,
    pub portasrc_key: f32,
    pub portaphase: f32,
    pub porta_doretrigger: bool,
    pub voice_order_at_create: i64,
}

impl VoiceState {
    /// Surge `getPitch` in standard tuning without MPE.
    #[inline]
    pub fn get_pitch(&self) -> f32 {
        self.key as f32 + self.detune
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct PolyParamMod {
    param_id: usize,
    value: f64,
    vt: Option<ValType>,
    imin: i32,
    imax: i32,
}

/// Per-voice copy of one filter unit's type/subtype (upstream `FBP.FU[u].type/subtype`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FuKey {
    ty: i32,
    subtype: i32,
}

/// Values the synth passes when starting a voice.
pub struct VoiceStart {
    pub key: i32,
    pub velocity: i32,
    pub channel: i32,
    pub detune: f32,
    pub voice_order: i64,
    pub host_note_id: i32,
    pub host_key: i16,
    pub host_channel: i16,
    pub aeg_start: f32,
    pub feg_start: f32,
    /// Surge `storage->last_key/last_channel[scene]` before this voice.
    pub last_key: i32,
    pub last_channel: i32,
}

pub struct Voice {
    pub state: VoiceState,
    pub age: i32,
    pub age_release: i32,
    pub host_note_id: i32,
    pub originating_host_key: i16,
    pub originating_host_channel: i16,

    localcopy: Vec<PData>,
    output: [[f32; BLOCK_SIZE_OS]; 2],
    fmbuffer: [f32; BLOCK_SIZE_OS],
    osclevels: [LipolPs; 7],
    osctype: [i32; N_OSCS],
    osc: [OscSlot; N_OSCS],

    lfo: [LfoModulationSource; N_LFOS_VOICE],
    pub velocity_source: ControllerModulationSource<1>,
    release_velocity: f32,
    keytrack: f32,
    poly_aftertouch: ControllerModulationSource<1>,
    mono_aftertouch: ControllerModulationSource<1>,
    timbre: ControllerModulationSource<1>,
    rnd_uni: [f32; 2],
    rnd_bi: [f32; 2],
    alt_uni: f32,
    alt_bi: f32,
    pub amp_eg: AdsrModulationSource,
    pub filter_eg: AdsrModulationSource,

    route: [i32; 6],
    octave_size: f32,
    use_osc: [bool; 3],
    ring12: bool,
    ring23: bool,
    noise: bool,
    fm_mode: i32,
    noisegen_l: [f32; 2],
    noisegen_r: [f32; 2],
    tilt: TiltNoise,

    chain: FilterChainState<FilterUnitState, WaveshaperState>,
    cm: [FilterCoefficientMaker; 2],
    fu_key: [FuKey; 4],
    // FBP scalars the next block ramps from.
    fbp_gain: f32,
    fbp_fb: f32,
    fbp_mix1: f32,
    fbp_mix2: f32,
    fbp_drive: f32,
    fbp_out: [f32; 4],

    poly_mods: [PolyParamMod; MAX_POLY_PARAM_MODS],
    poly_mod_count: usize,
    note_expressions: [f32; 5],
    formula_inputs: FormulaInputs,
}

impl Voice {
    /// A free pool slot. Allocates its buffers once.
    pub fn new(storage: &Storage) -> Self {
        // Standard comb length, as upstream `FBP.Delay`; extended combs (memory-pool lines upstream) are silent here.
        let fu = [FilterUnitState::new(), FilterUnitState::new(), FilterUnitState::new(), FilterUnitState::new()];
        Voice {
            state: VoiceState::default(),
            age: 0,
            age_release: 0,
            host_note_id: -1,
            originating_host_key: -1,
            originating_host_channel: -1,
            localcopy: vec![PData::default(); N_SCENE_PARAMS],
            output: [[0.0; BLOCK_SIZE_OS]; 2],
            fmbuffer: [0.0; BLOCK_SIZE_OS],
            osclevels: core::array::from_fn(|_| LipolPs::new()),
            osctype: [-1; N_OSCS],
            osc: [OscSlot::Empty, OscSlot::Empty, OscSlot::Empty],
            lfo: core::array::from_fn(|i| LfoModulationSource::new(storage, i, false)),
            velocity_source: ControllerModulationSource::new(SmoothingMode::SlowExp),
            release_velocity: 0.0,
            keytrack: 0.0,
            poly_aftertouch: ControllerModulationSource::new(SmoothingMode::Legacy),
            mono_aftertouch: ControllerModulationSource::new(SmoothingMode::Legacy),
            timbre: ControllerModulationSource::new(SmoothingMode::Legacy),
            rnd_uni: [0.0; 2],
            rnd_bi: [0.0; 2],
            alt_uni: 0.0,
            alt_bi: 0.0,
            amp_eg: AdsrModulationSource::new(0),
            filter_eg: AdsrModulationSource::new(1),
            route: [0; 6],
            octave_size: 12.0,
            use_osc: [false; 3],
            ring12: false,
            ring23: false,
            noise: false,
            fm_mode: 0,
            noisegen_l: [0.0; 2],
            noisegen_r: [0.0; 2],
            tilt: TiltNoise::new(),
            chain: FilterChainState::new(fu, [WaveshaperState::default(), WaveshaperState::default()]),
            cm: [FilterCoefficientMaker::new(), FilterCoefficientMaker::new()],
            fu_key: [FuKey { ty: 0, subtype: 0 }; 4],
            fbp_gain: 0.0,
            fbp_fb: 0.0,
            fbp_mix1: 0.0,
            fbp_mix2: 0.0,
            fbp_drive: 0.0,
            fbp_out: [0.0; 4],
            poly_mods: [PolyParamMod::default(); MAX_POLY_PARAM_MODS],
            poly_mod_count: 0,
            note_expressions: [1.0, 0.5, 0.0, 0.0, 0.0],
            formula_inputs: FormulaInputs::default(),
        }
    }

    // ----------------------------------------------------------------------------------------
    // construction

    /// Surge's full `SurgeVoice` constructor.
    pub fn start(&mut self, c: &SceneCtx, s: &VoiceStart) {
        let storage = c.storage;
        self.host_note_id = s.host_note_id;
        self.originating_host_key = s.host_key;
        self.originating_host_channel = s.host_channel;
        self.poly_mod_count = 0;
        self.sample_rate_reset(storage);
        self.localcopy.copy_from_slice(c.scenedata);
        self.note_expressions = [1.0, 0.5, 0.0, 0.0, 0.0];

        self.age = 0;
        self.age_release = 0;
        self.state = VoiceState {
            key: s.key,
            channel: s.channel,
            velocity: s.velocity,
            fvel: s.velocity as f32 / 127.0,
            scene_id: c.scene_id,
            detune: s.detune,
            voice_order_at_create: s.voice_order,
            ..VoiceState::default()
        };
        self.state.tunedkey = self.state.get_pitch();
        self.reset_portamento_from(c, s.last_key, s.last_channel);

        self.noisegen_l = [0.0; 2];
        self.noisegen_r = [0.0; 2];
        let tilt_param = limit_range(self.localcopy[sid::NOISE_COLOUR].f, -1.0, 1.0) * 6.0;
        self.tilt.init_voice_effect(storage, tilt_param);
        self.state.gate = true;
        self.state.keep_playing = true;
        self.osctype = [-1; N_OSCS];
        // memset(&FBP, 0, ...)
        self.chain.reset_scalars();
        for u in 0..4 {
            self.chain.fu[u].clear();
            self.fu_key[u] = FuKey { ty: 0, subtype: 0 };
        }
        for w in self.chain.ws.iter_mut() {
            *w = WaveshaperState::default();
        }
        self.fbp_gain = 0.0;
        self.fbp_fb = 0.0;
        self.fbp_mix1 = 0.0;
        self.fbp_mix2 = 0.0;
        self.fbp_drive = 0.0;
        self.fbp_out = [0.0; 4];
        self.sample_rate_reset(storage);
        for l in self.osclevels.iter_mut() {
            *l = LipolPs::new();
        }

        let sr = (storage.samplerate, storage.samplerate_inv);
        self.poly_aftertouch = ControllerModulationSource::new(c.smoothing);
        self.poly_aftertouch.set_samplerate(sr.0, sr.1);
        self.mono_aftertouch = ControllerModulationSource::new(c.smoothing);
        self.mono_aftertouch.set_samplerate(sr.0, sr.1);
        self.timbre = ControllerModulationSource::new(c.smoothing);
        self.timbre.set_samplerate(sr.0, sr.1);
        self.poly_aftertouch.init(0, c.poly_aftertouch[(s.channel & 15) as usize][(s.key & 127) as usize]);
        self.timbre.init(0, 0.0);
        self.mono_aftertouch.init(0, c.channel_pressure[(s.channel & 15) as usize]);

        for i in 0..N_LFOS_VOICE {
            self.lfo[i] = LfoModulationSource::new(storage, i, false);
        }

        self.velocity_source = ControllerModulationSource::new(SmoothingMode::SlowExp);
        self.velocity_source.init(0, self.state.fvel);
        self.velocity_source.set_samplerate(sr.0, sr.1);
        self.release_velocity = self.state.freleasevel;
        self.keytrack = 0.0;
        self.amp_eg = AdsrModulationSource::new(0);
        self.filter_eg = AdsrModulationSource::new(1);

        // Snap the scene random / alternate values.
        self.snap_random(c.scene_mod);

        self.apply_modulation_to_localcopy(c, true);
        self.amp_eg.attack_from(c.params, &self.localcopy, s.aeg_start);
        self.filter_eg.attack_from(c.params, &self.localcopy, s.feg_start);
        self.update_formula_inputs(c);
        for i in 0..N_LFOS_VOICE {
            let env = lfo_env(c, i, &self.localcopy, &self.formula_inputs);
            self.lfo[i].attack(&env);
        }
        self.calc_ctrldata(c, false);
        self.set_qfb_init(c);
        self.switch_toggled(c);
    }

    fn snap_random(&mut self, sm: &SceneMod) {
        self.rnd_uni = sm.random_unipolar.output;
        self.rnd_bi = sm.random_bipolar.output;
        self.alt_uni = sm.alternate_unipolar.output;
        self.alt_bi = sm.alternate_bipolar.output;
    }

    pub fn sample_rate_reset(&mut self, storage: &Storage) {
        for cm in self.cm.iter_mut() {
            cm.set_sample_rate_and_block_size(storage.dsamplerate_os as f32, BLOCK_SIZE_OS as i32);
        }
    }

    // ----------------------------------------------------------------------------------------
    // modulation sources

    /// Surge `modsources[src]->get_output(idx)` as the voice sees it.
    fn source_output(&self, c: &SceneCtx, src: i32, idx: usize) -> Option<f32> {
        Some(match src {
            ms::VELOCITY => self.velocity_source.get_output(0),
            ms::RELEASEVELOCITY => self.release_velocity,
            ms::KEYTRACK => self.keytrack,
            ms::POLYAFTERTOUCH => self.poly_aftertouch.get_output(0),
            ms::AFTERTOUCH => self.mono_aftertouch.get_output(0),
            ms::TIMBRE => self.timbre.get_output(0),
            ms::AMPEG => self.amp_eg.get_output(),
            ms::FILTEREG => self.filter_eg.get_output(),
            s if (ms::LFO1..=ms::LFO6).contains(&s) => self.lfo[(s - ms::LFO1) as usize].get_output(idx),
            ms::RANDOM_UNIPOLAR => self.rnd_uni[idx.min(1)],
            ms::RANDOM_BIPOLAR => self.rnd_bi[idx.min(1)],
            ms::ALTERNATE_UNIPOLAR => self.alt_uni,
            ms::ALTERNATE_BIPOLAR => self.alt_bi,
            ms::ORIGINAL => return None,
            _ => return c.scene_mod.get_output(src, idx, c.macros),
        })
    }

    pub fn amp_eg_output(&self) -> f32 {
        self.amp_eg.get_output()
    }
    pub fn filter_eg_output(&self) -> f32 {
        self.filter_eg.get_output()
    }
    pub fn velocity_output(&self) -> f32 {
        self.velocity_source.get_output(0)
    }

    fn update_formula_inputs(&mut self, c: &SceneCtx) {
        let any = (0..N_LFOS_VOICE).any(|i| c.p(sid::lfo(i) + sid::LFO_SHAPE).val.i == LT_FORMULA);
        if !any {
            return;
        }
        // setupEvaluatorStateFrom(patch, scene) then (voice).
        let fi = &mut self.formula_inputs;
        *fi = c.formula_base.clone();
        fi.key = self.state.key;
        fi.channel = self.state.channel;
        fi.velocity = self.state.velocity;
        fi.releasevelocity = self.state.releasevelocity;
        fi.voice_order_at_create = self.state.voice_order_at_create;
        fi.polyat = c.poly_aftertouch[(self.state.channel & 15) as usize][(self.state.key & 127) as usize];
        fi.mpebend = 0.0;
        fi.mpetimbre = 0.0;
        fi.mpepressure = 0.0;
        fi.mpebendrange = 0;
        fi.tunedkey = self.state.get_pitch();
        fi.is_voice = true;
    }

    // ----------------------------------------------------------------------------------------
    // note handling

    /// Surge `legato`.
    pub fn legato(&mut self, c: &SceneCtx, key: i32, _velocity: i32, _detune: f32) -> (i32, i32) {
        let porta = c.p(sid::PORTAMENTO);
        if self.state.portaphase > 1.0 {
            self.state.portasrc_key = self.state.get_pitch();
        } else {
            let phase = porta_phase(c.storage, porta.porta_curve, self.state.portaphase);
            self.state.portasrc_key = (1.0 - phase) * self.state.portasrc_key + phase * self.state.get_pitch();
            if porta.porta_gliss {
                self.state.pkey = (self.state.pkey + 0.5).floor();
            }
            self.state.porta_doretrigger = false;
            if porta.porta_retrigger {
                self.retrigger_porta_if_key_changed();
            }
        }
        self.state.key = key;
        self.state.portaphase = 0.0;
        // New storage->last_key / last_channel for the synth to store.
        (key, self.state.channel)
    }

    fn retrigger_porta_if_key_changed(&mut self) {
        let k = (self.state.pkey + 0.5).floor();
        if k != self.state.priorpkey {
            self.state.priorpkey = k;
            self.state.porta_doretrigger = true;
        }
    }

    /// Surge `release`.
    pub fn release(&mut self, c: &SceneCtx) {
        self.amp_eg.release();
        self.filter_eg.release();
        for l in self.lfo.iter_mut() {
            l.release(c.params);
        }
        self.state.gate = false;
        self.release_velocity = self.state.releasevelocity as f32 / 127.0;
    }

    /// Surge `uber_release`.
    pub fn uber_release(&mut self) {
        self.amp_eg.uber_release();
        self.state.gate = false;
        self.state.uberrelease = true;
    }

    /// Surge `resetVelocity`.
    pub fn reset_velocity(&mut self, v: i32) {
        self.state.velocity = v;
        self.state.fvel = v as f32 / 127.0;
        self.velocity_source.set_target(0, self.state.fvel);
    }

    /// Surge `restartAEGFEGAttack`.
    pub fn restart_aeg_feg_attack(&mut self, c: &SceneCtx, aeg: f32, feg: f32) {
        self.amp_eg.attack_from(c.params, &self.localcopy, aeg);
        self.filter_eg.attack_from(c.params, &self.localcopy, feg);
    }

    /// Surge `retriggerLFOEnvelopes`.
    pub fn retrigger_lfo_envelopes(&mut self, c: &SceneCtx) {
        self.update_formula_inputs(c);
        for i in 0..N_LFOS_VOICE {
            let env = lfo_env(c, i, &self.localcopy, &self.formula_inputs);
            if c.p(sid::lfo(i) + sid::LFO_TRIGMODE).val.i == LM_KEYTRIGGER {
                self.lfo[i].attack(&env);
            } else {
                self.lfo[i].retrigger_envelope(&env);
            }
        }
        self.snap_random(c.scene_mod);
    }

    /// Surge `resetPortamentoFrom` (standard tuning).
    pub fn reset_portamento_from(&mut self, c: &SceneCtx, key: i32, _channel: i32) {
        let porta = c.p(sid::PORTAMENTO);
        if c.p(sid::POLYMODE).val.i == PM_MONO_ST_FP || porta.val.f == porta.val_min.f {
            self.state.portasrc_key = self.state.get_pitch();
        } else {
            self.state.portasrc_key = key as f32;
        }
        self.state.priorpkey = self.state.portasrc_key;
        self.state.portaphase = 0.0;
    }

    fn osc_ctx<'b>(&'b self, c: &SceneCtx<'b>, o: usize) -> OscCtx<'b> {
        let n = c.osc_extra_n[o].clamp(0, 16) as usize;
        OscCtx {
            storage: c.storage,
            osc: OscParams { params: c.osc_params(o), localcopy: &self.localcopy, extra_config: &c.osc_extra[o][..n], wavetable: c.wavetables[o] },
        }
    }

    fn osc_pitch(&self, c: &SceneCtx, o: usize, pitch: f32) -> f32 {
        let ktrkroot = 60.0;
        let op = c.osc_params(o);
        let base = if op[sid::OSC_KEYTRACK].val.i != 0 { pitch } else { ktrkroot + self.state.scenepbpitch };
        self.note_shift_from_pitch_param(c, base + self.octave_size * op[sid::OSC_OCTAVE].val.i as f32, o)
    }

    /// Surge `retriggerOSC`.
    pub fn retrigger_osc(&mut self, c: &SceneCtx, reset_phase: bool) {
        let nzid = c.p(sid::DRIFT).extend_range;
        for i in 0..N_OSCS {
            if self.osc[i].is_some() {
                // Upstream passes oscillator 0 to noteShiftFromPitchParam for every osc.
                let ktrkroot = 60.0;
                let op = c.osc_params(i);
                let base = if op[sid::OSC_KEYTRACK].val.i != 0 { self.state.get_pitch() } else { ktrkroot + self.state.scenepbpitch };
                let usep = self.note_shift_from_pitch_param(c, base + self.octave_size * op[sid::OSC_OCTAVE].val.i as f32, 0);
                let mut slot = core::mem::replace(&mut self.osc[i], OscSlot::Empty);
                slot.retrigger(&self.osc_ctx(c, i), usep, nzid, reset_phase);
                self.osc[i] = slot;
            }
        }
    }

    /// Surge `noteShiftFromPitchParam`.
    fn note_shift_from_pitch_param(&self, c: &SceneCtx, note0: f32, osc_num: usize) -> f32 {
        let pp = &c.osc_params(osc_num)[sid::OSC_PITCH];
        let v = self.localcopy[pp.id_in_scene as usize].f;
        if v == 0.0 {
            return note0;
        }
        if pp.absolute {
            let storage = c.storage;
            let fq_shift = 10.0 * v * if pp.extend_range { 12.0 } else { 1.0 };
            let table_note0 = note0 + 256.0;
            let mut table_idx = table_note0 as i32;
            if table_idx > 0x1fe {
                table_idx = 0x1fe;
            }
            let table_frac = table_note0 - table_idx as f32;
            let tp = &storage.table_pitch;
            let mut pitch0 = tp[table_idx as usize] * (1.0 - table_frac) + tp[table_idx as usize + 1] * table_frac;
            let mut target = pitch0 + fq_shift / MIDI_0_FREQ as f32;
            if target < 0.0 {
                target = 0.01;
            }
            if fq_shift > 0.0 {
                while table_idx < 0x1fe {
                    let pitch1 = tp[table_idx as usize + 1];
                    if pitch0 <= target && pitch1 > target {
                        break;
                    }
                    pitch0 = pitch1;
                    table_idx += 1;
                }
            } else {
                while table_idx > 0 {
                    let pitch1 = tp[table_idx as usize - 1];
                    if pitch0 >= target && pitch1 < target {
                        table_idx -= 1;
                        break;
                    }
                    pitch0 = pitch1;
                    table_idx -= 1;
                }
            }
            let ti = table_idx as usize;
            let frac = (target - tp[ti]) / (tp[ti + 1] - tp[ti]);
            table_idx as f32 + frac - 256.0
        } else {
            note0 + v * if pp.extend_range { 12.0 } else { 1.0 }
        }
    }

    fn pitchbend_semitones(&self, c: &SceneCtx) -> f32 {
        let mut pb = c.scene_mod.pitchbend.get_output(0);
        if pb > 0.0 {
            let p = c.p(sid::PBRANGE_UP);
            pb *= p.val.i as f32 * if p.extend_range { 0.01 } else { 1.0 };
        } else {
            let p = c.p(sid::PBRANGE_DN);
            pb *= p.val.i as f32 * if p.extend_range { 0.01 } else { 1.0 };
        }
        pb
    }

    fn scene_pitch_offset(&self, c: &SceneCtx, pb: f32) -> f32 {
        let pitch = c.p(sid::PITCH);
        pb + self.localcopy[sid::PITCH].f * if pitch.extend_range { 12.0 } else { 1.0 } + self.octave_size * self.localcopy[sid::OCTAVE].i as f32
    }

    /// Surge `switch_toggled`: re-read the routing switches, (re)spawn oscillators whose type
    /// changed and reset filter units whose type changed.
    pub fn switch_toggled(&mut self, c: &SceneCtx) {
        self.update_portamento(c);
        let pb = self.pitchbend_semitones(c);
        self.state.scenepbpitch = self.scene_pitch_offset(c, pb);
        self.state.pitch = self.state.pkey + self.state.scenepbpitch;
        self.keytrack = (self.state.pitch - c.p(sid::KEYTRACK_ROOT).val.i as f32) * (1.0 / 12.0);
        for r in c.mod_voice {
            if r.src == ms::KEYTRACK {
                self.localcopy[r.dst].f += r.depth * self.keytrack * (1.0 - r.muted as i32 as f32);
            }
        }

        let nzid = c.p(sid::DRIFT).extend_range;
        for i in 0..N_OSCS {
            let t = c.osc_params(i)[sid::OSC_TYPE].val.i;
            if self.osctype[i] != t {
                let mut slot = OscSlot::spawn(OscType::from_i32(t), c.storage);
                if slot.is_some() {
                    let ktrkroot = 60.0;
                    let op = c.osc_params(i);
                    let base = if op[sid::OSC_KEYTRACK].val.i != 0 { self.state.pitch } else { ktrkroot + self.state.scenepbpitch };
                    let usep = self.note_shift_from_pitch_param(c, base + self.octave_size * op[sid::OSC_OCTAVE].val.i as f32, 0);
                    slot.init(&self.osc_ctx(c, i), usep, false, nzid);
                }
                self.osc[i] = slot;
                self.osctype[i] = t;
            }
        }

        let fm = c.p(sid::FM_SWITCH).val.i;
        let b = |id: usize| c.p(id).val.i != 0;
        let solo = b(sid::SOLO_O1) || b(sid::SOLO_O2) || b(sid::SOLO_O3) || b(sid::SOLO_NOISE) || b(sid::SOLO_RING12) || b(sid::SOLO_RING23);
        if solo {
            self.set_path(
                b(sid::SOLO_O1),
                b(sid::SOLO_O2),
                b(sid::SOLO_O3),
                (fm != 0 && b(sid::SOLO_O1)) as i32,
                b(sid::SOLO_RING12),
                b(sid::SOLO_RING23),
                b(sid::SOLO_NOISE),
            );
        } else {
            self.set_path(!b(sid::MUTE_O1), !b(sid::MUTE_O2), !b(sid::MUTE_O3), fm, !b(sid::MUTE_RING12), !b(sid::MUTE_RING23), !b(sid::MUTE_NOISE));
        }

        let wide = c.p(sid::FB_CONFIG).val.i == FilterConfig::Wide as i32;
        for u in 0..N_FILTERUNITS_PER_SCENE {
            let (ty_id, st_id) = if u == 0 { (sid::F1_TYPE, sid::F1_SUBTYPE) } else { (sid::F2_TYPE, sid::F2_SUBTYPE) };
            let k = FuKey { ty: c.p(ty_id).val.i, subtype: c.p(st_id).val.i };
            if k != self.fu_key[u] {
                self.chain.fu[u].clear();
                self.fu_key[u] = k;
                if wide {
                    self.chain.fu[u + 2].clear();
                    self.fu_key[u + 2] = k;
                }
                self.cm[u].reset();
            }
        }
    }

    fn set_path(&mut self, o1: bool, o2: bool, o3: bool, fm: i32, r12: bool, r23: bool, noise: bool) {
        self.use_osc = [o1, o2, o3];
        self.fm_mode = fm;
        self.ring12 = r12;
        self.ring23 = r23;
        self.noise = noise;
    }

    /// Surge `update_portamento` (standard tuning).
    fn update_portamento(&mut self, c: &SceneCtx) {
        let storage = c.storage;
        let porta = c.p(sid::PORTAMENTO);
        let mut const_rate_factor = 1.0f32;
        let quant_step = 12.0f32;
        if porta.porta_constrate {
            const_rate_factor = 1.0 / ((1.0 / quant_step) * (self.state.get_pitch() - self.state.portasrc_key).abs() + 0.00001);
        }
        let porta_clamp = 4.0f32;
        let pv = self.localcopy[sid::PORTAMENTO].f;
        self.state.portaphase += storage.envelope_rate_linear(pv.min(porta_clamp)) * if porta.temposync { storage.temposyncratio } else { 1.0 } * const_rate_factor;
        if self.state.portaphase < 1.0 && pv > porta.val_min.f {
            let phase = porta_phase(storage, porta.porta_curve, self.state.portaphase);
            self.state.pkey = (1.0 - phase) * self.state.portasrc_key + phase * self.state.get_pitch();
            if porta.porta_gliss {
                self.state.pkey = (self.state.pkey + 0.5).floor();
            }
            self.state.porta_doretrigger = false;
            if porta.porta_retrigger {
                self.retrigger_porta_if_key_changed();
            }
        } else {
            self.state.pkey = self.state.get_pitch();
        }
        self.state.pkey += self.note_expressions[NoteExpression::Pitch as usize];
    }

    fn routefilter(c: &SceneCtx, r: i32) -> i32 {
        let cfg = c.p(sid::FB_CONFIG).val.i;
        if (cfg == FilterConfig::Serial1 as i32 || cfg == FilterConfig::Serial2 as i32 || cfg == FilterConfig::Serial3 as i32) && r == 1 {
            0
        } else {
            r
        }
    }

    /// Surge `applyModulationToLocalcopy` (non-MPE).
    fn apply_modulation_to_localcopy(&mut self, c: &SceneCtx, no_lfo_sources: bool) {
        for r in c.mod_voice {
            if no_lfo_sources && ms::is_lfo(r.src) {
                continue;
            }
            if let Some(o) = self.source_output(c, r.src, r.src_index) {
                self.localcopy[r.dst].f += r.depth * o * (1.0 - r.muted as i32 as f32);
            }
        }
        // Not MPE: channel aftertouch is already smoothed at scene level.
        self.mono_aftertouch.init(0, c.channel_pressure[(self.state.channel & 15) as usize]);
        self.timbre.set_target(0, self.note_expressions[NoteExpression::Timbre as usize]);
        self.timbre.process_block();

        for pm in &self.poly_mods[..self.poly_mod_count] {
            let lc = &mut self.localcopy[pm.param_id];
            match pm.vt {
                Some(ValType::Float) => lc.f += pm.value as f32,
                Some(ValType::Int) => lc.i = ((lc.i as f64 + pm.value).round() as i32).clamp(pm.imin, pm.imax),
                Some(ValType::Bool) => {
                    if pm.value > 0.5 {
                        lc.i = 1;
                    }
                    if pm.value < 0.5 {
                        lc.i = 0;
                    }
                }
                None => {}
            }
        }
    }

    /// Surge `applyPolyphonicParamModulation`.
    pub fn apply_polyphonic_param_modulation(&mut self, p: &Parameter, value: f64, underlying_mono_mod: f64) {
        let pid = p.id_in_scene.max(0) as usize;
        let mk = |pp: &mut PolyParamMod| {
            pp.vt = Some(p.valtype);
            match p.valtype {
                ValType::Float => pp.value = value * (p.val_max.f - p.val_min.f) as f64,
                ValType::Int => {
                    pp.value = value * (p.val_max.i - p.val_min.i) as f64;
                    pp.imin = p.val_min.i;
                    pp.imax = p.val_max.i;
                }
                ValType::Bool => pp.value = value,
            }
            pp.value -= underlying_mono_mod;
        };
        for pp in self.poly_mods[..self.poly_mod_count].iter_mut() {
            if pp.param_id == pid {
                mk(pp);
                return;
            }
        }
        if self.poly_mod_count < MAX_POLY_PARAM_MODS {
            let pp = &mut self.poly_mods[self.poly_mod_count];
            pp.param_id = pid;
            mk(pp);
            self.poly_mod_count += 1;
        }
    }

    /// Surge `applyNoteExpression`.
    pub fn apply_note_expression(&mut self, net: NoteExpression, value: f32) {
        self.note_expressions[net as usize] = value;
    }

    // ----------------------------------------------------------------------------------------
    // per block

    /// Surge `calc_ctrldata`. `with_ramps` is upstream's `Q != nullptr`.
    fn calc_ctrldata(&mut self, c: &SceneCtx, with_ramps: bool) {
        let storage = c.storage;
        self.update_formula_inputs(c);
        {
            let env = lfo_env(c, 0, &self.localcopy, &self.formula_inputs);
            self.lfo[0].process_block(&env);
        }
        self.velocity_source.process_block();
        for i in 1..N_LFOS_VOICE {
            if c.scene_mod.doprocess[(ms::LFO1 + i as i32) as usize] {
                let env = lfo_env(c, i, &self.localcopy, &self.formula_inputs);
                self.lfo[i].process_block(&env);
            }
        }

        let pm = c.p(sid::POLYMODE).val.i;
        let from_current = (pm == PM_POLY && c.config.poly_voice_repeated_key == ONE_VOICE_PER_KEY)
            || (pm != PM_POLY && c.config.mono_voice_envelope == RESTART_FROM_LATEST);
        for i in 0..N_LFOS_VOICE {
            if self.lfo[i].retrigger_aeg {
                let val = if from_current { self.amp_eg.get_output() } else { 0.0 };
                self.amp_eg.retrigger_from(c.params, &self.localcopy, val);
            }
            if self.lfo[i].retrigger_feg {
                let val = if from_current { self.filter_eg.get_output() } else { 0.0 };
                self.filter_eg.retrigger_from(c.params, &self.localcopy, val);
            }
        }
        self.amp_eg.process_block(storage, c.params, &self.localcopy);
        self.filter_eg.process_block(storage, c.params, &self.localcopy);
        if self.amp_eg.is_idle() {
            self.state.keep_playing = false;
        }

        self.localcopy.copy_from_slice(c.scenedata);
        self.apply_modulation_to_localcopy(c, false);

        self.update_portamento(c);
        if self.state.porta_doretrigger {
            self.state.porta_doretrigger = false;
            self.amp_eg.retrigger(c.params, &self.localcopy);
            self.filter_eg.retrigger(c.params, &self.localcopy);
        }

        let pb = self.pitchbend_semitones(c);
        self.octave_size = 12.0;
        self.state.scenepbpitch = self.scene_pitch_offset(c, pb);
        self.state.pitch = self.state.pkey + self.state.scenepbpitch;
        self.keytrack = (self.state.pitch - c.p(sid::KEYTRACK_ROOT).val.i as f32) * (1.0 / 12.0);

        if c.scene_mod.doprocess[ms::POLYAFTERTOUCH as usize] {
            let addl = self.note_expressions[NoteExpression::Pressure as usize];
            self.poly_aftertouch.set_target(0, addl + c.poly_aftertouch[(self.state.channel & 15) as usize][(self.state.key & 127) as usize]);
            self.poly_aftertouch.process_block();
        }

        for le in 0..7 {
            let v = self.localcopy[LAG_ID[le]].f;
            let t = if le == LE_PFG { storage.db_to_linear(v) } else { amp_to_linear(v) };
            self.osclevels[le].set_target(t);
        }

        self.route = [
            Self::routefilter(c, c.p(sid::ROUTE_O1).val.i),
            Self::routefilter(c, c.p(sid::ROUTE_O2).val.i),
            Self::routefilter(c, c.p(sid::ROUTE_O3).val.i),
            Self::routefilter(c, c.p(sid::ROUTE_RING12).val.i),
            Self::routefilter(c, c.p(sid::ROUTE_RING23).val.i),
            Self::routefilter(c, c.p(sid::ROUTE_NOISE).val.i),
        ];

        // Non-MPE: channel pan is 0, so main + voice channel pan add nothing.
        let mut pan1 = limit_range(self.localcopy[sid::PAN].f + (self.note_expressions[NoteExpression::Pan as usize] * 2.0 - 1.0), -1.0, 1.0);
        let mut amp = 0.5 * amp_to_linear(self.localcopy[sid::VOLUME].f);
        amp *= self.note_expressions[NoteExpression::Volume as usize];
        let cfg = c.p(sid::FB_CONFIG).val.i;
        if cfg == FilterConfig::Wide as i32 {
            amp *= 0.6666666;
        } else if cfg == FilterConfig::Stereo as i32 {
            amp *= 1.3333333;
        }
        if cfg == FilterConfig::Stereo as i32 || cfg == FilterConfig::Wide as i32 {
            let pan2 = pan1 + self.localcopy[sid::WIDTH].f;
            pan1 -= self.localcopy[sid::WIDTH].f;
            let amp2l = amp * megapan_l(pan2);
            let amp2r = amp * megapan_r(pan2);
            if with_ramps {
                self.chain.out2_l.set(self.fbp_out[2], amp2l);
                self.chain.out2_r.set(self.fbp_out[3], amp2r);
            }
            self.fbp_out[2] = amp2l;
            self.fbp_out[3] = amp2r;
        }
        let ampl = amp * megapan_l(pan1);
        let ampr = amp * megapan_r(pan1);
        if with_ramps {
            self.chain.out_l.set(self.fbp_out[0], ampl);
            self.chain.out_r.set(self.fbp_out[1], ampr);
        }
        self.fbp_out[0] = ampl;
        self.fbp_out[1] = ampr;
    }

    /// `SetQFB(nullptr, 0)`: first-time init of the chain values.
    fn set_qfb_init(&mut self, c: &SceneCtx) {
        let (mix1, mix2) = self.filter_mix(c);
        let (gain, drive, fb) = self.gain_drive_fb(c);
        let ws_type = c.p(sid::WS_TYPE).val.i;
        for w in self.chain.ws.iter_mut() {
            wsbind::initialize_waveshaper_register(ws_type, &mut w.r);
        }
        self.fbp_gain = gain;
        self.fbp_drive = drive;
        self.fbp_fb = fb;
        self.fbp_mix1 = mix1;
        self.fbp_mix2 = mix2;
    }

    fn filter_mix(&self, c: &SceneCtx) -> (f32, f32) {
        let fb = self.localcopy[sid::F_BALANCE].f;
        let cfg = c.p(sid::FB_CONFIG).val.i;
        if cfg == FilterConfig::Serial1 as i32 || cfg == FilterConfig::Serial2 as i32 || cfg == FilterConfig::Serial3 as i32 || cfg == FilterConfig::Ring as i32 || cfg == FilterConfig::Wide as i32 {
            ((1.0 - fb).min(1.0), (1.0 + fb).min(1.0))
        } else {
            (0.5 - 0.5 * fb, 0.5 + 0.5 * fb)
        }
    }

    fn gain_drive_fb(&self, c: &SceneCtx) -> (f32, f32, f32) {
        let s = c.storage;
        let drive = s.db_to_linear(c.p(sid::WS_DRIVE).get_extended(self.localcopy[sid::WS_DRIVE].f));
        let gain = s.db_to_linear(self.localcopy[sid::VCA_LEVEL].f + self.localcopy[sid::VCA_VELSENSE].f * (1.0 - self.velocity_source.get_output(0))) * self.amp_eg.get_output();
        let fb = c.p(sid::FEEDBACK).get_extended(self.localcopy[sid::FEEDBACK].f);
        (gain, drive, fb)
    }

    /// `SetQFB(Q, e)`: set this block's ramps and filter coefficients.
    fn set_qfb(&mut self, c: &SceneCtx) {
        let (mix1, mix2) = self.filter_mix(c);
        let (gain, drive, fb) = self.gain_drive_fb(c);
        self.chain.gain.set(self.fbp_gain, gain);
        self.chain.drive.set(self.fbp_drive, drive);
        self.chain.fb.set(self.fbp_fb, fb);
        self.chain.mix1.set(self.fbp_mix1, mix1);
        self.chain.mix2.set(self.fbp_mix2, mix2);
        for w in self.chain.ws.iter_mut() {
            w.init = true;
        }
        self.fbp_gain = gain;
        self.fbp_drive = drive;
        self.fbp_fb = fb;
        self.fbp_mix1 = mix1;
        self.fbp_mix2 = mix2;

        for u in 0..4 {
            self.chain.fu[u].active = true;
        }
        let keytrack = self.state.pitch - c.p(sid::KEYTRACK_ROOT).val.i as f32;
        let fenv = self.filter_eg.get_output();
        let lc = &self.localcopy;
        let cutoff_a = lc[sid::F1_CUTOFF].f + lc[sid::F1_KEYTRACK].f * keytrack + lc[sid::F1_ENVMOD].f * fenv;
        let mut cutoff_b = lc[sid::F2_CUTOFF].f + lc[sid::F2_KEYTRACK].f * keytrack + lc[sid::F2_ENVMOD].f * fenv;
        if c.p(sid::F2_CUTOFF_IS_OFFSET).val.i != 0 {
            cutoff_b += cutoff_a;
        }
        let reso_a = lc[sid::F1_RESONANCE].f;
        let reso_b = if c.p(sid::F2_LINK_RESONANCE).val.i != 0 { lc[sid::F1_RESONANCE].f } else { lc[sid::F2_RESONANCE].f };
        let f1t = c.p(sid::F1_TYPE).val.i;
        let f2t = c.p(sid::F2_TYPE).val.i;
        self.cm[0].make_coeffs(cutoff_a, reso_a, FilterType::from_i32(f1t), c.p(sid::F1_SUBTYPE).val.i, c.storage, c.p(sid::F1_CUTOFF).extend_range, 0.0, 0.0, 0.0);
        self.cm[1].make_coeffs(cutoff_b, reso_b, FilterType::from_i32(f2t), c.p(sid::F2_SUBTYPE).val.i, c.storage, c.p(sid::F2_CUTOFF).extend_range, 0.0, 0.0, 0.0);

        let wide = c.p(sid::FB_CONFIG).val.i == FilterConfig::Wide as i32;
        for (u, t) in [f1t, f2t].into_iter().enumerate() {
            if t != 0 {
                self.cm[u].update_state(&mut self.chain.fu[u]);
                if wide {
                    self.cm[u].update_state(&mut self.chain.fu[u + 2]);
                    // Upstream hands the right unit the left unit's comb write position.
                    self.chain.fu[u + 2].wp = self.chain.fu[u].wp;
                }
            }
        }
    }

    /// `GetQFB`: carry the ramped coefficients into the next block.
    fn get_qfb(&mut self, c: &SceneCtx) {
        for (u, id) in [sid::F1_TYPE, sid::F2_TYPE].into_iter().enumerate() {
            if c.p(id).val.i != 0 {
                self.cm[u].update_coefficients(&self.chain.fu[u]);
            }
        }
    }

    /// Surge `process_block` plus the filter block for this voice: renders one oversampled
    /// block into `bus_l`/`bus_r`. Returns false when the voice has finished.
    pub fn process_block(&mut self, c: &SceneCtx, kernels: ChainKernels<FilterUnitState, WaveshaperState>, bus_l: &mut [f32; BLOCK_SIZE_OS], bus_r: &mut [f32; BLOCK_SIZE_OS]) -> bool {
        self.calc_ctrldata(c, true);
        let storage = c.storage;
        let is_wide = c.p(sid::FB_CONFIG).val.i == FilterConfig::Wide as i32;
        let drift = self.localcopy[sid::DRIFT].f;
        let mut tblock = [0.0f32; BLOCK_SIZE_OS];
        let mut tblock2 = [0.0f32; BLOCK_SIZE_OS];
        clear_block::<BLOCK_SIZE_OS>(&mut self.output[0]);
        clear_block::<BLOCK_SIZE_OS>(&mut self.output[1]);
        for o in self.osc.iter_mut() {
            o.set_gate(self.state.gate);
        }
        let [osc1, osc2, osc3] = self.use_osc;
        let (ring12, ring23, fm_mode) = (self.ring12, self.ring23, self.fm_mode);
        let fm_depth = storage.db_to_linear(self.localcopy[sid::FM_DEPTH].f);

        // Oscillator 3.
        if osc3 || ring23 || ((osc1 || osc2 || ring12) && fm_mode == FM_3TO2TO1) || ((osc1 || ring12) && fm_mode == FM_2AND3TO1) {
            let p = self.osc_pitch(c, 2, self.state.pitch);
            let mut slot = core::mem::replace(&mut self.osc[2], OscSlot::Empty);
            slot.process_block(&self.osc_ctx(c, 2), p, drift, is_wide, None, 0.0);
            self.osc[2] = slot;
            if osc3 {
                self.mix_osc(LE_OSC3, 2, 2, is_wide, &mut tblock, &mut tblock2);
            }
        }
        // Oscillator 2.
        if osc2 || ring12 || ring23 || (fm_mode != FM_OFF && osc1) {
            let p = self.osc_pitch(c, 1, self.state.pitch);
            let mut slot = core::mem::replace(&mut self.osc[1], OscSlot::Empty);
            if fm_mode == FM_3TO2TO1 {
                self.fmbuffer = *self.osc[2].output();
                let fmb = self.fmbuffer;
                slot.process_block(&self.osc_ctx(c, 1), p, drift, is_wide, Some(&fmb), fm_depth);
            } else {
                slot.process_block(&self.osc_ctx(c, 1), p, drift, is_wide, None, 0.0);
            }
            self.osc[1] = slot;
            if osc2 {
                self.mix_osc(LE_OSC2, 1, 1, is_wide, &mut tblock, &mut tblock2);
            }
        }
        // Oscillator 1.
        if osc1 || ring12 {
            let p = self.osc_pitch(c, 0, self.state.pitch);
            let mut fmb = [0.0f32; BLOCK_SIZE_OS];
            let fm = if fm_mode == FM_2AND3TO1 {
                add_block::<BLOCK_SIZE_OS>(self.osc[1].output(), self.osc[2].output(), &mut fmb);
                self.fmbuffer = fmb;
                true
            } else if fm_mode != FM_OFF {
                // fm_2to1 and fm_3to2to1 both modulate osc 1 from osc 2.
                fmb = *self.osc[1].output();
                true
            } else {
                false
            };
            let mut slot = core::mem::replace(&mut self.osc[0], OscSlot::Empty);
            if fm {
                slot.process_block(&self.osc_ctx(c, 0), p, drift, is_wide, Some(&fmb), fm_depth);
            } else {
                slot.process_block(&self.osc_ctx(c, 0), p, drift, is_wide, None, 0.0);
            }
            self.osc[0] = slot;
            if osc1 {
                self.mix_osc(LE_OSC1, 0, 0, is_wide, &mut tblock, &mut tblock2);
            }
        }
        if ring12 {
            let mode = c.p(sid::LEVEL_RING12).deform_type;
            self.ring(0, 1, LE_RING12, 3, mode, is_wide, &mut tblock, &mut tblock2);
        }
        if ring23 {
            let mode = c.p(sid::LEVEL_RING23).deform_type;
            self.ring(1, 2, LE_RING23, 4, mode, is_wide, &mut tblock, &mut tblock2);
        }
        if self.noise {
            let dt = c.p(sid::NOISE_COLOUR).deform_type;
            let stereo = (dt & 1) == 0 && is_wide;
            if dt & 2 != 0 {
                self.generate_tilt_noise(c, is_wide, stereo, &mut tblock, &mut tblock2);
            } else {
                self.generate_legacy_noise(storage, is_wide, stereo, &mut tblock, &mut tblock2);
            }
            let (tl, tr) = if is_wide { (&tblock, &tblock2) } else { (&tblock, &tblock) };
            if self.route[5] < 2 {
                accumulate_from_to::<BLOCK_SIZE_OS>(tl, &mut self.output[0]);
            }
            if self.route[5] > 0 {
                accumulate_from_to::<BLOCK_SIZE_OS>(tr, &mut self.output[1]);
            }
        }

        // Pre-filter gain.
        {
            let [o0, o1] = &mut self.output;
            self.osclevels[LE_PFG].multiply_2_blocks(o0, o1);
        }

        self.set_qfb(c);
        let cfg = filter_config(c.p(sid::FB_CONFIG).val.i);
        let [dl, dr] = &self.output;
        self.chain.process(cfg, kernels, dl, dr, bus_l, bus_r);
        self.get_qfb(c);

        self.age += 1;
        if !self.state.gate {
            self.age_release += 1;
        }
        self.state.keep_playing
    }

    fn mix_osc(&mut self, le: usize, o: usize, route: usize, is_wide: bool, tblock: &mut [f32; BLOCK_SIZE_OS], tblock2: &mut [f32; BLOCK_SIZE_OS]) {
        if is_wide {
            self.osclevels[le].multiply_2_blocks_to(self.osc[o].output(), self.osc[o].output_r(), tblock, tblock2);
        } else {
            self.osclevels[le].multiply_block_to(self.osc[o].output(), tblock);
        }
        let tr: &[f32; BLOCK_SIZE_OS] = if is_wide { tblock2 } else { tblock };
        if self.route[route] < 2 {
            accumulate_from_to::<BLOCK_SIZE_OS>(tblock, &mut self.output[0]);
        }
        if self.route[route] > 0 {
            accumulate_from_to::<BLOCK_SIZE_OS>(tr, &mut self.output[1]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ring(&mut self, a: usize, b: usize, le: usize, route: usize, mode: i32, is_wide: bool, tblock: &mut [f32; BLOCK_SIZE_OS], tblock2: &mut [f32; BLOCK_SIZE_OS]) {
        let (s1l, s2l) = (self.osc[a].output(), self.osc[b].output());
        combine(mode, s1l, s2l, tblock);
        if is_wide {
            let (s1r, s2r) = (self.osc[a].output_r(), self.osc[b].output_r());
            combine(mode, s1r, s2r, tblock2);
            self.osclevels[le].multiply_2_blocks(tblock, tblock2);
        } else {
            self.osclevels[le].multiply_block(tblock);
        }
        let tr: &[f32; BLOCK_SIZE_OS] = if is_wide { tblock2 } else { tblock };
        if self.route[route] < 2 {
            accumulate_from_to::<BLOCK_SIZE_OS>(tblock, &mut self.output[0]);
        }
        if self.route[route] > 0 {
            accumulate_from_to::<BLOCK_SIZE_OS>(tr, &mut self.output[1]);
        }
    }

    fn generate_legacy_noise(&mut self, storage: &Storage, wide: bool, stereo: bool, bl: &mut [f32; BLOCK_SIZE_OS], br: &mut [f32; BLOCK_SIZE_OS]) {
        let noisecol = limit_range(self.localcopy[sid::NOISE_COLOUR].f, -1.0, 1.0);
        let mut i = 0;
        while i < BLOCK_SIZE_OS {
            let [g0, g1] = &mut self.noisegen_l;
            bl[i] = correlated_noise_o2mk2_supplied_value(g0, g1, noisecol, storage.rand_pm1());
            bl[i + 1] = bl[i];
            if wide {
                if stereo {
                    let [r0, r1] = &mut self.noisegen_r;
                    br[i] = correlated_noise_o2mk2_supplied_value(r0, r1, noisecol, storage.rand_pm1());
                    br[i + 1] = br[i];
                } else {
                    br[i] = bl[i];
                    br[i + 1] = bl[i + 1];
                }
            }
            i += 2;
        }
        if wide {
            self.osclevels[LE_NOISE].multiply_2_blocks(bl, br);
        } else {
            self.osclevels[LE_NOISE].multiply_block(bl);
        }
    }

    fn generate_tilt_noise(&mut self, c: &SceneCtx, wide: bool, stereo: bool, bl: &mut [f32; BLOCK_SIZE_OS], br: &mut [f32; BLOCK_SIZE_OS]) {
        // VoiceTiltNoiseAdapter: level is the raw level param (dB-ish cube-law slider),
        // tilt is colour * 6, the stereo int param is `(id & 1) && wide` where id is the noise
        // colour parameter's index in the scene (a quirk kept from upstream).
        let level = self.localcopy[LAG_ID[LE_NOISE]].f;
        let tilt = limit_range(self.localcopy[sid::NOISE_COLOUR].f, -1.0, 1.0) * 6.0;
        let adapter_stereo = (sid::NOISE_COLOUR & 1) == 1 && wide;
        if wide && stereo {
            self.tilt.process_stereo(c.storage, level, tilt, adapter_stereo, bl, br);
        } else {
            self.tilt.process_mono(c.storage, level, tilt, bl);
            if wide {
                *br = *bl;
            }
        }
    }
}

/// Surge `all_ring_modes_block` (ring modulation plus the continuous-XOR combinators of
/// `CXOR.h`), for one channel.
fn combine(mode: i32, s1: &[f32; BLOCK_SIZE_OS], s2: &[f32; BLOCK_SIZE_OS], d: &mut [f32; BLOCK_SIZE_OS]) {
    let fmin = |a: f32, b: f32| a.min(b);
    let fmax = |a: f32, b: f32| a.max(b);
    match mode {
        0 => mul_block::<BLOCK_SIZE_OS>(s1, s2, d),
        1 => {
            for i in 0..BLOCK_SIZE_OS {
                d[i] = fmin(fmax(s1[i], s2[i]), -fmin(s1[i], s2[i]));
            }
        }
        2 => {
            for i in 0..BLOCK_SIZE_OS {
                let v1 = fmax(s1[i], s2[i]);
                let cx = fmin(v1, -fmin(s1[i], s2[i]));
                d[i] = fmin(v1, -fmin(cx, v1));
            }
        }
        3 => {
            for i in 0..BLOCK_SIZE_OS {
                let v1 = fmax(s1[i], s2[i]);
                let cx = fmin(v1, -fmin(s1[i], s2[i]));
                d[i] = fmin(s1[i], -fmin(cx, v1));
            }
        }
        4 => {
            for i in 0..BLOCK_SIZE_OS {
                let cx = fmin(fmax(s1[i], s2[i]), -fmin(s1[i], s2[i]));
                d[i] = fmin(-fmin(cx, s2[i]), fmax(s1[i], -s2[i]));
            }
        }
        5 => {
            for i in 0..BLOCK_SIZE_OS {
                let cx = fmin(fmax(s1[i], s2[i]), -fmin(s1[i], s2[i]));
                d[i] = fmin(-fmin(cx, s2[i]), fmax(s1[i], -cx));
            }
        }
        6 => {
            for i in 0..BLOCK_SIZE_OS {
                let cx = fmin(fmax(s1[i], s2[i]), -fmin(s1[i], s2[i]));
                d[i] = fmin(-fmin(cx, -s2[i]), fmax(s1[i], s2[i]));
            }
        }
        7 => {
            for i in 0..BLOCK_SIZE_OS {
                let cx = fmin(fmax(s1[i], s2[i]), -fmin(s1[i], s2[i]));
                d[i] = fmin(-fmin(cx, s2[i]), fmax(s1[i], cx));
            }
        }
        8 => {
            for i in 0..BLOCK_SIZE_OS {
                let p = s1[i] + s2[i];
                let m = s1[i] - s2[i];
                d[i] = fmin(fmax(p, m), -fmin(p, m));
            }
        }
        9 => {
            for i in 0..BLOCK_SIZE_OS {
                d[i] = s1[i] - fmin(fmax(s2[i], fmin(s1[i], 0.0)), fmax(s1[i], 0.0));
            }
        }
        10 => {
            for i in 0..BLOCK_SIZE_OS {
                let p = s2[i] + s1[i];
                let mf = s2[i] - s1[i];
                d[i] = fmin(s2[i], fmax(0.0, fmin(p, mf)));
            }
        }
        11 => {
            for i in 0..BLOCK_SIZE_OS {
                let p = s2[i] + s1[i];
                let mf = s2[i] - s1[i];
                d[i] = fmin(fmax(s2[i], p), fmax(0.0, fmin(p, mf)));
            }
        }
        12 => {
            for i in 0..BLOCK_SIZE_OS {
                let p = s2[i] + s1[i];
                let mf = s2[i] - s1[i];
                d[i] = fmax(fmin(fmax(-s1[i], s2[i]), mf), fmin(p, -p));
            }
        }
        // Upstream leaves the block untouched for unknown modes.
        _ => {}
    }
}

fn porta_phase(storage: &Storage, curve: i32, x: f32) -> f32 {
    match curve {
        PORTA_LOG => storage.glide_log(x),
        PORTA_EXP => storage.glide_exp(x),
        _ => x,
    }
}

pub fn filter_config(i: i32) -> FilterConfig {
    use FilterConfig::*;
    [Serial1, Serial2, Serial3, Dual1, Dual2, Stereo, Ring, Wide][i.clamp(0, 7) as usize]
}

/// The environment one LFO of this scene runs in, reading `lc` as its parameter values.
pub fn lfo_env<'a>(c: &SceneCtx<'a>, l: usize, lc: &'a [PData], fi: &'a FormulaInputs) -> LfoEnv<'a> {
    LfoEnv {
        storage: c.storage,
        params: c.params,
        lc,
        ss: &c.stepseq[l],
        ms: &c.msegs[l],
        formula: c.formulae[l].as_ref(),
        formula_inputs: Some(fi),
        extra_amplitude_scaled: c.lfo_extra_amplitude[l] == 1,
    }
}
