// SPDX-License-Identifier: GPL-3.0-or-later
//! Controller / macro / random / alternate modulation sources and the modulation source list:
//! port of Surge XT `ModulationSource.h` (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team;
//! 2004-2018 Vember Audio).
use symp_riptide_core::bb::rng::SurgeRng;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Surge `modsources` (patch-stable ids).
pub mod ms {
    pub const ORIGINAL: i32 = 0;
    pub const VELOCITY: i32 = 1;
    pub const KEYTRACK: i32 = 2;
    pub const POLYAFTERTOUCH: i32 = 3;
    pub const AFTERTOUCH: i32 = 4;
    pub const PITCHBEND: i32 = 5;
    pub const MODWHEEL: i32 = 6;
    pub const CTRL1: i32 = 7;
    pub const CTRL8: i32 = 14;
    pub const AMPEG: i32 = 15;
    pub const FILTEREG: i32 = 16;
    pub const LFO1: i32 = 17;
    pub const LFO6: i32 = 22;
    pub const SLFO1: i32 = 23;
    pub const SLFO6: i32 = 28;
    pub const TIMBRE: i32 = 29;
    pub const RELEASEVELOCITY: i32 = 30;
    pub const RANDOM_BIPOLAR: i32 = 31;
    pub const RANDOM_UNIPOLAR: i32 = 32;
    pub const ALTERNATE_BIPOLAR: i32 = 33;
    pub const ALTERNATE_UNIPOLAR: i32 = 34;
    pub const BREATH: i32 = 35;
    pub const EXPRESSION: i32 = 36;
    pub const SUSTAIN: i32 = 37;
    pub const LOWEST_KEY: i32 = 38;
    pub const HIGHEST_KEY: i32 = 39;
    pub const LATEST_KEY: i32 = 40;
    pub const COUNT: usize = 41;

    /// Patch/display tags (Surge `modsource_names_tag`).
    pub const TAGS: [&str; COUNT] = [
        "off", "vel", "keytrk", "pat", "at", "pb", "mw", "macro_1", "macro_2", "macro_3", "macro_4",
        "macro_5", "macro_6", "macro_7", "macro_8", "aeg", "feg", "vlfo_1", "vlfo_2", "vlfo_3",
        "vlfo_4", "vlfo_5", "vlfo_6", "slfo_1", "slfo_2", "slfo_3", "slfo_4", "slfo_5", "slfo_6",
        "timbre", "rel_vel", "rand_bi", "rand_uni", "alt_bi", "alt_uni", "breath", "expr", "sus",
        "lowest_key", "highest_key", "latest_key",
    ];

    pub const NAMES: [&str; COUNT] = [
        "Off", "Velocity", "Keytrack", "Polyphonic Aftertouch", "Channel Aftertouch", "Pitch Bend",
        "Modwheel", "Macro 1", "Macro 2", "Macro 3", "Macro 4", "Macro 5", "Macro 6", "Macro 7",
        "Macro 8", "Amp EG", "Filter EG", "Voice LFO 1", "Voice LFO 2", "Voice LFO 3",
        "Voice LFO 4", "Voice LFO 5", "Voice LFO 6", "Scene LFO 1", "Scene LFO 2", "Scene LFO 3",
        "Scene LFO 4", "Scene LFO 5", "Scene LFO 6", "Timbre", "Release Velocity",
        "Random Bipolar", "Random Unipolar", "Alternate Bipolar", "Alternate Unipolar", "Breath",
        "Expression", "Sustain Pedal", "Lowest Key", "Highest Key", "Latest Key",
    ];

    /// Surge `isScenelevel`.
    pub fn is_scene_level(m: i32) -> bool {
        ((m <= CTRL8 || (SLFO1..=SLFO6).contains(&m))
            && m != VELOCITY
            && m != KEYTRACK
            && m != POLYAFTERTOUCH
            && m != RELEASEVELOCITY)
            || (BREATH..=LATEST_KEY).contains(&m)
    }
    pub fn can_modulate_monophonic_target(m: i32) -> bool {
        is_scene_level(m) || m == AFTERTOUCH
    }
    pub fn is_distinct_per_scene(m: i32) -> bool {
        (LFO1..=SLFO6).contains(&m) || m == AMPEG || m == FILTEREG || (LOWEST_KEY..=LATEST_KEY).contains(&m)
    }
    pub fn is_custom_controller(m: i32) -> bool {
        (CTRL1..=CTRL8).contains(&m)
    }
    pub fn is_envelope(m: i32) -> bool {
        m == AMPEG || m == FILTEREG
    }
    pub fn is_lfo(m: i32) -> bool {
        (LFO1..=SLFO6).contains(&m)
    }
    pub fn can_modulate_modulators(m: i32) -> bool {
        m != AMPEG && m != FILTEREG
    }
    pub fn is_voice_modulator(m: i32) -> bool {
        !(SLFO1..=SLFO6).contains(&m)
    }
    pub fn can_modulate_voice_modulators(m: i32) -> bool {
        m <= CTRL8 || m == TIMBRE
    }
}

