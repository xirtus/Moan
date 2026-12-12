// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of `src/common/dsp/effects/chowdsp/shared/` used by the ChowDSP effects (Surge XT,
//! GPL-3.0-or-later; Jatin Chowdhury, with JUCE-derived pieces under ISC as noted per file).
//!
//! Not ported here: `wdf.h`, `wdf_sse.h` and `omega.h`, which only `bbd_utils` (the Ensemble
//! effect's BBD model, owned by `fx-surge`) uses; none of the five ChowDSP effects need them.
pub mod delay_line;
pub mod fir_filter;
pub mod iir;
pub mod oversampling;
pub mod smoothed_value;
pub mod state_variable_filter;
