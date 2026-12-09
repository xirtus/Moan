// SPDX-License-Identifier: GPL-3.0-only
//! Project SYMP — Real-Time `#![no_std]` Neural-Physical DDSP Synthesizer (`SympDdspEngine`).
//!
//! Clean-room pure-Rust Differentiable Digital Signal Processing (DDSP) inference engine
//! combining a 64-harmonic anti-aliased additive oscillator bank, a 4-band filtered-noise
//! subtractive residual, and a compact fixed-size `4 -> 12 -> 16` control-rate MLP decoder
//! (`DdspMlpDecoder`) evaluated every 32 samples.
//!
//! Hard real-time & numerical invariants:
//! - `#![no_std]`-compatible, zero external crate dependencies, zero third-party trademarks.
//! - Strict zero heap allocations in `process()`, `set_param()`, `load_preset()`, and
//!   `parse_sympddsp_weights()`.
//! - Strict Nyquist clamping (`k * f0 < 0.45 * sr`) with smooth upper-band taper so high notes
//!   never alias.
//! - Sample-rate invariant across 44.1 / 48 / 96 kHz, bit-deterministic, finite output (`|y| <= 1.0`).

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};

use core::f32::consts::{PI, TAU};

use symp_model::{
    midi_note_to_hz, ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument,
};

use crate::primitives::{Adaa1Tanh, CytomicSvf, SrDcBlocker, SvfMode};
use crate::rng::DetRng;
use crate::smoother::Smoother;
use crate::space::{soft_limit, FdnSpace};

// ============================================================================
// Architecture Constants
// ============================================================================

/// Number of partials in the anti-aliased additive oscillator bank.
pub const DDSP_HARMONICS: usize = 64;
/// Maximum simultaneous voices (supports mono/legato soloists and 8-voice polyphony).
pub const DDSP_MAX_VOICES: usize = 8;
/// Number of parallel `CytomicSvf` bands in the filtered-noise residual bank.
pub const DDSP_NOISE_BANDS: usize = 4;
/// Control-rate evaluation stride (samples per MLP inference tick).
pub const DDSP_CONTROL_STRIDE: usize = 32;

/// MLP input dimension: `(pitch_norm, loudness, expression, brightness)`.
pub const DDSP_MLP_IN: usize = 4;
/// MLP hidden layer width (`tanh` activation).
pub const DDSP_MLP_HIDDEN: usize = 12;
/// MLP output dimension (`sigmoid` activation): 8 harmonic bands + 4 spectral controls + 4 noise bands.
pub const DDSP_MLP_OUT: usize = 16;

/// Number of automatable VST/CLAP parameters exposed by `SympDdspEngine`.
pub const DDSP_PARAM_COUNT: usize = 14;
/// Number of curated factory presets.
pub const DDSP_PRESET_COUNT: usize = 12;

/// Binary `.sympddsp` magic header bytes.
pub const SYMPDDSP_MAGIC: [u8; 4] = *b"SDDS";
/// Binary `.sympddsp` format version.
pub const SYMPDDSP_VERSION: u16 = 1;
/// Total number of `f32` parameters in `DdspMlpWeights` (`4*12 + 12 + 12*16 + 16 = 268`).
pub const SYMPDDSP_FLOAT_COUNT: usize =
    DDSP_MLP_HIDDEN * DDSP_MLP_IN + DDSP_MLP_HIDDEN + DDSP_MLP_OUT * DDSP_MLP_HIDDEN + DDSP_MLP_OUT;
/// Exact byte length of a serialized `.sympddsp` weight blob (`12 + 268 * 4 = 1084` bytes).
pub const SYMPDDSP_BYTE_LEN: usize = 12 + SYMPDDSP_FLOAT_COUNT * 4;

/// Strict Nyquist ceiling ratio for additive partials (`k * f0 < 0.45 * sr`).
const NYQUIST_CLAMP_RATIO: f32 = 0.45;
/// Smooth anti-aliasing taper band width below `NYQUIST_CLAMP_RATIO`.
const NYQUIST_TAPER_START: f32 = 0.40;

// ============================================================================
// Sample-Rate-Invariant Helpers
// ============================================================================

#[inline]
fn sr_decay(tau_s: f32, fs: f32) -> f32 {
    (-1.0 / (tau_s.max(1e-5) * fs.max(8000.0))).exp()
}

#[inline]
fn fast_sigmoid(x: f32) -> f32 {
    let z = x.clamp(-12.0, 12.0);
    1.0 / (1.0 + (-z).exp())
}

#[inline]
fn logit(p: f32) -> f32 {
    let c = p.clamp(0.015, 0.985);
    (c / (1.0 - c)).ln()
}

// ============================================================================
// Compact #![no_std] Control-Rate MLP Decoder & `.sympddsp` Binary Format
// ============================================================================

/// Error returned by [`parse_sympddsp_weights`] when validating external `.sympddsp` weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdspWeightError {
    /// Slice length does not match [`SYMPDDSP_BYTE_LEN`].
    InvalidLength,
    /// Leading 4-byte magic does not equal `b"SDDS"`.
    InvalidMagic,
    /// Format version is unsupported.
    UnsupportedVersion(u16),
    /// Embedded `(in, hidden, out)` topology does not match `(4, 12, 16)`.
    DimensionMismatch,
    /// At least one weight is `NaN`, infinite, or outside `[-128.0, 128.0]`.
    NonFiniteWeight,
}

/// Fixed-size neural control weights for the `4 -> 12 -> 16` DDSP MLP decoder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DdspMlpWeights {
    pub w1: [[f32; DDSP_MLP_IN]; DDSP_MLP_HIDDEN],
    pub b1: [f32; DDSP_MLP_HIDDEN],
    pub w2: [[f32; DDSP_MLP_HIDDEN]; DDSP_MLP_OUT],
    pub b2: [f32; DDSP_MLP_OUT],
}

impl DdspMlpWeights {
    /// All-zero weight table.
    pub const fn zeroed() -> Self {
        Self {
            w1: [[0.0; DDSP_MLP_IN]; DDSP_MLP_HIDDEN],
            b1: [0.0; DDSP_MLP_HIDDEN],
            w2: [[0.0; DDSP_MLP_HIDDEN]; DDSP_MLP_OUT],
            b2: [0.0; DDSP_MLP_OUT],
        }
    }

    /// Serialize weights into a compact `#![no_std]` `.sympddsp` binary payload.
    pub fn to_bytes(&self) -> [u8; SYMPDDSP_BYTE_LEN] {
        let mut out = [0u8; SYMPDDSP_BYTE_LEN];
        out[0..4].copy_from_slice(&SYMPDDSP_MAGIC);
        let ver = SYMPDDSP_VERSION.to_le_bytes();
        out[4] = ver[0];
        out[5] = ver[1];
        out[6] = DDSP_MLP_IN as u8;
        out[7] = DDSP_MLP_HIDDEN as u8;
        out[8] = DDSP_MLP_OUT as u8;
        out[9] = 0;
        out[10] = 0;
        out[11] = 0;

        let mut off = 12;
        let mut write_f32 = |v: f32| {
            let b = v.to_le_bytes();
            out[off] = b[0];
            out[off + 1] = b[1];
            out[off + 2] = b[2];
            out[off + 3] = b[3];
            off += 4;
        };

        for row in &self.w1 {
            for &v in row {
                write_f32(v);
            }
        }
        for &v in &self.b1 {
            write_f32(v);
        }
        for row in &self.w2 {
            for &v in row {
                write_f32(v);
            }
        }
        for &v in &self.b2 {
            write_f32(v);
        }
        out
    }
}