/// Surge `Modulator::SmoothingMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmoothingMode {
    Legacy = -1,
    SlowExp = 0,
    FastExp = 1,
    FastLine = 2,
    Direct = 3,
}

/// Surge `ControllerModulationSourceVector<N>`.
#[derive(Clone, Debug)]
pub struct ControllerModulationSource<const N: usize = 1> {
    pub smoothing_mode: SmoothingMode,
    pub target: [f32; N],
    pub startingpoint: [f32; N],
    pub value: [f32; N],
    pub changed: [bool; N],
    pub bipolar: bool,
    pub id: i32,
    samplerate: f32,
    samplerate_inv: f32,
}

impl<const N: usize> ControllerModulationSource<N> {
    pub fn new(mode: SmoothingMode) -> Self {
        ControllerModulationSource {
            smoothing_mode: mode,
            target: [0.0; N],
            startingpoint: [0.0; N],
            value: [0.0; N],
            changed: [true; N],
            bipolar: false,
            id: -1,
            samplerate: 48000.0,
            samplerate_inv: 1.0 / 48000.0,
        }
    }
    pub fn set_samplerate(&mut self, sr: f32, sri: f32) {
        self.samplerate = sr;
        self.samplerate_inv = sri;
    }
    pub fn set_target(&mut self, idx: usize, f: f32) {
        self.target[idx] = f;
        self.startingpoint[idx] = self.value[idx];
        self.changed[idx] = true;
    }
    pub fn init(&mut self, idx: usize, f: f32) {
        self.target[idx] = f;
        self.value[idx] = f;
        self.startingpoint[idx] = f;
        self.changed[idx] = true;
    }
    pub fn set_target01(&mut self, idx: usize, f: f32, updatechanged: bool) {
        self.target[idx] = if self.bipolar { 2.0 * f - 1.0 } else { f };
        self.startingpoint[idx] = self.value[idx];
        if updatechanged {
            self.changed[idx] = true;
        }
    }
    #[inline]
    pub fn get_output(&self, which: usize) -> f32 {
        self.value[which]
    }
    pub fn get_output01(&self, i: usize) -> f32 {
        if self.bipolar { 0.5 + 0.5 * self.value[i] } else { self.value[i] }
    }
    pub fn get_target01(&self, idx: usize) -> f32 {
        if self.bipolar { 0.5 + 0.5 * self.target[idx] } else { self.target[idx] }
    }
    pub fn has_changed(&mut self, idx: usize, reset: bool) -> bool {
        if self.changed[idx] {
            if reset {
                self.changed[idx] = false;
            }
            return true;
        }
        false
    }
    pub fn reset(&mut self) {
        for idx in 0..N {
            self.target[idx] = 0.0;
            self.value[idx] = 0.0;
        }
        self.bipolar = false;
    }

    fn process_smoothing(&mut self, mode: SmoothingMode, sigma: f32) {
        for idx in 0..N {
            if matches!(mode, SmoothingMode::Legacy | SmoothingMode::SlowExp | SmoothingMode::FastExp) {
                let b = (self.target[idx] - self.value[idx]).abs();
                if b < sigma && mode != SmoothingMode::Legacy {
                    self.value[idx] = self.target[idx];
                } else {
                    let k = if mode == SmoothingMode::FastExp { 0.99 } else { 0.9 };
                    let a = (k * 44100.0 * self.samplerate_inv * b).clamp(0.0, 1.0);
                    self.value[idx] = (1.0 - a) * self.value[idx] + a * self.target[idx];
                }
                // Surge returns after the first lane here.
                return;
            }
            if mode == SmoothingMode::FastLine {
                let sampf = self.samplerate / 44100.0;
                let da = (self.target[idx] - self.startingpoint[idx]) / (50.0 * sampf);
                let b = self.target[idx] - self.value[idx];
                if b.abs() < da.abs() {
                    self.value[idx] = self.target[idx];
                } else {
                    self.value[idx] += da;
                }
            }
            if mode == SmoothingMode::Direct {
                self.value[idx] = self.target[idx];
            }
        }
    }

