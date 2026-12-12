// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-wide constants (Surge `globals.h` / `SurgeStorage.h`).
pub const BLOCK_SIZE: usize = 32;
pub const OSC_OVERSAMPLING: usize = 2;
pub const BLOCK_SIZE_OS: usize = OSC_OVERSAMPLING * BLOCK_SIZE;
pub const BLOCK_SIZE_QUAD: usize = BLOCK_SIZE >> 2;
pub const BLOCK_SIZE_OS_QUAD: usize = BLOCK_SIZE_OS >> 2;
pub const OB_LENGTH: usize = BLOCK_SIZE_OS << 1;
pub const BLOCK_SIZE_INV: f32 = 1.0 / BLOCK_SIZE as f32;
pub const BLOCK_SIZE_OS_INV: f32 = 1.0 / BLOCK_SIZE_OS as f32;
pub const MAX_VOICES: usize = 64;
pub const MAX_UNISON: usize = 16;
pub const DEFAULT_POLYLIMIT: i32 = 16;
pub const N_OSCS: usize = 3;
pub const N_LFOS_VOICE: usize = 6;
pub const N_LFOS_SCENE: usize = 6;
pub const N_LFOS: usize = N_LFOS_VOICE + N_LFOS_SCENE;
pub const N_OSC_PARAMS: usize = 7;
pub const N_EGS: usize = 2;
pub const N_FX_PARAMS: usize = 12;
pub const N_FX_SLOTS: usize = 16;
pub const N_FX_CHAINS: usize = 4;
pub const N_FX_PER_CHAIN: usize = 4;
pub const N_SEND_SLOTS: usize = 4;
pub const FIRIPOL_M: usize = 256;
pub const FIRIPOL_M_BITS: usize = 8;
pub const FIRIPOL_N: usize = 12;
pub const FIROFFSET: usize = FIRIPOL_N >> 1;
pub const FIRIPOL_I16_N: usize = 8;
pub const FIROFFSET_I16: usize = FIRIPOL_I16_N >> 1;
pub const FF_REVISION: i32 = 31;
pub const N_SCENE_PARAMS: usize = 273;
pub const N_GLOBAL_PARAMS: usize = 11 + N_FX_SLOTS * (N_FX_PARAMS + 1);
pub const N_GLOBAL_POSTPARAMS: usize = 1;
pub const N_TOTAL_PARAMS: usize = N_GLOBAL_PARAMS + 2 * N_SCENE_PARAMS + N_GLOBAL_POSTPARAMS;
pub const N_SCENES: usize = 2;
pub const N_FILTERUNITS_PER_SCENE: usize = 2;
pub const N_MAX_FILTER_SUBTYPES: usize = 16;
pub const N_CUSTOMCONTROLLERS: usize = 8;
pub const N_STEPSEQSTEPS: usize = 16;
pub const MAX_MSEGS: usize = 256;
pub const MIDI_0_FREQ: f64 = 8.17579891564371; // 440 * 2^(-69/12)
pub const TUNING_TABLE_SIZE: usize = 512;

/// Oscillator algorithms (Surge `osc_type`; ids are patch-stable).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscType { Classic = 0, Sine, Wavetable, ShNoise, AudioInput, Fm3, Fm2, Window, Modern, String, Twist, Alias }
pub const N_OSC_TYPES: usize = 12;
impl OscType {
    pub fn from_i32(i: i32) -> OscType {
        use OscType::*;
        [Classic, Sine, Wavetable, ShNoise, AudioInput, Fm3, Fm2, Window, Modern, String, Twist, Alias]
            [i.clamp(0, 11) as usize]
    }
}

/// Effect algorithms (Surge `fx_type`; ids are patch-stable).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxType {
    Off = 0, Delay, Reverb, Phaser, RotarySpeaker, Distortion, Eq, FreqShift, Conditioner, Chorus4,
    Vocoder, Reverb2, Flanger, RingMod, Airwindows, Neuron, Geq11, Resonator, Chow, Exciter,
    Ensemble, Combulator, Nimbus, Tape, Treemonster, Waveshaper, MsTool, SpringReverb, Bonsai,
    AudioInput, FloatyDelay, Convolution,
}
pub const N_FX_TYPES: usize = 32;
impl FxType {
    pub fn from_i32(i: i32) -> FxType {
        if i < 0 || i as usize >= N_FX_TYPES { return FxType::Off; }
        // SAFETY: repr(i32), contiguous 0..N_FX_TYPES
        unsafe { core::mem::transmute::<i32, FxType>(i) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum SceneMode { Single = 0, Split, Dual, ChSplit }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum PlayMode { Poly = 0, Mono, MonoSt, MonoFp, MonoStFp, Latch }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum FilterConfig { Serial1 = 0, Serial2, Serial3, Dual1, Dual2, Stereo, Ring, Wide }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum FmRouting { Off = 0, M2to1, M3to2to1, M2and3to1 }
/// LFO shapes (Surge `lfo_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum LfoType { Sine = 0, Tri, Square, Ramp, Noise, Snh, Envelope, StepSeq, Mseg, Formula }
