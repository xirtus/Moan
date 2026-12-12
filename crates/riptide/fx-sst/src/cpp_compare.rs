// SPDX-License-Identifier: GPL-3.0-or-later
//! Comparison against the upstream C++ (sst-effects, header-only, built with clang++
//! `-ffp-contract=off` against libs/simde). Needs the reference harness built at
//! `/private/tmp/claude-501/riptide-ref/fx-sst/harness`; run with
//! `cargo test -p symp-riptide-fx-sst --release -- --ignored cpp_ --nocapture`.
extern crate std;
use super::tests::{make_params, Rig};
use super::*;
use alloc::string::String;
use alloc::vec::Vec;
use std::io::Write;
use symp_riptide_core::consts::BLOCK_SIZE;

const DIR: &str = "/private/tmp/claude-501/riptide-ref/fx-sst";

fn write_tables(s: &Storage, path: &str) {
    let mut f = std::fs::File::create(path).unwrap();
    let hdr = [s.samplerate as f64, s.dsamplerate_inv];
    for h in hdr {
        f.write_all(&h.to_le_bytes()).unwrap();
    }
    for t in [
        &s.table_db[..],
        &s.table_pitch[..],
        &s.table_pitch_inv[..],
        &s.table_envrate_linear[..],
        &s.table_two_to_the[..],
        &s.table_two_to_the_minus[..],
    ] {
        for x in t {
            f.write_all(&x.to_le_bytes()).unwrap();
        }
    }
}

fn input(sr: f32, n: usize) -> (f32, f32) {
    let t = n as f64 / sr as f64;
    let tau = 2.0 * core::f64::consts::PI;
    let env = if n < (sr as usize) { 1.0 } else { 0.0 }; // 1 s of signal then a tail
    let l = env * (0.5 * (tau * 220.0 * t).sin() + 0.2 * (tau * 1375.0 * t).sin());
    let r = env * (0.4 * (tau * 330.0 * t).sin() + 0.2 * (tau * 2750.0 * t + 0.3).sin());
    (l as f32, r as f32)
}

pub struct Outcome {
    pub max_err: f32,
    pub peak: f32,
}

/// A parameter change applied before block `.0`: slot `.1` (int value; 100 + slot for a float
/// value) set to `.2`.
pub type Switch = (usize, usize, f32);

