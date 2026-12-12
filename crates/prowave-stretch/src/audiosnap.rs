//! SONAR AudioSnap — Phase-Locked Multi-Mic Group Transient Quantizer.
//!
//! Multi-mic recordings (such as drum kits with close kick/snare mics and stereo overheads)
//! must stay phase-locked when quantized: stretching each microphone independently breaks
//! inter-mic delay relationships and causes comb-filtering.
//!
//! This module solves that in two steps:
//! 1. [`detect_group_transients`] computes a normalized spectral-flux + energy onset function
//!    summed across all tracks in the group to build a single shared transient pool.
//! 2. [`quantize_group_phase_locked`] snaps those shared markers toward the musical beat grid
//!    by `strength` (`0.0..=1.0`) and applies the **exact same sample-level warp map** (1:1
//!    transient-locked attack windows + group-shared WSOLA grain positions) to every track.

use std::f64::consts::{PI, TAU};

/// Analysis window for high-resolution onset detection (256 samples ≈ 5.3 ms at 48 kHz).
const ODF_WIN: usize = 256;
/// Analysis hop for onset detection (64 samples ≈ 1.33 ms at 48 kHz).
const ODF_HOP: usize = 64;
/// Half-spectrum bin count for `ODF_WIN`.
const ODF_BINS: usize = ODF_WIN / 2 + 1;

/// Maximum WSOLA grain size for stretching inter-transient tails.
const TAIL_FRAME: usize = 512;
/// WSOLA similarity search radius for inter-transient tails.
const TAIL_SEARCH: isize = 128;
/// Coarse search step before 1-sample refinement.
const TAIL_SEARCH_STEP: isize = 4;

