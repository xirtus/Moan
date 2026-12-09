// SPDX-License-Identifier: GPL-3.0-only
//! Closed-loop deterministic acoustic parameter optimizer for calibrating
//! physical models, synthesizers, and DSP patches against target audio recordings.
//!
//! Inspired by closed-loop acoustic calibration workflows (e.g. `bayin` and
//! `wustep/instruments`), [`AcousticFitter`] combines:
//! - Multi-scale spectral and timbral loss powered by [`crate::analyzer`]
//!   (32-band log-frequency MAE, multi-resolution STFT log distance, and
//!   [`TimbreMetrics`] brightness/centroid, attack/envelope, crest factor, and
//!   harmonicity/flatness error).
//! - **Multi-Start Perturbation** using a deterministic `SplitMix64` PRNG.
//! - **Adaptive Coordinate Search** (Hooke-Jeeves pattern search with per-axis
//!   direction memory and adaptive step sizing).
//! - **Nelder-Mead Simplex Polish** respecting continuous bounds and stepped
//!   parameter quantization at every vertex.
//!
//! Because [`FittableInstrument`] is trait-generic and [`CallbackInstrument`]
//! wraps any `FnMut(&[f32], &mut [f32], &mut [f32])`, this optimizer works with
//! any SYMP V3 physical instrument (Violin, Cello, Sax, Trumpet, Piano),
//! `VibeForgeInstrument`, or external synthesizer without extra crate
//! dependencies.

use serde::{Deserialize, Serialize};

use crate::analyzer::{
    analyze_timbre, compute_spectrogram_32, fft_radix2, match_audio, TimbreMetrics,
};

/// Bounds and optional discrete quantization for a single normalized
/// `[0.0, 1.0]` optimization parameter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitParamSpec {
    /// Minimum allowed normalized value (sanitized to `[0.0, 1.0]`).
    pub min: f32,
    /// Maximum allowed normalized value (sanitized to `[min, 1.0]`).
    pub max: f32,
    /// Optional discrete step count within `[min, max]`.
    /// When `Some(n)` with `n >= 2`, values snap to `n` evenly spaced levels
    /// including `min` and `max`. `None` or `Some(0 | 1)` is continuous.
    pub steps: Option<u32>,
}

impl Default for FitParamSpec {
    fn default() -> Self {
        Self::unit()
    }
}

impl FitParamSpec {
    /// Continuous parameter spanning the full `[0.0, 1.0]` normalized range.
    pub const fn unit() -> Self {
        Self {
            min: 0.0,
            max: 1.0,
            steps: None,
        }
    }

    /// Continuous parameter spanning `[min, max]` (clamped to `[0.0, 1.0]`).
    pub fn continuous(min: f32, max: f32) -> Self {
        let (lo, hi) = sanitize_bounds(min, max);
        Self {
            min: lo,
            max: hi,
            steps: None,
        }
    }

    /// Discrete stepped parameter spanning `[min, max]` with `steps` levels.
    pub fn stepped(min: f32, max: f32, steps: u32) -> Self {
        let (lo, hi) = sanitize_bounds(min, max);
        Self {
            min: lo,
            max: hi,
            steps: if steps >= 2 { Some(steps) } else { None },
        }
    }

    /// Returns `true` if the parameter range is collapsed (`max - min < 1e-6`).
    pub fn is_fixed(&self) -> bool {
        let (lo, hi) = sanitize_bounds(self.min, self.max);
        (hi - lo) < 1.0e-6
    }

    /// Returns the discrete step increment if stepped, or `0.0` if continuous.
    pub fn step_size(&self) -> f32 {
        let (lo, hi) = sanitize_bounds(self.min, self.max);
        match self.steps {
            Some(n) if n >= 2 && hi > lo => (hi - lo) / ((n - 1) as f32),
            _ => 0.0,
        }
    }

    /// Clamps `value` to `[min, max]` and snaps to the nearest discrete step
    /// if `steps >= 2`. Non-finite inputs fall back to the midpoint.
    pub fn quantize(&self, value: f32) -> f32 {
        let (lo, hi) = sanitize_bounds(self.min, self.max);
        let finite = if value.is_finite() {
            value
        } else {
            0.5 * (lo + hi)
        };
        let clamped = finite.clamp(lo, hi);
        match self.steps {
            Some(n) if n >= 2 && (hi - lo) > 1.0e-7 => {
                let intervals = (n - 1) as f32;
                let norm = (clamped - lo) / (hi - lo);
                let snapped = (norm * intervals).round() / intervals;
                (lo + snapped * (hi - lo)).clamp(lo, hi)
            }
            _ => clamped,
        }
    }
}

fn sanitize_bounds(min: f32, max: f32) -> (f32, f32) {
    let lo = if min.is_finite() {
        min.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hi = if max.is_finite() {
        max.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if lo <= hi {
        (lo, hi)
    } else {
        (hi, lo)
    }
}

/// Trait implemented by any synthesizer, physical model, or DSP patch that can
/// be calibrated by [`AcousticFitter`].
pub trait FittableInstrument {
    /// Number of optimizable normalized `[0.0, 1.0]` parameters.
    fn param_count(&self) -> usize;

    /// Per-parameter bounds and stepped quantization specs.
    /// Defaults to continuous `[0.0, 1.0]` for every parameter.
    fn param_specs(&self) -> Vec<FitParamSpec> {
        vec![FitParamSpec::unit(); self.param_count()]
    }

    /// Initial normalized parameter vector.
    /// Defaults to `0.5` quantized to each parameter's [`FitParamSpec`].
    fn initial_params(&self) -> Vec<f32> {
        self.param_specs()
            .into_iter()
            .map(|spec| spec.quantize(0.5))
            .collect()
    }

    /// Renders stereo audio (`out_l`, `out_r`) for the supplied normalized
    /// `params` slice (`params.len() == param_count()`).
    ///
    /// Implementations should reset internal voice/filter state before rendering
    /// so repeated calls with identical parameters produce identical audio.
    fn render(&mut self, params: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
}

/// Adapter that wraps any `FnMut(&[f32], &mut [f32], &mut [f32])` closure as a
/// [`FittableInstrument`].
pub struct CallbackInstrument<F>
where
    F: FnMut(&[f32], &mut [f32], &mut [f32]),
{
    specs: Vec<FitParamSpec>,
    initial: Vec<f32>,
    render_fn: F,
}

impl<F> CallbackInstrument<F>
where
    F: FnMut(&[f32], &mut [f32], &mut [f32]),
{
    /// Creates a callback instrument with `param_count` continuous `[0.0, 1.0]`
    /// parameters initialized to `0.5`.
    pub fn new(param_count: usize, render_fn: F) -> Self {
        let specs = vec![FitParamSpec::unit(); param_count];
        let initial = vec![0.5_f32; param_count];
        Self {
            specs,
            initial,
            render_fn,
        }
    }

    /// Creates a callback instrument with explicit parameter specs and initial
    /// normalized values.
    pub fn with_specs(specs: Vec<FitParamSpec>, initial: Vec<f32>, render_fn: F) -> Self {
        let sanitized_initial = normalize_param_vec(&initial, &specs);
        Self {
            specs,
            initial: sanitized_initial,
            render_fn,
        }
    }

    /// Overrides the initial normalized parameter vector.
    pub fn with_initial(mut self, initial: Vec<f32>) -> Self {
        self.initial = normalize_param_vec(&initial, &self.specs);
        self
    }
}

impl<F> FittableInstrument for CallbackInstrument<F>
where
    F: FnMut(&[f32], &mut [f32], &mut [f32]),
{
    fn param_count(&self) -> usize {
        self.specs.len()
    }

    fn param_specs(&self) -> Vec<FitParamSpec> {
        self.specs.clone()
    }

    fn initial_params(&self) -> Vec<f32> {
        self.initial.clone()
    }

    fn render(&mut self, params: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        (self.render_fn)(params, out_l, out_r);
    }
}

/// Configuration for [`AcousticFitter`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitConfig {
    /// Audio sample rate in Hz (clamped internally to `>= 8_000`).
    pub sample_rate: u32,
    /// Maximum total objective evaluations across all optimization phases.
    pub max_evaluations: usize,
    /// Number of deterministic multi-start runs (including the initial point).
    pub multi_starts: usize,
    /// Initial coordinate-search step size in normalized `[0.0, 1.0]` units.
    pub initial_step: f32,
    /// Minimum coordinate-search step size before stopping refinement.
    pub min_step: f32,
    /// Whether to run a Nelder-Mead simplex polish phase after coordinate search.
    pub enable_nelder_mead: bool,
    /// Maximum Nelder-Mead simplex iterations during the polish phase.
    pub nelder_mead_iters: usize,
    /// Deterministic PRNG seed for multi-start perturbations.
    pub seed: u64,
    /// Weight for 32-band log-frequency MAE (dB / 24.0).
    pub spectral_band_weight: f32,
    /// Weight for multi-resolution STFT log-magnitude distance.
    pub stft_weight: f32,
    /// Weight for spectral centroid / brightness error.
    pub centroid_weight: f32,
    /// Weight for temporal attack and envelope correlation error.
    pub attack_weight: f32,
    /// Weight for crest factor (peak-to-RMS dB) error.
    pub crest_weight: f32,
    /// Weight for harmonicity, flatness, and zero-crossing timbre error.
    pub timbre_weight: f32,
    /// Optional explicit parameter specs overriding `instrument.param_specs()`.
    pub param_specs: Option<Vec<FitParamSpec>>,
    /// Optional explicit starting parameters overriding `instrument.initial_params()`.
    pub initial_params: Option<Vec<f32>>,
}

impl Default for FitConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            max_evaluations: 160,
            multi_starts: 3,
            initial_step: 0.25,
            min_step: 0.015,
            enable_nelder_mead: true,
            nelder_mead_iters: 40,
            seed: 0x5EED_CAFE_1234_5678,
            spectral_band_weight: 0.35,
            stft_weight: 0.25,
            centroid_weight: 0.15,
            attack_weight: 0.10,
            crest_weight: 0.08,
            timbre_weight: 0.07,
            param_specs: None,
            initial_params: None,
        }
    }
}