/// Parse and validate a compact binary `.sympddsp` weight buffer (`1084` bytes, zero allocations).
pub fn parse_sympddsp_weights(bytes: &[u8]) -> Result<DdspMlpWeights, DdspWeightError> {
    if bytes.len() != SYMPDDSP_BYTE_LEN {
        return Err(DdspWeightError::InvalidLength);
    }
    if bytes[0..4] != SYMPDDSP_MAGIC {
        return Err(DdspWeightError::InvalidMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != SYMPDDSP_VERSION {
        return Err(DdspWeightError::UnsupportedVersion(version));
    }
    if bytes[6] as usize != DDSP_MLP_IN
        || bytes[7] as usize != DDSP_MLP_HIDDEN
        || bytes[8] as usize != DDSP_MLP_OUT
    {
        return Err(DdspWeightError::DimensionMismatch);
    }

    let mut weights = DdspMlpWeights::zeroed();
    let mut off = 12;
    let read_f32 = |offset: &mut usize| -> Result<f32, DdspWeightError> {
        let i = *offset;
        *offset += 4;
        let v = f32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        if !v.is_finite() || v.abs() > 128.0 {
            return Err(DdspWeightError::NonFiniteWeight);
        }
        Ok(v)
    };

    for row in &mut weights.w1 {
        for cell in row.iter_mut() {
            *cell = read_f32(&mut off)?;
        }
    }
    for cell in &mut weights.b1 {
        *cell = read_f32(&mut off)?;
    }
    for row in &mut weights.w2 {
        for cell in row.iter_mut() {
            *cell = read_f32(&mut off)?;
        }
    }
    for cell in &mut weights.b2 {
        *cell = read_f32(&mut off)?;
    }

    Ok(weights)
}

/// Compact `#![no_std]` fixed-size `4 -> 12 -> 16` control-rate MLP decoder.
///
/// Maps `(pitch_norm, loudness, expression, brightness)` into 8 harmonic spectral-envelope
/// bands, 4 harmonic-shaping controls (rolloff, odd/even balance, formant shift, resonance),
/// and 4 filtered-noise residual band gains.
#[derive(Debug, Clone, Copy)]
pub struct DdspMlpDecoder {
    weights: DdspMlpWeights,
    last_out: [f32; DDSP_MLP_OUT],
}

impl DdspMlpDecoder {
    pub fn new(weights: DdspMlpWeights) -> Self {
        Self {
            weights,
            last_out: [0.5; DDSP_MLP_OUT],
        }
    }

    #[inline]
    pub fn set_weights(&mut self, weights: DdspMlpWeights) {
        self.weights = weights;
    }

    #[inline]
    pub fn weights(&self) -> &DdspMlpWeights {
        &self.weights
    }

    #[inline]
    pub fn last_output(&self) -> &[f32; DDSP_MLP_OUT] {
        &self.last_out
    }

    /// Evaluate the `4 -> 12 -> 16` `tanh -> sigmoid` network (zero allocations).
    #[inline]
    pub fn eval(&mut self, inputs: [f32; DDSP_MLP_IN]) -> [f32; DDSP_MLP_OUT] {
        // Center normalized [0, 1] control inputs into [-1, 1] for symmetric tanh response.
        let x = [
            inputs[0].clamp(0.0, 1.0) * 2.0 - 1.0,
            inputs[1].clamp(0.0, 1.0) * 2.0 - 1.0,
            inputs[2].clamp(0.0, 1.0) * 2.0 - 1.0,
            inputs[3].clamp(0.0, 1.0) * 2.0 - 1.0,
        ];

        let mut hidden = [0.0_f32; DDSP_MLP_HIDDEN];
        for j in 0..DDSP_MLP_HIDDEN {
            let row = &self.weights.w1[j];
            let acc = self.weights.b1[j]
                + row[0] * x[0]
                + row[1] * x[1]
                + row[2] * x[2]
                + row[3] * x[3];
            hidden[j] = acc.tanh();
        }

        let mut out = [0.0_f32; DDSP_MLP_OUT];
        for k in 0..DDSP_MLP_OUT {
            let row = &self.weights.w2[k];
            let mut acc = self.weights.b2[k];
            for j in 0..DDSP_MLP_HIDDEN {
                acc += row[j] * hidden[j];
            }
            out[k] = fast_sigmoid(acc);
        }

        self.last_out = out;
        out
    }
}

// ============================================================================
// Curated Presets & Analytically Calibrated Neural Weight Profiles
// ============================================================================

/// The 12 curated neural-physical DDSP presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DdspPreset {
    SoloViolinNeural = 0,
    SoloCelloNeural = 1,
    TenorSaxNeural = 2,
    JazzTrumpetNeural = 3,
    ConcertFluteNeural = 4,
    PolyphonicNylonGuitar = 5,
    PolyphonicSteelGuitar = 6,
    BassClarinetNeural = 7,
    UprightAcousticBass = 8,
    GlassHarmonicHarp = 9,
    EtherealVocalChoir = 10,
    HybridSynthAcoustic = 11,
}

impl DdspPreset {
    pub const ALL: [DdspPreset; DDSP_PRESET_COUNT] = [
        Self::SoloViolinNeural,
        Self::SoloCelloNeural,
        Self::TenorSaxNeural,
        Self::JazzTrumpetNeural,
        Self::ConcertFluteNeural,
        Self::PolyphonicNylonGuitar,
        Self::PolyphonicSteelGuitar,
        Self::BassClarinetNeural,
        Self::UprightAcousticBass,
        Self::GlassHarmonicHarp,
        Self::EtherealVocalChoir,
        Self::HybridSynthAcoustic,
    ];

    #[inline]
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(DDSP_PRESET_COUNT - 1)]
    }

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn meta(self) -> PresetMeta {
        match self {
            Self::SoloViolinNeural => PresetMeta {
                index: 0,
                name: "Solo Violin Neural",
                category: "Strings",
                author: "SYMP Neural Lab",
            },
            Self::SoloCelloNeural => PresetMeta {
                index: 1,
                name: "Solo Cello Neural",
                category: "Strings",
                author: "SYMP Neural Lab",
            },
            Self::TenorSaxNeural => PresetMeta {
                index: 2,
                name: "Tenor Sax Neural",
                category: "Winds",
                author: "SYMP Neural Lab",
            },
            Self::JazzTrumpetNeural => PresetMeta {
                index: 3,
                name: "Jazz Trumpet Neural",
                category: "Brass",
                author: "SYMP Neural Lab",
            },
            Self::ConcertFluteNeural => PresetMeta {
                index: 4,
                name: "Concert Flute Neural",
                category: "Winds",
                author: "SYMP Neural Lab",
            },
            Self::PolyphonicNylonGuitar => PresetMeta {
                index: 5,
                name: "Polyphonic Nylon Guitar",
                category: "Strings",
                author: "SYMP Neural Lab",
            },
            Self::PolyphonicSteelGuitar => PresetMeta {
                index: 6,
                name: "Polyphonic Steel Guitar",
                category: "Strings",
                author: "SYMP Neural Lab",
            },
            Self::BassClarinetNeural => PresetMeta {
                index: 7,
                name: "Bass Clarinet Neural",
                category: "Winds",
                author: "SYMP Neural Lab",
            },
            Self::UprightAcousticBass => PresetMeta {
                index: 8,
                name: "Upright Acoustic Bass",
                category: "Bass",
                author: "SYMP Neural Lab",
            },
            Self::GlassHarmonicHarp => PresetMeta {
                index: 9,
                name: "Glass Harmonic Harp",
                category: "World",
                author: "SYMP Neural Lab",
            },
            Self::EtherealVocalChoir => PresetMeta {
                index: 10,
                name: "Ethereal Vocal Choir",
                category: "Choir",
                author: "SYMP Neural Lab",
            },
            Self::HybridSynthAcoustic => PresetMeta {
                index: 11,
                name: "Hybrid Synth-Acoustic",
                category: "Hybrid",
                author: "SYMP Neural Lab",
            },
        }
    }
}

/// Complete acoustic & neural configuration for a single factory preset.
#[derive(Debug, Clone, Copy)]
struct PresetConfig {
    polyphonic: bool,
    plucked: bool,
    decay_ms: f32,
    sustain: f32,
    transient_ms: f32,
    transient_boost: f32,
    body_hz: f32,
    body_q: f32,
    body_mix: f32,
    /// Target 8-band harmonic spectral profile (`[0.05..0.95]`).
    band_targets: [f32; 8],
    /// How strongly dynamics/brightness open upper partials.
    dynamic_bloom: f32,
    /// Target 4-band noise residual profile (`Low, Mid, Presence, Air`).
    noise_targets: [f32; 4],
    /// Default parameter values matching `DDSP_PARAM_SPECS`.
    params: [f32; DDSP_PARAM_COUNT],
}

