// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests for the twist oscillator and the engine port, plus the comparison against the
//! C++ reference renders (see `cpp_voice_reference`).
extern crate std;
use std::boxed::Box;
use std::vec::Vec;

use crate::plaits::stmlib::random;
use crate::plaits::voice::{Frame, Modulations, Patch, Voice};

// ---------------------------------------------------------------------------------------------
// Plaits voice scenarios (keep in sync with /private/tmp/claude-501/riptide-ref/twist/voice_ref.cc)
// ---------------------------------------------------------------------------------------------

const VOICE_BLOCKS: usize = 400;

fn voice_scenario(engine: i32, s: i32, b: usize, blocks: usize) -> (Patch, Modulations, usize) {
    let t = b as f32 / blocks as f32;
    let mut patch = Patch::default();
    let mut m = Modulations::default();
    let e = if engine >= 0 {
        engine
    } else {
        ((b / 30) % 16) as i32
    };
    patch.engine = e;
    patch.note = 36.0 + 12.0 * (s % 3) as f32;
    if s == 3 || engine < 0 {
        patch.harmonics = t;
        patch.timbre = 1.0 - t;
        let mm = t * 3.0;
        patch.morph = mm - mm.floor();
    } else {
        patch.harmonics = 0.3 + 0.1 * s as f32;
        patch.timbre = 0.6 - 0.1 * s as f32;
        patch.morph = 0.25 + 0.2 * s as f32;
    }
    patch.decay = 0.5;
    patch.lpg_colour = 0.3;
    let mut subblock = 4;
    if s == 1 || engine < 0 {
        m.trigger_patched = true;
        m.trigger = if (b / 40) % 2 == 0 { 1.0 } else { 0.0 };
        subblock = 1;
    }
    if s == 2 {
        m.frequency_patched = true;
        let ph = (b % 64) as i32;
        let tri = if ph < 32 {
            ph as f32 / 16.0 - 1.0
        } else {
            3.0 - ph as f32 / 16.0
        };
        m.frequency = 137.0 * 0.05 * tri;
        patch.frequency_modulation_amount = 0.6;
        subblock = 1;
    }
    if s == 4 {
        patch.harmonics = if (b / 50) % 2 != 0 { 1.0 } else { 0.0 };
        patch.timbre = if (b / 70) % 2 != 0 { 1.0 } else { 0.0 };
        patch.morph = if (b / 90) % 2 != 0 { 1.0 } else { 0.0 };
        patch.note = if (b / 110) % 2 != 0 { 120.0 } else { -24.0 };
        patch.decay = 1.0;
        patch.lpg_colour = 1.0;
        m.trigger_patched = true;
        m.trigger = if (b / 25) % 2 == 0 { 1.0 } else { 0.0 };
        subblock = 12;
    }
    (patch, m, subblock)
}

/// The scenario list in file order: (engine, scenario).
fn voice_scenarios() -> Vec<(i32, i32)> {
    let mut v = std::vec![(-1, 0)];
    for e in 0..16 {
        for s in 0..5 {
            v.push((e, s));
        }
    }
    v
}

fn render_voice_scenario(engine: i32, s: i32) -> Vec<Frame> {
    random::seed(0x21);
    let mut voice: Box<Voice> = Box::default();
    voice.init();
    let mut out = Vec::new();
    for b in 0..VOICE_BLOCKS {
        let (patch, m, sub) = voice_scenario(engine, s, b, VOICE_BLOCKS);
        let mut frames = [Frame::default(); 24];
        voice.render(&patch, &m, &mut frames[..sub]);
        out.extend_from_slice(&frames[..sub]);
    }
    out
}