/// Detects a shared, phase-aligned transient pool across all tracks in a multi-mic group.
///
/// Each active track is peak-normalized so quiet room/overhead mics contribute alongside loud
/// close mics. Half-wave rectified log-spectral flux and short-time energy rise are summed across
/// the group, peak-picked with an adaptive threshold controlled by `sensitivity` (`0.0..=1.0`),
/// and refined to the sample-accurate leading edge of each attack.
pub fn detect_group_transients(
    tracks: &[&[f32]],
    sample_rate: f32,
    sensitivity: f32,
) -> Vec<usize> {
    if tracks.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Vec::new();
    }
    let max_len = tracks.iter().map(|t| t.len()).max().unwrap_or(0);
    if max_len < ODF_WIN {
        return Vec::new();
    }

    let sens = if sensitivity.is_finite() {
        sensitivity.clamp(0.0, 1.0) as f64
    } else {
        0.5
    };

    // Per-track peak normalization factors (ignore silent tracks).
    let scales: Vec<f32> = tracks
        .iter()
        .map(|track| {
            let peak = track
                .iter()
                .fold(0.0f32, |acc, &s| if s.is_finite() { acc.max(s.abs()) } else { acc });
            if peak > 1e-6 {
                1.0 / peak
            } else {
                0.0
            }
        })
        .collect();

    if scales.iter().all(|&s| s == 0.0) {
        return Vec::new();
    }

    let num_hops = (max_len - ODF_WIN) / ODF_HOP + 1;
    let mut group_odf = vec![0.0f64; num_hops];

    // Precompute Hann window and FFT twiddles for `ODF_WIN`.
    let hann: Vec<f64> = (0..ODF_WIN)
        .map(|n| 0.5 * (1.0 - (TAU * n as f64 / ODF_WIN as f64).cos()))
        .collect();
    let fft_plan = SmallFft::new(ODF_WIN);

    let mut re = vec![0.0f64; ODF_WIN];
    let mut im = vec![0.0f64; ODF_WIN];
    let mut prev_mag = vec![0.0f64; ODF_BINS];
    let mut track_odf = vec![0.0f64; num_hops];

    for (track, &scale) in tracks.iter().zip(scales.iter()) {
        if scale == 0.0 {
            continue;
        }
        prev_mag.fill(0.0);
        track_odf.fill(0.0);
        let mut prev_rms = 0.0f64;

        for (h, odf_slot) in track_odf.iter_mut().enumerate() {
            let start = h * ODF_HOP;
            let mut energy = 0.0f64;
            for i in 0..ODF_WIN {
                let raw = track.get(start + i).copied().unwrap_or(0.0);
                let s = if raw.is_finite() {
                    (raw * scale) as f64
                } else {
                    0.0
                };
                let ws = s * hann[i];
                energy += ws * ws;
                re[i] = ws;
                im[i] = 0.0;
            }
            let rms = (energy / ODF_WIN as f64).sqrt();
            fft_plan.fft(&mut re, &mut im);

            let mut flux = 0.0f64;
            for k in 0..ODF_BINS {
                let mag = (1.0 + 10.0 * re[k].hypot(im[k])).ln();
                if h > 0 {
                    let diff = mag - prev_mag[k];
                    if diff > 0.0 {
                        flux += diff;
                    }
                }
                prev_mag[k] = mag;
            }

            let energy_rise = if h > 0 { (rms - prev_rms).max(0.0) } else { 0.0 };
            prev_rms = rms;

            *odf_slot = flux + energy_rise * 40.0;
        }

        // Normalize track ODF by its mean so every active mic contributes equally.
        let mean = track_odf.iter().sum::<f64>() / (num_hops as f64).max(1.0);
        if mean > 1e-12 {
            let inv = 1.0 / mean;
            for (g, &t) in group_odf.iter_mut().zip(track_odf.iter()) {
                *g += t * inv;
            }
        }
    }

    // Adaptive peak-picking on the summed group ODF.
    let global_mean = group_odf.iter().sum::<f64>() / (num_hops as f64).max(1.0);
    if global_mean <= 1e-12 {
        return Vec::new();
    }

    // Sensitivity 0.0 => strict (5.0x), 0.5 => balanced (3.0x), 1.0 => sensitive (1.5x).
    let thresh_mult = 5.0 - 3.5 * sens;
    let local_radius: usize = 8;
    let min_gap_samples = ((0.040 * sample_rate as f64).round() as usize).max(ODF_WIN);

    // Precompute normalized group instantaneous power for sample-accurate edge refinement.
    let mut group_power = vec![0.0f64; max_len];
    for (track, &scale) in tracks.iter().zip(scales.iter()) {
        if scale == 0.0 {
            continue;
        }
        for (i, &s) in track.iter().enumerate() {
            if s.is_finite() {
                let v = (s * scale) as f64;
                group_power[i] += v * v;
            }
        }
    }

    let mut markers: Vec<usize> = Vec::new();
    for h in 1..(num_hops.saturating_sub(1)) {
        let val = group_odf[h];
        if val < group_odf[h - 1] || val <= group_odf[h + 1] {
            continue;
        }

        let win_start = h.saturating_sub(local_radius);
        let win_end = (h + local_radius + 1).min(num_hops);
        let local_mean =
            group_odf[win_start..win_end].iter().sum::<f64>() / (win_end - win_start) as f64;

        let threshold = local_mean * thresh_mult + global_mean * 0.5;
        if val <= threshold {
            continue;
        }

        // Refine coarse hop to the exact leading edge of the transient attack.
        let refined = refine_leading_edge(&group_power, h * ODF_HOP, ODF_WIN);

        if let Some(&prev) = markers.last() {
            if refined < prev + min_gap_samples {
                continue;
            }
        }
        markers.push(refined);
    }

    markers
}

/// Refines a coarse onset window `[win_start .. win_start + win_len]` to the sample where
/// the group attack leading edge first crosses 15% of the local peak power.
fn refine_leading_edge(group_power: &[f64], win_start: usize, win_len: usize) -> usize {
    let end = (win_start + win_len).min(group_power.len());
    if win_start >= end {
        return win_start.min(group_power.len().saturating_sub(1));
    }

    let mut peak_val = 0.0f64;
    let mut peak_idx = win_start;
    for (offset, &p) in group_power[win_start..end].iter().enumerate() {
        if p > peak_val {
            peak_val = p;
            peak_idx = win_start + offset;
        }
    }
    if peak_val <= 1e-12 {
        return win_start;
    }

    // Walk forward from `win_start` up to `peak_idx` to locate the leading edge of the
    // earliest microphone in the group.
    let edge_thresh = peak_val * 0.15;
    for (offset, &p) in group_power[win_start..=peak_idx].iter().enumerate() {
        if p >= edge_thresh {
            return win_start + offset;
        }
    }
    peak_idx
}

