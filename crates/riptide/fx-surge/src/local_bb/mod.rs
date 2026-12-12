// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of sst-basic-blocks / sst-filters / sst-waveshapers primitives the ported
//! effects need, until core / the filters crate provide them.
// TODO(dedupe): move to core::bb

pub mod bbd;
pub mod biquad;
pub mod fft_convolver;
pub mod filter_coeff;
pub mod fx_mod_control;
pub mod halfrate;
pub mod lipol;
pub mod misc;
pub mod noise;
pub mod osc;
pub mod resample;
pub mod sine_shapes;
pub mod tilt;
pub mod waveshapers;
