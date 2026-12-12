// SPDX-License-Identifier: GPL-3.0-or-later
//! Waveshaper binding for the voice filter block: the sst-waveshapers port in the filters crate.
pub use symp_riptide_filters::waveshapers::{get_waveshaper, initialize_waveshaper_register, WaveshaperFn as ShaperFn, WaveshaperState};
