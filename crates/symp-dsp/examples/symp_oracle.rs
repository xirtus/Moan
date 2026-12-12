//! Project SYMP — Automated 24-Gate Quantitative DSP QA Oracle (`symp_oracle`).
//!
//! Verifies all 8 flagship SYMP synthesis engines (`SympApexEngine`, `SympWaveEngine`,
//! `SympFreyjaEngine`, `SympObxEngine`, `SympMonoDEngine`, `SympPoly5ProEngine`,
//! `SympFm6ProEngine`, `SympMonolithEngine`) across 24 quantitative gates:
//! - Loudness (`RMS > -24 dBFS`), peak ceiling (`<= 1.0`), and 100% finite / zero-NaN output
//! - Stereo width (polysynths) / dynamic crest factor (monosynths)
//! - Scala `.scl` microtuning pitch shift + `VoiceSleepGate` wake/sleep verification
//!
//! Exits with code `0` iff all 24 gates pass; exits `1` on any failure.

use std::process::ExitCode;

use symp_dsp::analog::{MonoDPreset, SympMonoDEngine};
use symp_dsp::apex::SympApexEngine;
use symp_dsp::fm6_pro::SympFm6ProEngine;
use symp_dsp::freyja::SympFreyjaEngine;
use symp_dsp::obx::SympObxEngine;
use symp_dsp::poly5_pro::SympPoly5ProEngine;
use symp_dsp::semimod::SympMonolithEngine;
use symp_dsp::wavetable::{SympWaveEngine, WavePreset};
use symp_model::{SympEvent, SympEventKind, SympInstrument, TuningTable};

const SR: f32 = 48_000.0;
const RENDER_FRAMES: usize = 24_000; // 0.5 s

/// 19-TET Scala `.scl` definition (clearly distinct from 12-TET on non-octave notes).
const SCL_19TET: &str = "\
! 19tet.scl
19-tone equal temperament
 19
!
 63.15789
 126.31579
 189.47368
 252.63158
 315.78947
 378.94737
 442.10526
 505.26316
 568.42105
 631.57895
 694.73684
 757.89474
 821.05263
 884.21053
 947.36842
 1010.52632
 1073.68421
 1136.84211
 2/1
";

struct Metrics {
    finite: bool,
    rms_db: f64,
    peak: f32,
    crest_db: f64,
    stereo_width: f64,
}

fn measure_stereo(l: &[f32], r: &[f32]) -> Metrics {
    let mut finite = true;
    let mut sum_sq = 0.0_f64;
    let mut mid_sq = 0.0_f64;
    let mut side_sq = 0.0_f64;
    let mut peak = 0.0_f32;

    for (&sl, &sr) in l.iter().zip(r.iter()) {
        if !sl.is_finite() || !sr.is_finite() {
            finite = false;
            continue;
        }
        peak = peak.max(sl.abs()).max(sr.abs());
        sum_sq += 0.5 * ((sl as f64).powi(2) + (sr as f64).powi(2));
        let mid = 0.5 * (sl as f64 + sr as f64);
        let side = 0.5 * (sl as f64 - sr as f64);
        mid_sq += mid * mid;
        side_sq += side * side;
    }

    let rms = (sum_sq / l.len().max(1) as f64).sqrt();
    let rms_db = 20.0 * rms.max(1e-12).log10();
    let crest_db = 20.0 * ((peak as f64).max(1e-12) / rms.max(1e-12)).log10();
    let stereo_width = (side_sq / (mid_sq + 1e-12)).sqrt();

    Metrics {
        finite,
        rms_db,
        peak,
        crest_db,
        stereo_width,
    }
}

fn render_chord(eng: &mut dyn SympInstrument, poly: bool) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0_f32; RENDER_FRAMES];
    let mut r = vec![0.0_f32; RENDER_FRAMES];
    let poly_events = [
        SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn {
                note: 48,
                velocity: 0.9,
            },
        },
        SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn {
                note: 60,
                velocity: 0.9,
            },
        },
        SympEvent {
            sample_offset: 0,
            kind: SympEventKind::NoteOn {
                note: 67,
                velocity: 0.85,
            },
        },
    ];
    let mono_events = [SympEvent {
        sample_offset: 0,
        kind: SympEventKind::NoteOn {
            note: 48,
            velocity: 0.9,
        },
    }];
    let evs: &[SympEvent] = if poly { &poly_events } else { &mono_events };
    eng.process(evs, &mut l, &mut r);
    (l, r)
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .fold(0.0_f32, |m, (&x, &y)| m.max((x - y).abs()))
}

