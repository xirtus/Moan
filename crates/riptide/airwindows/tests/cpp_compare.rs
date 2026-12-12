// SPDX-License-Identifier: GPL-3.0-or-later
//! Compares every registered algorithm against the C++ reference harness output
//! (`tools/ref/harness.cpp`, built against Surge XT's `libs/airwindows`).
//!
//! Run with `AW_REF_DIR=/private/tmp/claude-501/riptide-ref/airwindows/ref cargo test -p
//! symp-riptide-airwindows --test cpp_compare -- --nocapture`. Skipped when `AW_REF_DIR` is unset.
use std::fmt::Write as _;
use symp_riptide_airwindows::registry::REGISTRY;

fn read_f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn meta_for_rust() -> String {
    let mut m = String::new();
    for r in REGISTRY.iter() {
        let mut aw = (r.create)();
        aw.set_sample_rate(44100.0);
        let pc = aw.param_count();
        writeln!(
            m,
            "FX {}|{}|{}|{}|{}",
            r.id, r.display_order, r.group_name, r.name, pc
        )
        .unwrap();
        for p in 0..pc {
            let mut nm = String::new();
            let mut lb = String::new();
            aw.get_parameter_name(p, &mut nm);
            aw.get_parameter_label(p, &mut lb);
            let integ = aw.is_parameter_integral(p);
            let def = aw.get_parameter(p);
            let ub = aw.parameter_integral_upper_bound(p);
            let bip = aw.is_parameter_bipolar(p);
            writeln!(
                m,
                "P {}|{}|{}|{:08x}|{}|{}|{}",
                p,
                nm,
                lb,
                def.to_bits(),
                integ as i32,
                ub,
                bip as i32
            )
            .unwrap();
            for dp in [2, 6] {
                aw.base_mut().display_precision = dp;
                for v in [0.0f32, 0.1, 0.25, 0.5, 0.77, 1.0] {
                    let mut d = String::new();
                    if integ {
                        aw.get_integral_display_for_value(p, v, &mut d);
                    } else {
                        aw.get_parameter_display(p, &mut d, v, true);
                    }
                    writeln!(m, "D {}|{}|{:08x}|{}", p, dp, v.to_bits(), d).unwrap();
                }
            }
            for s in ["0.5", "-3", "12", "-inf"] {
                let mut f = -999.0f32;
                let ok = aw.parse_parameter_value_from_string(p, s, &mut f);
                writeln!(
                    m,
                    "S {}|{}|{}|{:08x}",
                    p,
                    s,
                    ok as i32,
                    if ok { f } else { -999.0f32 }.to_bits()
                )
                .unwrap();
            }
        }
    }
    m
}

