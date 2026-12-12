// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the ChowDSP effect ports (Surge XT `chowdsp/`, GPL-3.0-or-later; Jatin Chowdhury).
extern crate std;
use super::*;
use crate::spring_reverb_effect::SPRING_REVERB_KNOCK;
use crate::tape_effect::*;
use alloc::string::String;
use alloc::vec::Vec;
use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::fx::FxCtx;
use symp_riptide_core::params::{FxParams, PData};
use symp_riptide_core::Ct;

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];

fn make_params(t: FxType) -> [Parameter; N_FX_PARAMS] {
    let mut p: [Parameter; N_FX_PARAMS] = core::array::from_fn(|i| {
        Parameter::new(
            "fx",
            String::from("fx"),
            i as i32,
            i as i32,
            0,
            Ct::none,
            true,
        )
    });
    assert!(init_ctrltypes(t, &mut p));
    assert!(init_default_values(t, &mut p));
    p
}

fn values_of(p: &[Parameter; N_FX_PARAMS]) -> [PData; N_FX_PARAMS] {
    core::array::from_fn(|i| p[i].val)
}

struct Rig {
    storage: Box<Storage>,
    params: [Parameter; N_FX_PARAMS],
    fx: Box<dyn Effect>,
}

impl Rig {
    fn new(t: FxType, sr: f32) -> Self {
        let storage = Storage::new(sr);
        let params = make_params(t);
        let mut fx = spawn(t, &storage).expect("owned type");
        let vals = values_of(&params);
        let ctx = FxCtx {
            storage: &storage,
            fx: FxParams {
                params: &params,
                values: &vals,
            },
        };
        fx.init(&ctx);
        Rig {
            storage,
            params,
            fx,
        }
    }

    fn run(&mut self, input: &dyn Fn(usize) -> f32, blocks: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(blocks * BLOCK_SIZE * 2);
        let vals = values_of(&self.params);
        for b in 0..blocks {
            let mut l = [0.0f32; BLOCK_SIZE];
            let mut r = [0.0f32; BLOCK_SIZE];
            for i in 0..BLOCK_SIZE {
                let n = b * BLOCK_SIZE + i;
                l[i] = input(n);
                r[i] = input(n + 7) * 0.8;
            }
            let ctx = FxCtx {
                storage: &self.storage,
                fx: FxParams {
                    params: &self.params,
                    values: &vals,
                },
            };
            self.fx.process(&ctx, &mut l, &mut r);
            out.extend_from_slice(&l);
            out.extend_from_slice(&r);
        }
        out
    }
}

fn sine(sr: f32, hz: f32, amp: f32) -> impl Fn(usize) -> f32 {
    move |n| amp * (2.0 * core::f32::consts::PI * hz * n as f32 / sr).sin()
}

fn assert_sane(out: &[f32], bound: f32, what: &str) {
    for (i, x) in out.iter().enumerate() {
        assert!(x.is_finite(), "{what}: non-finite at {i}: {x}");
        assert!(x.abs() <= bound, "{what}: |{x}| > {bound} at {i}");
    }
}

fn peak(out: &[f32]) -> f32 {
    out.iter().fold(0.0f32, |a, x| a.max(x.abs()))
}

#[test]
fn api_ownership() {
    let storage = Storage::new(48000.0);
    for t in OWNED_TYPES {
        assert!(spawn(t, &storage).is_some());
        assert!(effect_name(t).is_some());
        assert!(group_labels(t).is_some());
        let mut p = make_params(t);
        assert!(handle_streaming_mismatches(t, &mut p, 10, 24));
    }
    let mut p = make_params(FxType::Tape);
    assert!(!init_ctrltypes(FxType::Delay, &mut p));
    assert!(!init_default_values(FxType::Delay, &mut p));
    assert!(!handle_streaming_mismatches(FxType::Delay, &mut p, 1, 2));
    assert!(spawn(FxType::Delay, &storage).is_none());
}

#[test]
fn labels_and_defaults() {
    let p = make_params(FxType::Tape);
    assert_eq!(p[0].label, "Drive");
    assert_eq!(p[0].deform_type, 1);
    assert!(!p[0].deactivated && !p[4].deactivated && !p[8].deactivated);
    assert_eq!(p[5].val_min.f, 1.0);
    assert_eq!(p[11].val.f, 1.0);
    let p = make_params(FxType::SpringReverb);
    assert_eq!(p[3].label, "HF Damping");
    let p = make_params(FxType::Neuron);
    assert_eq!(p[5].val.f, 70.0);
    assert!(!p[8].deactivated);
    let p = make_params(FxType::Exciter);
    assert!((p[2].val_min.f - 5f32.log2() / 100f32.log2()).abs() < 1e-6);
    let p = make_params(FxType::Chow);
    assert_eq!(p[0].val.f, -24.0);
    for t in OWNED_TYPES {
        for x in make_params(t).iter() {
            assert!(!x.label.contains("Surge"));
        }
    }
}