/// Evaluated parameter vector with its scalar loss and per-metric breakdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitCandidate {
    /// Normalized `[0.0, 1.0]` parameter vector (quantized to [`FitParamSpec`]).
    pub params: Vec<f32>,
    /// Combined weighted acoustic loss (lower is better; `0.0` is an exact match).
    pub loss: f32,
    /// Mean absolute error across the 32 log-frequency bands in dB.
    pub spectral_mae_db: f32,
    /// Multi-resolution STFT log-magnitude distance from [`match_audio`].
    pub stft_log_distance: f32,
    /// Absolute spectral centroid difference in Hz.
    pub centroid_error_hz: f32,
    /// Absolute attack time difference in milliseconds.
    pub attack_error_ms: f32,
    /// Absolute crest factor (`peak_dbfs - rms_dbfs`) difference in dB.
    pub crest_error_db: f32,
    /// Signed per-band spectral error (`candidate_db - target_db`) across 32 log bands.
    pub band_errors_db: [f32; 32],
}

impl FitCandidate {
    fn zero(params: Vec<f32>) -> Self {
        Self {
            params,
            loss: 0.0,
            spectral_mae_db: 0.0,
            stft_log_distance: 0.0,
            centroid_error_hz: 0.0,
            attack_error_ms: 0.0,
            crest_error_db: 0.0,
            band_errors_db: [0.0; 32],
        }
    }
}

/// Summary report returned by [`AcousticFitter::fit`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitReport {
    /// Loss at the initial parameter vector.
    pub initial_loss: f32,
    /// Lowest loss achieved across all optimization phases.
    pub final_loss: f32,
    /// Percentage loss reduction: `(initial_loss - final_loss) / initial_loss * 100.0`.
    pub improvement_pct: f32,
    /// Best normalized `[0.0, 1.0]` parameter vector found.
    pub best_params: Vec<f32>,
    /// Number of optimization iterations (coordinate sweeps + Nelder-Mead steps).
    pub iterations: usize,
    /// Total number of instrument render + loss evaluations performed.
    pub evaluations: usize,
    /// Signed per-band spectral error (`candidate_db - target_db`) for `best_params`.
    pub band_errors_db: [f32; 32],
    /// Center frequency in Hz for each of the 32 log-frequency bands.
    pub band_centers_hz: [f32; 32],
    /// Full breakdown of the initial candidate.
    pub initial_candidate: FitCandidate,
    /// Full breakdown of the best candidate.
    pub best_candidate: FitCandidate,
    /// Monotonically improving sequence of best candidates discovered over time.
    pub history: Vec<FitCandidate>,
}

/// Deterministic `SplitMix64` PRNG for reproducible multi-start perturbations.
#[derive(Clone, Debug)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform `f32` in `[0.0, 1.0]`.
    fn next_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }
}

/// Precomputed target descriptors so target analysis runs once per fit.
struct TargetProfile<'a> {
    mono: &'a [f32],
    sample_rate: u32,
    metrics: TimbreMetrics,
    band_centers_hz: [f32; 32],
    crest_db: f32,
}

impl<'a> TargetProfile<'a> {
    fn from_mono(mono: &'a [f32], sample_rate: u32) -> Self {
        let sr = sample_rate.max(8_000);
        let metrics = analyze_timbre(mono, sr);
        let spec = compute_spectrogram_32(mono, sr);
        let crest_db = (metrics.peak_dbfs - metrics.rms_dbfs).max(0.0);
        Self {
            mono,
            sample_rate: sr,
            metrics,
            band_centers_hz: spec.band_centers_hz,
            crest_db,
        }
    }
}

/// Closed-loop acoustic parameter optimizer.
#[derive(Clone, Debug)]
pub struct AcousticFitter {
    config: FitConfig,
}

impl Default for AcousticFitter {
    fn default() -> Self {
        Self::new(FitConfig::default())
    }
}

impl AcousticFitter {
    /// Creates a new [`AcousticFitter`] with the given [`FitConfig`].
    pub fn new(config: FitConfig) -> Self {
        Self { config }
    }

    /// Creates a new [`AcousticFitter`] with default settings.
    pub fn with_default_config() -> Self {
        Self::default()
    }

    /// Returns a reference to the active [`FitConfig`].
    pub fn config(&self) -> &FitConfig {
        &self.config
    }

    /// Evaluates a single candidate parameter vector against `target_mono`.
    pub fn evaluate(
        &self,
        instrument: &mut impl FittableInstrument,
        params: &[f32],
        target_mono: &[f32],
    ) -> FitCandidate {
        let specs = self.resolve_specs(instrument);
        let q_params = normalize_param_vec(params, &specs);
        if target_mono.is_empty() {
            return FitCandidate::zero(q_params);
        }
        let target = TargetProfile::from_mono(target_mono, self.config.sample_rate);
        let mut out_l = vec![0.0_f32; target_mono.len()];
        let mut out_r = vec![0.0_f32; target_mono.len()];
        let mut mono = vec![0.0_f32; target_mono.len()];
        self.evaluate_internal(
            instrument,
            &q_params,
            &target,
            &mut out_l,
            &mut out_r,
            &mut mono,
        )
    }

    /// Fits `instrument` to a mono target audio recording.
    pub fn fit(
        &self,
        instrument: &mut impl FittableInstrument,
        target_mono: &[f32],
    ) -> FitReport {
        let specs = self.resolve_specs(instrument);
        let dim = specs.len();
        let initial_raw = self
            .config
            .initial_params
            .clone()
            .unwrap_or_else(|| instrument.initial_params());
        let initial_params = normalize_param_vec(&initial_raw, &specs);

        let sr = self.config.sample_rate.max(8_000);
        let target = TargetProfile::from_mono(target_mono, sr);

        if target_mono.is_empty() || dim == 0 {
            let zero_cand = FitCandidate::zero(initial_params.clone());
            return FitReport {
                initial_loss: 0.0,
                final_loss: 0.0,
                improvement_pct: 0.0,
                best_params: initial_params,
                iterations: 0,
                evaluations: 0,
                band_errors_db: [0.0; 32],
                band_centers_hz: target.band_centers_hz,
                initial_candidate: zero_cand.clone(),
                best_candidate: zero_cand.clone(),
                history: vec![zero_cand],
            };
        }

        let n = target_mono.len();
        let mut out_l = vec![0.0_f32; n];
        let mut out_r = vec![0.0_f32; n];
        let mut mono = vec![0.0_f32; n];

        let max_evals = self.config.max_evaluations.max(1);
        let initial_candidate = self.evaluate_internal(
            instrument,
            &initial_params,
            &target,
            &mut out_l,
            &mut out_r,
            &mut mono,
        );
        let mut evaluations = 1usize;
        let mut iterations = 0usize;
        let mut global_best = initial_candidate.clone();
        let mut history = vec![initial_candidate.clone()];

        let active_dims = specs.iter().filter(|s| !s.is_fixed()).count();
        if active_dims == 0 || max_evals <= 1 {
            return build_report(
                initial_candidate,
                global_best,
                iterations,
                evaluations,
                target.band_centers_hz,
                history,
            );
        }

        // Reserve a portion of evaluation budget for Nelder-Mead polish if enabled.
        let nm_reserve = if self.config.enable_nelder_mead && self.config.nelder_mead_iters > 0 {
            let min_nm = dim.saturating_add(4);
            let target_nm = (max_evals / 4).max(min_nm);
            if max_evals > min_nm + 4 {
                target_nm.min(max_evals / 2)
            } else {
                0
            }
        } else {
            0
        };
        let coord_budget_total = max_evals.saturating_sub(nm_reserve);

        let multi_starts = self.config.multi_starts.max(1);
        let mut rng = SplitMix64::new(self.config.seed);

        // Phase 1: Multi-Start Adaptive Coordinate Search (Hooke-Jeeves pattern search)
        for start_idx in 0..multi_starts {
            if evaluations >= coord_budget_total {
                break;
            }
            let remaining_starts = multi_starts - start_idx;
            let remaining_budget = coord_budget_total.saturating_sub(evaluations);
            let start_limit = evaluations + (remaining_budget / remaining_starts).max(1);

            let mut current = if start_idx == 0 {
                initial_candidate.clone()
            } else {
                let candidate_params = sample_perturbed_start(
                    &global_best.params,
                    &specs,
                    start_idx,
                    &mut rng,
                );
                let cand = self.evaluate_internal(
                    instrument,
                    &candidate_params,
                    &target,
                    &mut out_l,
                    &mut out_r,
                    &mut mono,
                );
                evaluations += 1;
                if cand.loss + 1.0e-7 < global_best.loss {
                    global_best = cand.clone();
                    history.push(cand.clone());
                }
                cand
            };

            let mut step = sanitize_step(self.config.initial_step, 0.25, 0.02, 0.5);
            let min_step = sanitize_step(self.config.min_step, 0.015, 0.002, step);
            let mut preferred_dir = vec![1.0_f32; dim];

            while evaluations < start_limit && step >= min_step {
                let sweep_start = current.params.clone();
                let mut improved_in_sweep = false;
                iterations += 1;

                for p in 0..dim {
                    if evaluations >= start_limit {
                        break;
                    }
                    let spec = &specs[p];
                    if spec.is_fixed() {
                        continue;
                    }
                    let effective_step = step.max(spec.step_size());
                    let orig_val = current.params[p];
                    let dir_first = preferred_dir[p];

                    for dir in [dir_first, -dir_first] {
                        if evaluations >= start_limit {
                            break;
                        }
                        let proposed = spec.quantize(orig_val + dir * effective_step);
                        if (proposed - orig_val).abs() < 1.0e-6 {
                            continue;
                        }
                        let mut trial = current.params.clone();
                        trial[p] = proposed;
                        let cand = self.evaluate_internal(
                            instrument,
                            &trial,
                            &target,
                            &mut out_l,
                            &mut out_r,
                            &mut mono,
                        );
                        evaluations += 1;

                        if cand.loss + 1.0e-6 < current.loss {
                            current = cand;
                            preferred_dir[p] = dir;
                            improved_in_sweep = true;
                            if current.loss + 1.0e-7 < global_best.loss {
                                global_best = current.clone();
                                history.push(current.clone());
                            }
                            break;
                        }
                    }
                }

                // Hooke-Jeeves pattern extrapolation along net sweep displacement
                if improved_in_sweep && evaluations < start_limit {
                    let mut extrap = Vec::with_capacity(dim);
                    let mut moved = false;
                    for p in 0..dim {
                        let delta = current.params[p] - sweep_start[p];
                        let q = specs[p].quantize(current.params[p] + delta);
                        if (q - current.params[p]).abs() >= 1.0e-6 {
                            moved = true;
                        }
                        extrap.push(q);
                    }
                    if moved {
                        let cand = self.evaluate_internal(
                            instrument,
                            &extrap,
                            &target,
                            &mut out_l,
                            &mut out_r,
                            &mut mono,
                        );
                        evaluations += 1;
                        if cand.loss + 1.0e-6 < current.loss {
                            current = cand;
                            if current.loss + 1.0e-7 < global_best.loss {
                                global_best = current.clone();
                                history.push(current.clone());
                            }
                        }
                    }
                    step = (step * 1.1).min(0.5);
                } else {
                    step *= 0.5;
                }
            }
        }

        // Phase 2: Nelder-Mead Simplex Polish around global_best
        if self.config.enable_nelder_mead
            && self.config.nelder_mead_iters > 0
            && evaluations + dim + 1 <= max_evals
        {
            self.nelder_mead_polish(
                instrument,
                &specs,
                &target,
                max_evals,
                &mut evaluations,
                &mut iterations,
                &mut global_best,
                &mut history,
                &mut out_l,
                &mut out_r,
                &mut mono,
            );
        }

        build_report(
            initial_candidate,
            global_best,
            iterations,
            evaluations,
            target.band_centers_hz,
            history,
        )
    }

