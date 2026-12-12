//! Spectral De-Reverb Late-Tail Suppressor.
//!
//! [`suppress_reverb_tail`] uses a 2048-point 75%-overlap shifted-Hann STFT with a delayed
//! exponential late-reverberation power tracker (`alpha = exp(-hop / tau)`) and decision-directed
//! Ephraim-Malah / Wiener gain suppression (`-24 dB` floor). Direct dry transients pass through
//! untouched while diffuse late room tails are smoothly tightened.
//!
//! Zero external dependencies (pure-Rust radix-2 Cooley-Tukey FFT).

use std::f64::consts::TAU;

/// STFT FFT size (2048 samples ≈ 42.7 ms at 48 kHz).
const FFT_SIZE: usize = 2048;
/// STFT hop size (75% overlap for exact Hann COLA).
const HOP_SIZE: usize = 512;
/// Half-spectrum bin count.
const HALF_BINS: usize = FFT_SIZE / 2 + 1;
/// Frame delay before energy enters the late-reverb estimator (2 hops ≈ 21 ms at 48 kHz),
/// ensuring direct dry transients are never self-suppressed.
const LATE_DELAY_FRAMES: usize = 2;
/// Gain floor (`-24 dB` ≈ `0.0630957`).
const GAIN_FLOOR: f64 = 0.063_095_734;
/// Decision-directed smoothing factor (Ephraim & Malah 1984).
const DD_BETA: f64 = 0.85;

