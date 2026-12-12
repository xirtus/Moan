//! Audacity-class Paulstretch extreme ambient time-stretcher.
//!
//! [`paulstretch`] transforms short sounds into lush, seamless, click-free ambient textures
//! (`1.5x` to `100.0x` stretch) by analyzing long overlapping windows (`>= 4096` samples) with
//! the classic Paulstretch `(1 - x^2)^1.25` window, replacing every frequency bin's phase with
//! a deterministic PRNG uniform phase in `[0, 2π)`, and reconstructing via 50% overlap-add with
//! incoherent-power RMS normalization.
//!
//! Zero external dependencies (pure-Rust radix-2 Cooley-Tukey FFT + `SplitMix64` PRNG).

use std::f64::consts::TAU;

/// Minimum supported Paulstretch factor.
pub const MIN_PAULSTRETCH_FACTOR: f32 = 1.5;
/// Maximum supported Paulstretch factor.
pub const MAX_PAULSTRETCH_FACTOR: f32 = 100.0;
/// Minimum FFT / window size (power of 2).
const MIN_FFT_SIZE: usize = 4096;
/// Maximum FFT / window size (power of 2) to prevent unbounded memory use.
const MAX_FFT_SIZE: usize = 65_536;
/// Safety cap on output sample count (~1 GiB of `f32`).
const MAX_OUTPUT_SAMPLES: usize = 1 << 28;

/// Deterministic `SplitMix64` PRNG for reproducible frequency-domain phase randomization.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Returns a uniform random phase in `[0, TAU)`.
    #[inline]
    fn next_phase(&mut self) -> f64 {
        let u = (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64));
        u * TAU
    }
}

/// Precomputed radix-2 Cooley-Tukey FFT plan.
struct PaulFft {
    bit_rev: Vec<usize>,
    tw_fwd_re: Vec<f64>,
    tw_fwd_im: Vec<f64>,
    tw_inv_re: Vec<f64>,
    tw_inv_im: Vec<f64>,
}

impl PaulFft {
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

/// Extreme ambient time-stretching using the Paulstretch algorithm.
///
/// - `input`: mono input audio buffer.
/// - `sample_rate`: sample rate in Hz.
/// - `stretch_factor`: time-stretch multiplier, clamped to `1.5..=100.0`.
/// - `window_sec`: analysis/synthesis window duration in seconds (rounded to a power-of-2
///   FFT size `>= 4096`).
/// - `seed`: deterministic PRNG seed for frequency-domain phase randomization (identical
///   inputs + seed always produce bit-identical output).
pub fn paulstretch(
    input: &[f32],
    sample_rate: f32,
    stretch_factor: f32,
    window_sec: f32,
    seed: u64,
) -> Vec<f32> {
    if input.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Vec::new();
    }

    let stretch = if stretch_factor.is_finite() {
        stretch_factor.clamp(MIN_PAULSTRETCH_FACTOR, MAX_PAULSTRETCH_FACTOR) as f64
    } else {
        8.0
    };

    let win_sec = if window_sec.is_finite() && window_sec > 0.0 {
        window_sec.clamp(0.05, 2.0) as f64
    } else {
        0.25
    };

    let target_len_f = (input.len() as f64 * stretch).round().max(1.0);
    if !target_len_f.is_finite() || target_len_f > MAX_OUTPUT_SAMPLES as f64 {
        return Vec::new();
    }
    let target_len = target_len_f as usize;

    // Choose power-of-2 FFT size >= 4096.
    let raw_win = (win_sec * sample_rate as f64).round() as usize;
    let fft_size = raw_win
        .max(MIN_FFT_SIZE)
        .next_power_of_two()
        .clamp(MIN_FFT_SIZE, MAX_FFT_SIZE);
    let hop_out = fft_size / 2; // 50% overlap-add

    // Classic Paulstretch window: `(1 - x^2)^1.25` for x in (-1, 1).
    let window: Vec<f64> = (0..fft_size)
        .map(|n| {
            let x = 2.0 * (n as f64 + 0.5) / (fft_size as f64) - 1.0;
            (1.0 - x * x).max(0.0).powf(1.25)
        })
        .collect();
    let mean_w2 = window.iter().map(|&w| w * w).sum::<f64>() / (fft_size as f64);

    let fft = PaulFft::new(fft_size);
    let mut rng = SplitMix64::new(seed);

    let num_hops = target_len.div_ceil(hop_out).saturating_add(1);
    let buf_len = num_hops * hop_out + fft_size;
    let mut out_acc = vec![0.0f64; buf_len];
    let mut power_norm = vec![0.0f64; buf_len];

    let mut re = vec![0.0f64; fft_size];
    let mut im = vec![0.0f64; fft_size];

    let step_in = (hop_out as f64) / stretch;
    let max_start = input.len().saturating_sub(1) as f64;

