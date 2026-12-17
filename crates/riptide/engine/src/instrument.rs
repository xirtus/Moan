// SPDX-License-Identifier: GPL-3.0-or-later
//! `SympInstrument` front end for the Riptide engine: a curated, host-automatable control
//! surface over both scenes plus shared effects, macros and the master section, and a factory preset bank.
//!
//! The full patch (both scenes, every parameter, every routing) is reachable through
//! [`Riptide::synth_mut`]; the curated surface is what the faceplate and host automation see.
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::synth::Synth;
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};
use symp_riptide_core::consts::*;
#[cfg(not(feature = "std"))]
use symp_riptide_core::util::FloatExt;
use symp_riptide_core::params::{gid, sid, PData};
use symp_riptide_core::patchdata::PatchData;

pub const INSTRUMENT_ID: &str = "org.symp.riptide";
pub const DISPLAY_NAME: &str = "SYMP Riptide";

/// Where a curated parameter lives.
#[derive(Clone, Copy)]
enum Target {
    /// Scene parameter, normalised 0..1 over its range.
    Scene(usize),
    /// Scene parameter, set as its native integer value.
    SceneInt(usize),
    Global(usize),
    GlobalInt(usize),
    Macro(usize),
}

macro_rules! params {
    ($( $id:expr, $name:expr, $group:expr, $min:expr, $max:expr, $def:expr, $unit:expr, $step:expr, $t:expr; )*) => {
        const LEGACY_SPECS: &[ParamSpec] = &[$( ParamSpec::new($id, $name, $group, $min, $max, $def, $unit, $step) ),*];
        const TARGETS: &[Target] = &[$( $t ),*];
    };
}

const FIRST_SCENE_PARAM: usize = 9;
const LAST_SCENE_PARAM: usize = 42;
const SCENE_SELECT: usize = LEGACY_SPECS.len() + LAST_SCENE_PARAM - FIRST_SCENE_PARAM + 1;
#[path = "studio_controls.rs"]
mod studio_controls;
pub use studio_controls::*;
pub const PARAM_COUNT: usize = FX_BASE + FX_SLOTS.len() * FX_STRIDE;

const fn scene_specs() -> [ParamSpec; PARAM_COUNT] {
    let mut out = [LEGACY_SPECS[0]; PARAM_COUNT];
    let mut index = 0;
    while index < LEGACY_SPECS.len() {
        out[index] = LEGACY_SPECS[index];
        index += 1;
    }
    while index < SCENE_SELECT {
        let mut spec = LEGACY_SPECS[FIRST_SCENE_PARAM + index - LEGACY_SPECS.len()];
        spec.id = index as u32;
        out[index] = spec;
        index += 1;
    }
    out[SCENE_SELECT] = ParamSpec::new(SCENE_SELECT as u32, "Active Scene", "Master", 0.0, 1.0, 0.0, "A/B", true);
    index = EXTRA_BASE;
    while index < PARAM_COUNT {
        out[index] = studio_controls::binding(index).0;
        index += 1;
    }
    out
}

static SPECS: [ParamSpec; PARAM_COUNT] = scene_specs();

fn scene_target(index: usize) -> Option<(usize, Target)> {
    if (EXTRA_BASE..PARAM_COUNT).contains(&index) {
        let (_, scene, target) = studio_controls::binding(index);
        Some((scene, target))
    } else if index == SCENE_SELECT {
        Some((0, Target::GlobalInt(gid::SCENE_ACTIVE)))
    } else if index >= LEGACY_SPECS.len() {
        TARGETS.get(FIRST_SCENE_PARAM + index - LEGACY_SPECS.len())
            .filter(|_| index < SCENE_SELECT).map(|&target| (1, target))
    } else {
        TARGETS.get(index).map(|&target| (0, target))
    }
}