#[test]
fn all_effects_sane_at_all_rates() {
    for t in OWNED_TYPES {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            let out = rig.run(&sine(sr, 220.0, 0.5), 400);
            assert_sane(&out, 8.0, effect_name(t).unwrap());
            assert!(peak(&out) > 1e-3, "{t:?} at {sr}: no output");
        }
    }
}

#[test]
fn silence_in_silence_out() {
    for t in OWNED_TYPES {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            if t == FxType::Tape {
                // degrade noise is off at depth 0; keep it that way for this test
                rig.params[TAPE_DEGRADE_DEPTH].val.f = 0.0;
            }
            let out = rig.run(&|_| 0.0, 200);
            assert_sane(&out, 1e-6, effect_name(t).unwrap());
        }
    }
}

#[test]
fn tails_decay() {
    for t in OWNED_TYPES {
        let sr = 48000.0;
        let mut rig = Rig::new(t, sr);
        rig.run(&sine(sr, 330.0, 0.5), 200);
        let tail = rig.run(&|_| 0.0, 4000); // ~2.7 s
        let last = &tail[tail.len() - 20 * BLOCK_SIZE * 2..];
        assert_sane(&tail, 8.0, effect_name(t).unwrap());
        assert!(
            peak(last) < 1e-3,
            "{t:?}: tail did not decay (peak {})",
            peak(last)
        );
    }
}

fn extremes(t: FxType) -> Vec<[Parameter; N_FX_PARAMS]> {
    let base = make_params(t);
    let mut lo = base.clone();
    let mut hi = base.clone();
    let mut beyond = base.clone();
    for i in 0..N_FX_PARAMS {
        if base[i].ctrltype == Ct::none {
            continue;
        }
        if base[i].ctrltype == Ct::fxlfowave {
            lo[i].val.i = 0;
            hi[i].val.i = 6;
            beyond[i].val.i = 3;
            continue;
        }
        if base[i].ctrltype == Ct::bool {
            lo[i].val.i = 0;
            hi[i].val.i = 1;
            beyond[i].val.i = 1;
            continue;
        }
        lo[i].val.f = base[i].val_min.f;
        hi[i].val.f = base[i].val_max.f;
        // modulation can push values past the range (output-gain dB params excepted: +48 dB of
        // gain is just loud, not a stability question)
        beyond[i].val.f = if base[i].ctrltype == Ct::decibel_narrow {
            base[i].val_max.f
        } else {
            base[i].val_max.f + (base[i].val_max.f - base[i].val_min.f)
        };
    }
    alloc::vec![lo, hi, beyond]
}

#[test]
fn parameter_extremes() {
    for t in OWNED_TYPES {
        for sr in SRS {
            for (k, params) in extremes(t).into_iter().enumerate() {
                let mut rig = Rig::new(t, sr);
                rig.params = params;
                let out = rig.run(&sine(sr, 110.0, 1.0), 150);
                // Neuron at max makeup (~13.8x), +24 dB width and +24 dB gain legitimately
                // reaches a few hundred; the bound only catches blow-ups
                assert_sane(&out, 1024.0, &alloc::format!("{t:?} extreme {k} @ {sr}"));
                let loud = rig.run(&|n| if n % 64 < 32 { 4.0 } else { -4.0 }, 40);
                // the Exciter's diode rectifier is exp() of the signal, as upstream: +12 dBFS at
                // full drive gives large (finite) output, so only finiteness is checked there
                let bound = if t == FxType::Exciter {
                    f32::MAX
                } else {
                    4096.0
                };
                assert_sane(
                    &loud,
                    bound,
                    &alloc::format!("{t:?} extreme {k} loud @ {sr}"),
                );
            }
        }
    }
}