/// Compare every scenario against the C++ reference (built by
/// `/private/tmp/claude-501/riptide-ref/twist/build.sh`); skipped when the file is missing.
#[test]
fn cpp_voice_reference() {
    let path = "/private/tmp/claude-501/riptide-ref/twist/voice_ref.bin";
    let Ok(bytes) = std::fs::read(path) else {
        std::eprintln!("skipping: {path} not found");
        return;
    };
    let reference: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut pos = 0usize;
    let mut failures = Vec::new();
    for (engine, s) in voice_scenarios() {
        let frames = render_voice_scenario(engine, s);
        let mut max_err = 0i32;
        let mut first_bad = None;
        for (i, f) in frames.iter().enumerate() {
            let ro = reference[pos + 2 * i] as i32;
            let ra = reference[pos + 2 * i + 1] as i32;
            let e = (f.out as i32 - ro).abs().max((f.aux as i32 - ra).abs());
            if e > max_err {
                max_err = e;
            }
            if e > 0 && first_bad.is_none() {
                first_bad = Some((i, f.out, ro, f.aux, ra));
            }
        }
        pos += frames.len() * 2;
        std::println!(
            "engine {engine:2} scenario {s}: {} frames, max |err| = {max_err} LSB, first diff {:?}",
            frames.len(),
            first_bad
        );
        if max_err > 0 {
            failures.push((engine, s, max_err));
        }
    }
    assert_eq!(pos, reference.len(), "reference length mismatch");
    assert!(failures.is_empty(), "mismatches: {failures:?}");
}

// ---------------------------------------------------------------------------------------------
// Rig: one oscillator's parameters, a modulated localcopy, and a Storage
// ---------------------------------------------------------------------------------------------

use crate::twist::*;
use crate::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator};
use symp_riptide_core::params::{build_scene_params, sid, OscParams, PData, Parameter};
use symp_riptide_core::storage::Storage;

struct Rig {
    storage: Box<Storage>,
    scene: Vec<Parameter>,
    lc: Vec<PData>,
}

impl Rig {
    fn new(sr: f32) -> Rig {
        let storage = Storage::new(sr);
        let mut scene = build_scene_params(0, 0);
        let b = sid::osc(0);
        scene[b + sid::OSC_TYPE].val.i = OscType::Twist as i32;
        for i in 0..N_OSC_PARAMS {
            scene[b + sid::OSC_P0 + i].set_type(Ct::none);
        }
        assert!(init_ctrltypes(OscType::Twist, &mut scene[b..b + 12], 0, 0));
        assert!(init_default_values(OscType::Twist, &mut scene[b..b + 12]));
        let lc = scene.iter().map(|p| p.val).collect();
        let mut r = Rig { storage, scene, lc };
        r.set_retrigger(true);
        r
    }
    fn p(&mut self, i: usize) -> &mut Parameter {
        &mut self.scene[sid::osc(0) + sid::OSC_P0 + i]
    }
    /// Set the modulated (localcopy) value only.
    fn set_lc(&mut self, i: usize, v: f32) {
        let id = self.scene[sid::osc(0) + sid::OSC_P0 + i].id_in_scene as usize;
        self.lc[id].f = v;
    }
    fn set_f(&mut self, i: usize, v: f32) {
        self.p(i).val.f = v;
        self.sync_lc();
    }
    fn set_i(&mut self, i: usize, v: i32) {
        self.p(i).val.i = v;
        self.sync_lc();
    }
    fn set_retrigger(&mut self, r: bool) {
        self.scene[sid::osc(0) + sid::OSC_RETRIGGER].val.i = r as i32;
        self.sync_lc();
    }
    fn sync_lc(&mut self) {
        for (i, p) in self.scene.iter().enumerate() {
            self.lc[i] = p.val;
        }
    }
    fn ctx(&self) -> OscCtx<'_> {
        let b = sid::osc(0);
        OscCtx {
            storage: &self.storage,
            osc: OscParams {
                params: &self.scene[b..b + 12],
                localcopy: &self.lc,
                extra_config: &[],
                wavetable: None,
            },
        }
    }
}

fn new_osc(rig: &Rig) -> Box<TwistOscillator> {
    Box::new(TwistOscillator::new(&rig.storage))
}

// ---------------------------------------------------------------------------------------------
// Twist scenarios (keep in sync with /private/tmp/claude-501/riptide-ref/twist/twist_ref.cc)
// ---------------------------------------------------------------------------------------------

struct Scen {
    engine: i32,
    pitch: f32,
    stereo: bool,
    extend: bool,
    lpg: bool,
    fm: bool,
    character: i32,
    retrig_mid: bool,
}

const fn sc(
    engine: i32,
    pitch: f32,
    stereo: bool,
    extend: bool,
    lpg: bool,
    fm: bool,
    character: i32,
    retrig_mid: bool,
) -> Scen {
    Scen {
        engine,
        pitch,
        stereo,
        extend,
        lpg,
        fm,
        character,
        retrig_mid,
    }
}