/// Both compare tests share the per-rate table dumps; run them one at a time.
static HARNESS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn compare(
    name: &str,
    tag: &str,
    t: FxType,
    sr: f32,
    blocks: usize,
    params: [Parameter; N_FX_PARAMS],
    switches: &[Switch],
) -> Outcome {
    let tag = alloc::format!("{tag}_{}", sr as u32);
    let tables = alloc::format!("{DIR}/tables_{}.bin", sr as u32);
    let scen = alloc::format!("{DIR}/{tag}.txt");
    let inp = alloc::format!("{DIR}/in_{}_{blocks}.bin", sr as u32);
    let outp = alloc::format!("{DIR}/{tag}.out");
    let storage = Storage::new(sr);
    write_tables(&storage, &tables);
    let mut s = String::new();
    s += &alloc::format!("{name} {blocks}\n");
    for p in params.iter() {
        s += &alloc::format!("{:.9e} ", p.val.f);
    }
    s += "\n";
    for p in params.iter() {
        s += &alloc::format!("{} ", p.val.i);
    }
    s += "\n";
    for p in params.iter() {
        s += &alloc::format!("{} ", p.deactivated as i32);
    }
    s += "\n";
    for p in params.iter() {
        s += &alloc::format!("{} ", p.deform_type);
    }
    s += "\n";
    for (b, i, v) in switches {
        s += &alloc::format!("switch {b} {i} {v:.9e}\n");
    }
    std::fs::write(&scen, s).unwrap();
    let mut buf = Vec::with_capacity(blocks * BLOCK_SIZE * 8);
    for n in 0..blocks * BLOCK_SIZE {
        let (l, r) = input(sr, n);
        buf.extend_from_slice(&l.to_le_bytes());
        buf.extend_from_slice(&r.to_le_bytes());
    }
    std::fs::write(&inp, buf).unwrap();
    let st = std::process::Command::new(alloc::format!("{DIR}/harness"))
        .args([&tables, &scen, &inp, &outp])
        .status()
        .expect("harness");
    assert!(st.success());
    let raw = std::fs::read(&outp).unwrap();
    let cpp: Vec<f32> = raw
        .chunks(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();

    let mut rig = Rig::with_params(t, sr, params);
    let (_, l, r) = rig.run_lr(&|n| input(sr, n).0, 0); // init only
    let _ = (l, r);
    let mut rust = Vec::with_capacity(blocks * BLOCK_SIZE * 2);
    for b in 0..blocks {
        for &(sb, i, v) in switches {
            if sb == b {
                if i >= 100 {
                    rig.params[i - 100].val.f = v;
                } else {
                    rig.params[i].val.i = v as i32;
                }
            }
        }
        let vals: [symp_riptide_core::params::PData; N_FX_PARAMS] =
            core::array::from_fn(|i| rig.params[i].val);
        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        for i in 0..BLOCK_SIZE {
            let (a, c) = input(sr, b * BLOCK_SIZE + i);
            l[i] = a;
            r[i] = c;
        }
        let ctx = symp_riptide_core::fx::FxCtx {
            storage: &rig.storage,
            fx: symp_riptide_core::params::FxParams {
                params: &rig.params,
                values: &vals,
            },
        };
        rig.fx.process(&ctx, &mut l, &mut r);
        for i in 0..BLOCK_SIZE {
            rust.push(l[i]);
            rust.push(r[i]);
        }
    }
    assert_eq!(rust.len(), cpp.len());
    let mut max_err = 0.0f32;
    let mut at = 0;
    let mut peak = 0.0f32;
    for i in 0..rust.len() {
        let e = (rust[i] - cpp[i]).abs();
        if !(e <= max_err) {
            max_err = e;
            at = i;
        }
        peak = peak.max(cpp[i].abs());
    }
    std::println!(
        "cpp-compare {tag:<28} max|err| {max_err:.3e} (peak {peak:.3}, rel {:.3e}) worst at frame {} ch {}",
        max_err / peak.max(1e-9),
        at / 2,
        at % 2
    );
    Outcome { max_err, peak }
}

type Tweak = fn(&mut [Parameter; N_FX_PARAMS]);

fn scenarios() -> Vec<(&'static str, &'static str, FxType, Tweak)> {
    use crate::{
        bonsai::*, delay::*, flanger::*, floaty_delay::*, phaser::*, reverb1::*, reverb2::*,
        rotary_speaker::*, treemonster::*,
    };
    alloc::vec![
        ("delay", "delay_default", FxType::Delay, (|_| {}) as Tweak),
        ("delay", "delay_mod_fb", FxType::Delay, |p| {
            p[DLY_MOD_DEPTH].val.f = 0.6;
            p[DLY_FEEDBACK].val.f = 0.8;
            p[DLY_LOWCUT].deactivated = false;
            p[DLY_HIGHCUT].deactivated = false;
        }),
        ("reverb1", "reverb1_default", FxType::Reverb, |_| {}),
        ("reverb1", "reverb1_shape3", FxType::Reverb, |p| {
            p[REV1_SHAPE].val.i = 3;
            p[REV1_ROOMSIZE].val.f = 0.9;
            p[REV1_GAIN1].val.f = 6.0;
        }),
        ("reverb2", "reverb2_default", FxType::Reverb2, |_| {}),
        ("reverb2", "reverb2_big", FxType::Reverb2, |p| {
            p[REV2_ROOM_SIZE].val.f = 0.8;
            p[REV2_DECAY_TIME].val.f = 3.0;
            p[REV2_MODULATION].val.f = 1.0;
        }),
        ("phaser", "phaser_default", FxType::Phaser, |_| {}),
        ("phaser", "phaser_legacy_fb", FxType::Phaser, |p| {
            p[PH_STAGES].val.i = 1;
            p[PH_FEEDBACK].val.f = 0.7;
            p[PH_MOD_DEPTH].val.f = 0.8;
            p[PH_MOD_WAVE].val.i = 1;
            p[PH_TONE].deactivated = false;
            p[PH_TONE].val.f = 0.5;
        }),
        ("phaser", "phaser_12st", FxType::Phaser, |p| {
            p[PH_STAGES].val.i = 12;
            p[PH_SPREAD].val.f = 0.7;
            p[PH_MOD_DEPTH].val.f = 1.0;
            p[PH_STEREO].val.f = 1.0;
            p[PH_MOD_WAVE].val.i = 2;
        }),
        ("rotary", "rotary_default", FxType::RotarySpeaker, |_| {}),
        ("rotary", "rotary_full", FxType::RotarySpeaker, |p| {
            p[ROT_DOPPLER].val.f = 1.0;
            p[ROT_TREMOLO].val.f = 1.0;
            p[ROT_ROTOR_RATE].val.f = 0.7;
            p[ROT_MIX].val.f = 1.0;
        }),
        ("rotary", "rotary_drive_soft", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.6;
            p[ROT_WAVESHAPE].val.i = 0;
            p[ROT_DOPPLER].val.f = 0.5;
        }),
        ("rotary", "rotary_drive_hard", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.6;
            p[ROT_WAVESHAPE].val.i = 1;
        }),
        ("rotary", "rotary_drive_sine", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.6;
            p[ROT_WAVESHAPE].val.i = 3;
        }),
        ("rotary", "rotary_drive_ojd", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.8;
            p[ROT_WAVESHAPE].val.i = 5;
        }),
        ("rotary", "rotary_drive_fwr", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.8;
            p[ROT_WAVESHAPE].val.i = 6;
        }),
        ("rotary", "rotary_drive_fuzz", FxType::RotarySpeaker, |p| {
            p[ROT_DRIVE].deactivated = false;
            p[ROT_DRIVE].val.f = 0.8;
            p[ROT_WAVESHAPE].val.i = 7;
        }),
        (
            "rotary",
            "rotary_drive_digital",
            FxType::RotarySpeaker,
            |p| {
                p[ROT_DRIVE].deactivated = false;
                p[ROT_DRIVE].val.f = 0.8;
                p[ROT_WAVESHAPE].val.i = 4;
            }
        ),
        ("flanger", "flanger_default", FxType::Flanger, |_| {}),
        ("flanger", "flanger_doppler_tri", FxType::Flanger, |p| {
            p[FL_MODE].val.i = 1;
            p[FL_WAVE].val.i = 1;
            p[FL_FEEDBACK].val.f = 0.6;
            p[FL_VOICES].val.f = 2.5;
            p[FL_VOICE_SPACING].val.f = 3.0;
        }),
        ("flanger", "flanger_arp_saw", FxType::Flanger, |p| {
            p[FL_MODE].val.i = 2;
            p[FL_WAVE].val.i = 2;
            p[FL_RATE].val.f = 1.0;
            p[FL_FEEDBACK].val.f = 0.9;
        }),
        ("flanger", "flanger_arpsolo_sq", FxType::Flanger, |p| {
            p[FL_MODE].val.i = 3;
            p[FL_WAVE].val.i = 5;
            p[FL_RATE].val.f = 2.0;
            p[FL_WIDTH].val.f = 6.0;
        }),
        ("floaty", "floaty_default", FxType::FloatyDelay, |_| {}),
        ("floaty", "floaty_reverse", FxType::FloatyDelay, |p| {
            p[FLD_PLAYRATE].val.f = -1.0;
            p[FLD_FEEDBACK].val.f = 0.7;
            p[FLD_CUTOFF].val.f = 30.0;
        }),
        ("floaty", "floaty_half", FxType::FloatyDelay, |p| {
            p[FLD_PLAYRATE].val.f = 0.5;
            p[FLD_RESONANCE].val.f = 0.9;
            p[FLD_HP_FREQ].val.f = -20.0;
        }),
        (
            "treemonster",
            "treemonster_default",
            FxType::Treemonster,
            |_| {}
        ),
        (
            "treemonster",
            "treemonster_track",
            FxType::Treemonster,
            |p| {
                p[TM_THRESHOLD].val.f = -96.0;
                p[TM_SPEED].val.f = 0.8;
                p[TM_PITCH].val.f = 7.0;
                p[TM_RING_MIX].val.f = 0.3;
                p[TM_WIDTH].val.f = 0.5;
            }
        ),
        ("bonsai", "bonsai_default", FxType::Bonsai, |_| {}),
        ("bonsai", "bonsai_tilt4_normal", FxType::Bonsai, |p| {
            p[B_TAPE_BIAS_MODE].val.i = 1;
            p[B_TAPE_DIST_MODE].val.i = 1;
            p[B_TAPE_SAT].val.f = 0.8;
            p[B_BASS_BOOST].val.f = 12.0;
            p[B_DULL].val.f = 0.6;
        }),
        ("bonsai", "bonsai_hard_mono", FxType::Bonsai, |p| {
            p[B_TAPE_DIST_MODE].val.i = 2;
            p[B_BASS_BOOST].deform_type = 1;
            p[B_BASS_BOOST].val.f = 18.0;
            p[B_BASS_DISTORT].val.f = 1.0;
            p[B_NOISE_SENSITIVITY].val.f = 1.0;
            p[B_NOISE_GAIN].val.f = 12.0;
        }),
        ("bonsai", "bonsai_harsh", FxType::Bonsai, |p| {
            p[B_TAPE_DIST_MODE].val.i = 3;
            p[B_TAPE_SAT].val.f = 1.0;
            p[B_GAIN_IN].val.f = 12.0;
        }),
    ]
}

