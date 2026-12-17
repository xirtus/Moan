// SPDX-License-Identifier: GPL-3.0-or-later
//! Patch parameter model: a Rust port of Surge XT `Parameter` and the parameter layout built by
//! `SurgePatch::SurgePatch` (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team / Vember Audio).
//!
//! Values are kept in Surge's raw (internal, un-normalised) units so patches load verbatim.

use crate::consts::*;
use crate::ctrltypes::{ct_range, Ct};
#[allow(unused_imports)]
use crate::util::*;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValType {
    Int,
    Bool,
    Float,
}

/// Surge `pdata`: in C++ a union of int/bool/float. We keep both lanes so int and float params
/// can live in the same array (`localcopy`). Bools read `i != 0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PData {
    pub f: f32,
    pub i: i32,
}
impl PData {
    #[inline]
    pub const fn f(f: f32) -> Self {
        PData { f, i: 0 }
    }
    #[inline]
    pub const fn i(i: i32) -> Self {
        PData { f: 0.0, i }
    }
    #[inline]
    pub fn b(&self) -> bool {
        self.i != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub valtype: ValType,
    pub min: PData,
    pub max: PData,
    pub default: PData,
}
impl Range {
    pub const fn float(min: f32, max: f32, def: f32) -> Self {
        Range { valtype: ValType::Float, min: PData::f(min), max: PData::f(max), default: PData::f(def) }
    }
    pub const fn int(vt: ValType, min: i32, max: i32, def: i32) -> Self {
        Range { valtype: vt, min: PData::i(min), max: PData::i(max), default: PData::i(def) }
    }
}

/// A single patch parameter (Surge `Parameter`).
#[derive(Clone, Debug)]
pub struct Parameter {
    /// Short storage name, e.g. "cutoff", "param3" (without scene/osc prefix).
    pub name: &'static str,
    /// Full patch name, e.g. "a_filter1_cutoff".
    pub full_name: String,
    /// Index inside the scene's parameter block (or -1 for global params).
    pub id_in_scene: i32,
    /// Global parameter id (index into `SurgePatch::param_ptr` order).
    pub id: i32,
    pub scene: i32,
    pub ctrltype: Ct,
    pub valtype: ValType,
    pub val: PData,
    pub val_min: PData,
    pub val_max: PData,
    pub val_default: PData,
    pub modulateable: bool,
    pub temposync: bool,
    pub absolute: bool,
    pub deactivated: bool,
    pub extend_range: bool,
    pub porta_constrate: bool,
    pub porta_gliss: bool,
    pub porta_retrigger: bool,
    pub porta_curve: i32,
    pub deform_type: i32,
    /// Free display label set by osc/fx `init_ctrltypes` (e.g. "Shape").
    pub label: &'static str,
}

impl Parameter {
    pub fn new(name: &'static str, full_name: String, id: i32, id_in_scene: i32, scene: i32, ct: Ct, modulateable: bool) -> Self {
        let mut p = Parameter {
            name,
            full_name,
            id_in_scene,
            id,
            scene,
            ctrltype: Ct::none,
            valtype: ValType::Float,
            val: PData::default(),
            val_min: PData::default(),
            val_max: PData::default(),
            val_default: PData::default(),
            modulateable,
            temposync: false,
            absolute: false,
            deactivated: false,
            extend_range: false,
            porta_constrate: false,
            porta_gliss: false,
            porta_retrigger: false,
            porta_curve: 0,
            deform_type: 0,
            label: "-",
        };
        p.set_type(ct);
        p.val = p.val_default;
        p
    }

    /// Surge `Parameter::set_type`: sets range and default for a control type.
    pub fn set_type(&mut self, ct: Ct) {
        let r = ct_range(ct);
        self.ctrltype = ct;
        self.valtype = r.valtype;
        self.val_min = r.min;
        self.val_max = r.max;
        self.val_default = r.default;
        // Surge's set_type also resets some per-type flags
        self.deactivated = matches!(
            ct,
            Ct::envtime_deactivatable | Ct::lforate_deactivatable | Ct::freq_audible_deactivatable_hp
                | Ct::freq_audible_deactivatable_lp
        ) && self.deactivated;
    }

