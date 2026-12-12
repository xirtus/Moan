// SPDX-License-Identifier: GPL-3.0-or-later
//! A fully-parsed patch, independent of storage format. Mirrors the data Surge XT
//! `SurgePatch::load_xml` reads (Surge XT, GPL-3.0-or-later).
//!
//! OWNER of loaders: presets helper (`patch_xml` reader, compact bank codec). The engine only
//! consumes this struct. Fields may be *added*, but existing ones keep their meaning.
use crate::consts::*;
use crate::params::{build_global_params, build_scene_params, Parameter};
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, Default)]
pub struct PatchMeta {
    pub name: String,
    pub category: String,
    pub author: String,
    pub comment: String,
    pub license: String,
    /// Bank folder it came from, e.g. "Factory/Leads" or "Third Party/Argitoth".
    pub folder: String,
}

/// One modulation routing (Surge `ModulationRouting`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModRouting {
    /// Destination: global param index (`gid`) when `dest_scene < 0`, else scene param index
    /// (`sid`) in scene `dest_scene`.
    pub dest_scene: i8,
    pub dest_index: u16,
    /// Surge `modsources` id.
    pub source: u16,
    /// For multi-output sources (e.g. MSEG segment / formula outputs / random).
    pub source_index: u16,
    /// For scene sources used by global destinations: which scene the source lives in.
    pub source_scene: i8,
    /// Depth in normalised units of the destination's range (Surge stores this).
    pub depth: f32,
    pub muted: bool,
}

/// Step sequencer data for one LFO (Surge `StepSequencerStorage`).
#[derive(Clone, Copy, Debug)]
pub struct StepSeq {
    pub steps: [f32; N_STEPSEQSTEPS],
    pub loop_start: i32,
    pub loop_end: i32,
    pub shuffle: f32,
    /// 3 × 16-bit trigger masks (Surge trigmask_0to15 / 16to31 / 32to47 packed).
    pub trigmask: u64,
}
impl Default for StepSeq {
    fn default() -> Self {
        StepSeq { steps: [0.0; N_STEPSEQSTEPS], loop_start: 0, loop_end: 15, shuffle: 0.0, trigmask: 0 }
    }
}

/// One MSEG segment (Surge `MSEGStorage::segment`).
#[derive(Clone, Copy, Debug, Default)]
pub struct MsegSegment {
    pub duration: f32,
    pub v0: f32,
    pub nv1: f32,
    pub cpduration: f32,
    pub cpv: f32,
    pub seg_type: i32,
    pub use_deform: bool,
    pub invert_deform: bool,
    pub retrigger_aeg: bool,
    pub retrigger_feg: bool,
}

/// Multi-segment envelope / LFO (Surge `MSEGStorage`). `segments.len()` is Surge's
/// `n_activeSegments`. Loop points use [`Mseg::LOOP_POINT_UNSET`] when absent from the patch.
#[derive(Clone, Debug)]
pub struct Mseg {
    pub segments: Vec<MsegSegment>,
    /// 1 = LOCKED, 2 = FREE.
    pub end_point_mode: i32,
    /// 0 = ENVELOPE, 1 = LFO.
    pub edit_mode: i32,
    /// 1 = ONESHOT, 2 = LOOP, 3 = GATED_LOOP.
    pub loop_mode: i32,
    pub loop_start: i32,
    pub loop_end: i32,
}

impl Default for Mseg {
    fn default() -> Self {
        Mseg::init_scene()
    }
}

impl Mseg {
    pub const LOOP_POINT_UNSET: i32 = -13214;
    pub const ENDPOINT_LOCKED: i32 = 1;
    pub const ENDPOINT_FREE: i32 = 2;
    pub const EDIT_ENVELOPE: i32 = 0;
    pub const EDIT_LFO: i32 = 1;
    pub const LOOP_ONESHOT: i32 = 1;
    pub const LOOP_LOOP: i32 = 2;
    pub const LOOP_GATED: i32 = 3;
    /// Segment type ids (Surge `MSEGStorage::segment::Type`).
    pub const SEG_LINEAR: i32 = 1;

    fn seg(duration: f32, v0: f32, cpv: f32, cpduration: f32, invert: bool) -> MsegSegment {
        MsegSegment {
            duration,
            v0,
            nv1: 0.0,
            cpduration,
            cpv,
            seg_type: Self::SEG_LINEAR,
            use_deform: true,
            invert_deform: invert,
            retrigger_aeg: false,
            retrigger_feg: false,
        }
    }

    /// Surge `createInitVoiceMSEG` (voice LFOs 1-6).
    pub fn init_voice() -> Self {
        let mut segs = alloc::vec![
            Self::seg(1.0, 0.0, 0.8, 0.5, false),
            Self::seg(1.0, 1.0, 0.8, 0.5, false),
            Self::seg(1.0, 0.5, 0.5, 0.8, false),
            Self::seg(1.0, 0.5, 0.5, 0.8, false),
        ];
        segs[3].nv1 = 0.0;
        Mseg {
            segments: segs,
            end_point_mode: Self::ENDPOINT_FREE,
            edit_mode: Self::EDIT_ENVELOPE,
            loop_mode: Self::LOOP_GATED,
            loop_start: 2,
            loop_end: 2,
        }
    }

