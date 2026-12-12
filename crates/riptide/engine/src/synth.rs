// SPDX-License-Identifier: GPL-3.0-or-later
//! The SYMP Riptide synth engine: port of Surge XT `SurgeSynthesizer` (note handling, voice
//! management, `processControl`, `process`, `loadFx`) and the patch-side `copy_scenedata` /
//! `copy_globaldata` / routing split (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team and
//! Claes Johanson / Vember Audio).
//!
//! Deliberate differences from upstream:
//! * 12-TET only, no MPE, no MTS-ESP, no MIDI-channel-to-octave mode, no MIDI learn or soft
//!   takeover, no host note-ended notifications (the hooks are no-ops).
//! * Voices live in a fixed pool and the per-scene voice lists hold pool indices in the same
//!   order Surge's `std::list` does.
//! * Each voice runs its own filter block (no four-voice SIMD packing).
//! * Patches are swapped with [`Synth::load_patch`] off the audio callback; there is no
//!   background loader thread or master fade.
use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::filter_chain::ChainKernels;
use crate::formula::{FormulaInputs, FormulaProgram};
use crate::modulators::controller::{ms, SmoothingMode};
use crate::modulators::lfo::{LfoEnv, LT_FORMULA, LT_STEPSEQ};
use crate::modulators::mseg::MsegModel;
use crate::scene_mod::{Macros, ModLists, Routing, SceneMod};
use crate::voice::{SceneCtx, Voice, VoiceStart, PM_LATCH, PM_MONO, PM_MONO_FP, PM_MONO_ST, PM_MONO_ST_FP, PM_POLY, RESTART_FROM_LATEST};
use crate::statics;
use crate::wsbind;
use symp_riptide_core::bb::biquad::BiquadFilter;
use symp_riptide_core::bb::block_ops::{accumulate_from_to, block_abs_max, clear_block, copy_from_to};
use symp_riptide_core::bb::clippers::{hardclip_block, hardclip_block8};
use symp_riptide_core::bb::lipol::LipolPsBlocksz;
use symp_riptide_core::consts::*;
use symp_riptide_core::fx::{Effect, FxCtx};
use symp_riptide_core::params::{gid, sid, FxParams, PData, Parameter};
use symp_riptide_core::patchdata::PatchData;
use symp_riptide_core::storage::Storage;
use symp_riptide_core::util::*;
use symp_riptide_core::wavetable::Wavetable;
use symp_riptide_filters::{get_filter_unit, FilterType, FilterUnitState};

type HalfRate = symp_riptide_fx_chow::local_bb::halfrate::HalfRateFilter;

// scene_mode
const SM_SINGLE: i32 = 0;
const SM_SPLIT: i32 = 1;
const SM_DUAL: i32 = 2;
const SM_CHSPLIT: i32 = 3;

// MonoVoicePriorityMode
const NOTE_ON_LATEST_RETRIGGER_HIGHEST: i32 = 0;
const ALWAYS_LATEST: i32 = 1;
const ALWAYS_HIGHEST: i32 = 2;
const ALWAYS_LOWEST: i32 = 3;

// fx slots / bypass
const FXSLOT_AINS: [usize; 4] = [0, 1, 8, 9];
const FXSLOT_BINS: [usize; 4] = [2, 3, 10, 11];
const FXSLOT_SEND: [usize; 4] = [4, 5, 12, 13];
const FXSLOT_GLOBAL: [usize; 4] = [6, 7, 14, 15];
const FXB_ALL_FX: i32 = 0;
const FXB_NO_SENDS: i32 = 1;
const FXB_NO_FX: i32 = 3;

// hardclip modes
const HARDCLIP_TO_18DBFS: i32 = 1;
const HARDCLIP_TO_0DBFS: i32 = 2;