const TWIST_SCENS: [Scen; 8] = [
    sc(0, 60.0, false, false, false, false, 1, false),
    sc(6, 48.0, true, true, false, false, 1, false),
    sc(13, 36.0, false, false, true, false, 1, true),
    sc(2, 57.0, false, false, false, true, 1, false),
    sc(11, 52.0, true, false, true, false, 0, true),
    sc(8, 64.0, true, true, false, false, 2, false),
    sc(7, 60.0, false, false, true, false, 1, true),
    sc(15, 72.0, false, false, true, true, 0, false),
];
const TWIST_BLOCKS: usize = 120;

fn render_twist_scenario(sr: f32, s: &Scen) -> Vec<f32> {
    random::seed(0x21);
    let mut rig = Rig::new(sr);
    rig.set_i(TWIST_ENGINE, s.engine);
    rig.p(TWIST_AUX_MIX).extend_range = s.extend;
    rig.p(TWIST_LPG_RESPONSE).deactivated = !s.lpg;
    let vals = [
        0.0,
        0.2,
        -0.3,
        0.5,
        if s.extend { 0.3 } else { -0.4 },
        0.5,
        0.4,
    ];
    for (i, v) in vals.iter().enumerate().skip(1) {
        rig.set_f(i, *v);
    }
    let mut o = new_osc(&rig);
    o.character = s.character;
    o.init(&rig.ctx(), s.pitch, false, false);
    let mut out = Vec::new();
    let mut master = [0.0f32; BLOCK_SIZE_OS];
    for b in 0..TWIST_BLOCKS {
        let tt = b as f32 / TWIST_BLOCKS as f32;
        rig.set_lc(TWIST_HARMONICS, -1.0 + 2.0 * tt);
        rig.set_lc(TWIST_MORPH, 0.5 - tt);
        o.set_gate((b / 20) % 2 == 0);
        if s.retrig_mid && b == 60 {
            o.retrigger(&rig.ctx(), s.pitch + 5.0, false, false);
        }
        for (i, m) in master.iter_mut().enumerate() {
            let ph = ((b * BLOCK_SIZE_OS + i) % 100) as i32;
            *m = if ph < 50 {
                ph as f32 / 25.0 - 1.0
            } else {
                3.0 - ph as f32 / 25.0
            };
        }
        let ctx = rig.ctx();
        if s.fm {
            o.process_block(&ctx, s.pitch, 0.0, s.stereo, Some(&master), 0.5);
        } else {
            o.process_block(&ctx, s.pitch, 0.0, s.stereo, None, 0.0);
        }
        out.extend_from_slice(o.output());
        out.extend_from_slice(o.output_r());
    }
    out
}

/// Compare the whole oscillator (Lanczos resampling, lags, aux mix, character filter, FM
/// path, retrigger) against the C++ reference built by `build_twist.sh`.
#[test]
fn cpp_twist_reference() {
    let path = "/private/tmp/claude-501/riptide-ref/twist/twist_ref.bin";
    let Ok(bytes) = std::fs::read(path) else {
        std::eprintln!("skipping: {path} not found");
        return;
    };
    let reference: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let mut pos = 0;
    let mut worst = 0.0f32;
    for sr in [44100.0f32, 48000.0, 96000.0] {
        for (k, s) in TWIST_SCENS.iter().enumerate() {
            let out = render_twist_scenario(sr, s);
            let r = &reference[pos..pos + out.len()];
            pos += out.len();
            let mut max_err = 0.0f32;
            let mut at = 0;
            for (i, (a, b)) in out.iter().zip(r.iter()).enumerate() {
                let e = (a - b).abs();
                if e > max_err {
                    max_err = e;
                    at = i;
                }
            }
            let peak = r.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            std::println!(
                "sr {sr} scenario {k} (engine {}): peak {peak:.4}, max |err| = {max_err:e} at {at}",
                s.engine
            );
            worst = worst.max(max_err);
        }
    }
    assert_eq!(pos, reference.len());
    assert!(worst < 1e-5, "worst error {worst}");
}

// ---------------------------------------------------------------------------------------------
// Behaviour tests
// ---------------------------------------------------------------------------------------------

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];