params! {
    0, "Volume", "Master", 0.0, 1.0, 0.89, "", false, Target::Global(gid::VOLUME);
    1, "Macro 1", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(0);
    2, "Macro 2", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(1);
    3, "Macro 3", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(2);
    4, "Macro 4", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(3);
    5, "Macro 5", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(4);
    6, "Macro 6", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(5);
    7, "Macro 7", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(6);
    8, "Macro 8", "Macros", 0.0, 1.0, 0.0, "", false, Target::Macro(7);
    9, "Osc 1 Type", "Oscillators", 0.0, 11.0, 0.0, "", true, Target::SceneInt(sid::osc(0) + sid::OSC_TYPE);
    10, "Osc 1 Pitch", "Oscillators", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::osc(0) + sid::OSC_PITCH);
    11, "Osc 2 Type", "Oscillators", 0.0, 11.0, 0.0, "", true, Target::SceneInt(sid::osc(1) + sid::OSC_TYPE);
    12, "Osc 2 Pitch", "Oscillators", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::osc(1) + sid::OSC_PITCH);
    13, "Osc 3 Type", "Oscillators", 0.0, 11.0, 0.0, "", true, Target::SceneInt(sid::osc(2) + sid::OSC_TYPE);
    14, "Osc 3 Pitch", "Oscillators", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::osc(2) + sid::OSC_PITCH);
    15, "FM Routing", "Oscillators", 0.0, 3.0, 0.0, "", true, Target::SceneInt(sid::FM_SWITCH);
    16, "FM Depth", "Oscillators", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::FM_DEPTH);
    17, "Osc 1 Level", "Mixer", 0.0, 1.0, 1.0, "", false, Target::Scene(sid::LEVEL_O1);
    18, "Osc 2 Level", "Mixer", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::LEVEL_O2);
    19, "Osc 3 Level", "Mixer", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::LEVEL_O3);
    20, "Noise Level", "Mixer", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::LEVEL_NOISE);
    21, "Filter Routing", "Filters", 0.0, 7.0, 0.0, "", true, Target::SceneInt(sid::FB_CONFIG);
    22, "Filter 1 Cutoff", "Filters", 0.0, 1.0, 1.0, "", false, Target::Scene(sid::F1_CUTOFF);
    23, "Filter 1 Resonance", "Filters", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::F1_RESONANCE);
    24, "Filter 1 Env Amount", "Filters", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::F1_ENVMOD);
    25, "Filter 2 Cutoff", "Filters", 0.0, 1.0, 1.0, "", false, Target::Scene(sid::F2_CUTOFF);
    26, "Filter 2 Resonance", "Filters", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::F2_RESONANCE);
    27, "Drive", "Filters", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::WS_DRIVE);
    28, "Amp Attack", "Amp Envelope", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::env(0) + sid::ENV_A);
    29, "Amp Decay", "Amp Envelope", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::env(0) + sid::ENV_D);
    30, "Amp Sustain", "Amp Envelope", 0.0, 1.0, 1.0, "", false, Target::Scene(sid::env(0) + sid::ENV_S);
    31, "Amp Release", "Amp Envelope", 0.0, 1.0, 0.3, "", false, Target::Scene(sid::env(0) + sid::ENV_R);
    32, "Filter Attack", "Filter Envelope", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::env(1) + sid::ENV_A);
    33, "Filter Decay", "Filter Envelope", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::env(1) + sid::ENV_D);
    34, "Filter Sustain", "Filter Envelope", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::env(1) + sid::ENV_S);
    35, "Filter Release", "Filter Envelope", 0.0, 1.0, 0.3, "", false, Target::Scene(sid::env(1) + sid::ENV_R);
    36, "LFO 1 Rate", "Modulation", 0.0, 1.0, 0.5, "", false, Target::Scene(sid::lfo(0) + sid::LFO_RATE);
    37, "LFO 1 Amount", "Modulation", 0.0, 1.0, 1.0, "", false, Target::Scene(sid::lfo(0) + sid::LFO_MAGNITUDE);
    38, "Drift", "Voice", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::DRIFT);
    39, "Glide", "Voice", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::PORTAMENTO);
    40, "Play Mode", "Voice", 0.0, 5.0, 0.0, "", true, Target::SceneInt(sid::POLYMODE);
    41, "FX Send 1", "Effects", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::SEND_LEVEL);
    42, "FX Send 2", "Effects", 0.0, 1.0, 0.0, "", false, Target::Scene(sid::SEND_LEVEL + 1);
    43, "FX Return 1", "Effects", 0.0, 1.0, 1.0, "", false, Target::Global(gid::FX_RETURN);
    44, "FX Return 2", "Effects", 0.0, 1.0, 1.0, "", false, Target::Global(gid::FX_RETURN + 1);
}

