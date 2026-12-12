// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of the sst-basic-blocks / sst-filters / sst-waveshapers pieces used by the
//! effects in this crate (sst-basic-blocks, sst-filters, sst-waveshapers: Copyright 2019-2026
//! Paul Walker and the Surge Synth Team, GPL-3.0-or-later; parts originate in Surge, 2004-2018
//! Claes Johanson / Vember Audio).
//!
//! TODO(dedupe): move to core::bb. These exist only so this crate never waits on core's port;
//! the module names mirror the C++ headers they come from.
//!
//! SIMD registers (`SIMD_M128`) are modelled as `[f32; 4]` and every lane operation is
//! performed in the same order as the C++ so the results match bit for bit (except where a
//! comment says otherwise: `rcp_ps` / `rsqrt_ps` are replaced by exact maths).
#![allow(dead_code)]

pub mod biquad;
pub mod cytomic_svf;
pub mod fast_math;
pub mod fx_mod_control;
pub mod lag;
pub mod lanczos;
pub mod lipol;
pub mod ops;
pub mod params;
pub mod quadrature;
pub mod simple_lfo;
pub mod sinc_delay;
pub mod waveshapers;

pub use ops::F4;
