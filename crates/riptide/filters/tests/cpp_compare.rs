// SPDX-License-Identifier: GPL-3.0-or-later
//! Compares every filter unit and waveshaper against the C++ reference dumps produced by
//! /private/tmp/claude-501/riptide-ref/filters/ref_units.cpp and ref_ws*.cpp. Ignored by
//! default (needs the dumps); run with `--ignored --nocapture`.
//!
//! The default dumps (`*_exact.bin`) are built with `-DEXACT_APPROX`, which swaps SSE's
//! `rcp_ps` / `rsqrt_ps` estimates for exact division / square root as this port does; set
//! `RIPTIDE_REF_BIN=cpp.bin` / `RIPTIDE_WS_BIN=ws.bin` to compare with the estimate builds.
mod common;
use symp_riptide_filters::{BasicTuningProvider, FilterType, FilterUnit};

const DIR: &str = "/private/tmp/claude-501/riptide-ref/filters";
const BS: usize = 32;
const N: usize = 4096;
const SR: f32 = 48000.0;

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as i32 - (1 << 23)) as f32 * (1.0f32 / (1 << 23) as f32)
    }
}

fn input(i: usize, g: &mut Lcg, amp: f32) -> f32 {
    let fi = i as f32;
    let w = 0.031f32 * fi + 0.00001f32 * fi * fi;
    amp * (0.6f32 * w.sin() + 0.4f32 * g.next())
}

#[test]
#[ignore]
fn compare_units_with_cpp() {
    let file = std::env::var("RIPTIDE_REF_BIN").unwrap_or_else(|_| "cpp_exact.bin".into());
    let Ok(bin) = std::fs::read(format!("{DIR}/{file}")) else {
        eprintln!("no reference dump; skipping");
        return;
    };
    let cfg = std::fs::read_to_string(format!("{DIR}/cpp_cfg.txt")).unwrap();
    let cpp: Vec<f32> = bin
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let resos = [0.0f32, 0.5, 0.95];
    let amps = [0.25f32, 2.0];
    let p = BasicTuningProvider;
    let mut worst_abs = 0.0f32;
    let mut summary: std::collections::BTreeMap<(i32, i32, i32), (f32, f32)> = Default::default();
    for (ci, line) in cfg.lines().enumerate() {
        let v: Vec<i32> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let (comp, t, st, ri, ai) = (v[0], v[1], v[2], v[3] as usize, v[4] as usize);
        let ty = FilterType::from_i32(t);
        let mut u = FilterUnit::new_extended(SR, BS as i32);
        u.set_type_compensated(ty, st, comp != 0);
        let mut g = Lcg(12345);
        let reference = &cpp[ci * N..(ci + 1) * N];
        let mut max_abs = 0.0f32;
        let mut peak = 0.0f32;
        for b in 0..N / BS {
            let semis = -30.0f32 + 80.0f32 * b as f32 / (N / BS) as f32;
            u.begin_block(&p, semis, resos[ri], false, 0.7, 0.3, 0.0);
            for k in 0..BS {
                let i = b * BS + k;
                let x = input(i, &mut g, amps[ai]);
                let y = u.process(0, x);
                let r = reference[i];
                let d = if r.is_nan() && y.is_nan() {
                    0.0
                } else {
                    (y - r).abs()
                };
                let d = if d.is_nan() { f32::INFINITY } else { d };
                max_abs = max_abs.max(d);
                peak = peak.max(r.abs());
            }
            u.end_block();
        }
        let e = summary.entry((comp, t, st)).or_insert((0.0, 0.0));
        e.0 = e.0.max(max_abs);
        e.1 = e.1.max(peak);
        worst_abs = worst_abs.max(max_abs);
    }
    let mut bad = 0;
    for ((comp, t, st), (err, peak)) in &summary {
        let rel = err / peak.max(1e-6);
        let flag = if rel > 1e-4 {
            bad += 1;
            "  <-- MISMATCH"
        } else {
            ""
        };
        println!(
            "comp{comp} {:>2} {:<26} s{:<2} max_abs {:.3e} peak {:.3e} rel {:.3e}{flag}",
            t,
            FilterType::from_i32(*t).name(),
            st,
            err,
            peak,
            rel
        );
    }
    println!("worst abs {worst_abs:.3e}; {bad} mismatching type/subtypes");
    assert_eq!(bad, 0);
}

#[test]
#[ignore]
fn compare_waveshapers_with_cpp() {
    let file = std::env::var("RIPTIDE_WS_BIN").unwrap_or_else(|_| "ws_exact.bin".into());
    ws_compare(&file, [0.3, 1.5, 6.0], |i| {
        0.25f32 + 4.0f32 * i as f32 / N as f32
    });
}

/// Extreme inputs (1e4, 1e8, 1e-30) and drives (1, then 1000): ref_ws_ext.cpp.
#[test]
#[ignore]
fn compare_waveshapers_extremes_with_cpp() {
    ws_compare("wsx_exact.bin", [1e4, 1e8, 1e-30], |i| {
        if i < N / 2 {
            1.0
        } else {
            1000.0
        }
    });
}

fn ws_compare(file: &str, amps: [f32; 3], drive: fn(usize) -> f32) {
    use symp_riptide_filters::waveshapers::{
        get_waveshaper, initialize_waveshaper_register, WaveshaperState, N_WS_TYPES, WST_NAMES,
    };
    let Ok(bin) = std::fs::read(format!("{DIR}/{file}")) else {
        eprintln!("no reference dump; skipping");
        return;
    };
    let cpp: Vec<f32> = bin
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let mut ci = 0;
    let mut bad = 0;
    let mut worst = 0.0f32;
    for t in 1..N_WS_TYPES as i32 {
        let (mut err, mut peak) = (0.0f32, 0.0f32);
        for amp in amps {
            let f = get_waveshaper(t);
            let mut s = WaveshaperState::default();
            initialize_waveshaper_register(t, &mut s.r);
            let mut g = Lcg(777);
            let reference = &cpp[ci * N..(ci + 1) * N];
            ci += 1;
            for i in 0..N {
                if i % BS == 0 {
                    s.init = true;
                }
                let fi = i as f32;
                let x = amp
                    * (0.7f32 * (0.013f32 * fi + 0.000003f32 * fi * fi).sin() + 0.3f32 * g.next());
                let d = drive(i);
                let y = match f {
                    Some(f) => f(&mut s, x, d),
                    None => x,
                };
                let r = reference[i];
                let e = if y.to_bits() == r.to_bits() {
                    0.0
                } else {
                    (y - r).abs()
                };
                err = err.max(if e.is_nan() { f32::INFINITY } else { e });
                peak = peak.max(r.abs());
            }
        }
        let rel = err / peak.max(1e-6);
        let flag = if rel > 1e-4 {
            bad += 1;
            "  <-- MISMATCH"
        } else {
            ""
        };
        worst = worst.max(err);
        println!(
            "ws {t:>2} {:<16} max_abs {err:.3e} peak {peak:.3e} rel {rel:.3e}{flag}",
            WST_NAMES[t as usize]
        );
    }
    println!("worst abs {worst:.3e}; {bad} mismatching types");
    assert_eq!(bad, 0);
}
