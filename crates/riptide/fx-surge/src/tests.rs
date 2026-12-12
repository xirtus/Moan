// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioural tests for the Surge XT effect ports in this crate.
extern crate std;
use super::*;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::fx::FxCtx;
use symp_riptide_core::params::{FxParams, PData};
use symp_riptide_core::Ct;
use symp_riptide_core::ValType;

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];

const OWNED: [FxType; 14] = [
    FxType::Distortion,
    FxType::Eq,
    FxType::FreqShift,
    FxType::Conditioner,
    FxType::Geq11,
    FxType::Waveshaper,
    FxType::MsTool,
    FxType::AudioInput,
    FxType::Convolution,
    FxType::Ensemble,
    FxType::RingMod,
    FxType::Vocoder,
    FxType::Combulator,
    FxType::Resonator,
];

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

/// A test IR: decaying noise, 0.3 s at 44.1 kHz, stereo.
fn test_ir() -> IrData {
    let mut seed = 7u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    let n = 13230;
    let left: Vec<f32> = (0..n)
        .map(|i| rnd() * (-(i as f32) / 2000.0).exp())
        .collect();
    let right: Vec<f32> = (0..n)
        .map(|i| rnd() * (-(i as f32) / 2500.0).exp())
        .collect();
    IrData {
        name: String::from("test"),
        samplerate: 44100.0,
        left,
        right: Some(right),
    }
}

struct Rig {
    storage: Box<Storage>,
    params: [Parameter; N_FX_PARAMS],
    fx: Box<dyn Effect>,
}

impl Rig {
    fn with_params(t: FxType, sr: f32, params: [Parameter; N_FX_PARAMS]) -> Self {
        let storage = Storage::new(sr);
        let mut fx = if t == FxType::Convolution {
            spawn_convolution(&storage, Some(test_ir()))
        } else {
            spawn(t, &storage).expect("owned type")
        };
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

    fn new(t: FxType, sr: f32) -> Self {
        Self::with_params(t, sr, make_params(t))
    }

    /// Runs `blocks` blocks; `input(n)` feeds the effect, `modulator(n)` feeds `audio_in`.
    fn run_mod(
        &mut self,
        input: &dyn Fn(usize) -> f32,
        modulator: &dyn Fn(usize) -> f32,
        blocks: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut ol = Vec::with_capacity(blocks * BLOCK_SIZE);
        let mut or = Vec::with_capacity(blocks * BLOCK_SIZE);
        let vals = values_of(&self.params);
        for b in 0..blocks {
            let mut l = [0.0f32; BLOCK_SIZE];
            let mut r = [0.0f32; BLOCK_SIZE];
            for i in 0..BLOCK_SIZE {
                let n = b * BLOCK_SIZE + i;
                l[i] = input(n);
                r[i] = input(n + 7) * 0.8;
                self.storage.audio_in[0][i] = modulator(n);
                self.storage.audio_in[1][i] = modulator(n + 3) * 0.9;
            }
            let ctx = FxCtx {
                storage: &self.storage,
                fx: FxParams {
                    params: &self.params,
                    values: &vals,
                },
            };
            self.fx.process(&ctx, &mut l, &mut r);
            ol.extend_from_slice(&l);
            or.extend_from_slice(&r);
        }
        (ol, or)
    }

    fn run(&mut self, input: &dyn Fn(usize) -> f32, blocks: usize) -> (Vec<f32>, Vec<f32>) {
        self.run_mod(input, &|_| 0.0, blocks)
    }
}

fn sine(f: f32, sr: f32, a: f32) -> impl Fn(usize) -> f32 {
    move |n| a * (2.0 * core::f64::consts::PI * f as f64 * n as f64 / sr as f64).sin() as f32
}

fn noise(a: f32) -> impl Fn(usize) -> f32 {
    move |n| {
        let x = (n as u32).wrapping_mul(2654435761).wrapping_add(12345);
        let x = x ^ (x >> 13);
        let x = x.wrapping_mul(0x5bd1e995);
        a * ((x >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0)
    }
}

fn check(v: &[f32], bound: f32, what: &str) {
    for (i, x) in v.iter().enumerate() {
        assert!(x.is_finite(), "{what}: non-finite at {i}");
        assert!(x.abs() <= bound, "{what}: |{x}| > {bound} at {i}");
    }
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / v.len().max(1) as f64).sqrt() as f32
}

/// Goertzel magnitude (normalised so a unit sine reads ~0.5).
fn tone_level(v: &[f32], f: f32, sr: f32) -> f32 {
    let w = 2.0 * core::f64::consts::PI * f as f64 / sr as f64;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for x in v {
        let s0 = *x as f64 + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let p = s1 * s1 + s2 * s2 - c * s1 * s2;
    (p.sqrt() / v.len() as f64) as f32
}

#[test]
fn statics_cover_owned_types_only() {
    for t in OWNED {
        let _ = make_params(t);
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
        assert!(handle_streaming_mismatches(t, &mut p, 1, 30));
    }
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
    for t in [FxType::Delay, FxType::Reverb, FxType::Chow, FxType::Off] {
        assert!(!init_ctrltypes(t, &mut p));
        assert!(!init_default_values(t, &mut p));
        assert!(!handle_streaming_mismatches(t, &mut p, 1, 30));
        let s = Storage::new(48000.0);
        assert!(spawn(t, &s).is_none());
    }
}

#[test]
fn labels_never_name_upstream() {
    for t in OWNED {
        let p = make_params(t);
        for q in p.iter() {
            assert!(!q.label.contains("Surge"), "{:?}: {}", t, q.label);
        }
    }
}

#[test]
fn defaults_lie_in_range() {
    for t in OWNED {
        let p = make_params(t);
        for (i, q) in p.iter().enumerate() {
            if q.ctrltype == Ct::none {
                continue;
            }
            match q.valtype {
                ValType::Float => assert!(
                    q.val.f >= q.val_min.f - 1e-4 && q.val.f <= q.val_max.f + 1e-4,
                    "{:?} p{} {} = {} not in [{}, {}]",
                    t,
                    i,
                    q.label,
                    q.val.f,
                    q.val_min.f,
                    q.val_max.f
                ),
                _ => assert!(
                    q.val.i >= q.val_min.i && q.val.i <= q.val_max.i,
                    "{:?} p{} {}",
                    t,
                    i,
                    q.label
                ),
            }
        }
    }
}

#[test]
fn default_params_sine_finite_and_bounded() {
    for t in OWNED {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            let (l, r) = rig.run(&sine(440.0, sr, 0.5), 300);
            check(&l, 8.0, &std::format!("{t:?}@{sr} L"));
            check(&r, 8.0, &std::format!("{t:?}@{sr} R"));
        }
    }
}

#[test]
fn silence_in_silence_out() {
    for t in OWNED {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            let (l, r) = rig.run(&|_| 0.0, 200);
            let m = l.iter().chain(r.iter()).fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(m < 1e-4, "{t:?}@{sr}: silence gave {m}");
        }
    }
}

