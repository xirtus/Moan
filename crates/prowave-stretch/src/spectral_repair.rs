//! Audacity / RX-class Spectral Repair Toolkit.
//!
//! Provides two zero-external-dependency spectral restoration processors:
//! 1. [`spectral_attenuate_box`] — localized STFT time-frequency box attenuation (e.g. removing
//!    a phone ring, chair squeak, or mic bump while leaving surrounding audio untouched).
//! 2. [`remove_hum_harmonics`] — zero-phase (`filtfilt`) cascaded RBJ biquad notch bank for
//!    cleanly stripping 50/60 Hz mains hum and its harmonic series without phase distortion.

use std::f64::consts::{PI, TAU};

/// STFT FFT size for spectral box repair (2048 samples ≈ 42.7 ms at 48 kHz).
const FFT_SIZE: usize = 2048;
/// STFT hop size (75% overlap for exact Hann COLA).
const HOP_SIZE: usize = 512;
/// Half-spectrum bin count.
const HALF_BINS: usize = FFT_SIZE / 2 + 1;

/// Attenuates a localized time-frequency rectangle in mono `input` using a 75%-overlap STFT
/// with smooth cosine feathering along both time and frequency boundaries.
///
/// - `start_sec`, `end_sec`: time bounds of the repair box in seconds.
/// - `low_hz`, `high_hz`: frequency bounds of the repair box in Hz.
/// - `attenuation_db`: attenuation amount in dB (`0.0` is identity; both positive `24.0` and
///   negative `-24.0` attenuate by 24 dB).
pub fn spectral_attenuate_box(
    input: &[f32],
    sample_rate: f32,
    start_sec: f32,
    end_sec: f32,
    low_hz: f32,
    high_hz: f32,
    attenuation_db: f32,
) -> Vec<f32> {
    if input.is_empty()
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || !start_sec.is_finite()
        || !end_sec.is_finite()
        || !low_hz.is_finite()
        || !high_hz.is_finite()
        || !attenuation_db.is_finite()
    {
        return input.to_vec();
    }

    let atten = attenuation_db.abs().min(120.0) as f64;
    if atten <= 1e-6 {
        return input.to_vec();
    }

    let sr = sample_rate as f64;
    let total_sec = input.len() as f64 / sr;
    let t0 = (start_sec as f64).clamp(0.0, total_sec);
    let t1 = (end_sec as f64).clamp(0.0, total_sec);
    let f0 = (low_hz as f64).clamp(0.0, sr * 0.5);
    let f1 = (high_hz as f64).clamp(0.0, sr * 0.5);

    if t1 <= t0 || f1 <= f0 {
        return input.to_vec();
    }

    let bin_hz = sr / FFT_SIZE as f64;

    // Precompute frequency mask weights `wf[k]` in `[0.0, 1.0]` with smooth cosine edges.
    let freq_feather = (2.0 * bin_hz).min((f1 - f0) * 0.25);
    let mut freq_weight = vec![0.0f64; HALF_BINS];
    for (k, slot) in freq_weight.iter_mut().enumerate() {
        let freq = k as f64 * bin_hz;
        *slot = smooth_box_weight(freq, f0, f1, freq_feather);
    }

    // Time feathering width (up to 10 ms, capped at 25% of box duration).
    let time_feather = 0.010_f64.min((t1 - t0) * 0.25);

    // Shifted Hann window: strictly positive everywhere, exact COLA sum = 2.0 at 75% overlap.
    let hann: Vec<f64> = (0..FFT_SIZE)
        .map(|n| 0.5 * (1.0 - (TAU * (n as f64 + 0.5) / FFT_SIZE as f64).cos()))
        .collect();
    let sqrt_hann: Vec<f64> = hann.iter().map(|&w| w.sqrt()).collect();

    let fft = RepairFft::new(FFT_SIZE);

    let len = input.len();
    let num_frames = len.div_ceil(HOP_SIZE) + 1;
    let pad_len = num_frames * HOP_SIZE + FFT_SIZE;
    let mut out_acc = vec![0.0f64; pad_len];
    let mut win_norm = vec![0.0f64; pad_len];

    let mut re = vec![0.0f64; FFT_SIZE];
    let mut im = vec![0.0f64; FFT_SIZE];

    for frame in 0..num_frames {
        let pos = frame * HOP_SIZE;
        if pos >= len {
            break;
        }
        let center_sec = (pos as f64 + (FFT_SIZE as f64 * 0.5)) / sr;
        let wt = smooth_box_weight(center_sec, t0, t1, time_feather);

        if wt <= 1e-9 {
            // Outside the time box: exact time-domain COLA pass-through (zero modification).
            for (i, &w) in hann.iter().enumerate() {
                let idx = pos + i;
                let s = input.get(idx).copied().unwrap_or(0.0);
                let val = if s.is_finite() { s as f64 } else { 0.0 };
                out_acc[idx] += val * w;
                win_norm[idx] += w;
            }
            continue;
        }

        // Inside/overlapping the time box: STFT -> apply spectral box gain -> IFFT.
        for i in 0..FFT_SIZE {
            let s = input.get(pos + i).copied().unwrap_or(0.0);
            let val = if s.is_finite() { s as f64 } else { 0.0 };
            re[i] = val * sqrt_hann[i];
            im[i] = 0.0;
        }

        fft.fft(&mut re, &mut im);

        let nyq = FFT_SIZE / 2;
        for (k, &wf) in freq_weight.iter().enumerate() {
            let w_box = wt * wf;
            if w_box > 1e-9 {
                let gain = 10.0_f64.powf((-atten * w_box) / 20.0);
                re[k] *= gain;
                im[k] *= gain;
                if k > 0 && k < nyq {
                    re[FFT_SIZE - k] *= gain;
                    im[FFT_SIZE - k] *= gain;
                }
            }
        }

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
            input[i]
        };
        output.push(if s.is_finite() { s } else { 0.0 });
    }
    output
}

