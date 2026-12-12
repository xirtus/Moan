// SPDX-License-Identifier: GPL-3.0-or-later
//! Compares the standalone filters against the C++ dump from
//! /private/tmp/claude-501/riptide-ref/filters/ref_standalone.cpp (ignored by default).
use std::collections::BTreeMap;
use symp_riptide_filters::biquad::{BiquadFilter, BiquadProvider};
use symp_riptide_filters::butterworth::{ButterworthHP, ButterworthLP};
use symp_riptide_filters::cytomic_svf::{CytomicSVF, Mode};
use symp_riptide_filters::cytomic_tilt::CytomicTilt;
use symp_riptide_filters::fast_tilt_noise::{FastTiltNoiseFilter, TiltNoiseHost};
use symp_riptide_filters::half_rate::HalfRateFilter;
use symp_riptide_filters::linkwitz_riley::LinkwitzRileyLR4Crossover;
use symp_riptide_filters::models::cytomic_cascade::{mode, CytomicSVFCascade};

const DIR: &str = "/private/tmp/claude-501/riptide-ref/filters";
const BS: usize = 32;
const N: usize = 2048;
const NB: usize = N / BS;
const SR: f32 = 48000.0;

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as i32 - (1 << 23)) as f32 * (1.0f32 / (1 << 23) as f32)
    }
}
fn sig(seed: u32, amp: f32) -> Vec<f32> {
    let mut g = Lcg(seed);
    (0..N)
        .map(|i| {
            let fi = i as f32;
            amp * (0.5f32 * (0.02f32 * fi + 0.00002f32 * fi * fi).sin() + 0.5f32 * g.next())
        })
        .collect()
}
fn sweep(b: usize, lo: f32, hi: f32) -> f32 {
    lo * (hi / lo).powf(b as f32 / NB as f32)
}
struct Prov;
impl BiquadProvider for Prov {
    fn note_to_pitch_ignoring_tuning(&self, n: f32) -> f32 {
        2.0f32.powf(n / 12.0)
    }
    fn db_to_linear(&self, db: f32) -> f32 {
        10.0f32.powf(db / 20.0)
    }
    fn sample_rate_inv(&self) -> f64 {
        1.0 / 48000.0
    }
}
impl TiltNoiseHost for Prov {
    fn db_to_linear(&self, db: f32) -> f32 {
        10.0f32.powf(db / 20.0)
    }
    fn sample_rate_inv(&self) -> f64 {
        (1.0f32 / 48000.0) as f64
    }
}

const MODES: [Mode; 9] = [
    Mode::Lowpass,
    Mode::Highpass,
    Mode::Bandpass,
    Mode::Notch,
    Mode::Peak,
    Mode::Allpass,
    Mode::Bell,
    Mode::LowShelf,
    Mode::HighShelf,
];

fn casc<const M: u8, const D: bool, const C: bool>(
    out: &mut Vec<(String, Vec<f32>)>,
    name: &str,
    x: &[f32],
    xr: &[f32],
) {
    let mut c = CytomicSVFCascade::<M, D, C>::new();
    let (mut l, mut r) = (vec![0.0; N], vec![0.0; N]);
    for b in 0..NB {
        c.set_coeff_for_block_stereo(
            BS,
            sweep(b, 50.0, 15000.0),
            sweep(b, 15000.0, 50.0),
            0.3,
            0.97,
            1.0 / SR,
        );
        let s = b * BS..(b + 1) * BS;
        let (ol, or) = (&mut l[s.clone()], &mut r[s.clone()]);
        c.process_block_stereo(&x[s.clone()], &xr[s], ol, or);
    }
    out.push((format!("casc_{name}L"), l));
    out.push((format!("casc_{name}R"), r));
}