    pub fn set_type_with_label(&mut self, ct: Ct, label: &'static str) {
        self.set_type(ct);
        self.label = label;
    }

    #[inline]
    pub fn f(&self) -> f32 {
        self.val.f
    }
    #[inline]
    pub fn i(&self) -> i32 {
        self.val.i
    }
    #[inline]
    pub fn b(&self) -> bool {
        self.val.i != 0
    }

    pub fn set_f(&mut self, f: f32) {
        self.val.f = f;
    }
    pub fn set_i(&mut self, i: i32) {
        self.val.i = i;
    }

    /// Surge `Parameter::get_extended`.
    pub fn get_extended(&self, f: f32) -> f32 {
        if !self.extend_range {
            return f;
        }
        match self.ctrltype {
            Ct::freq_fm2_offset | Ct::freq_shift => 100.0 * f,
            Ct::pitch_semi7bp | Ct::pitch_semi7bp_absolutable => 12.0 * f,
            Ct::decibel_extendable | Ct::bonsai_bass_boost => 3.0 * f,
            Ct::detuning => 6.0 * f,
            Ct::decibel_narrow_extendable => 5.0 * f,
            Ct::decibel_narrow_short_extendable => 2.0 * f,
            Ct::oscspread | Ct::oscspread_bipolar => 12.0 * f,
            Ct::osc_feedback => 8.0 * f - 4.0 * f,
            Ct::filter_feedback | Ct::osc_feedback_negative => 4.0 * f,
            Ct::lfophaseshuffle => 2.0 * f - 1.0,
            Ct::fmratio => {
                if f > 16.0 {
                    (f - 16.0) * 31.0 / 16.0 + 1.0
                } else {
                    -((16.0 - f) * 31.0 / 16.0 + 1.0)
                }
            }
            Ct::dly_fb_clippingmodes | Ct::percent_with_extend_to_bipolar | Ct::percent_with_extend_to_bipolar_static_default => {
                2.0 * f - 1.0
            }
            _ => f,
        }
    }

    /// Normalised 0..1 position of the current value (Surge `get_value_f01`).
    pub fn get_value_f01(&self) -> f32 {
        // Unassigned oscillator and effect slots use the full i32 sentinel
        // range. They have no normalized value and must preserve patch bytes.
        if self.ctrltype == Ct::none { return 0.0; }
        match self.valtype {
            ValType::Float => {
                let d = self.val_max.f - self.val_min.f;
                if d == 0.0 { 0.0 } else { ((self.val.f - self.val_min.f) / d).clamp(0.0, 1.0) }
            }
            _ => {
                let d = (self.val_max.i - self.val_min.i) as f32;
                if d == 0.0 { 0.0 } else { ((self.val.i - self.val_min.i) as f32 / d).clamp(0.0, 1.0) }
            }
        }
    }

    /// Set from a normalised 0..1 value (Surge `set_value_f01`).
    pub fn set_value_f01(&mut self, v: f32) {
        if self.ctrltype == Ct::none { return; }
        let v = v.clamp(0.0, 1.0);
        match self.valtype {
            ValType::Float => self.val.f = self.val_min.f + v * (self.val_max.f - self.val_min.f),
            _ => {
                self.val.i = self.val_min.i
                    + ((v * (self.val_max.i - self.val_min.i) as f32) + 0.5).floor() as i32;
            }
        }
    }

    /// Value of a normalised modulation depth in parameter units (Surge `get_modulation_f01`
    /// inverse): modulation depths are stored in normalised units of the param range.
    #[inline]
    pub fn mod_range(&self) -> f32 {
        match self.valtype {
            ValType::Float => self.val_max.f - self.val_min.f,
            _ => (self.val_max.i - self.val_min.i) as f32,
        }
    }