#[test]
fn tape_solvers_and_deactivation() {
    for sr in SRS {
        for solver in 0..4 {
            for drive in [0.0, 0.85, 1.0] {
                let mut rig = Rig::new(FxType::Tape, sr);
                rig.params[TAPE_DRIVE].deform_type = solver;
                rig.params[TAPE_DRIVE].val.f = drive;
                rig.params[TAPE_SATURATION].val.f = 1.0;
                rig.params[TAPE_DEGRADE_DEPTH].val.f = 0.7;
                rig.params[TAPE_DEGRADE_AMOUNT].val.f = 0.8;
                rig.params[TAPE_DEGRADE_VARIANCE].val.f = 0.5;
                let out = rig.run(&sine(sr, 440.0, 0.9), 200);
                assert_sane(
                    &out,
                    8.0,
                    &alloc::format!("tape solver {solver} drive {drive} @ {sr}"),
                );
                assert!(peak(&out) > 1e-2);
            }
        }
        // every section off: a dry passthrough at mix 1
        let mut rig = Rig::new(FxType::Tape, sr);
        for i in [TAPE_DRIVE, TAPE_SPEED, TAPE_DEGRADE_DEPTH] {
            rig.params[i].deactivated = true;
        }
        let input = sine(sr, 440.0, 0.5);
        let out = rig.run(&input, 20);
        for b in 0..20 {
            for i in 0..BLOCK_SIZE {
                let n = b * BLOCK_SIZE + i;
                assert!((out[b * 2 * BLOCK_SIZE + i] - input(n)).abs() < 1e-6);
            }
        }
    }
    assert_eq!(
        tape_effect::dynamic_deactivation_driver(TAPE_GAP),
        Some(TAPE_SPEED)
    );
    assert_eq!(tape_effect::dynamic_deactivation_driver(TAPE_MIX), None);
}

#[test]
fn neuron_lfo_deactivated_and_tempo_sync() {
    for sr in SRS {
        let mut rig = Rig::new(FxType::Neuron, sr);
        rig.params[neuron::NEURON_LFO_DEPTH].val.f = 1.0;
        rig.params[neuron::NEURON_LFO_RATE].deactivated = true;
        let out = rig.run(&sine(sr, 220.0, 0.5), 200);
        assert_sane(&out, 8.0, "neuron deactivated lfo");
        let mut rig = Rig::new(FxType::Neuron, sr);
        rig.params[neuron::NEURON_LFO_DEPTH].val.f = 1.0;
        rig.params[neuron::NEURON_LFO_RATE].temposync = true;
        for w in 0..7 {
            rig.params[neuron::NEURON_LFO_WAVE].val.i = w;
            let out = rig.run(&sine(sr, 220.0, 0.5), 60);
            assert_sane(&out, 8.0, "neuron lfo waves");
        }
    }
}

#[test]
fn spring_knock_and_suspend() {
    let sr = 48000.0;
    let mut rig = Rig::new(FxType::SpringReverb, sr);
    rig.params[SPRING_REVERB_KNOCK].val.f = 1.0;
    let out = rig.run(&|_| 0.0, 100);
    assert_sane(&out, 8.0, "spring knock");
    assert!(peak(&out) > 1e-3, "knock produced nothing");
    rig.params[SPRING_REVERB_KNOCK].val.f = 0.0;
    rig.run(&|_| 0.0, 10);
    rig.params[SPRING_REVERB_KNOCK].val.f = 1.0;
    let again = rig.run(&|_| 0.0, 10);
    assert!(peak(&again) > 1e-4, "knock did not retrigger");

    // suspend -> silence after reset for the effects that reinit in suspend()
    for t in OWNED_TYPES {
        let mut rig = Rig::new(t, sr);
        rig.run(&sine(sr, 330.0, 0.5), 50);
        rig.fx.suspend();
        if t == FxType::Tape {
            continue; // Tape's suspend() is empty upstream; it keeps its state
        }
        let out = rig.run(&|_| 0.0, 20);
        assert!(
            peak(&out) < 1e-6,
            "{t:?}: state left after suspend ({})",
            peak(&out)
        );
    }
}

#[test]
fn chow_flip_and_thresholds() {
    let sr = 48000.0;
    let mut a = Rig::new(FxType::Chow, sr);
    let mut b = Rig::new(FxType::Chow, sr);
    b.params[chow::CHOW_FLIP].val.i = 1;
    let oa = a.run(&sine(sr, 100.0, 0.9), 100);
    let ob = b.run(&sine(sr, 100.0, 0.9), 100);
    assert!(oa.iter().zip(ob.iter()).any(|(x, y)| (x - y).abs() > 1e-3));
}

#[test]
fn sample_rate_reset_keeps_working() {
    let mut rig = Rig::new(FxType::Tape, 44100.0);
    rig.run(&sine(44100.0, 220.0, 0.5), 20);
    rig.storage.set_samplerate(96000.0);
    let vals = values_of(&rig.params);
    let ctx = FxCtx {
        storage: &rig.storage,
        fx: FxParams {
            params: &rig.params,
            values: &vals,
        },
    };
    rig.fx.sample_rate_reset(&ctx);
    let out = rig.run(&sine(96000.0, 220.0, 0.5), 100);
    assert_sane(&out, 8.0, "tape after sr reset");
}

