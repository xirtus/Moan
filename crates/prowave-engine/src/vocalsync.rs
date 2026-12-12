//! Pure-Rust SONAR-style VocalSync auto-alignment engine.
//!
//! Aligns a backing vocal / double (`dub`) to a lead vocal (`guide`) by:
//! 1. Extracting compact 16-band log-energy spectral envelopes (`10 ms` hop, `25 ms` Hann window).
//! 2. Computing an optimal monotonic warp path via banded Sakoe–Chiba Dynamic Time Warping (DTW).
//! 3. Resynthesizing the aligned dub via smooth WSOLA / OLA grain overlap-add, blended by
//!    `tightness` in `[0.0, 1.0]`.

use std::f32::consts::PI;

const HOP_SECONDS: f32 = 0.010;
const WIN_SECONDS: f32 = 0.025;
const NUM_BANDS: usize = 16;
const MIN_FREQ_HZ: f32 = 80.0;
const MAX_FREQ_HZ: f32 = 8_000.0;
const LOG_FLOOR: f32 = 1e-10;
const SILENCE_RMS: f32 = 1e-7;

/// Compute a monotonic sequence of `(guide_frame, dub_frame)` anchor pairs using
/// banded Sakoe–Chiba Dynamic Time Warping (DTW) over 16-band log-energy spectral
/// envelopes (`10 ms` hop, `25 ms` Hann window).
///
/// Each frame index `k` corresponds to `k * hop_samples` where `hop_samples = round(sample_rate * 0.010).max(1)`.
pub fn compute_alignment_path(
    guide: &[f32],
    dub: &[f32],
    sample_rate: f32,
    max_shift_ms: f32,
) -> Vec<(usize, usize)> {
    if guide.is_empty() || dub.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Vec::new();
    }

    let hop = hop_samples(sample_rate);
    let win = win_samples(sample_rate);
    let guide_feats = extract_spectral_envelopes(guide, sample_rate, hop, win);
    let dub_feats = extract_spectral_envelopes(dub, sample_rate, hop, win);

    let n_guide = guide_feats.len();
    let n_dub = dub_feats.len();
    if n_guide == 0 || n_dub == 0 {
        return Vec::new();
    }
    if n_guide == 1 && n_dub == 1 {
        return vec![(0, 0)];
    }

    let shift_ms = if max_shift_ms.is_finite() {
        max_shift_ms.max(0.0)
    } else {
        0.0
    };
    let hop_ms = (hop as f32 / sample_rate) * 1000.0;
    let max_shift_frames = (shift_ms / hop_ms.max(1e-3)).ceil() as usize;
    // Ensure the band is wide enough to stay connected across length differences.
    let slope_slack = if n_guide > 1 && n_dub > 1 {
        ((n_dub as f32 / n_guide as f32).ceil() as usize).max(1)
    } else {
        1
    };
    let band = max_shift_frames.max(slope_slack);

    banded_dtw(&guide_feats, &dub_feats, band)
}

/// Align `dub` to `guide` along the DTW warp path using smooth OLA grain resampling.
///
/// - `tightness` in `[0.0, 1.0]`: `0.0` preserves original timing, `1.0` snaps to exact guide timing.
/// - `max_shift_ms`: maximum Sakoe–Chiba DTW shift window in milliseconds.
///
/// Output length matches `guide.len()`, and all samples are guaranteed finite and bounded.
pub fn align_vocal_dub(
    guide: &[f32],
    dub: &[f32],
    sample_rate: f32,
    tightness: f32,
    max_shift_ms: f32,
) -> Vec<f32> {
    let out_len = guide.len();
    if out_len == 0 {
        return Vec::new();
    }
    if dub.is_empty() {
        return vec![0.0; out_len];
    }

    let tight = if tightness.is_finite() {
        tightness.clamp(0.0, 1.0)
    } else {
        0.0
    };

    let dub_clean = sanitize_buffer(dub);
    let dub_peak = buffer_peak(&dub_clean);
    let bound = dub_peak.max(1.0) * 1.5;

    if !sample_rate.is_finite() || sample_rate <= 0.0 || tight <= 1e-6 {
        return copy_fitted(&dub_clean, out_len, bound);
    }

    let guide_clean = sanitize_buffer(guide);
    if buffer_rms(&guide_clean) < SILENCE_RMS || buffer_rms(&dub_clean) < SILENCE_RMS {
        return copy_fitted(&dub_clean, out_len, bound);
    }

    let hop = hop_samples(sample_rate);
    let win = win_samples(sample_rate);
    if out_len < win || dub_clean.len() < win {
        return copy_fitted(&dub_clean, out_len, bound);
    }

    let path = compute_alignment_path(&guide_clean, &dub_clean, sample_rate, max_shift_ms);
    if path.is_empty() {
        return copy_fitted(&dub_clean, out_len, bound);
    }

    let n_guide = frame_count(out_len, hop);
    let raw_deltas = build_frame_deltas(&path, n_guide);
    let smooth_deltas = smooth_deltas_curve(&raw_deltas, 2);

    // Scale shift curve by tightness (0.0 -> identity, 1.0 -> full DTW warp).
    let blended_deltas: Vec<f32> = smooth_deltas.into_iter().map(|d| d * tight).collect();

    ola_resample(&dub_clean, out_len, sample_rate, hop, &blended_deltas, bound)
}

