// SPDX-License-Identifier: MIT
//! Clouds "parasites" DSP (Copyright 2014 Emilie Gillet, MIT; parasites additions by Matthias
//! Puech, MIT) as built into Parable Instruments Neil, ported to Rust. Includes Oliverb and
//! Resonestor modes, reverse grains and tap-synced delays.

pub mod audio_buffer;
pub mod random;
pub mod oliverb;
pub mod resonestor;
pub mod fft;
pub mod fx;
pub mod players;
pub mod processor;
pub mod pvoc;
pub mod resources;

#[derive(Clone, Copy, Default, Debug)]
pub struct FloatFrame {
    pub l: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct ShortFrame {
    pub l: i16,
    pub r: i16,
}

#[derive(Clone, Copy, Default)]
pub struct Granular {
    pub overlap: f32,
    pub window_shape: f32,
    pub stereo_spread: f32,
    pub use_deterministic_seed: bool,
    pub reverse: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Spectral {
    pub quantization: f32,
    pub refresh_rate: f32,
    pub phase_randomization: f32,
    pub warp: f32,
}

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
