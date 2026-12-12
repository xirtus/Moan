// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared measurement helpers for the filter tests.
#![allow(dead_code)]

use symp_riptide_filters::{BasicTuningProvider, FilterType, FilterUnit};

pub const BLOCK: usize = 32;

/// Cutoff in semitones relative to A440 for `hz`.
pub fn semis(hz: f32) -> f32 {
    12.0 * (hz / 440.0).log2()
}

pub fn unit(ty: FilterType, sub: i32, sr: f32) -> FilterUnit {
    let mut u = FilterUnit::new_extended(sr, BLOCK as i32);
    u.set_type(ty, sub);
    u
}

/// Run `n_blocks` of input from `gen(sample_index)` and return the output.
#[allow(clippy::too_many_arguments)]
pub fn run(
    ty: FilterType,
    sub: i32,
    sr: f32,
    cutoff_hz: f32,
    reso: f32,
    extra: f32,
    n: usize,
    gen: impl Fn(usize) -> f32,
) -> Vec<f32> {
    let p = BasicTuningProvider;
    let mut u = unit(ty, sub, sr);
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        u.begin_block(&p, semis(cutoff_hz), reso, false, extra, 0.0, 0.0);
        for _ in 0..BLOCK {
            let x = gen(i);
            out.push(u.process(0, x));
            i += 1;
        }
        u.end_block();
    }
    out.truncate(n);
    out
}

/// Steady-state sine gain (dB) of the filter at `f` Hz, input amplitude `amp`.
pub fn gain_db(
    ty: FilterType,
    sub: i32,
    sr: f32,
    cutoff_hz: f32,
    reso: f32,
    f: f32,
    amp: f32,
) -> f32 {
    let n = (sr as usize) / 2;
    let w = 2.0 * core::f64::consts::PI * f as f64 / sr as f64;
    let y = run(ty, sub, sr, cutoff_hz, reso, 0.0, n, |i| {
        (amp as f64 * (w * i as f64).sin()) as f32
    });
    // correlate with sin/cos over the second half (fundamental only)
    let (mut s, mut c) = (0.0f64, 0.0f64);
    let start = n / 2;
    let len = n - start;
    for (k, v) in y[start..].iter().enumerate() {
        let ph = w * (start + k) as f64;
        s += *v as f64 * ph.sin();
        c += *v as f64 * ph.cos();
    }
    let mag = 2.0 * (s * s + c * c).sqrt() / len as f64;
    (20.0 * (mag / amp as f64 + 1e-12).log10()) as f32
}