    /// Clamp value to the range (Surge `bound_value`, without quantisation niceties).
    pub fn bound_value(&mut self) {
        match self.valtype {
            ValType::Float => self.val.f = self.val.f.clamp(self.val_min.f.min(self.val_max.f), self.val_max.f.max(self.val_min.f)),
            _ => self.val.i = self.val.i.clamp(self.val_min.i.min(self.val_max.i), self.val_max.i.max(self.val_min.i)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scene parameter layout. Indices are `param_id_in_scene` as in Surge (273 per scene).
// ---------------------------------------------------------------------------------------------

pub mod sid {
    //! Scene parameter indices (Surge `param_id_in_scene`).
    pub const OCTAVE: usize = 0;
    pub const PITCH: usize = 1;
    pub const PORTAMENTO: usize = 2;
    /// First param of oscillator `o` (0..3). Layout per osc: type, octave, pitch, p0..p6,
    /// keytrack, retrigger (12 params).
    pub const fn osc(o: usize) -> usize { 3 + o * 12 }
    pub const OSC_TYPE: usize = 0;
    pub const OSC_OCTAVE: usize = 1;
    pub const OSC_PITCH: usize = 2;
    pub const OSC_P0: usize = 3;
    pub const OSC_KEYTRACK: usize = 10;
    pub const OSC_RETRIGGER: usize = 11;
    pub const POLYMODE: usize = 39;
    pub const FM_SWITCH: usize = 40;
    pub const FM_DEPTH: usize = 41;
    pub const DRIFT: usize = 42;
    pub const NOISE_COLOUR: usize = 43;
    pub const KEYTRACK_ROOT: usize = 44;
    pub const VOLUME: usize = 45;
    pub const PAN: usize = 46;
    pub const WIDTH: usize = 47;
    pub const SEND_LEVEL: usize = 48; // 48..51
    pub const LEVEL_O1: usize = 52;
    pub const MUTE_O1: usize = 53;
    pub const SOLO_O1: usize = 54;
    pub const ROUTE_O1: usize = 55;
    pub const LEVEL_O2: usize = 56;
    pub const MUTE_O2: usize = 57;
    pub const SOLO_O2: usize = 58;
    pub const ROUTE_O2: usize = 59;
    pub const LEVEL_O3: usize = 60;
    pub const MUTE_O3: usize = 61;
    pub const SOLO_O3: usize = 62;
    pub const ROUTE_O3: usize = 63;
    pub const LEVEL_RING12: usize = 64;
    pub const MUTE_RING12: usize = 65;
    pub const SOLO_RING12: usize = 66;
    pub const ROUTE_RING12: usize = 67;
    pub const LEVEL_RING23: usize = 68;
    pub const MUTE_RING23: usize = 69;
    pub const SOLO_RING23: usize = 70;
    pub const ROUTE_RING23: usize = 71;
    pub const LEVEL_NOISE: usize = 72;
    pub const MUTE_NOISE: usize = 73;
    pub const SOLO_NOISE: usize = 74;
    pub const ROUTE_NOISE: usize = 75;
    pub const LEVEL_PFG: usize = 76;
    pub const PBRANGE_UP: usize = 77;
    pub const PBRANGE_DN: usize = 78;
    pub const VCA_LEVEL: usize = 79;
    pub const VCA_VELSENSE: usize = 80;
    pub const FEEDBACK: usize = 81;
    pub const FB_CONFIG: usize = 82;
    pub const F_BALANCE: usize = 83;
    pub const LOWCUT: usize = 84;
    pub const WS_TYPE: usize = 85;
    pub const WS_DRIVE: usize = 86;
    // filter 1
    pub const F1_TYPE: usize = 87;
    pub const F1_SUBTYPE: usize = 88;
    pub const F1_CUTOFF: usize = 89;
    pub const F1_RESONANCE: usize = 90;
    pub const F1_ENVMOD: usize = 91;
    pub const F1_KEYTRACK: usize = 92;
    // filter 2
    pub const F2_TYPE: usize = 93;
    pub const F2_SUBTYPE: usize = 94;
    pub const F2_CUTOFF: usize = 95;
    pub const F2_CUTOFF_IS_OFFSET: usize = 96;
    pub const F2_RESONANCE: usize = 97;
    pub const F2_LINK_RESONANCE: usize = 98;
    pub const F2_ENVMOD: usize = 99;
    pub const F2_KEYTRACK: usize = 100;
    /// Envelope `e` (0 = amp, 1 = filter): attack, attack_shape, decay, decay_shape, sustain,
    /// release, release_shape, mode.
    pub const fn env(e: usize) -> usize { 101 + e * 8 }
    pub const ENV_A: usize = 0;
    pub const ENV_A_S: usize = 1;
    pub const ENV_D: usize = 2;
    pub const ENV_D_S: usize = 3;
    pub const ENV_S: usize = 4;
    pub const ENV_R: usize = 5;
    pub const ENV_R_S: usize = 6;
    pub const ENV_MODE: usize = 7;
    /// LFO `l` (0..12): shape, rate, phase, magnitude, deform, trigmode, unipolar, delay,
    /// attack, hold, decay, sustain, release.
    pub const fn lfo(l: usize) -> usize { 117 + l * 13 }
    pub const LFO_SHAPE: usize = 0;
    pub const LFO_RATE: usize = 1;
    pub const LFO_PHASE: usize = 2;
    pub const LFO_MAGNITUDE: usize = 3;
    pub const LFO_DEFORM: usize = 4;
    pub const LFO_TRIGMODE: usize = 5;
    pub const LFO_UNIPOLAR: usize = 6;
    pub const LFO_DELAY: usize = 7;
    pub const LFO_ATTACK: usize = 8;
    pub const LFO_HOLD: usize = 9;
    pub const LFO_DECAY: usize = 10;
    pub const LFO_SUSTAIN: usize = 11;
    pub const LFO_RELEASE: usize = 12;
    pub const COUNT: usize = 273;
}

/// Global parameter indices (Surge patch order).
pub mod gid {
    pub const FX_RETURN: usize = 0; // 0..3 volume_FX1..4
    pub const VOLUME: usize = 4;
    pub const SCENE_ACTIVE: usize = 5;
    pub const SCENEMODE: usize = 6;
    pub const SPLITKEY: usize = 7;
    pub const FX_DISABLE: usize = 8;
    pub const POLYLIMIT: usize = 9;
    pub const FX_BYPASS: usize = 10;
    /// FX slot `s`: type, p0..p11 (13 params), starting at 11.
    pub const fn fx(s: usize) -> usize { 11 + s * 13 }
    pub const COUNT: usize = 11 + 16 * 13;
}

/// Surge fx slot names used in patch XML ("fx1".."fx16" in storage order).
/// Storage order: A1 A2 B1 B2 S1 S2 G1 G2 A3 A4 B3 B4 S3 S4 G3 G4 (Surge `fxslot_positions`).
pub const FXSLOT_NAMES: [&str; N_FX_SLOTS] = [
    "fx1", "fx2", "fx3", "fx4", "fx5", "fx6", "fx7", "fx8", "fx9", "fx10", "fx11", "fx12", "fx13",
    "fx14", "fx15", "fx16",
];

fn scene_prefix(sc: usize) -> char {
    (b'a' + sc as u8) as char
}

/// Build the 273 parameters of one scene in Surge order, with Surge's control types.
pub fn build_scene_params(sc: usize, first_id: i32) -> Vec<Parameter> {
    use alloc::format;
    let mut v: Vec<Parameter> = Vec::with_capacity(sid::COUNT);
    let pre = scene_prefix(sc);
    let push = |v: &mut Vec<Parameter>, name: &'static str, full: String, ct: Ct, m: bool| {
        let idx = v.len() as i32;
        v.push(Parameter::new(name, full, first_id + idx, idx, sc as i32, ct, m));
    };
    push(&mut v, "octave", format!("{pre}_octave"), Ct::pitch_octave, false);
    push(&mut v, "pitch", format!("{pre}_pitch"), Ct::pitch_semi7bp, true);
    push(&mut v, "portamento", format!("{pre}_portamento"), Ct::portatime, true);
    const OSC_P: [&str; 7] = ["param0", "param1", "param2", "param3", "param4", "param5", "param6"];
    for o in 0..N_OSCS {
        let on = o + 1;
        push(&mut v, "type", format!("{pre}_osc{on}_type"), Ct::osctype, false);
        push(&mut v, "octave", format!("{pre}_osc{on}_octave"), Ct::pitch_octave, false);
        push(&mut v, "pitch", format!("{pre}_osc{on}_pitch"), Ct::pitch_semi7bp_absolutable, true);
        for (i, pn) in OSC_P.iter().enumerate() {
            push(&mut v, pn, format!("{pre}_osc{on}_param{i}"), Ct::none, true);
        }
        push(&mut v, "keytrack", format!("{pre}_osc{on}_keytrack"), Ct::bool_keytrack, false);
        push(&mut v, "retrigger", format!("{pre}_osc{on}_retrigger"), Ct::bool_retrigger, false);
    }
    push(&mut v, "polymode", format!("{pre}_polymode"), Ct::polymode, false);
    push(&mut v, "fm_switch", format!("{pre}_fm_switch"), Ct::fmconfig, false);
    push(&mut v, "fm_depth", format!("{pre}_fm_depth"), Ct::decibel_fmdepth, true);
    push(&mut v, "drift", format!("{pre}_drift"), Ct::percent_oscdrift, true);
    push(&mut v, "noisecol", format!("{pre}_noisecol"), Ct::noise_color, true);
    push(&mut v, "ktrkroot", format!("{pre}_ktrkroot"), Ct::midikey, false);
    push(&mut v, "volume", format!("{pre}_volume"), Ct::amplitude_clipper, true);
    push(&mut v, "pan", format!("{pre}_pan"), Ct::percent_bipolar_pan, true);
    push(&mut v, "pan2", format!("{pre}_pan2"), Ct::percent_bipolar, true);
    push(&mut v, "send_fx_1", format!("{pre}_send_fx_1"), Ct::sendlevel, true);
    push(&mut v, "send_fx_2", format!("{pre}_send_fx_2"), Ct::sendlevel, true);
    push(&mut v, "send_fx_3", format!("{pre}_send_fx_3"), Ct::sendlevel, true);
    push(&mut v, "send_fx_4", format!("{pre}_send_fx_4"), Ct::sendlevel, true);
    for (lvl, mute, solo, route) in [
        ("level_o1", "mute_o1", "solo_o1", "route_o1"),
        ("level_o2", "mute_o2", "solo_o2", "route_o2"),
        ("level_o3", "mute_o3", "solo_o3", "route_o3"),
        ("level_ring12", "mute_ring12", "solo_ring12", "route_ring12"),
        ("level_ring23", "mute_ring23", "solo_ring23", "route_ring23"),
        ("level_noise", "mute_noise", "solo_noise", "route_noise"),
    ] {
        let lct = if lvl.starts_with("level_ring") { Ct::amplitude_ringmod } else { Ct::amplitude };
        push(&mut v, lvl, format!("{pre}_{lvl}"), lct, true);
        push(&mut v, mute, format!("{pre}_{mute}"), Ct::bool_mute, false);
        push(&mut v, solo, format!("{pre}_{solo}"), Ct::bool_solo, false);
        push(&mut v, route, format!("{pre}_{route}"), Ct::oscroute, false);
    }
    push(&mut v, "level_pfg", format!("{pre}_level_pfg"), Ct::decibel, true);
    push(&mut v, "pbrange_up", format!("{pre}_pbrange_up"), Ct::pbdepth, false);
    push(&mut v, "pbrange_dn", format!("{pre}_pbrange_dn"), Ct::pbdepth, false);
    push(&mut v, "vca_level", format!("{pre}_vca_level"), Ct::decibel, true);
    push(&mut v, "vca_velsense", format!("{pre}_vca_velsense"), Ct::decibel_attenuation, false);
    push(&mut v, "feedback", format!("{pre}_feedback"), Ct::osc_feedback_negative, true);
    push(&mut v, "fb_config", format!("{pre}_fb_config"), Ct::fbconfig, false);
    push(&mut v, "f_balance", format!("{pre}_f_balance"), Ct::percent_bipolar, true);
    push(&mut v, "lowcut", format!("{pre}_lowcut"), Ct::freq_hpf, true);
    push(&mut v, "ws_type", format!("{pre}_ws_type"), Ct::wstype, false);
    push(&mut v, "ws_drive", format!("{pre}_ws_drive"), Ct::decibel_narrow_short_extendable, true);
    for f in 0..N_FILTERUNITS_PER_SCENE {
        let fname = f + 1;
        push(&mut v, "type", format!("{pre}_filter{fname}_type"), Ct::filtertype, false);
        push(&mut v, "subtype", format!("{pre}_filter{fname}_subtype"), Ct::filtersubtype, false);
        push(&mut v, "cutoff", format!("{pre}_filter{fname}_cutoff"), Ct::freq_audible_with_tunability, true);
        if f == 1 {
            push(&mut v, "f2_cf_is_offset", format!("{pre}_f2_cf_is_offset"), Ct::bool_relative_switch, false);
        }
        push(&mut v, "resonance", format!("{pre}_filter{fname}_resonance"), Ct::percent, true);
        if f == 1 {
            push(&mut v, "f2_link_resonance", format!("{pre}_f2_link_resonance"), Ct::bool_link_switch, false);
        }
        push(&mut v, "envmod", format!("{pre}_filter{fname}_envmod"), Ct::freq_mod, true);
        push(&mut v, "keytrack", format!("{pre}_filter{fname}_keytrack"), Ct::percent_bipolar, true);
    }
    for e in 0..N_EGS {
        let en = e + 1;
        push(&mut v, "attack", format!("{pre}_env{en}_attack"), Ct::envtime, true);
        push(&mut v, "attack_shape", format!("{pre}_env{en}_attack_shape"), Ct::envshape_attack, false);
        push(&mut v, "decay", format!("{pre}_env{en}_decay"), Ct::envtime, true);
        push(&mut v, "decay_shape", format!("{pre}_env{en}_decay_shape"), Ct::envshape, false);
        push(&mut v, "sustain", format!("{pre}_env{en}_sustain"), Ct::percent, true);
        let rct = if e == 0 { Ct::envtime_deformable } else { Ct::envtime };
        push(&mut v, "release", format!("{pre}_env{en}_release"), rct, true);
        push(&mut v, "release_shape", format!("{pre}_env{en}_release_shape"), Ct::envshape, false);
        push(&mut v, "mode", format!("{pre}_env{en}_mode"), Ct::envmode, false);
    }
    for l in 0..N_LFOS {
        push(&mut v, "shape", format!("{pre}_lfo{l}_shape"), Ct::lfotype, false);
        push(&mut v, "rate", format!("{pre}_lfo{l}_rate"), Ct::lforate_deactivatable, true);
        push(&mut v, "phase", format!("{pre}_lfo{l}_phase"), Ct::lfophaseshuffle, true);
        push(&mut v, "magnitude", format!("{pre}_lfo{l}_magnitude"), Ct::lfoamplitude, true);
        push(&mut v, "deform", format!("{pre}_lfo{l}_deform"), Ct::lfodeform, true);
        push(&mut v, "trigmode", format!("{pre}_lfo{l}_trigmode"), Ct::lfotrigmode, false);
        push(&mut v, "unipolar", format!("{pre}_lfo{l}_unipolar"), Ct::bool_unipolar, false);
        push(&mut v, "delay", format!("{pre}_lfo{l}_delay"), Ct::envtime_deactivatable, true);
        push(&mut v, "attack", format!("{pre}_lfo{l}_attack"), Ct::envtime, true);
        push(&mut v, "hold", format!("{pre}_lfo{l}_hold"), Ct::envtime, true);
        push(&mut v, "decay", format!("{pre}_lfo{l}_decay"), Ct::envtime, true);
        push(&mut v, "sustain", format!("{pre}_lfo{l}_sustain"), Ct::percent, true);
        push(&mut v, "release", format!("{pre}_lfo{l}_release"), Ct::envtime_lfodecay, true);
    }
    debug_assert_eq!(v.len(), sid::COUNT);
    apply_scene_constructor_defaults(&mut v);
    v
}

/// Surge `SurgePatch::init_default_values` for one scene.
pub fn apply_scene_constructor_defaults(v: &mut [Parameter]) {
    for o in 0..N_OSCS {
        let b = sid::osc(o);
        v[b + sid::OSC_TYPE].val.i = 0;
        v[b + sid::OSC_KEYTRACK].val.i = 1;
        v[b + sid::OSC_RETRIGGER].val.i = 0;
    }
    v[sid::FM_DEPTH].val.f = -24.0;
    v[sid::PORTAMENTO].val.f = v[sid::PORTAMENTO].val_min.f;
    v[sid::KEYTRACK_ROOT].val.i = 60;
    for i in 0..N_SEND_SLOTS {
        v[sid::SEND_LEVEL + i].val.f = v[sid::SEND_LEVEL + i].val_min.f;
    }
    v[sid::VOLUME].val.f = 0.890899;
    v[sid::WIDTH].val.f = 1.0;
    for m in [sid::MUTE_O2, sid::MUTE_O3, sid::MUTE_NOISE, sid::MUTE_RING12, sid::MUTE_RING23] {
        v[m].val.i = 1;
    }
    for r in [sid::ROUTE_O1, sid::ROUTE_O2, sid::ROUTE_O3, sid::ROUTE_RING12, sid::ROUTE_RING23, sid::ROUTE_NOISE] {
        v[r].val.i = 1;
    }
    v[sid::PBRANGE_UP].val.i = 2;
    v[sid::PBRANGE_DN].val.i = 2;
    v[sid::LOWCUT].val.f = v[sid::LOWCUT].val_min.f;
    for e in 0..N_EGS {
        let b = sid::env(e);
        v[b + sid::ENV_A].val.f = v[b + sid::ENV_A].val_min.f;
        v[b + sid::ENV_A].val_default.f = v[b + sid::ENV_A].val_min.f;
        v[b + sid::ENV_D].val.f = -2.0;
        v[b + sid::ENV_D].val_default.f = -2.0;
        v[b + sid::ENV_R].val.f = -5.0;
        v[b + sid::ENV_R].val_default.f = if e == 0 { -5.0 } else { 0.0 };
        v[b + sid::ENV_S].val.f = 1.0;
        v[b + sid::ENV_S].val_default.f = 1.0;
        v[b + sid::ENV_A_S].val.i = 1;
        v[b + sid::ENV_D_S].val.i = 1;
        v[b + sid::ENV_R_S].val.i = 2;
    }
    for l in 0..N_LFOS {
        let b = sid::lfo(l);
        v[b + sid::LFO_MAGNITUDE].val.f = 1.0;
        v[b + sid::LFO_MAGNITUDE].val_default.f = 1.0;
        v[b + sid::LFO_TRIGMODE].val.i = 1;
        for k in [sid::LFO_DELAY, sid::LFO_ATTACK, sid::LFO_HOLD] {
            v[b + k].val.f = v[b + k].val_min.f;
            v[b + k].val_default.f = v[b + k].val_min.f;
        }
        v[b + sid::LFO_DECAY].val.f = 0.0;
        for k in [sid::LFO_SUSTAIN, sid::LFO_RELEASE] {
            v[b + k].val.f = v[b + k].val_max.f;
            v[b + k].val_default.f = v[b + k].val_max.f;
        }
    }
}

/// Build the global parameter block (fx returns, volume, scene mode, fx slots) in Surge order.
pub fn build_global_params() -> Vec<Parameter> {
    use alloc::format;
    let mut v: Vec<Parameter> = Vec::with_capacity(gid::COUNT);
    let push = |v: &mut Vec<Parameter>, name: &'static str, full: String, ct: Ct, m: bool| {
        let idx = v.len() as i32;
        v.push(Parameter::new(name, full, idx, -1, -1, ct, m));
    };
    for i in 0..4 {
        push(&mut v, "volume_FX", format!("volume_FX{}", i + 1), Ct::amplitude, true);
    }
    push(&mut v, "volume", "volume".into(), Ct::decibel_attenuation_clipper, true);
    push(&mut v, "scene_active", "scene_active".into(), Ct::scenesel, false);
    push(&mut v, "scenemode", "scenemode".into(), Ct::scenemode, false);
    push(&mut v, "splitkey", "splitkey".into(), Ct::midikey_or_channel, false);
    push(&mut v, "fx_disable", "fx_disable".into(), Ct::none, false);
    push(&mut v, "polylimit", "polylimit".into(), Ct::polylimit, false);
    push(&mut v, "fx_bypass", "fx_bypass".into(), Ct::fxbypass, false);
    const FXP: [&str; 12] = ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11"];
    for s in 0..N_FX_SLOTS {
        push(&mut v, "type", format!("{}_type", FXSLOT_NAMES[s]), Ct::fxtype, false);
        for (p, pn) in FXP.iter().enumerate() {
            push(&mut v, pn, format!("{}_p{}", FXSLOT_NAMES[s], p), Ct::none, true);
        }
    }
    v[gid::POLYLIMIT].val.i = DEFAULT_POLYLIMIT;
    v[gid::SPLITKEY].val.i = 60;
    v[gid::VOLUME].val.f = 0.0;
    v
}

/// Read-only view of one oscillator's parameters, as oscillator algorithms see them
/// (Surge `OscillatorStorage` + the voice's modulated `localcopy`).
///
/// `p(i)` is the static [`Parameter`] (ctrltype, flags such as temposync / extend_range /
/// absolute / deform_type); `f(i)` / `i(i)` read the *modulated* per-voice value.
#[derive(Clone, Copy)]
pub struct OscParams<'a> {
    /// The 12 scene params of this oscillator: type, octave, pitch, p0..p6, keytrack, retrigger.
    pub params: &'a [Parameter],
    /// The whole per-voice (or display) modulated scene array, indexed by `id_in_scene`.
    pub localcopy: &'a [PData],
    /// Per-osc extra configuration (Surge `OscillatorStorage::extraConfig`), e.g. the Alias
    /// oscillator's additive partials / Window osc data. Length up to 16.
    pub extra_config: &'a [f32],
    /// Wavetable assigned to this oscillator (Wavetable / Window oscs).
    pub wavetable: Option<&'a crate::storage::Wavetable>,
}
impl<'a> OscParams<'a> {
    /// Static parameter `i` in 0..7 (osc param `p[i]`).
    #[inline]
    pub fn p(&self, i: usize) -> &'a Parameter {
        &self.params[sid::OSC_P0 + i]
    }
    /// Modulated float value of osc param `i` (Surge `localcopy[oscdata->p[i].param_id_in_scene].f`).
    #[inline]
    pub fn f(&self, i: usize) -> f32 {
        self.localcopy[self.params[sid::OSC_P0 + i].id_in_scene as usize].f
    }
    /// Modulated int value of osc param `i`.
    #[inline]
    pub fn i(&self, i: usize) -> i32 {
        self.localcopy[self.params[sid::OSC_P0 + i].id_in_scene as usize].i
    }
    /// Un-modulated static int value of osc param `i` (Surge `oscdata->p[i].val.i`).
    #[inline]
    pub fn static_i(&self, i: usize) -> i32 {
        self.params[sid::OSC_P0 + i].val.i
    }
    #[inline]
    pub fn static_f(&self, i: usize) -> f32 {
        self.params[sid::OSC_P0 + i].val.f
    }
    #[inline]
    pub fn pitch_param(&self) -> &'a Parameter {
        &self.params[sid::OSC_PITCH]
    }
    #[inline]
    pub fn octave(&self) -> i32 {
        self.params[sid::OSC_OCTAVE].val.i
    }
    #[inline]
    pub fn retrigger(&self) -> bool {
        self.params[sid::OSC_RETRIGGER].val.i != 0
    }
    #[inline]
    pub fn osc_type(&self) -> i32 {
        self.params[sid::OSC_TYPE].val.i
    }
}

/// Read-only view of one FX slot (Surge `FxStorage` + modulated values `f[]` / `pd_int[]`).
#[derive(Clone, Copy)]
pub struct FxParams<'a> {
    /// The static 12 params of the slot (ctrltype + flags).
    pub params: &'a [Parameter; N_FX_PARAMS],
    /// The modulated values for this block (Surge `Effect::f[i]` floats and `pd_int[i]`).
    pub values: &'a [PData; N_FX_PARAMS],
}
impl<'a> FxParams<'a> {
    #[inline]
    pub fn f(&self, i: usize) -> f32 {
        self.values[i].f
    }
    #[inline]
    pub fn i(&self, i: usize) -> i32 {
        self.values[i].i
    }
    #[inline]
    pub fn p(&self, i: usize) -> &'a Parameter {
        &self.params[i]
    }
}