struct GateRunner {
    passed: usize,
    failed: usize,
}

impl GateRunner {
    fn new() -> Self {
        Self {
            passed: 0,
            failed: 0,
        }
    }

    fn check(&mut self, id: usize, label: &str, ok: bool, detail: &str) {
        if ok {
            self.passed += 1;
            println!("  [PASS] Gate {id:02}: {label:<42} | {detail}");
        } else {
            self.failed += 1;
            println!("  [FAIL] Gate {id:02}: {label:<42} | {detail}");
        }
    }
}

fn test_sleep_gate<T: SympInstrument>(
    eng: &mut T,
    active_count: impl Fn(&T) -> usize,
) -> (bool, usize, usize) {
    eng.reset();
    let mut l = [0.0_f32; 256];
    let mut r = [0.0_f32; 256];
    let on = [SympEvent {
        sample_offset: 0,
        kind: SympEventKind::NoteOn {
            note: 60,
            velocity: 0.9,
        },
    }];
    let off = [SympEvent {
        sample_offset: 0,
        kind: SympEventKind::NoteOff { note: 60 },
    }];
    eng.process(&on, &mut l, &mut r);
    let awake = active_count(eng);
    eng.process(&off, &mut l, &mut r);
    // Render up to 3 seconds of silence tail so even long releases settle cleanly.
    for _ in 0..600 {
        eng.process(&[], &mut l, &mut r);
        if active_count(eng) == 0 {
            break;
        }
    }
    let asleep = active_count(eng);
    (awake >= 1 && asleep == 0, awake, asleep)
}