/// Suppresses late reverberation tails in mono `input` while preserving dry direct transients.
///
/// - `input`: mono audio buffer.
/// - `sample_rate`: sample rate in Hz.
/// - `amount`: suppression strength in `0.0..=1.0` (`0.0` is identity, `1.0` applies full
///   Wiener / Ephraim-Malah suppression down to the `-24 dB` floor).
/// - `decay_ms`: estimated room decay time constant in milliseconds (clamped to `20.0..=4000.0`).
pub fn suppress_reverb_tail(
    input: &[f32],
    sample_rate: f32,
    amount: f32,
    decay_ms: f32,
) -> Vec<f32> {
    if input.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return input
            .iter()
            .map(|&s| if s.is_finite() { s } else { 0.0 })
            .collect();
    }

    let amt = if amount.is_finite() {
        amount.clamp(0.0, 1.0) as f64
    } else {
        0.0
    };
    if amt <= 1e-6 {
        return input
            .iter()
            .map(|&s| if s.is_finite() { s } else { 0.0 })
            .collect();
    }

    let tau_sec = if decay_ms.is_finite() {
        (decay_ms as f64 / 1000.0).clamp(0.02, 4.0)
    } else {
        0.25
    };
    let sr = sample_rate as f64;
    let hop_sec = HOP_SIZE as f64 / sr;
    let alpha = (-hop_sec / tau_sec).exp();

    // Shifted Hann window: strictly positive everywhere, exact COLA sum = 2.0 at 75% overlap.
    let hann: Vec<f64> = (0..FFT_SIZE)
        .map(|n| 0.5 * (1.0 - (TAU * (n as f64 + 0.5) / FFT_SIZE as f64).cos()))
        .collect();
    let sqrt_hann: Vec<f64> = hann.iter().map(|&w| w.sqrt()).collect();

    let fft = DereverbFft::new(FFT_SIZE);

    let len = input.len();
    let num_frames = len.div_ceil(HOP_SIZE) + 1;
    let pad_len = num_frames * HOP_SIZE + FFT_SIZE;
    let mut out_acc = vec![0.0f64; pad_len];
    let mut win_norm = vec![0.0f64; pad_len];

    let mut re = vec![0.0f64; FFT_SIZE];
    let mut im = vec![0.0f64; FFT_SIZE];

    // Per-bin state for delayed late-reverb estimation and decision-directed SNR.
    let mut power_delay_ring = vec![vec![0.0f64; HALF_BINS]; LATE_DELAY_FRAMES];
    let mut ring_idx = 0usize;
    let mut late_power = vec![0.0f64; HALF_BINS];
    let mut prev_clean_power = vec![0.0f64; HALF_BINS];
    let mut prev_gain = vec![1.0f64; HALF_BINS];

    for frame in 0..num_frames {
        let pos = frame * HOP_SIZE;
        if pos >= len {
            break;
        }

        // 1. Windowed analysis frame.
        for i in 0..FFT_SIZE {
            let raw = input.get(pos + i).copied().unwrap_or(0.0);
            let s = if raw.is_finite() { raw as f64 } else { 0.0 };
            re[i] = s * sqrt_hann[i];
            im[i] = 0.0;
        }

        // 2. Forward FFT.
        fft.fft(&mut re, &mut im);

        // 3. Delayed exponential late-reverb power tracking + Ephraim-Malah / Wiener gain.
        let delayed = &mut power_delay_ring[ring_idx];
        let nyq = FFT_SIZE / 2;

        for k in 0..HALF_BINS {
            let cur_power = re[k] * re[k] + im[k] * im[k];

            // Update late-reverb power from the delayed frame (LATE_DELAY_FRAMES hops ago)
            // using recursive exponential decay `alpha = exp(-hop / tau)`.
            let delayed_p = delayed[k];
            let decayed = alpha * late_power[k];
            late_power[k] = decayed.max(delayed_p);

            // Store current frame power into the delay ring for future frames.
            delayed[k] = cur_power;

            // Posterior SNR and Ephraim-Malah decision-directed a priori SNR.
            let rev_p = late_power[k] + 1e-18;
            let post_snr = cur_power / rev_p;
            let prior_snr = DD_BETA * (prev_clean_power[k] / rev_p)
                + (1.0 - DD_BETA) * (post_snr - 1.0).max(0.0);

            // Smooth Wiener / MMSE gain with -24 dB floor and user wet amount.
            let wiener = (prior_snr / (1.0 + prior_snr)).clamp(GAIN_FLOOR, 1.0);
            let target_gain = (1.0 - amt) + amt * wiener;
            // Light temporal gain smoothing (fast attack for transients, smooth release).
            let gain = if target_gain > prev_gain[k] {
                0.75 * target_gain + 0.25 * prev_gain[k]
            } else {
                0.55 * target_gain + 0.45 * prev_gain[k]
            };

            prev_gain[k] = gain;
            prev_clean_power[k] = gain * gain * cur_power;

            re[k] *= gain;
            im[k] *= gain;
            if k > 0 && k < nyq {
                re[FFT_SIZE - k] *= gain;
                im[FFT_SIZE - k] *= gain;
            }
        }

        ring_idx = (ring_idx + 1) % LATE_DELAY_FRAMES;

        // 4. Inverse FFT & 75% overlap-add.
        fft.ifft(&mut re, &mut im);
        for i in 0..FFT_SIZE {
            let idx = pos + i;
            out_acc[idx] += re[i] * sqrt_hann[i];
            win_norm[idx] += hann[i];
        }
    }

    let mut output = Vec::with_capacity(len);
    for i in 0..len {
        let norm = win_norm[i];
        let s = if norm > 1e-12 {
            (out_acc[i] / norm) as f32
        } else {
            0.0
        };
        output.push(if s.is_finite() { s } else { 0.0 });
    }
    output
}

/// Precomputed radix-2 Cooley-Tukey FFT plan for `FFT_SIZE`.
struct DereverbFft {
    bit_rev: Vec<usize>,
    tw_fwd_re: Vec<f64>,
    tw_fwd_im: Vec<f64>,
    tw_inv_re: Vec<f64>,
    tw_inv_im: Vec<f64>,
}

