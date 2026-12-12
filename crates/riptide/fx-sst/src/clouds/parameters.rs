// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/parameters.h` and `dsp/frame.h` (Copyright 2014 Emilie Gillet, MIT
//! licence; see NOTICE.md).

pub const MAX_BLOCK_SIZE: usize = 32;

/// `ShortFrame`.
#[derive(Clone, Copy, Default)]
pub struct ShortFrame {
    pub l: i16,
    pub r: i16,
}

/// `FloatFrame` is `[l, r]` here.
pub type FloatFrame = [f32; 2];

#[derive(Clone, Copy, Default)]
pub struct Granular {
    pub overlap: f32,
    pub window_shape: f32,
    pub stereo_spread: f32,
    pub use_deterministic_seed: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Spectral {
    pub quantization: f32,
    pub refresh_rate: f32,
    pub phase_randomization: f32,
    pub warp: f32,
}

/// `clouds::Parameters`. Zero-initialised as in Surge (the processor is memset before use).
#[derive(Clone, Copy, Default)]
pub struct Parameters {
    pub position: f32,
    pub size: f32,
    pub pitch: f32,
    pub density: f32,
    pub texture: f32,
    pub dry_wet: f32,
    pub stereo_spread: f32,
    pub feedback: f32,
    pub reverb: f32,
    pub freeze: bool,
    pub trigger: bool,
    pub gate: bool,
    pub granular: Granular,
    pub spectral: Spectral,
}