#[test]
fn tails_decay_after_input_stops() {
    // effects with feedback/resonance must ring out (default params)
    for t in [
        FxType::Combulator,
        FxType::Resonator,
        FxType::Ensemble,
        FxType::FreqShift,
        FxType::Convolution,
    ] {
        let sr = 48000.0;
        let mut rig = Rig::new(t, sr);
        let s = sine(300.0, sr, 0.5);
        let (_l, _r) = rig.run(&|n| if n < 48000 { s(n) } else { 0.0 }, 1500);
        let (l, r) = rig.run(&|_| 0.0, 1500);
        let tail = rms(&l[l.len() - 4800..]) + rms(&r[r.len() - 4800..]);
        assert!(tail < 1e-3, "{t:?}: tail rms {tail}");
    }
}

#[test]
fn param_extremes_stay_finite() {
    for t in OWNED {
        for sr in [44100.0f32, 96000.0] {
            let base = make_params(t);
            let mut variants: Vec<[Parameter; N_FX_PARAMS]> = Vec::new();
            for which in 0..2 {
                let mut p = base.clone();
                for q in p.iter_mut() {
                    if q.ctrltype == Ct::none {
                        continue;
                    }
                    match q.valtype {
                        ValType::Float => {
                            q.val.f = if which == 0 { q.val_min.f } else { q.val_max.f }
                        }
                        _ => q.val.i = if which == 0 { q.val_min.i } else { q.val_max.i },
                    }
                }
                variants.push(p);
            }
            for i in 0..N_FX_PARAMS {
                if base[i].ctrltype == Ct::none {
                    continue;
                }
                for which in 0..2 {
                    let mut p = base.clone();
                    let q = &mut p[i];
                    match q.valtype {
                        ValType::Float => {
                            q.val.f = if which == 0 { q.val_min.f } else { q.val_max.f }
                        }
                        _ => q.val.i = if which == 0 { q.val_min.i } else { q.val_max.i },
                    }
                    variants.push(p);
                }
                // deactivated and extended variants
                let mut p = base.clone();
                p[i].deactivated = !p[i].deactivated;
                variants.push(p);
                let mut p = base.clone();
                p[i].extend_range = true;
                variants.push(p);
            }
            // bound: 3 EQ bands + output at +48 dB each is ~192 dB of legitimate gain
            for (vi, p) in variants.into_iter().enumerate() {
                let mut rig = Rig::with_params(t, sr, p);
                let n = noise(0.7);
                let (l, r) = rig.run_mod(&n, &sine(220.0, sr, 0.5), 120);
                check(&l, 1.0e11, &std::format!("{t:?}@{sr} variant {vi} L"));
                check(&r, 1.0e11, &std::format!("{t:?}@{sr} variant {vi} R"));
            }
        }
    }
}