#[inline]
fn hop_samples(sample_rate: f32) -> usize {
    ((sample_rate * HOP_SECONDS).round() as usize).max(1)
}

#[inline]
fn win_samples(sample_rate: f32) -> usize {
    ((sample_rate * WIN_SECONDS).round() as usize).max(4)
}

#[inline]
fn frame_count(len: usize, hop: usize) -> usize {
    if len == 0 {
        0
    } else {
        len.div_ceil(hop).max(1)
    }
}

fn sanitize_buffer(buf: &[f32]) -> Vec<f32> {
    buf.iter()
        .map(|&s| if s.is_finite() { s } else { 0.0 })
        .collect()
}

fn buffer_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    for &s in buf {
        let v = s as f64;
        sum_sq += v * v;
    }
    (sum_sq / buf.len() as f64).sqrt() as f32
}

fn buffer_peak(buf: &[f32]) -> f32 {
    let mut peak = 0.0f32;
    for &s in buf {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    peak
}

fn copy_fitted(dub: &[f32], out_len: usize, bound: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; out_len];
    let copy_n = out_len.min(dub.len());
    for i in 0..copy_n {
        let s = dub[i];
        out[i] = if s.is_finite() {
            s.clamp(-bound, bound)
        } else {
            0.0
        };
    }
    out
}

/// Extract 16-band Mel-spaced log-energy spectral envelopes using a 25 ms Hann window
/// and 10 ms hop.
fn extract_spectral_envelopes(
    signal: &[f32],
    sample_rate: f32,
    hop: usize,
    win: usize,
) -> Vec<[f32; NUM_BANDS]> {
    let n_frames = frame_count(signal.len(), hop);
    if n_frames == 0 {
        return Vec::new();
    }

    // RMS-normalize for feature extraction so level mismatches between guide and dub
    // do not skew spectral distance.
    let rms = buffer_rms(signal);
    let norm_gain = if rms > SILENCE_RMS { 1.0 / rms } else { 0.0 };

    let fft_size = win.next_power_of_two().max(64);
    let half_fft = fft_size / 2;
    let hann = make_hann_window(win);
    let band_bins = build_mel_band_edges(sample_rate, fft_size);

    let mut re = vec![0.0f32; fft_size];
    let mut im = vec![0.0f32; fft_size];
    let mut features = Vec::with_capacity(n_frames);
    let half_win = win / 2;

    for frame_idx in 0..n_frames {
        re.fill(0.0);
        im.fill(0.0);

        let center = (frame_idx * hop) as isize;
        for k in 0..win {
            let src_idx = center - half_win as isize + k as isize;
            if src_idx >= 0 && (src_idx as usize) < signal.len() {
                let s = signal[src_idx as usize];
                let clean = if s.is_finite() { s * norm_gain } else { 0.0 };
                re[k] = clean * hann[k];
            }
        }

        fft_in_place(&mut re, &mut im);

        let mut bands = [0.0f32; NUM_BANDS];
        for b in 0..NUM_BANDS {
            let lo = band_bins[b];
            let mid = band_bins[b + 1];
            let hi = band_bins[b + 2];

            let start_bin = (lo.floor() as usize).clamp(1, half_fft);
            let end_bin = (hi.ceil() as usize).clamp(start_bin, half_fft);

            let mut energy = 0.0f32;
            let mut weight_total = 0.0f32;
            for bin in start_bin..=end_bin {
                let bf = bin as f32;
                let w = if bf <= mid {
                    if mid > lo {
                        ((bf - lo) / (mid - lo)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    }
                } else if hi > mid {
                    ((hi - bf) / (hi - mid)).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if w > 0.0 {
                    let power = re[bin] * re[bin] + im[bin] * im[bin];
                    energy += w * power;
                    weight_total += w;
                }
            }

            if weight_total <= 0.0 {
                let nearest = (mid.round() as usize).clamp(1, half_fft);
                energy = re[nearest] * re[nearest] + im[nearest] * im[nearest];
            } else {
                energy /= weight_total;
            }

            bands[b] = (energy + LOG_FLOOR).ln();
        }
        features.push(bands);
    }

    features
}

fn make_hann_window(len: usize) -> Vec<f32> {
    if len <= 1 {
        return vec![1.0; len];
    }
    let denom = (len - 1) as f32;
    (0..len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / denom).cos()))
        .collect()
}

fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (10.0f32.powf(mel / 2595.0) - 1.0)
}

fn build_mel_band_edges(sample_rate: f32, fft_size: usize) -> [f32; NUM_BANDS + 2] {
    let nyquist = (sample_rate * 0.48).max(200.0);
    let f_lo = MIN_FREQ_HZ.min(nyquist * 0.25);
    let f_hi = MAX_FREQ_HZ.min(nyquist).max(f_lo + 50.0);

    let m_lo = hz_to_mel(f_lo);
    let m_hi = hz_to_mel(f_hi);

    let mut edges = [0.0f32; NUM_BANDS + 2];
    let step = (m_hi - m_lo) / (NUM_BANDS + 1) as f32;
    let bin_scale = fft_size as f32 / sample_rate;
    let max_bin = (fft_size / 2) as f32;

    for (i, edge) in edges.iter_mut().enumerate() {
        let hz = mel_to_hz(m_lo + step * i as f32);
        *edge = (hz * bin_scale).clamp(1.0, max_bin);
    }
    edges
}

/// In-place radix-2 Cooley-Tukey FFT (`re.len()` must be a power of two).
fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if n <= 1 || im.len() != n {
        return;
    }

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Iterative butterfly stages.
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();

        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u = start + k;
                let v = u + half;
                let t_re = re[v] * w_re - im[v] * w_im;
                let t_im = re[v] * w_im + im[v] * w_re;

                re[v] = re[u] - t_re;
                im[v] = im[u] - t_im;
                re[u] += t_re;
                im[u] += t_im;

                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            start += len;
        }
        len <<= 1;
    }
}

#[inline]
fn frame_distance(a: &[f32; NUM_BANDS], b: &[f32; NUM_BANDS]) -> f32 {
    let mut sum_sq = 0.0f32;
    for k in 0..NUM_BANDS {
        let d = a[k] - b[k];
        sum_sq += d * d;
    }
    (sum_sq / NUM_BANDS as f32).sqrt()
}