/// Compares against the upstream C++ run by the reference harness in
/// `/private/tmp/claude-501/riptide-ref/fx-chow/` (set `FX_CHOW_REF_DIR` to its `out/`).
#[test]
#[ignore]
fn compare_with_cpp_reference() {
    let dir = match std::env::var("FX_CHOW_REF_DIR") {
        Ok(d) => d,
        Err(_) => return,
    };
    type Ov = (usize, f32, i32, bool);
    let o = |i: usize, f: f32| -> Ov { (i, f, 0, false) };
    let oi = |i: usize, v: i32| -> Ov { (i, 0.0, v, true) };
    let mut cases: Vec<(FxType, String, String, Vec<Ov>, Vec<usize>, i32)> = Vec::new();
    cases.push((
        FxType::Chow,
        "chow".into(),
        "def".into(),
        alloc::vec![],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::Chow,
        "chow".into(),
        "flip".into(),
        alloc::vec![o(0, -40.0), o(1, 4.0), oi(2, 1), o(3, 0.6)],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::Exciter,
        "exciter".into(),
        "def".into(),
        alloc::vec![],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::Exciter,
        "exciter".into(),
        "hot".into(),
        alloc::vec![o(0, 1.0), o(1, 0.9), o(2, 0.2), o(3, 0.8), o(4, 1.0)],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::Neuron,
        "neuron".into(),
        "def".into(),
        alloc::vec![],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::Neuron,
        "neuron".into(),
        "hot".into(),
        alloc::vec![
            o(0, 18.0),
            o(1, 0.8),
            o(2, 0.9),
            o(4, 0.3),
            o(5, 30.0),
            o(6, 3.0),
            o(10, 6.0),
            o(11, -3.0)
        ],
        alloc::vec![],
        -1,
    ));
    for s in 0..4 {
        let name = alloc::format!("tape_rk{s}");
        cases.push((
            FxType::Tape,
            name.clone(),
            "def".into(),
            alloc::vec![],
            alloc::vec![8],
            s,
        ));
        cases.push((
            FxType::Tape,
            name,
            "hot".into(),
            alloc::vec![
                o(0, 1.0),
                o(1, 0.9),
                o(2, 0.2),
                o(3, 0.5),
                o(4, 7.0),
                o(5, 20.0),
                o(6, 3.0),
                o(7, 10.0),
                o(11, 0.7)
            ],
            alloc::vec![8],
            s,
        ));
    }
    cases.push((
        FxType::SpringReverb,
        "spring".into(),
        "def".into(),
        alloc::vec![],
        alloc::vec![],
        -1,
    ));
    cases.push((
        FxType::SpringReverb,
        "spring".into(),
        "big".into(),
        alloc::vec![
            o(0, 1.0),
            o(1, 1.0),
            o(2, 0.3),
            o(3, 0.1),
            o(4, 0.9),
            o(7, 1.0)
        ],
        alloc::vec![],
        -1,
    ));
    let blocks = 600;
    for sr in SRS {
        for (t, name, case, ov, deact, deform) in cases.iter() {
            let path = alloc::format!("{dir}/{name}_{case}_{}.f32", sr as i32);
            let bytes = std::fs::read(&path).expect(&path);
            let refv: Vec<f32> = bytes
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            let storage = Storage::new(sr);
            let mut params = make_params(*t);
            for &(i, f, v, is_int) in ov {
                if is_int {
                    params[i].val.i = v;
                } else {
                    params[i].val.f = f;
                }
            }
            for &d in deact {
                params[d].deactivated = true;
            }
            if *deform >= 0 {
                params[0].deform_type = *deform;
            }
            let mut fx = spawn(*t, &storage).unwrap();
            let vals = values_of(&params);
            let ctx = FxCtx {
                storage: &storage,
                fx: FxParams {
                    params: &params,
                    values: &vals,
                },
            };
            fx.init(&ctx);
            let half = blocks * BLOCK_SIZE / 2;
            let input = |n: usize| {
                if n < half {
                    0.5 * (2.0 * core::f32::consts::PI * 220.0 * n as f32 / sr).sin()
                } else {
                    0.0
                }
            };
            let mut max_err = 0.0f32;
            let mut max_ref = 0.0f32;
            for b in 0..blocks {
                let mut l = [0.0f32; BLOCK_SIZE];
                let mut r = [0.0f32; BLOCK_SIZE];
                for i in 0..BLOCK_SIZE {
                    let n = b * BLOCK_SIZE + i;
                    l[i] = input(n);
                    r[i] = input(n + 7) * 0.8;
                }
                fx.process(&ctx, &mut l, &mut r);
                let base = b * 2 * BLOCK_SIZE;
                for i in 0..BLOCK_SIZE {
                    max_err = max_err
                        .max((l[i] - refv[base + i]).abs())
                        .max((r[i] - refv[base + BLOCK_SIZE + i]).abs());
                    max_ref = max_ref.max(refv[base + i].abs());
                }
            }
            std::println!(
                "REF {name:10} {case:5} {:6}: max abs err {max_err:.3e} (ref peak {max_ref:.3})",
                sr as i32
            );
        }
    }
}