#[test]
fn eq3_band_boosts_at_center() {
    let sr = 48000.0;
    let mut p = make_params(FxType::Eq);
    // band 1: gain at index 0, freq at 1 (MIDI-relative-to-A440 semitones)
    p[0].val.f = 12.0;
    p[0].deactivated = false;
    p[1].val.f = 0.0; // 440 Hz
    let mut rig = Rig::with_params(FxType::Eq, sr, p);
    let (l, _) = rig.run(&sine(440.0, sr, 0.1), 400);
    let g = tone_level(&l[l.len() - 9600..], 440.0, sr) / 0.05;
    let db = 20.0 * g.log10();
    assert!((db - 12.0).abs() < 1.0, "peak gain {db} dB");
}

#[test]
fn freq_shifter_moves_tone() {
    let sr = 48000.0;
    let mut p = make_params(FxType::FreqShift);
    // upstream scales the shift by 10 Hz, or 1000 Hz when extended -> 0.1 extended = +100 Hz
    p[0].val.f = 0.1;
    p[0].extend_range = true;
    let mut rig = Rig::with_params(FxType::FreqShift, sr, p.clone());
    let (l, _) = rig.run(&sine(1000.0, sr, 0.3), 400);
    let tail = &l[l.len() - 9600..];
    let at_in = tone_level(tail, 1000.0, sr);
    let at_out = tone_level(tail, 1100.0, sr);
    assert!(
        at_out > 10.0 * at_in,
        "shift: 1100 Hz {at_out} vs 1000 Hz {at_in}"
    );
}

#[test]
fn ring_modulator_makes_sidebands() {
    let sr = 48000.0;
    let mut rig = Rig::new(FxType::RingMod, sr);
    let (l, _) = rig.run(&sine(1000.0, sr, 0.5), 400);
    let tail = &l[l.len() - 9600..];
    let fc = 440.0 * 2.0f32.powf((60.0 - 69.0) / 12.0); // carrier at MIDI 60
    let lo = tone_level(tail, 1000.0 - fc, sr);
    let hi = tone_level(tail, 1000.0 + fc, sr);
    let at = tone_level(tail, 1000.0, sr);
    assert!(
        lo > 4.0 * at && hi > 4.0 * at,
        "sidebands {lo} {hi} vs carrier-input {at}"
    );
}

#[test]
fn vocoder_follows_modulator() {
    let sr = 48000.0;
    let mut rig = Rig::new(FxType::Vocoder, sr);
    let carrier = noise(0.5);
    let (quiet, _) = rig.run_mod(&carrier, &|_| 0.0, 300);
    let mut rig = Rig::new(FxType::Vocoder, sr);
    let (loud, _) = rig.run_mod(&carrier, &sine(1000.0, sr, 0.5), 300);
    let q = rms(&quiet[quiet.len() - 4800..]);
    let l = rms(&loud[loud.len() - 4800..]);
    assert!(q < 1e-4, "no modulator should give silence, got {q}");
    assert!(l > 1e-3, "modulated output too quiet: {l}");
    // the band around the modulator frequency dominates
    let t = &loud[loud.len() - 9600..];
    assert!(tone_level(t, 1000.0, sr) > 3.0 * tone_level(t, 4000.0, sr));
}