fn preset_config(preset: DdspPreset) -> PresetConfig {
    // Param order:
    // 0:Expression, 1:Brightness, 2:HarmonicRolloff, 3:OddEvenBalance, 4:FormantShift,
    // 5:NoiseAmount, 6:NoiseTone, 7:AttackMs, 8:ReleaseMs, 9:VibratoDepth,
    // 10:VibratoRate, 11:PortamentoMs, 12:ChamberMix, 13:MasterGain
    match preset {
        DdspPreset::SoloViolinNeural => PresetConfig {
            polyphonic: false,
            plucked: false,
            decay_ms: 180.0,
            sustain: 0.92,
            transient_ms: 32.0,
            transient_boost: 0.55,
            body_hz: 520.0,
            body_q: 1.6,
            body_mix: 0.34,
            band_targets: [0.88, 0.84, 0.78, 0.72, 0.64, 0.50, 0.32, 0.16],
            dynamic_bloom: 0.72,
            noise_targets: [0.18, 0.42, 0.72, 0.58],
            params: [0.80, 0.62, 0.36, 0.52, 0.05, 0.24, 0.68, 38.0, 210.0, 0.32, 5.8, 36.0, 0.28, 0.82],
        },
        DdspPreset::SoloCelloNeural => PresetConfig {
            polyphonic: true,
            plucked: false,
            decay_ms: 240.0,
            sustain: 0.90,
            transient_ms: 42.0,
            transient_boost: 0.48,
            body_hz: 240.0,
            body_q: 1.8,
            body_mix: 0.42,
            band_targets: [0.94, 0.88, 0.76, 0.60, 0.44, 0.28, 0.15, 0.08],
            dynamic_bloom: 0.68,
            noise_targets: [0.36, 0.55, 0.48, 0.26],
            params: [0.82, 0.46, 0.48, 0.48, -0.18, 0.22, 0.44, 52.0, 280.0, 0.28, 4.9, 44.0, 0.32, 0.84],
        },
        DdspPreset::TenorSaxNeural => PresetConfig {
            polyphonic: false,
            plucked: false,
            decay_ms: 160.0,
            sustain: 0.94,
            transient_ms: 26.0,
            transient_boost: 0.62,
            body_hz: 440.0,
            body_q: 1.5,
            body_mix: 0.30,
            band_targets: [0.86, 0.90, 0.74, 0.68, 0.52, 0.36, 0.20, 0.10],
            dynamic_bloom: 0.85,
            noise_targets: [0.24, 0.62, 0.54, 0.44],
            params: [0.82, 0.58, 0.42, 0.56, -0.06, 0.28, 0.52, 24.0, 170.0, 0.26, 5.2, 42.0, 0.24, 0.82],
        },
        DdspPreset::JazzTrumpetNeural => PresetConfig {
            polyphonic: false,
            plucked: false,
            decay_ms: 140.0,
            sustain: 0.95,
            transient_ms: 20.0,
            transient_boost: 0.65,
            body_hz: 820.0,
            body_q: 1.4,
            body_mix: 0.26,
            band_targets: [0.78, 0.92, 0.88, 0.82, 0.74, 0.58, 0.38, 0.20],
            dynamic_bloom: 0.95,
            noise_targets: [0.14, 0.36, 0.64, 0.52],
            params: [0.84, 0.68, 0.30, 0.48, 0.14, 0.18, 0.66, 18.0, 150.0, 0.24, 5.6, 28.0, 0.25, 0.80],
        },
        DdspPreset::ConcertFluteNeural => PresetConfig {
            polyphonic: false,
            plucked: false,
            decay_ms: 200.0,
            sustain: 0.92,
            transient_ms: 48.0,
            transient_boost: 0.82,
            body_hz: 960.0,
            body_q: 1.2,
            body_mix: 0.20,
            band_targets: [0.96, 0.62, 0.34, 0.18, 0.10, 0.06, 0.04, 0.02],
            dynamic_bloom: 0.48,
            noise_targets: [0.10, 0.28, 0.62, 0.86],
            params: [0.78, 0.52, 0.64, 0.46, 0.12, 0.34, 0.78, 34.0, 200.0, 0.30, 5.4, 24.0, 0.30, 0.82],
        },
        DdspPreset::PolyphonicNylonGuitar => PresetConfig {
            polyphonic: true,
            plucked: true,
            decay_ms: 520.0,
            sustain: 0.10,
            transient_ms: 18.0,
            transient_boost: 0.74,
            body_hz: 195.0,
            body_q: 2.0,
            body_mix: 0.44,
            band_targets: [0.95, 0.76, 0.56, 0.38, 0.24, 0.14, 0.08, 0.04],
            dynamic_bloom: 0.62,
            noise_targets: [0.38, 0.48, 0.56, 0.36],
            params: [0.80, 0.48, 0.54, 0.46, -0.10, 0.26, 0.50, 3.0, 380.0, 0.06, 4.8, 0.0, 0.26, 0.84],
        },
        DdspPreset::PolyphonicSteelGuitar => PresetConfig {
            polyphonic: true,
            plucked: true,
            decay_ms: 680.0,
            sustain: 0.12,
            transient_ms: 16.0,
            transient_boost: 0.86,
            body_hz: 230.0,
            body_q: 1.9,
            body_mix: 0.38,
            band_targets: [0.90, 0.84, 0.76, 0.64, 0.52, 0.38, 0.24, 0.14],
            dynamic_bloom: 0.78,
            noise_targets: [0.22, 0.42, 0.74, 0.76],
            params: [0.82, 0.70, 0.34, 0.52, 0.08, 0.30, 0.74, 2.0, 460.0, 0.05, 5.0, 0.0, 0.28, 0.82],
        },
        DdspPreset::BassClarinetNeural => PresetConfig {
            polyphonic: false,
            plucked: false,
            decay_ms: 190.0,
            sustain: 0.94,
            transient_ms: 30.0,
            transient_boost: 0.52,
            body_hz: 310.0,
            body_q: 1.5,
            body_mix: 0.32,
            band_targets: [0.94, 0.58, 0.72, 0.46, 0.38, 0.22, 0.12, 0.06],
            dynamic_bloom: 0.60,
            noise_targets: [0.34, 0.58, 0.44, 0.30],
            params: [0.82, 0.44, 0.50, 0.82, -0.22, 0.24, 0.42, 28.0, 190.0, 0.18, 4.6, 32.0, 0.26, 0.84],
        },
        DdspPreset::UprightAcousticBass => PresetConfig {
            polyphonic: false,
            plucked: true,
            decay_ms: 460.0,
            sustain: 0.08,
            transient_ms: 24.0,
            transient_boost: 0.78,
            body_hz: 118.0,
            body_q: 2.1,
            body_mix: 0.48,
            band_targets: [0.96, 0.72, 0.44, 0.26, 0.14, 0.08, 0.04, 0.02],
            dynamic_bloom: 0.54,
            noise_targets: [0.64, 0.52, 0.34, 0.18],
            params: [0.86, 0.38, 0.62, 0.44, -0.35, 0.28, 0.32, 4.0, 260.0, 0.04, 4.2, 18.0, 0.20, 0.88],
        },
        DdspPreset::GlassHarmonicHarp => PresetConfig {
            polyphonic: true,
            plucked: true,
            decay_ms: 920.0,
            sustain: 0.18,
            transient_ms: 22.0,
            transient_boost: 0.54,
            body_hz: 1480.0,
            body_q: 2.2,
            body_mix: 0.26,
            band_targets: [0.92, 0.68, 0.60, 0.52, 0.46, 0.36, 0.26, 0.18],
            dynamic_bloom: 0.66,
            noise_targets: [0.08, 0.20, 0.58, 0.82],
            params: [0.78, 0.74, 0.38, 0.66, 0.28, 0.22, 0.84, 6.0, 720.0, 0.10, 5.2, 0.0, 0.44, 0.80],
        },
        DdspPreset::EtherealVocalChoir => PresetConfig {
            polyphonic: true,
            plucked: false,
            decay_ms: 360.0,
            sustain: 0.92,
            transient_ms: 65.0,
            transient_boost: 0.38,
            body_hz: 680.0,
            body_q: 2.4,
            body_mix: 0.46,
            band_targets: [0.92, 0.82, 0.68, 0.48, 0.38, 0.26, 0.14, 0.08],
            dynamic_bloom: 0.52,
            noise_targets: [0.14, 0.34, 0.54, 0.74],
            params: [0.78, 0.50, 0.52, 0.50, 0.04, 0.28, 0.66, 130.0, 620.0, 0.26, 5.0, 12.0, 0.48, 0.80],
        },
        DdspPreset::HybridSynthAcoustic => PresetConfig {
            polyphonic: true,
            plucked: false,
            decay_ms: 280.0,
            sustain: 0.84,
            transient_ms: 28.0,
            transient_boost: 0.60,
            body_hz: 560.0,
            body_q: 1.7,
            body_mix: 0.30,
            band_targets: [0.88, 0.86, 0.82, 0.76, 0.68, 0.58, 0.44, 0.30],
            dynamic_bloom: 0.88,
            noise_targets: [0.20, 0.38, 0.64, 0.72],
            params: [0.82, 0.72, 0.28, 0.56, 0.16, 0.24, 0.72, 16.0, 360.0, 0.20, 5.5, 22.0, 0.36, 0.80],
        },
    }
}

/// Construct analytically calibrated `4 -> 12 -> 16` neural decoder weights for a factory preset.
///
/// The resulting weight matrix can be exported via [`DdspMlpWeights::to_bytes`] and reloaded via
/// [`parse_sympddsp_weights`], or replaced wholesale with externally trained `.sympddsp` weights.
pub fn preset_mlp_weights(preset: DdspPreset) -> DdspMlpWeights {
    let cfg = preset_config(preset);
    let mut w = DdspMlpWeights::zeroed();

    // Hidden layer (12 acoustic basis units driven by centered [pitch, loudness, expr, bright]):
    // 0: low-register warmth       6: brightness tilt
    // 1: high-register presence    7: pitch * loudness coupling
    // 2: mid-register body         8: expression swell
    // 3: dynamic bloom             9: bow/reed friction coupling
    // 4: forte saturation         10: upper-register air/chiff
    // 5: piano softness           11: dark damping
    w.w1 = [
        [-1.15,  0.15,  0.10, -0.25],
        [ 1.15,  0.20,  0.10,  0.30],
        [-0.35,  0.55,  0.45, -0.15],
        [ 0.10,  0.95,  0.85,  0.25],
        [ 0.25,  0.85,  0.40,  0.90],
        [-0.15, -1.05, -0.55, -0.35],
        [ 0.15,  0.25,  0.15,  1.25],
        [ 0.70,  0.75,  0.25,  0.20],
        [ 0.05,  0.35,  1.15,  0.15],
        [-0.30,  0.65,  0.70,  0.45],
        [ 0.65,  0.25,  0.35,  0.75],
        [-0.20, -0.45, -0.20, -0.95],
    ];
    w.b1 = [
        0.10, -0.10, 0.20, -0.05, -0.15, 0.05, 0.0, -0.10, 0.05, -0.05, -0.10, 0.05,
    ];

    let bloom = cfg.dynamic_bloom;
    let odd_target = cfg.params[3].clamp(0.05, 0.95);
    let rolloff_target = cfg.params[2].clamp(0.05, 0.95);
    let formant_target = ((cfg.params[4] + 1.0) * 0.5).clamp(0.05, 0.95);
    let body_target = cfg.body_mix.clamp(0.08, 0.92);

    // Outputs 0..8: 8 harmonic spectral-envelope bands.
    for band in 0..8 {
        let bf = band as f32 / 7.0; // 0.0 (fundamental) .. 1.0 (upper partials)
        w.b2[band] = logit(cfg.band_targets[band]);
        // Low bands gain warmth at low pitch; upper bands open with loudness + brightness.
        w.w2[band][0] = 0.45 * (1.0 - bf);
        w.w2[band][1] = -0.35 * bf;
        w.w2[band][2] = 0.30 * (1.0 - (bf - 0.35).abs() * 2.0).max(0.0);
        w.w2[band][3] = bloom * (0.25 + 0.85 * bf);
        w.w2[band][4] = bloom * (0.15 + 0.95 * bf * bf);
        w.w2[band][5] = -0.60 * bf;
        w.w2[band][6] = 0.20 + 0.90 * bf;
        w.w2[band][7] = -0.25 * bf;
        w.w2[band][8] = 0.35 * (0.3 + 0.7 * bf);
        w.w2[band][11] = -0.55 * bf;
    }

    // Output 8: spectral rolloff modulation (higher = steeper rolloff / darker).
    w.b2[8] = logit(rolloff_target);
    w.w2[8][3] = -0.45 * bloom;
    w.w2[8][5] = 0.55;
    w.w2[8][6] = -0.70;
    w.w2[8][11] = 0.65;

    // Output 9: odd/even harmonic balance (0.5 = balanced, >0.5 = odd-dominant).
    w.b2[9] = logit(odd_target);
    w.w2[9][0] = 0.18;
    w.w2[9][4] = -0.14;
    w.w2[9][8] = 0.12;

    // Output 10: formant center shift modulation.
    w.b2[10] = logit(formant_target);
    w.w2[10][1] = 0.22;
    w.w2[10][6] = 0.26;
    w.w2[10][0] = -0.18;

    // Output 11: body resonance emphasis.
    w.b2[11] = logit(body_target);
    w.w2[11][2] = 0.30;
    w.w2[11][8] = 0.20;

    // Outputs 12..16: 4 filtered-noise residual band gains (Low, Mid, Presence, Air).
    for nb in 0..DDSP_NOISE_BANDS {
        let out_idx = 12 + nb;
        let hf = nb as f32 / 3.0;
        w.b2[out_idx] = logit(cfg.noise_targets[nb]);
        w.w2[out_idx][3] = 0.45;
        w.w2[out_idx][8] = 0.40;
        w.w2[out_idx][9] = 0.65 * (1.0 - 0.3 * hf);
        w.w2[out_idx][10] = 0.65 * hf;
        w.w2[out_idx][5] = -0.45;
    }

    w
}