/// Banded Sakoe–Chiba DTW returning monotonic `(guide_frame, dub_frame)` pairs
/// from `(0, 0)` to `(n_guide - 1, n_dub - 1)`.
fn banded_dtw(
    guide: &[[f32; NUM_BANDS]],
    dub: &[[f32; NUM_BANDS]],
    band: usize,
) -> Vec<(usize, usize)> {
    let n = guide.len();
    let m = dub.len();

    let center_j = |i: usize| -> usize {
        if n <= 1 || m <= 1 {
            0
        } else {
            ((i as u64 * (m - 1) as u64 + (n - 1) as u64 / 2) / (n - 1) as u64) as usize
        }
    };

    let band_bounds = |i: usize| -> (usize, usize) {
        let c = center_j(i);
        let lo = c.saturating_sub(band);
        let hi = (c + band).min(m - 1);
        (lo, hi)
    };

    let max_width = (2 * band + 1).min(m);
    let inf = f32::INFINITY;

    // Backpointer codes: 0 = start/none, 1 = diag (i-1, j-1), 2 = up (i-1, j), 3 = left (i, j-1).
    let mut backptr = vec![0u8; n * max_width];
    let mut row_lo = vec![0usize; n];
    let mut prev_cost = vec![inf; max_width];
    let mut curr_cost = vec![inf; max_width];

    for i in 0..n {
        let (lo, hi) = band_bounds(i);
        row_lo[i] = lo;
        curr_cost.fill(inf);
        let row_offset = i * max_width;

        let prev_lo = if i > 0 { row_lo[i - 1] } else { 0 };
        let prev_hi = if i > 0 {
            band_bounds(i - 1).1
        } else {
            0
        };

        for j in lo..=hi {
            let local = frame_distance(&guide[i], &dub[j]);
            let col = j - lo;

            if i == 0 && j == 0 {
                curr_cost[col] = local;
                backptr[row_offset + col] = 0;
                continue;
            }

            let mut best_cost = inf;
            let mut best_dir = 0u8;

            // Diagonal (i - 1, j - 1) — checked first so ties favor diagonal steps.
            if i > 0 && j > 0 && j - 1 >= prev_lo && j - 1 <= prev_hi {
                let c = prev_cost[(j - 1) - prev_lo];
                if c < best_cost {
                    best_cost = c;
                    best_dir = 1;
                }
            }

            // Up (i - 1, j).
            if i > 0 && j >= prev_lo && j <= prev_hi {
                let c = prev_cost[j - prev_lo];
                if c < best_cost {
                    best_cost = c;
                    best_dir = 2;
                }
            }

            // Left (i, j - 1).
            if j > lo {
                let c = curr_cost[col - 1];
                if c < best_cost {
                    best_cost = c;
                    best_dir = 3;
                }
            }

            if best_dir != 0 {
                curr_cost[col] = best_cost + local;
                backptr[row_offset + col] = best_dir;
            }
        }

        std::mem::swap(&mut prev_cost, &mut curr_cost);
    }

    // Backtrack from (n - 1, m - 1) to (0, 0).
    let mut path = Vec::with_capacity(n + m);
    let mut i = n - 1;
    let mut j = m - 1;
    path.push((i, j));

    while i > 0 || j > 0 {
        let lo = row_lo[i];
        let dir = if j >= lo && j - lo < max_width {
            backptr[i * max_width + (j - lo)]
        } else {
            0
        };

        match dir {
            1 => {
                i -= 1;
                j -= 1;
            }
            2 => {
                i -= 1;
            }
            3 => {
                j -= 1;
            }
            _ => {
                // Fallback if disconnected (should not occur with slope_slack >= 1).
                if i > 0 && j > 0 {
                    i -= 1;
                    j -= 1;
                } else if i > 0 {
                    i -= 1;
                } else {
                    j -= 1;
                }
            }
        }
        path.push((i, j));
    }

    path.reverse();
    path
}

/// Collapse the DTW path into per-guide-frame shift deltas: `delta[i] = mean(dub_frame) - i`.
fn build_frame_deltas(path: &[(usize, usize)], n_guide: usize) -> Vec<f32> {
    let mut sum = vec![0.0f64; n_guide];
    let mut count = vec![0usize; n_guide];

    for &(gi, dj) in path {
        if gi < n_guide {
            sum[gi] += dj as f64;
            count[gi] += 1;
        }
    }

    let mut deltas = vec![0.0f32; n_guide];
    let mut last_delta = 0.0f32;
    for i in 0..n_guide {
        if count[i] > 0 {
            let mean_dub = (sum[i] / count[i] as f64) as f32;
            last_delta = mean_dub - i as f32;
        }
        deltas[i] = last_delta;
    }
    deltas
}

/// Apply a small symmetric triangular smoothing kernel to the frame-delta curve
/// with edge replication so constant shifts remain exact.
fn smooth_deltas_curve(deltas: &[f32], radius: usize) -> Vec<f32> {
    let n = deltas.len();
    if n <= 2 || radius == 0 {
        return deltas.to_vec();
    }

    let mut out = vec![0.0f32; n];
    let r = radius as isize;
    for i in 0..n {
        let mut acc = 0.0f32;
        let mut w_sum = 0.0f32;
        for offset in -r..=r {
            let idx = (i as isize + offset).clamp(0, (n - 1) as isize) as usize;
            let w = (radius as isize + 1 - offset.abs()) as f32;
            acc += deltas[idx] * w;
            w_sum += w;
        }
        out[i] = if w_sum > 0.0 { acc / w_sum } else { deltas[i] };
    }
    out
}