/// Smooth `[0.0, 1.0]` box weight with cosine transitions of width `feather` around `[lo, hi]`.
#[inline]
fn smooth_box_weight(x: f64, lo: f64, hi: f64, feather: f64) -> f64 {
    if feather <= 1e-12 {
        return if x >= lo && x <= hi { 1.0 } else { 0.0 };
    }
    if x <= lo - feather || x >= hi + feather {
        0.0
    } else if x >= lo + feather && x <= hi - feather {
        1.0
    } else if x < lo + feather {
        let u = (x - (lo - feather)) / (2.0 * feather);
        0.5 * (1.0 - (PI * u).cos())
    } else {
        let u = ((hi + feather) - x) / (2.0 * feather);
        0.5 * (1.0 - (PI * u).cos())
    }
}

/// Removes mains hum (`mains_hz`, e.g. `50.0` or `60.0` Hz) and its harmonic series
/// (`1..=harmonics`) using a zero-phase (`filtfilt`) cascaded RBJ biquad notch bank.
///
/// - `mains_hz`: fundamental mains frequency in Hz (e.g. `50.0` or `60.0`).
/// - `harmonics`: number of harmonics to notch (`1..=harmonics`, capped at Nyquist).
/// - `q`: notch filter Q factor (clamped to `1.0..=100.0`; higher Q = narrower surgical notch).
pub fn remove_hum_harmonics(
    input: &[f32],
    sample_rate: f32,
    mains_hz: f32,
    harmonics: usize,
    q: f32,
) -> Vec<f32> {
    if input.is_empty()
        || harmonics == 0
        || !sample_rate.is_finite()
        || sample_rate <= 0.0
        || !mains_hz.is_finite()
        || mains_hz <= 0.0
    {
        return input.to_vec();
    }

    let sr = sample_rate as f64;
    let q_val = if q.is_finite() {
        (q as f64).clamp(1.0, 100.0)
    } else {
        30.0
    };

    // Reflection-pad both ends to suppress startup/tail filter transients.
    let pad = 256usize.min(input.len().saturating_sub(1));
    let mut work = Vec::with_capacity(input.len() + 2 * pad);
    for i in (1..=pad).rev() {
        let s = input[i];
        work.push(if s.is_finite() { s as f64 } else { 0.0 });
    }
    for &s in input {
        work.push(if s.is_finite() { s as f64 } else { 0.0 });
    }
    let last = input.len() - 1;
    for i in 1..=pad {
        let s = input[last - i];
        work.push(if s.is_finite() { s as f64 } else { 0.0 });
    }

    for h in 1..=harmonics {
        let freq = mains_hz as f64 * (h as f64);
        if freq >= sr * 0.49 {
            break;
        }
        let notch = BiquadNotch::new(freq, sr, q_val);
        // Forward pass.
        notch.process_in_place(&mut work);
        // Backward pass for exact zero-phase response.
        work.reverse();
        notch.process_in_place(&mut work);
        work.reverse();
    }

    work[pad..pad + input.len()]
        .iter()
        .map(|&s| {
            let v = s as f32;
            if v.is_finite() { v } else { 0.0 }
        })
        .collect()
}