#[test]
fn compare_with_cpp() {
    let Ok(dir) = std::env::var("AW_REF_DIR") else {
        eprintln!("AW_REF_DIR not set: skipping C++ comparison");
        return;
    };
    // ---- metadata
    let cpp_meta = std::fs::read_to_string(format!("{dir}/meta.txt")).unwrap();
    let rs_meta = meta_for_rust();
    let mut meta_diffs = 0;
    for (a, b) in cpp_meta.lines().zip(rs_meta.lines()) {
        if a != b {
            if meta_diffs < 40 {
                eprintln!("META cpp: {a}\n     rs : {b}");
            }
            meta_diffs += 1;
        }
    }
    assert_eq!(
        cpp_meta.lines().count(),
        rs_meta.lines().count(),
        "meta line count"
    );

    // ---- audio
    let sig = read_f32s(&std::fs::read(format!("{dir}/signal.bin")).unwrap());
    let n = sig.len() / 2;
    let (sig_l, sig_r) = sig.split_at(n);
    let srs = [44100.0, 48000.0, 96000.0];
    let mut worst: Vec<(f64, String)> = Vec::new();
    let mut failures = 0;
    for r in REGISTRY.iter() {
        let mut max_err = 0.0f64;
        let mut first_bad: Option<String> = None;
        for (si, sr) in srs.iter().enumerate() {
            for ps in 0..3 {
                let b = std::fs::read(format!("{dir}/out_{}_{}_{}.bin", r.id, si, ps)).unwrap();
                let pc = i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
                let rest = read_f32s(&b[4..]);
                let params = &rest[..pc];
                let (cl, cr) = rest[pc..].split_at(n);
                let mut aw = (r.create)();
                aw.set_sample_rate(*sr);
                for (p, v) in params.iter().enumerate() {
                    aw.set_parameter(p as i32, *v);
                }
                let mut ol = vec![0.0f32; n];
                let mut or = vec![0.0f32; n];
                let mut i = 0;
                while i < n {
                    let mut il = [0.0f32; 4];
                    let mut ir = [0.0f32; 4];
                    il.copy_from_slice(&sig_l[i..i + 4]);
                    ir.copy_from_slice(&sig_r[i..i + 4]);
                    if r.denorm_before_process {
                        for k in 0..4 {
                            if (il[k] as f64).abs() <= 2e-15 {
                                il[k] = 0.0;
                            }
                            if (ir[k] as f64).abs() <= 2e-15 {
                                ir[k] = 0.0;
                            }
                        }
                    }
                    let (a, bb) = (&mut ol[i..i + 4], &mut or[i..i + 4]);
                    aw.process_replacing([&il, &ir], [a, bb], 4);
                    i += 4;
                }
                for k in 0..n {
                    for (x, y, ch) in [(ol[k], cl[k], 'L'), (or[k], cr[k], 'R')] {
                        let e = if x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()) {
                            0.0
                        } else if !x.is_finite() || !y.is_finite() {
                            f64::INFINITY
                        } else {
                            (x as f64 - y as f64).abs()
                        };
                        if e > max_err {
                            max_err = e;
                        }
                        if e > 1e-4 && first_bad.is_none() {
                            first_bad = Some(format!("sr{si} ps{ps} {ch}[{k}] rs={x} cpp={y}"));
                        }
                    }
                }
            }
        }
        if let Some(fb) = &first_bad {
            failures += 1;
            eprintln!(
                "MISMATCH {:2} {:24} max_err={:e} first: {}",
                r.id, r.name, max_err, fb
            );
        }
        worst.push((max_err, r.name.to_string()));
    }
    // ---- long runs (4 s, 1 s of looped signal then silence, defaults, 44.1 kHz)
    let nl = 176_400;
    for r in REGISTRY.iter() {
        let b = std::fs::read(format!("{dir}/long_{}.bin", r.id)).unwrap();
        let c = read_f32s(&b);
        let (cl, cr) = c.split_at(nl);
        let mut aw = (r.create)();
        aw.set_sample_rate(44100.0);
        let mut ol = vec![0.0f32; nl];
        let mut or = vec![0.0f32; nl];
        let mut i = 0;
        while i < nl {
            let mut il = [0.0f32; 4];
            let mut ir = [0.0f32; 4];
            for k in 0..4 {
                let j = i + k;
                if j < 44100 {
                    il[k] = sig_l[j % n];
                    ir[k] = sig_r[j % n];
                }
                if r.denorm_before_process {
                    if (il[k] as f64).abs() <= 2e-15 {
                        il[k] = 0.0;
                    }
                    if (ir[k] as f64).abs() <= 2e-15 {
                        ir[k] = 0.0;
                    }
                }
            }
            aw.process_replacing([&il, &ir], [&mut ol[i..i + 4], &mut or[i..i + 4]], 4);
            i += 4;
        }
        let mut max_err = 0.0f64;
        for k in 0..nl {
            for (x, y) in [(ol[k], cl[k]), (or[k], cr[k])] {
                if x.to_bits() != y.to_bits() && !(x.is_nan() && y.is_nan()) {
                    max_err = max_err.max((x as f64 - y as f64).abs());
                }
            }
        }
        if max_err > 1e-4 {
            failures += 1;
            eprintln!(
                "LONG MISMATCH {:2} {:24} max_err={:e}",
                r.id, r.name, max_err
            );
        }
        if let Some(w) = worst.iter_mut().find(|w| w.1 == r.name) {
            w.0 = w.0.max(max_err);
        }
    }
    worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    eprintln!("worst max abs errors:");
    for (e, n) in worst.iter().take(80) {
        eprintln!("  {:24} {:e}", n, e);
    }
    assert_eq!(meta_diffs, 0, "metadata differs from C++");
    assert_eq!(failures, 0, "audio differs from C++");
}