fn assert_sane(x: &[f32], bound: f32, what: &str) {
    for (i, v) in x.iter().enumerate() {
        assert!(v.is_finite(), "{what}: non-finite sample {v} at {i}");
        assert!(
            v.abs() <= bound,
            "{what}: sample {v} at {i} exceeds {bound}"
        );
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// Fundamental frequency estimate (Hz) from hysteresis-gated upward crossings of the
/// DC-removed signal over the second half of `x` (sample rate `fs`).
fn estimate_freq(x: &[f32], fs: f32) -> f32 {
    let x = &x[x.len() / 2..];
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    let peak = x.iter().map(|v| (v - mean).abs()).fold(0.0, f32::max);
    let th = 0.3 * peak;
    let mut armed = false;
    let mut first = None;
    let mut last = 0;
    let mut count = 0;
    for (i, &v) in x.iter().enumerate() {
        let v = v - mean;
        if v < -th {
            armed = true;
        }
        if armed && v > th {
            armed = false;
            if first.is_none() {
                first = Some(i);
            } else {
                count += 1;
                last = i;
            }
        }
    }
    let first = first.expect("no crossings");
    assert!(count > 2, "too few cycles");
    fs * count as f32 / (last - first) as f32
}

struct Setup {
    engine: i32,
    harm: f32,
    timb: f32,
    morph: f32,
    aux: f32,
    aux_extend: bool,
    lpg: bool,
    lpg_resp: f32,
    lpg_decay: f32,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            engine: 0,
            harm: 0.0,
            timb: 0.0,
            morph: 0.0,
            aux: -1.0,
            aux_extend: false,
            lpg: false,
            lpg_resp: 0.0,
            lpg_decay: 0.0,
        }
    }
}

fn rig_for(sr: f32, s: &Setup) -> Rig {
    let mut rig = Rig::new(sr);
    rig.set_i(TWIST_ENGINE, s.engine);
    rig.set_f(TWIST_HARMONICS, s.harm);
    rig.set_f(TWIST_TIMBRE, s.timb);
    rig.set_f(TWIST_MORPH, s.morph);
    rig.set_f(TWIST_AUX_MIX, s.aux);
    rig.p(TWIST_AUX_MIX).extend_range = s.aux_extend;
    rig.p(TWIST_LPG_RESPONSE).deactivated = !s.lpg;
    rig.set_f(TWIST_LPG_RESPONSE, s.lpg_resp);
    rig.set_f(TWIST_LPG_DECAY, s.lpg_decay);
    rig
}

/// Render `blocks` blocks; `gate(b)` drives the gate per block.
fn run(
    rig: &Rig,
    pitch: f32,
    blocks: usize,
    stereo: bool,
    gate: impl Fn(usize) -> bool,
) -> (Vec<f32>, Vec<f32>) {
    let mut o = new_osc(rig);
    o.set_gate(gate(0));
    let ctx = rig.ctx();
    o.init(&ctx, pitch, false, false);
    let mut l = Vec::new();
    let mut r = Vec::new();
    for b in 0..blocks {
        o.set_gate(gate(b));
        o.process_block(&ctx, pitch, 0.0, stereo, None, 0.0);
        l.extend_from_slice(o.output());
        r.extend_from_slice(o.output_r());
    }
    (l, r)
}

#[test]
fn all_engines_finite_and_bounded_at_all_rates() {
    for sr in SRS {
        for engine in 0..16 {
            for (lpg, stereo, ext) in [(false, false, false), (true, true, true)] {
                let s = Setup {
                    engine,
                    harm: 0.3,
                    timb: -0.2,
                    morph: 0.4,
                    aux: 0.1,
                    aux_extend: ext,
                    lpg,
                    lpg_resp: 0.5,
                    lpg_decay: 0.5,
                };
                let rig = rig_for(sr, &s);
                let (l, r) = run(&rig, 60.0, 80, stereo, |b| (b / 10) % 2 == 0);
                let what = std::format!("sr {sr} engine {engine} lpg {lpg}");
                assert_sane(&l, 1.5, &what);
                assert_sane(&r, 1.5, &what);
                if !stereo {
                    assert_eq!(l, r, "{what}: mono output must be duplicated");
                }
                // The particle engine (10) only fires on triggers when free running at these
                // settings (silent in the C++ too); everything else must sound.
                if lpg || engine != 10 {
                    assert!(rms(&l) > 1e-4, "{what}: unexpectedly silent ({})", rms(&l));
                }
            }
        }
    }
}