    /// Fits `instrument` to a stereo target recording (mixed down to mono for
    /// spectral/timbre evaluation).
    pub fn fit_stereo(
        &self,
        instrument: &mut impl FittableInstrument,
        target_l: &[f32],
        target_r: &[f32],
    ) -> FitReport {
        let len = target_l.len().min(target_r.len());
        let mut mono = Vec::with_capacity(len);
        for i in 0..len {
            let l = if target_l[i].is_finite() {
                target_l[i]
            } else {
                0.0
            };
            let r = if target_r[i].is_finite() {
                target_r[i]
            } else {
                0.0
            };
            mono.push(0.5 * (l + r));
        }
        self.fit(instrument, &mono)
    }

    /// Convenience wrapper that fits a render closure
    /// `FnMut(&[f32], &mut [f32], &mut [f32])` directly without implementing
    /// [`FittableInstrument`] manually.
    pub fn fit_callback<F>(
        &self,
        param_count: usize,
        target_mono: &[f32],
        render_fn: F,
    ) -> FitReport
    where
        F: FnMut(&[f32], &mut [f32], &mut [f32]),
    {
        let mut wrapped = CallbackInstrument::new(param_count, render_fn);
        self.fit(&mut wrapped, target_mono)
    }

    /// Evaluates a candidate parameter vector across all conditions in `target`.
    pub fn evaluate_multi(
        &self,
        instrument: &mut impl MultiConditionInstrument,
        params: &[f32],
        target: &MultiConditionTarget,
    ) -> FitCandidate {
        let expected = instrument.param_count();
        let mut specs = self
            .config
            .param_specs
            .clone()
            .unwrap_or_else(|| instrument.param_specs());
        specs.resize_with(expected, FitParamSpec::unit);
        let q_params = normalize_param_vec(params, &specs);
        if target.conditions.is_empty() {
            return FitCandidate::zero(q_params);
        }
        let sr = target.sample_rate.max(8_000);
        let compiled = MultiTargetCompiled::from_target(target, sr);
        let max_len = compiled
            .conds
            .iter()
            .map(|c| c.profile.mono.len())
            .max()
            .unwrap_or(0);
        let mut scratch = MultiEvalScratch::new(compiled.conds.len(), max_len);
        self.evaluate_multi_internal(instrument, &q_params, target, &compiled, &mut scratch)
    }

    /// Fits `instrument` simultaneously across multiple acoustic conditions (`pp`, `ff`,
    /// continuous phrasing/legato, > 6 kHz hiss ratio, HNR, and *pp*-to-*ff* harmonic bloom).
    pub fn fit_multi(
        &self,
        instrument: &mut impl MultiConditionInstrument,
        target: &MultiConditionTarget,
    ) -> FitReport {
        let expected = instrument.param_count();
        let mut specs = self
            .config
            .param_specs
            .clone()
            .unwrap_or_else(|| instrument.param_specs());
        specs.resize_with(expected, FitParamSpec::unit);
        let dim = specs.len();

        let initial_raw = self
            .config
            .initial_params
            .clone()
            .unwrap_or_else(|| instrument.initial_params());
        let initial_params = normalize_param_vec(&initial_raw, &specs);

        let sr = target.sample_rate.max(8_000);
        let compiled = MultiTargetCompiled::from_target(target, sr);
        let band_centers_hz = compiled
            .conds
            .first()
            .map(|c| c.profile.band_centers_hz)
            .unwrap_or_else(|| compute_spectrogram_32(&[0.0], sr).band_centers_hz);

        if compiled.conds.is_empty() || dim == 0 {
            let zero_cand = FitCandidate::zero(initial_params.clone());
            return FitReport {
                initial_loss: 0.0,
                final_loss: 0.0,
                improvement_pct: 0.0,
                best_params: initial_params,
                iterations: 0,
                evaluations: 0,
                band_errors_db: [0.0; 32],
                band_centers_hz,
                initial_candidate: zero_cand.clone(),
                best_candidate: zero_cand.clone(),
                history: vec![zero_cand],
            };
        }

        let max_len = compiled
            .conds
            .iter()
            .map(|c| c.profile.mono.len())
            .max()
            .unwrap_or(0);
        let mut scratch = MultiEvalScratch::new(compiled.conds.len(), max_len);

        let max_evals = self.config.max_evaluations.max(1);
        let initial_candidate = self.evaluate_multi_internal(
            instrument,
            &initial_params,
            target,
            &compiled,
            &mut scratch,
        );
        let mut evaluations = 1usize;
        let mut iterations = 0usize;
        let mut global_best = initial_candidate.clone();
        let mut history = vec![initial_candidate.clone()];

        let active_dims = specs.iter().filter(|s| !s.is_fixed()).count();
        if active_dims == 0 || max_evals <= 1 {
            return build_report(
                initial_candidate,
                global_best,
                iterations,
                evaluations,
                band_centers_hz,
                history,
            );
        }

        let nm_reserve = if self.config.enable_nelder_mead && self.config.nelder_mead_iters > 0 {
            let min_nm = dim.saturating_add(4);
            let target_nm = (max_evals / 4).max(min_nm);
            if max_evals > min_nm + 4 {
                target_nm.min(max_evals / 2)
            } else {
                0
            }
        } else {
            0
        };
        let coord_budget_total = max_evals.saturating_sub(nm_reserve);

        let multi_starts = self.config.multi_starts.max(1);
        let mut rng = SplitMix64::new(self.config.seed);

        for start_idx in 0..multi_starts {
            if evaluations >= coord_budget_total {
                break;
            }
            let remaining_starts = multi_starts - start_idx;
            let remaining_budget = coord_budget_total.saturating_sub(evaluations);
            let start_limit = evaluations + (remaining_budget / remaining_starts).max(1);

            let mut current = if start_idx == 0 {
                initial_candidate.clone()
            } else {
                let candidate_params = sample_perturbed_start(
                    &global_best.params,
                    &specs,
                    start_idx,
                    &mut rng,
                );
                let cand = self.evaluate_multi_internal(
                    instrument,
                    &candidate_params,
                    target,
                    &compiled,
                    &mut scratch,
                );
                evaluations += 1;
                if cand.loss + 1.0e-7 < global_best.loss {
                    global_best = cand.clone();
                    history.push(cand.clone());
                }
                cand
            };

            let mut step = sanitize_step(self.config.initial_step, 0.25, 0.02, 0.5);
            let min_step = sanitize_step(self.config.min_step, 0.015, 0.002, step);
            let mut preferred_dir = vec![1.0_f32; dim];

            while evaluations < start_limit && step >= min_step {
                let sweep_start = current.params.clone();
                let mut improved_in_sweep = false;
                iterations += 1;

                for p in 0..dim {
                    if evaluations >= start_limit {
                        break;
                    }
                    let spec = &specs[p];
                    if spec.is_fixed() {
                        continue;
                    }
                    let effective_step = step.max(spec.step_size());
                    let orig_val = current.params[p];
                    let dir_first = preferred_dir[p];

                    for dir in [dir_first, -dir_first] {
                        if evaluations >= start_limit {
                            break;
                        }
                        let proposed = spec.quantize(orig_val + dir * effective_step);
                        if (proposed - orig_val).abs() < 1.0e-6 {
                            continue;
                        }
                        let mut trial = current.params.clone();
                        trial[p] = proposed;
                        let cand = self.evaluate_multi_internal(
                            instrument,
                            &trial,
                            target,
                            &compiled,
                            &mut scratch,
                        );
                        evaluations += 1;

                        if cand.loss + 1.0e-6 < current.loss {
                            current = cand;
                            preferred_dir[p] = dir;
                            improved_in_sweep = true;
                            if current.loss + 1.0e-7 < global_best.loss {
                                global_best = current.clone();
                                history.push(current.clone());
                            }
                            break;
                        }
                    }
                }

                if improved_in_sweep && evaluations < start_limit {
                    let mut extrap = Vec::with_capacity(dim);
                    let mut moved = false;
                    for p in 0..dim {
                        let delta = current.params[p] - sweep_start[p];
                        let q = specs[p].quantize(current.params[p] + delta);
                        if (q - current.params[p]).abs() >= 1.0e-6 {
                            moved = true;
                        }
                        extrap.push(q);
                    }
                    if moved {
                        let cand = self.evaluate_multi_internal(
                            instrument,
                            &extrap,
                            target,
                            &compiled,
                            &mut scratch,
                        );
                        evaluations += 1;
                        if cand.loss + 1.0e-6 < current.loss {
                            current = cand;
                            if current.loss + 1.0e-7 < global_best.loss {
                                global_best = current.clone();
                                history.push(current.clone());
                            }
                        }
                    }
                    step = (step * 1.1).min(0.5);
                } else {
                    step *= 0.5;
                }
            }
        }

        if self.config.enable_nelder_mead
            && self.config.nelder_mead_iters > 0
            && evaluations + dim + 1 <= max_evals
        {
            self.nelder_mead_polish_multi(
                instrument,
                &specs,
                target,
                &compiled,
                max_evals,
                &mut evaluations,
                &mut iterations,
                &mut global_best,
                &mut history,
                &mut scratch,
            );
        }

        build_report(
            initial_candidate,
            global_best,
            iterations,
            evaluations,
            band_centers_hz,
            history,
        )
    }