// ============================================================================
// Parameter Schema (14 Controls)
// ============================================================================

pub const DDSP_PARAM_SPECS: [ParamSpec; DDSP_PARAM_COUNT] = [
    ParamSpec::new(0, "Expression", "Dynamics", 0.0, 1.0, 0.80, "", false),
    ParamSpec::new(1, "Brightness", "Neural", 0.0, 1.0, 0.62, "", false),
    ParamSpec::new(2, "Harmonic Rolloff", "Harmonics", 0.0, 1.0, 0.36, "", false),
    ParamSpec::new(3, "Odd/Even Balance", "Harmonics", 0.0, 1.0, 0.52, "", false),
    ParamSpec::new(4, "Formant Shift", "Neural", -1.0, 1.0, 0.05, "oct", false),
    ParamSpec::new(5, "Noise Residual", "Noise", 0.0, 1.0, 0.24, "", false),
    ParamSpec::new(6, "Noise Tone", "Noise", 0.0, 1.0, 0.68, "", false),
    ParamSpec::new(7, "Attack", "Envelope", 1.0, 500.0, 38.0, "ms", false),
    ParamSpec::new(8, "Release", "Envelope", 10.0, 2000.0, 210.0, "ms", false),
    ParamSpec::new(9, "Vibrato Depth", "Expr", 0.0, 1.0, 0.32, "", false),
    ParamSpec::new(10, "Vibrato Rate", "Expr", 0.5, 9.0, 5.8, "Hz", false),
    ParamSpec::new(11, "Portamento", "Expr", 0.0, 400.0, 36.0, "ms", false),
    ParamSpec::new(12, "Chamber Reverb", "Space", 0.0, 1.0, 0.28, "", false),
    ParamSpec::new(13, "Master Gain", "Output", 0.0, 1.0, 0.82, "", false),
];

// ============================================================================
// Voice State (64-Harmonic Bank + 4-Band Filtered Noise Residual)
// ============================================================================

/// Base center frequencies (Hz) for the 4-band `CytomicSvf` noise residual bank.
const NOISE_BAND_BASE_HZ: [f32; DDSP_NOISE_BANDS] = [260.0, 1100.0, 3100.0, 6800.0];
const NOISE_BAND_Q: [f32; DDSP_NOISE_BANDS] = [1.1, 1.4, 1.6, 1.0];