fn produce() -> Vec<(String, Vec<f32>)> {
    let mut out: Vec<(String, Vec<f32>)> = Vec::new();
    let x = sig(1, 0.5);
    let xr = sig(2, 0.5);
    let p = Prov;
    // biquad
    for k in 0..13 {
        let mut bq = BiquadFilter::new();
        let mut y = vec![0.0f32; N];
        for b in 0..NB {
            let f = sweep(b, 60.0, 16000.0) as f64;
            let w = 2.0 * core::f64::consts::PI * f / 48000.0;
            let q = 0.5 + 3.0 * b as f64 / NB as f64;
            match k {
                0 => bq.coeff_lp(w, q),
                1 => bq.coeff_lp2b(w, q),
                2 => bq.coeff_hp(w, q),
                3 => bq.coeff_bp(w, q),
                4 => bq.coeff_bp2a(w, q),
                5 => bq.coeff_pka(w, q),
                6 => bq.coeff_notch(w, q),
                7 => bq.coeff_lp_with_bw(w, q),
                8 => bq.coeff_hp_with_bw(w, q),
                9 => bq.coeff_lphp_morph(w, q, 0.3),
                10 => bq.coeff_apf(w, q),
                11 => bq.coeff_peak_eq(&p, w, 1.0 + q * 0.3, -12.0 + 24.0 * b as f64 / NB as f64),
                _ => bq.coeff_orfanidis_eq(w, 1.0 + q * 0.3, 2.0, 1.4, 1.0),
            }
            bq.process_block_to(&x[b * BS..(b + 1) * BS], &mut y[b * BS..(b + 1) * BS]);
        }
        out.push((format!("biquad_mono_{k}"), y));
        let mut bs = BiquadFilter::new();
        let (mut l, mut r) = (x.clone(), xr.clone());
        for b in 0..NB {
            let w = 2.0 * core::f64::consts::PI * sweep(b, 60.0, 16000.0) as f64 / 48000.0;
            bs.coeff_lp2b(w, 0.9 + k as f64 * 0.2);
            let s = b * BS..(b + 1) * BS;
            if k % 2 == 1 {
                bs.process_block_stereo(&mut l[s.clone()], &mut r[s]);
            } else {
                bs.process_block_slowlag(&mut l[s.clone()], &mut r[s]);
            }
        }
        out.push((format!("biquad_stereo_{k}"), l));
        out.push((format!("biquad_stereoR_{k}"), r));
    }
    // svf
    for (m, md) in MODES.iter().enumerate() {
        let mut s = CytomicSVF::new();
        let mut y = x.clone();
        for b in 0..NB {
            let bf = b as f32;
            s.set_coeff_for_block(
                BS,
                *md,
                sweep(b, 40.0, 20000.0),
                0.1 + 0.85 * bf / NB as f32,
                1.0 / SR,
                0.3 + 2.0 * bf / NB as f32,
            );
            for v in &mut y[b * BS..(b + 1) * BS] {
                s.process_block_step(v);
            }
        }
        out.push((format!("svf_mono_{m}"), y));
        let mut t = CytomicSVF::new();
        let (mut l, mut r) = (x.clone(), xr.clone());
        for b in 0..NB {
            t.set_coeff_for_block_stereo(
                BS,
                *md,
                sweep(b, 40.0, 20000.0),
                sweep(b, 20000.0, 40.0),
                0.2,
                0.9,
                1.0 / SR,
                0.5,
                2.5,
            );
            for i in b * BS..(b + 1) * BS {
                let (mut a, mut c) = (l[i], r[i]);
                t.process_block_step_stereo(&mut a, &mut c);
                l[i] = a;
                r[i] = c;
            }
        }
        out.push((format!("svf_stereoL_{m}"), l));
        out.push((format!("svf_stereoR_{m}"), r));
    }
    {
        let mut s = CytomicSVF::new();
        let mut o = [
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
        ];
        for b in 0..NB {
            s.set_coeff_modes(
                [Mode::Bell, Mode::LowShelf, Mode::HighShelf, Mode::Notch],
                sweep(b, 100.0, 10000.0),
                0.6,
                1.0 / SR,
                1.7,
            );
            for i in b * BS..(b + 1) * BS {
                let mut v = [x[i]; 4];
                s.process_block_step_quad(&mut v);
                for j in 0..4 {
                    o[j][i] = v[j];
                }
            }
        }
        for (j, n) in ["A", "B", "C", "D"].iter().enumerate() {
            out.push((format!("svf_modes{n}"), o[j].clone()));
        }
        let mut q = CytomicSVF::new();
        let mut o = [
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
        ];
        for b in 0..NB {
            let f = [
                sweep(b, 100.0, 1000.0),
                500.0,
                2000.0,
                sweep(b, 9000.0, 300.0),
            ];
            q.set_coeff_for_block_quad_bandpass(BS, &f, 0.8, 1.0 / SR);
            let s = b * BS..(b + 1) * BS;
            let [a, bb, c, d] = &mut o;
            q.process_block_quad(
                &x[s.clone()],
                [
                    &mut a[s.clone()],
                    &mut bb[s.clone()],
                    &mut c[s.clone()],
                    &mut d[s],
                ],
            );
        }
        for (j, n) in ["A", "B", "C", "D"].iter().enumerate() {
            out.push((format!("svf_qbp{n}"), o[j].clone()));
        }
    }
    casc::<{ mode::LOWPASS }, false, false>(&mut out, "lp", &x, &xr);
    casc::<{ mode::LOWPASS }, true, false>(&mut out, "lpD", &x, &xr);
    casc::<{ mode::LOWPASS }, true, true>(&mut out, "lpDC", &x, &xr);
    casc::<{ mode::HIGHPASS }, false, true>(&mut out, "hpC", &x, &xr);
    casc::<{ mode::BANDPASS }, true, false>(&mut out, "bpD", &x, &xr);
    casc::<{ mode::NOTCH }, false, false>(&mut out, "n", &x, &xr);
    casc::<{ mode::PEAK }, true, true>(&mut out, "pkDC", &x, &xr);
    casc::<{ mode::ALLPASS }, false, false>(&mut out, "ap", &x, &xr);
    {
        let mut t = CytomicTilt::new();
        let (mut l, mut r) = (x.clone(), xr.clone());
        for b in 0..NB {
            t.set_coeff_for_block(
                BS,
                sweep(b, 200.0, 5000.0),
                0.3,
                1.0 / SR,
                0.25 + 3.0 * b as f32 / NB as f32,
            );
            for i in b * BS..(b + 1) * BS {
                let (mut a, mut c) = (l[i], r[i]);
                t.process_block_step_stereo(&mut a, &mut c);
                l[i] = a;
                r[i] = c;
            }
        }
        out.push(("tiltL".into(), l));
        out.push(("tiltR".into(), r));
    }
    {
        let mut a = ButterworthLP::<4>::new();
        let mut h = ButterworthHP::<8>::new();
        let mut c = ButterworthLP::<16>::new();
        a.set_cutoff_and_sample_rate(1234.0, SR);
        h.set_cutoff_and_sample_rate(321.0, SR);
        c.set_cutoff_and_sample_rate(25000.0, SR);
        let av: Vec<f32> = x.iter().map(|v| a.process_sample(*v)).collect();
        let hv: Vec<f32> = x.iter().map(|v| h.process_sample(*v)).collect();
        let (mut l, mut r) = (x.clone(), xr.clone());
        c.process_block_stereo(&mut l, &mut r);
        out.push(("bw_lp4".into(), av));
        out.push(("bw_hp8".into(), hv));
        out.push(("bw_lp16L".into(), l));
        out.push(("bw_lp16R".into(), r));
    }
    {
        let mut lr = LinkwitzRileyLR4Crossover::new();
        let mut o = [
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
        ];
        for b in 0..NB {
            lr.set_coeff_for_block(BS, sweep(b, 100.0, 8000.0), 1.0 / SR);
            for i in b * BS..(b + 1) * BS {
                let (a, bb, c, d) = lr.process_block_step(x[i], xr[i]);
                o[0][i] = a;
                o[1][i] = bb;
                o[2][i] = c;
                o[3][i] = d;
            }
        }
        for (j, n) in ["lr_lowL", "lr_lowR", "lr_highL", "lr_highR"]
            .iter()
            .enumerate()
        {
            out.push((n.to_string(), o[j].clone()));
        }
    }
    for m in 1..=6usize {
        for steep in [false, true] {
            let tag = format!("{m}_{}", steep as i32);
            {
                let mut h = HalfRateFilter::new(m, steep);
                let (mut l, mut r) = (x.clone(), xr.clone());
                for b in 0..N / 64 {
                    let s = b * 64..(b + 1) * 64;
                    h.process_block(&mut l[s.clone()], &mut r[s], 64);
                }
                out.push((format!("hr_block_L{tag}"), l));
                out.push((format!("hr_block_R{tag}"), r));
            }
            {
                let mut h = HalfRateFilter::new(m, steep);
                let (mut l, mut r) = (x.clone(), xr.clone());
                let (mut ol, mut or) = (vec![0.0f32; N / 2], vec![0.0f32; N / 2]);
                for b in 0..N / 64 {
                    let s = b * 64..(b + 1) * 64;
                    let d = b * 32..(b + 1) * 32;
                    h.process_block_d2(
                        &mut l[s.clone()],
                        &mut r[s],
                        64,
                        Some((&mut ol[d.clone()], &mut or[d])),
                    );
                }
                out.push((format!("hr_d2_L{tag}"), ol));
                out.push((format!("hr_d2_R{tag}"), or));
            }
            {
                let mut h = HalfRateFilter::new(m, steep);
                let (mut l, mut r) = (x.clone(), xr.clone());
                for b in 0..N / 64 {
                    let s = b * 64..(b + 1) * 64;
                    h.process_block_d2(&mut l[s.clone()], &mut r[s], 64, None);
                }
                out.push((format!("hr_d2ip_L{tag}"), l));
                out.push((format!("hr_d2ip_R{tag}"), r));
            }
            {
                let mut h = HalfRateFilter::new(m, steep);
                let mut h2 = HalfRateFilter::new(m, steep);
                let mut v = [
                    vec![0.0f32; 2 * N],
                    vec![0.0f32; 2 * N],
                    vec![0.0f32; 2 * N],
                    vec![0.0f32; 2 * N],
                ];
                for b in 0..N / 32 {
                    let s = b * 32..(b + 1) * 32;
                    let d = b * 64..(b + 1) * 64;
                    let [a, bb, c, dd] = &mut v;
                    h.process_block_u2(
                        &x[s.clone()],
                        &xr[s.clone()],
                        &mut a[d.clone()],
                        &mut bb[d.clone()],
                        64,
                    );
                    h2.process_block_u2_fullscale(
                        &x[s.clone()],
                        &xr[s],
                        &mut c[d.clone()],
                        &mut dd[d],
                        64,
                    );
                }
                for (j, n) in ["hr_u2_L", "hr_u2_R", "hr_u2f_L", "hr_u2f_R"]
                    .iter()
                    .enumerate()
                {
                    out.push((format!("{n}{tag}"), v[j].clone()));
                }
            }
            {
                let mut h = HalfRateFilter::new(m, steep);
                let mut h2 = HalfRateFilter::new(m, steep);
                let (mut ul, mut ur) = (vec![0.0f32; 2 * N], vec![0.0f32; 2 * N]);
                let (mut dl, mut dr) = (vec![0.0f32; N / 2], vec![0.0f32; N / 2]);
                for i in 0..N {
                    let (a, b) = h.process_sample_u2(x[i], xr[i]);
                    ul[2 * i..2 * i + 2].copy_from_slice(&a);
                    ur[2 * i..2 * i + 2].copy_from_slice(&b);
                }
                for i in 0..N / 2 {
                    let (a, b) =
                        h2.process_sample_d2([x[2 * i], x[2 * i + 1]], [xr[2 * i], xr[2 * i + 1]]);
                    dl[i] = a;
                    dr[i] = b;
                }
                out.push((format!("hr_su2_L{tag}"), ul));
                out.push((format!("hr_su2_R{tag}"), ur));
                out.push((format!("hr_sd2_L{tag}"), dl));
                out.push((format!("hr_sd2_R{tag}"), dr));
            }
        }
    }
    {
        let mut f = FastTiltNoiseFilter::new();
        let mut start = [0.0f32; 11];
        for (i, s) in start.iter_mut().enumerate() {
            *s = x[N - 1 - i];
        }
        f.init(&p, &start, 3.0);
        let mut y = vec![0.0f32; N];
        for b in 0..NB {
            f.set_coeff_for_block(&p, BS, -6.0 + 12.0 * b as f32 / NB as f32);
            f.process_block(&x[b * BS..(b + 1) * BS], &mut y[b * BS..(b + 1) * BS]);
        }
        out.push(("tilt_noise".into(), y));
    }
    out
}