#[test]
fn combulator_has_comb_peaks() {
    let sr = 48000.0;
    let mut p = make_params(FxType::Combulator);
    // single comb: mute 2 and 3
    p[7].val.f = 0.0;
    p[8].val.f = 0.0;
    p[5].deactivated = true; // tone off
    let mut rig = Rig::with_params(FxType::Combulator, sr, p);
    let (l, _) = rig.run(&noise(0.3), 600);
    let t = &l[l.len() - 16384..];
    let f0 = 440.0 * 2.0f32.powf(-9.0 / 12.0);
    let peak = tone_level(t, f0, sr) + tone_level(t, 2.0 * f0, sr);
    let notch = tone_level(t, 1.5 * f0, sr) + tone_level(t, 2.5 * f0, sr);
    assert!(peak > 3.0 * notch, "peak {peak} notch {notch}");
}

#[test]
fn resonator_emphasises_band() {
    let sr = 48000.0;
    let mut rig = Rig::new(FxType::Resonator, sr);
    let (l, _) = rig.run(&noise(0.3), 600);
    let t = &l[l.len() - 16384..];
    // default band 2 is at 700 Hz (bandpass mode)
    let at = tone_level(t, 700.0, sr);
    let off = tone_level(t, 12000.0, sr);
    assert!(at > 3.0 * off, "band {at} vs off-band {off}");
}

#[test]
fn convolution_with_impulse_is_scaled_copy() {
    let sr = 48000.0;
    let storage = Storage::new(sr);
    let params = make_params(FxType::Convolution);
    let mut ir = vec![0.0f32; 256];
    ir[100] = 1.0;
    let mut fx = spawn_convolution(
        &storage,
        Some(IrData {
            name: String::from("imp"),
            samplerate: sr,
            left: ir,
            right: None,
        }),
    );
    let vals = values_of(&params);
    let ctx = FxCtx {
        storage: &storage,
        fx: FxParams {
            params: &params,
            values: &vals,
        },
    };
    fx.init(&ctx);
    let x = noise(0.5);
    let mut out = Vec::new();
    for b in 0..100 {
        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        for i in 0..BLOCK_SIZE {
            l[i] = x(b * BLOCK_SIZE + i);
            r[i] = l[i];
        }
        fx.process(&ctx, &mut l, &mut r);
        out.extend_from_slice(&l);
    }
    // normalize(): energy 1 -> scale sqrt(1/2)
    let s = (0.5f32).sqrt();
    for n in 1000..3200 {
        let e = (out[n] - s * x(n - 100)).abs();
        assert!(e < 1e-4, "n {n}: {} vs {}", out[n], s * x(n - 100));
    }
    assert_eq!(fx.get_ringout_decay(), (256.0f32 / 32.0).ceil() as i32);
}

#[test]
fn convolution_without_ir_passes_through() {
    let sr = 48000.0;
    let storage = Storage::new(sr);
    let params = make_params(FxType::Convolution);
    let mut fx = spawn(FxType::Convolution, &storage).unwrap();
    let vals = values_of(&params);
    let ctx = FxCtx {
        storage: &storage,
        fx: FxParams {
            params: &params,
            values: &vals,
        },
    };
    fx.init(&ctx);
    let mut l = [0.25f32; BLOCK_SIZE];
    let mut r = [-0.25f32; BLOCK_SIZE];
    fx.process(&ctx, &mut l, &mut r);
    assert!(l.iter().all(|x| *x == 0.25) && r.iter().all(|x| *x == -0.25));
    assert_eq!(fx.get_ringout_decay(), 0);
}

#[test]
fn ms_tool_and_audio_input_unity_by_default() {
    for t in [FxType::MsTool] {
        let sr = 48000.0;
        let mut rig = Rig::new(t, sr);
        let s = sine(500.0, sr, 0.4);
        let (l, _) = rig.run(&s, 100);
        for n in 2000..3000 {
            assert!((l[n] - s(n)).abs() < 1e-4, "{t:?} n {n}");
        }
    }
}

