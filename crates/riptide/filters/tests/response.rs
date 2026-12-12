// SPDX-License-Identifier: GPL-3.0-or-later
//! Frequency-response and robustness tests for every filter type and subtype at 44.1, 48 and
//! 96 kHz: cutoff position and tracking, resonance peak, notch depth, allpass flatness, no
//! NaN/inf, bounded output, silence in gives silence out, parameter extremes.
mod common;
use common::*;
use symp_riptide_filters::{BasicTuningProvider, FilterType, FilterUnit};

const RATES: [f32; 3] = [44100.0, 48000.0, 96000.0];
const FC: f32 = 1000.0;
const AMP: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Lp,
    Hp,
    Bp,
    Notch,
    Ap,
    Other,
}

fn kind(ty: FilterType, sub: i32) -> Kind {
    use FilterType::*;
    match ty {
        CytomicSvf => match sub {
            0 => Kind::Lp,
            1 => Kind::Hp,
            2 => Kind::Bp,
            3 => Kind::Notch,
            5 => Kind::Ap,
            _ => Kind::Other,
        },
        ObxdXpander => match sub {
            0..=3 => Kind::Lp,
            4..=6 => Kind::Hp,
            7 | 8 => Kind::Bp,
            9 => Kind::Notch,
            _ => Kind::Other,
        },
        TriPole | CombPos | CombNeg | SNH | CytomicCascadePk => Kind::Other,
        _ => {
            let n = ty.name();
            if n.starts_with("LP") {
                Kind::Lp
            } else if n.starts_with("HP") {
                Kind::Hp
            } else if n.starts_with("BP") {
                Kind::Bp
            } else if n.starts_with("N ") {
                Kind::Notch
            } else if n.ends_with("AP") || n.ends_with("Allpass") {
                Kind::Ap
            } else {
                Kind::Other
            }
        }
    }
}

fn all_configs() -> Vec<(FilterType, i32)> {
    let mut v = Vec::new();
    for ty in FilterType::ALL {
        if ty == FilterType::None {
            continue;
        }
        for sub in 0..ty.subtype_count().max(1) {
            v.push((ty, sub));
        }
    }
    v
}

#[test]
fn every_type_has_a_kernel() {
    assert!(symp_riptide_filters::get_filter_unit(FilterType::None, 0).is_none());
    for (ty, sub) in all_configs() {
        assert!(
            symp_riptide_filters::get_filter_unit(ty, sub).is_some(),
            "{ty:?} s{sub}"
        );
    }
}