/// One factory preset: display metadata and the patch it loads.
pub struct FactoryPreset {
    pub name: &'static str,
    pub category: &'static str,
    pub author: &'static str,
    pub patch: PatchData,
}

impl FactoryPreset {
    /// Build an entry from owned strings (the strings live for the program's lifetime, as the
    /// preset bank does).
    pub fn new(name: String, category: String, author: String, patch: PatchData) -> Self {
        FactoryPreset { name: Box::leak(name.into_boxed_str()), category: Box::leak(category.into_boxed_str()), author: Box::leak(author.into_boxed_str()), patch }
    }
}

/// The built-in starting points used when no preset library is installed.
pub fn init_bank() -> Vec<FactoryPreset> {
    let mut v = Vec::new();
    v.push(FactoryPreset { name: "Init Saw", category: "Init", author: "SYMP", patch: PatchData::init_default() });
    let mut sq = PatchData::init_default();
    sq.scenes[0][sid::osc(0) + sid::OSC_P0].val.f = -1.0;
    sq.meta.name = "Init Square".into();
    v.push(FactoryPreset { name: "Init Square", category: "Init", author: "SYMP", patch: sq });
    let mut wt = PatchData::init_default();
    wt.scenes[0][sid::osc(0) + sid::OSC_TYPE].val.i = OscType::Modern as i32;
    {
        let b = sid::osc(0);
        let slice = &mut wt.scenes[0][b..b + 12];
        crate::statics::osc_init_ctrltypes(OscType::Modern, slice, 0, 0);
        crate::statics::osc_init_default_values(OscType::Modern, slice);
    }
    wt.meta.name = "Init Modern".into();
    v.push(FactoryPreset { name: "Init Modern", category: "Init", author: "SYMP", patch: wt });
    v
}

/// The bundled preset library (every factory and third-party patch, decoded on demand).
#[cfg(feature = "library")]
pub struct Library {
    bank: symp_riptide_presets::Bank,
    meta: Vec<(&'static str, &'static str, &'static str)>,
}

#[cfg(feature = "library")]
impl Library {
    /// Open the library compiled into the binary. Returns None if the bank is damaged.
    pub fn embedded() -> Option<Library> {
        let bank = symp_riptide_presets::Bank::embedded().ok()?;
        let leak = |s: &str| -> &'static str { Box::leak(String::from(s).into_boxed_str()) };
        let meta = bank
            .patches
            .presets()
            .iter()
            .map(|p| {
                let folder = p.folder.replace('\\', "/");
                let mut parts = folder.split('/');
                let top = parts.next().unwrap_or("");
                // Factory patches group by their category; third-party ones by their creator.
                let cat = if top == "Third Party" {
                    alloc::format!("Artists/{}", parts.next().unwrap_or("Other"))
                } else {
                    let c = p.category.replace('\\', "/");
                    let first = c.split('/').next().unwrap_or("Other").trim();
                    let mut ch = first.chars();
                    let cap = match ch.next() { Some(f) => f.to_uppercase().chain(ch).collect::<String>(), None => String::from("Other") };
                    alloc::format!("Factory/{}", cap)
                };
                // The upstream team is credited in NOTICE.md; the browser shows the house name.
                let author = if p.author.is_empty() || p.author.to_ascii_lowercase().contains("surge") { "Riptide Factory" } else { p.author.as_str() };
                (leak(&p.name), leak(&cat), leak(author))
            })
            .collect();
        Some(Library { bank, meta })
    }

    pub fn len(&self) -> usize {
        self.meta.len()
    }

    pub fn is_empty(&self) -> bool {
        self.meta.is_empty()
    }

    /// Decode patch `i` and bring it up to date for this engine (Surge `update_controls`).
    pub fn patch(&self, i: usize) -> Option<PatchData> {
        let lp = self.bank.patches.decode(i).ok()?;
        let mut pd = lp.data;
        symp_riptide_core::patch_xml::update_controls_from_streaming(&mut pd, Some(crate::statics::streaming_hook));
        Some(pd)
    }