    fn resolve_specs(&self, instrument: &impl FittableInstrument) -> Vec<FitParamSpec> {
        let expected = instrument.param_count();
        let mut specs = self
            .config
            .param_specs
            .clone()
            .unwrap_or_else(|| instrument.param_specs());
        specs.resize_with(expected, FitParamSpec::unit);
        specs
    }

    fn evaluate_internal(
        &self,
        instrument: &mut impl FittableInstrument,
        params: &[f32],
        target: &TargetProfile<'_>,
        out_l: &mut [f32],
        out_r: &mut [f32],
        mono: &mut [f32],
    ) -> FitCandidate {
        out_l.fill(0.0);
        out_r.fill(0.0);
        instrument.render(params, out_l, out_r);

        for i in 0..mono.len() {
            let l = if out_l[i].is_finite() { out_l[i] } else { 0.0 };
            let r = if out_r[i].is_finite() { out_r[i] } else { 0.0 };
            mono[i] = 0.5 * (l + r);
        }

        let match_rep = match_audio(mono, target.mono, target.sample_rate);
        let cand_metrics = analyze_timbre(mono, target.sample_rate);

        let mut band_errors_db = [0.0_f32; 32];
        let mut band_abs_sum = 0.0_f32;
        for b in 0..32 {
            let d = if match_rep.band_deltas_db[b].is_finite() {
                match_rep.band_deltas_db[b]
            } else {
                0.0
            };
            band_errors_db[b] = d;
            band_abs_sum += d.abs();
        }
        let spectral_mae_db = band_abs_sum / 32.0;
        let band_loss = spectral_mae_db / 24.0;

        let stft_log_distance = if match_rep.stft_log_distance.is_finite() {
            match_rep.stft_log_distance.max(0.0)
        } else {
            10.0
        };

        let centroid_error_hz =
            (cand_metrics.spectral_centroid_hz - target.metrics.spectral_centroid_hz).abs();
        let centroid_loss = centroid_error_hz / target.metrics.spectral_centroid_hz.max(200.0);

        let attack_error_ms = (cand_metrics.attack_time_ms - target.metrics.attack_time_ms).abs();
        let attack_norm = (attack_error_ms / target.metrics.attack_time_ms.max(20.0)).min(4.0);
        let env_corr = if match_rep.envelope_correlation.is_finite() {
            match_rep.envelope_correlation.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let env_loss = 0.5 * (1.0 - env_corr);
        let attack_loss = 0.5 * attack_norm + 0.5 * env_loss;

        let cand_crest_db = (cand_metrics.peak_dbfs - cand_metrics.rms_dbfs).max(0.0);
        let crest_error_db = (cand_crest_db - target.crest_db).abs();
        let crest_loss = crest_error_db / 12.0;

        let harm_err = (cand_metrics.harmonicity_ratio - target.metrics.harmonicity_ratio).abs();
        let flat_err = (cand_metrics.spectral_flatness - target.metrics.spectral_flatness).abs();
        let zcr_err =
            (cand_metrics.zero_crossing_rate - target.metrics.zero_crossing_rate).abs() * 4.0;
        let timbre_loss = harm_err + flat_err + zcr_err;

        let w_band = sanitize_weight(self.config.spectral_band_weight);
        let w_stft = sanitize_weight(self.config.stft_weight);
        let w_cent = sanitize_weight(self.config.centroid_weight);
        let w_atk = sanitize_weight(self.config.attack_weight);
        let w_crest = sanitize_weight(self.config.crest_weight);
        let w_timbre = sanitize_weight(self.config.timbre_weight);

        let raw_loss = w_band * band_loss
            + w_stft * stft_log_distance
            + w_cent * centroid_loss
            + w_atk * attack_loss
            + w_crest * crest_loss
            + w_timbre * timbre_loss;
        let loss = if raw_loss.is_finite() {
            raw_loss.max(0.0)
        } else {
            1.0e6
        };

        FitCandidate {
            params: params.to_vec(),
            loss,
            spectral_mae_db,
            stft_log_distance,
            centroid_error_hz,
            attack_error_ms,
            crest_error_db,
            band_errors_db,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn nelder_mead_polish(
        &self,
        instrument: &mut impl FittableInstrument,
        specs: &[FitParamSpec],
        target: &TargetProfile<'_>,
        max_evals: usize,
        evaluations: &mut usize,
        iterations: &mut usize,
        global_best: &mut FitCandidate,
        history: &mut Vec<FitCandidate>,
        out_l: &mut [f32],
        out_r: &mut [f32],
        mono: &mut [f32],
    ) {
        let dim = specs.len();
        let mut simplex: Vec<FitCandidate> = Vec::with_capacity(dim + 1);
        simplex.push(global_best.clone());

        for axis in 0..dim {
            if *evaluations >= max_evals {
                break;
            }
            let spec = &specs[axis];
            let mut vertex = global_best.params.clone();
            if !spec.is_fixed() {
                let delta = 0.08_f32.max(spec.step_size());
                let up = spec.quantize(vertex[axis] + delta);
                let down = spec.quantize(vertex[axis] - delta);
                vertex[axis] = if (up - vertex[axis]).abs() >= 1.0e-6 {
                    up
                } else {
                    down
                };
            }
            let cand = self.evaluate_internal(instrument, &vertex, target, out_l, out_r, mono);
            *evaluations += 1;
            if cand.loss + 1.0e-7 < global_best.loss {
                *global_best = cand.clone();
                history.push(cand.clone());
            }
            simplex.push(cand);
        }

        if simplex.len() < 2 {
            return;
        }

        let alpha = 1.0_f32;
        let gamma = 2.0_f32;
        let rho = 0.5_f32;
        let sigma = 0.5_f32;
        let last_idx = simplex.len() - 1;
        let second_worst_idx = last_idx.saturating_sub(1);

        for _ in 0..self.config.nelder_mead_iters {
            if *evaluations >= max_evals {
                break;
            }
            simplex.sort_by(|a, b| a.loss.total_cmp(&b.loss));

            let spread = simplex[last_idx].loss - simplex[0].loss;
            if spread < 1.0e-5 {
                break;
            }
            *iterations += 1;

            // Centroid of all vertices except the worst
            let mut centroid = vec![0.0_f32; dim];
            let count = last_idx as f32;
            for v in &simplex[..last_idx] {
                for (c, &p) in centroid.iter_mut().zip(v.params.iter()) {
                    *c += p;
                }
            }
            for c in &mut centroid {
                *c /= count;
            }

            // Reflection
            let reflected_params = combine_and_quantize(
                &centroid,
                &simplex[last_idx].params,
                alpha,
                specs,
            );
            let reflected =
                self.evaluate_internal(instrument, &reflected_params, target, out_l, out_r, mono);
            *evaluations += 1;
            if reflected.loss + 1.0e-7 < global_best.loss {
                *global_best = reflected.clone();
                history.push(reflected.clone());
            }

            if reflected.loss < simplex[second_worst_idx].loss
                && reflected.loss >= simplex[0].loss
            {
                simplex[last_idx] = reflected;
                continue;
            }

            // Expansion
            if reflected.loss < simplex[0].loss && *evaluations < max_evals {
                let expanded_params = combine_and_quantize(
                    &centroid,
                    &simplex[last_idx].params,
                    gamma,
                    specs,
                );
                let expanded = self.evaluate_internal(
                    instrument,
                    &expanded_params,
                    target,
                    out_l,
                    out_r,
                    mono,
                );
                *evaluations += 1;
                if expanded.loss + 1.0e-7 < global_best.loss {
                    *global_best = expanded.clone();
                    history.push(expanded.clone());
                }
                if expanded.loss < reflected.loss {
                    simplex[last_idx] = expanded;
                } else {
                    simplex[last_idx] = reflected;
                }
                continue;
            }

            // Contraction
            if *evaluations < max_evals {
                let contracted_params = combine_and_quantize(
                    &centroid,
                    &simplex[last_idx].params,
                    -rho,
                    specs,
                );
                let contracted = self.evaluate_internal(
                    instrument,
                    &contracted_params,
                    target,
                    out_l,
                    out_r,
                    mono,
                );
                *evaluations += 1;
                if contracted.loss + 1.0e-7 < global_best.loss {
                    *global_best = contracted.clone();
                    history.push(contracted.clone());
                }
                if contracted.loss < simplex[last_idx].loss {
                    simplex[last_idx] = contracted;
                    continue;
                }
            }

            // Shrink toward best vertex
            let best_params = simplex[0].params.clone();
            for v_idx in 1..simplex.len() {
                if *evaluations >= max_evals {
                    break;
                }
                let mut shrunk = Vec::with_capacity(dim);
                for p in 0..dim {
                    let val = best_params[p] + sigma * (simplex[v_idx].params[p] - best_params[p]);
                    shrunk.push(specs[p].quantize(val));
                }
                let cand = self.evaluate_internal(instrument, &shrunk, target, out_l, out_r, mono);
                *evaluations += 1;
                if cand.loss + 1.0e-7 < global_best.loss {
                    *global_best = cand.clone();
                    history.push(cand.clone());
                }
                simplex[v_idx] = cand;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_multi_internal(
        &self,
        instrument: &mut impl MultiConditionInstrument,
        params: &[f32],
        target: &MultiConditionTarget,
        compiled: &MultiTargetCompiled<'_>,
        scratch: &mut MultiEvalScratch,
    ) -> FitCandidate {
        let w_band = sanitize_weight(self.config.spectral_band_weight);
        let w_stft = sanitize_weight(self.config.stft_weight);
        let w_cent = sanitize_weight(self.config.centroid_weight);
        let w_atk = sanitize_weight(self.config.attack_weight);
        let w_crest = sanitize_weight(self.config.crest_weight);
        let w_timbre = sanitize_weight(self.config.timbre_weight);
        let w_hiss = sanitize_weight(target.hf_hiss_weight);
        let w_hnr = sanitize_weight(target.hnr_weight);
        let w_bloom = sanitize_weight(target.bloom_weight);

        let mut total_w = 0.0_f32;
        let mut loss_sum = 0.0_f32;
        let mut mae_sum = 0.0_f32;
        let mut stft_sum = 0.0_f32;
        let mut cent_sum = 0.0_f32;
        let mut atk_sum = 0.0_f32;
        let mut crest_sum = 0.0_f32;
        let mut band_errors_db = [0.0_f32; 32];

        for (idx, c_prof) in compiled.conds.iter().enumerate() {
            let n = c_prof.profile.mono.len();
            if n == 0 {
                continue;
            }
            let w = c_prof.weight.max(0.01);
            let out_l = &mut scratch.out_l[..n];
            let out_r = &mut scratch.out_r[..n];
            let mono = &mut scratch.rendered_monos[idx][..n];
            out_l.fill(0.0);
            out_r.fill(0.0);
            instrument.render_condition(params, idx, out_l, out_r);

            for i in 0..n {
                let l = if out_l[i].is_finite() { out_l[i] } else { 0.0 };
                let r = if out_r[i].is_finite() { out_r[i] } else { 0.0 };
                mono[i] = 0.5 * (l + r);
            }

            let match_rep = match_audio(mono, c_prof.profile.mono, c_prof.profile.sample_rate);
            let cand_metrics = analyze_timbre(mono, c_prof.profile.sample_rate);

            let mut band_abs = 0.0_f32;
            for b in 0..32 {
                let d = if match_rep.band_deltas_db[b].is_finite() {
                    match_rep.band_deltas_db[b]
                } else {
                    0.0
                };
                band_errors_db[b] += d * w;
                band_abs += d.abs();
            }
            let spectral_mae_db = band_abs / 32.0;
            let band_loss = spectral_mae_db / 24.0;

            let stft_log_distance = if match_rep.stft_log_distance.is_finite() {
                match_rep.stft_log_distance.max(0.0)
            } else {
                10.0
            };

            let centroid_error_hz = (cand_metrics.spectral_centroid_hz
                - c_prof.profile.metrics.spectral_centroid_hz)
                .abs();
            let centroid_loss =
                centroid_error_hz / c_prof.profile.metrics.spectral_centroid_hz.max(200.0);

            let attack_error_ms =
                (cand_metrics.attack_time_ms - c_prof.profile.metrics.attack_time_ms).abs();
            let attack_norm =
                (attack_error_ms / c_prof.profile.metrics.attack_time_ms.max(20.0)).min(4.0);
            let env_corr = if match_rep.envelope_correlation.is_finite() {
                match_rep.envelope_correlation.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let env_loss = 0.5 * (1.0 - env_corr);
            let attack_loss = 0.5 * attack_norm + 0.5 * env_loss;

            let cand_crest_db = (cand_metrics.peak_dbfs - cand_metrics.rms_dbfs).max(0.0);
            let crest_error_db = (cand_crest_db - c_prof.profile.crest_db).abs();
            let crest_loss = crest_error_db / 12.0;

            let harm_err =
                (cand_metrics.harmonicity_ratio - c_prof.profile.metrics.harmonicity_ratio).abs();
            let flat_err =
                (cand_metrics.spectral_flatness - c_prof.profile.metrics.spectral_flatness).abs();
            let zcr_err =
                (cand_metrics.zero_crossing_rate - c_prof.profile.metrics.zero_crossing_rate).abs()
                    * 4.0;
            let timbre_loss = harm_err + flat_err + zcr_err;

            let cand_hiss_db = compute_hf_hiss_ratio_db(mono, c_prof.profile.sample_rate);
            let hiss_err = (cand_hiss_db - c_prof.hf_hiss_db).abs() / 12.0;
            let hiss_ceil_pen = if cand_hiss_db > -32.0 {
                (cand_hiss_db + 32.0) / 6.0
            } else {
                0.0
            };
            let hiss_loss = hiss_err + hiss_ceil_pen;

            let cand_hnr_db = compute_hnr_db(mono, c_prof.profile.sample_rate);
            let hnr_loss = (cand_hnr_db - c_prof.hnr_db).abs() / 10.0;

            let cond_loss = w_band * band_loss
                + w_stft * stft_log_distance
                + w_cent * centroid_loss
                + w_atk * attack_loss
                + w_crest * crest_loss
                + w_timbre * timbre_loss
                + w_hiss * hiss_loss
                + w_hnr * hnr_loss;

            total_w += w;
            loss_sum += cond_loss * w;
            mae_sum += spectral_mae_db * w;
            stft_sum += stft_log_distance * w;
            cent_sum += centroid_error_hz * w;
            atk_sum += attack_error_ms * w;
            crest_sum += crest_error_db * w;
        }

        let inv_w = if total_w > 1.0e-6 {
            1.0 / total_w
        } else {
            1.0
        };
        for b in &mut band_errors_db {
            *b *= inv_w;
        }

        let mut total_loss = loss_sum * inv_w;
        if let (Some(pp_idx), Some(ff_idx)) = (target.pp_condition_idx, target.ff_condition_idx) {
            if pp_idx < compiled.conds.len() && ff_idx < compiled.conds.len() && w_bloom > 0.0 {
                let pp_n = compiled.conds[pp_idx].profile.mono.len();
                let ff_n = compiled.conds[ff_idx].profile.mono.len();
                let f0 = compiled.conds[pp_idx].f0_hz.max(40.0);
                let cand_bloom = compute_bloom_above_3f0_db(
                    &scratch.rendered_monos[pp_idx][..pp_n],
                    &scratch.rendered_monos[ff_idx][..ff_n],
                    f0,
                    compiled.conds[pp_idx].profile.sample_rate,
                );
                let bloom_loss = ((cand_bloom - target.target_bloom_db).abs() / 10.0).min(3.0);
                total_loss += w_bloom * bloom_loss;
            }
        }

        let loss = if total_loss.is_finite() {
            total_loss.max(0.0)
        } else {
            1.0e6
        };

        FitCandidate {
            params: params.to_vec(),
            loss,
            spectral_mae_db: mae_sum * inv_w,
            stft_log_distance: stft_sum * inv_w,
            centroid_error_hz: cent_sum * inv_w,
            attack_error_ms: atk_sum * inv_w,
            crest_error_db: crest_sum * inv_w,
            band_errors_db,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn nelder_mead_polish_multi(
        &self,
        instrument: &mut impl MultiConditionInstrument,
        specs: &[FitParamSpec],
        target: &MultiConditionTarget,
        compiled: &MultiTargetCompiled<'_>,
        max_evals: usize,
        evaluations: &mut usize,
        iterations: &mut usize,
        global_best: &mut FitCandidate,
        history: &mut Vec<FitCandidate>,
        scratch: &mut MultiEvalScratch,
    ) {
        let dim = specs.len();
        let mut simplex: Vec<FitCandidate> = Vec::with_capacity(dim + 1);
        simplex.push(global_best.clone());

        for axis in 0..dim {
            if *evaluations >= max_evals {
                break;
            }
            let spec = &specs[axis];
            let mut vertex = global_best.params.clone();
            if !spec.is_fixed() {
                let delta = 0.08_f32.max(spec.step_size());
                let up = spec.quantize(vertex[axis] + delta);
                let down = spec.quantize(vertex[axis] - delta);
                vertex[axis] = if (up - vertex[axis]).abs() >= 1.0e-6 {
                    up
                } else {
                    down
                };
            }
            let cand =
                self.evaluate_multi_internal(instrument, &vertex, target, compiled, scratch);
            *evaluations += 1;
            if cand.loss + 1.0e-7 < global_best.loss {
                *global_best = cand.clone();
                history.push(cand.clone());
            }
            simplex.push(cand);
        }

        if simplex.len() < 2 {
            return;
        }

        let alpha = 1.0_f32;
        let gamma = 2.0_f32;
        let rho = 0.5_f32;
        let sigma = 0.5_f32;
        let last_idx = simplex.len() - 1;
        let second_worst_idx = last_idx.saturating_sub(1);

        for _ in 0..self.config.nelder_mead_iters {
            if *evaluations >= max_evals {
                break;
            }
            simplex.sort_by(|a, b| a.loss.total_cmp(&b.loss));

            let spread = simplex[last_idx].loss - simplex[0].loss;
            if spread < 1.0e-5 {
                break;
            }
            *iterations += 1;

            let mut centroid = vec![0.0_f32; dim];
            let count = last_idx as f32;
            for v in &simplex[..last_idx] {
                for (c, &p) in centroid.iter_mut().zip(v.params.iter()) {
                    *c += p;
                }
            }
            for c in &mut centroid {
                *c /= count;
            }

            let reflected_params = combine_and_quantize(
                &centroid,
                &simplex[last_idx].params,
                alpha,
                specs,
            );
            let reflected = self.evaluate_multi_internal(
                instrument,
                &reflected_params,
                target,
                compiled,
                scratch,
            );
            *evaluations += 1;
            if reflected.loss + 1.0e-7 < global_best.loss {
                *global_best = reflected.clone();
                history.push(reflected.clone());
            }

            if reflected.loss < simplex[second_worst_idx].loss
                && reflected.loss >= simplex[0].loss
            {
                simplex[last_idx] = reflected;
                continue;
            }

            if reflected.loss < simplex[0].loss && *evaluations < max_evals {
                let expanded_params = combine_and_quantize(
                    &centroid,
                    &simplex[last_idx].params,
                    gamma,
                    specs,
                );
                let expanded = self.evaluate_multi_internal(
                    instrument,
                    &expanded_params,
                    target,
                    compiled,
                    scratch,
                );
                *evaluations += 1;
                if expanded.loss + 1.0e-7 < global_best.loss {
                    *global_best = expanded.clone();
                    history.push(expanded.clone());
                }
                if expanded.loss < reflected.loss {
                    simplex[last_idx] = expanded;
                } else {
                    simplex[last_idx] = reflected;
                }
                continue;
            }

            if *evaluations < max_evals {
                let contracted_params = combine_and_quantize(
                    &centroid,
                    &simplex[last_idx].params,
                    -rho,
                    specs,
                );
                let contracted = self.evaluate_multi_internal(
                    instrument,
                    &contracted_params,
                    target,
                    compiled,
                    scratch,
                );
                *evaluations += 1;
                if contracted.loss + 1.0e-7 < global_best.loss {
                    *global_best = contracted.clone();
                    history.push(contracted.clone());
                }
                if contracted.loss < simplex[last_idx].loss {
                    simplex[last_idx] = contracted;
                    continue;
                }
            }

            let best_params = simplex[0].params.clone();
            for v_idx in 1..simplex.len() {
                if *evaluations >= max_evals {
                    break;
                }
                let mut shrunk = Vec::with_capacity(dim);
                for p in 0..dim {
                    let val = best_params[p] + sigma * (simplex[v_idx].params[p] - best_params[p]);
                    shrunk.push(specs[p].quantize(val));
                }
                let cand = self.evaluate_multi_internal(
                    instrument,
                    &shrunk,
                    target,
                    compiled,
                    scratch,
                );
                *evaluations += 1;
                if cand.loss + 1.0e-7 < global_best.loss {
                    *global_best = cand.clone();
                    history.push(cand.clone());
                }
                simplex[v_idx] = cand;
            }
        }
    }
}

// ============================================================================
// Multi-Condition Calibration Types & Acoustic Objective Helpers
// ============================================================================

/// A single acoustic reference condition (`pp`, `mf`, `ff`, or legato phrase)
/// for [`MultiConditionTarget`].
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionTarget {
    /// Human-readable label (e.g., `"violin_A4_pp"` or `"violin_phrase"`).
    pub name: String,
    /// Mono reference audio at [`MultiConditionTarget::sample_rate`].
    pub mono: Vec<f32>,
    /// Relative weighting in the multi-condition loss (`> 0.0`).
    pub weight: f32,
    /// Estimated or nominal fundamental frequency in Hz (used for bloom evaluation).
    pub f0_hz: f32,
    /// Whether this condition represents continuous legato/phrasing vs. single note.
    pub is_phrase: bool,
}

/// Multi-condition target bundle optimizing *pp* + *ff* spectral tilt, legato/phrasing,
/// `> 6 kHz` hiss ratio, and Harmonic-to-Noise Ratio (HNR) simultaneously.
#[derive(Clone, Debug, PartialEq)]
pub struct MultiConditionTarget {
    pub sample_rate: u32,
    pub conditions: Vec<ConditionTarget>,
    /// Optional index of the `pp` condition for explicit *pp*-to-*ff* harmonic bloom loss.
    pub pp_condition_idx: Option<usize>,
    /// Optional index of the `ff` condition paired with `pp_condition_idx`.
    pub ff_condition_idx: Option<usize>,
    /// Reference upper-harmonic bloom delta (`> 3 * f0` relative to `f0`) in dB.
    pub target_bloom_db: f32,
    /// Weight for `> 6 kHz` high-frequency hiss ratio matching & ceiling penalty.
    pub hf_hiss_weight: f32,
    /// Weight for autocorrelation Harmonic-to-Noise Ratio (HNR) error.
    pub hnr_weight: f32,
    /// Weight for *pp*-to-*ff* dynamic bloom error.
    pub bloom_weight: f32,
}

impl MultiConditionTarget {
    pub fn new(sample_rate: u32, conditions: Vec<ConditionTarget>) -> Self {
        Self {
            sample_rate: sample_rate.max(8_000),
            conditions,
            pp_condition_idx: None,
            ff_condition_idx: None,
            target_bloom_db: 0.0,
            hf_hiss_weight: 0.14,
            hnr_weight: 0.12,
            bloom_weight: 0.14,
        }
    }
}

/// Trait implemented by physical models calibrated across multiple dynamic/phrasing conditions.
pub trait MultiConditionInstrument {
    fn param_count(&self) -> usize;

    fn param_specs(&self) -> Vec<FitParamSpec> {
        vec![FitParamSpec::unit(); self.param_count()]
    }

    fn initial_params(&self) -> Vec<f32> {
        self.param_specs()
            .into_iter()
            .map(|spec| spec.quantize(0.5))
            .collect()
    }

    /// Render stereo audio for `condition_idx` using normalized `params`.
    fn render_condition(
        &mut self,
        params: &[f32],
        condition_idx: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    );
}

struct ConditionCompiled<'a> {
    profile: TargetProfile<'a>,
    weight: f32,
    f0_hz: f32,
    hf_hiss_db: f32,
    hnr_db: f32,
}

struct MultiTargetCompiled<'a> {
    conds: Vec<ConditionCompiled<'a>>,
}

impl<'a> MultiTargetCompiled<'a> {
    fn from_target(target: &'a MultiConditionTarget, sr: u32) -> Self {
        let conds = target
            .conditions
            .iter()
            .map(|c| ConditionCompiled {
                profile: TargetProfile::from_mono(&c.mono, sr),
                weight: c.weight,
                f0_hz: c.f0_hz,
                hf_hiss_db: compute_hf_hiss_ratio_db(&c.mono, sr),
                hnr_db: compute_hnr_db(&c.mono, sr),
            })
            .collect();
        Self { conds }
    }
}

struct MultiEvalScratch {
    out_l: Vec<f32>,
    out_r: Vec<f32>,
    rendered_monos: Vec<Vec<f32>>,
}

impl MultiEvalScratch {
    fn new(cond_count: usize, max_len: usize) -> Self {
        Self {
            out_l: vec![0.0_f32; max_len],
            out_r: vec![0.0_f32; max_len],
            rendered_monos: (0..cond_count).map(|_| vec![0.0_f32; max_len]).collect(),
        }
    }
}

/// Computes high-frequency energy ratio above `6 kHz` (`10 * log10(E_{>6kHz} / E_total)` in dB).
pub fn compute_hf_hiss_ratio_db(samples: &[f32], sample_rate: u32) -> f32 {
    if samples.is_empty() {
        return -80.0;
    }
    let sr = sample_rate.max(8_000) as f32;
    let n_fft = 2048usize;
    let hop = 1024usize;
    let bin_hz = sr / n_fft as f32;
    let cutoff_bin = ((6000.0 / bin_hz).ceil() as usize).clamp(1, n_fft / 2);

    let mut re = vec![0.0_f32; n_fft];
    let mut im = vec![0.0_f32; n_fft];
    let mut e_total = 0.0_f64;
    let mut e_hf = 0.0_f64;
    let mut start = 0usize;

    loop {
        let end = (start + n_fft).min(samples.len());
        let len = end - start;
        re.fill(0.0);
        im.fill(0.0);
        let denom = (len.max(2) - 1) as f32;
        for i in 0..len {
            let w = 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / denom).cos());
            let s = if samples[start + i].is_finite() {
                samples[start + i]
            } else {
                0.0
            };
            re[i] = s * w;
        }
        fft_radix2(&mut re, &mut im);
        for b in 1..=(n_fft / 2) {
            let p = (re[b] as f64) * (re[b] as f64) + (im[b] as f64) * (im[b] as f64);
            e_total += p;
            if b > cutoff_bin {
                e_hf += p;
            }
        }
        if end == samples.len() || start + hop >= samples.len() {
            break;
        }
        start += hop;
    }

    if e_total <= 1.0e-18 {
        return -80.0;
    }
    (10.0 * ((e_hf + 1.0e-18) / (e_total + 1.0e-18)).log10()).clamp(-90.0, 0.0) as f32
}

/// Computes autocorrelation Harmonic-to-Noise Ratio (HNR in dB) across voiced lags `[45 Hz..2000 Hz]`.
pub fn compute_hnr_db(samples: &[f32], sample_rate: u32) -> f32 {
    let sr = sample_rate.max(8_000) as f32;
    let skip = (samples.len() / 5).min((0.12 * sr) as usize);
    let win = if samples.len() > skip + 512 {
        &samples[skip..(skip + 4096).min(samples.len())]
    } else {
        samples
    };
    if win.len() < 128 {
        return 0.0;
    }
    let mean = win.iter().copied().filter(|x| x.is_finite()).sum::<f32>() / win.len() as f32;
    let mut r0 = 0.0_f64;
    for &x in win {
        let v = (if x.is_finite() { x } else { 0.0 }) - mean;
        r0 += (v as f64) * (v as f64);
    }
    if r0 <= 1.0e-14 {
        return 0.0;
    }
    let lag_min = ((sr / 2000.0) as usize).max(1);
    let lag_max = ((sr / 45.0) as usize).min(win.len() / 2);
    if lag_max <= lag_min {
        return 0.0;
    }
    let mut best_r = 0.0_f64;
    for lag in lag_min..=lag_max {
        let mut acc = 0.0_f64;
        let mut e0 = 0.0_f64;
        let mut e1 = 0.0_f64;
        let count = win.len() - lag;
        for i in 0..count {
            let a = (if win[i].is_finite() { win[i] } else { 0.0 }) - mean;
            let b = (if win[i + lag].is_finite() {
                win[i + lag]
            } else {
                0.0
            }) - mean;
            acc += (a as f64) * (b as f64);
            e0 += (a as f64) * (a as f64);
            e1 += (b as f64) * (b as f64);
        }
        let denom = (e0 * e1).sqrt();
        if denom > 1.0e-14 {
            let r = acc / denom;
            if r > best_r {
                best_r = r;
            }
        }
    }
    let r_clamped = best_r.clamp(1.0e-4, 0.9995);
    (10.0 * (r_clamped / (1.0 - r_clamped)).log10()) as f32
}

/// Computes *pp*-to-*ff* upper-harmonic bloom above `3 * f0` relative to `f0` (in dB).
pub fn compute_bloom_above_3f0_db(
    pp_mono: &[f32],
    ff_mono: &[f32],
    f0_hz: f32,
    sample_rate: u32,
) -> f32 {
    let sr = sample_rate.max(8_000) as f32;
    let ratio_db = |sig: &[f32]| -> f32 {
        if sig.len() < 512 {
            return 0.0;
        }
        let n_fft = 4096usize;
        let start = (sig.len() / 4).min(sig.len().saturating_sub(n_fft));
        let end = (start + n_fft).min(sig.len());
        let len = end - start;
        let mut re = vec![0.0_f32; n_fft];
        let mut im = vec![0.0_f32; n_fft];
        let denom = (len.max(2) - 1) as f32;
        for i in 0..len {
            let w = 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / denom).cos());
            let s = if sig[start + i].is_finite() {
                sig[start + i]
            } else {
                0.0
            };
            re[i] = s * w;
        }
        fft_radix2(&mut re, &mut im);
        let bin_hz = sr / n_fft as f32;
        let f0_lo = ((f0_hz * 0.85 / bin_hz).floor() as usize).clamp(1, n_fft / 2);
        let f0_hi = ((f0_hz * 1.15 / bin_hz).ceil() as usize).clamp(f0_lo, n_fft / 2);
        let hi_start = ((f0_hz * 2.8 / bin_hz).floor() as usize).clamp(f0_hi + 1, n_fft / 2);
        let mut e_f0 = 1.0e-14_f64;
        for b in f0_lo..=f0_hi {
            e_f0 += (re[b] as f64) * (re[b] as f64) + (im[b] as f64) * (im[b] as f64);
        }
        let mut e_hi = 1.0e-14_f64;
        for b in hi_start..=(n_fft / 2) {
            e_hi += (re[b] as f64) * (re[b] as f64) + (im[b] as f64) * (im[b] as f64);
        }
        (10.0 * (e_hi / e_f0).log10()) as f32
    };
    (ratio_db(ff_mono) - ratio_db(pp_mono)).clamp(-36.0, 36.0)
}

fn combine_and_quantize(
    centroid: &[f32],
    worst: &[f32],
    scale: f32,
    specs: &[FitParamSpec],
) -> Vec<f32> {
    let mut out = Vec::with_capacity(specs.len());
    for i in 0..specs.len() {
        let val = centroid[i] + scale * (centroid[i] - worst[i]);
        out.push(specs[i].quantize(val));
    }
    out
}

fn sample_perturbed_start(
    anchor: &[f32],
    specs: &[FitParamSpec],
    start_idx: usize,
    rng: &mut SplitMix64,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(specs.len());
    let local_blend = start_idx % 2 == 1;
    for (i, spec) in specs.iter().enumerate() {
        let (lo, hi) = sanitize_bounds(spec.min, spec.max);
        let span = hi - lo;
        let base = anchor.get(i).copied().unwrap_or(0.5 * (lo + hi));
        let u = rng.next_f32();
        let raw = if local_blend {
            // Perturb within +-35% of the parameter span around the best known point
            base + (u * 2.0 - 1.0) * 0.35 * span
        } else {
            // Broad exploration across the full allowed range
            lo + u * span
        };
        out.push(spec.quantize(raw));
    }
    out
}

fn normalize_param_vec(params: &[f32], specs: &[FitParamSpec]) -> Vec<f32> {
    let mut out = Vec::with_capacity(specs.len());
    for (i, spec) in specs.iter().enumerate() {
        let raw = params.get(i).copied().unwrap_or(0.5);
        out.push(spec.quantize(raw));
    }
    out
}

fn sanitize_step(value: f32, fallback: f32, min_val: f32, max_val: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback.clamp(min_val, max_val)
    }
}

fn sanitize_weight(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn build_report(
    initial_candidate: FitCandidate,
    best_candidate: FitCandidate,
    iterations: usize,
    evaluations: usize,
    band_centers_hz: [f32; 32],
    history: Vec<FitCandidate>,
) -> FitReport {
    let initial_loss = initial_candidate.loss;
    let final_loss = best_candidate.loss;
    let improvement_pct = if initial_loss > 1.0e-7 {
        ((initial_loss - final_loss) / initial_loss * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let best_params = best_candidate.params.clone();
    let band_errors_db = best_candidate.band_errors_db;

    FitReport {
        initial_loss,
        final_loss,
        improvement_pct,
        best_params,
        iterations,
        evaluations,
        band_errors_db,
        band_centers_hz,
        initial_candidate,
        best_candidate,
        history,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// Deterministic synthetic harmonic + breath-noise + attack-envelope instrument.
    ///
    /// Parameters (all normalized `[0.0, 1.0]`):
    /// - `0`: pitch detune (`180..=260` Hz)
    /// - `1`: harmonic brightness / spectral rolloff exponent
    /// - `2`: breath noise mix (`0.0..=0.45`)
    /// - `3`: attack time (`2..=80` ms)
    struct SyntheticAcousticModel {
        sample_rate: f32,
        initial: Vec<f32>,
        specs: Vec<FitParamSpec>,
    }

    impl SyntheticAcousticModel {
        fn new(sample_rate: f32, initial: Vec<f32>) -> Self {
            let specs = vec![FitParamSpec::unit(); 4];
            Self {
                sample_rate,
                initial,
                specs,
            }
        }

        fn with_specs(mut self, specs: Vec<FitParamSpec>) -> Self {
            self.specs = specs;
            self
        }

        fn render_voice(sample_rate: f32, params: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
            let p_pitch = params.first().copied().unwrap_or(0.5).clamp(0.0, 1.0);
            let p_bright = params.get(1).copied().unwrap_or(0.5).clamp(0.0, 1.0);
            let p_noise = params.get(2).copied().unwrap_or(0.2).clamp(0.0, 1.0);
            let p_attack = params.get(3).copied().unwrap_or(0.2).clamp(0.0, 1.0);

            let f0 = 180.0 + p_pitch * 80.0;
            let rolloff = 2.4 - p_bright * 1.7; // lower exponent => brighter upper harmonics
            let noise_amt = p_noise * 0.45;
            let attack_secs = 0.002 + p_attack * 0.078;

            // Deterministic noise generator per render so evaluations are repeatable
            let mut noise_rng = SplitMix64::new(0xA5A5_5A5A_1357_9BDF);
            let len = out_l.len().min(out_r.len());

            for i in 0..len {
                let t = i as f32 / sample_rate;
                let atk = if attack_secs > 1.0e-5 {
                    (t / attack_secs).min(1.0)
                } else {
                    1.0
                };
                let decay = (-3.2 * t).exp();
                let env = atk * decay;

                let mut harmonic_sum = 0.0_f32;
                for h in 1..=8 {
                    let hf = f0 * (h as f32);
                    if hf < sample_rate * 0.45 {
                        let amp = (h as f32).powf(-rolloff);
                        harmonic_sum += amp * (TAU * hf * t).sin();
                    }
                }
                let white = noise_rng.next_f32() * 2.0 - 1.0;
                let sample = (0.35 * harmonic_sum + noise_amt * white) * env;
                out_l[i] = sample;
                out_r[i] = sample;
            }
        }
    }

    impl FittableInstrument for SyntheticAcousticModel {
        fn param_count(&self) -> usize {
            self.specs.len()
        }

        fn param_specs(&self) -> Vec<FitParamSpec> {
            self.specs.clone()
        }

        fn initial_params(&self) -> Vec<f32> {
            self.initial.clone()
        }

        fn render(&mut self, params: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
            Self::render_voice(self.sample_rate, params, out_l, out_r);
        }
    }

    fn render_target(sample_rate: u32, frames: usize, params: &[f32]) -> Vec<f32> {
        let mut l = vec![0.0_f32; frames];
        let mut r = vec![0.0_f32; frames];
        SyntheticAcousticModel::render_voice(sample_rate as f32, params, &mut l, &mut r);
        l
    }

    #[test]
    fn fits_detuned_harmonic_noise_instrument_with_monotonic_reduction() {
        let sr = 24_000u32;
        let frames = 4_800usize; // 200 ms
        let ground_truth = [0.72_f32, 0.80, 0.12, 0.20];
        let target = render_target(sr, frames, &ground_truth);

        // Start badly detuned, dark, noisy, and slow-attack
        let mut inst = SyntheticAcousticModel::new(sr as f32, vec![0.18, 0.15, 0.78, 0.82]);
        let config = FitConfig {
            sample_rate: sr,
            max_evaluations: 140,
            multi_starts: 3,
            enable_nelder_mead: true,
            nelder_mead_iters: 30,
            seed: 42,
            ..FitConfig::default()
        };
        let fitter = AcousticFitter::new(config.clone());
        let report = fitter.fit(&mut inst, &target);

        assert!(report.iterations > 0);
        assert!(report.evaluations > 1);
        assert!(report.evaluations <= config.max_evaluations);
        assert!(
            report.final_loss < report.initial_loss,
            "expected loss reduction: initial={} final={}",
            report.initial_loss,
            report.final_loss
        );
        assert!(
            report.improvement_pct > 25.0,
            "expected >25% improvement, got {:.2}% (initial={} final={})",
            report.improvement_pct,
            report.initial_loss,
            report.final_loss
        );

        // History must be monotonically non-increasing in loss
        for pair in report.history.windows(2) {
            assert!(
                pair[1].loss <= pair[0].loss + 1.0e-7,
                "history was not monotonic: {} -> {}",
                pair[0].loss,
                pair[1].loss
            );
        }

        // Per-band breakdown must be finite and have 32 valid bands
        assert!(report.band_errors_db.iter().all(|v| v.is_finite()));
        assert!(report.band_centers_hz.iter().all(|v| v.is_finite() && *v > 0.0));
        assert_eq!(report.best_params.len(), 4);
    }

    #[test]
    fn deterministic_repeatability_with_fixed_seed() {
        let sr = 24_000u32;
        let frames = 3_600usize;
        let target = render_target(sr, frames, &[0.65, 0.70, 0.20, 0.30]);

        let config = FitConfig {
            sample_rate: sr,
            max_evaluations: 60,
            multi_starts: 2,
            enable_nelder_mead: true,
            nelder_mead_iters: 15,
            seed: 0x1234_ABCD_5678_EF01,
            ..FitConfig::default()
        };
        let fitter = AcousticFitter::new(config);

        let mut inst_a = SyntheticAcousticModel::new(sr as f32, vec![0.25, 0.25, 0.65, 0.75]);
        let mut inst_b = SyntheticAcousticModel::new(sr as f32, vec![0.25, 0.25, 0.65, 0.75]);

        let rep_a = fitter.fit(&mut inst_a, &target);
        let rep_b = fitter.fit(&mut inst_b, &target);

        assert_eq!(rep_a, rep_b);
    }

    #[test]
    fn respects_parameter_bounds_and_stepped_flags() {
        let sr = 24_000u32;
        let frames = 3_200usize;
        let target = render_target(sr, frames, &[0.55, 0.75, 0.25, 0.25]);

        let specs = vec![
            FitParamSpec::continuous(0.30, 0.70),
            FitParamSpec::stepped(0.0, 1.0, 5), // {0.0, 0.25, 0.5, 0.75, 1.0}
            FitParamSpec::continuous(0.10, 0.40),
            FitParamSpec::continuous(0.25, 0.25), // fixed parameter
        ];

        let mut inst =
            SyntheticAcousticModel::new(sr as f32, vec![0.35, 0.25, 0.35, 0.25]).with_specs(specs);
        let config = FitConfig {
            sample_rate: sr,
            max_evaluations: 60,
            multi_starts: 2,
            enable_nelder_mead: true,
            nelder_mead_iters: 15,
            seed: 99,
            ..FitConfig::default()
        };
        let fitter = AcousticFitter::new(config);
        let report = fitter.fit(&mut inst, &target);

        let allowed_steps = [0.0_f32, 0.25, 0.5, 0.75, 1.0];
        for cand in &report.history {
            assert!(cand.params[0] >= 0.30 - 1.0e-6 && cand.params[0] <= 0.70 + 1.0e-6);
            assert!(
                allowed_steps.iter().any(|&s| (cand.params[1] - s).abs() < 1.0e-5),
                "stepped param out of grid: {}",
                cand.params[1]
            );
            assert!(cand.params[2] >= 0.10 - 1.0e-6 && cand.params[2] <= 0.40 + 1.0e-6);
            assert!((cand.params[3] - 0.25).abs() < 1.0e-6);
        }
    }

    #[test]
    fn handles_empty_silent_and_zero_param_inputs_gracefully() {
        let sr = 24_000u32;
        let fitter = AcousticFitter::new(FitConfig {
            sample_rate: sr,
            max_evaluations: 30,
            multi_starts: 2,
            seed: 7,
            ..FitConfig::default()
        });

        // 1. Empty target buffer
        let mut inst = SyntheticAcousticModel::new(sr as f32, vec![0.5, 0.5, 0.5, 0.5]);
        let empty_rep = fitter.fit(&mut inst, &[]);
        assert_eq!(empty_rep.evaluations, 0);
        assert_eq!(empty_rep.initial_loss, 0.0);
        assert_eq!(empty_rep.final_loss, 0.0);
        assert_eq!(empty_rep.improvement_pct, 0.0);

        // 2. All-zero silent target buffer
        let silent = vec![0.0_f32; 2_400];
        let silent_rep = fitter.fit(&mut inst, &silent);
        assert!(silent_rep.initial_loss.is_finite());
        assert!(silent_rep.final_loss.is_finite());
        assert!(silent_rep.final_loss <= silent_rep.initial_loss + 1.0e-7);
        assert!(silent_rep.improvement_pct.is_finite() && silent_rep.improvement_pct >= 0.0);

        // 3. Zero-parameter instrument
        let mut zero_inst = CallbackInstrument::new(0, |_, l, r| {
            l.fill(0.0);
            r.fill(0.0);
        });
        let zero_rep = fitter.fit(&mut zero_inst, &silent);
        assert_eq!(zero_rep.evaluations, 0);
        assert!(zero_rep.best_params.is_empty());
        assert_eq!(zero_rep.final_loss, 0.0);
    }

    #[test]
    fn callback_instrument_and_stereo_fit_work() {
        let sr = 24_000u32;
        let frames = 3_200usize;
        let target = render_target(sr, frames, &[0.75, 0.60, 0.10, 0.15]);

        let fitter = AcousticFitter::new(FitConfig {
            sample_rate: sr,
            max_evaluations: 70,
            multi_starts: 2,
            initial_params: Some(vec![0.20, 0.20, 0.70, 0.75]),
            seed: 2026,
            ..FitConfig::default()
        });

        let cb_rep = fitter.fit_callback(4, &target, |params, out_l, out_r| {
            SyntheticAcousticModel::render_voice(sr as f32, params, out_l, out_r);
        });
        assert!(cb_rep.final_loss < cb_rep.initial_loss);
        assert!(cb_rep.improvement_pct > 25.0);

        let mut inst = SyntheticAcousticModel::new(sr as f32, vec![0.20, 0.20, 0.70, 0.75]);
        let stereo_rep = fitter.fit_stereo(&mut inst, &target, &target);
        assert_eq!(cb_rep.final_loss, stereo_rep.final_loss);
        assert_eq!(cb_rep.best_params, stereo_rep.best_params);
    }

    #[test]
    fn multi_condition_fit_reduces_pp_ff_hiss_and_hnr_loss() {
        let sr = 24_000u32;
        let frames = 3_600usize;
        let pp_target = render_target(sr, frames, &[0.65, 0.30, 0.02, 0.20]);
        let ff_target = render_target(sr, frames, &[0.65, 0.85, 0.02, 0.12]);

        struct DualDynSynth {
            sr: f32,
            initial: Vec<f32>,
        }
        impl MultiConditionInstrument for DualDynSynth {
            fn param_count(&self) -> usize {
                3
            }
            fn initial_params(&self) -> Vec<f32> {
                self.initial.clone()
            }
            fn render_condition(
                &mut self,
                params: &[f32],
                condition_idx: usize,
                out_l: &mut [f32],
                out_r: &mut [f32],
            ) {
                let pitch = params[0];
                let bright = if condition_idx == 0 {
                    (params[1] * 0.45).clamp(0.0, 1.0)
                } else {
                    (params[1] * 1.10).clamp(0.0, 1.0)
                };
                let noise = params[2];
                SyntheticAcousticModel::render_voice(
                    self.sr,
                    &[pitch, bright, noise, 0.16],
                    out_l,
                    out_r,
                );
            }
        }

        let mut target = MultiConditionTarget::new(
            sr,
            vec![
                ConditionTarget {
                    name: "pp".to_string(),
                    mono: pp_target.clone(),
                    weight: 1.0,
                    f0_hz: 232.0,
                    is_phrase: false,
                },
                ConditionTarget {
                    name: "ff".to_string(),
                    mono: ff_target.clone(),
                    weight: 1.0,
                    f0_hz: 232.0,
                    is_phrase: false,
                },
            ],
        );
        target.pp_condition_idx = Some(0);
        target.ff_condition_idx = Some(1);
        target.target_bloom_db = compute_bloom_above_3f0_db(&pp_target, &ff_target, 232.0, sr);

        let mut inst = DualDynSynth {
            sr: sr as f32,
            initial: vec![0.20, 0.25, 0.75],
        };
        let fitter = AcousticFitter::new(FitConfig {
            sample_rate: sr,
            max_evaluations: 90,
            multi_starts: 2,
            enable_nelder_mead: true,
            nelder_mead_iters: 20,
            seed: 77,
            ..FitConfig::default()
        });
        let report = fitter.fit_multi(&mut inst, &target);
        assert!(report.final_loss < report.initial_loss);
        assert!(report.improvement_pct > 25.0);
        assert!(report.best_params[2] < 0.20, "expected noise reduction, got {}", report.best_params[2]);
    }
}