#[test]
#[ignore]
fn compare_standalone_with_cpp() {
    let Ok(bin) = std::fs::read(format!("{DIR}/sa.bin")) else {
        eprintln!("no reference dump; skipping");
        return;
    };
    let idx = std::fs::read_to_string(format!("{DIR}/sa_idx.txt")).unwrap();
    let cpp: Vec<f32> = bin
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let mut refs: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    let mut off = 0;
    for line in idx.lines() {
        let mut it = line.split_whitespace();
        let name = it.next().unwrap().to_string();
        let n: usize = it.next().unwrap().parse().unwrap();
        refs.insert(name, cpp[off..off + n].to_vec());
        off += n;
    }
    let ours = produce();
    assert_eq!(ours.len(), refs.len(), "dump count");
    let mut bad = 0;
    let mut worst = 0.0f32;
    for (name, v) in &ours {
        let r = refs.get(name).unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(r.len(), v.len(), "{name} length");
        let mut err = 0.0f32;
        let mut peak = 0.0f32;
        for (a, b) in v.iter().zip(r) {
            let e = (a - b).abs();
            err = err.max(if e.is_nan() { f32::INFINITY } else { e });
            peak = peak.max(b.abs());
        }
        worst = worst.max(err);
        let rel = err / peak.max(1e-6);
        if rel > 1e-5 {
            bad += 1;
            println!("{name:<20} max_abs {err:.3e} peak {peak:.3e} rel {rel:.3e}  <-- MISMATCH");
        } else if err > 0.0 {
            println!("{name:<20} max_abs {err:.3e} peak {peak:.3e} rel {rel:.3e}");
        }
    }
    println!(
        "{} dumps, worst abs {worst:.3e}, {bad} mismatching",
        ours.len()
    );
    assert_eq!(bad, 0);
}

/// `CytomicSVFGainAt` against ref_gainat.cpp's printout.
#[test]
#[ignore]
fn compare_gain_at_with_cpp() {
    use symp_riptide_filters::cytomic_svf::cytomic_svf_gain_at;
    let Ok(txt) = std::fs::read_to_string(format!("{DIR}/gainat.txt")) else {
        eprintln!("no reference dump; skipping");
        return;
    };
    let mut worst = 0.0f32;
    for line in txt.lines() {
        let v: Vec<f32> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let m = v[0] as usize;
        let ours = cytomic_svf_gain_at(MODES[m], 1500.0, 0.5, if m == 8 { 0.5 } else { 2.0 }, v[1]);
        let rel = (ours - v[2]).abs() / v[2].abs().max(1e-9);
        worst = worst.max(rel);
    }
    println!("gain_at worst rel {worst:e}");
    assert!(worst < 1e-6);
}