/// Quantizes a multi-mic track group to a musical beat grid while keeping all tracks
/// sample-accurately phase-locked.
///
/// - `tracks`: slice of mono track buffers belonging to the same phase-locked mix group.
/// - `sample_rate`: sample rate in Hz.
/// - `bpm`: tempo in beats per minute.
/// - `grid_beats`: quantization grid resolution in beats (e.g. `0.25` for 16th notes,
///   `0.5` for 8th notes, `1.0` for quarter notes).
/// - `strength`: quantization strength in `0.0..=1.0` (`0.0` returns an exact copy of the
///   input tracks; `1.0` snaps markers fully to the grid).
/// - `sensitivity`: transient detector sensitivity in `0.0..=1.0`.
pub fn quantize_group_phase_locked(
    tracks: &[&[f32]],
    sample_rate: f32,
    bpm: f64,
    grid_beats: f64,
    strength: f32,
    sensitivity: f32,
) -> Vec<Vec<f32>> {
    if tracks.is_empty() {
        return Vec::new();
    }

    let strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Identity fast-path for strength == 0 or invalid timing parameters.
    if strength == 0.0
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || !bpm.is_finite()
        || bpm <= 0.0
        || !grid_beats.is_finite()
        || grid_beats <= 0.0
    {
        return tracks.iter().map(|t| t.to_vec()).collect();
    }

    let max_len = tracks.iter().map(|t| t.len()).max().unwrap_or(0);
    if max_len == 0 {
        return tracks.iter().map(|_| Vec::new()).collect();
    }

    let transients = detect_group_transients(tracks, sample_rate, sensitivity);
    if transients.is_empty() {
        return tracks.iter().map(|t| t.to_vec()).collect();
    }

    // Build a single shared monotonic warp map: `(src_sample, dst_sample)` anchor pairs.
    let grid_samples = (60.0 / bpm) * grid_beats * (sample_rate as f64);
    let anchors = build_warp_anchors(&transients, max_len, grid_samples, strength as f64);
    if anchors.len() < 2 || anchors.iter().all(|&(s, d)| s == d) {
        return tracks.iter().map(|t| t.to_vec()).collect();
    }

    // Build normalized mono group sum for computing shared WSOLA grain offsets.
    let group_mix = build_normalized_group_mix(tracks, max_len);

    // 20 ms 1:1 transient-lock window so close + overhead attacks stay 100% phase-identical.
    let lock_window = ((0.020 * sample_rate as f64).round() as usize).max(64);
    let xfade_max = ((0.002 * sample_rate as f64).round() as usize).max(16);

    // Allocate output buffers (one per track, matching each track's original length).
    let mut outputs: Vec<Vec<f32>> = tracks.iter().map(|_| vec![0.0f32; max_len]).collect();

    // Process each inter-anchor segment using the EXACT SAME warp plan across every track.
    for seg_idx in 0..(anchors.len() - 1) {
        let (src_a, dst_a) = anchors[seg_idx];
        let (src_b, dst_b) = anchors[seg_idx + 1];
        let src_len = src_b.saturating_sub(src_a);
        let dst_len = dst_b.saturating_sub(dst_a);
        if src_len == 0 || dst_len == 0 {
            continue;
        }

        // Segment 0 starts at sample 0 (not necessarily a transient); subsequent segments
        // start right on a detected transient and receive 1:1 transient locking.
        let lock_len = if seg_idx == 0 {
            0
        } else {
            let max_lock = (src_len.min(dst_len) * 3) / 4;
            lock_window.min(max_lock)
        };

        // 1. Copy the 1:1 transient-locked attack region identically for every track.
        if lock_len > 0 {
            for (track, out) in tracks.iter().zip(outputs.iter_mut()) {
                for k in 0..lock_len {
                    out[dst_a + k] = track.get(src_a + k).copied().unwrap_or(0.0);
                }
            }
        }

        // 2. Warp the remaining tail `[src_a + lock_len .. src_b]` -> `[dst_a + lock_len .. dst_b]`
        //    using one group-shared WSOLA grain plan computed on `group_mix`.
        let tail_src_start = src_a + lock_len;
        let tail_dst_start = dst_a + lock_len;
        let tail_src_len = src_b - tail_src_start;
        let tail_dst_len = dst_b - tail_dst_start;

        if tail_src_len > 0 && tail_dst_len > 0 {
            if tail_src_len == tail_dst_len {
                for (track, out) in tracks.iter().zip(outputs.iter_mut()) {
                    for k in 0..tail_dst_len {
                        out[tail_dst_start + k] =
                            track.get(tail_src_start + k).copied().unwrap_or(0.0);
                    }
                }
            } else {
                let plan = build_shared_wsola_plan(
                    &group_mix[tail_src_start..src_b],
                    tail_src_len,
                    tail_dst_len,
                );
                for (track, out) in tracks.iter().zip(outputs.iter_mut()) {
                    apply_wsola_plan(
                        track,
                        tail_src_start,
                        src_b,
                        &plan,
                        &mut out[tail_dst_start..dst_b],
                    );
                }
            }

            // Short equal-power-like cosine crossfade at the lock->tail junction if present.
            if lock_len > 0 {
                let xf = xfade_max.min(lock_len / 2).min(tail_dst_len / 2);
                if xf >= 4 {
                    for (track, out) in tracks.iter().zip(outputs.iter_mut()) {
                        for k in 0..xf {
                            let t = (k as f64 + 0.5) / (xf as f64);
                            let w_tail = (0.5 * (1.0 - (PI * t).cos())) as f32;
                            let w_lock = 1.0 - w_tail;
                            let locked_cont = track
                                .get(tail_src_start + k)
                                .copied()
                                .unwrap_or(0.0);
                            let tail_s = out[tail_dst_start + k];
                            out[tail_dst_start + k] = locked_cont * w_lock + tail_s * w_tail;
                        }
                    }
                }
            }
        }
    }

    // Truncate each output to its corresponding input track's exact original length.
    for (track, out) in tracks.iter().zip(outputs.iter_mut()) {
        out.truncate(track.len());
    }

    outputs
}

