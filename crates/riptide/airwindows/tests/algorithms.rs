// SPDX-License-Identifier: GPL-3.0-or-later
//! Every registered Airwindows algorithm: finite, bounded output on a test signal at
//! 44.1/48/96 kHz with default, random and extreme parameters; silence in gives silence (or a
//! decaying tail) out except for the noise generators; metadata sanity.
use symp_riptide_airwindows::base::AirWin;
use symp_riptide_airwindows::meta::META;
use symp_riptide_airwindows::registry::REGISTRY;

const N: usize = 44100;

fn signal(sr: f64) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0f32; N];
    let mut r = vec![0.0f32; N];
    let mut seed = 22222u32;
    let mut ph = 0.0f64;
    for i in 0..N {
        let t = i as f64 / N as f64;
        let f = 40.0 * (400.0f64).powf(t);
        ph += f / sr;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let nz = ((seed >> 8) as f32 / 16777216.0) * 2.0 - 1.0;
        let burst = if (i / 2000) % 4 == 2 { 0.4 * nz } else { 0.0 };
        let gate = if i < N * 2 / 3 { 1.0 } else { 0.0 };
        l[i] = gate * (0.7 * (2.0 * std::f64::consts::PI * ph).sin() as f32 + burst);
        r[i] = gate * (0.6 * (2.0 * std::f64::consts::PI * ph * 1.003 + 1.0).sin() as f32 - burst);
    }
    (l, r)
}

fn run(aw: &mut dyn AirWin, l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let n = l.len();
    let mut ol = vec![0.0f32; n];
    let mut or = vec![0.0f32; n];
    let mut i = 0;
    while i < n {
        let k = 4.min(n - i);
        aw.process_replacing(
            [&l[i..i + k], &r[i..i + k]],
            [&mut ol[i..i + k], &mut or[i..i + k]],
            k as i32,
        );
        i += k;
    }
    (ol, or)
}

fn param_sets(pc: usize, id: usize) -> Vec<(String, Vec<f32>)> {
    let meta = META[id];
    let mut v = vec![(
        "default".to_string(),
        meta.iter().map(|m| m.default).collect::<Vec<_>>(),
    )];
    v.push(("zeros".into(), vec![0.0; pc]));
    v.push(("ones".into(), vec![1.0; pc]));
    let mut seed = 777u32 + id as u32;
    for k in 0..3 {
        let mut p = Vec::new();
        for _ in 0..pc {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            p.push((seed >> 8) as f32 / 16777216.0);
        }
        v.push((format!("random{k}"), p));
    }
    v
}

/// Algorithms that make sound from silence by design (noise generators) and those whose DC /
/// denormal-protection residue is above the silence threshold.
const GENERATORS: &[&str] = &["Noise", "Voice Of The Starship", "Tape Dust", "Dust Bunny"];
/// Reverbs that sustain (by design: Infinity) or self-oscillate at their default feedback
/// (MatrixVerb, same as upstream).
const SUSTAINING: &[&str] = &["Infinity", "MatrixVerb"];

#[test]
fn all_algorithms_finite_and_bounded() {
    let mut report = Vec::new();
    for sr in [44100.0, 48000.0, 96000.0] {
        let (l, r) = signal(sr);
        for reg in REGISTRY.iter() {
            let pc = (reg.create)().param_count() as usize;
            for (pname, ps) in param_sets(pc, reg.id as usize) {
                let mut aw = (reg.create)();
                aw.set_sample_rate(sr);
                for (i, v) in ps.iter().enumerate() {
                    aw.set_parameter(i as i32, *v);
                }
                let (ol, or) = run(&mut *aw, &l, &r);
                let mut peak = 0.0f32;
                for (k, x) in ol.iter().chain(or.iter()).enumerate() {
                    assert!(
                        x.is_finite(),
                        "{} sr {sr} params {pname}: non-finite at {k}",
                        reg.name
                    );
                    peak = peak.max(x.abs());
                }
                report.push((peak, format!("{} sr {sr} {pname}", reg.name)));
                // Upstream behaviour (bit-exact with the C++, see cpp_compare): with every
                // knob at 1.0, Hard Vacuum and Point apply several hundred x of gain.
                let bound = if pname == "ones" || pname == "zeros" {
                    1024.0
                } else {
                    32.0
                };
                assert!(
                    peak < bound,
                    "{} sr {sr} params {pname}: peak {peak}",
                    reg.name
                );
            }
        }
    }
    report.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (p, n) in report.iter().take(10) {
        eprintln!("peak {p:8.3} {n}");
    }
}

#[test]
fn silence_in_silence_or_tail_out() {
    for sr in [44100.0, 48000.0, 96000.0] {
        let z = vec![0.0f32; N];
        let (l, r) = signal(sr);
        for reg in REGISTRY.iter() {
            if GENERATORS.contains(&reg.name) {
                continue;
            }
            // (a) pure silence from a fresh instance
            let mut aw = (reg.create)();
            aw.set_sample_rate(sr);
            let (ol, or) = run(&mut *aw, &z, &z);
            let peak = ol
                .iter()
                .chain(or.iter())
                .fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(
                peak < 1e-3,
                "{} sr {sr}: silence in gave peak {peak}",
                reg.name
            );
            // (b) signal then a long silence: the tail must decay
            let mut aw = (reg.create)();
            aw.set_sample_rate(sr);
            let _ = run(&mut *aw, &l, &r);
            let mut last = 0.0f32;
            for _ in 0..6 {
                let (ol, or) = run(&mut *aw, &z, &z);
                last = ol[N - 4410..]
                    .iter()
                    .chain(or[N - 4410..].iter())
                    .fold(0.0f32, |a, x| a.max(x.abs()));
            }
            if SUSTAINING.contains(&reg.name) {
                continue;
            }
            assert!(
                last < 0.1,
                "{} sr {sr}: tail still at {last} after 6 s of silence",
                reg.name
            );
        }
    }
}

#[test]
fn meta_matches_instances() {
    assert_eq!(REGISTRY.len(), 77);
    for (i, reg) in REGISTRY.iter().enumerate() {
        assert_eq!(reg.id as usize, i);
        let mut aw = (reg.create)();
        let pc = aw.param_count() as usize;
        assert_eq!(pc, META[i].len(), "{}", reg.name);
        assert!(pc <= 11, "{} has {pc} params", reg.name);
        for (p, m) in META[i].iter().enumerate() {
            let p = p as i32;
            let mut s = String::new();
            aw.get_parameter_name(p, &mut s);
            assert_eq!(s, m.name);
            s.clear();
            aw.get_parameter_label(p, &mut s);
            assert_eq!(s, m.label);
            assert_eq!(aw.get_parameter(p).to_bits(), m.default.to_bits());
            assert_eq!(aw.is_parameter_integral(p), m.integral);
            assert_eq!(aw.parameter_integral_upper_bound(p), m.integral_upper_bound);
            assert_eq!(aw.is_parameter_bipolar(p), m.bipolar);
            assert!((0.0..=1.0).contains(&m.default));
        }
    }
}

#[test]
fn set_get_parameter_roundtrip() {
    for reg in REGISTRY.iter() {
        let mut aw = (reg.create)();
        for p in 0..aw.param_count() {
            aw.set_parameter(p, 0.375);
            assert_eq!(aw.get_parameter(p), 0.375, "{} p{p}", reg.name);
        }
    }
}
