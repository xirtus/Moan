// SPDX-License-Identifier: GPL-3.0-or-later
//! Robustness tests for all 45 waveshaper types.
use symp_riptide_filters::waveshapers::{
    get_waveshaper, initialize_waveshaper_register, prepare_tables, WaveshaperState,
    WaveshaperUnit, N_WS_TYPES, WST_NAMES,
};

#[test]
fn dispatch_covers_every_type() {
    assert!(get_waveshaper(0).is_none());
    assert!(get_waveshaper(-1).is_none());
    assert!(get_waveshaper(N_WS_TYPES as i32).is_none());
    for t in 1..N_WS_TYPES as i32 {
        assert!(get_waveshaper(t).is_some(), "{}", WST_NAMES[t as usize]);
    }
    assert_eq!(WST_NAMES.len(), 45);
}

/// Finite for every input and drive. Bounded for sane levels (|x| <= 10, drive <= 64); like
/// upstream, Asymmetric, Sine, Digital, Linear Fold and Sine Fold are not bounded for huge
/// inputs (they scale with x * drive), which `compare_waveshapers_extremes_with_cpp` checks
/// bit-for-bit against the C++.
#[test]
fn finite_and_bounded_over_extremes() {
    prepare_tables();
    let mut failures = Vec::new();
    for t in 1..N_WS_TYPES as i32 {
        let f = get_waveshaper(t).unwrap();
        for drive in [0.0f32, 0.01, 1.0, 8.0, 64.0, 1000.0] {
            for amp in [0.0f32, 1e-30, 0.5, 1.0, 10.0, 1e4, 1e8] {
                let mut s = WaveshaperState::default();
                initialize_waveshaper_register(t, &mut s.r);
                let mut peak = 0.0f32;
                let mut finite = true;
                for i in 0..4096 {
                    if i % 32 == 0 {
                        s.init = true;
                    }
                    let x = amp * ((i as f32) * 0.05).sin() + if i % 97 == 0 { amp } else { 0.0 };
                    let y = f(&mut s, x, drive);
                    finite &= y.is_finite();
                    peak = peak.max(y.abs());
                }
                if !finite || (amp <= 10.0 && drive <= 64.0 && peak > 64.0) {
                    failures.push(format!(
                        "{} drive {drive} amp {amp}: finite {finite} peak {peak}",
                        WST_NAMES[t as usize]
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn silence_gives_settled_output() {
    // Zero in: every shaper settles (DC blockers and ADAA states included) toward a constant
    // below 1 (the even-harmonic shapers start from T_n(0) != 0 and decay through their DC
    // blocker).
    for t in 1..N_WS_TYPES as i32 {
        let f = get_waveshaper(t).unwrap();
        let mut s = WaveshaperState::default();
        initialize_waveshaper_register(t, &mut s.r);
        let mut last = 0.0f32;
        let mut prev = 0.0f32;
        for i in 0..8192 {
            if i % 32 == 0 {
                s.init = true;
            }
            prev = last;
            last = f(&mut s, 0.0, 1.0);
            assert!(last.is_finite());
        }
        assert!(
            (last - prev).abs() < 1e-4,
            "{}: not settled {prev} -> {last}",
            WST_NAMES[t as usize]
        );
        assert!(last.abs() < 1.0, "{}: {last}", WST_NAMES[t as usize]);
    }
}

#[test]
fn unit_drive_ramps_to_target_over_a_block() {
    let f = get_waveshaper(3).unwrap();
    let mut u = WaveshaperUnit::default();
    u.begin_block(2.0, 1.0 / 32.0);
    assert!(u.state.init);
    for _ in 0..32 {
        assert!(u.process(f, 0.1).is_finite());
    }
    assert!((u.drive - 2.0).abs() < 1e-5, "{}", u.drive);
    u.begin_block(0.5, 1.0 / 32.0);
    assert_eq!(u.drive, 2.0);
    for _ in 0..32 {
        u.process(f, 0.1);
    }
    assert!((u.drive - 0.5).abs() < 1e-5, "{}", u.drive);
}
