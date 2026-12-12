// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioural checks for the standalone filters (bit-exactness is in cpp_compare_standalone).
use symp_riptide_filters::biquad::BiquadFilter;
use symp_riptide_filters::butterworth::{ButterworthHP, ButterworthLP};
use symp_riptide_filters::cytomic_svf::{cytomic_svf_gain_at, CytomicSVF, Mode};
use symp_riptide_filters::cytomic_tilt::CytomicTilt;
use symp_riptide_filters::fast_tilt_noise::{FastTiltNoiseFilter, TiltNoiseHost};
use symp_riptide_filters::half_rate::HalfRateFilter;
use symp_riptide_filters::linkwitz_riley::LinkwitzRileyLR4Crossover;

fn sine_gain(sr: f32, f: f32, mut tick: impl FnMut(f32) -> f32) -> f32 {
    let n = (sr / 2.0) as usize;
    let w = 2.0 * core::f64::consts::PI * f as f64 / sr as f64;
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for i in 0..n {
        let y = tick((w * i as f64).sin() as f32) as f64;
        if i >= n / 2 {
            s += y * (w * i as f64).sin();
            c += y * (w * i as f64).cos();
        }
    }
    (2.0 * (s * s + c * c).sqrt() / (n - n / 2) as f64) as f32
}

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

#[test]
fn butterworth_is_3db_down_at_cutoff() {
    for sr in [44100.0f32, 48000.0, 96000.0] {
        let mut lp = ButterworthLP::<4>::new();
        lp.set_cutoff_and_sample_rate(1000.0, sr);
        let g = db(sine_gain(sr, 1000.0, |x| lp.process_sample(x)));
        assert!((g + 3.01).abs() < 0.1, "LP4 {sr}: {g}");
        let mut hp = ButterworthHP::<8>::new();
        hp.set_cutoff_and_sample_rate(1000.0, sr);
        let g = db(sine_gain(sr, 1000.0, |x| hp.process_sample(x)));
        assert!((g + 3.01).abs() < 0.1, "HP8 {sr}: {g}");
        let mut hp = ButterworthHP::<8>::new();
        hp.set_cutoff_and_sample_rate(1000.0, sr);
        let g = db(sine_gain(sr, 250.0, |x| hp.process_sample(x)));
        assert!(g < -90.0, "HP8 two octaves down {sr}: {g}"); // 48 dB/oct
    }
}

#[test]
fn cytomic_svf_matches_its_analytic_response() {
    let sr = 48000.0f32;
    for (mode, amp) in [
        (Mode::Lowpass, 1.0),
        (Mode::Highpass, 1.0),
        (Mode::Bandpass, 1.0),
        (Mode::Notch, 1.0),
        (Mode::Peak, 1.0),
        (Mode::Allpass, 1.0),
        (Mode::Bell, 2.0),
    ] {
        for f in [200.0f32, 1000.0, 3000.0, 9000.0] {
            let mut s = CytomicSVF::new();
            s.set_coeff(mode, 1500.0, 0.5, 1.0 / sr, amp);
            let measured = sine_gain(sr, f, |x| {
                let mut v = x;
                s.step(&mut v);
                v
            });
            let analytic = cytomic_svf_gain_at(mode, 1500.0, 0.5, amp, f);
            assert!(
                (db(measured) - db(analytic)).abs() < 0.2,
                "{mode:?} {f}: {} vs {}",
                db(measured),
                db(analytic)
            );
        }
    }
}

/// Upstream's analytic shelf formulas use Cytomic's sqrt(A)-scaled cutoff while the filter
/// itself does not, so the shelves are checked by their plateaus instead (A^2 = 4 = +12 dB).
#[test]
fn cytomic_svf_shelves_reach_their_plateaus() {
    let sr = 48000.0f32;
    let run = |mode: Mode, f: f32| {
        let mut s = CytomicSVF::new();
        s.set_coeff(mode, 1500.0, 0.3, 1.0 / sr, 2.0);
        db(sine_gain(sr, f, |x| {
            let mut v = x;
            s.step(&mut v);
            v
        }))
    };
    assert!((run(Mode::LowShelf, 30.0) - 12.04).abs() < 0.2);
    assert!(run(Mode::LowShelf, 18000.0).abs() < 0.3);
    assert!((run(Mode::HighShelf, 18000.0) - 12.04).abs() < 0.3);
    assert!(run(Mode::HighShelf, 30.0).abs() < 0.2);
}