#[test]
fn parameter_extremes_stay_finite() {
    for sr in SRS {
        for engine in 0..16 {
            for &v in &[-1.0f32, 1.0, -3.0, 3.0] {
                for &pitch in &[-60.0f32, 0.0, 127.0, 150.0] {
                    let s = Setup {
                        engine,
                        harm: v,
                        timb: -v,
                        morph: v,
                        aux: v,
                        aux_extend: v > 0.0,
                        lpg: v < 0.0,
                        lpg_resp: v.abs(),
                        lpg_decay: v.abs(),
                    };
                    let rig = rig_for(sr, &s);
                    let (l, r) = run(&rig, pitch, 12, true, |b| b % 3 == 0);
                    let what = std::format!("sr {sr} engine {engine} v {v} pitch {pitch}");
                    assert_sane(&l, 2.0, &what);
                    assert_sane(&r, 2.0, &what);
                }
            }
        }
    }
}

#[test]
fn fm_extremes_stay_finite() {
    for sr in SRS {
        for engine in 0..16 {
            let rig = rig_for(
                sr,
                &Setup {
                    engine,
                    harm: 0.5,
                    timb: 0.5,
                    morph: 0.5,
                    ..Default::default()
                },
            );
            let mut o = new_osc(&rig);
            let ctx = rig.ctx();
            o.init(&ctx, 60.0, false, false);
            for b in 0..20 {
                let mut m = [0.0f32; BLOCK_SIZE_OS];
                for (i, x) in m.iter_mut().enumerate() {
                    *x = if (i + b) % 2 == 0 { 50.0 } else { -50.0 };
                }
                let depth = [0.0f32, 1e-9, 1.0, 1e6][b % 4];
                o.process_block(&ctx, 60.0, 0.0, false, Some(&m), depth);
                assert_sane(
                    o.output(),
                    2.0,
                    &std::format!("sr {sr} engine {engine} fm block {b}"),
                );
            }
        }
    }
}

/// With the LPG on and the gate never opened, the non-enveloped engines are fully closed and
/// the drum/physical engines never get excited.
#[test]
fn closed_lpg_is_silent() {
    for sr in SRS {
        for engine in 0..16 {
            // Speech in word mode (Harmonics above a third) replays its own prosody envelope and
            // bypasses the LPG, as in the C++; use the vowel mode for this test.
            let harm = if engine == 7 { -1.0 } else { 0.0 };
            let s = Setup {
                engine,
                harm,
                timb: 0.0,
                morph: 0.0,
                lpg: true,
                lpg_resp: 0.5,
                lpg_decay: 0.2,
                ..Default::default()
            };
            let rig = rig_for(sr, &s);
            let (l, _) = run(&rig, 60.0, 120, false, |_| false);
            let tail = &l[l.len() / 2..];
            // The plaits output stage adds a 1 LSB offset (`Clip16(1 + ...)`): 1/32768.
            let peak = tail.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(
                peak < 1e-3,
                "sr {sr} engine {engine}: closed gate not silent (peak {peak})"
            );
        }
    }
}

/// A gate opens the LPG and the drum engines sound, then decay once it closes.
#[test]
fn gate_opens_and_decays() {
    // (The string engine is left out: its resonator rings on for seconds after the LPG.)
    for engine in [0, 6, 13, 14, 15] {
        // Morph at -1 gives the drum engines their shortest decay.
        let s = Setup {
            engine,
            morph: if engine >= 13 { -1.0 } else { 0.0 },
            lpg: true,
            lpg_resp: 0.5,
            lpg_decay: 0.1,
            ..Default::default()
        };
        let rig = rig_for(48000.0, &s);
        let (l, _) = run(&rig, 48.0, 1000, false, |b| b < 20);
        let head = rms(&l[..20 * BLOCK_SIZE_OS]);
        let tail = rms(&l[l.len() - 50 * BLOCK_SIZE_OS..]);
        assert!(
            head > 1e-2,
            "engine {engine}: no sound while gated ({head})"
        );
        assert!(
            tail < head * 0.05,
            "engine {engine}: did not decay ({head} -> {tail})"
        );
    }
}

