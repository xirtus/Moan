// SPDX-License-Identifier: GPL-3.0-or-later
//! Native one-shot resampler standing in for r8brain's `CDSPResampler::oneshot`
//! (r8brain-free-src, Copyright Aleksey Vaneev, MIT), as used by Surge XT's convolution
//! effect to bring an impulse response to the engine rate. This is a Kaiser-windowed sinc
//! interpolator with zero latency (output sample 0 aligned with input sample 0); it is not
//! bit-identical to r8brain (which uses a 2% transition band and ~200 dB stop band).
// TODO(dedupe): move to core::bb

use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Zero crossings on each side of the kernel at unity ratio.
const HALF_ZC: f64 = 32.0;
const KAISER_BETA: f64 = 10.0;

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let hx = 0.5 * x;
    for k in 1..64 {
        term *= (hx / k as f64) * (hx / k as f64);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Output length `ceil(len * out_rate / in_rate)` (r8brain's `getMaxOutLen` for one shot).
pub fn out_len(len: usize, in_rate: f64, out_rate: f64) -> usize {
    (len as f64 * out_rate / in_rate).ceil() as usize
}

/// Resample `input` from `in_rate` to `out_rate`.
pub fn resample_oneshot(input: &[f32], in_rate: f64, out_rate: f64) -> Vec<f32> {
    let n_out = out_len(input.len(), in_rate, out_rate);
    let mut out = vec![0.0f32; n_out];
    if input.is_empty() || !(in_rate > 0.0) || !(out_rate > 0.0) {
        return out;
    }
    if in_rate == out_rate {
        out[..input.len()].copy_from_slice(input);
        return out;
    }
    let ratio = out_rate / in_rate;
    // cutoff relative to the input Nyquist, with a 2% transition band below the lower Nyquist
    let fc = ratio.min(1.0) * 0.98;
    let half_width = HALF_ZC / fc; // in input samples
    let i0b = bessel_i0(KAISER_BETA);
    let step = 1.0 / ratio;
    for (j, o) in out.iter_mut().enumerate() {
        let t = j as f64 * step;
        let lo = ((t - half_width).ceil() as i64).max(0);
        let hi = ((t + half_width).floor() as i64).min(input.len() as i64 - 1);
        let mut acc = 0.0f64;
        let mut k = lo;
        while k <= hi {
            let d = k as f64 - t;
            let x = d * fc;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let px = core::f64::consts::PI * x;
                px.sin() / px
            };
            let r = d / half_width;
            let w = if r.abs() >= 1.0 {
                0.0
            } else {
                bessel_i0(KAISER_BETA * (1.0 - r * r).sqrt()) / i0b
            };
            acc += input[k as usize] as f64 * fc * sinc * w;
            k += 1;
        }
        *o = acc as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_sine_keeps_frequency_and_level() {
        let fin = 44100.0;
        let fout = 48000.0;
        let f = 1000.0;
        let x: Vec<f32> = (0..4410)
            .map(|i| (2.0 * core::f64::consts::PI * f * i as f64 / fin).sin() as f32)
            .collect();
        let y = resample_oneshot(&x, fin, fout);
        assert_eq!(y.len(), 4800);
        let mut maxe = 0.0f64;
        for j in 200..4600 {
            let r = (2.0 * core::f64::consts::PI * f * j as f64 / fout).sin();
            maxe = maxe.max((r - y[j] as f64).abs());
        }
        assert!(maxe < 1e-3, "err {}", maxe);
    }
}