impl DereverbFft {
    fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two());
        let bits = size.trailing_zeros();
        let bit_rev = (0..size)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        let half = size / 2;
        let mut tw_fwd_re = Vec::with_capacity(half);
        let mut tw_fwd_im = Vec::with_capacity(half);
        let mut tw_inv_re = Vec::with_capacity(half);
        let mut tw_inv_im = Vec::with_capacity(half);
        for k in 0..half {
            let angle = TAU * (k as f64) / (size as f64);
            let (s, c) = angle.sin_cos();
            tw_fwd_re.push(c);
            tw_fwd_im.push(-s);
            tw_inv_re.push(c);
            tw_inv_im.push(s);
        }
        Self {
            bit_rev,
            tw_fwd_re,
            tw_fwd_im,
            tw_inv_re,
            tw_inv_im,
        }
    }

    fn fft(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, false);
    }

    fn ifft(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, true);
        let inv_n = 1.0 / (re.len() as f64);
        for (r, i) in re.iter_mut().zip(im.iter_mut()) {
            *r *= inv_n;
            *i *= inv_n;
        }
    }

    fn transform(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = re.len();
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                re.swap(i, rev);
                im.swap(i, rev);
            }
        }
        let (tw_re, tw_im) = if inverse {
            (&self.tw_inv_re, &self.tw_inv_im)
        } else {
            (&self.tw_fwd_re, &self.tw_fwd_im)
        };
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0;
            while start < n {
                for j in 0..half {
                    let wr = tw_re[j * step];
                    let wi = tw_im[j * step];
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

    fn slice_rms(samples: &[f32]) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }
        (samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn suppresses_exponential_room_tail_while_preserving_direct_impulse() {
        let frames = 48_000; // 1.0 s
        let mut input = vec![0.0f32; frames];

        // Dry direct impulse at t = 0.1 s (sample 4800), plus deterministic noisy exponential
        // room tail (tau = 200 ms).
        let imp_pos = 4_800;
        input[imp_pos] = 0.95;

        let mut rng_state: u64 = 0x1234_5678_9ABC_DEF0;
        for (offset, slot) in input[(imp_pos + 32)..].iter_mut().enumerate() {
            rng_state = rng_state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = ((rng_state >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
            let t_sec = offset as f64 / SR as f64;
            let env = 0.22 * (-t_sec / 0.20).exp();
            *slot = (noise * env) as f32;
        }

        let out = suppress_reverb_tail(&input, SR, 0.95, 250.0);
        assert_eq!(out.len(), input.len());
        assert!(out.iter().all(|s| s.is_finite()));

        // Direct impulse peak must be preserved within ±1.5 dB.
        let peak_in = input[imp_pos - 8..imp_pos + 8]
            .iter()
            .fold(0.0f64, |acc, &s| acc.max((s as f64).abs()));
        let peak_out = out[imp_pos - 8..imp_pos + 8]
            .iter()
            .fold(0.0f64, |acc, &s| acc.max((s as f64).abs()));
        let peak_diff_db = (20.0 * (peak_out / peak_in.max(1e-12)).log10()).abs();
        assert!(
            peak_diff_db <= 1.5,
            "direct impulse peak altered by {peak_diff_db:.2} dB (in={peak_in:.3}, out={peak_out:.3})"
        );

        // Late room tail [0.20s..0.60s] energy must be reduced by > 8 dB.
        let tail_lo = (0.20 * SR) as usize;
        let tail_hi = (0.60 * SR) as usize;
        let tail_in = slice_rms(&input[tail_lo..tail_hi]);
        let tail_out = slice_rms(&out[tail_lo..tail_hi]);
        let reduction_db = 20.0 * (tail_in / tail_out.max(1e-12)).log10();
        assert!(
            reduction_db > 8.0,
            "expected > 8 dB late-tail reduction, got {reduction_db:.2} dB"
        );
    }

    #[test]
    fn amount_zero_is_identity() {
        let input: Vec<f32> = (0..8192)
            .map(|i| (0.5 * (TAU * 440.0 * i as f64 / SR as f64).sin()) as f32)
            .collect();
        let out = suppress_reverb_tail(&input, SR, 0.0, 200.0);
        assert_eq!(out, input);
    }

    #[test]
    fn empty_and_silent_buffers_stay_finite() {
        assert!(suppress_reverb_tail(&[], SR, 0.8, 200.0).is_empty());
        let silent = vec![0.0f32; 4096];
        let out = suppress_reverb_tail(&silent, SR, 0.9, 200.0);
        assert_eq!(out.len(), silent.len());
        assert!(out.iter().all(|&s| s.is_finite() && s == 0.0));
    }
}