/// C++ reference comparison: needs /private/tmp/claude-501/riptide-ref/fx-surge/out/sine_shapes.f32
/// (built by the reference harness there). Run with `--ignored`.
#[test]
#[ignore]
fn cpp_ref_sine_shapes() {
    let Ok(bytes) =
        std::fs::read("/private/tmp/claude-501/riptide-ref/fx-surge/out/sine_shapes.f32")
    else {
        return;
    };
    let r: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    let mut worst = 0.0f32;
    for m in 0..32 {
        let mut mw = 0.0f32;
        for k in 0..4096 {
            let o = (m as usize * 4096 + k) * 3;
            let v = crate::local_bb::sine_shapes::value_from_sin_and_cos(r[o], r[o + 1], m);
            mw = mw.max((v - r[o + 2]).abs());
        }
        std::println!("mode {m}: max err {mw:e}");
        worst = worst.max(mw);
    }
    assert!(worst < 1e-5, "worst {worst}");
}

/// C++ reference comparison against upstream effects run by the harness in
/// /private/tmp/claude-501/riptide-ref/fx-surge (out/cases.txt + out/*.f32). Run with `--ignored`.
#[test]
#[ignore]
fn cpp_ref_effects() {
    let dir = std::env::var("FX_SURGE_REF_OUT")
        .unwrap_or_else(|_| String::from("/private/tmp/claude-501/riptide-ref/fx-surge/out"));
    let Ok(cases) = std::fs::read_to_string(std::format!("{dir}/cases.txt")) else {
        return;
    };
    let blocks = 600usize;
    for line in cases.lines() {
        let mut it = line.split_whitespace();
        let name = it.next().unwrap();
        let case = it.next().unwrap();
        let t = match name {
            "distortion" => FxType::Distortion,
            "eq" => FxType::Eq,
            "freqshift" => FxType::FreqShift,
            "conditioner" => FxType::Conditioner,
            "geq11" => FxType::Geq11,
            "waveshaper" => FxType::Waveshaper,
            "mstool" => FxType::MsTool,
            "ensemble" => FxType::Ensemble,
            "ringmod" => FxType::RingMod,
            "vocoder" => FxType::Vocoder,
            "combulator" => FxType::Combulator,
            "resonator" => FxType::Resonator,
            _ => continue,
        };
        // (index, kind 'f' | 'i' | 'd' (deactivated flag), value)
        let ovs: Vec<(usize, char, f64)> = it
            .map(|o| {
                let mut f = o.split(':');
                let i = f.next().unwrap().parse().unwrap();
                let k = f.next().unwrap().chars().next().unwrap();
                let v = f.next().unwrap().parse().unwrap();
                (i, k, v)
            })
            .collect();
        for sr in SRS {
            let Ok(bytes) = std::fs::read(std::format!("{dir}/{name}_{case}_{}.f32", sr as i32))
            else {
                continue;
            };
            let r: Vec<f32> = bytes
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            let mut p = make_params(t);
            for &(i, k, v) in &ovs {
                match k {
                    'i' => p[i].val.i = v as i32,
                    'd' => p[i].deactivated = v != 0.0,
                    _ => p[i].val.f = v as f32,
                }
            }
            let mut rig = Rig::with_params(t, sr, p);
            let half = (blocks * BLOCK_SIZE / 2) as usize;
            let srd = sr as f64;
            let sn = move |f: f64, a: f64, n: usize| {
                a * (2.0 * core::f64::consts::PI * f * n as f64 / srd).sin()
            };
            let input = move |n: usize| {
                if n < half {
                    (sn(220.0, 0.5, n) + sn(1370.0, 0.2, n)) as f32
                } else {
                    0.0
                }
            };
            let modu = move |n: usize| sn(330.0, 0.4, n) as f32;
            let (l, rr) = rig.run_mod(&input, &modu, blocks);
            let (mut err, mut peak) = (0.0f32, 0.0f32);
            let mut first: Option<(usize, usize, f32, f32)> = None;
            for b in 0..blocks {
                for i in 0..BLOCK_SIZE {
                    let cl = r[b * 64 + i];
                    let cr = r[b * 64 + 32 + i];
                    err = err
                        .max((cl - l[b * 32 + i]).abs())
                        .max((cr - rr[b * 32 + i]).abs());
                    if first.is_none() && (cl - l[b * 32 + i]).abs() > 1e-4 {
                        first = Some((b, i, cl, l[b * 32 + i]));
                    }
                    if first.is_none() && (cr - rr[b * 32 + i]).abs() > 1e-4 {
                        first = Some((b, 100 + i, cr, rr[b * 32 + i]));
                    }
                    peak = peak.max(cl.abs()).max(cr.abs());
                }
            }
            std::println!("{name:12} {case:6} {:6}: max abs err {err:.3e}  ref peak {peak:.3}  rel {:.3e} first>1e-4 {first:?}", sr as i32, err / peak.max(1e-9));
        }
    }
}