fn build_warp_anchors(
    transients: &[usize],
    total_len: usize,
    grid_samples: f64,
    strength: f64,
) -> Vec<(usize, usize)> {
    const MIN_SEG: usize = 32;
    let mut anchors = Vec::with_capacity(transients.len() + 2);
    anchors.push((0, 0));

    let mut prev_src = 0usize;
    let mut prev_dst = 0usize;

    for &src in transients {
        if src <= prev_src + MIN_SEG || src + MIN_SEG >= total_len {
            continue;
        }
        let nearest_grid = (src as f64 / grid_samples).round() * grid_samples;
        let target_f = src as f64 + (nearest_grid - src as f64) * strength;
        let dst = target_f.round().clamp(0.0, total_len as f64) as usize;

        if dst <= prev_dst + MIN_SEG || dst + MIN_SEG >= total_len {
            continue;
        }

        // Guard against extreme segment stretch ratios (> 4x or < 0.25x).
        let ratio = (dst - prev_dst) as f64 / (src - prev_src) as f64;
        if !(0.25..=4.0).contains(&ratio) {
            continue;
        }

        anchors.push((src, dst));
        prev_src = src;
        prev_dst = dst;
    }

    if total_len > prev_src && total_len > prev_dst {
        anchors.push((total_len, total_len));
    }

    anchors
}

fn build_normalized_group_mix(tracks: &[&[f32]], max_len: usize) -> Vec<f32> {
    let mut mix = vec![0.0f32; max_len];
    for track in tracks {
        let peak = track
            .iter()
            .fold(0.0f32, |acc, &s| if s.is_finite() { acc.max(s.abs()) } else { acc });
        if peak <= 1e-6 {
            continue;
        }
        let inv = 1.0 / peak;
        for (dst, &s) in mix.iter_mut().zip(track.iter()) {
            if s.is_finite() {
                *dst += s * inv;
            }
        }
    }
    mix
}

/// Shared sample-level WSOLA grain plan computed once on the group mix and applied
/// identically to every microphone track.
struct SharedWsolaPlan {
    frame: usize,
    window: Vec<f32>,
    /// `(src_offset, dst_offset)` for each grain (relative to segment start).
    grains: Vec<(usize, usize)>,
    win_sum: Vec<f32>,
}