    /// Surge `createInitSceneMSEG` (scene LFOs 1-6).
    pub fn init_scene() -> Self {
        Mseg {
            segments: alloc::vec![
                Self::seg(0.25, 0.0, 0.0, 0.5, false),
                Self::seg(0.25, 1.0, 0.0, 0.5, true),
                Self::seg(0.25, 0.0, 0.0, 0.5, false),
                Self::seg(0.25, -1.0, 0.0, 0.5, true),
            ],
            end_point_mode: Self::ENDPOINT_FREE,
            edit_mode: Self::EDIT_LFO,
            loop_mode: Self::LOOP_LOOP,
            loop_start: 0,
            loop_end: 3,
        }
    }
}

/// Formula modulator source (Surge `FormulaModulatorStorage`). Surge runs Lua; Riptide
/// evaluates its own expression language (see engine `formula`), keeping the source text.
#[derive(Clone, Debug, Default)]
pub struct Formula {
    pub code: String,
    pub interpreter: i32,
}

#[derive(Clone, Debug, Default)]
pub struct CustomController {
    pub bipolar: bool,
    pub value: f32,
    pub label: String,
}

/// An oscillator's wavetable as stored with the patch.
#[derive(Clone, Debug)]
pub enum PatchWavetable {
    /// Reference into the bundled wavetable library by display name ("Basic/Sine").
    Named(String),
    /// Raw `.wt` payload embedded in the patch (header + data, Surge `wt_header` layout).
    Embedded { name: String, header: crate::wavetable::WtHeader, data: Vec<u8> },
}

/// Non-parameter scene config (Surge `<nonparamconfig>`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneConfig {
    pub mono_voice_priority: i32,
    pub mono_voice_envelope: i32,
    pub poly_voice_repeated_key: i32,
    pub hardclip_mode: i32,
}

#[derive(Clone, Debug)]
pub struct PatchData {
    pub meta: PatchMeta,
    /// Streaming revision the patch was saved with (`<patch revision=..>`).
    pub revision: i32,
    /// Global block (fx returns, volume, scene mode, fx slots), `gid` order, raw values+flags.
    pub globals: Vec<Parameter>,
    /// Two scene blocks, `sid` order, raw values + flags (ctrltypes of osc/fx params already
    /// set via the module statics, as Surge does on load).
    pub scenes: [Vec<Parameter>; N_SCENES],
    pub character: i32,
    pub global_hardclip_mode: i32,
    pub scene_config: [SceneConfig; N_SCENES],
    pub modroutings: Vec<ModRouting>,
    pub stepseq: [[StepSeq; N_LFOS]; N_SCENES],
    pub msegs: [[Mseg; N_LFOS]; N_SCENES],
    pub formulae: [[Formula; N_LFOS]; N_SCENES],
    /// Surge `LFOStorage::lfoExtraAmplitude` (patch attribute `extraAmplitude`): 0 = UNSCALED,
    /// 1 = SCALED (raw/EG outputs also scaled by amplitude).
    pub lfo_extra_amplitude: [[i32; N_LFOS]; N_SCENES],
    pub custom_controllers: [CustomController; N_CUSTOMCONTROLLERS],
    /// Per scene, per osc extra config floats (Surge `extraConfig.data`, `extra_n` used).
    pub osc_extra: [[[f32; 16]; N_OSCS]; N_SCENES],
    pub osc_extra_n: [[i32; N_OSCS]; N_SCENES],
    pub wavetables: [[Option<PatchWavetable>; N_OSCS]; N_SCENES],
    pub modwheel: [f32; N_SCENES],
    /// Comb filter tuning compatibility flag (`<compatability><correctlyTunedCombFilter>`).
    pub correctly_tuned_comb_filter: bool,
}

impl PatchData {
    /// Surge's "Init Saw" state: constructor defaults.
    pub fn init_default() -> Self {
        PatchData {
            meta: PatchMeta { name: "Init".into(), category: "Init".into(), ..Default::default() },
            revision: FF_REVISION,
            globals: build_global_params(),
            scenes: [build_scene_params(0, gid_count()), build_scene_params(1, gid_count() + N_SCENE_PARAMS as i32)],
            character: 1,
            global_hardclip_mode: 1,
            scene_config: [SceneConfig { mono_voice_envelope: 0, hardclip_mode: 1, ..Default::default() }; N_SCENES],
            modroutings: Vec::new(),
            stepseq: [[StepSeq::default(); N_LFOS]; N_SCENES],
            // LFOs 0..6 are voice LFOs, 6..12 scene LFOs (Surge ms_lfo1..6 / ms_slfo1..6).
            msegs: core::array::from_fn(|_| core::array::from_fn(|l| if l < N_LFOS_VOICE { Mseg::init_voice() } else { Mseg::init_scene() })),
            formulae: core::array::from_fn(|_| core::array::from_fn(|_| Formula::default())),
            lfo_extra_amplitude: [[0; N_LFOS]; N_SCENES],
            custom_controllers: core::array::from_fn(|_| CustomController { label: "-".into(), ..Default::default() }),
            osc_extra: [[[0.0; 16]; N_OSCS]; N_SCENES],
            osc_extra_n: [[0; N_OSCS]; N_SCENES],
            wavetables: core::array::from_fn(|_| core::array::from_fn(|_| None)),
            modwheel: [0.0; N_SCENES],
            correctly_tuned_comb_filter: true,
        }
    }
}

fn gid_count() -> i32 {
    crate::params::gid::COUNT as i32
}
