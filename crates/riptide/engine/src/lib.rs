// SPDX-License-Identifier: GPL-3.0-or-later
//! # SYMP Riptide
//!
//! Native pure-Rust hybrid synthesizer for Moan and SexOS: voices, scenes, modulation and the
//! `SympInstrument` front end. A Rust port of the engine of **Surge XT** (Copyright 2018-2026
//! the Surge Synth Team and various authors; 2004-2018 Claes Johanson / Vember Audio),
//! GPL-3.0-or-later; this derivative is GPL-3.0-or-later too. Surge XT and the Surge Synth
//! Team do not endorse SYMP Riptide.
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;
pub use symp_riptide_core as core_;
pub mod formula;
pub mod modulators;
pub mod tilt_noise;
pub mod filter_chain;
pub mod osc_dispatch;
pub mod scene_mod;
pub mod voice;
pub mod synth;
pub mod instrument;
pub mod statics;
pub use instrument::Riptide;
pub mod wsbind;