/// Log-spaced harmonic band anchor positions across `1..=64` for interpolating the 8 MLP bands.
const HARMONIC_BAND_ANCHORS: [f32; 8] = [1.0, 2.0, 4.0, 7.5, 13.0, 22.0, 38.0, 64.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvStage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
struct DdspVoice {
    active: bool,
    releasing: bool,
    note: u8,
    age: u64,
    velocity: f32,
    current_hz: f32,
    target_hz: f32,
    phase: f32,
    vib_phase: f32,
    env: f32,
    env_stage: EnvStage,
    transient_env: f32,
    pan_l: f32,
    pan_r: f32,
    control_counter: usize,
    max_k: usize,
    amps: [f32; DDSP_HARMONICS],
    amp_step: [f32; DDSP_HARMONICS],
    noise_gains: [f32; DDSP_NOISE_BANDS],
    noise_step: [f32; DDSP_NOISE_BANDS],
    noise_svf: [CytomicSvf; DDSP_NOISE_BANDS],
    body_svf: CytomicSvf,
    dc_blocker: SrDcBlocker,
}

impl DdspVoice {
    fn new(sample_rate: f32, voice_index: usize) -> Self {
        // Gentle symmetric stereo spread across the 8 voices.
        let pan = if DDSP_MAX_VOICES <= 1 {
            0.0
        } else {
            let norm = voice_index as f32 / (DDSP_MAX_VOICES - 1) as f32; // 0..1
            (norm * 2.0 - 1.0) * 0.35 // subtle ±35% chamber spread
        };
        let angle = (pan + 1.0) * 0.25 * PI;
        Self {
            active: false,
            releasing: false,
            note: 60,
            age: 0,
            velocity: 0.0,
            current_hz: 261.6256,
            target_hz: 261.6256,
            phase: 0.0,
            vib_phase: voice_index as f32 * 0.13,
            env: 0.0,
            env_stage: EnvStage::Off,
            transient_env: 0.0,
            pan_l: angle.cos(),
            pan_r: angle.sin(),
            control_counter: 0,
            max_k: 0,
            amps: [0.0; DDSP_HARMONICS],
            amp_step: [0.0; DDSP_HARMONICS],
            noise_gains: [0.0; DDSP_NOISE_BANDS],
            noise_step: [0.0; DDSP_NOISE_BANDS],
            noise_svf: [CytomicSvf::new(); DDSP_NOISE_BANDS],
            body_svf: CytomicSvf::new(),
            dc_blocker: SrDcBlocker::new(sample_rate, 16.0),
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.dc_blocker.set_sample_rate(sr, 16.0);
    }

    fn reset(&mut self, voice_index: usize) {
        self.active = false;
        self.releasing = false;
        self.note = 60;
        self.age = 0;
        self.velocity = 0.0;
        self.current_hz = 261.6256;
        self.target_hz = 261.6256;
        self.phase = 0.0;
        self.vib_phase = voice_index as f32 * 0.13;
        self.env = 0.0;
        self.env_stage = EnvStage::Off;
        self.transient_env = 0.0;
        self.control_counter = 0;
        self.max_k = 0;
        self.amps = [0.0; DDSP_HARMONICS];
        self.amp_step = [0.0; DDSP_HARMONICS];
        self.noise_gains = [0.0; DDSP_NOISE_BANDS];
        self.noise_step = [0.0; DDSP_NOISE_BANDS];
        for svf in &mut self.noise_svf {
            svf.clear();
        }
        self.body_svf.clear();
        self.dc_blocker.clear();
    }

    fn trigger(&mut self, note: u8, velocity: f32, age: u64, legato: bool) {
        let hz = midi_note_to_hz(note as f32).clamp(20.0, 12_000.0);
        self.note = note;
        self.age = age;
        self.velocity = velocity.clamp(0.05, 1.0);
        self.target_hz = hz;
        self.releasing = false;
        self.control_counter = 0; // force immediate MLP update on next sample

        if legato && self.active && self.env > 0.02 {
            // Smooth legato transition: keep phase & envelope continuous, gentle transient refresh.
            self.env_stage = EnvStage::Attack;
            self.transient_env = self.transient_env.max(0.35 * self.velocity);
        } else {
            self.active = true;
            self.current_hz = hz;
            self.phase = 0.0;
            self.env = 0.0;
            self.env_stage = EnvStage::Attack;
            self.transient_env = self.velocity;
            self.amps = [0.0; DDSP_HARMONICS];
            self.amp_step = [0.0; DDSP_HARMONICS];
            self.noise_gains = [0.0; DDSP_NOISE_BANDS];
            self.noise_step = [0.0; DDSP_NOISE_BANDS];
        }
    }

    fn release(&mut self) {
        if self.active {
            self.releasing = true;
            self.env_stage = EnvStage::Release;
        }
    }

    /// Interpolate the 8-band MLP spectral envelope at harmonic index `k` (1-indexed)
    /// with optional formant shift.
    #[inline]
    fn sample_spectral_band(bands: &[f32; 8], k_eff: f32) -> f32 {
        if k_eff <= HARMONIC_BAND_ANCHORS[0] {
            return bands[0];
        }
        if k_eff >= HARMONIC_BAND_ANCHORS[7] {
            return bands[7];
        }
        for i in 0..7 {
            let a = HARMONIC_BAND_ANCHORS[i];
            let b = HARMONIC_BAND_ANCHORS[i + 1];
            if k_eff <= b {
                let t = (k_eff - a) / (b - a);
                return bands[i] + t * (bands[i + 1] - bands[i]);
            }
        }
        bands[7]
    }

    /// Control-rate update (runs every `DDSP_CONTROL_STRIDE = 32` samples):
    /// evaluates the `4 -> 12 -> 16` MLP decoder and computes anti-aliased harmonic & noise ramps.
    fn update_control_rate(
        &mut self,
        decoder: &mut DdspMlpDecoder,
        sr: f32,
        f0_hz: f32,
        expression: f32,
        brightness: f32,
        rolloff_param: f32,
        odd_even_param: f32,
        formant_shift_oct: f32,
        noise_amount: f32,
        plucked: bool,
    ) {
        // Normalize pitch over MIDI 24..108 (~32.7 Hz .. ~4186 Hz)
        let midi_est = 69.0 + 12.0 * (f0_hz / 440.0).max(1e-4).log2();
        let pitch_norm = ((midi_est - 24.0) / 84.0).clamp(0.0, 1.0);

        // Loudness combines envelope, velocity, and expression.
        let loudness = (self.env * self.velocity * (0.25 + 0.75 * expression)).clamp(0.0, 1.0);

        // For plucked presets, brightness naturally decays with the envelope.
        let eff_brightness = if plucked {
            (brightness * (0.25 + 0.75 * self.env)).clamp(0.0, 1.0)
        } else {
            brightness
        };

        let mlp_out = decoder.eval([pitch_norm, loudness, expression, eff_brightness]);

        let mut bands = [0.0_f32; 8];
        bands.copy_from_slice(&mlp_out[0..8]);

        // Blend user macro controls with neural decoder outputs.
        let rolloff = (0.55 * rolloff_param + 0.45 * mlp_out[8]).clamp(0.0, 1.0);
        let rolloff_exp = 0.45 + 2.35 * rolloff; // 0.45 (bright) .. 2.80 (warm/dark)
        let odd_even = (0.60 * odd_even_param + 0.40 * mlp_out[9]).clamp(0.0, 1.0);
        let formant_scale = 2.0_f32.powf(-(formant_shift_oct + (mlp_out[10] - 0.5) * 0.5));

        let nyq_limit = NYQUIST_CLAMP_RATIO * sr;
        let nyq_taper_start = NYQUIST_TAPER_START * sr;
        let nyq_taper_span = (nyq_limit - nyq_taper_start).max(1.0);

        // Strict Nyquist clamping: only harmonics with k * f0 < 0.45 * sr are active.
        let max_k = if f0_hz > 1.0 {
            let limit_k = ((nyq_limit / f0_hz).floor() as i32).clamp(0, DDSP_HARMONICS as i32);
            let mut k_cap = limit_k as usize;
            while k_cap > 0 && (k_cap as f32) * f0_hz >= nyq_limit {
                k_cap -= 1;
            }
            k_cap
        } else {
            0
        };
        self.max_k = max_k;

        let mut target_amps = [0.0_f32; DDSP_HARMONICS];
        let mut energy_sq = 0.0_f32;

        // Odd/even balance weights (0.5 = equal, 1.0 = strong odd, 0.0 = strong even).
        let odd_w = 0.45 + 1.10 * odd_even;
        let even_w = 1.55 - 1.10 * odd_even;

        for idx in 0..max_k {
            let k = (idx + 1) as f32;
            let partial_hz = k * f0_hz;
            if partial_hz >= nyq_limit {
                target_amps[idx] = 0.0;
                continue;
            }

            // Smooth anti-aliasing taper between 0.40 * sr and 0.45 * sr.
            let nyq_gain = if partial_hz > nyq_taper_start {
                ((nyq_limit - partial_hz) / nyq_taper_span).clamp(0.0, 1.0)
            } else {
                1.0
            };

            let k_eff = (k * formant_scale).clamp(1.0, 64.0);
            let band_g = Self::sample_spectral_band(&bands, k_eff);
            let tilt_g = k.powf(-rolloff_exp);
            let parity_g = if idx == 0 {
                1.0
            } else if (idx + 1) % 2 == 1 {
                odd_w
            } else {
                even_w
            };

            let a = (band_g * tilt_g * parity_g * nyq_gain).max(0.0);
            target_amps[idx] = a;
            energy_sq += a * a;
        }

        // Normalize spectral energy so dynamic loudness & preset changes remain level-balanced.
        let norm = if energy_sq > 1e-8 {
            1.0 / energy_sq.sqrt().max(0.65)
        } else {
            0.0
        };
        let inv_stride = 1.0 / (DDSP_CONTROL_STRIDE as f32);
        let first_tick = self.env < 1e-4;

        for idx in 0..DDSP_HARMONICS {
            let tgt = if idx < max_k {
                target_amps[idx] * norm
            } else {
                0.0
            };
            if first_tick {
                self.amps[idx] = tgt;
                self.amp_step[idx] = 0.0;
            } else {
                self.amp_step[idx] = (tgt - self.amps[idx]) * inv_stride;
            }
        }

        // Noise residual target gains for the 4 CytomicSvf bands.
        for nb in 0..DDSP_NOISE_BANDS {
            let tgt_n = (mlp_out[12 + nb] * noise_amount * (0.20 + 0.80 * loudness)).clamp(0.0, 1.5);
            if first_tick {
                self.noise_gains[nb] = tgt_n;
                self.noise_step[nb] = 0.0;
            } else {
                self.noise_step[nb] = (tgt_n - self.noise_gains[nb]) * inv_stride;
            }
        }
    }
}

// ============================================================================
// SympDdspEngine — Main Real-Time Neural-Physical DDSP Instrument
// ============================================================================

/// Real-Time `#![no_std]` Neural-Physical DDSP Synthesizer implementing [`SympInstrument`].
#[derive(Clone)]
pub struct SympDdspEngine {
    sample_rate: f32,
    preset: DdspPreset,
    cfg: PresetConfig,
    decoder: DdspMlpDecoder,
    voices: [DdspVoice; DDSP_MAX_VOICES],
    voice_age_counter: u64,
    rng: DetRng,
    chamber: FdnSpace,
    saturator_l: Adaa1Tanh,
    saturator_r: Adaa1Tanh,

    // Raw automatable parameter storage (exact round-trip for get_param/set_param)
    params: [f32; DDSP_PARAM_COUNT],

    // Expressive MIDI state
    pitch_bend_semi: f32,
    cc1_mod: f32,
    cc11_expr: f32,
    aftertouch: f32,
    sustain_pedal: bool,
    held_mask: [bool; DDSP_MAX_VOICES],

    // Per-sample smoothers for continuous acoustic response
    expr_sm: Smoother,
    bright_sm: Smoother,
    rolloff_sm: Smoother,
    odd_even_sm: Smoother,
    formant_sm: Smoother,
    noise_amt_sm: Smoother,
    noise_tone_sm: Smoother,
    chamber_sm: Smoother,
    gain_sm: Smoother,
}

impl SympDdspEngine {
    /// Create a new `SympDdspEngine` at `sample_rate` initialized to `preset`.
    pub fn new(sample_rate: f32, preset: DdspPreset) -> Self {
        let sr = sample_rate.max(8000.0);
        let cfg = preset_config(preset);
        let weights = preset_mlp_weights(preset);
        let voices = core::array::from_fn(|i| DdspVoice::new(sr, i));
        let p = cfg.params;

        Self {
            sample_rate: sr,
            preset,
            cfg,
            decoder: DdspMlpDecoder::new(weights),
            voices,
            voice_age_counter: 0,
            rng: DetRng::new(0x594D_5044_4453_5001),
            chamber: FdnSpace::new(sr),
            saturator_l: Adaa1Tanh::new(),
            saturator_r: Adaa1Tanh::new(),
            params: p,
            pitch_bend_semi: 0.0,
            cc1_mod: 0.0,
            cc11_expr: 1.0,
            aftertouch: 0.0,
            sustain_pedal: false,
            held_mask: [false; DDSP_MAX_VOICES],
            expr_sm: Smoother::new(p[0], 5.0, sr),
            bright_sm: Smoother::new(p[1], 8.0, sr),
            rolloff_sm: Smoother::new(p[2], 10.0, sr),
            odd_even_sm: Smoother::new(p[3], 10.0, sr),
            formant_sm: Smoother::new(p[4], 12.0, sr),
            noise_amt_sm: Smoother::new(p[5], 8.0, sr),
            noise_tone_sm: Smoother::new(p[6], 10.0, sr),
            chamber_sm: Smoother::new(p[12], 15.0, sr),
            gain_sm: Smoother::new(p[13], 6.0, sr),
        }
    }

    /// Currently active factory preset.
    #[inline]
    pub fn current_preset(&self) -> DdspPreset {
        self.preset
    }

    /// Read-only access to the active control-rate MLP decoder.
    #[inline]
    pub fn mlp_decoder(&self) -> &DdspMlpDecoder {
        &self.decoder
    }

    /// Hot-swap externally trained `.sympddsp` MLP weights (strict 0-alloc, RT-safe).
    #[inline]
    pub fn load_mlp_weights(&mut self, weights: DdspMlpWeights) {
        self.decoder.set_weights(weights);
    }

    /// Parse and install a `.sympddsp` binary weight buffer directly onto the engine.
    pub fn load_sympddsp_bytes(&mut self, bytes: &[u8]) -> Result<(), DdspWeightError> {
        let w = parse_sympddsp_weights(bytes)?;
        self.decoder.set_weights(w);
        Ok(())
    }

    /// Highest currently active harmonic index across all voices (useful for telemetry & testing).
    pub fn max_active_harmonic(&self) -> usize {
        let mut m = 0usize;
        for v in &self.voices {
            if v.active && v.max_k > m {
                m = v.max_k;
            }
        }
        m
    }

    fn apply_preset(&mut self, preset: DdspPreset) {
        self.preset = preset;
        self.cfg = preset_config(preset);
        self.decoder.set_weights(preset_mlp_weights(preset));
        self.params = self.cfg.params;
        self.expr_sm.set_target(self.params[0]);
        self.bright_sm.set_target(self.params[1]);
        self.rolloff_sm.set_target(self.params[2]);
        self.odd_even_sm.set_target(self.params[3]);
        self.formant_sm.set_target(self.params[4]);
        self.noise_amt_sm.set_target(self.params[5]);
        self.noise_tone_sm.set_target(self.params[6]);
        self.chamber_sm.set_target(self.params[12]);
        self.gain_sm.set_target(self.params[13]);
    }

    fn handle_note_on(&mut self, note: u8, velocity: f32) {
        self.voice_age_counter = self.voice_age_counter.wrapping_add(1);
        let age = self.voice_age_counter;

        if !self.cfg.polyphonic {
            // Expressive monophonic/legato mode on voice 0 (quiet any stray poly voices).
            for idx in 1..DDSP_MAX_VOICES {
                if self.voices[idx].active {
                    self.voices[idx].release();
                    self.held_mask[idx] = false;
                }
            }
            let legato = self.voices[0].active && !self.voices[0].releasing;
            self.voices[0].trigger(note, velocity, age, legato);
            self.held_mask[0] = true;
            return;
        }

        // Polyphonic voice allocation:
        // 1) Re-use voice already playing the same MIDI note
        // 2) First inactive voice
        // 3) Quietest releasing voice
        // 4) Oldest active voice
        let mut chosen = None;
        for i in 0..DDSP_MAX_VOICES {
            if self.voices[i].active && self.voices[i].note == note {
                chosen = Some(i);
                break;
            }
        }
        if chosen.is_none() {
            for i in 0..DDSP_MAX_VOICES {
                if !self.voices[i].active {
                    chosen = Some(i);
                    break;
                }
            }
        }
        if chosen.is_none() {
            let mut best_env = f32::INFINITY;
            for i in 0..DDSP_MAX_VOICES {
                if self.voices[i].releasing && self.voices[i].env < best_env {
                    best_env = self.voices[i].env;
                    chosen = Some(i);
                }
            }
        }
        let idx = chosen.unwrap_or_else(|| {
            let mut oldest_idx = 0;
            let mut oldest_age = u64::MAX;
            for i in 0..DDSP_MAX_VOICES {
                if self.voices[i].age < oldest_age {
                    oldest_age = self.voices[i].age;
                    oldest_idx = i;
                }
            }
            oldest_idx
        });

        self.voices[idx].trigger(note, velocity, age, false);
        self.held_mask[idx] = true;
    }

    fn handle_note_off(&mut self, note: u8) {
        for i in 0..DDSP_MAX_VOICES {
            if self.voices[i].active && self.voices[i].note == note {
                self.held_mask[i] = false;
                if !self.sustain_pedal {
                    self.voices[i].release();
                }
            }
        }
    }

    fn handle_event(&mut self, kind: SympEventKind) {
        match kind {
            SympEventKind::NoteOn { note, velocity } => {
                if velocity <= 1e-4 {
                    self.handle_note_off(note);
                } else {
                    self.handle_note_on(note, velocity);
                }
            }
            SympEventKind::NoteOff { note } => {
                self.handle_note_off(note);
            }
            SympEventKind::PitchBend { semitones } => {
                self.pitch_bend_semi = semitones.clamp(-24.0, 24.0);
            }
            SympEventKind::ControlChange { cc, value } => {
                let v = value.clamp(0.0, 1.0);
                match cc {
                    1 => self.cc1_mod = v,
                    7 => {
                        self.params[13] = v;
                        self.gain_sm.set_target(v);
                    }
                    11 => {
                        self.cc11_expr = v;
                    }
                    64 => {
                        let down = v >= 0.5;
                        if self.sustain_pedal && !down {
                            for i in 0..DDSP_MAX_VOICES {
                                if self.voices[i].active && !self.held_mask[i] {
                                    self.voices[i].release();
                                }
                            }
                        }
                        self.sustain_pedal = down;
                    }
                    74 => {
                        self.params[1] = v;
                        self.bright_sm.set_target(v);
                    }
                    _ => {}
                }
            }
            SympEventKind::ChannelPressure { pressure } => {
                self.aftertouch = pressure.clamp(0.0, 1.0);
            }
            SympEventKind::ParamSet { id, norm } => {
                // Map shared ParamId to the closest DDSP parameter.
                let idx = id.index().min(DDSP_PARAM_COUNT - 1);
                let spec = DDSP_PARAM_SPECS[idx];
                let mapped = spec.min + norm.clamp(0.0, 1.0) * (spec.max - spec.min);
                self.set_param(spec.id, mapped);
            }
        }
    }
}

impl SympInstrument for SympDdspEngine {
    fn instrument_id(&self) -> &'static str {
        "org.symp.ddsp_neural"
    }

    fn display_name(&self) -> &'static str {
        "SYMP Neural-Physical DDSP"
    }

    fn category(&self) -> &'static str {
        "Acoustic"
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &DDSP_PARAM_SPECS
    }

    fn get_param(&self, id: u32) -> f32 {
        let idx = id as usize;
        if idx < DDSP_PARAM_COUNT {
            self.params[idx]
        } else {
            0.0
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let idx = id as usize;
        if idx >= DDSP_PARAM_COUNT {
            return;
        }
        let clamped = DDSP_PARAM_SPECS[idx].clamp(value);
        self.params[idx] = clamped;
        match idx {
            0 => self.expr_sm.set_target(clamped),
            1 => self.bright_sm.set_target(clamped),
            2 => self.rolloff_sm.set_target(clamped),
            3 => self.odd_even_sm.set_target(clamped),
            4 => self.formant_sm.set_target(clamped),
            5 => self.noise_amt_sm.set_target(clamped),
            6 => self.noise_tone_sm.set_target(clamped),
            12 => self.chamber_sm.set_target(clamped),
            13 => self.gain_sm.set_target(clamped),
            _ => {}
        }
    }

    fn preset_count(&self) -> usize {
        DDSP_PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        DdspPreset::from_index(index).meta()
    }

    fn load_preset(&mut self, index: usize) {
        self.apply_preset(DdspPreset::from_index(index));
    }

    fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        self.sample_rate = sr;
        for v in &mut self.voices {
            v.set_sample_rate(sr);
        }
        self.chamber = FdnSpace::new(sr);
        self.expr_sm.set_time_ms(5.0, sr);
        self.bright_sm.set_time_ms(8.0, sr);
        self.rolloff_sm.set_time_ms(10.0, sr);
        self.odd_even_sm.set_time_ms(10.0, sr);
        self.formant_sm.set_time_ms(12.0, sr);
        self.noise_amt_sm.set_time_ms(8.0, sr);
        self.noise_tone_sm.set_time_ms(10.0, sr);
        self.chamber_sm.set_time_ms(15.0, sr);
        self.gain_sm.set_time_ms(6.0, sr);
    }

    fn reset(&mut self) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.reset(i);
        }
        self.voice_age_counter = 0;
        self.rng = DetRng::new(0x594D_5044_4453_5001);
        self.chamber.clear();
        self.saturator_l.clear();
        self.saturator_r.clear();
        self.pitch_bend_semi = 0.0;
        self.cc1_mod = 0.0;
        self.cc11_expr = 1.0;
        self.aftertouch = 0.0;
        self.sustain_pedal = false;
        self.held_mask = [false; DDSP_MAX_VOICES];
        self.expr_sm.reset(self.params[0]);
        self.bright_sm.reset(self.params[1]);
        self.rolloff_sm.reset(self.params[2]);
        self.odd_even_sm.reset(self.params[3]);
        self.formant_sm.reset(self.params[4]);
        self.noise_amt_sm.reset(self.params[5]);
        self.noise_tone_sm.reset(self.params[6]);
        self.chamber_sm.reset(self.params[12]);
        self.gain_sm.reset(self.params[13]);
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len().min(out_r.len());
        if len == 0 {
            return;
        }

        let sr = self.sample_rate;
        let inv_sr = 1.0 / sr;

        // Precompute sample-rate-invariant envelope & glide coefficients for this block.
        let atk_s = (self.params[7] * 0.001).max(0.001);
        let rel_s = (self.params[8] * 0.001).max(0.010);
        let dec_s = (self.cfg.decay_ms * 0.001).max(0.020);
        let trans_s = (self.cfg.transient_ms * 0.001).max(0.005);

        let atk_coeff = 1.0 - sr_decay(atk_s * 0.35, sr);
        let dec_coeff = sr_decay(dec_s * 0.45, sr);
        let rel_coeff = sr_decay(rel_s * 0.35, sr);
        let trans_coeff = sr_decay(trans_s, sr);

        let porta_s = self.params[11] * 0.001;
        let glide_coeff = if porta_s < 1e-4 {
            1.0
        } else {
            1.0 - sr_decay(porta_s * 0.35, sr)
        };

        let vib_rate = self.params[10];
        let vib_depth_base = self.params[9];
        let body_hz = self.cfg.body_hz;
        let body_q = self.cfg.body_q;
        let body_mix = self.cfg.body_mix;
        let sustain_lvl = self.cfg.sustain;
        let plucked = self.cfg.plucked;
        let trans_boost = self.cfg.transient_boost;
        let poly_scale = if self.cfg.polyphonic { 0.46 } else { 0.72 };

        let mut ev_idx = 0usize;

        for i in 0..len {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                self.handle_event(events[ev_idx].kind);
                ev_idx += 1;
            }

            let expr = (self.expr_sm.next() * self.cc11_expr + 0.18 * self.aftertouch).clamp(0.0, 1.0);
            let bright = (self.bright_sm.next() + 0.15 * self.aftertouch).clamp(0.0, 1.0);
            let rolloff = self.rolloff_sm.next();
            let odd_even = self.odd_even_sm.next();
            let formant_oct = self.formant_sm.next();
            let noise_amt = self.noise_amt_sm.next();
            let noise_tone = self.noise_tone_sm.next();
            let chamber_mix = self.chamber_sm.next();
            let master_gain = self.gain_sm.next();

            let bend_ratio = 2.0_f32.powf(self.pitch_bend_semi / 12.0);
            let vib_depth_semi = (vib_depth_base + 0.45 * self.cc1_mod + 0.25 * self.aftertouch)
                .clamp(0.0, 1.0)
                * 0.42;
            let tone_scale = 0.55 + 1.25 * noise_tone;
            let formant_noise_scale = 2.0_f32.powf(formant_oct * 0.35);

            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;

            for v in &mut self.voices {
                if !v.active {
                    continue;
                }

                // 1) Amplitude envelope + attack transient
                match v.env_stage {
                    EnvStage::Off => {
                        v.active = false;
                        continue;
                    }
                    EnvStage::Attack => {
                        v.env += atk_coeff * (1.02 - v.env);
                        if v.env >= 1.0 {
                            v.env = 1.0;
                            v.env_stage = EnvStage::Decay;
                        }
                    }
                    EnvStage::Decay => {
                        v.env = sustain_lvl + dec_coeff * (v.env - sustain_lvl);
                        if plucked && v.env < 0.0004 {
                            v.env = 0.0;
                            v.active = false;
                            v.env_stage = EnvStage::Off;
                            continue;
                        }
                        if !plucked && (v.env - sustain_lvl).abs() < 1e-4 {
                            v.env = sustain_lvl;
                            v.env_stage = EnvStage::Sustain;
                        }
                    }
                    EnvStage::Sustain => {
                        v.env = sustain_lvl;
                    }
                    EnvStage::Release => {
                        v.env *= rel_coeff;
                        if v.env < 0.0003 {
                            v.env = 0.0;
                            v.active = false;
                            v.env_stage = EnvStage::Off;
                            continue;
                        }
                    }
                }
                v.transient_env *= trans_coeff;

                // 2) Pitch glide + expressive vibrato
                v.current_hz += glide_coeff * (v.target_hz - v.current_hz);
                v.vib_phase += vib_rate * inv_sr;
                if v.vib_phase >= 1.0 {
                    v.vib_phase -= 1.0;
                }
                let vib_lfo = (v.vib_phase * TAU).sin();
                let vib_ratio = 2.0_f32.powf((vib_lfo * vib_depth_semi) / 12.0);
                let f0 = (v.current_hz * bend_ratio * vib_ratio).clamp(20.0, sr * 0.44);

                // 3) Control-rate MLP inference every 32 samples
                if v.control_counter == 0 {
                    v.update_control_rate(
                        &mut self.decoder,
                        sr,
                        f0,
                        expr,
                        bright,
                        rolloff,
                        odd_even,
                        formant_oct,
                        noise_amt,
                        plucked,
                    );
                    v.control_counter = DDSP_CONTROL_STRIDE;
                }
                v.control_counter -= 1;

                // 4) 64-Harmonic Anti-Aliased Additive Oscillator Bank
                // Single `sin_cos()` per voice per sample + exact angle-addition recurrence.
                v.phase += f0 * inv_sr;
                if v.phase >= 1.0 {
                    v.phase -= 1.0;
                }
                let (s1, c1) = (v.phase * TAU).sin_cos();
                let mut s = s1;
                let mut c = c1;
                let mut harm_sum = 0.0_f32;
                let max_k = v.max_k;

                for k in 0..max_k {
                    let a = v.amps[k] + v.amp_step[k];
                    v.amps[k] = a;
                    harm_sum += a * s;
                    let ns = s * c1 + c * s1;
                    let nc = c * c1 - s * s1;
                    s = ns;
                    c = nc;
                }
                // Keep inactive upper harmonic ramps converging cleanly to 0.
                for k in max_k..DDSP_HARMONICS {
                    v.amps[k] = 0.0;
                    v.amp_step[k] = 0.0;
                }

                // 5) 4-Band Filtered-Noise Subtractive Residual (`CytomicSvf`)
                let white = self.rng.next_bipolar();
                let mut noise_sum = 0.0_f32;
                for nb in 0..DDSP_NOISE_BANDS {
                    let ng = (v.noise_gains[nb] + v.noise_step[nb]).max(0.0);
                    v.noise_gains[nb] = ng;
                    let fc = (NOISE_BAND_BASE_HZ[nb] * tone_scale * formant_noise_scale)
                        .clamp(60.0, sr * 0.42);
                    let band_sig = v.noise_svf[nb].process(
                        white,
                        fc,
                        NOISE_BAND_Q[nb],
                        SvfMode::Bp12,
                        sr,
                    );
                    let trans_w = if nb >= 2 {
                        1.0 + trans_boost * 2.2 * v.transient_env
                    } else {
                        1.0 + trans_boost * 0.7 * v.transient_env
                    };
                    noise_sum += band_sig * ng * trans_w;
                }

                // 6) Combine harmonic + noise residual, apply acoustic body resonance & dynamics
                let dyn_gain = v.env * v.velocity * (0.20 + 0.80 * expr);
                let raw = harm_sum * dyn_gain + noise_sum * (0.38 * (0.25 + 0.75 * v.env));
                let body_fc = (body_hz * 2.0_f32.powf(formant_oct * 0.5)).clamp(70.0, sr * 0.40);
                let body = v.body_svf.process(raw, body_fc, body_q, SvfMode::Bp12, sr);
                let shaped = v.dc_blocker.process(raw * (1.0 - 0.35 * body_mix) + body * body_mix);

                sum_l += shaped * v.pan_l;
                sum_r += shaped * v.pan_r;
            }

            // Soft analog-style harmonic glue + stereo acoustic chamber reverb
            let dry_l = self.saturator_l.process(sum_l * poly_scale * 1.15) * 0.88;
            let dry_r = self.saturator_r.process(sum_r * poly_scale * 1.15) * 0.88;
            let mono_send = 0.5 * (dry_l + dry_r);
            let (wet_l, wet_r) = self.chamber.process(mono_send);

            let out_sample_l = (dry_l * (1.0 - 0.45 * chamber_mix) + wet_l * chamber_mix) * master_gain;
            let out_sample_r = (dry_r * (1.0 - 0.45 * chamber_mix) + wet_r * chamber_mix) * master_gain;

            out_l[i] = soft_limit(out_sample_l);
            out_r[i] = soft_limit(out_sample_r);
        }

        // Process any trailing events aligned to the end of the block.
        while ev_idx < events.len() {
            self.handle_event(events[ev_idx].kind);
            ev_idx += 1;
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddsp_engine_is_send_and_trait_surface_is_clean() {
        fn assert_send<T: Send>() {}
        assert_send::<SympDdspEngine>();

        let mut eng = SympDdspEngine::new(48_000.0, DdspPreset::SoloViolinNeural);
        assert_eq!(eng.instrument_id(), "org.symp.ddsp_neural");
        assert_eq!(eng.display_name(), "SYMP Neural-Physical DDSP");
        assert_eq!(eng.category(), "Acoustic");
        assert_eq!(eng.param_specs().len(), DDSP_PARAM_COUNT);
        assert_eq!(eng.preset_count(), DDSP_PRESET_COUNT);

        for spec in eng.param_specs() {
            let val = spec.clamp(spec.min + (spec.max - spec.min) * 0.41);
            eng.set_param(spec.id, val);
            let got = eng.get_param(spec.id);
            assert!(
                (got - val).abs() <= 1e-4,
                "Param {} round-trip failed: set={val}, got={got}",
                spec.name
            );
        }
    }

    #[test]
    fn all_12_presets_render_finite_audible_stereo_output() {
        let sr = 48_000.0_f32;
        let mut eng = SympDdspEngine::new(sr, DdspPreset::SoloViolinNeural);
        let mut out_l = [0.0_f32; 64];
        let mut out_r = [0.0_f32; 64];

        for (idx, &preset) in DdspPreset::ALL.iter().enumerate() {
            eng.load_preset(idx);
            eng.reset();
            assert_eq!(eng.current_preset(), preset);

            let note = match preset {
                DdspPreset::UprightAcousticBass | DdspPreset::BassClarinetNeural => 45, // A2
                DdspPreset::SoloCelloNeural => 48, // C3
                _ => 64, // E4
            };
            let note_on = [SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note,
                    velocity: 0.88,
                },
            }];

            let mut peak = 0.0_f32;
            let mut energy_l = 0.0_f32;
            let mut energy_r = 0.0_f32;
            for blk in 0..160 {
                let evs: &[SympEvent] = if blk == 0 { &note_on } else { &[] };
                eng.process(evs, &mut out_l, &mut out_r);
                for (&l, &r) in out_l.iter().zip(out_r.iter()) {
                    assert!(
                        l.is_finite() && r.is_finite(),
                        "Preset {:?} produced non-finite sample",
                        preset
                    );
                    peak = peak.max(l.abs()).max(r.abs());
                    energy_l += l * l;
                    energy_r += r * r;
                }
            }

            let rms_l = (energy_l / (160.0 * 64.0)).sqrt();
            let rms_r = (energy_r / (160.0 * 64.0)).sqrt();
            assert!(
                rms_l > 0.01 && rms_r > 0.01,
                "Preset {:?} too quiet: rms_l={rms_l}, rms_r={rms_r}",
                preset
            );
            assert!(
                peak <= 1.0,
                "Preset {:?} exceeded limiter ceiling: peak={peak}",
                preset
            );
        }
    }

    #[test]
    fn nyquist_anti_aliasing_enforced_at_high_notes_c7_and_c8() {
        let sr = 48_000.0_f32;
        let mut eng = SympDdspEngine::new(sr, DdspPreset::HybridSynthAcoustic);
        // Disable noise & reverb so we inspect the pure additive harmonic bank.
        eng.set_param(5, 0.0);  // Noise Residual = 0
        eng.set_param(12, 0.0); // Chamber Reverb = 0
        eng.set_param(9, 0.0);  // Vibrato Depth = 0
        eng.set_param(2, 0.0);  // Minimum rolloff (brightest harmonics)
        eng.set_param(1, 1.0);  // Maximum brightness
        eng.reset();

        // Test C7 (MIDI 96 ~ 2093.0 Hz) and C8 (MIDI 108 ~ 4186.0 Hz).
        for &note in &[96u8, 108u8] {
            eng.reset();
            let f0 = midi_note_to_hz(note as f32);
            let ev = [SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note,
                    velocity: 0.95,
                },
            }];
            let mut l = [0.0_f32; 64];
            let mut r = [0.0_f32; 64];
            for blk in 0..32 {
                let evs: &[SympEvent] = if blk == 0 { &ev } else { &[] };
                eng.process(evs, &mut l, &mut r);
                for (&sl, &sr_s) in l.iter().zip(r.iter()) {
                    assert!(sl.is_finite() && sr_s.is_finite());
                }
            }

            let max_k = eng.max_active_harmonic();
            assert!(max_k >= 1, "Expected at least fundamental active at note {note}");
            assert!(
                (max_k as f32) * f0 < NYQUIST_CLAMP_RATIO * sr,
                "Nyquist clamp violated at note {note} (f0={f0} Hz): max_k={max_k}, k*f0={}, limit={}",
                (max_k as f32) * f0,
                NYQUIST_CLAMP_RATIO * sr
            );
            // Verify upper harmonic slots beyond max_k are strictly zeroed.
            for v in &eng.voices {
                if v.active {
                    for k in v.max_k..DDSP_HARMONICS {
                        assert_eq!(
                            v.amps[k], 0.0,
                            "Non-zero upper harmonic amp[{k}] above Nyquist clamp!"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sympddsp_weight_binary_roundtrip_and_validation() {
        let original = preset_mlp_weights(DdspPreset::JazzTrumpetNeural);
        let bytes = original.to_bytes();
        assert_eq!(bytes.len(), SYMPDDSP_BYTE_LEN);

        let parsed = parse_sympddsp_weights(&bytes).expect("valid .sympddsp blob should parse");
        assert_eq!(original, parsed);

        // Verify hot-swapping weights into the engine works and produces identical MLP output.
        let mut dec_a = DdspMlpDecoder::new(original);
        let mut dec_b = DdspMlpDecoder::new(parsed);
        let test_in = [0.62, 0.85, 0.78, 0.71];
        assert_eq!(dec_a.eval(test_in), dec_b.eval(test_in));

        // Reject truncated buffer
        assert_eq!(
            parse_sympddsp_weights(&bytes[..100]),
            Err(DdspWeightError::InvalidLength)
        );

        // Reject bad magic
        let mut bad_magic = bytes;
        bad_magic[0] = b'X';
        assert_eq!(
            parse_sympddsp_weights(&bad_magic),
            Err(DdspWeightError::InvalidMagic)
        );

        // Reject unsupported version
        let mut bad_ver = bytes;
        bad_ver[4] = 99;
        bad_ver[5] = 0;
        assert_eq!(
            parse_sympddsp_weights(&bad_ver),
            Err(DdspWeightError::UnsupportedVersion(99))
        );

        // Reject topology mismatch
        let mut bad_dim = bytes;
        bad_dim[7] = 24;
        assert_eq!(
            parse_sympddsp_weights(&bad_dim),
            Err(DdspWeightError::DimensionMismatch)
        );

        // Reject NaN weight
        let mut nan_blob = bytes;
        let nan_bytes = f32::NAN.to_le_bytes();
        nan_blob[12..16].copy_from_slice(&nan_bytes);
        assert_eq!(
            parse_sympddsp_weights(&nan_blob),
            Err(DdspWeightError::NonFiniteWeight)
        );
    }

    #[test]
    fn polyphonic_guitar_and_zero_audio_thread_allocations() {
        let mut eng = SympDdspEngine::new(48_000.0, DdspPreset::PolyphonicNylonGuitar);
        let mut out_l = [0.0_f32; 64];
        let mut out_r = [0.0_f32; 64];

        let chord = [
            SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 48, velocity: 0.84 } },
            SympEvent { sample_offset: 4, kind: SympEventKind::NoteOn { note: 55, velocity: 0.80 } },
            SympEvent { sample_offset: 8, kind: SympEventKind::NoteOn { note: 60, velocity: 0.82 } },
            SympEvent { sample_offset: 12, kind: SympEventKind::NoteOn { note: 64, velocity: 0.78 } },
        ];
        let cc = [SympEvent {
            sample_offset: 0,
            kind: SympEventKind::ControlChange { cc: 11, value: 0.90 },
        }];

        let mut peak = 0.0_f32;
        let mut energy = 0.0_f32;
        crate::tests::assert_zero_allocs("SympDdspEngine::process", || {
            for blk in 0..240 {
                let evs: &[SympEvent] = match blk {
                    0 => &chord,
                    40 => &cc,
                    _ => &[],
                };
                eng.process(evs, &mut out_l, &mut out_r);
                for (&l, &r) in out_l.iter().zip(out_r.iter()) {
                    assert!(l.is_finite() && r.is_finite());
                    peak = peak.max(l.abs()).max(r.abs());
                    energy += l * l + r * r;
                }
            }
        });

        let rms = (energy / (240.0 * 128.0)).sqrt();
        assert!(rms > 0.015, "Expected audible polyphonic guitar chord, got RMS={rms}");
        assert!(peak <= 1.0, "Limiter violated: peak={peak}");
    }

    #[test]
    fn bit_deterministic_replay_and_sample_rate_invariance() {
        let events = [
            SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn { note: 62, velocity: 0.85 },
            },
            SympEvent {
                sample_offset: 32,
                kind: SympEventKind::ControlChange { cc: 11, value: 0.92 },
            },
        ];

        let mut a = SympDdspEngine::new(48_000.0, DdspPreset::TenorSaxNeural);
        let mut b = SympDdspEngine::new(48_000.0, DdspPreset::TenorSaxNeural);
        let (mut al, mut ar, mut bl, mut br) = ([0.0; 256], [0.0; 256], [0.0; 256], [0.0; 256]);
        a.process(&events, &mut al, &mut ar);
        b.process(&events, &mut bl, &mut br);
        assert_eq!(al, bl);
        assert_eq!(ar, br);

        // Verify 48 kHz vs 96 kHz RMS consistency
        let mut eng48 = SympDdspEngine::new(48_000.0, DdspPreset::SoloViolinNeural);
        let mut eng96 = SympDdspEngine::new(48_000.0, DdspPreset::SoloViolinNeural);
        eng96.set_sample_rate(96_000.0);
        eng96.reset();

        let render_rms = |eng: &mut SympDdspEngine, blocks: usize| -> f32 {
            let mut l = [0.0_f32; 64];
            let mut r = [0.0_f32; 64];
            let mut e = 0.0_f32;
            for blk in 0..blocks {
                let evs: &[SympEvent] = if blk == 0 { &events[..1] } else { &[] };
                eng.process(evs, &mut l, &mut r);
                for &s in &l {
                    assert!(s.is_finite());
                    e += s * s;
                }
            }
            (e / (blocks as f32 * 64.0)).sqrt()
        };

        let rms48 = render_rms(&mut eng48, 180);
        let rms96 = render_rms(&mut eng96, 360);
        let ratio = rms96 / rms48.max(1e-6);
        assert!(
            (0.70..=1.40).contains(&ratio),
            "48k vs 96k RMS drift out of bounds: rms48={rms48}, rms96={rms96}, ratio={ratio}"
        );
    }
}
