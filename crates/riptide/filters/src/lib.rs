// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide `filters` module: native Rust port of sst-filters and sst-waveshapers
//! (Copyright 2019-2025 the Surge Synth Team, GPL-3.0-or-later; see NOTICE.md).
//!
//! Surge runs four voices per SIMD register; this port runs one voice per scalar state with the
//! same per-lane arithmetic.
//!
//! # Voice filter API (QuadFilterChain flow)
//!
//! Per voice and filter slot, own a [`FilterCoefficientMaker`] and one [`FilterUnitState`] per
//! channel (the state owns that voice's comb delay line, allocated in `new`). Per block:
//!
//! ```
//! use symp_riptide_filters::{get_filter_unit, BasicTuningProvider, FilterCoefficientMaker,
//!                            FilterType, FilterUnitState};
//! let provider = BasicTuningProvider; // or &Storage (it implements TuningProvider)
//! let (ty, subtype) = (FilterType::Lp24, 1);
//! let mut cm = FilterCoefficientMaker::new();
//! let mut state_l = FilterUnitState::new(); // allocates the comb delay line, once
//! // on a type/subtype change: state.clear(); cm.reset();  (Surge memsets FU, calls CM.Reset)
//! cm.set_sample_rate_and_block_size(96000.0, 32); // dsamplerate_os, BLOCK_SIZE_OS
//! let f = get_filter_unit(ty, subtype).expect("None only for FilterType::None");
//! let mut block = [0.25f32; 32];
//! for _ in 0..4 {
//!     // cutoff in semitones relative to A440, then reso, type, subtype, tuning provider,
//!     // tuning-adjusted flag, and the extra / extra2 / extra3 model parameters
//!     cm.make_coeffs(12.0, 0.5, ty, subtype, &provider, false, 0.0, 0.0, 0.0);
//!     cm.update_state(&mut state_l); // stereo: same coefficients into a second state
//!     for x in block.iter_mut() {
//!         *x = f(&mut state_l, *x); // kernels ramp c by dc every sample
//!     }
//!     cm.update_coefficients(&state_l); // GetQFB: carry the ramp into the next block
//! }
//! assert!(block.iter().all(|v| v.is_finite()));
//! ```
//!
//! `make_coeffs` low-passes the new targets (`tC = 0.8 tC + 0.2 N`) and sets
//! `dC = (tC - C) / block_size`, exactly as `FilterCoefficientMaker::FromDirect`; the first call
//! after `reset` snaps. [`FilterUnit`] bundles all of this for callers that want one object.
//!
//! Run the voice filters at the oversampled rate, as Surge does: like upstream, the legacy SVF
//! subtypes, the notches and the allpass return NaN when the cutoff (up to +70 semitones,
//! 25.1 kHz) reaches Nyquist of the rate they run at.
//!
//! Waveshapers: [`waveshapers::get_waveshaper`] returns `fn(&mut WaveshaperState, input, drive)`;
//! set `state.init = true` at every block start (as `SurgeVoice::SetQFB` does), or use
//! [`waveshapers::WaveshaperUnit`] for the `wsLPF` average and drive ramp. Tables are built
//! lazily on first use; call [`waveshapers::prepare_tables`] at engine init to keep that off the
//! audio thread.
//!
//! Standalone filters (effects, oscillators): [`biquad::BiquadFilter`],
//! [`cytomic_svf::CytomicSVF`], [`cytomic_tilt`], [`butterworth`], [`linkwitz_riley`],
//! [`half_rate::HalfRateFilter`], [`fast_tilt_noise::FastTiltNoiseFilter`],
//! [`models::cytomic_cascade::CytomicSVFCascade`].
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod biquad;
pub mod butterworth;
pub mod coeff;
pub mod config;
pub mod cytomic_svf;
pub mod cytomic_tilt;
pub mod fast_tilt_noise;
pub mod half_rate;
pub mod linkwitz_riley;
pub(crate) mod local_bb;
pub mod models;
pub mod tuning;
pub mod unit;
pub mod waveshapers;

pub use coeff::{FilterCoefficientMaker, MAX_FB_COMB, MAX_FB_COMB_EXTENDED, N_CM_COEFFS};
pub use config::{FilterType, NUM_FILTER_TYPES, N_SURGE_FILTER_TYPES};
/// `FIRipol_N`: extra floats after the comb delay for wrap-free sinc reads.
pub use local_bb::FIRIPOL_N;
pub use tuning::{BasicTuningProvider, TuningProvider};
pub use unit::{
    get_compensated_filter_unit, get_filter_unit, FilterUnit, FilterUnitFn, FilterUnitState,
    N_FILTER_REGISTERS,
};