#[test]
fn frequency_response_shape() {
    let mut failures = Vec::new();
    for sr in RATES {
        for (ty, sub) in all_configs() {
            let k = kind(ty, sub);
            if k == Kind::Other {
                continue;
            }
            let g = |reso: f32, f: f32| gain_db(ty, sub, sr, FC, reso, f, AMP);
            let (lo, mid, hi) = (g(0.0, FC / 8.0), g(0.0, FC), g(0.0, FC * 8.0));
            let ok = match k {
                Kind::Lp => lo - hi >= 15.0,
                Kind::Hp => hi - lo >= 15.0,
                Kind::Bp => {
                    let (rl, rm, rh) = (g(0.9, FC / 8.0), g(0.9, FC), g(0.9, FC * 8.0));
                    rm >= rl.max(rh) + 5.0
                }
                Kind::Notch => mid <= lo.min(hi) - 20.0,
                // the saturating warp allpasses dip a little at low frequencies (upstream behaviour)
                Kind::Ap => lo.abs() < 3.0 && mid.abs() < 3.0 && hi.abs() < 3.0,
                Kind::Other => true,
            };
            if !ok {
                failures.push(format!(
                    "{sr} {ty:?} s{sub} {k:?}: {lo:.1} {mid:.1} {hi:.1}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "shape failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn cutoff_tracks_and_resonance_peaks() {
    let mut failures = Vec::new();
    for sr in RATES {
        for (ty, sub) in all_configs() {
            let k = kind(ty, sub);
            if !matches!(k, Kind::Lp | Kind::Hp | Kind::Bp) {
                continue;
            }
            // cutoff tracking: a 2 kHz probe through a 500 Hz vs a 4 kHz cutoff
            let at_low = gain_db(ty, sub, sr, 500.0, 0.0, 2000.0, AMP);
            let at_high = gain_db(ty, sub, sr, 4000.0, 0.0, 2000.0, AMP);
            let tracks = match k {
                Kind::Lp => at_high - at_low >= 6.0,
                Kind::Hp => at_low - at_high >= 6.0,
                _ => true,
            };
            // resonance: more gain at the cutoff with resonance up
            let r0 = gain_db(ty, sub, sr, FC, 0.0, FC, AMP);
            let r9 = gain_db(ty, sub, sr, FC, 0.9, FC, AMP);
            // K35 "Extreme" saturation is already at its limit with resonance 0 (upstream)
            let peaks =
                r9 >= r0 + 3.0 || (matches!(ty, FilterType::K35Lp | FilterType::K35Hp) && sub == 4);
            if !tracks || !peaks {
                failures.push(format!(
                    "{sr} {ty:?} s{sub}: track {at_low:.1}->{at_high:.1}, reso {r0:.1}->{r9:.1}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "tracking/resonance failures:\n{}",
        failures.join("\n")
    );
}

/// Noise burst, then silence; returns (all finite, peak, rms of the last 1024 samples).
fn burst_then_silence(
    u: &mut FilterUnit,
    cutoff: f32,
    reso: f32,
    amp: f32,
    n: usize,
) -> (bool, f32, f32) {
    let p = BasicTuningProvider;
    let mut seed = 0x1234_5678u32;
    let mut finite = true;
    let mut peak = 0.0f32;
    let mut tail = Vec::new();
    let mut i = 0;
    while i < n {
        u.begin_block(&p, cutoff, reso, false, 0.5, 0.5, 0.0);
        for _ in 0..BLOCK {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
            let x = if i < n / 4 { amp * noise } else { 0.0 };
            let y = u.process(0, x);
            finite &= y.is_finite();
            peak = peak.max(y.abs());
            if i >= n - 1024 {
                tail.push(y);
            }
            i += 1;
        }
        u.end_block();
    }
    let rms = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt();
    (finite, peak, rms)
}

/// Cutoffs span Surge's -60..+70 semitone range. Like upstream, the SVF-based legacy
/// subtypes, notches and the allpass produce NaN when the cutoff is at or above Nyquist of the
/// rate they run at (upstream: Surge always runs them at the 2x oversampled rate, where +70
/// semitones, 25.1 kHz, is below Nyquist), so the top cutoff is only used at oversampled rates.
#[test]
fn extremes_are_finite_and_bounded() {
    let mut failures = Vec::new();
    for sr in [44100.0f32, 48000.0, 88200.0, 96000.0, 192000.0] {
        let top = if sr >= 88200.0 { 70.0f32 } else { 60.0 };
        for (ty, sub) in all_configs() {
            for comp in [false, true] {
                for cutoff in [-60.0f32, -12.0, 30.0, top] {
                    for reso in [0.0f32, 1.0] {
                        for amp in [1e-20f32, 1.0, 100.0] {
                            let mut u = FilterUnit::new_extended(sr, BLOCK as i32);
                            u.set_type_compensated(ty, sub, comp);
                            let (finite, peak, _) =
                                burst_then_silence(&mut u, cutoff, reso, amp, 4096);
                            if !finite || peak > 1e4 * amp.max(1.0) {
                                failures.push(format!(
                                    "{sr} {ty:?} s{sub} comp{comp} cut{cutoff} res{reso} amp{amp}: finite {finite} peak {peak:e}"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} extreme failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn silence_in_silence_out() {
    let p = BasicTuningProvider;
    for sr in RATES {
        for (ty, sub) in all_configs() {
            let mut u = FilterUnit::new_extended(sr, BLOCK as i32);
            u.set_type(ty, sub);
            for _ in 0..64 {
                u.begin_block(&p, 10.0, 0.7, false, 0.5, 0.5, 0.0);
                for _ in 0..BLOCK {
                    let y = u.process(0, 0.0);
                    assert!(y == 0.0, "{sr} {ty:?} s{sub}: {y} from silence");
                }
                u.end_block();
            }
        }
    }
}

#[test]
fn tails_decay_at_moderate_resonance() {
    let mut failures = Vec::new();
    for sr in RATES {
        for (ty, sub) in all_configs() {
            let mut u = FilterUnit::new_extended(sr, BLOCK as i32);
            u.set_type(ty, sub);
            let (finite, peak, tail_rms) = burst_then_silence(&mut u, 10.0, 0.3, 0.5, sr as usize);
            // Tri-pole (non-"low" stages) and K35 "Extreme" keep ringing on their own, as
            // upstream does; they only have to stay finite and bounded.
            let self_osc = (ty == FilterType::TriPole)
                || (matches!(ty, FilterType::K35Lp | FilterType::K35Hp) && sub == 4);
            if !finite || peak > 10.0 || (!self_osc && tail_rms > 1e-3 * peak.max(1e-3)) {
                failures.push(format!(
                    "{sr} {ty:?} s{sub}: peak {peak:e} tail {tail_rms:e}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "tail failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn reset_on_type_change_clears_state() {
    let p = BasicTuningProvider;
    let mut u = FilterUnit::new_extended(48000.0, BLOCK as i32);
    u.set_type(FilterType::CombPos, 0);
    let (_, _, _) = burst_then_silence(&mut u, 0.0, 0.9, 1.0, 2048);
    u.set_type(FilterType::Lp24, 0);
    u.begin_block(&p, 0.0, 0.5, false, 0.0, 0.0, 0.0);
    for _ in 0..BLOCK {
        assert_eq!(u.process(0, 0.0), 0.0);
    }
}
