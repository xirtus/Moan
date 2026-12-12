// SPDX-License-Identifier: GPL-3.0-or-later
//! Private copies of basic blocks the twist oscillator needs in a form core does not offer yet.
//!
//! - [`lanczos`]: sst-basic-blocks `dsp/LanczosResampler.h` (Copyright 2023 Paul Walker and the
//!   Surge Synth Team), without heap allocation. core's `bb::lanczos_resampler` boxes its
//!   input buffers and kernel tables, and PORTING.md requires oscillators (and their `new`) to
//!   be allocation-free.
//!
//! TODO(dedupe): move to core::bb (an allocation-free variant of `LanczosResampler`).
pub mod lanczos;
