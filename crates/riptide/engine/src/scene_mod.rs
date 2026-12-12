// SPDX-License-Identifier: GPL-3.0-or-later
//! Scene-level modulation sources and the modulation routing lists: the parts of Surge XT
//! `SurgeSceneStorage::modsources`, `modulation_scene/_voice` and `SurgePatch::modulation_global`
//! (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team).
use alloc::vec::Vec;

use crate::modulators::controller::{ms, AlternateModulationSource, ControllerModulationSource, MacroModulationSource, RandomModulationSource, SmoothingMode};
use crate::modulators::lfo::LfoModulationSource;
use symp_riptide_core::consts::{N_CUSTOMCONTROLLERS, N_LFOS_SCENE, N_LFOS_VOICE};
use symp_riptide_core::storage::Storage;

/// One modulation routing (Surge `ModulationRouting`). `depth` is in the destination's
/// parameter units, as Surge stores it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Routing {
    pub src: i32,
    pub src_index: usize,
    pub src_scene: usize,
    pub dst: usize,
    pub depth: f32,
    pub muted: bool,
}

impl Routing {
    #[inline]
    pub fn gain(&self) -> f32 {
        self.depth * (1.0 - self.muted as i32 as f32)
    }
}

/// The three routing lists Surge splits a patch's routings into.
#[derive(Clone, Debug, Default)]
pub struct ModLists {
    /// Per scene: routings from voice-level sources to scene params (applied per voice).
    pub voice: [Vec<Routing>; 2],
    /// Per scene: routings from scene-level sources to scene params (applied to `scenedata`).
    pub scene: [Vec<Routing>; 2],
    /// Routings to global params (FX, volume).
    pub global: Vec<Routing>,
}

/// Macros: one set shared by both scenes (Surge points scene B's `ms_ctrl*` at scene A's).
pub struct Macros {
    pub m: [MacroModulationSource; N_CUSTOMCONTROLLERS],
}

impl Macros {
    pub fn new(mode: SmoothingMode, storage: &Storage) -> Self {
        let mut m: [MacroModulationSource; N_CUSTOMCONTROLLERS] = core::array::from_fn(|_| MacroModulationSource::new(mode));
        for x in m.iter_mut() {
            x.set_samplerate(storage.samplerate, storage.samplerate_inv);
        }
        Macros { m }
    }
}

/// Per-scene modulation sources (everything in `scene.modsources` that is not per voice).
pub struct SceneMod {
    pub modwheel: ControllerModulationSource<1>,
    pub breath: ControllerModulationSource<1>,
    pub expression: ControllerModulationSource<1>,
    pub sustain: ControllerModulationSource<1>,
    pub aftertouch: ControllerModulationSource<1>,
    pub pitchbend: ControllerModulationSource<1>,
    pub lowest_key: ControllerModulationSource<1>,
    pub highest_key: ControllerModulationSource<1>,
    pub latest_key: ControllerModulationSource<1>,
    pub random_bipolar: RandomModulationSource,
    pub random_unipolar: RandomModulationSource,
    pub alternate_bipolar: AlternateModulationSource,
    pub alternate_unipolar: AlternateModulationSource,
    pub slfo: [LfoModulationSource; N_LFOS_SCENE],
    /// Surge `modsource_doprocess`.
    pub doprocess: [bool; ms::COUNT],
}

impl SceneMod {
    pub fn new(storage: &Storage, mode: SmoothingMode) -> Self {
        let mk = || {
            let mut c = ControllerModulationSource::<1>::new(mode);
            c.set_samplerate(storage.samplerate, storage.samplerate_inv);
            c
        };
        let mut s = SceneMod {
            modwheel: mk(),
            breath: mk(),
            expression: mk(),
            sustain: mk(),
            aftertouch: mk(),
            pitchbend: mk(),
            lowest_key: mk(),
            highest_key: mk(),
            latest_key: mk(),
            random_bipolar: RandomModulationSource::new(true, storage.rand_u32()),
            random_unipolar: RandomModulationSource::new(false, storage.rand_u32()),
            alternate_bipolar: AlternateModulationSource::new(true),
            alternate_unipolar: AlternateModulationSource::new(false),
            slfo: core::array::from_fn(|l| LfoModulationSource::new(storage, N_LFOS_VOICE + l, false)),
            doprocess: [false; ms::COUNT],
        };
        s.lowest_key.init(0, 0.0);
        s.highest_key.init(0, 0.0);
        s.latest_key.init(0, 0.0);
        s
    }

    pub fn set_samplerate(&mut self, storage: &Storage) {
        for c in [
            &mut self.modwheel,
            &mut self.breath,
            &mut self.expression,
            &mut self.sustain,
            &mut self.aftertouch,
            &mut self.pitchbend,
            &mut self.lowest_key,
            &mut self.highest_key,
            &mut self.latest_key,
        ] {
            c.set_samplerate(storage.samplerate, storage.samplerate_inv);
        }
    }

    /// Output of a scene-level source (Surge `scene.modsources[src]->get_output(idx)`); `None`
    /// for sources that only exist per voice.
    pub fn get_output(&self, src: i32, idx: usize, macros: &Macros) -> Option<f32> {
        Some(match src {
            ms::MODWHEEL => self.modwheel.get_output(0),
            ms::BREATH => self.breath.get_output(0),
            ms::EXPRESSION => self.expression.get_output(0),
            ms::SUSTAIN => self.sustain.get_output(0),
            ms::AFTERTOUCH => self.aftertouch.get_output(0),
            ms::PITCHBEND => self.pitchbend.get_output(0),
            ms::LOWEST_KEY => self.lowest_key.get_output(0),
            ms::HIGHEST_KEY => self.highest_key.get_output(0),
            ms::LATEST_KEY => self.latest_key.get_output(0),
            ms::RANDOM_BIPOLAR => self.random_bipolar.get_output(idx),
            ms::RANDOM_UNIPOLAR => self.random_unipolar.get_output(idx),
            ms::ALTERNATE_BIPOLAR => self.alternate_bipolar.output,
            ms::ALTERNATE_UNIPOLAR => self.alternate_unipolar.output,
            s if (ms::SLFO1..=ms::SLFO6).contains(&s) => self.slfo[(s - ms::SLFO1) as usize].get_output(idx),
            s if (ms::CTRL1..=ms::CTRL8).contains(&s) => macros.m[(s - ms::CTRL1) as usize].get_output(),
            _ => return None,
        })
    }
}