/// Smooth WSOLA / OLA grain synthesis along the blended frame-delta warp curve.
fn ola_resample(
    dub: &[f32],
    out_len: usize,
    sample_rate: f32,
    hop: usize,
    deltas: &[f32],
    bound: f32,
) -> Vec<f32> {
    // 32 ms Hann grain with 75% overlap (4x overlap-add).
    let mut grain_len = ((sample_rate * 0.032).round() as usize).max(16);
    if grain_len % 2 != 0 {
        grain_len += 1;
    }
    let synth_hop = (grain_len / 4).max(1);
    let half_grain = grain_len / 2;
    let hann = make_hann_window(grain_len);

    // Small WSOLA phase-alignment search radius (±2.5 ms) for pitch-period coherence.
    let search_radius = ((sample_rate * 0.0025).round() as isize).clamp(0, 128);
    let search_step = (search_radius / 16).max(1);

    let mut out = vec![0.0f32; out_len];
    let mut weight_sum = vec![0.0f32; out_len];

    let sample_delta = |sample_pos: f32| -> f32 {
        if deltas.is_empty() {
            return 0.0;
        }
        let f = (sample_pos / hop as f32).clamp(0.0, (deltas.len() - 1) as f32);
        let lo = f.floor() as usize;
        let hi = (lo + 1).min(deltas.len() - 1);
        let frac = f - lo as f32;
        deltas[lo] + (deltas[hi] - deltas[lo]) * frac
    };

    let sample_dub = |pos: f32| -> f32 {
        if pos < 0.0 || dub.is_empty() {
            return 0.0;
        }
        let idx = pos.floor() as usize;
        if idx >= dub.len() {
            return 0.0;
        }
        let frac = pos - idx as f32;
        let s0 = dub[idx];
        let s1 = if idx + 1 < dub.len() {
            dub[idx + 1]
        } else {
            0.0
        };
        s0 + (s1 - s0) * frac
    };

    let mut out_center = 0usize;
    let mut prev_src_center = 0.0f32;
    let mut is_first_grain = true;

    while out_center < out_len + half_grain {
        let delta_frames = sample_delta(out_center as f32);
        let target_src_center = out_center as f32 + delta_frames * hop as f32;

        // Only run WSOLA micro-search when local warp rate deviates from 1.0 (stretching/compressing).
        let natural_src_center = prev_src_center + synth_hop as f32;
        let warp_deviation = (target_src_center - natural_src_center).abs();
        let src_center = if !is_first_grain && search_radius > 0 && warp_deviation > 1.0 {
            let best_offset = find_wsola_offset(
                dub,
                &out,
                &weight_sum,
                out_center,
                target_src_center,
                half_grain,
                synth_hop,
                search_radius,
                search_step,
            );
            target_src_center + best_offset as f32
        } else {
            target_src_center
        };

        for k in 0..grain_len {
            let out_idx = out_center as isize - half_grain as isize + k as isize;
            if out_idx < 0 || out_idx as usize >= out_len {
                continue;
            }
            let src_pos = src_center - half_grain as f32 + k as f32;
            let w = hann[k];
            let s = sample_dub(src_pos);
            let oi = out_idx as usize;
            out[oi] += s * w;
            weight_sum[oi] += w;
        }

        prev_src_center = src_center;
        is_first_grain = false;
        out_center += synth_hop;
    }

    for i in 0..out_len {
        let v = if weight_sum[i] > 1e-6 {
            out[i] / weight_sum[i]
        } else {
            0.0
        };
        out[i] = if v.is_finite() {
            v.clamp(-bound, bound)
        } else {
            0.0
        };
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn find_wsola_offset(
    dub: &[f32],
    out: &[f32],
    weight_sum: &[f32],
    out_center: usize,
    target_src_center: f32,
    half_grain: usize,
    synth_hop: usize,
    search_radius: isize,
    search_step: isize,
) -> isize {
    // Compare the leading overlap region of the new grain against the already-synthesized output.
    let overlap_len = (half_grain).min(synth_hop * 2);
    let out_start = out_center as isize - half_grain as isize;
    let src_start = target_src_center.round() as isize - half_grain as isize;

    // Check if the overlap region has meaningful energy.
    let mut ref_energy = 0.0f32;
    for k in (0..overlap_len).step_by(2) {
        let oi = out_start + k as isize;
        if oi >= 0 && (oi as usize) < out.len() {
            let w = weight_sum[oi as usize];
            if w > 1e-5 {
                let r = out[oi as usize] / w;
                ref_energy += r * r;
            }
        }
    }
    if ref_energy < 1e-8 {
        return 0;
    }

    let mut best_offset = 0isize;
    let mut best_score = f32::NEG_INFINITY;

    let mut off = -search_radius;
    while off <= search_radius {
        let mut dot = 0.0f32;
        let mut cand_energy = 0.0f32;
        for k in (0..overlap_len).step_by(2) {
            let oi = out_start + k as isize;
            let si = src_start + off + k as isize;
            if oi >= 0
                && (oi as usize) < out.len()
                && si >= 0
                && (si as usize) < dub.len()
            {
                let w = weight_sum[oi as usize];
                if w > 1e-5 {
                    let r = out[oi as usize] / w;
                    let c = dub[si as usize];
                    dot += r * c;
                    cand_energy += c * c;
                }
            }
        }
        let denom = (ref_energy * cand_energy).sqrt();
        let score = if denom > 1e-8 { dot / denom } else { 0.0 };
        if score > best_score {
            best_score = score;
            best_offset = off;
        }
        off += search_step;
    }

    best_offset
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthesize a multi-syllable pulsed vocal-like signal (harmonic voice carrier
    /// modulated by distinct syllable bursts with formant-like harmonics).
    fn synth_vocal_syllables(sample_rate: f32, duration_s: f32, shift_ms: f32) -> Vec<f32> {
        let n = (sample_rate * duration_s).round() as usize;
        let shift_s = shift_ms / 1000.0;
        let syllables: &[(f32, f32, f32)] = &[
            // (start_s, duration_s, fundamental_hz)
            (0.15, 0.14, 180.0),
            (0.38, 0.16, 220.0),
            (0.65, 0.12, 195.0),
            (0.88, 0.18, 240.0),
            (1.18, 0.15, 200.0),
        ];

        let mut buf = vec![0.0f32; n];
        for (i, sample) in buf.iter_mut().enumerate() {
            let t = i as f32 / sample_rate - shift_s;
            let mut val = 0.0f32;
            for &(start, dur, f0) in syllables {
                if t >= start && t <= start + dur {
                    let local = (t - start) / dur;
                    // Smooth raised-cosine syllable envelope.
                    let env = 0.5 * (1.0 - (2.0 * PI * local).cos());
                    let harmonic = 0.55 * (2.0 * PI * f0 * t).sin()
                        + 0.30 * (2.0 * PI * 2.0 * f0 * t).sin()
                        + 0.15 * (2.0 * PI * 3.0 * f0 * t).sin()
                        + 0.10 * (2.0 * PI * 5.0 * f0 * t).sin();
                    val += env * harmonic;
                }
            }
            *sample = val * 0.7;
        }
        buf
    }

    /// Compute the peak cross-correlation lag in milliseconds between `guide` and `dub`
    /// envelopes (positive lag means `dub` occurs later than `guide`).
    fn envelope_peak_lag_ms(
        guide: &[f32],
        dub: &[f32],
        sample_rate: f32,
        max_lag_ms: f32,
    ) -> f32 {
        let env_hop = ((sample_rate * 0.001).round() as usize).max(1); // 1 ms hop
        let env_win = ((sample_rate * 0.010).round() as usize).max(env_hop); // 10 ms RMS window
        let to_env = |sig: &[f32]| -> Vec<f32> {
            let n_frames = sig.len().div_ceil(env_hop);
            let mut env = Vec::with_capacity(n_frames);
            for f in 0..n_frames {
                let start = f * env_hop;
                let end = (start + env_win).min(sig.len());
                let slice = &sig[start..end];
                let sum: f32 = slice.iter().map(|&x| x * x).sum();
                env.push((sum / slice.len().max(1) as f32).sqrt());
            }
            env
        };

        let g = to_env(guide);
        let d = to_env(dub);
        let max_lag = (max_lag_ms.ceil() as isize).max(1);

        let mut best_lag = 0isize;
        let mut best_corr = f32::NEG_INFINITY;
        for lag in -max_lag..=max_lag {
            let mut corr = 0.0f32;
            for i in 0..g.len() {
                let j = i as isize + lag;
                if j >= 0 && (j as usize) < d.len() {
                    corr += g[i] * d[j as usize];
                }
            }
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }
        best_lag as f32 * (env_hop as f32 / sample_rate) * 1000.0
    }

    #[test]
    fn vocalsync_aligns_65ms_delayed_dub_under_15ms() {
        let sr = 44_100.0f32;
        let guide = synth_vocal_syllables(sr, 1.6, 0.0);
        let dub = synth_vocal_syllables(sr, 1.6, 65.0);

        let lag_before = envelope_peak_lag_ms(&guide, &dub, sr, 120.0);
        assert!(
            (lag_before - 65.0).abs() <= 6.0,
            "expected initial lag ~65 ms, got {lag_before:.2} ms"
        );

        let path = compute_alignment_path(&guide, &dub, sr, 120.0);
        assert!(!path.is_empty());
        assert_eq!(path[0], (0, 0));
        for w in path.windows(2) {
            assert!(w[1].0 >= w[0].0 && w[1].1 >= w[0].1, "path must be monotonic");
        }

        let aligned = align_vocal_dub(&guide, &dub, sr, 1.0, 120.0);
        assert_eq!(aligned.len(), guide.len());
        assert!(
            aligned.iter().all(|s| s.is_finite() && s.abs() <= 2.0),
            "aligned output must be finite and bounded"
        );

        let lag_after = envelope_peak_lag_ms(&guide, &aligned, sr, 120.0);
        println!(
            "vocalsync_aligns_65ms_delayed_dub_under_15ms: lag_before={lag_before:.2} ms -> lag_after={lag_after:.2} ms"
        );
        assert!(
            lag_after.abs() < 15.0,
            "expected aligned lag < 15 ms, got {lag_after:.2} ms (before: {lag_before:.2} ms)"
        );
    }

    #[test]
    fn vocalsync_tightness_zero_preserves_original_timing() {
        let sr = 44_100.0f32;
        let guide = synth_vocal_syllables(sr, 1.2, 0.0);
        let dub = synth_vocal_syllables(sr, 1.2, 65.0);

        let out = align_vocal_dub(&guide, &dub, sr, 0.0, 120.0);
        assert_eq!(out.len(), guide.len());
        let max_diff = out
            .iter()
            .zip(dub.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_diff < 1e-6,
            "tightness=0.0 must preserve original timing, max_diff={max_diff}"
        );

        let lag = envelope_peak_lag_ms(&guide, &out, sr, 120.0);
        assert!(
            (lag - 65.0).abs() <= 6.0,
            "expected tightness=0.0 lag ~65 ms, got {lag:.2} ms"
        );
    }

    #[test]
    fn vocalsync_silent_and_short_buffers_never_panic_or_nan() {
        let sr = 48_000.0f32;

        // Empty buffers.
        assert!(compute_alignment_path(&[], &[], sr, 100.0).is_empty());
        assert!(align_vocal_dub(&[], &[], sr, 1.0, 100.0).is_empty());
        assert_eq!(align_vocal_dub(&[0.0; 16], &[], sr, 1.0, 100.0), vec![0.0; 16]);

        // Silent buffers.
        let silent_g = vec![0.0f32; 4800];
        let silent_d = vec![0.0f32; 4800];
        let out_silent = align_vocal_dub(&silent_g, &silent_d, sr, 1.0, 100.0);
        assert_eq!(out_silent.len(), silent_g.len());
        assert!(out_silent.iter().all(|s| s.is_finite() && *s == 0.0));

        // Short buffers (< 1 window).
        let short_g = vec![0.1f32, -0.2, 0.3, -0.1, 0.05];
        let short_d = vec![0.0f32, 0.1, -0.2];
        let out_short = align_vocal_dub(&short_g, &short_d, sr, 1.0, 80.0);
        assert_eq!(out_short.len(), short_g.len());
        assert!(out_short.iter().all(|s| s.is_finite()));

        // NaN / Inf resilience & invalid sample rate.
        let dirty_g = vec![f32::NAN, 0.2, f32::INFINITY, -0.3];
        let dirty_d = vec![f32::NEG_INFINITY, 0.5, f32::NAN, 0.1];
        let out_dirty = align_vocal_dub(&dirty_g, &dirty_d, sr, 1.0, 80.0);
        assert_eq!(out_dirty.len(), dirty_g.len());
        assert!(out_dirty.iter().all(|s| s.is_finite()));

        let out_bad_sr = align_vocal_dub(&short_g, &short_d, 0.0, 1.0, 80.0);
        assert_eq!(out_bad_sr.len(), short_g.len());
        assert!(out_bad_sr.iter().all(|s| s.is_finite()));
    }
}