#[test]
fn pitch_tracks_frequency() {
    // Waveforms engine: Harmonics centred (no detune), Timbre/Morph at -1 (plain saw, no sync).
    for sr in SRS {
        for (pitch, hz) in [(57.0f32, 220.0f32), (69.0, 440.0), (81.0, 880.0)] {
            let s = Setup {
                engine: 0,
                harm: 0.0,
                timb: -1.0,
                morph: -1.0,
                aux: -1.0,
                ..Default::default()
            };
            let rig = rig_for(sr, &s);
            let (l, _) = run(&rig, pitch, 200, false, |_| true);
            let fs = rig.storage.dsamplerate_os as f32;
            let f = estimate_freq(&l, fs);
            assert!(
                (f / hz - 1.0).abs() < 0.01,
                "sr {sr} pitch {pitch}: {f} Hz, want {hz}"
            );
        }
    }
    // The 2-operator FM engine at a unison ratio also sits on the note.
    for sr in SRS {
        let s = Setup {
            engine: 2,
            harm: 0.0,
            timb: -1.0,
            morph: 0.0,
            ..Default::default()
        };
        let rig = rig_for(sr, &s);
        let (l, _) = run(&rig, 69.0, 200, false, |_| true);
        let f = estimate_freq(&l, rig.storage.dsamplerate_os as f32);
        assert!((f / 440.0 - 1.0).abs() < 0.01, "sr {sr} FM engine: {f} Hz");
    }
}