fn build_shared_wsola_plan(
    mix_seg: &[f32],
    src_len: usize,
    dst_len: usize,
) -> SharedWsolaPlan {
    let frame = TAIL_FRAME.min(src_len.max(32)).min(dst_len.max(32)) & !1;
    let frame = frame.max(16);
    let overlap = frame / 2;
    let hop_out = overlap;
    let factor = dst_len as f64 / src_len.max(1) as f64;
    let hop_in_f = (hop_out as f64) / factor;

    let window: Vec<f32> = (0..frame)
        .map(|n| (0.5 * (1.0 - (TAU * (n as f64 + 0.5) / frame as f64).cos())) as f32)
        .collect();

    let num_grains = dst_len.div_ceil(hop_out).saturating_add(1);
    let buf_len = num_grains * hop_out + frame;
    let mut scratch_out = vec![0.0f32; buf_len];
    let mut win_sum = vec![0.0f32; dst_len];
    let mut grains = Vec::with_capacity(num_grains);

    for g in 0..num_grains {
        let write = g * hop_out;
        if write >= dst_len {
            break;
        }
        let nominal = (g as f64 * hop_in_f).round() as isize;
        let offset = if g == 0 {
            0
        } else {
            best_wsola_offset(mix_seg, &scratch_out, write, nominal, overlap, src_len)
        };
        let max_start = src_len.saturating_sub(frame);
        let start = (nominal + offset).clamp(0, max_start as isize) as usize;
        grains.push((start, write));

        for (n, &w) in window.iter().enumerate() {
            let at = write + n;
            if at < buf_len {
                let s = mix_seg.get(start + n).copied().unwrap_or(0.0);
                scratch_out[at] += s * w;
            }
            if at < dst_len {
                win_sum[at] += w;
            }
        }
    }

    SharedWsolaPlan {
        frame,
        window,
        grains,
        win_sum,
    }
}

fn best_wsola_offset(
    mix: &[f32],
    out: &[f32],
    write: usize,
    nominal: isize,
    overlap: usize,
    src_len: usize,
) -> isize {
    let search = TAIL_SEARCH.min((src_len / 4) as isize);
    let mut best = 0isize;
    let mut best_score = f64::NEG_INFINITY;

    let mut delta = -search;
    while delta <= search {
        if let Some(score) = wsola_similarity(mix, out, write, nominal + delta, overlap, src_len) {
            if score > best_score {
                best_score = score;
                best = delta;
            }
        }
        delta += TAIL_SEARCH_STEP;
    }

    let coarse = best;
    for d in (coarse - TAIL_SEARCH_STEP + 1)..=(coarse + TAIL_SEARCH_STEP - 1) {
        if d % TAIL_SEARCH_STEP == 0 {
            continue;
        }
        if let Some(score) = wsola_similarity(mix, out, write, nominal + d, overlap, src_len) {
            if score > best_score {
                best_score = score;
                best = d;
            }
        }
    }
    best
}

fn wsola_similarity(
    mix: &[f32],
    out: &[f32],
    write: usize,
    start: isize,
    overlap: usize,
    src_len: usize,
) -> Option<f64> {
    if start < 0 || (start as usize) + overlap > src_len || write + overlap > out.len() {
        return None;
    }
    let start = start as usize;
    let mut dot = 0.0f64;
    let mut in_e = 1e-12f64;
    let mut out_e = 1e-12f64;
    for n in 0..overlap {
        let a = out[write + n] as f64;
        let b = mix[start + n] as f64;
        dot += a * b;
        out_e += a * a;
        in_e += b * b;
    }
    Some(dot / (in_e * out_e).sqrt())
}

fn apply_wsola_plan(
    track: &[f32],
    src_base: usize,
    src_end: usize,
    plan: &SharedWsolaPlan,
    dst_slice: &mut [f32],
) {
    dst_slice.fill(0.0);
    let dst_len = dst_slice.len();
    for &(src_off, dst_off) in &plan.grains {
        let src_pos = src_base + src_off;
        for (n, &w) in plan.window.iter().enumerate() {
            let at = dst_off + n;
            if at >= dst_len {
                break;
            }
            let idx = src_pos + n;
            if idx < src_end {
                let s = track.get(idx).copied().unwrap_or(0.0);
                if s.is_finite() {
                    dst_slice[at] += s * w;
                }
            }
        }
    }

    for (sample, &norm) in dst_slice.iter_mut().zip(plan.win_sum.iter()) {
        if norm > 1e-6 {
            *sample /= norm;
        }
    }
    let _ = plan.frame;
}

