// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of sst-basic-blocks (and Surge `vembertech` / `dsp/utilities`) DSP primitives.
//! sst-basic-blocks: Copyright 2019-2026 Paul Walker and the Surge Synth Team, GPL-3.0-or-later
//! (portions dual-licensed MIT as noted upstream).
//!
//! Module names mirror the C++ header names (`Lag.h` -> `lag`, `BlockInterpolators.h` ->
//! `block_interpolators`, ...), so ported code can be found by its upstream file.
//! SIMD lanes (`SIMD_M128`) are `[f32; 4]` ([`fast_math::F32x4`]).
pub mod rng;
pub mod sinc;
pub mod fast_math;
pub mod special_functions;
pub mod lag;
pub mod lag_collection;
pub mod smoothing_strategies;
pub mod block_interpolators;
pub mod interpolators;
pub mod clippers;
pub mod dc_blocker;
pub mod one_poles;
pub mod pan_laws;
pub mod mid_side;
pub mod follow_slew_and_smooth;
pub mod ballistics;
pub mod vu_peak;
pub mod correlated_noise;
pub mod pink_noise;
pub mod block_ops;
pub mod lipol;
pub mod basic_dsp;
pub mod dsp_utils;
pub mod db_to_linear_provider;
pub mod equal_tuning_provider;
pub mod exp_time_provider;
pub mod two_to_the_x_provider;
pub mod simple_sine_provider;
pub mod six_sines_wave_provider;
pub mod hilbert_transform;
pub mod quadrature_oscillators;
pub mod lanczos_resampler;
pub mod sse_sinc_delay_line;
pub mod oscillator_drift_unison_character;
pub mod elliptic_blep_oscillators;
pub mod dpw_saw_pulse_oscillator;
pub mod biquad;
pub mod sse_complex;
pub mod simple_lfo;
pub mod discrete_stages_envelope;
pub mod adsr_envelope;
pub mod ahdsr_shaped_sc;
pub mod dahd_envelope;
pub mod dahdsr_envelope;
pub mod dar_envelope;
pub mod adar_envelope;
pub mod step_lfo;
pub mod temposync_support;