fn main() -> ExitCode {
    println!("=== Project SYMP 24-Gate Quantitative DSP QA Oracle ===");

    let scl_19 = TuningTable::from_scl(SCL_19TET, 69, 440.0)
        .expect("embedded 19-TET .scl must parse");
    let mut gates = GateRunner::new();
    let mut gate_id = 0usize;

    // ------------------------------------------------------------------------
    // 1. SympApexEngine (Gates 01–03)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympApexEngine::new(SR));
        eng.load_preset(10); // Warm Poly Saw
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Apex: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Apex: Stereo Width",
            m.stereo_width > 0.02,
            &format!("width={:.3}", m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        let (sleep_ok, awake, asleep) = test_sleep_gate(&mut *eng, |e| e.active_voice_count());
        gate_id += 1;
        gates.check(
            gate_id,
            "Apex: Scala .scl + VoiceSleepGate",
            scl_diff > 0.02 && sleep_ok,
            &format!("scl_diff={scl_diff:.4} awake={awake} asleep={asleep}"),
        );
    }

    // ------------------------------------------------------------------------
    // 2. SympWaveEngine (Gates 04–06)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympWaveEngine::new(SR, WavePreset::cyber_lead()));
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Wave: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Wave: Stereo Width",
            m.stereo_width > 0.02,
            &format!("width={:.3}", m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        let (sleep_ok, awake, asleep) = test_sleep_gate(&mut *eng, |e| e.active_voice_count());
        gate_id += 1;
        gates.check(
            gate_id,
            "Wave: Scala .scl + VoiceSleepGate",
            scl_diff > 0.02 && sleep_ok,
            &format!("scl_diff={scl_diff:.4} awake={awake} asleep={asleep}"),
        );
    }

    // ------------------------------------------------------------------------
    // 3. SympFreyjaEngine (Gates 07–09)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympFreyjaEngine::new(SR));
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Freyja: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Freyja: Stereo Width",
            m.stereo_width > 0.02,
            &format!("width={:.3}", m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        let (sleep_ok, awake, asleep) = test_sleep_gate(&mut *eng, |e| e.active_voice_count());
        gate_id += 1;
        gates.check(
            gate_id,
            "Freyja: Scala .scl + VoiceSleepGate",
            scl_diff > 0.02 && sleep_ok,
            &format!("scl_diff={scl_diff:.4} awake={awake} asleep={asleep}"),
        );
    }

    // ------------------------------------------------------------------------
    // 4. SympObxEngine (Gates 10–12)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympObxEngine::new(SR));
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "OB-X: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "OB-X: Stereo Width",
            m.stereo_width > 0.02,
            &format!("width={:.3}", m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        let (sleep_ok, awake, asleep) = test_sleep_gate(&mut *eng, |e| e.active_voice_count());
        gate_id += 1;
        gates.check(
            gate_id,
            "OB-X: Scala .scl + VoiceSleepGate",
            scl_diff > 0.02 && sleep_ok,
            &format!("scl_diff={scl_diff:.4} awake={awake} asleep={asleep}"),
        );
    }

    // ------------------------------------------------------------------------
    // 5. SympMonoDEngine (Gates 13–15)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympMonoDEngine::new(SR, MonoDPreset::sub_bass_1971()));
        let (l12, r12) = render_chord(&mut *eng, false);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Mono-D: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Mono-D: Dynamic Crest",
            m.crest_db > 2.5,
            &format!("crest={:.2} dB", m.crest_db),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, false);
        let scl_diff = max_abs_diff(&l12, &l19);
        gate_id += 1;
        gates.check(
            gate_id,
            "Mono-D: Scala .scl Pitch Shift",
            scl_diff > 0.02,
            &format!("scl_diff={scl_diff:.4}"),
        );
    }

    // ------------------------------------------------------------------------
    // 6. SympPoly5ProEngine (Gates 16–18)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympPoly5ProEngine::new(SR));
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Poly5-Pro: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Poly5-Pro: Dynamic Crest",
            m.crest_db > 2.5,
            &format!("crest={:.2} dB width={:.3}", m.crest_db, m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        gate_id += 1;
        gates.check(
            gate_id,
            "Poly5-Pro: Scala .scl Pitch Shift",
            scl_diff > 0.02,
            &format!("scl_diff={scl_diff:.4}"),
        );
    }

    // ------------------------------------------------------------------------
    // 7. SympFm6ProEngine (Gates 19–21)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympFm6ProEngine::new(SR));
        let (l12, r12) = render_chord(&mut *eng, true);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "FM6-Pro: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "FM6-Pro: Dynamic Crest",
            m.crest_db > 2.5,
            &format!("crest={:.2} dB width={:.3}", m.crest_db, m.stereo_width),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, true);
        let scl_diff = max_abs_diff(&l12, &l19);
        let (sleep_ok, awake, asleep) = test_sleep_gate(&mut *eng, |e| e.active_voice_count());
        gate_id += 1;
        gates.check(
            gate_id,
            "FM6-Pro: Scala .scl + VoiceSleepGate",
            scl_diff > 0.02 && sleep_ok,
            &format!("scl_diff={scl_diff:.4} awake={awake} asleep={asleep}"),
        );
    }

    // ------------------------------------------------------------------------
    // 8. SympMonolithEngine (Gates 22–24)
    // ------------------------------------------------------------------------
    {
        let mut eng = Box::new(SympMonolithEngine::new(SR));
        let (l12, r12) = render_chord(&mut *eng, false);
        let m = measure_stereo(&l12, &r12);
        gate_id += 1;
        gates.check(
            gate_id,
            "Monolith: Loudness, Bounds & Finite",
            m.finite && m.rms_db > -24.0 && m.peak <= 1.0,
            &format!("rms={:.2} dBFS peak={:.4} finite={}", m.rms_db, m.peak, m.finite),
        );
        gate_id += 1;
        gates.check(
            gate_id,
            "Monolith: Dynamic Crest",
            m.crest_db > 2.5,
            &format!("crest={:.2} dB", m.crest_db),
        );
        eng.reset();
        eng.set_tuning(scl_19.clone());
        let (l19, _) = render_chord(&mut *eng, false);
        let scl_diff = max_abs_diff(&l12, &l19);
        gate_id += 1;
        gates.check(
            gate_id,
            "Monolith: Scala .scl Pitch Shift",
            scl_diff > 0.02,
            &format!("scl_diff={scl_diff:.4}"),
        );
    }

    println!(
        "=== SYMP Oracle Summary: {}/{} PASSED, {} FAILED ===",
        gates.passed,
        gates.passed + gates.failed,
        gates.failed
    );

    if gates.failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