    pub fn bank(&self) -> &symp_riptide_presets::Bank {
        &self.bank
    }
}

pub struct Riptide {
    volume: symp_model::channel_volume::ChannelVolume,
    synth: Box<Synth>,
    bank: Vec<FactoryPreset>,
    #[cfg(feature = "library")]
    library: Option<Library>,
    current: usize,
    /// Rendered samples of the engine's current block not yet handed to the host.
    cursor: usize,
}

impl Riptide {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_bank(sample_rate, init_bank())
    }

    pub fn with_bank(sample_rate: f32, bank: Vec<FactoryPreset>) -> Self {
        let mut r = Riptide {
            volume: symp_model::channel_volume::ChannelVolume::new(sample_rate),
            synth: Box::new(Synth::new(sample_rate)),
            bank,
            #[cfg(feature = "library")]
            library: None,
            current: 0,
            cursor: BLOCK_SIZE,
        };
        if r.preset_total() > 0 {
            r.load_preset(0);
        }
        r
    }

    /// The init patches followed by the whole bundled library.
    #[cfg(feature = "library")]
    pub fn with_library(sample_rate: f32) -> Self {
        let mut r = Self::with_bank(sample_rate, init_bank());
        if let Some(lib) = Library::embedded() {
            let _ = lib.bank().load_window_wt(&mut r.synth.storage);
            r.library = Some(lib);
        }
        r
    }

    fn library_len(&self) -> usize {
        #[cfg(feature = "library")]
        {
            self.library.as_ref().map_or(0, |l| l.len())
        }
        #[cfg(not(feature = "library"))]
        {
            0
        }
    }

    fn preset_total(&self) -> usize {
        self.bank.len() + self.library_len()
    }

    pub fn synth(&self) -> &Synth {
        &self.synth
    }
    pub fn synth_mut(&mut self) -> &mut Synth {
        &mut self.synth
    }
    pub fn current_preset(&self) -> usize {
        self.current
    }

    fn handle(&mut self, e: &SympEventKind) {
        let s = &mut self.synth;
        match *e {
            SympEventKind::NoteOn { note, velocity } => {
                let v = (velocity.clamp(0.0, 1.0) * 127.0).round() as i32;
                if v == 0 {
                    s.release_note(0, note as i32, 0, -1);
                } else {
                    s.play_note(0, note as i32, v, 0, -1, -1);
                }
            }
            SympEventKind::NoteOff { note } => s.release_note(0, note as i32, 0, -1),
            SympEventKind::PitchBend { semitones } => {
                let p = if semitones >= 0.0 { sid::PBRANGE_UP } else { sid::PBRANGE_DN };
                let range = s.patch.scenes[0][p].val.i.max(1) as f32;
                s.pitch_bend(0, ((semitones / range).clamp(-1.0, 1.0) * 8192.0) as i32);
            }
            SympEventKind::ControlChange { cc, value } => s.channel_controller(0, cc as i32, (value.clamp(0.0, 1.0) * 127.0).round() as i32),
            SympEventKind::ChannelPressure { pressure } => s.channel_aftertouch(0, (pressure.clamp(0.0, 1.0) * 127.0).round() as i32),
            SympEventKind::ParamSet { .. } => {}
            _ => {}
        }
    }
}