#[test]
fn lr4_bands_sum_flat() {
    let sr = 48000.0f32;
    for f in [100.0f32, 800.0, 1000.0, 1250.0, 8000.0] {
        let mut lr = LinkwitzRileyLR4Crossover::new();
        lr.set_coeff(1000.0, 1.0 / sr);
        let g = sine_gain(sr, f, |x| {
            let (l, _, h, _) = lr.step(x, x);
            l + h
        });
        assert!(db(g).abs() < 0.05, "{f}: {}", db(g));
    }
    let mut lr = LinkwitzRileyLR4Crossover::new();
    lr.set_coeff(1000.0, 1.0 / sr);
    let g = sine_gain(sr, 1000.0, |x| lr.step(x, x).0);
    assert!(
        (db(g) + 6.02).abs() < 0.1,
        "LR4 -6 dB at crossover: {}",
        db(g)
    );
}

#[test]
fn halfrate_round_trip_keeps_passband_and_kills_images() {
    for m in 1..=6usize {
        for steep in [false, true] {
            let mut up = HalfRateFilter::new(m, steep);
            let mut down = HalfRateFilter::new(m, steep);
            let n = 8192;
            let w = 2.0 * core::f32::consts::PI * 1000.0 / 48000.0;
            let x: Vec<f32> = (0..n).map(|i| (w * i as f32).sin()).collect();
            let mut y = vec![0.0f32; n];
            for b in 0..n / 32 {
                let s = b * 32..(b + 1) * 32;
                let (mut ul, mut ur) = ([0.0f32; 64], [0.0f32; 64]);
                up.process_block_u2_fullscale(&x[s.clone()], &x[s.clone()], &mut ul, &mut ur, 64);
                let (mut dl, mut dr) = ([0.0f32; 32], [0.0f32; 32]);
                down.process_block_d2(&mut ul, &mut ur, 64, Some((&mut dl, &mut dr)));
                y[s].copy_from_slice(&dl);
            }
            let peak = y[n / 2..].iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(
                (peak - 1.0).abs() < 0.02,
                "M{m} steep {steep}: round trip peak {peak}"
            );
        }
    }
}

#[test]
fn biquad_lowpass_passes_dc_and_cuts_highs() {
    let mut bq = BiquadFilter::new();
    let w = 2.0 * core::f64::consts::PI * 1000.0 / 48000.0;
    bq.coeff_lp(w, 0.707);
    bq.coeff_instantize();
    let lo = sine_gain(48000.0, 50.0, |x| bq.process_sample(x));
    let mut bq = BiquadFilter::new();
    bq.coeff_lp(w, 0.707);
    bq.coeff_instantize();
    let hi = sine_gain(48000.0, 16000.0, |x| bq.process_sample(x));
    assert!(
        db(lo).abs() < 0.1 && db(hi) < -40.0,
        "{} {}",
        db(lo),
        db(hi)
    );
}

#[test]
fn tilt_eq_tilts() {
    let sr = 48000.0f32;
    let mut low = 0.0;
    let mut high = 0.0;
    for (f, out) in [(100.0f32, &mut low), (10000.0, &mut high)] {
        let mut t = CytomicTilt::new();
        t.set_coeff(1000.0, 0.3, 1.0 / sr, 10f32.powf(6.0 * 0.5 / 20.0));
        *out = db(sine_gain(sr, f, |x| {
            let (mut l, mut r) = (x, x);
            t.step(&mut l, &mut r);
            l
        }));
    }
    assert!(high - low > 5.0, "tilt {low} -> {high}");
}

struct Host;
impl TiltNoiseHost for Host {
    fn db_to_linear(&self, db: f32) -> f32 {
        10f32.powf(db / 20.0)
    }
    fn sample_rate_inv(&self) -> f64 {
        1.0 / 48000.0
    }
}

#[test]
fn tilt_noise_is_finite_and_changes_spectrum() {
    // Energy of first differences over energy: a high-tilted noise has relatively more.
    let mut ratios = Vec::new();
    for gain in [-6.0f32, 6.0] {
        let mut f = FastTiltNoiseFilter::new();
        let mut seed = 99u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let start: [f32; 11] = core::array::from_fn(|_| rnd());
        f.init(&Host, &start, gain);
        let mut prev = 0.0f32;
        let (mut e, mut d) = (0.0f64, 0.0f64);
        for _ in 0..48000 {
            let mut v = rnd();
            f.step(&mut v);
            assert!(v.is_finite());
            e += (v * v) as f64;
            d += ((v - prev) * (v - prev)) as f64;
            prev = v;
        }
        ratios.push(d / e);
    }
    assert!(ratios[1] > ratios[0] * 2.0, "{ratios:?}");
}