#[test]
fn aux_mix_and_pan() {
    let base = Setup {
        engine: 2,
        harm: 0.0,
        timb: 0.4,
        morph: 0.0,
        ..Default::default()
    };
    // Aux mix -1: main output only; +1: aux only; they differ for the FM engine (sub osc).
    let main = run(
        &rig_for(48000.0, &Setup { aux: -1.0, ..base }),
        60.0,
        40,
        false,
        |_| true,
    )
    .0;
    let aux = run(
        &rig_for(48000.0, &Setup { aux: 1.0, ..base }),
        60.0,
        40,
        false,
        |_| true,
    )
    .0;
    let diff: f32 = main
        .iter()
        .zip(aux.iter())
        .map(|(a, b)| (a - b).abs())
        .sum();
    assert!(diff > 1.0, "aux mix extremes should differ");
    // Extended range pans main vs aux between the two channels.
    let (l, r) = run(
        &rig_for(
            48000.0,
            &Setup {
                aux: 1.0,
                aux_extend: true,
                ..base
            },
        ),
        60.0,
        40,
        true,
        |_| true,
    );
    let (ml, ma) = (&main, &aux);
    let el: f32 = l
        .iter()
        .zip(ml.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    let er: f32 = r
        .iter()
        .zip(ma.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(
        el < 1e-6 && er < 1e-6,
        "pan +1: L = main, R = aux ({el}, {er})"
    );
}

#[test]
fn retrigger_keeps_phase_without_lpg() {
    let s = Setup {
        engine: 0,
        harm: 0.2,
        timb: 0.1,
        morph: 0.3,
        ..Default::default()
    };
    let rig = rig_for(48000.0, &s);
    let ctx = rig.ctx();
    let mut a = new_osc(&rig);
    let mut b = new_osc(&rig);
    a.init(&ctx, 60.0, false, false);
    b.init(&ctx, 60.0, false, false);
    for k in 0..30 {
        if k == 10 {
            b.retrigger(&ctx, 60.0, false, false); // no-op: LPG off and keeping phase
        }
        a.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
        b.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
        assert_eq!(a.output(), b.output());
    }
    // reset_phase re-initialises.
    b.retrigger(&ctx, 60.0, false, true);
    a.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
    b.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
    assert_ne!(a.output(), b.output());
}

#[test]
fn random_start_phase_without_retrigger() {
    // With the oscillator's retrigger off, init runs the engine forward a random amount.
    let mut rig = rig_for(48000.0, &Setup::default());
    rig.set_retrigger(false);
    let ctx = rig.ctx();
    let mut a = new_osc(&rig);
    let mut b = new_osc(&rig);
    a.init(&ctx, 60.0, false, false);
    b.init(&ctx, 60.0, false, false);
    a.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
    b.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
    assert_ne!(a.output(), b.output());
    assert_sane(a.output(), 1.5, "random phase");
}

#[test]
fn character_filter_changes_tone() {
    let rig = rig_for(
        48000.0,
        &Setup {
            engine: 0,
            ..Default::default()
        },
    );
    let ctx = rig.ctx();
    let mut outs = Vec::new();
    for ch in 0..3 {
        let mut o = new_osc(&rig);
        o.character = ch;
        o.init(&ctx, 60.0, false, false);
        let mut acc = Vec::new();
        for _ in 0..20 {
            o.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
            acc.extend_from_slice(o.output());
        }
        assert_sane(&acc, 2.0, "character");
        outs.push(acc);
    }
    assert_ne!(outs[0], outs[1]);
    assert_ne!(outs[2], outs[1]);
}

#[test]
fn static_hooks() {
    let mut scene = build_scene_params(0, 0);
    let b = sid::osc(0);
    assert!(!init_ctrltypes(
        OscType::Classic,
        &mut scene[b..b + 12],
        0,
        0
    ));
    assert!(!init_default_values(OscType::Sine, &mut scene[b..b + 12]));
    assert!(!handle_streaming_mismatches(
        OscType::Alias,
        &mut scene[b..b + 12],
        1,
        30
    ));
    assert_eq!(init_extra_config(OscType::Twist, &mut [0.0; 16]), Some(0));
    assert_eq!(init_extra_config(OscType::Classic, &mut [0.0; 16]), None);

    let rig = Rig::new(48000.0);
    let p = &rig.scene[b + sid::OSC_P0..b + sid::OSC_P0 + 7];
    let labels: Vec<&str> = p.iter().map(|x| x.label).collect();
    assert_eq!(
        labels,
        [
            "Engine",
            "Harmonics",
            "Timbre",
            "Morph",
            "Aux Mix",
            "LPG Response",
            "LPG Decay"
        ]
    );
    assert_eq!(p[TWIST_ENGINE].ctrltype, Ct::twist_engine);
    assert_eq!(p[TWIST_AUX_MIX].ctrltype, Ct::twist_aux_mix);
    assert_eq!(p[TWIST_LPG_RESPONSE].ctrltype, Ct::percent_deactivatable);
    assert_eq!(p[TWIST_ENGINE].val.i, 0);
    assert_eq!(p[TWIST_AUX_MIX].val.f, -1.0);
    assert!(!p[TWIST_AUX_MIX].extend_range);
    assert!(p[TWIST_LPG_RESPONSE].deactivated);
    assert!(lpg_decay_deactivated(&rig.scene[b..b + 12]));
    for l in labels.iter() {
        assert!(!l.contains("Surge") && !l.contains("Plaits"));
    }
    for e in 0..16 {
        assert!(!engine_name(e).contains("Plaits"));
    }
}

#[test]
fn dynamic_labels_and_formatting() {
    let mut buf = [0u8; 64];
    assert_eq!(
        dynamic_label(0, TWIST_HARMONICS, false)
            .unwrap()
            .write(&mut buf),
        "Detune"
    );
    assert_eq!(
        dynamic_label(2, TWIST_AUX_MIX, false)
            .unwrap()
            .write(&mut buf),
        "Sub Mix"
    );
    assert_eq!(
        dynamic_label(2, TWIST_AUX_MIX, true)
            .unwrap()
            .write(&mut buf),
        "Main<>Sub Pan"
    );
    assert_eq!(
        dynamic_label(15, TWIST_TIMBRE, false)
            .unwrap()
            .write(&mut buf),
        "Low Cut"
    );
    assert_eq!(dynamic_label(16, TWIST_TIMBRE, false), None);
    assert_eq!(dynamic_label(3, TWIST_LPG_DECAY, false), None);
    assert!(dynamic_bipolar(0, TWIST_MORPH, false));
    assert!(!dynamic_bipolar(2, TWIST_HARMONICS, false));
    assert!(dynamic_bipolar(6, TWIST_TIMBRE, false));
    assert!(dynamic_bipolar(3, TWIST_AUX_MIX, true));
    assert!(!dynamic_bipolar(3, TWIST_AUX_MIX, false));
    assert_eq!(format_alt_value(6, -1.0), Some("oct"));
    assert_eq!(format_alt_value(6, 1.0), Some("M"));
    assert_eq!(format_alt_value(6, 0.0), Some("m9"));
    assert_eq!(format_alt_value(5, 0.0), None);
    assert_eq!(engine_name(7), "Vowels/Speech");
}

#[test]
fn revision_27_pitch_fix() {
    let mut rig = Rig::new(48000.0);
    let b = sid::osc(0);
    rig.scene[b + sid::OSC_PITCH].val.f = 1.0;
    apply_revision_27_pitch_fix(&mut rig.scene[b..b + 12], 28);
    assert_eq!(rig.scene[b + sid::OSC_PITCH].val.f, 1.0);
    apply_revision_27_pitch_fix(&mut rig.scene[b..b + 12], 27);
    assert!((rig.scene[b + sid::OSC_PITCH].val.f - 1.0461048).abs() < 1e-6);
}

/// Every word bank decodes within the fixed frame and word tables.
#[test]
fn word_banks_fit() {
    use crate::plaits::speech::lpc_speech_synth_controller::*;
    use crate::plaits::speech::lpc_speech_synth_words::WORD_BANKS;
    use crate::plaits::stmlib::{BufferAllocator, SharedRam, SHARED_RAM_BYTES};
    let mut ram: Box<SharedRam> = Box::default();
    let mut alloc = BufferAllocator::new(SHARED_RAM_BYTES);
    let mut wb = LpcSpeechSynthWordBank::default();
    wb.init(&WORD_BANKS, &mut alloc);
    for bank in 0..WORD_BANKS.len() as i32 {
        assert!(wb.load(bank, ram.ptr()));
        assert!(
            wb.num_words() > 0 && wb.num_words() <= K_LPC_SPEECH_SYNTH_MAX_WORDS as i32,
            "bank {bank}: {} words",
            wb.num_words()
        );
        assert!(
            wb.num_frames() as usize <= K_LPC_SPEECH_SYNTH_MAX_FRAMES,
            "bank {bank}: {} frames",
            wb.num_frames()
        );
        std::println!(
            "bank {bank}: {} words, {} frames",
            wb.num_words(),
            wb.num_frames()
        );
    }
}

/// The allocation-free resampler copy matches core's (heap-backed) one exactly.
#[test]
fn local_lanczos_matches_core() {
    use crate::local_bb::lanczos::LanczosResampler as Local;
    use symp_riptide_core::bb::lanczos_resampler::LanczosResampler as CoreR;
    let mut a: Box<Local<BLOCK_SIZE>> = Box::new(Local::new(48000.0, 88200.0));
    let mut c: CoreR<BLOCK_SIZE> = CoreR::new(48000.0, 88200.0);
    let mut x = 0x1234_5678u32;
    for _ in 0..50 {
        while a.inputs_required_to_generate_outputs(BLOCK_SIZE_OS) > 0 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = (x >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
            a.push(v, -v);
            c.push(v, -v);
        }
        assert_eq!(
            a.inputs_required_to_generate_outputs(BLOCK_SIZE_OS),
            c.inputs_required_to_generate_outputs(BLOCK_SIZE_OS)
        );
        let (mut l1, mut r1, mut l2, mut r2) = (
            [0.0; BLOCK_SIZE_OS],
            [0.0; BLOCK_SIZE_OS],
            [0.0; BLOCK_SIZE_OS],
            [0.0; BLOCK_SIZE_OS],
        );
        a.populate_next_block_size_os(&mut l1, &mut r1);
        c.populate_next_block_size_os(&mut l2, &mut r2);
        assert_eq!(l1, l2);
        assert_eq!(r1, r2);
        a.renormalize_phases();
        c.renormalize_phases();
    }
}

#[test]
fn engine_switching_while_running() {
    for sr in SRS {
        let mut rig = rig_for(
            sr,
            &Setup {
                harm: 0.5,
                timb: 0.5,
                morph: 0.5,
                lpg: true,
                lpg_resp: 0.5,
                lpg_decay: 0.5,
                ..Default::default()
            },
        );
        let mut o = new_osc(&rig);
        o.init(&rig.ctx(), 60.0, false, false);
        for b in 0..200i32 {
            rig.set_i(TWIST_ENGINE, (b * 7) % 16);
            o.set_gate(b % 4 == 0);
            o.process_block(&rig.ctx(), 60.0, 0.0, true, None, 0.0);
            assert_sane(o.output(), 1.5, "switching");
            assert_sane(o.output_r(), 1.5, "switching");
            assert_eq!(o.active_engine(), (b * 7) % 16);
        }
    }
}

#[test]
fn footprint() {
    let n = core::mem::size_of::<TwistOscillator>();
    std::println!("TwistOscillator: {n} bytes");
    assert!(n < 256 * 1024);
}