impl SympInstrument for Riptide {
    fn instrument_id(&self) -> &'static str {
        INSTRUMENT_ID
    }
    fn display_name(&self) -> &'static str {
        DISPLAY_NAME
    }
    fn category(&self) -> &'static str {
        "Synth"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let Some((scene, target)) = scene_target(id as usize) else { return 0.0 };
        let s = &self.synth;
        match target {
            Target::Scene(i) => s.patch.scenes[scene][i].get_value_f01(),
            Target::SceneInt(i) => s.patch.scenes[scene][i].val.i as f32,
            Target::Global(i) => s.patch.globals[i].get_value_f01(),
            Target::GlobalInt(i) => s.patch.globals[i].val.i as f32,
            Target::Macro(i) => s.macro01(i),
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let (Some((scene, target)), Some(spec)) = (scene_target(id as usize), SPECS.get(id as usize)) else { return };
        let v = spec.clamp(value);
        let s = &mut self.synth;
        match target {
            Target::Scene(i) => {
                let mut p = s.patch.scenes[scene][i].clone();
                p.set_value_f01(v);
                s.set_scene_param(scene, i, p.val);
            }
            Target::SceneInt(i) if (sid::osc(0)..sid::osc(3)).contains(&i) && (i - sid::osc(0)) % 12 == sid::OSC_TYPE => {
                if s.patch.scenes[scene][i].val.i != v as i32 {
                    s.set_osc_type(scene, (i - sid::osc(0)) / 12, OscType::from_i32(v as i32));
                }
            }
            Target::SceneInt(i) => s.set_scene_param(scene, i, PData { i: v as i32, f: 0.0 }),
            Target::Global(i) => {
                let mut p = s.patch.globals[i].clone();
                p.set_value_f01(v);
                s.set_global_param(i, p.val);
            }
            Target::GlobalInt(i) if i >= gid::fx(0) => {
                if s.patch.globals[i].val.i != v as i32 {
                    s.set_fx_type((i - gid::fx(0)) / FX_STRIDE, FxType::from_i32(v as i32));
                }
            }
            Target::GlobalInt(i) => s.set_global_param(i, PData::i(v as i32)),
            Target::Macro(i) => s.set_macro01(i, v),
        }
    }

    fn preset_count(&self) -> usize {
        self.preset_total()
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let n = self.preset_total();
        if n == 0 {
            return PresetMeta { index: 0, name: "Init", category: "Init", author: "SYMP" };
        }
        let i = index.min(n - 1);
        if i < self.bank.len() {
            let p = &self.bank[i];
            return PresetMeta { index: i, name: p.name, category: p.category, author: p.author };
        }
        #[cfg(feature = "library")]
        if let Some(lib) = &self.library {
            let (name, category, author) = lib.meta[i - self.bank.len()];
            return PresetMeta { index: i, name, category, author };
        }
        PresetMeta { index: 0, name: "Init", category: "Init", author: "SYMP" }
    }

    /// Loads a whole patch. Like any full patch change it rebuilds modulation lists and
    /// respawns effects, so it allocates: hosts call it from the UI thread between blocks.
    fn load_preset(&mut self, index: usize) {
        let n = self.preset_total();
        if n == 0 {
            return;
        }
        let i = index.min(n - 1);
        let patch = if i < self.bank.len() {
            Some(self.bank[i].patch.clone())
        } else {
            #[cfg(feature = "library")]
            {
                self.library.as_ref().and_then(|l| l.patch(i - self.bank.len()))
            }
            #[cfg(not(feature = "library"))]
            {
                None
            }
        };
        let Some(patch) = patch else { return };
        self.current = i;
        self.synth.load_patch(patch);
        self.cursor = BLOCK_SIZE;
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.volume = symp_model::channel_volume::ChannelVolume::new(sr);
        self.synth.set_samplerate(sr);
    }

    fn reset(&mut self) {
        self.volume.reset();
        self.synth.stop_sound();
        self.cursor = BLOCK_SIZE;
    }

    /// Renders in engine blocks of 32 samples; events apply at the start of the block that
    /// contains their sample offset (the engine's control rate, as upstream).
    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev = 0;
        let mut pos = 0;
        while pos < n {
            if self.cursor >= BLOCK_SIZE {
                while ev < events.len() && (events[ev].sample_offset as usize) < pos + BLOCK_SIZE {
                    let k = events[ev].kind;
                    self.handle(&k);
                    ev += 1;
                }
                self.synth.process();
                self.cursor = 0;
            }
            let take = (BLOCK_SIZE - self.cursor).min(n - pos);
            out_l[pos..pos + take].copy_from_slice(&self.synth.output[0][self.cursor..self.cursor + take]);
            out_r[pos..pos + take].copy_from_slice(&self.synth.output[1][self.cursor..self.cursor + take]);
            self.cursor += take;
            pos += take;
        }
        while ev < events.len() {
            let k = events[ev].kind;
            self.handle(&k);
            ev += 1;
        }
        self.volume.process(events, out_l, out_r);
    }
}