/// Lightweight radix-2 Cooley-Tukey FFT for onset detection.
struct SmallFft {
    bit_rev: Vec<usize>,
    tw_cos: Vec<f64>,
    tw_sin: Vec<f64>,
}

impl SmallFft {
    fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two());
        let bits = size.trailing_zeros();
        let bit_rev = (0..size)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        let half = size / 2;
        let mut tw_cos = Vec::with_capacity(half);
        let mut tw_sin = Vec::with_capacity(half);
        for k in 0..half {
            let angle = TAU * (k as f64) / (size as f64);
            let (s, c) = angle.sin_cos();
            tw_cos.push(c);
            tw_sin.push(-s);
        }
        Self {
            bit_rev,
            tw_cos,
            tw_sin,
        }
    }

    fn fft(&self, re: &mut [f64], im: &mut [f64]) {
        let n = re.len();
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                re.swap(i, rev);
                im.swap(i, rev);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0;
            while start < n {
                for j in 0..half {
                    let wr = self.tw_cos[j * step];
                    let wi = self.tw_sin[j * step];
                    let u_r = re[start + j];
                    let u_i = im[start + j];
                    let v_r = re[start + j + half];
                    let v_i = im[start + j + half];
                    let t_r = wr * v_r - wi * v_i;
                    let t_i = wr * v_i + wi * v_r;
                    re[start + j] = u_r + t_r;
                    im[start + j] = u_i + t_i;
                    re[start + j + half] = u_r - t_r;
                    im[start + j + half] = u_i - t_i;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// Adds a sharp synthetic drum hit (click + fast-decaying body) at `pos`.
    fn add_drum_hit(buf: &mut [f32], pos: usize, amp: f32, freq_hz: f64) {
        for n in 0..800 {
            if pos + n >= buf.len() {
                break;
            }
            let env = (-(n as f64) / 100.0).exp();
            let click = if n == 0 { 0.9 } else { 0.0 };
            let body = 0.7 * env * (TAU * freq_hz * n as f64 / SR as f64).sin();
            buf[pos + n] = (buf[pos + n] + amp * (click + body) as f32).clamp(-1.0, 1.0);
        }
    }

    /// Finds the peak sample index in `buf[start..end]`.
    fn peak_index(buf: &[f32], start: usize, end: usize) -> usize {
        let mut best_i = start;
        let mut best_v = -1.0f32;
        for (offset, &s) in buf[start..end.min(buf.len())].iter().enumerate() {
            let v = s.abs();
            if v > best_v {
                best_v = v;
                best_i = start + offset;
            }
        }
        best_i
    }

    /// Estimates the integer sample lag `d` maximizing cross-correlation `sum a[i] * b[i + d]`.
    fn cross_correlation_lag(a: &[f32], b: &[f32], center: usize, half_win: usize, max_lag: isize) -> isize {
        let start = center.saturating_sub(half_win);
        let end = (center + half_win).min(a.len()).min(b.len());
        let mut best_lag = 0isize;
        let mut best_corr = f64::NEG_INFINITY;
        for lag in -max_lag..=max_lag {
            let mut sum = 0.0f64;
            for (offset, &av) in a[start..end].iter().enumerate() {
                let j = (start + offset) as isize + lag;
                if j >= 0 && (j as usize) < b.len() {
                    sum += av as f64 * b[j as usize] as f64;
                }
            }
            if sum > best_corr {
                best_corr = sum;
                best_lag = lag;
            }
        }
        best_lag
    }

    #[test]
    fn three_mic_drum_group_quantizes_onto_beat_grid() {
        // 120 BPM, 8th-note grid (0.5 beats = 0.25 s = 12,000 samples).
        let len = 48_000;
        let mut close_mic = vec![0.0f32; len];
        let mut oh_left = vec![0.0f32; len];
        let mut oh_right = vec![0.0f32; len];

        // Off-grid hits: +480 (+10ms), -480 (-10ms), +600 (+12.5ms) from 12k, 24k, 36k.
        let hit_positions = [12_480usize, 23_520, 36_600];
        let grid_targets = [12_000usize, 24_000, 36_000];
        let oh_l_delay = 18usize;
        let oh_r_delay = 29usize;

        for &pos in &hit_positions {
            add_drum_hit(&mut close_mic, pos, 0.95, 160.0);
            add_drum_hit(&mut oh_left, pos + oh_l_delay, 0.55, 160.0);
            add_drum_hit(&mut oh_right, pos + oh_r_delay, 0.50, 160.0);
        }

        let tracks: [&[f32]; 3] = [&close_mic, &oh_left, &oh_right];
        let detected = detect_group_transients(&tracks, SR, 0.5);
        assert_eq!(
            detected.len(),
            3,
            "expected 3 shared transients, got {:?}",
            detected
        );

        let quantized = quantize_group_phase_locked(&tracks, SR, 120.0, 0.5, 1.0, 0.5);
        assert_eq!(quantized.len(), 3);
        for (orig, q) in tracks.iter().zip(quantized.iter()) {
            assert_eq!(q.len(), orig.len());
            assert!(q.iter().all(|s| s.is_finite()));
        }

        // Verify each hit on the close mic now lands tightly on the beat grid (within ±16 samples = 0.33 ms).
        for &grid in &grid_targets {
            let found = peak_index(&quantized[0], grid - 1000, grid + 1000);
            assert!(
                found.abs_diff(grid) <= 16,
                "hit did not snap to grid {grid}: found peak at {found}"
            );
        }
    }

    #[test]
    fn inter_mic_phase_offset_is_preserved_within_one_sample() {
        let len = 48_000;
        let mut mic_0 = vec![0.0f32; len];
        let mut mic_1 = vec![0.0f32; len];
        let delay: usize = 24; // 0.5 ms inter-mic delay

        let hit_positions = [12_600usize, 23_400, 36_500];
        let grid_targets = [12_000usize, 24_000, 36_000];

        for &pos in &hit_positions {
            add_drum_hit(&mut mic_0, pos, 0.90, 200.0);
            add_drum_hit(&mut mic_1, pos + delay, 0.70, 200.0);
        }

        let tracks: [&[f32]; 2] = [&mic_0, &mic_1];
        let quantized = quantize_group_phase_locked(&tracks, SR, 120.0, 0.5, 1.0, 0.5);

        // Verify the inter-mic delay at every single quantized hit is preserved within < 1 sample!
        for &grid in &grid_targets {
            let lag = cross_correlation_lag(&quantized[0], &quantized[1], grid + 200, 600, 64);
            assert!(
                (lag - delay as isize).abs() < 1,
                "inter-mic phase drifted at grid {grid}: expected lag {delay}, got {lag}"
            );
        }
    }

    #[test]
    fn strength_zero_is_exact_identity() {
        let len = 24_000;
        let mut mic_0 = vec![0.0f32; len];
        let mut mic_1 = vec![0.0f32; len];
        add_drum_hit(&mut mic_0, 6_300, 0.9, 180.0);
        add_drum_hit(&mut mic_1, 6_320, 0.6, 180.0);

        let tracks: [&[f32]; 2] = [&mic_0, &mic_1];
        let out = quantize_group_phase_locked(&tracks, SR, 120.0, 0.5, 0.0, 0.5);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0], mic_0);
        assert_eq!(out[1], mic_1);
    }

    #[test]
    fn handles_empty_and_silent_groups_gracefully() {
        assert!(detect_group_transients(&[], SR, 0.5).is_empty());
        assert!(quantize_group_phase_locked(&[], SR, 120.0, 0.5, 1.0, 0.5).is_empty());

        let silent = vec![0.0f32; 4096];
        let tracks: [&[f32]; 1] = [&silent];
        assert!(detect_group_transients(&tracks, SR, 0.5).is_empty());
        let out = quantize_group_phase_locked(&tracks, SR, 120.0, 0.5, 1.0, 0.5);
        assert_eq!(out[0], silent);
    }
}
