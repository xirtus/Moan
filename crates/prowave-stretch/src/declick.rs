//! Audacity / RX-class De-Click and De-Clip waveform repair.
//!
//! Provides two zero-external-dependency time-domain restoration processors:
//! 1. [`repair_clicks`] — detects impulsive pops/clicks via a 2nd-difference local MAD
//!    detector and repairs each short glitch span using cubic Hermite interpolation from
//!    clean 3-point boundary slopes (leaving all clean samples bit-identical).
//! 2. [`repair_clips`] — detects flat-top clipped runs (`|x| >= clip_threshold`) and
//!    reconstructs smooth curved peaks via cubic Hermite spline interpolation preserving
//!    boundary slopes.

/// Detects impulsive clicks/pops in mono `input` and repairs them via cubic Hermite
/// interpolation from clean boundary slopes.
///
/// - `threshold_sigma`: detection threshold in local MAD standard-deviation units
///   (clamped to `2.0..=50.0`; typical values `5.0..=8.0`).
/// - `max_click_samples`: maximum length (in samples) of an impulsive glitch to repair.
///
/// Clean samples outside detected click spans are preserved bit-identically.
pub fn repair_clicks(
    input: &[f32],
    threshold_sigma: f32,
    max_click_samples: usize,
) -> Vec<f32> {
    let n = input.len();
    if n < 8 || max_click_samples == 0 {
        return input.to_vec();
    }

    let sigma_thresh = if threshold_sigma.is_finite() {
        threshold_sigma.clamp(2.0, 50.0) as f64
    } else {
        6.0
    };
    let max_span = max_click_samples.min(n / 2);

    // 1. Compute absolute 2nd difference `|x[i-1] - 2*x[i] + x[i+1]|`.
    let mut abs_d2 = vec![0.0f64; n];
    for i in 1..(n - 1) {
        let a = input[i - 1];
        let b = input[i];
        let c = input[i + 1];
        if a.is_finite() && b.is_finite() && c.is_finite() {
            abs_d2[i] = (a as f64 - 2.0 * b as f64 + c as f64).abs();
        } else {
            abs_d2[i] = f64::INFINITY;
        }
    }

    // 2. Local MAD detector over a sliding window (`±32` samples).
    const MAD_RADIUS: usize = 32;
    let mut scratch = Vec::with_capacity(MAD_RADIUS * 2 + 1);
    let mut flagged = vec![false; n];

    for i in 1..(n - 1) {
        if !input[i].is_finite() {
            flagged[i] = true;
            continue;
        }
        let lo = i.saturating_sub(MAD_RADIUS).max(1);
        let hi = (i + MAD_RADIUS).min(n - 2);
        scratch.clear();
        for &v in &abs_d2[lo..=hi] {
            if v.is_finite() {
                scratch.push(v);
            }
        }
        if scratch.is_empty() {
            continue;
        }
        let mid = scratch.len() / 2;
        let (_, median, _) = scratch.select_nth_unstable_by(mid, f64::total_cmp);
        let local_sigma = (1.4826 * *median).max(1e-5);
        if abs_d2[i] > sigma_thresh * local_sigma {
            flagged[i] = true;
        }
    }

    // 3. Collect flagged runs, bridging tiny gaps (e.g. flat middle sample of a 3-sample pop
    //    where d2 momentarily drops to 0) up to `max_span`.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 1;
    while i < n - 1 {
        if !flagged[i] {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i;
        let mut j = i + 1;
        while j < n - 1 && j - end <= max_span.min(4) {
            if flagged[j] {
                end = j;
            }
            j += 1;
        }
        spans.push((start, end));
        i = end + 1;
    }

    // 4. Repair each short span via cubic Hermite interpolation using clean 3-point slopes.
    let mut output = input.to_vec();
    for (raw_start, raw_end) in spans {
        // Because `d2` touches `i-1` and `i+1`, a K-sample click flags K+2 samples (1-sample
        // halo on each side). Shrink by 1 on each side when the span has length >= 3 so the
        // clean adjacent samples remain bit-identical and anchor the Hermite spline tightly.
        let (start, end) = if raw_end >= raw_start + 2 {
            (raw_start + 1, raw_end - 1)
        } else {
            (raw_start, raw_end)
        };

        let span_len = end - start + 1;
        if span_len > max_span {
            continue;
        }
        if start < 3 || end + 3 >= n {
            continue;
        }

        cubic_hermite_fill(input, &mut output, start, end, None);
    }

    output
}

/// Detects flat-top clipped runs (`|x| >= clip_threshold`) in mono `input` and reconstructs
/// smooth curved peaks via cubic Hermite spline interpolation preserving boundary slopes.
///
/// Samples outside clipped runs are preserved bit-identically.
pub fn repair_clips(input: &[f32], clip_threshold: f32) -> Vec<f32> {
    let n = input.len();
    if n < 6 || !clip_threshold.is_finite() || clip_threshold <= 0.0 {
        return input.to_vec();
    }

    let thresh = clip_threshold.abs();
    let max_clamp = (thresh as f64 * 4.0).max(4.0);
    let mut output = input.to_vec();

    let mut i = 0;
    while i < n {
        let s = input[i];
        if !s.is_finite() || s.abs() < thresh {
            i += 1;
            continue;
        }

        let sign = s.signum();
        let start = i;
        while i < n && input[i].is_finite() && input[i].abs() >= thresh && input[i].signum() == sign
        {
            i += 1;
        }
        let end = i - 1;
        let run_len = end - start + 1;

        // Only repair flat-top clipped runs (>= 2 consecutive samples at the rail) with clean
        // 3-sample boundary context on both sides.
        if run_len >= 2 && start >= 3 && end + 3 < n {
            cubic_hermite_fill(input, &mut output, start, end, Some(max_clamp));
        }
    }

    output
}

/// Fills `output[start..=end]` with a cubic Hermite spline anchored at clean samples
/// `a = start - 1` and `b = end + 1`, using 3-point one-sided derivative estimates.
fn cubic_hermite_fill(
    input: &[f32],
    output: &mut [f32],
    start: usize,
    end: usize,
    max_abs: Option<f64>,
) {
    let a = start - 1;
    let b = end + 1;

    let y0 = input[a] as f64;
    let y1 = input[b] as f64;

    // 3-point one-sided derivatives (O(h^2) accurate on smooth waveforms).
    let m0 = 1.5 * (input[a] as f64) - 2.0 * (input[a - 1] as f64) + 0.5 * (input[a - 2] as f64);
    let m1 = -1.5 * (input[b] as f64) + 2.0 * (input[b + 1] as f64) - 0.5 * (input[b + 2] as f64);

    let span = (b - a) as f64;
    let m0_s = m0 * span;
    let m1_s = m1 * span;

    for (k, slot) in output[start..=end].iter_mut().enumerate() {
        let t = (k + 1) as f64 / span;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;

        let mut val = h00 * y0 + h10 * m0_s + h01 * y1 + h11 * m1_s;
        if let Some(cap) = max_abs {
            val = val.clamp(-cap, cap);
        }
        *slot = if val.is_finite() { val as f32 } else { 0.0 };
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const SR: f64 = 48_000.0;

    fn sine_wave(hz: f64, frames: usize, amp: f64) -> Vec<f32> {
        (0..frames)
            .map(|i| (amp * (TAU * hz * i as f64 / SR).sin()) as f32)
            .collect()
    }

    fn goertzel_power(samples: &[f32], hz: f64) -> f64 {
        let coeff = 2.0 * (TAU * hz / SR).cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &x in samples {
            let s0 = x as f64 + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0)
    }

    fn compute_thd(samples: &[f32], fund_hz: f64) -> f64 {
        let p1 = goertzel_power(samples, fund_hz).max(1e-18);
        let mut harm_p = 0.0f64;
        for h in 2..=9 {
            harm_p += goertzel_power(samples, fund_hz * h as f64);
        }
        (harm_p / p1).sqrt()
    }

    #[test]
    fn repair_clicks_removes_three_sample_pop_within_minus_30_db_and_keeps_clean_identical() {
        let frames = 8_192;
        let clean = sine_wave(440.0, frames, 0.5);
        let mut clicked = clean.clone();

        // Inject a 3-sample +0.95 pop at index 4000..=4002.
        let pop_start = 4_000;
        for slot in &mut clicked[pop_start..pop_start + 3] {
            *slot = 0.95;
        }

        let repaired = repair_clicks(&clicked, 6.0, 8);
        assert_eq!(repaired.len(), clean.len());
        assert!(repaired.iter().all(|s| s.is_finite()));

        // Residual error on the repaired pop region vs ground-truth clean sine must be < -30 dB.
        let mut err_sq = 0.0f64;
        let mut sig_sq = 0.0f64;
        for i in (pop_start - 16)..(pop_start + 19) {
            err_sq += (repaired[i] as f64 - clean[i] as f64).powi(2);
            sig_sq += (clean[i] as f64).powi(2);
        }
        let residual_db = 10.0 * (err_sq / sig_sq.max(1e-12)).log10();
        assert!(
            residual_db < -30.0,
            "pop residual error too high: {residual_db:.2} dB (expected < -30 dB)"
        );

        // Clean regions well away from the pop must be bit-identical.
        assert_eq!(&repaired[..3900], &clean[..3900]);
        assert_eq!(&repaired[4100..], &clean[4100..]);
    }

    #[test]
    fn repair_clips_restores_curved_peaks_and_reduces_thd() {
        let frames = 16_384;
        let clean = sine_wave(440.0, frames, 0.9);
        let clipped: Vec<f32> = clean.iter().map(|&s| s.clamp(-0.5, 0.5)).collect();

        let repaired = repair_clips(&clipped, 0.499);
        assert_eq!(repaired.len(), clipped.len());
        assert!(repaired.iter().all(|s| s.is_finite()));

        // Restored peak must rise smoothly above the 0.5 clip ceiling.
        let restored_peak = repaired.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
        assert!(
            restored_peak > 0.70 && restored_peak <= 1.15,
            "expected smoothly restored peak > 0.70, got {restored_peak}"
        );

        // Harmonic distortion (THD) must be substantially reduced compared to hard-clipped audio.
        let inner = 1024..(frames - 1024);
        let thd_clipped = compute_thd(&clipped[inner.clone()], 440.0);
        let thd_repaired = compute_thd(&repaired[inner], 440.0);
        assert!(
            thd_repaired < thd_clipped * 0.4,
            "expected repaired THD ({thd_repaired:.4}) << clipped THD ({thd_clipped:.4})"
        );
    }

    #[test]
    fn handles_short_and_clean_inputs_safely() {
        assert!(repair_clicks(&[], 6.0, 8).is_empty());
        assert!(repair_clips(&[], 0.9).is_empty());

        let clean = sine_wave(440.0, 4096, 0.4);
        assert_eq!(repair_clicks(&clean, 6.0, 8), clean);
        assert_eq!(repair_clips(&clean, 0.9), clean);
    }
}
