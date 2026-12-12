//! Numeric checks only; nothing is played.
use symp_mutable::elements::rms;
use symp_mutable::{Patch, Voice};

fn render(v: &mut Voice, p: &Patch, note: f32, gate_secs: f32, total: f32) -> (Vec<f32>, Vec<f32>) {
    let fs = v.sample_rate();
    let n = (total * fs) as usize;
    let g = (gate_secs * fs) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let mut i = 0;
    while i < n {
        let len = 64.min(n - i);
        v.render(p, note, 0.8, i < g, &mut l[i..i + len], &mut r[i..i + len]);
        i += len;
    }
    (l, r)
}

/// Strongest spectral peak between 50 Hz and 2 kHz by a direct DFT scan (1 Hz steps).
fn peak_hz(x: &[f32], fs: f32) -> f32 {
    let mut best = (0.0, 0.0f32);
    let mut f = 50.0;
    while f < 2000.0 {
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (k, v) in x.iter().enumerate() {
            re += v * (w * k as f32).cos();
            im += v * (w * k as f32).sin();
        }
        let m = re * re + im * im;
        if m > best.1 {
            best = (f, m);
        }
        f += 1.0;
    }
    best.0
}

#[test]
fn struck_string_geometry_rings_at_pitch_and_decays() {
    for fs in [44_100.0f32, 48_000.0, 96_000.0] {
        let mut v = Voice::new(fs, 1);
        // Geometry 0.25..0.3 gives zero stiffness: a harmonic, string-like mode series.
        let p = Patch { resonator_geometry: 0.27, resonator_damping: 0.4, ..Patch::default() };
        let (l, r) = render(&mut v, &p, 57.0, 0.05, 2.0);
        assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 1.0));
        let early = &l[(0.05 * fs) as usize..(0.3 * fs) as usize];
        assert!(rms(early) > 1e-3, "silent at {fs}: {}", rms(early));
        let f = peak_hz(&early[..4096.min(early.len())], fs);
        assert!((f - 220.0).abs() < 6.0, "peak {f} Hz at {fs}");
        let late = &l[(1.7 * fs) as usize..];
        assert!(rms(late) < rms(early) * 0.5, "no decay at {fs}");
    }
}

#[test]
fn bow_sustains_while_gate_is_held() {
    let fs = 48_000.0;
    let mut v = Voice::new(fs, 2);
    let p = Patch {
        exciter_envelope_shape: 0.9,
        exciter_bow_level: 1.0,
        exciter_strike_level: 0.0,
        resonator_geometry: 0.27,
        resonator_damping: 0.6,
        ..Patch::default()
    };
    let (l, _) = render(&mut v, &p, 52.0, 2.0, 2.5);
    let mid = rms(&l[(1.0 * fs) as usize..(1.5 * fs) as usize]);
    let after = rms(&l[(2.4 * fs) as usize..]);
    assert!(mid > 1e-3, "bow silent: {mid}");
    assert!(after < mid, "bow does not stop: {after} vs {mid}");
}

#[test]
fn blow_into_tube_makes_sound() {
    let fs = 48_000.0;
    let mut v = Voice::new(fs, 3);
    let p = Patch {
        exciter_envelope_shape: 0.9,
        exciter_blow_level: 1.0,
        exciter_strike_level: 0.0,
        ..Patch::default()
    };
    let (l, r) = render(&mut v, &p, 60.0, 1.0, 1.0);
    assert!(rms(&l[24_000..]) > 1e-3 && rms(&r[24_000..]) > 1e-3);
}

#[test]
fn same_seed_same_audio() {
    let run = || {
        let mut v = Voice::new(48_000.0, 9);
        let p = Patch { exciter_strike_meta: 0.95, ..Patch::default() }; // particles
        render(&mut v, &p, 64.0, 0.5, 0.6).0
    };
    assert_eq!(run(), run());
}