/// Dumps this crate's post-`init_default_values` parameter state for the C++ reference harness
/// (it applies these before calling upstream `init_default_values`, since its shim
/// `Parameter::set_type` does not set values). Run with `--ignored`.
#[test]
#[ignore]
fn cpp_ref_dump_defaults() {
    let dir = "/private/tmp/claude-501/riptide-ref/fx-surge/out";
    if std::fs::metadata(dir).is_err() {
        return;
    }
    let mut s = String::new();
    let names = [
        ("distortion", FxType::Distortion),
        ("eq", FxType::Eq),
        ("freqshift", FxType::FreqShift),
        ("conditioner", FxType::Conditioner),
        ("geq11", FxType::Geq11),
        ("waveshaper", FxType::Waveshaper),
        ("mstool", FxType::MsTool),
        ("ensemble", FxType::Ensemble),
        ("ringmod", FxType::RingMod),
        ("vocoder", FxType::Vocoder),
        ("combulator", FxType::Combulator),
        ("resonator", FxType::Resonator),
    ];
    for (n, t) in names {
        let p = make_params(t);
        for (i, q) in p.iter().enumerate() {
            s += &std::format!(
                "{n} {i} {} {:.9e} {} {} {} {} {} {:.9e} {} {:.9e} {} {:.9e} {}\n",
                !matches!(q.valtype, ValType::Float) as i32,
                q.val.f,
                q.val.i,
                q.deactivated as i32,
                q.extend_range as i32,
                q.temposync as i32,
                q.absolute as i32,
                q.val_min.f,
                q.val_min.i,
                q.val_max.f,
                q.val_max.i,
                q.val_default.f,
                q.val_default.i
            );
        }
    }
    std::fs::write(std::format!("{dir}/rust_defaults.txt"), s).unwrap();
}