/// RBJ biquad notch filter processed in Direct Form II Transposed (`f64` precision).
struct BiquadNotch {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadNotch {
    fn new(freq_hz: f64, sample_rate: f64, q: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn process_in_place(&self, buf: &mut [f64]) {
        let mut z1 = 0.0f64;
        let mut z2 = 0.0f64;
        for sample in buf.iter_mut() {
            let x = *sample;
            let y = self.b0 * x + z1;
            z1 = self.b1 * x - self.a1 * y + z2;
            z2 = self.b2 * x - self.a2 * y;
            *sample = y;
        }
    }
}

/// Precomputed radix-2 Cooley-Tukey FFT plan for `FFT_SIZE`.
struct RepairFft {
    bit_rev: Vec<usize>,
    tw_fwd_re: Vec<f64>,
    tw_fwd_im: Vec<f64>,
    tw_inv_re: Vec<f64>,
    tw_inv_im: Vec<f64>,
}

impl RepairFft {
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

    fn goertzel_rms(samples: &[f32], hz: f64, sr: f64) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }
        let coeff = 2.0 * (TAU * hz / sr).cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &x in samples {
            let s0 = x as f64 + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
        power.sqrt() / samples.len() as f64
    }

    fn slice_rms(samples: &[f32]) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }
        (samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn spectral_attenuate_box_removes_localized_tone_and_preserves_surroundings() {
        // 0.8 s clip: continuous 440 Hz vocal tone + unwanted 2.5 kHz burst inside [0.2s..0.4s].
        let frames = (0.8 * SR) as usize;
        let box_start = (0.2 * SR) as usize;
        let box_end = (0.4 * SR) as usize;

        let mut input = vec![0.0f32; frames];
        for (i, slot) in input.iter_mut().enumerate() {
            let t = i as f64 / SR as f64;
            let vocal = 0.4 * (TAU * 440.0 * t).sin();
            let ring = if i >= box_start && i < box_end {
                0.5 * (TAU * 2500.0 * t).sin()
            } else {
                0.0
            };
            *slot = (vocal + ring) as f32;
        }

        let repaired = spectral_attenuate_box(&input, SR, 0.2, 0.4, 2200.0, 2800.0, 30.0);
        assert_eq!(repaired.len(), input.len());
        assert!(repaired.iter().all(|s| s.is_finite()));

        // Check interior of the box [0.24s..0.36s]: 2.5 kHz should be attenuated by > 18 dB.
        let inner_lo = (0.24 * SR) as usize;
        let inner_hi = (0.36 * SR) as usize;
        let before_2k5 = goertzel_rms(&input[inner_lo..inner_hi], 2500.0, SR as f64);
        let after_2k5 = goertzel_rms(&repaired[inner_lo..inner_hi], 2500.0, SR as f64);
        let atten_db = 20.0 * (before_2k5 / after_2k5.max(1e-12)).log10();
        assert!(
            atten_db > 18.0,
            "expected > 18 dB attenuation of 2.5 kHz tone, got {atten_db:.2} dB"
        );

        // Check 440 Hz inside the box is untouched (< 0.1 dB diff).
        let before_440 = goertzel_rms(&input[inner_lo..inner_hi], 440.0, SR as f64);
        let after_440 = goertzel_rms(&repaired[inner_lo..inner_hi], 440.0, SR as f64);
        let diff_440_db = (20.0 * (after_440 / before_440.max(1e-12)).log10()).abs();
        assert!(
            diff_440_db < 0.1,
            "440 Hz inside time window altered by {diff_440_db:.4} dB"
        );

        // Check audio outside the box [0.0..0.15s] and [0.45..0.8s] is untouched (< 0.1 dB diff).
        for &(lo, hi) in &[
            (0usize, (0.15 * SR) as usize),
            ((0.45 * SR) as usize, frames),
        ] {
            let rms_in = slice_rms(&input[lo..hi]);
            let rms_out = slice_rms(&repaired[lo..hi]);
            let diff_db = (20.0 * (rms_out / rms_in.max(1e-12)).log10()).abs();
            assert!(
                diff_db < 0.1,
                "outside box [{lo}..{hi}] RMS shifted by {diff_db:.4} dB"
            );
            let max_sample_err = input[lo..hi]
                .iter()
                .zip(&repaired[lo..hi])
                .fold(0.0f32, |acc, (&a, &b)| acc.max((a - b).abs()));
            assert!(
                max_sample_err < 1e-4,
                "outside box [{lo}..{hi}] max sample diff {max_sample_err}"
            );
        }
    }

    #[test]
    fn remove_hum_harmonics_strips_60_120_180_hz_and_keeps_440_hz_vocal() {
        let frames = 48_000; // 1.0 s
        let input: Vec<f32> = (0..frames)
            .map(|i| {
                let t = i as f64 / SR as f64;
                let vocal = 0.5 * (TAU * 440.0 * t).sin();
                let hum = 0.25 * (TAU * 60.0 * t).sin()
                    + 0.18 * (TAU * 120.0 * t).sin()
                    + 0.12 * (TAU * 180.0 * t).sin();
                (vocal + hum) as f32
            })
            .collect();

        let cleaned = remove_hum_harmonics(&input, SR, 60.0, 3, 20.0);
        assert_eq!(cleaned.len(), input.len());
        assert!(cleaned.iter().all(|s| s.is_finite()));

        // Measure interior [0.15s..0.85s] to avoid any edge windowing effects.
        let lo = (0.15 * SR) as usize;
        let hi = (0.85 * SR) as usize;

        for &hum_hz in &[60.0, 120.0, 180.0] {
            let before = goertzel_rms(&input[lo..hi], hum_hz, SR as f64);
            let after = goertzel_rms(&cleaned[lo..hi], hum_hz, SR as f64);
            let reduction_db = 20.0 * (before / after.max(1e-12)).log10();
            assert!(
                reduction_db > 20.0,
                "{hum_hz} Hz hum only reduced by {reduction_db:.2} dB (expected > 20 dB)"
            );
        }

        // Verify 440 Hz vocal tone is preserved intact (< 0.1 dB change).
        let vocal_before = goertzel_rms(&input[lo..hi], 440.0, SR as f64);
        let vocal_after = goertzel_rms(&cleaned[lo..hi], 440.0, SR as f64);
        let vocal_diff_db = (20.0 * (vocal_after / vocal_before.max(1e-12)).log10()).abs();
        assert!(
            vocal_diff_db < 0.1,
            "440 Hz vocal tone changed by {vocal_diff_db:.4} dB"
        );
    }

    #[test]
    fn handles_empty_and_zero_attenuation_gracefully() {
        assert!(spectral_attenuate_box(&[], SR, 0.1, 0.2, 500.0, 1000.0, 24.0).is_empty());
        assert!(remove_hum_harmonics(&[], SR, 60.0, 3, 20.0).is_empty());

        let sig = vec![0.25f32; 2048];
        assert_eq!(
            spectral_attenuate_box(&sig, SR, 0.0, 0.02, 500.0, 1000.0, 0.0),
            sig
        );
        assert_eq!(remove_hum_harmonics(&sig, SR, 60.0, 0, 20.0), sig);
    }
}