    pub fn process_block(&mut self) {
        let sigma = if self.smoothing_mode == SmoothingMode::FastExp { 0.005 } else { 0.0025 };
        self.process_smoothing(self.smoothing_mode, sigma);
    }

    pub fn process_block_until_close(&mut self, sigma: f32) -> bool {
        let sm = if self.smoothing_mode == SmoothingMode::Legacy { SmoothingMode::SlowExp } else { self.smoothing_mode };
        self.process_smoothing(sm, sigma);
        let mut res = true;
        for i in 0..N {
            if !res {
                break;
            }
            res &= self.value[i] != self.target[i];
        }
        res
    }
}

/// Surge `MacroModulationSource`: a controller plus a modulated offset ("underlyer").
#[derive(Clone, Debug)]
pub struct MacroModulationSource {
    pub ctrl: ControllerModulationSource<1>,
    pub modunderlyer: ControllerModulationSource<1>,
}

impl MacroModulationSource {
    pub fn new(mode: SmoothingMode) -> Self {
        let mut m = ControllerModulationSource::new(mode);
        m.init(0, 0.0);
        MacroModulationSource { ctrl: ControllerModulationSource::new(mode), modunderlyer: m }
    }
    pub fn set_samplerate(&mut self, sr: f32, sri: f32) {
        self.ctrl.set_samplerate(sr, sri);
        self.modunderlyer.set_samplerate(sr, sri);
    }
    #[inline]
    pub fn get_output(&self) -> f32 {
        self.ctrl.value[0] + self.modunderlyer.get_output(0)
    }
    pub fn get_output01(&self) -> f32 {
        let v = self.ctrl.value[0] + self.modunderlyer.value[0];
        if self.ctrl.bipolar { 0.5 + 0.5 * v } else { v }
    }
    pub fn set_modulation_depth(&mut self, d: f32) {
        self.modunderlyer.set_target(0, d);
    }
    pub fn process_block(&mut self) {
        self.modunderlyer.process_block();
        self.ctrl.process_block();
    }
    pub fn process_block_until_close(&mut self, sigma: f32) -> bool {
        self.modunderlyer.process_block_until_close(sigma);
        self.ctrl.process_block_until_close(sigma)
    }
}

/// Surge `RandomModulationSource`: new value per note-on; output 1 is gaussian.
#[derive(Clone, Debug)]
pub struct RandomModulationSource {
    pub output: [f32; 2],
    pub bipolar: bool,
    gen: SurgeRng,
}

impl RandomModulationSource {
    pub fn new(bipolar: bool, seed: u32) -> Self {
        RandomModulationSource { output: [0.0; 2], bipolar, gen: SurgeRng::new(seed.max(1)) }
    }
    /// Gaussian with sd 0.33 (Surge `normal_distribution(0, 0.33)`).
    fn norm(&self) -> f32 {
        // Box-Muller.
        let u1 = self.gen.unif01().max(1e-7);
        let u2 = self.gen.unif01();
        (-2.0 * u1.ln()).sqrt() * (2.0 * core::f32::consts::PI * u2).cos() * 0.33
    }
    pub fn attack(&mut self) {
        if self.bipolar {
            self.output[0] = self.gen.unifpm1();
            self.output[1] = limitpm1(self.norm());
        } else {
            self.output[0] = self.gen.unif01();
            self.output[1] = limit01(self.norm().abs());
        }
    }
    #[inline]
    pub fn get_output(&self, which: usize) -> f32 {
        self.output[which.min(1)]
    }
}

/// Surge `AlternateModulationSource`: flips between two values each note-on.
#[derive(Clone, Copy, Debug)]
pub struct AlternateModulationSource {
    pub output: f32,
    state: bool,
    nv: f32,
    pv: f32,
}

impl AlternateModulationSource {
    pub fn new(bipolar: bool) -> Self {
        AlternateModulationSource { output: 0.0, state: false, nv: if bipolar { -1.0 } else { 0.0 }, pv: 1.0 }
    }
    pub fn attack(&mut self) {
        self.output = if self.state { self.pv } else { self.nv };
        self.state = !self.state;
    }
}