/// Unit-level C++ comparisons (BBD delay line, BBD nonlinearity, sinc delay line); needs the
/// `units` reference in /private/tmp/claude-501/riptide-ref/fx-surge. Run with `--ignored`.
#[test]
#[ignore]
fn cpp_ref_units() {
    use crate::local_bb::bbd::{BbdDelayLine, BbdNonlin};
    use crate::local_bb::fx_mod_control::SincDelayLine;
    let dir = "/private/tmp/claude-501/riptide-ref/fx-surge/out";
    let rd = |n: &str| -> Option<Vec<f32>> {
        let b = std::fs::read(std::format!("{dir}/{n}")).ok()?;
        Some(
            b.chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
        )
    };
    let cmp = |what: &str, a: &[f32], r: &[f32]| {
        let mut e = 0.0f32;
        let mut first = None;
        let mut pk = 0.0f32;
        for (i, (x, y)) in a.iter().zip(r).enumerate() {
            let d = (x - y).abs();
            if first.is_none() && d > 1e-5 {
                first = Some((i, *y, *x));
            }
            e = e.max(d);
            pk = pk.max(y.abs());
        }
        std::println!("{what:22}: max abs err {e:.3e} peak {pk:.3} first>1e-5 {first:?}");
    };
    if let Some(r) = rd("unit_wstables.f32") {
        let t = crate::local_bb::waveshapers::WsTables::new_boxed();
        let mut o = Vec::new();
        for tb in [&t.soft, &t.hard, &t.asym, &t.sine, &t.digital] {
            o.extend_from_slice(&tb[..]);
        }
        cmp("ws tables", &o, &r);
    }
    if let Some(r) = rd("unit_coeff.f32") {
        use crate::local_bb::filter_coeff::{CoeffKind, FilterCoefficientMaker, N_CM_COEFFS};
        let mut o = Vec::new();
        for sr in SRS {
            let st = Storage::new(sr);
            for kind in [
                CoeffKind::Bp12LegacyDriven,
                CoeffKind::Lp12Driven,
                CoeffKind::Hp12Driven,
            ] {
                let mut cm = FilterCoefficientMaker::default();
                cm.set_sample_rate_and_block_size(st.dsamplerate_os as f32, BLOCK_SIZE * 2);
                cm.reset();
                for k in 0..40 {
                    let fr = -30.0 + 2.0 * k as f32;
                    let re = 0.05 + 0.022 * k as f32;
                    cm.make_coeffs(fr, re, kind, &st, false);
                    o.extend_from_slice(&cm.c[..N_CM_COEFFS]);
                    o.extend_from_slice(&cm.dc[..N_CM_COEFFS]);
                }
            }
        }
        cmp("coeff maker", &o, &r);
        let mut worst = (0usize, 0.0f32);
        for (i, (a, b)) in o.iter().zip(&r).enumerate() {
            let d = (a - b).abs() / b.abs().max(1e-6);
            if d > worst.1 {
                worst = (i, d);
            }
        }
        std::println!(
            "coeff worst rel {:?} (sr/kind/step/C-or-dC/idx = {}/{}/{}/{}/{})",
            worst,
            worst.0 / (3 * 40 * 16),
            worst.0 / (40 * 16) % 3,
            worst.0 / 16 % 40,
            worst.0 / 8 % 2,
            worst.0 % 8
        );
    }
    for sr in [44100.0f32, 48000.0] {
        let input = |n: usize| {
            if n < 4000 {
                0.5 * (2.0 * core::f32::consts::PI * 220.0 * n as f32 / sr).sin()
                    + if n == 10 { 0.5 } else { 0.0 }
            } else {
                0.0
            }
        };
        if let Some(r) = rd(&std::format!("unit_bbd256_{}.f32", sr as i32)) {
            let mut d = BbdDelayLine::new(256);
            d.prepare(sr as f64);
            d.set_filter_freq(10000.0);
            d.set_delay_time(0.005);
            let mut o = Vec::new();
            for n in 0..6000 {
                if n == 128 {
                    d.set_filter_freq(7000.0);
                }
                d.set_delay_time(0.0032 + 0.001 * (n as f32 * 0.001).sin());
                o.push(d.process(input(n)));
            }
            cmp(&std::format!("bbd256 {sr}"), &o, &r);
        }
        if let Some(r) = rd(&std::format!("unit_nonlin_{}.f32", sr as i32)) {
            let mut nl = BbdNonlin::new();
            nl.reset(sr);
            let mut o = Vec::new();
            for drive in 0..3 {
                nl.set_drive(drive as f32 * 0.5);
                for n in 0..2000 {
                    let y = nl.process_sample([
                        input(n),
                        -input(n + 3),
                        2.0 * input(n + 5),
                        0.1 * input(n + 9),
                    ]);
                    o.extend_from_slice(&y);
                }
            }
            cmp(&std::format!("nonlin {sr}"), &o, &r);
        }
        if let Some(r) = rd(&std::format!("unit_biquad_{}.f32", sr as i32)) {
            let st = Storage::new(sr);
            let mut bq = crate::local_bb::biquad::BiquadFilter::new();
            bq.suspend();
            let om = bq.calc_omega_from_hz(&st, 20000.0);
            bq.coeff_lp(om, 0.7071);
            let mut o = Vec::new();
            for b in 0..100 {
                let om = bq.calc_omega_from_hz(&st, 20000.0);
                bq.coeff_lp(om, 0.7071);
                bq.coeff_instantize();
                bq.coeff_lp(
                    2.0 * core::f64::consts::PI * 17217.3f32 as f64 / st.samplerate as f64,
                    0.7071,
                );
                let mut l = [0.0f32; BLOCK_SIZE];
                let mut r2 = [0.0f32; BLOCK_SIZE];
                for i in 0..BLOCK_SIZE {
                    l[i] = input(b * 32 + i);
                    r2[i] = -input(b * 32 + i + 5);
                }
                bq.process_block(&mut l, &mut r2);
                o.extend_from_slice(&l);
                o.extend_from_slice(&r2);
            }
            cmp(&std::format!("biquad {sr}"), &o, &r);
        }
        if let Some(r) = rd(&std::format!("unit_sinc_{}.f32", sr as i32)) {
            let st = Storage::new(sr);
            let mut d = SincDelayLine::new(8192);
            let mut o = Vec::new();
            for n in 0..3000 {
                d.write(input(n));
                o.push(d.read(&st.sinc.sinctable, 200.0 + 50.0 * (n as f32 * 0.003).sin()));
            }
            cmp(&std::format!("sinc {sr}"), &o, &r);
        }
    }
}