    for h in 0..num_hops {
        let write_pos = h * hop_out;
        if write_pos >= target_len {
            break;
        }

        let in_pos = (h as f64 * step_in).min(max_start).floor() as usize;

        // 1. Windowed analysis frame (zero-padded past end of input).
        for i in 0..fft_size {
            let raw = input.get(in_pos + i).copied().unwrap_or(0.0);
            let s = if raw.is_finite() { raw as f64 } else { 0.0 };
            re[i] = s * window[i];
            im[i] = 0.0;
        }

        // 2. Forward FFT.
        fft.fft(&mut re, &mut im);

        // 3. Randomize phases while preserving exact bin magnitudes & Hermitian symmetry.
        //    Keep DC purely real and Nyquist purely real.
        im[0] = 0.0;
        let nyq = fft_size / 2;
        let nyq_mag = re[nyq].hypot(im[nyq]);
        let nyq_sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        re[nyq] = nyq_mag * nyq_sign;
        im[nyq] = 0.0;

        for k in 1..nyq {
            let mag = re[k].hypot(im[k]);
            let phase = rng.next_phase();
            let (s, c) = phase.sin_cos();
            let r = mag * c;
            let i_val = mag * s;
            re[k] = r;
            im[k] = i_val;
            re[fft_size - k] = r;
            im[fft_size - k] = -i_val;
        }

        // 4. Inverse FFT.
        fft.ifft(&mut re, &mut im);

        // 5. Synthesis windowing + 50% overlap-add with incoherent power tracking.
        for i in 0..fft_size {
            let w = window[i];
            let at = write_pos + i;
            out_acc[at] += re[i] * w;
            power_norm[at] += w * w;
        }
    }

    // Normalize by incoherent RMS gain `sqrt(power_norm * mean_w2)` with a gentle edge floor
    // so the very first/last samples fade in smoothly without boosting noise.
    let mut output = Vec::with_capacity(target_len);
    for i in 0..target_len {
        let p = power_norm[i];
        let denom = (p.max(0.05) * mean_w2).sqrt();
        let s = if denom > 1e-12 {
            (out_acc[i] / denom) as f32
        } else {
            0.0
        };
        output.push(if s.is_finite() { s } else { 0.0 });
    }

    output
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn chord_signal(frames: usize, sr: f64) -> Vec<f32> {
        (0..frames)
            .map(|i| {
                let t = i as f64 / sr;
                let env = (t * 20.0).min(1.0) * (((frames - 1 - i) as f64 / sr) * 20.0).min(1.0);
                let s = 0.4 * (TAU * 220.0 * t).sin()
                    + 0.3 * (TAU * 330.0 * t).sin()
                    + 0.25 * (TAU * 440.0 * t).sin();
                (s * env) as f32
            })
            .collect()
    }

    #[test]
    fn deterministic_seeding_is_bit_identical() {
        let input = chord_signal(8_000, SR as f64);
        let a = paulstretch(&input, SR, 4.0, 0.25, 0xDEAD_BEEF);
        let b = paulstretch(&input, SR, 4.0, 0.25, 0xDEAD_BEEF);
        let c = paulstretch(&input, SR, 4.0, 0.25, 0xCAFE_BABE);

        assert_eq!(a.len(), b.len());
        assert_eq!(a, b, "same seed must produce bit-identical output");
        assert_ne!(a, c, "different seeds should randomize phases differently");
    }

    #[test]
    fn stretch_factor_8_produces_accurate_length_and_bounded_ambient_sustain() {
        let frames = 12_000; // 0.25 s at 48 kHz
        let input = chord_signal(frames, SR as f64);

        let out = paulstretch(&input, SR, 8.0, 0.25, 42);
        let expected = frames * 8;
        let rel_err = (out.len() as f64 - expected as f64).abs() / expected as f64;
        assert!(
            rel_err <= 0.05,
            "expected length ~{expected} (±5%), got {}",
            out.len()
        );

        assert!(
            out.iter().all(|s| s.is_finite()),
            "output must contain no NaN or infinity"
        );

        let peak = out.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
        assert!(
            peak > 0.1 && peak <= 3.0,
            "unexpected ambient peak amplitude: {peak}"
        );

        // Verify smooth ambient sustain without clicks: interior max sample-to-sample step
        // for a low/mid chord (220/330/440 Hz at 48 kHz) should stay small (no jump clicks).
        let interior = &out[4096..(out.len() - 4096)];
        let max_step = interior
            .windows(2)
            .fold(0.0f32, |acc, w| acc.max((w[1] - w[0]).abs()));
        assert!(
            max_step < 0.25,
            "detected click/discontinuity in ambient sustain: max_step={max_step}"
        );

        // Verify sustained energy across the middle of the stretched clip.
        let rms = (interior.iter().map(|&s| (s as f64).powi(2)).sum::<f64>()
            / interior.len() as f64)
            .sqrt();
        assert!(rms > 0.08, "ambient sustain RMS too quiet: {rms}");
    }

    #[test]
    fn handles_extreme_factors_and_edge_cases() {
        assert!(paulstretch(&[], SR, 8.0, 0.25, 1).is_empty());
        assert!(paulstretch(&[0.5; 64], 0.0, 8.0, 0.25, 1).is_empty());

        // Short input + extreme 100x clamp check.
        let short = chord_signal(2_048, SR as f64);
        let stretched = paulstretch(&short, SR, 100.0, 0.1, 7);
        assert_eq!(stretched.len(), 2_048 * 100);
        assert!(stretched.iter().all(|s| s.is_finite()));
    }
}