const N_HP_BQ: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
pub struct KeyState {
    pub keystate: i32,
    pub key_is_down: bool,
    pub lastdetune: i32,
    pub last_note_id: i32,
    pub voice_order: i64,
    pub sostenuto_captured: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ChannelState {
    pub keys: [KeyState; 128],
    pub hold: bool,
    pub sostenuto: bool,
    pub pressure: f32,
    pub pitch_bend: i32,
}

impl Default for ChannelState {
    fn default() -> Self {
        ChannelState { keys: [KeyState::default(); 128], hold: false, sostenuto: false, pressure: 0.0, pitch_bend: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
struct HoldItem {
    channel: i32,
    key: i32,
    original_channel: i32,
    original_key: i32,
    host_noteid: i32,
}

/// Effect spawn across the effect crates (Surge `spawn_effect`).
pub fn spawn_effect(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>> {
    if t == FxType::Off {
        return None;
    }
    symp_riptide_fx_surge::spawn(t, storage).or_else(|| symp_riptide_fx_chow::spawn(t, storage)).or_else(|| symp_riptide_fx_sst::spawn(t, storage)).or_else(|| symp_riptide_airwindows::spawn(t, storage))
}

pub struct Synth {
    pub storage: Box<Storage>,
    pub patch: PatchData,
    scenedata: [Vec<PData>; N_SCENES],
    globaldata: Vec<PData>,
    modlists: ModLists,
    msegs: [[MsegModel; N_LFOS]; N_SCENES],
    formulae: [[Option<Arc<FormulaProgram>>; N_LFOS]; N_SCENES],
    formula_base: [FormulaInputs; N_SCENES],
    wavetables: [[Option<Wavetable>; N_OSCS]; N_SCENES],
    scene_mod: [SceneMod; N_SCENES],
    macros: Macros,
    pool: [Vec<Voice>; N_SCENES],
    used: [[bool; MAX_VOICES]; N_SCENES],
    voices: [Vec<usize>; N_SCENES],
    channel_state: Box<[ChannelState; 16]>,
    channel_pressure: [f32; 16],
    holdbuffer: [Vec<HoldItem>; N_SCENES],
    midi_key_pressed: [[u64; 128]; N_SCENES],
    ordered_midi_key: u64,
    last_key: [i32; N_SCENES],
    last_channel: [i32; N_SCENES],
    poly_aftertouch: Box<[[[f32; 128]; 16]; N_SCENES]>,
    voice_counter: i64,
    fx: [Option<Box<dyn Effect>>; N_FX_SLOTS],
    fx_loaded_type: [i32; N_FX_SLOTS],
    hp: [[BiquadFilter<BLOCK_SIZE>; N_HP_BQ]; N_SCENES],
    halfband: [HalfRate; N_SCENES],
    amp: LipolPsBlocksz,
    amp_mute: LipolPsBlocksz,
    fx_return: [LipolPsBlocksz; N_SEND_SLOTS],
    send: [[LipolPsBlocksz; N_SCENES]; N_SEND_SLOTS],
    sceneout: [[[f32; BLOCK_SIZE_OS]; 2]; N_SCENES],
    /// The last rendered block.
    pub output: [[f32; BLOCK_SIZE]; 2],
    pub vu_peak: [f32; 2],
    pub active_voice_count: usize,
    release_if_latched: [bool; N_SCENES],
    release_anyway: [bool; N_SCENES],
    smoothing: SmoothingMode,
    approaching_all_sound_off: bool,
    masterfade: f32,
    switch_toggled_queued: bool,
    load_fx_needed: bool,
    /// Surge `MonoPedalMode` user setting (0 = hold all notes, 1 = release if others held).
    pub mono_pedal_mode: i32,
}

/// Build the voice-facing view of scene `$sc` from disjoint fields of `$s`.
macro_rules! scene_ctx {
    ($s:expr, $sc:expr) => {
        SceneCtx {
            storage: &$s.storage,
            scene_id: $sc,
            params: &$s.patch.scenes[$sc],
            scenedata: &$s.scenedata[$sc],
            mod_voice: &$s.modlists.voice[$sc],
            scene_mod: &$s.scene_mod[$sc],
            macros: &$s.macros,
            config: &$s.patch.scene_config[$sc],
            stepseq: &$s.patch.stepseq[$sc],
            msegs: &$s.msegs[$sc],
            formulae: &$s.formulae[$sc],
            lfo_extra_amplitude: &$s.patch.lfo_extra_amplitude[$sc],
            osc_extra: &$s.patch.osc_extra[$sc],
            osc_extra_n: &$s.patch.osc_extra_n[$sc],
            wavetables: [$s.wavetables[$sc][0].as_ref(), $s.wavetables[$sc][1].as_ref(), $s.wavetables[$sc][2].as_ref()],
            formula_base: &$s.formula_base[$sc],
            poly_aftertouch: &$s.poly_aftertouch[$sc],
            channel_pressure: &$s.channel_pressure,
            smoothing: $s.smoothing,
        }
    };
}

impl Synth {
    pub fn new(samplerate: f32) -> Self {
        symp_riptide_twist::init_resampler_tables();
        symp_riptide_filters::waveshapers::prepare_tables();
        let storage = Storage::new(samplerate);
        let smoothing = SmoothingMode::Legacy;
        let patch = PatchData::init_default();
        let pool: [Vec<Voice>; N_SCENES] = core::array::from_fn(|_| (0..MAX_VOICES).map(|_| Voice::new(&storage)).collect());
        let scene_mod = core::array::from_fn(|_| SceneMod::new(&storage, smoothing));
        let macros = Macros::new(smoothing, &storage);
        let mut s = Synth {
            scenedata: core::array::from_fn(|_| vec![PData::default(); N_SCENE_PARAMS]),
            globaldata: vec![PData::default(); N_GLOBAL_PARAMS],
            modlists: ModLists::default(),
            msegs: core::array::from_fn(|sc| core::array::from_fn(|l| MsegModel::from_patch(&patch.msegs[sc][l]))),
            formulae: core::array::from_fn(|_| core::array::from_fn(|_| None)),
            formula_base: core::array::from_fn(|_| FormulaInputs::default()),
            wavetables: core::array::from_fn(|_| core::array::from_fn(|_| None)),
            scene_mod,
            macros,
            pool,
            used: [[false; MAX_VOICES]; N_SCENES],
            voices: core::array::from_fn(|_| Vec::with_capacity(MAX_VOICES)),
            channel_state: Box::new([ChannelState::default(); 16]),
            channel_pressure: [0.0; 16],
            holdbuffer: core::array::from_fn(|_| Vec::with_capacity(256)),
            midi_key_pressed: [[0; 128]; N_SCENES],
            ordered_midi_key: 0,
            last_key: [0; N_SCENES],
            last_channel: [0; N_SCENES],
            poly_aftertouch: Box::new([[[0.0; 128]; 16]; N_SCENES]),
            voice_counter: 1,
            fx: core::array::from_fn(|_| None),
            fx_loaded_type: [-1; N_FX_SLOTS],
            hp: core::array::from_fn(|_| core::array::from_fn(|_| BiquadFilter::new())),
            halfband: core::array::from_fn(|_| HalfRate::new(6, true)),
            amp: LipolPsBlocksz::new(),
            amp_mute: LipolPsBlocksz::new(),
            fx_return: core::array::from_fn(|_| LipolPsBlocksz::new()),
            send: core::array::from_fn(|_| core::array::from_fn(|_| LipolPsBlocksz::new())),
            sceneout: [[[0.0; BLOCK_SIZE_OS]; 2]; N_SCENES],
            output: [[0.0; BLOCK_SIZE]; 2],
            vu_peak: [0.0; 2],
            active_voice_count: 0,
            release_if_latched: [false; N_SCENES],
            release_anyway: [false; N_SCENES],
            smoothing,
            approaching_all_sound_off: false,
            masterfade: 1.0,
            switch_toggled_queued: false,
            load_fx_needed: false,
            mono_pedal_mode: 0,
            storage,
            patch,
        };
        s.load_patch(PatchData::init_default());
        s
    }

    // ----------------------------------------------------------------------------------------
    // patch

    /// Install a patch: split its routings, build MSEG caches, compile formulae, spawn FX.
    /// Allocates; call off the audio thread or between blocks.
    pub fn load_patch(&mut self, patch: PatchData) {
        self.stop_sound();
        self.patch = patch;
        // Patch-embedded wavetables (Surge stores the table inside the patch).
        for sc in 0..N_SCENES {
            for o in 0..N_OSCS {
                self.wavetables[sc][o] = match &self.patch.wavetables[sc][o] {
                    Some(symp_riptide_core::patchdata::PatchWavetable::Embedded { header, data, .. }) => {
                        let mut wt = Wavetable::new();
                        if wt.build_wt(data, header, false) { Some(wt) } else { None }
                    }
                    _ => None,
                };
            }
        }
        for sc in 0..N_SCENES {
            for o in 0..N_OSCS {
                statics::osc_refresh_ctrltypes(&mut self.patch.scenes[sc], sc, o);
            }
        }
        for s in 0..N_FX_SLOTS {
            let b = gid::fx(s);
            let t = FxType::from_i32(self.patch.globals[b].val.i);
            let p: &mut [Parameter; N_FX_PARAMS] = (&mut self.patch.globals[b + 1..b + 1 + N_FX_PARAMS]).try_into().unwrap();
            statics::fx_refresh_ctrltypes(t, p);
        }
        self.rebuild_modlists();
        for sc in 0..N_SCENES {
            for l in 0..N_LFOS {
                self.msegs[sc][l] = MsegModel::from_patch(&self.patch.msegs[sc][l]);
                let code = &self.patch.formulae[sc][l].code;
                self.formulae[sc][l] = if code.trim().is_empty() { None } else { FormulaProgram::compile(code).ok() };
            }
            self.scene_mod[sc].modwheel.init(0, self.patch.modwheel[sc]);
        }
        for i in 0..N_CUSTOMCONTROLLERS {
            let cc = &self.patch.custom_controllers[i];
            self.macros.m[i].ctrl.bipolar = cc.bipolar;
            self.macros.m[i].ctrl.init(0, cc.value);
        }
        self.copy_globaldata();
        for sc in 0..N_SCENES {
            self.copy_scenedata(sc);
        }
        self.fx_loaded_type = [-1; N_FX_SLOTS];
        self.load_fx();
    }

    /// Provide the built wavetable for an oscillator (patch wavetables are resolved by the
    /// host / preset layer, which owns the wavetable library).
    pub fn set_wavetable(&mut self, scene: usize, osc: usize, wt: Option<Wavetable>) {
        self.wavetables[scene][osc] = wt;
    }

    /// Split `patch.modroutings` into the voice / scene / global lists (Surge does this while
    /// streaming the patch in).
    pub fn rebuild_modlists(&mut self) {
        let mut ml = ModLists::default();
        for r in &self.patch.modroutings {
            let src = r.source as i32;
            if src <= 0 || src as usize >= ms::COUNT {
                continue;
            }
            if r.dest_scene >= 0 {
                let sc = (r.dest_scene as usize).min(N_SCENES - 1);
                let rt = Routing { src, src_index: r.source_index as usize, src_scene: sc, dst: r.dest_index as usize, depth: r.depth, muted: r.muted };
                if ms::is_scene_level(src) {
                    ml.scene[sc].push(rt);
                } else {
                    ml.voice[sc].push(rt);
                }
            } else {
                let ss = if ms::is_distinct_per_scene(src) { (r.source_scene.max(0) as usize).min(N_SCENES - 1) } else { 0 };
                ml.global.push(Routing { src, src_index: r.source_index as usize, src_scene: ss, dst: r.dest_index as usize, depth: r.depth, muted: r.muted });
            }
        }
        self.modlists = ml;
    }

    fn copy_scenedata(&mut self, sc: usize) {
        for (d, p) in self.scenedata[sc].iter_mut().zip(self.patch.scenes[sc].iter()) {
            *d = p.val;
        }
    }

    fn copy_globaldata(&mut self) {
        for (d, p) in self.globaldata.iter_mut().zip(self.patch.globals.iter()) {
            *d = p.val;
        }
    }

    #[inline]
    fn g(&self, id: usize) -> &Parameter {
        &self.patch.globals[id]
    }
    #[inline]
    fn sp(&self, sc: usize, id: usize) -> &Parameter {
        &self.patch.scenes[sc][id]
    }

    /// Set a scene parameter's value; switches and types take effect at the next block.
    pub fn set_scene_param(&mut self, sc: usize, id: usize, v: PData) {
        self.patch.scenes[sc][id].val = v;
        self.switch_toggled_queued = true;
    }

    /// Change an oscillator's type the way the faceplate does: new control types and the new
    /// type's default values (Surge `switch_osc` type change).
    pub fn set_osc_type(&mut self, sc: usize, o: usize, t: OscType) {
        let b = sid::osc(o);
        self.patch.scenes[sc][b + sid::OSC_TYPE].val.i = t as i32;
        let slice = &mut self.patch.scenes[sc][b..b + 12];
        statics::osc_init_ctrltypes(t, slice, sc, o);
        statics::osc_init_default_values(t, slice);
        self.switch_toggled_queued = true;
    }

    /// Change an effect slot's type with its control types and defaults (Surge `loadFx` on a
    /// type change).
    pub fn set_fx_type(&mut self, slot: usize, t: FxType) {
        let b = gid::fx(slot);
        self.patch.globals[b].val.i = t as i32;
        let p: &mut [Parameter; N_FX_PARAMS] = (&mut self.patch.globals[b + 1..b + 1 + N_FX_PARAMS]).try_into().unwrap();
        statics::fx_init_ctrltypes(t, p);
        statics::fx_init_default_values(t, p);
        self.load_fx_needed = true;
    }

    /// Set a global parameter's value (FX type changes respawn the slot at the next block).
    pub fn set_global_param(&mut self, id: usize, v: PData) {
        self.patch.globals[id].val = v;
        if id >= gid::fx(0) && (id - gid::fx(0)) % 13 == 0 {
            self.load_fx_needed = true;
        }
    }

    pub fn set_tempo(&mut self, bpm: f64) {
        self.storage.set_tempo(bpm);
    }

    pub fn set_samplerate(&mut self, sr: f32) {
        self.storage.set_samplerate(sr);
        for sc in 0..N_SCENES {
            self.scene_mod[sc].set_samplerate(&self.storage);
            for v in self.pool[sc].iter_mut() {
                v.sample_rate_reset(&self.storage);
            }
        }
        for m in self.macros.m.iter_mut() {
            m.set_samplerate(self.storage.samplerate, self.storage.samplerate_inv);
        }
        self.fx_loaded_type = [-1; N_FX_SLOTS];
        self.load_fx();
    }

    // ----------------------------------------------------------------------------------------
    // FX

    fn fx_ctx<'a>(storage: &'a Storage, globals: &'a [Parameter], globaldata: &'a [PData], slot: usize) -> FxCtx<'a> {
        let b = gid::fx(slot) + 1;
        FxCtx {
            storage,
            fx: FxParams { params: globals[b..b + N_FX_PARAMS].try_into().unwrap(), values: globaldata[b..b + N_FX_PARAMS].try_into().unwrap() },
        }
    }

    /// Surge `loadFx(false, false)`: respawn slots whose type changed.
    fn load_fx(&mut self) {
        self.load_fx_needed = false;
        for s in 0..N_FX_SLOTS {
            let t = self.patch.globals[gid::fx(s)].val.i;
            if t != self.fx_loaded_type[s] {
                self.fx_loaded_type[s] = t;
                self.fx[s] = spawn_effect(FxType::from_i32(t), &self.storage);
                if let Some(fx) = self.fx[s].as_mut() {
                    let ctx = Self::fx_ctx(&self.storage, &self.patch.globals, &self.globaldata, s);
                    fx.init(&ctx);
                }
            }
        }
    }

    // ----------------------------------------------------------------------------------------
    // voices

    fn get_unused_voice(&mut self, scene: usize) -> Option<usize> {
        let i = self.used[scene].iter().position(|u| !u)?;
        self.used[scene][i] = true;
        Some(i)
    }

    fn free_voice(&mut self, scene: usize, idx: usize) {
        self.used[scene][idx] = false;
    }

    fn non_ultrarelease_voices(&self, s: usize) -> usize {
        self.voices[s].iter().filter(|&&i| !self.pool[s][i].state.uberrelease).count()
    }

    fn non_released_voices(&self, s: usize) -> usize {
        self.voices[s].iter().filter(|&&i| self.pool[s][i].state.gate).count()
    }

    fn softkill_voice(&mut self, s: usize) {
        let (mut max_age, mut max_age_release) = (-1, -1);
        let (mut max_playing, mut max_released) = (0, 0);
        for &i in &self.voices[s] {
            let v = &self.pool[s][i];
            if v.state.gate {
                if v.age > max_age {
                    max_age = v.age;
                    max_playing = i;
                }
            } else if !v.state.uberrelease && v.age_release > max_age_release {
                max_age_release = v.age_release;
                max_released = i;
            }
        }
        if max_age_release >= 0 {
            self.pool[s][max_released].uber_release();
        } else if max_age >= 0 {
            self.pool[s][max_playing].uber_release();
        }
    }

    fn enforce_polyphony_limit(&mut self, s: usize, margin: i32) {
        let padded = (self.g(gid::POLYLIMIT).val.i + margin).min(MAX_VOICES as i32 - 1).max(0) as usize;
        if self.voices[s].len() > padded {
            let mut excess = self.voices[s].len() as i32 - padded as i32;
            let mut k = 0;
            while k < self.voices[s].len() {
                if excess < 1 {
                    break;
                }
                let i = self.voices[s][k];
                if self.pool[s][i].state.uberrelease {
                    excess -= 1;
                    self.free_voice(s, i);
                    self.voices[s].remove(k);
                } else {
                    k += 1;
                }
            }
        }
    }

    fn calculate_channel_mask(&self, channel: i32, key: i32) -> i32 {
        let sm = self.g(gid::SCENEMODE).val.i;
        let use_ch23 = true;
        let mut mask = channel;
        if ((channel == 0 || channel > 2) && use_ch23) || sm == SM_CHSPLIT {
            mask = match sm {
                SM_SINGLE => {
                    if self.g(gid::SCENE_ACTIVE).val.i == 1 {
                        2
                    } else {
                        1
                    }
                }
                SM_DUAL => 3,
                SM_SPLIT => {
                    if key < self.g(gid::SPLITKEY).val.i {
                        1
                    } else {
                        2
                    }
                }
                SM_CHSPLIT => {
                    if channel < self.g(gid::SPLITKEY).val.i / 8 + 1 {
                        1
                    } else {
                        2
                    }
                }
                _ => mask,
            };
        } else if sm == SM_SINGLE {
            mask = if self.g(gid::SCENE_ACTIVE).val.i == 1 { 2 } else { 1 };
        }
        mask
    }

    /// Surge `playNote`. `force_scene` is -1 for normal routing.
    pub fn play_note(&mut self, channel: i32, key: i32, velocity: i32, detune: i32, host_noteid: i32, force_scene: i32) {
        let channel = channel & 15;
        let key = key & 127;
        let mut mask = self.calculate_channel_mask(channel, key);
        if force_scene == 0 {
            mask = 1;
        }
        if force_scene == 1 {
            mask = 2;
        }
        for sc in 0..N_SCENES {
            if mask & (1 << sc) != 0 {
                self.ordered_midi_key += 1;
                self.midi_key_pressed[sc][key as usize] = self.ordered_midi_key;
                self.play_voice(sc, channel, key, velocity, detune, host_noteid, -1, -1);
            }
        }
        let ks = &mut self.channel_state[channel as usize].keys[key as usize];
        ks.keystate = velocity;
        ks.key_is_down = true;
        ks.lastdetune = detune;
        ks.last_note_id = host_noteid;

        let held = self.is_sustain_pedal_down(channel) || self.channel_state[channel as usize].keys[key as usize].sostenuto_captured;
        if held {
            for sc in 0..N_SCENES {
                for h in self.holdbuffer[sc].iter_mut() {
                    if h.channel == channel && h.key == key {
                        h.channel = -1;
                        h.key = -1;
                        h.original_channel = channel;
                        h.original_key = key;
                    }
                }
            }
        }
    }

    fn start_voice(&mut self, scene: usize, idx: usize, key: i32, velocity: i32, channel: i32, detune: i32, host_noteid: i32, hk: i16, hc: i16, aeg: f32, feg: f32) {
        let order = self.voice_counter;
        self.voice_counter += 1;
        self.channel_state[channel as usize].keys[key as usize].voice_order = order;
        let start = VoiceStart {
            key,
            velocity,
            channel,
            detune: detune as f32 / 100.0,
            voice_order: order,
            host_note_id: host_noteid,
            host_key: hk,
            host_channel: hc,
            aeg_start: aeg,
            feg_start: feg,
            last_key: self.last_key[scene],
            last_channel: self.last_channel[scene],
        };
        let ctx = scene_ctx!(self, scene);
        self.pool[scene][idx].start(&ctx, &start);
        self.last_key[scene] = key;
        self.last_channel[scene] = channel;
    }

    /// Surge `reclaimVoiceFor`.
    #[allow(clippy::too_many_arguments)]
    fn reclaim_voice_for(&mut self, scene: usize, idx: usize, key: i32, channel: i32, velocity: i32, host_noteid: i32, hc: i16, hk: i16, reset_to_zero: bool) {
        let (mut aeg, mut feg) = (0.0, 0.0);
        if !reset_to_zero {
            let v = &self.pool[scene][idx];
            aeg = v.amp_eg_output();
            feg = v.filter_eg_output();
        }
        let prior_key = self.pool[scene][idx].originating_host_key as i32;
        let prior_voice_channel = self.pool[scene][idx].state.channel;
        {
            let v = &mut self.pool[scene][idx];
            v.state.gate = true;
            v.state.key = key;
            v.state.uberrelease = false;
            v.state.channel = channel;
            v.host_note_id = host_noteid;
            v.originating_host_channel = hc;
            v.originating_host_key = hk;
        }
        self.channel_state[channel as usize].keys[key as usize].voice_order = self.voice_counter;
        self.voice_counter += 1;
        self.last_key[scene] = key;
        self.last_channel[scene] = channel;
        let ctx = scene_ctx!(self, scene);
        let v = &mut self.pool[scene][idx];
        v.reset_velocity(velocity);
        v.restart_aeg_feg_attack(&ctx, aeg, feg);
        v.retrigger_lfo_envelopes(&ctx);
        v.retrigger_osc(&ctx, reset_to_zero);
        v.reset_portamento_from(&ctx, prior_key, prior_voice_channel);
    }

    /// Surge `playVoice`.
    #[allow(clippy::too_many_arguments)]
    fn play_voice(&mut self, scene: usize, channel: i32, key: i32, velocity: i32, detune: i32, host_noteid: i32, okey: i16, ochan: i16) {
        let hk = if okey >= 0 { okey } else { key as i16 };
        let hc = if ochan >= 0 { ochan } else { channel as i16 };

        let sounding = self.non_released_voices(scene) > 0;
        for l in 0..N_LFOS_SCENE {
            let li = N_LFOS_VOICE + l;
            let trig = self.sp(scene, sid::lfo(li) + sid::LFO_TRIGMODE);
            if sounding && trig.deform_type != 1 {
                continue;
            }
            self.fill_formula_base(scene);
            let env = LfoEnv {
                storage: &self.storage,
                params: &self.patch.scenes[scene],
                lc: &self.scenedata[scene],
                ss: &self.patch.stepseq[scene][li],
                ms: &self.msegs[scene][li],
                formula: self.formulae[scene][li].as_ref(),
                formula_inputs: Some(&self.formula_base[scene]),
                extra_amplitude_scaled: self.patch.lfo_extra_amplitude[scene][li] == 1,
            };
            self.scene_mod[scene].slfo[l].attack(&env);
        }
        {
            let sm = &mut self.scene_mod[scene];
            sm.random_bipolar.attack();
            sm.random_unipolar.attack();
            sm.alternate_bipolar.attack();
            sm.alternate_unipolar.attack();
        }

        let excess = (self.non_ultrarelease_voices(scene) as i32 - self.g(gid::POLYLIMIT).val.i + 1).max(0);
        for _ in 0..excess {
            self.softkill_voice(scene);
        }
        self.enforce_polyphony_limit(scene, 3);

        let (mut lowkey, mut hikey) = (0, 127);
        if self.g(gid::SCENEMODE).val.i == SM_SPLIT {
            if scene == 0 {
                hikey = self.g(gid::SPLITKEY).val.i - 1;
            } else {
                lowkey = self.g(gid::SPLITKEY).val.i;
            }
        }

        let mode = self.sp(scene, sid::POLYMODE).val.i;
        let cfg = self.patch.scene_config[scene];
        match mode {
            PM_POLY => {
                let mut reused = false;
                if cfg.poly_voice_repeated_key != 0 {
                    let list = self.voices[scene].clone();
                    for i in list {
                        if self.pool[scene][i].state.key == key {
                            self.reclaim_voice_for(scene, i, key, channel, velocity, host_noteid, hc, hk, false);
                            reused = true;
                        }
                    }
                }
                if !reused {
                    if let Some(i) = self.get_unused_voice(scene) {
                        self.voices[scene].push(i);
                        self.start_voice(scene, i, key, velocity, channel, detune, host_noteid, hk, hc, 0.0, 0.0);
                    }
                }
            }
            PM_MONO | PM_MONO_FP | PM_LATCH => {
                let primode = cfg.mono_voice_priority;
                let mut create = true;
                if primode == ALWAYS_HIGHEST || primode == ALWAYS_LOWEST {
                    for k in lowkey..hikey {
                        if self.channel_state[channel as usize].keys[k as usize].keystate != 0 {
                            if primode == ALWAYS_HIGHEST && k > key {
                                create = false;
                            }
                            if primode == ALWAYS_LOWEST && k < key {
                                create = false;
                            }
                        }
                    }
                }
                if create {
                    let mut glide = false;
                    let mut steal: Option<usize> = None;
                    let mut was_gated = false;
                    let list = self.voices[scene].clone();
                    for i in list {
                        let v = &mut self.pool[scene][i];
                        if v.state.scene_id == scene {
                            if v.state.gate {
                                glide = true;
                                steal = Some(i);
                                was_gated = true;
                            } else if steal.is_none() {
                                steal = Some(i);
                                was_gated = false;
                            }
                            v.uber_release();
                        }
                    }
                    if let Some(i) = steal {
                        self.reclaim_voice_for(scene, i, key, channel, velocity, host_noteid, hc, hk, cfg.mono_voice_envelope != RESTART_FROM_LATEST);
                        if mode == PM_MONO_FP && !was_gated {
                            let ctx = scene_ctx!(self, scene);
                            self.pool[scene][i].reset_portamento_from(&ctx, key, channel);
                        }
                    } else if let Some(i) = self.get_unused_voice(scene) {
                        self.voices[scene].push(i);
                        if mode == PM_MONO_FP && !glide {
                            self.last_key[scene] = key;
                            self.last_channel[scene] = channel;
                        }
                        self.start_voice(scene, i, key, velocity, channel, detune, host_noteid, hk, hc, 0.0, 0.0);
                    }
                } else {
                    self.channel_state[channel as usize].keys[key as usize].voice_order = self.voice_counter;
                    self.voice_counter += 1;
                }
            }
            PM_MONO_ST | PM_MONO_ST_FP => {
                let primode = cfg.mono_voice_priority;
                let mut create = true;
                if primode == ALWAYS_HIGHEST || primode == ALWAYS_LOWEST {
                    for k in lowkey..hikey {
                        if self.channel_state[channel as usize].keys[k as usize].keystate != 0 {
                            if primode == ALWAYS_HIGHEST && k > key {
                                create = false;
                            }
                            if primode == ALWAYS_LOWEST && k < key {
                                create = false;
                            }
                        }
                    }
                }
                if create {
                    let mut found = false;
                    let mut recycle: Option<usize> = None;
                    let list = self.voices[scene].clone();
                    for i in list {
                        let (sid_, gate, uber) = {
                            let v = &self.pool[scene][i];
                            (v.state.scene_id, v.state.gate, v.state.uberrelease)
                        };
                        if sid_ == scene && gate {
                            let ctx = scene_ctx!(self, scene);
                            let (lk, lc) = self.pool[scene][i].legato(&ctx, key, velocity, detune as f32 / 100.0);
                            self.last_key[scene] = lk;
                            self.last_channel[scene] = lc;
                            found = true;
                            break;
                        } else if sid_ == scene && !uber {
                            recycle = Some(i);
                        }
                    }
                    if let (Some(i), false) = (recycle, found) {
                        self.reclaim_voice_for(scene, i, key, channel, velocity, host_noteid, hc, hk, cfg.mono_voice_envelope != RESTART_FROM_LATEST);
                    } else if !found {
                        if let Some(i) = self.get_unused_voice(scene) {
                            self.voices[scene].push(i);
                            self.start_voice(scene, i, key, velocity, channel, detune, host_noteid, hk, hc, 0.0, 0.0);
                        }
                    } else {
                        self.channel_state[channel as usize].keys[key as usize].voice_order = self.voice_counter;
                        self.voice_counter += 1;
                    }
                } else {
                    self.channel_state[channel as usize].keys[key as usize].voice_order = self.voice_counter;
                    self.voice_counter += 1;
                }
            }
            _ => {}
        }
        self.update_high_low_keys(scene);
    }

    /// Surge `releaseScene`.
    pub fn release_scene(&mut self, s: usize) {
        let list = core::mem::take(&mut self.voices[s]);
        for i in list {
            self.free_voice(s, i);
        }
        for h in self.hp[s].iter_mut() {
            h.suspend();
        }
        self.halfband[s].reset();
    }

    /// Surge `chokeNote`.
    pub fn choke_note(&mut self, channel: i32, key: i32, velocity: i32, host_noteid: i32) {
        self.release_note(channel, key, velocity, host_noteid);
        for sc in 0..N_SCENES {
            for &i in &self.voices[sc] {
                let v = &mut self.pool[sc][i];
                let m = (channel == -1 || v.state.channel == channel) && (key == -1 || v.state.key == key) && (host_noteid == -1 || v.host_note_id == host_noteid);
                if m {
                    v.uber_release();
                }
            }
        }
    }

    /// Surge `releaseNote`.
    pub fn release_note(&mut self, channel: i32, key: i32, velocity: i32, host_noteid: i32) {
        let channel = channel & 15;
        let key = key & 127;
        self.channel_state[channel as usize].keys[key as usize].key_is_down = false;
        for sc in 0..N_SCENES {
            for &i in &self.voices[sc] {
                let v = &mut self.pool[sc][i];
                if v.state.key == key && v.state.channel == channel && (host_noteid < 0 || v.host_note_id == host_noteid) {
                    v.state.releasevelocity = velocity;
                }
            }
        }
        match self.g(gid::SCENEMODE).val.i {
            SM_SINGLE => {
                let sc = self.g(gid::SCENE_ACTIVE).val.i.clamp(0, 1) as usize;
                self.midi_key_pressed[sc][key as usize] = 0;
            }
            SM_DUAL => {
                for i in 0..N_SCENES {
                    self.midi_key_pressed[i][key as usize] = 0;
                }
            }
            SM_SPLIT => {
                let sk = self.g(gid::SPLITKEY).val.i;
                self.midi_key_pressed[if key < sk { 0 } else { 1 }][key as usize] = 0;
            }
            SM_CHSPLIT => {
                let sch = self.g(gid::SPLITKEY).val.i / 8 + 1;
                self.midi_key_pressed[if channel < sch { 0 } else { 1 }][key as usize] = 0;
            }
            _ => {}
        }
        let held_sus = self.is_sustain_pedal_down(channel);
        let held_sost = self.channel_state[channel as usize].keys[key as usize].sostenuto_captured;
        for sc in 0..N_SCENES {
            let pm = self.sp(sc, sid::POLYMODE).val.i;
            let sost_holds = held_sost && pm != PM_LATCH;
            let mut no_hold = !held_sus && !sost_holds;
            if !no_hold && !sost_holds && self.mono_pedal_mode == 1 && (pm == PM_MONO || pm == PM_MONO_FP || pm == PM_MONO_ST || pm == PM_MONO_ST_FP) {
                for k in (0..128).rev() {
                    if k != key && self.channel_state[channel as usize].keys[k as usize].key_is_down {
                        no_hold = true;
                    }
                }
            }
            if no_hold {
                self.release_note_post_hold_check(sc, channel, key, velocity, host_noteid);
            } else {
                self.holdbuffer[sc].push(HoldItem { channel, key, original_channel: channel, original_key: key, host_noteid });
            }
        }
    }

    fn pick_key(&self, channel: i32, lowkey: i32, hikey: i32, priority: i32, exclude: Option<i32>, stop_early: bool) -> i32 {
        let (mut highest, mut lowest, mut latest) = (-1, 128, -1);
        let mut lt: i64 = 0;
        let mut k = hikey;
        while k >= lowkey {
            let ks = &self.channel_state[channel as usize].keys[k as usize];
            if exclude != Some(k) && ks.keystate != 0 {
                if k >= highest {
                    highest = k;
                }
                if k <= lowest {
                    lowest = k;
                }
                if ks.voice_order >= lt {
                    latest = k;
                    lt = ks.voice_order;
                }
            }
            let _ = stop_early;
            k -= 1;
        }
        match priority {
            ALWAYS_HIGHEST | NOTE_ON_LATEST_RETRIGGER_HIGHEST => {
                if highest >= 0 {
                    highest
                } else {
                    -1
                }
            }
            ALWAYS_LATEST => {
                if latest >= 0 {
                    latest
                } else {
                    -1
                }
            }
            ALWAYS_LOWEST => {
                if lowest <= 127 {
                    lowest
                } else {
                    -1
                }
            }
            _ => -1,
        }
    }

    /// Surge `releaseNotePostHoldCheck` (non-MPE, no channel-to-octave branches).
    fn release_note_post_hold_check(&mut self, scene: usize, channel: i32, key: i32, velocity: i32, host_noteid: i32) {
        self.channel_state[channel as usize].keys[key as usize].keystate = 0;
        for _s in 0..N_SCENES {
            let mut do_switch = false;
            let mut n = 0;
            while n < self.voices[scene].len() {
                let i = self.voices[scene][n];
                n += 1;
                let vscene = self.pool[scene][i].state.scene_id;
                let (mut lowkey, mut hikey) = (0, 127);
                if self.g(gid::SCENEMODE).val.i == SM_SPLIT {
                    if vscene == 0 {
                        hikey = self.g(gid::SPLITKEY).val.i - 1;
                    } else {
                        lowkey = self.g(gid::SPLITKEY).val.i;
                    }
                }
                let polymode = self.sp(vscene, sid::POLYMODE).val.i;
                let priority = self.patch.scene_config[vscene].mono_voice_priority;
                let (vkey, vchan, vgate, vnid) = {
                    let v = &self.pool[scene][i];
                    (v.state.key, v.state.channel, v.state.gate, v.host_note_id)
                };
                match polymode {
                    PM_POLY => {
                        if vkey == key && vchan == channel && vgate && (host_noteid < 0 || vnid == host_noteid) {
                            let ctx = scene_ctx!(self, scene);
                            self.pool[scene][i].release(&ctx);
                        }
                    }
                    PM_MONO | PM_MONO_FP | PM_LATCH => {
                        if vkey == key && vchan == channel {
                            let (mut act_key, act_chan) = (60, channel);
                            // Upstream's search loop stops once do_switch is set by an earlier voice.
                            if !do_switch {
                                let k = self.pick_key(channel, lowkey, hikey, priority, None, true);
                                if k >= 0 {
                                    do_switch = true;
                                    act_key = k;
                                }
                            } else {
                                let k = -1;
                                let _ = k;
                            }
                            if !do_switch {
                                if polymode != PM_LATCH {
                                    let ctx = scene_ctx!(self, scene);
                                    self.pool[scene][i].release(&ctx);
                                }
                            } else {
                                let prior_vel = ((self.pool[scene][i].velocity_output() * 128.0) as i32).clamp(0, 127);
                                self.pool[scene][i].uber_release();
                                if self.non_ultrarelease_voices(scene) == 0 {
                                    self.pool[scene][i].state.gate = polymode == PM_MONO_FP;
                                    let (nid, okey, ochan) = {
                                        let v = &self.pool[scene][i];
                                        (v.host_note_id, v.originating_host_key, v.originating_host_channel)
                                    };
                                    let det = self.channel_state[act_chan as usize].keys[act_key as usize].lastdetune;
                                    self.play_voice(scene, act_chan, act_key, prior_vel, det, nid, okey, ochan);
                                    if self.pool[scene][i].state.uberrelease {
                                        self.pool[scene][i].state.gate = false;
                                    }
                                }
                            }
                        }
                    }
                    PM_MONO_ST | PM_MONO_ST_FP => {
                        if vkey == key && vchan == channel {
                            let mut do_release = true;
                            let k = self.pick_key(channel, lowkey, hikey, priority, Some(key), false);
                            if k >= 0 {
                                let det = self.channel_state[channel as usize].keys[k as usize].lastdetune;
                                let ctx = scene_ctx!(self, scene);
                                let (lk, lc) = self.pool[scene][i].legato(&ctx, k, velocity, det as f32 / 100.0);
                                self.last_key[scene] = lk;
                                self.last_channel[scene] = lc;
                                do_release = false;
                            }
                            if do_release {
                                let ctx = scene_ctx!(self, scene);
                                self.pool[scene][i].release(&ctx);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self.update_high_low_keys(scene);
        if self.non_released_voices(scene) == 0 {
            for l in 0..N_LFOS_SCENE {
                let params = &self.patch.scenes[scene];
                self.scene_mod[scene].slfo[l].release(params);
            }
        }
    }

    /// Surge `updateHighLowKeys`.
    fn update_high_low_keys(&mut self, scene: usize) {
        let kt_root = self.sp(scene, sid::KEYTRACK_ROOT).val.i as f32;
        let twelfth = 1.0 / 12.0;
        let (mut highest, mut lowest, mut latest) = (-1i32, 129i32, -1i32);
        let mut latest_c = 0u64;
        for k in 0..128 {
            let v = self.midi_key_pressed[scene][k];
            if v > 0 {
                highest = highest.max(k as i32);
                lowest = lowest.min(k as i32);
            }
            if v > latest_c {
                latest_c = v;
                latest = k as i32;
            }
        }
        let sm = &mut self.scene_mod[scene];
        if lowest < 129 {
            sm.lowest_key.init(0, (lowest as f32 - kt_root) * twelfth);
        }
        if highest >= 0 {
            sm.highest_key.init(0, (highest as f32 - kt_root) * twelfth);
        }
        if latest >= 0 {
            sm.latest_key.init(0, (latest as f32 - kt_root) * twelfth);
        }
    }

    // ----------------------------------------------------------------------------------------
    // controllers

    pub fn pitch_bend(&mut self, channel: i32, value: i32) {
        self.channel_state[(channel & 15) as usize].pitch_bend = value;
        let pb = value as f32 / 8192.0;
        for sc in 0..N_SCENES {
            self.scene_mod[sc].pitchbend.set_target(0, pb);
        }
    }

    pub fn channel_aftertouch(&mut self, channel: i32, value: i32) {
        let f = value as f32 / 127.0;
        self.channel_pressure[(channel & 15) as usize] = f;
        self.channel_state[(channel & 15) as usize].pressure = f;
        for sc in 0..N_SCENES {
            self.scene_mod[sc].aftertouch.set_target(0, f);
        }
    }

    pub fn poly_aftertouch(&mut self, channel: i32, key: i32, value: i32) {
        let f = value as f32 / 127.0;
        for sc in 0..N_SCENES {
            self.poly_aftertouch[sc][(channel & 15) as usize][(key & 127) as usize] = f;
        }
    }

    /// Macro `i` target, 0..1 (Surge `setMacroParameter01`).
    pub fn set_macro01(&mut self, i: usize, v: f32) {
        if i < N_CUSTOMCONTROLLERS {
            self.macros.m[i].ctrl.set_target01(0, v, true);
        }
    }

    pub fn macro01(&self, i: usize) -> f32 {
        self.macros.m.get(i).map(|m| m.get_output01()).unwrap_or(0.0)
    }

    /// Surge `channelController` (MIDI learn and per-parameter CC mapping are not ported).
    pub fn channel_controller(&mut self, channel: i32, cc: i32, value: i32) {
        let channel = channel & 15;
        let f = value as f32 / 127.0;
        match cc {
            1 => {
                for sc in 0..N_SCENES {
                    self.scene_mod[sc].modwheel.set_target(0, f);
                }
            }
            2 => {
                for sc in 0..N_SCENES {
                    self.scene_mod[sc].breath.set_target(0, f);
                }
            }
            11 => {
                for sc in 0..N_SCENES {
                    self.scene_mod[sc].expression.set_target(0, f);
                }
            }
            64 => {
                for sc in 0..N_SCENES {
                    self.scene_mod[sc].sustain.set_target(0, f);
                }
                self.channel_state[channel as usize].hold = value > 63;
                self.purge_holdbuffer_by_scenemode(channel);
            }
            66 => {
                self.set_sostenuto_pedal(channel, value > 63);
                self.purge_holdbuffer_by_scenemode(channel);
            }
            120 => self.all_sound_off(),
            123 => self.all_notes_off(),
            _ => {}
        }
    }

    pub fn all_sound_off(&mut self) {
        self.approaching_all_sound_off = true;
        self.masterfade = 1.0;
    }

    /// Surge `allNotesOff`.
    pub fn all_notes_off(&mut self) {
        let mut held = [false; 128];
        for sc in 0..N_SCENES {
            for k in 0..128 {
                if self.midi_key_pressed[sc][k] != 0 {
                    held[k] = true;
                }
            }
        }
        for (n, h) in held.iter().enumerate() {
            if !h {
                continue;
            }
            for ch in 0..16 {
                if self.channel_state[ch].keys[n].keystate > 0 {
                    self.release_note(ch as i32, n as i32, 0, -1);
                }
            }
        }
        let mut gated = Vec::new();
        for sc in 0..N_SCENES {
            for &i in &self.voices[sc] {
                let v = &self.pool[sc][i];
                if v.state.gate {
                    gated.push((v.state.channel, v.state.key, v.host_note_id));
                }
            }
        }
        for (ch, n, id) in gated {
            self.release_note(ch, n, 0, id);
        }
    }

    fn is_sustain_pedal_down(&self, channel: i32) -> bool {
        self.channel_state[(channel & 15) as usize].hold
    }

    fn set_sostenuto_pedal(&mut self, channel: i32, down: bool) {
        let cs = &mut self.channel_state[(channel & 15) as usize];
        cs.sostenuto = down;
        for k in cs.keys.iter_mut() {
            k.sostenuto_captured = down && k.key_is_down;
        }
    }

    fn purge_holdbuffer_by_scenemode(&mut self, channel: i32) {
        match self.g(gid::SCENEMODE).val.i {
            SM_CHSPLIT => {
                if channel < self.g(gid::SPLITKEY).val.i / 8 + 1 {
                    self.purge_holdbuffer(0);
                } else {
                    self.purge_holdbuffer(1);
                }
            }
            _ => {
                self.purge_holdbuffer(0);
                self.purge_holdbuffer(1);
            }
        }
    }

    fn purge_holdbuffer(&mut self, scene: usize) {
        let items = core::mem::take(&mut self.holdbuffer[scene]);
        let mut retain = Vec::with_capacity(items.len());
        let polymode = self.sp(scene, sid::POLYMODE).val.i;
        for hp in items {
            if hp.channel < 0 || hp.key < 0 {
                if polymode == PM_POLY {
                    self.purge_duplicate_held_voices_in_poly_mode(scene, hp.original_channel, hp.original_key);
                }
            } else {
                let cs = &self.channel_state;
                let still = cs[0].hold || cs[hp.channel as usize].hold || (polymode != PM_LATCH && cs[hp.channel as usize].keys[hp.key as usize].sostenuto_captured);
                if !still {
                    self.release_note_post_hold_check(scene, hp.channel, hp.key, 127, hp.host_noteid);
                } else {
                    retain.push(hp);
                }
            }
        }
        // Items pushed while purging (none upstream) would be lost; keep both.
        retain.append(&mut self.holdbuffer[scene]);
        self.holdbuffer[scene] = retain;
    }

    fn purge_duplicate_held_voices_in_poly_mode(&mut self, scene: usize, channel: i32, key: i32) {
        let mut cands: Vec<usize> = self.voices[scene].iter().copied().filter(|&i| {
            let v = &self.pool[scene][i];
            v.state.key == key && v.state.channel == channel && v.state.gate
        }).collect();
        if cands.len() > 1 {
            cands.sort_by(|&a, &b| self.pool[scene][b].state.voice_order_at_create.cmp(&self.pool[scene][a].state.voice_order_at_create));
            for &i in &cands[1..] {
                let ctx = scene_ctx!(self, scene);
                self.pool[scene][i].release(&ctx);
            }
        }
    }

    /// Surge `stopSound`.
    pub fn stop_sound(&mut self) {
        for cs in self.channel_state.iter_mut() {
            cs.hold = false;
            cs.sostenuto = false;
            for k in cs.keys.iter_mut() {
                k.keystate = 0;
                k.lastdetune = 0;
                k.last_note_id = -1;
                k.key_is_down = false;
                k.sostenuto_captured = false;
            }
        }
        for s in 0..N_SCENES {
            let list = core::mem::take(&mut self.voices[s]);
            for i in list {
                self.free_voice(s, i);
            }
            self.holdbuffer[s].clear();
            self.halfband[s].reset();
            for h in self.hp[s].iter_mut() {
                h.suspend();
            }
        }
        for f in self.fx.iter_mut().flatten() {
            f.suspend();
        }
    }

    // ----------------------------------------------------------------------------------------
    // control rate

    fn fill_formula_base(&mut self, sc: usize) {
        let any = (0..N_LFOS).any(|l| self.patch.scenes[sc][sid::lfo(l) + sid::LFO_SHAPE].val.i == LT_FORMULA);
        if !any {
            return;
        }
        let sm = &self.scene_mod[sc];
        let p = &self.patch.scenes[sc];
        let fi = &mut self.formula_base[sc];
        for i in 0..N_CUSTOMCONTROLLERS {
            fi.macrovalues[i] = self.macros.m[i].get_output();
        }
        fi.pitchbend = sm.pitchbend.get_output(0);
        fi.pbrange_up = p[sid::PBRANGE_UP].val.i as f32 * if p[sid::PBRANGE_UP].extend_range { 0.01 } else { 1.0 };
        fi.pbrange_dn = p[sid::PBRANGE_DN].val.i as f32 * if p[sid::PBRANGE_DN].extend_range { 0.01 } else { 1.0 };
        fi.mpeenabled = false;
        fi.aftertouch = sm.aftertouch.get_output(0);
        fi.modwheel = sm.modwheel.get_output(0);
        fi.breath = sm.breath.get_output(0);
        fi.expression = sm.expression.get_output(0);
        fi.sustain = sm.sustain.get_output(0);
        fi.lowest_key = sm.lowest_key.get_output(0);
        fi.highest_key = sm.highest_key.get_output(0);
        fi.latest_key = sm.latest_key.get_output(0);
        let g = &self.patch.globals;
        fi.polylimit = g[gid::POLYLIMIT].val.i;
        fi.scenemode = g[gid::SCENEMODE].val.i;
        fi.polymode = p[sid::POLYMODE].val.i;
        fi.splitpoint = g[gid::SPLITKEY].val.i;
        if fi.scenemode == SM_CHSPLIT {
            fi.splitpoint = fi.splitpoint / 8 + 1;
        }
        fi.tempo = self.storage.tempo as f32;
        fi.songpos = self.storage.songpos;
        fi.is_playing = self.storage.is_playing;
        fi.is_voice = false;
    }

    /// Surge `prepareModsourceDoProcess`.
    fn prepare_modsource_doprocess(&mut self, mask: u32) {
        for scene in 0..N_SCENES {
            if (1 << scene) & mask == 0 {
                continue;
            }
            let p = &self.patch.scenes[scene];
            let any_formula = (0..N_LFOS).any(|l| p[sid::lfo(l) + sid::LFO_SHAPE].val.i == LT_FORMULA);
            let dp = &mut self.scene_mod[scene].doprocess;
            for i in 0..ms::COUNT as i32 {
                let mut set_to = false;
                if (ms::LFO1..=ms::LFO6).contains(&i) {
                    let l = (i - ms::LFO1) as usize;
                    if p[sid::lfo(l) + sid::LFO_SHAPE].val.i == LT_STEPSEQ {
                        set_to = self.patch.stepseq[scene][l].trigmask != 0;
                    }
                }
                dp[i as usize] = set_to;
                if matches!(i, ms::PITCHBEND | ms::AFTERTOUCH | ms::MODWHEEL | ms::BREATH | ms::EXPRESSION | ms::SUSTAIN | ms::LOWEST_KEY | ms::HIGHEST_KEY | ms::LATEST_KEY) {
                    dp[i as usize] |= any_formula;
                }
            }
            for r in self.modlists.global.iter().chain(self.modlists.scene[scene].iter()).chain(self.modlists.voice[scene].iter()) {
                dp[r.src as usize] = true;
            }
        }
    }

    /// Surge `processControl`.
    fn process_control(&mut self) {
        let sm = self.g(gid::SCENEMODE).val.i;
        let active = self.g(gid::SCENE_ACTIVE).val.i;
        let both = sm == SM_SPLIT || sm == SM_DUAL || sm == SM_CHSPLIT;
        let play = [both || active == 0, both || active == 1];

        for sc in 0..N_SCENES {
            if self.release_if_latched[sc] {
                if !play[sc] || self.release_anyway[sc] {
                    self.release_scene(sc);
                }
                self.release_if_latched[sc] = false;
                self.release_anyway[sc] = false;
            }
        }

        self.prepare_modsource_doprocess((play[0] as u32) | ((play[1] as u32) << 1));
        for sc in 0..N_SCENES {
            let d = &self.scene_mod[sc].doprocess;
            if d[ms::HIGHEST_KEY as usize] || d[ms::LOWEST_KEY as usize] || d[ms::LATEST_KEY as usize] {
                self.update_high_low_keys(sc);
            }
        }

        self.copy_globaldata();
        for sc in 0..N_SCENES {
            if play[sc] {
                self.copy_scenedata(sc);
            }
        }

        for sc in 0..N_SCENES {
            if play[sc] && self.sp(sc, sid::POLYMODE).val.i == PM_LATCH && self.voices[sc].is_empty() {
                self.play_note(1 + sc as i32, 60, 100, 0, -1, sc as i32);
            }
        }

        for s in 0..N_SCENES {
            if !play[s] {
                continue;
            }
            {
                let m = &mut self.scene_mod[s];
                let d = m.doprocess;
                if d[ms::MODWHEEL as usize] {
                    m.modwheel.process_block();
                }
                if d[ms::BREATH as usize] {
                    m.breath.process_block();
                }
                if d[ms::EXPRESSION as usize] {
                    m.expression.process_block();
                }
                if d[ms::SUSTAIN as usize] {
                    m.sustain.process_block();
                }
                if d[ms::AFTERTOUCH as usize] {
                    m.aftertouch.process_block();
                }
                if d[ms::LOWEST_KEY as usize] {
                    m.lowest_key.process_block();
                }
                if d[ms::HIGHEST_KEY as usize] {
                    m.highest_key.process_block();
                }
                if d[ms::LATEST_KEY as usize] {
                    m.latest_key.process_block();
                }
                // Random / alternate sources have no per-block work.
                m.pitchbend.process_block();
            }
            // Macros are shared by both scenes and so advance once per playing scene.
            for mc in self.macros.m.iter_mut() {
                mc.process_block();
            }
            for r in &self.modlists.scene[s] {
                if let Some(o) = self.scene_mod[s].get_output(r.src, r.src_index, &self.macros) {
                    self.scenedata[s][r.dst].f += r.depth * o * (1.0 - r.muted as i32 as f32);
                }
            }
            self.fill_formula_base(s);
            for l in 0..N_LFOS_SCENE {
                let li = N_LFOS_VOICE + l;
                let env = LfoEnv {
                    storage: &self.storage,
                    params: &self.patch.scenes[s],
                    lc: &self.scenedata[s],
                    ss: &self.patch.stepseq[s][li],
                    ms: &self.msegs[s][li],
                    formula: self.formulae[s][li].as_ref(),
                    formula_inputs: Some(&self.formula_base[s]),
                    extra_amplitude_scaled: self.patch.lfo_extra_amplitude[s][li] == 1,
                };
                self.scene_mod[s].slfo[l].process_block(&env);
            }
        }

        for r in &self.modlists.global {
            let o = self.scene_mod[r.src_scene].get_output(r.src, r.src_index, &self.macros).unwrap_or(0.0);
            if r.dst < self.globaldata.len() {
                self.globaldata[r.dst].f += r.depth * o * (1.0 - r.muted as i32 as f32);
            }
        }

        if self.switch_toggled_queued {
            for sc in 0..N_SCENES {
                for n in 0..self.voices[sc].len() {
                    let i = self.voices[sc][n];
                    let ctx = scene_ctx!(self, sc);
                    self.pool[sc][i].switch_toggled(&ctx);
                }
            }
            self.switch_toggled_queued = false;
        }
        if self.load_fx_needed {
            self.load_fx();
        }
    }

    fn kernels(&self, s: usize) -> ChainKernels<FilterUnitState, wsbind::WaveshaperState> {
        let p = &self.patch.scenes[s];
        let fu = |t: usize, st: usize| {
            if p[t].deactivated {
                None
            } else {
                get_filter_unit(FilterType::from_i32(p[t].val.i), p[st].val.i)
            }
        };
        ChainKernels {
            fu1: fu(sid::F1_TYPE, sid::F1_SUBTYPE),
            fu2: fu(sid::F2_TYPE, sid::F2_SUBTYPE),
            ws: if p[sid::WS_TYPE].deactivated { None } else { wsbind::get_waveshaper(p[sid::WS_TYPE].val.i) },
        }
    }

    fn hardclip(mode: i32, l: &mut [f32], r: &mut [f32], n: usize) {
        match (mode, n) {
            (HARDCLIP_TO_18DBFS, BLOCK_SIZE_OS) => {
                hardclip_block8::<BLOCK_SIZE_OS>(l);
                hardclip_block8::<BLOCK_SIZE_OS>(r);
            }
            (HARDCLIP_TO_0DBFS, BLOCK_SIZE_OS) => {
                hardclip_block::<BLOCK_SIZE_OS>(l, 1.0);
                hardclip_block::<BLOCK_SIZE_OS>(r, 1.0);
            }
            (HARDCLIP_TO_18DBFS, _) => {
                hardclip_block8::<BLOCK_SIZE>(l);
                hardclip_block8::<BLOCK_SIZE>(r);
            }
            (HARDCLIP_TO_0DBFS, _) => {
                hardclip_block::<BLOCK_SIZE>(l, 1.0);
                hardclip_block::<BLOCK_SIZE>(r, 1.0);
            }
            _ => {}
        }
    }

    /// Surge `process`: render one block of `BLOCK_SIZE` stereo samples into [`Synth::output`].
    pub fn process(&mut self) {
        let mut mfade = 1.0f32;
        if self.approaching_all_sound_off {
            self.masterfade = (self.masterfade - 0.125).max(0.0);
            mfade = self.masterfade * self.masterfade;
            if self.masterfade < 0.0001 {
                self.stop_sound();
                self.approaching_all_sound_off = false;
            }
        }
        for sc in self.sceneout.iter_mut() {
            for ch in sc.iter_mut() {
                clear_block::<BLOCK_SIZE_OS>(ch);
            }
        }
        let mut fxsendout = [[[0.0f32; BLOCK_SIZE]; 2]; N_SEND_SLOTS];

        self.process_control();

        let vol = self.storage.db_to_linear(self.globaldata[gid::VOLUME].f);
        self.amp.set_target_smoothed(vol);
        self.amp_mute.set_target(mfade);
        let fx_bypass = self.g(gid::FX_BYPASS).val.i;
        if fx_bypass == FXB_ALL_FX {
            for idx in 0..N_SEND_SLOTS {
                let slot = FXSLOT_SEND[idx];
                if self.fx[slot].is_some() {
                    self.fx_return[idx].set_target_smoothed(amp_to_linear(self.globaldata[gid::FX_RETURN + idx].f));
                    for sc in 0..N_SCENES {
                        self.send[idx][sc].set_target_smoothed(amp_to_linear(self.scenedata[sc][sid::SEND_LEVEL + idx].f));
                    }
                }
            }
        }

        let play_scene = [!self.voices[0].is_empty(), !self.voices[1].is_empty()];
        let mut vcount = 0;
        for s in 0..N_SCENES {
            let kernels = self.kernels(s);
            let mut n = 0;
            while n < self.voices[s].len() {
                let i = self.voices[s][n];
                let ctx = scene_ctx!(self, s);
                let [bl, br] = &mut self.sceneout[s];
                let resume = self.pool[s][i].process_block(&ctx, kernels, bl, br);
                vcount += 1;
                if !resume {
                    self.free_voice(s, i);
                    self.voices[s].remove(n);
                } else {
                    n += 1;
                }
            }
            if self.sp(s, sid::VOLUME).deactivated {
                let [l, r] = &mut self.sceneout[s];
                clear_block::<BLOCK_SIZE_OS>(l);
                clear_block::<BLOCK_SIZE_OS>(r);
            }
        }
        self.active_voice_count = vcount;

        for s in 0..N_SCENES {
            if play_scene[s] {
                let mode = self.patch.scene_config[s].hardclip_mode;
                let [l, r] = &mut self.sceneout[s];
                Self::hardclip(mode, l, r, BLOCK_SIZE_OS);
                self.halfband[s].process_block_d2(l, r, BLOCK_SIZE_OS);
            }
        }

        // Below here, regular rate (first BLOCK_SIZE samples of each sceneout buffer).
        for s in 0..N_SCENES {
            let lc = &self.patch.scenes[s][sid::LOWCUT];
            if !lc.deactivated {
                let freq = self.scenedata[s][sid::LOWCUT].f;
                let slope = lc.deform_type.clamp(0, N_HP_BQ as i32 - 1) as usize;
                let [l, r] = &mut self.sceneout[s];
                for i in 0..=slope {
                    let om = self.hp[s][i].calc_omega(&*self.storage, freq as f64 / 12.0);
                    self.hp[s][i].coeff_hp(om, 0.4);
                    self.hp[s][i].process_block_stereo(&mut l[..BLOCK_SIZE], &mut r[..BLOCK_SIZE]);
                }
            }
        }
        for s in 0..N_SCENES {
            let mode = self.patch.scene_config[s].hardclip_mode;
            let [l, r] = &mut self.sceneout[s];
            Self::hardclip(mode, l, r, BLOCK_SIZE);
        }

        let mut sc_state = play_scene;
        let fx_disable = self.g(gid::FX_DISABLE).val.i;
        if fx_bypass != FXB_NO_FX {
            for (s, slots) in [FXSLOT_AINS, FXSLOT_BINS].iter().enumerate() {
                for &v in slots {
                    if fx_disable & (1 << v) != 0 {
                        continue;
                    }
                    if let Some(fx) = self.fx[v].as_mut() {
                        let ctx = Self::fx_ctx(&self.storage, &self.patch.globals, &self.globaldata, v);
                        let [l, r] = &mut self.sceneout[s];
                        let (l, r) = (first_block(l), first_block(r));
                        sc_state[s] = fx.process_ringout(&ctx, l, r, sc_state[s]);
                    }
                }
            }
        }
        for s in 0..N_SCENES {
            let mode = self.patch.scene_config[s].hardclip_mode;
            let [l, r] = &mut self.sceneout[s];
            Self::hardclip(mode, l, r, BLOCK_SIZE);
        }

        {
            let [o0, o1] = &mut self.output;
            copy_from_to::<BLOCK_SIZE>(&self.sceneout[0][0], o0);
            copy_from_to::<BLOCK_SIZE>(&self.sceneout[0][1], o1);
            accumulate_from_to::<BLOCK_SIZE>(&self.sceneout[1][0], o0);
            accumulate_from_to::<BLOCK_SIZE>(&self.sceneout[1][1], o1);
        }

        let mut sendused = [false; N_SEND_SLOTS];
        if fx_bypass == FXB_ALL_FX {
            for idx in 0..N_SEND_SLOTS {
                let slot = FXSLOT_SEND[idx];
                if fx_disable & (1 << slot) != 0 {
                    continue;
                }
                if let Some(fx) = self.fx[slot].as_mut() {
                    let [sl, sr] = &mut fxsendout[idx];
                    for sc in 0..N_SCENES {
                        self.send[idx][sc].mac_2_blocks_to(&self.sceneout[sc][0][..BLOCK_SIZE], &self.sceneout[sc][1][..BLOCK_SIZE], sl, sr);
                    }
                    let ctx = Self::fx_ctx(&self.storage, &self.patch.globals, &self.globaldata, slot);
                    sendused[idx] = fx.process_ringout(&ctx, sl, sr, sc_state[0] || sc_state[1]);
                    let [o0, o1] = &mut self.output;
                    self.fx_return[idx].mac_2_blocks_to(sl, sr, o0, o1);
                }
            }
        }
        if fx_bypass == FXB_ALL_FX || fx_bypass == FXB_NO_SENDS {
            let mut glob = sc_state[0] || sc_state[1] || sendused.iter().any(|&b| b);
            for &v in FXSLOT_GLOBAL.iter() {
                if fx_disable & (1 << v) != 0 {
                    continue;
                }
                if let Some(fx) = self.fx[v].as_mut() {
                    let ctx = Self::fx_ctx(&self.storage, &self.patch.globals, &self.globaldata, v);
                    let [o0, o1] = &mut self.output;
                    glob = fx.process_ringout(&ctx, o0, o1, glob);
                }
            }
        }

        {
            let [o0, o1] = &mut self.output;
            self.amp.multiply_2_blocks(o0, o1);
            self.amp_mute.multiply_2_blocks(o0, o1);
        }
        let a = self.storage.vu_falloff;
        for ch in 0..2 {
            self.vu_peak[ch] = (a * self.vu_peak[ch]).min(2.0);
            self.vu_peak[ch] = self.vu_peak[ch].max(block_abs_max::<BLOCK_SIZE>(&self.output[ch]));
        }
        let gm = self.patch.global_hardclip_mode;
        let [o0, o1] = &mut self.output;
        Self::hardclip(gm, o0, o1, BLOCK_SIZE);
    }

    /// Voices currently sounding in scene `s` (for meters and tests).
    pub fn voice_count(&self, s: usize) -> usize {
        self.voices[s].len()
    }
}

#[inline]
fn first_block(b: &mut [f32; BLOCK_SIZE_OS]) -> &mut [f32; BLOCK_SIZE] {
    (&mut b[..BLOCK_SIZE]).try_into().unwrap()
}