#[test]
#[ignore]
fn cpp_reference_compare() {
    let _g = HARNESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !std::path::Path::new(&alloc::format!("{DIR}/harness")).exists() {
        std::println!("cpp-compare: harness not built, skipping");
        return;
    }
    let mut worst: Vec<(String, f32)> = Vec::new();
    for sr in [44100.0f32, 48000.0, 96000.0] {
        for (cpp, label, t, tweak) in scenarios() {
            let mut p = make_params(t);
            tweak(&mut p);
            let blocks = (sr as usize * 2) / BLOCK_SIZE;
            let o = compare(cpp, label, t, sr, blocks, p, &[]);
            let _ = label;
            worst.push((
                alloc::format!("{label}@{}", sr as u32),
                o.max_err / o.peak.max(1e-9),
            ));
        }
    }
    worst.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    std::println!(
        "cpp-compare worst relative errors: {:?}",
        &worst[..worst.len().min(10)]
    );
}

fn nimbus_scenarios() -> Vec<(&'static str, Tweak, Vec<Switch>)> {
    use crate::nimbus::*;
    let f = |i: usize| 100 + i;
    alloc::vec![
        ("nimbus_default", (|_| {}) as Tweak, alloc::vec![]),
        (
            "nimbus_granular_prob",
            |p| {
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.4;
                p[NMB_SIZE].val.f = 0.5;
                p[NMB_POSITION].val.f = 0.3;
                p[NMB_TEXTURE].val.f = 0.8;
                p[NMB_SPREAD].val.f = 1.0;
                p[NMB_PITCH].val.f = 5.0;
            },
            alloc::vec![]
        ),
        (
            "nimbus_granular_det_fb",
            |p| {
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = -0.6;
                p[NMB_TEXTURE].val.f = -0.5;
                p[NMB_FEEDBACK].val.f = 0.8;
                p[NMB_REVERB].val.f = 0.7;
                p[NMB_PITCH].val.f = -12.0;
            },
            alloc::vec![]
        ),
        (
            "nimbus_granular_mono",
            |p| {
                p[NMB_QUALITY].val.i = 1;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.5;
                p[NMB_SPREAD].val.f = 0.7;
            },
            alloc::vec![]
        ),
        (
            "nimbus_granular_lofi",
            |p| {
                p[NMB_QUALITY].val.i = 2;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.5;
                p[NMB_PITCH].val.f = 12.0;
            },
            alloc::vec![]
        ),
        (
            "nimbus_granular_lofi_mono_freeze",
            |p| {
                p[NMB_QUALITY].val.i = 3;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.6;
            },
            alloc::vec![
                (500, f(NMB_FREEZE), 1.0),
                (1200, f(NMB_FREEZE), 0.0),
                (1210, f(NMB_FREEZE), 1.0),
                (1215, f(NMB_FREEZE), 0.0)
            ]
        ),
        (
            "nimbus_stretch",
            |p| {
                p[NMB_MODE].val.i = 1;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_PITCH].val.f = 7.0;
                p[NMB_SIZE].val.f = 0.6;
                p[NMB_POSITION].val.f = 0.2;
                p[NMB_TEXTURE].val.f = 0.6;
                p[NMB_DENSITY].val.f = 0.4;
            },
            alloc::vec![]
        ),
        (
            "nimbus_stretch_lofi",
            |p| {
                p[NMB_MODE].val.i = 1;
                p[NMB_QUALITY].val.i = 2;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_PITCH].val.f = -5.0;
                p[NMB_TEXTURE].val.f = -0.6;
            },
            alloc::vec![]
        ),
        (
            "nimbus_looping_freeze",
            |p| {
                p[NMB_MODE].val.i = 2;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_POSITION].val.f = 0.1;
                p[NMB_SIZE].val.f = 0.3;
                p[NMB_PITCH].val.f = 3.0;
                p[NMB_FEEDBACK].val.f = 0.5;
                p[NMB_TEXTURE].val.f = 0.5;
            },
            alloc::vec![(1500, f(NMB_FREEZE), 1.0)]
        ),
        (
            "nimbus_looping_mono",
            |p| {
                p[NMB_MODE].val.i = 2;
                p[NMB_QUALITY].val.i = 1;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_POSITION].val.f = 0.05;
                p[NMB_DENSITY].val.f = 0.8;
            },
            alloc::vec![]
        ),
        (
            "nimbus_spectral",
            |p| {
                p[NMB_MODE].val.i = 3;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.3;
                p[NMB_TEXTURE].val.f = 0.2;
                p[NMB_SIZE].val.f = 0.7;
                p[NMB_PITCH].val.f = 4.0;
            },
            alloc::vec![(1500, f(NMB_FREEZE), 1.0)]
        ),
        (
            "nimbus_spectral_mono_quant",
            |p| {
                p[NMB_MODE].val.i = 3;
                p[NMB_QUALITY].val.i = 1;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = -0.9;
                p[NMB_TEXTURE].val.f = -0.8;
                p[NMB_PITCH].val.f = -7.0;
                p[NMB_POSITION].val.f = 1.0;
            },
            alloc::vec![]
        ),
        (
            "nimbus_spectral_lofi",
            |p| {
                p[NMB_MODE].val.i = 3;
                p[NMB_QUALITY].val.i = 2;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.9;
                p[NMB_TEXTURE].val.f = 0.9;
            },
            alloc::vec![]
        ),
        (
            "nimbus_mode_switches",
            |p| {
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.5;
            },
            alloc::vec![
                (400, 0, 1.0),
                (800, 0, 2.0),
                (1100, 0, 1.0),
                (1400, 0, 3.0),
                (1700, 0, 0.0),
                (1900, 1, 1.0),
                (2100, 0, 2.0)
            ]
        ),
    ]
}

#[test]
#[ignore]
fn cpp_reference_compare_nimbus() {
    let _g = HARNESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !std::path::Path::new(&alloc::format!("{DIR}/harness")).exists() {
        std::println!("cpp-compare: harness not built, skipping");
        return;
    }
    let mut worst: Vec<(String, f32)> = Vec::new();
    for sr in [44100.0f32, 48000.0, 96000.0] {
        for (label, tweak, sw) in nimbus_scenarios() {
            let mut p = make_params(FxType::Nimbus);
            tweak(&mut p);
            let blocks = (sr as usize * 3) / BLOCK_SIZE;
            let o = compare("nimbus", label, FxType::Nimbus, sr, blocks, p, &sw);
            worst.push((
                alloc::format!("{label}@{}", sr as u32),
                o.max_err / o.peak.max(1e-9),
            ));
        }
    }
    worst.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    std::println!(
        "cpp-compare nimbus worst relative errors: {:?}",
        &worst[..worst.len().min(10)]
    );
}
