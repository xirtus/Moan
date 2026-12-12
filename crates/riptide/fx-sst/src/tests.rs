// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the sst-effects / Surge effect ports (GPL-3.0-or-later).
extern crate std;
use super::*;
use alloc::string::String;
use alloc::vec::Vec;
use symp_riptide_core::consts::BLOCK_SIZE;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::FxCtx;
use symp_riptide_core::params::{FxParams, PData, ValType};

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];

pub(crate) fn make_params(t: FxType) -> [Parameter; N_FX_PARAMS] {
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
    // Surge creates FX params with `deactivated = true` (Parameter::clear_flags); effects that
    // want a deactivatable param on clear it in init_default_values.
    for x in p.iter_mut() {
        x.deactivated = true;
    }
    assert!(init_ctrltypes(t, &mut p));
    assert!(init_default_values(t, &mut p));
    p
}

fn values_of(p: &[Parameter; N_FX_PARAMS]) -> [PData; N_FX_PARAMS] {
    core::array::from_fn(|i| p[i].val)
}

pub(crate) struct Rig {
    pub storage: Box<Storage>,
    pub params: [Parameter; N_FX_PARAMS],
    pub fx: Box<dyn Effect>,
}

impl Rig {
    pub fn new(t: FxType, sr: f32) -> Self {
        Self::with_params(t, sr, make_params(t))
    }
    pub fn with_params(t: FxType, sr: f32, params: [Parameter; N_FX_PARAMS]) -> Self {
        let storage = Storage::new(sr);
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
    pub fn run(&mut self, input: &dyn Fn(usize) -> f32, blocks: usize) -> Vec<f32> {
        self.run_lr(input, blocks).0
    }
    /// Returns (interleaved blocks L then R, L only, R only).
    pub fn run_lr(
        &mut self,
        input: &dyn Fn(usize) -> f32,
        blocks: usize,
    ) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let mut out = Vec::with_capacity(blocks * BLOCK_SIZE * 2);
        let mut lo = Vec::with_capacity(blocks * BLOCK_SIZE);
        let mut ro = Vec::with_capacity(blocks * BLOCK_SIZE);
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
            lo.extend_from_slice(&l);
            ro.extend_from_slice(&r);
        }
        (out, lo, ro)
    }
}

fn sine(sr: f32, hz: f32, amp: f32) -> impl Fn(usize) -> f32 {
    move |n| amp * (2.0 * core::f64::consts::PI * hz as f64 * n as f64 / sr as f64).sin() as f32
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
        assert!(spawn(t, &storage).is_some(), "{t:?}");
        assert!(effect_name(t).is_some());
        assert!(group_labels(t).is_some());
        let mut p = make_params(t);
        assert!(handle_streaming_mismatches(t, &mut p, 10, 30));
    }
    let mut p = make_params(FxType::Delay);
    for t in [
        FxType::Off,
        FxType::Distortion,
        FxType::Tape,
        FxType::Airwindows,
    ] {
        assert!(!init_ctrltypes(t, &mut p));
        assert!(!init_default_values(t, &mut p));
        assert!(!handle_streaming_mismatches(t, &mut p, 1, 2));
        assert!(spawn(t, &storage).is_none());
        assert!(effect_name(t).is_none());
    }
}

#[test]
fn labels_defaults_and_quirks() {
    for t in OWNED_TYPES {
        for x in make_params(t).iter() {
            assert!(!x.label.contains("Surge"), "{t:?}: {}", x.label);
        }
    }
    let p = make_params(FxType::Chorus4);
    assert_eq!(p[chorus::CH_TIME].label, "Time");
    assert_eq!(p[chorus::CH_TIME].val.f, -6.0);
    assert_eq!(
        p[chorus::CH_LOWCUT].ctrltype,
        Ct::freq_audible_deactivatable_hp
    );
    let p = make_params(FxType::Reverb);
    assert_eq!(p[reverb1::REV1_SHAPE].label, "Room Shape");
    assert_eq!(p[reverb1::REV1_HIGHCUT].val.f, 72.0);
    assert!(!p[reverb1::REV1_PREDELAY].modulateable);
    let p = make_params(FxType::Reverb2);
    assert!((p[reverb2::REV2_MIX].val.f - 0.33).abs() < 1e-6);
    assert_eq!(p[reverb2::REV2_DECAY_TIME].val.f, 0.75);
    let p = make_params(FxType::Phaser);
    assert_eq!(p[phaser::PH_STAGES].val.i, 4);
    assert_eq!(p[phaser::PH_STAGES].label, "Count");
    let p = make_params(FxType::RotarySpeaker);
    // configureControlsFromFXMetadata overwrites the 0.7 rotor default with 0 (upstream)
    assert_eq!(p[rotary_speaker::ROT_ROTOR_RATE].val_default.f, 0.0);
    assert!((p[rotary_speaker::ROT_MIX].val.f - 0.33).abs() < 1e-6);
    let p = make_params(FxType::Treemonster);
    assert_eq!(p[treemonster::TM_HP].label, "High Cut"); // upstream metadata label swap
    assert_eq!(p[treemonster::TM_THRESHOLD].val.f, -24.0);
    let p = make_params(FxType::Bonsai);
    assert_eq!(p[bonsai::B_NOISE_GAIN].val.f, -12.0);
    assert_eq!(p[bonsai::B_BASS_BOOST].label, "Amount");
    let p = make_params(FxType::FloatyDelay);
    assert!((p[floaty_delay::FLD_TIME].val.f + 1.73697).abs() < 1e-6);
    assert_eq!(p[floaty_delay::FLD_CUTOFF].val.f, 0.0);
    let p = make_params(FxType::Flanger);
    assert_eq!(p[flanger::FL_VOICE_BASEPITCH].val.f, 60.0);
    assert!((p[flanger::FL_MIX].val.f - 0.8).abs() < 1e-6);
}

#[test]
fn streaming_fixups() {
    let mut p = make_params(FxType::Phaser);
    p[phaser::PH_MOD_WAVE].val.i = 3;
    handle_streaming_mismatches(FxType::Phaser, &mut p, 29, 30);
    assert_eq!(p[phaser::PH_MOD_WAVE].val.i, 5);
    assert_eq!(p[phaser::PH_STEREO].val.f, 1.0);
    let mut p = make_params(FxType::Phaser);
    handle_streaming_mismatches(FxType::Phaser, &mut p, 13, 30);
    assert_eq!(p[phaser::PH_STAGES].val.i, 4);
    assert!(p[phaser::PH_TONE].deactivated);
    let mut p = make_params(FxType::RotarySpeaker);
    handle_streaming_mismatches(FxType::RotarySpeaker, &mut p, 12, 30);
    assert!(p[rotary_speaker::ROT_DRIVE].deactivated);
    assert_eq!(p[rotary_speaker::ROT_ROTOR_RATE].val.f, 0.7);
}

#[test]
fn all_effects_sane_at_all_rates() {
    for t in OWNED_TYPES {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            let out = rig.run(&sine(sr, 220.0, 0.5), 400);
            assert_sane(&out, 8.0, &alloc::format!("{t:?} @ {sr}"));
            assert!(peak(&out) > 1e-3, "{t:?} at {sr}: no output");
        }
    }
}

#[test]
fn silence_in_silence_out() {
    for t in OWNED_TYPES {
        for sr in SRS {
            let mut rig = Rig::new(t, sr);
            let out = rig.run(&|_| 0.0, 200);
            assert_sane(&out, 1e-6, &alloc::format!("{t:?} @ {sr}"));
        }
    }
}

#[test]
fn tails_decay() {
    for t in OWNED_TYPES {
        let sr = 48000.0;
        let mut rig = Rig::new(t, sr);
        rig.run(&sine(sr, 330.0, 0.5), 200);
        let tail = rig.run(&|_| 0.0, 6000); // 4 s
        let last = &tail[tail.len() - 20 * BLOCK_SIZE * 2..];
        assert_sane(&tail, 8.0, &alloc::format!("{t:?} tail"));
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
        if base[i].valtype != ValType::Float {
            lo[i].val.i = base[i].val_min.i;
            hi[i].val.i = base[i].val_max.i;
            beyond[i].val.i = base[i].val_max.i;
            continue;
        }
        lo[i].val.f = base[i].val_min.f;
        hi[i].val.f = base[i].val_max.f;
        beyond[i].val.f = if base[i].ctrltype == Ct::decibel_narrow {
            base[i].val_max.f
        } else {
            base[i].val_max.f + (base[i].val_max.f - base[i].val_min.f)
        };
    }
    let mut deact = hi.clone();
    for p in deact.iter_mut() {
        p.deactivated = true;
        p.extend_range = true;
        p.deform_type = 1;
    }
    alloc::vec![lo, hi, beyond, deact]
}

#[test]
fn parameter_extremes() {
    for t in OWNED_TYPES {
        for sr in SRS {
            for (k, params) in extremes(t).into_iter().enumerate() {
                let mut rig = Rig::with_params(t, sr, params);
                let out = rig.run(&sine(sr, 110.0, 1.0), 150);
                assert_sane(&out, 4096.0, &alloc::format!("{t:?} extreme {k} @ {sr}"));
                let loud = rig.run(&|n| if n % 64 < 32 { 4.0 } else { -4.0 }, 40);
                assert_sane(
                    &loud,
                    1.0e5,
                    &alloc::format!("{t:?} extreme {k} loud @ {sr}"),
                );
            }
        }
    }
}

#[test]
fn suspend_and_sample_rate_reset() {
    for t in OWNED_TYPES {
        let mut rig = Rig::new(t, 48000.0);
        rig.run(&sine(48000.0, 330.0, 0.5), 50);
        rig.fx.suspend();
        let out = rig.run(&|_| 0.0, 50);
        assert_sane(&out, 8.0, &alloc::format!("{t:?} after suspend"));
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
        let out = rig.run(&sine(96000.0, 330.0, 0.5), 100);
        assert_sane(&out, 8.0, &alloc::format!("{t:?} after sr reset"));
    }
}

/// Zero-crossing frequency estimate of a signal.
fn zc_freq(x: &[f32], sr: f32) -> f32 {
    let mut first = None;
    let mut last = 0;
    let mut n = 0;
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            if first.is_none() {
                first = Some(i);
            }
            last = i;
            n += 1;
        }
    }
    let first = first.unwrap();
    (n - 1) as f32 * sr / (last - first) as f32
}

fn impulse_peak(t: FxType, sr: f32, params: [Parameter; N_FX_PARAMS], blocks: usize) -> usize {
    let mut rig = Rig::with_params(t, sr, params);
    let (_, l, _) = rig.run_lr(&|n| if n == 0 { 1.0 } else { 0.0 }, blocks);
    let mut best = 1;
    for i in 1..l.len() {
        if l[i].abs() > l[best].abs() {
            best = i;
        }
    }
    best
}

#[test]
fn delay_time_is_right() {
    for sr in SRS {
        let mut p = make_params(FxType::Delay);
        p[delay::DLY_TIME_LEFT].val.f = -2.0; // 2^-2 s
        p[delay::DLY_TIME_RIGHT].val.f = -2.0;
        p[delay::DLY_FEEDBACK].val.f = 0.0;
        p[delay::DLY_CROSSFEED].val.f = 0.0;
        p[delay::DLY_MOD_DEPTH].val.f = 0.0;
        p[delay::DLY_LOWCUT].deactivated = true;
        p[delay::DLY_HIGHCUT].deactivated = true;
        p[delay::DLY_MIX].val.f = 1.0;
        let pk = impulse_peak(FxType::Delay, sr, p, (sr as usize / 2) / BLOCK_SIZE);
        let want = 0.25 * sr;
        // a few samples short at 96 kHz, identical in the C++ (see cpp_compare)
        assert!(
            (pk as f32 - want).abs() <= 2.0 + want * 2.0e-4,
            "delay @ {sr}: peak at {pk}, want {want}"
        );
    }
}

#[test]
fn floaty_delay_time_is_right() {
    for sr in SRS {
        let mut p = make_params(FxType::FloatyDelay);
        p[floaty_delay::FLD_TIME].val.f = -2.0;
        p[floaty_delay::FLD_FEEDBACK].val.f = 0.0;
        p[floaty_delay::FLD_CUTOFF].val.f = 30.0;
        p[floaty_delay::FLD_MIX].val.f = 1.0;
        let pk = impulse_peak(FxType::FloatyDelay, sr, p, (sr as usize / 2) / BLOCK_SIZE);
        let want = 0.25 * sr;
        // Upstream's playrate lerp is not first-run instantized, so the first block ramps the
        // rate 0 -> 1 and leaves the read head ~16 samples behind for good (same in the C++).
        assert!(
            (pk as f32 - want).abs() <= 24.0,
            "floaty @ {sr}: peak at {pk}, want {want}"
        );
    }
}

#[test]
fn chorus_and_reverbs_dry_at_zero_mix() {
    for (t, mix) in [
        (FxType::Chorus4, chorus::CH_MIX),
        (FxType::Reverb, reverb1::REV1_MIX),
        (FxType::Reverb2, reverb2::REV2_MIX),
    ] {
        let sr = 48000.0;
        let mut p = make_params(t);
        p[mix].val.f = 0.0;
        let mut rig = Rig::with_params(t, sr, p);
        let inp = sine(sr, 440.0, 0.5);
        let (_, l, _) = rig.run_lr(&inp, 200);
        // after the mix lerp settles, output == input
        for i in 64 * BLOCK_SIZE..l.len() {
            assert!((l[i] - inp(i)).abs() < 1e-6, "{t:?} not dry at {i}");
        }
    }
}

#[test]
fn treemonster_tracks_pitch() {
    for sr in SRS {
        for hz in [110.0f32, 220.0, 440.0] {
            let mut p = make_params(FxType::Treemonster);
            p[treemonster::TM_RING_MIX].val.f = 0.0;
            p[treemonster::TM_MIX].val.f = 1.0;
            p[treemonster::TM_SPEED].val.f = 1.0;
            p[treemonster::TM_THRESHOLD].val.f = -96.0;
            let mut rig = Rig::with_params(FxType::Treemonster, sr, p);
            let (_, l, _) = rig.run_lr(&sine(sr, hz, 0.5), (sr as usize) / BLOCK_SIZE);
            let tail = &l[l.len() / 2..];
            let f = zc_freq(tail, sr);
            assert!(
                (f / hz - 1.0).abs() < 0.02,
                "treemonster @ {sr}: tracked {f}, want {hz}"
            );
            // pitch +12 doubles the oscillator
            let mut p = make_params(FxType::Treemonster);
            p[treemonster::TM_RING_MIX].val.f = 0.0;
            p[treemonster::TM_SPEED].val.f = 1.0;
            p[treemonster::TM_THRESHOLD].val.f = -96.0;
            p[treemonster::TM_PITCH].val.f = 12.0;
            let mut rig = Rig::with_params(FxType::Treemonster, sr, p);
            let (_, l, _) = rig.run_lr(&sine(sr, hz, 0.5), (sr as usize) / BLOCK_SIZE);
            let f = zc_freq(&l[l.len() / 2..], sr);
            assert!(
                (f / (2.0 * hz) - 1.0).abs() < 0.02,
                "treemonster +12 @ {sr}: {f}"
            );
        }
    }
}

#[test]
fn phaser_allpass_preserves_level_without_feedback() {
    // A phaser with mix 1 is a chain of all-passes: a steady sine keeps its amplitude.
    for sr in SRS {
        let mut p = make_params(FxType::Phaser);
        p[phaser::PH_MIX].val.f = 1.0;
        p[phaser::PH_FEEDBACK].val.f = 0.0;
        p[phaser::PH_MOD_DEPTH].val.f = 0.0;
        p[phaser::PH_TONE].deactivated = true;
        let mut rig = Rig::with_params(FxType::Phaser, sr, p);
        let (_, l, _) = rig.run_lr(&sine(sr, 1000.0, 0.5), (sr as usize) / BLOCK_SIZE / 2);
        let pk = peak(&l[l.len() / 2..]);
        assert!((pk - 0.5).abs() < 0.01, "phaser @ {sr}: peak {pk}");
    }
}

#[test]
fn rotary_horn_rate_modulates_at_the_right_speed() {
    // Tremolo only, no doppler / drive: the horn amplitude envelope runs at 2^horn_rate Hz.
    let sr = 48000.0;
    let mut p = make_params(FxType::RotarySpeaker);
    p[rotary_speaker::ROT_HORN_RATE].val.f = 2.0; // 4 Hz
    p[rotary_speaker::ROT_TREMOLO].val.f = 1.0;
    p[rotary_speaker::ROT_DOPPLER].val.f = 0.0;
    p[rotary_speaker::ROT_MIX].val.f = 1.0;
    p[rotary_speaker::ROT_DRIVE].deactivated = true;
    let mut rig = Rig::with_params(FxType::RotarySpeaker, sr, p);
    let (_, l, _) = rig.run_lr(&sine(sr, 3000.0, 0.5), 2 * (sr as usize) / BLOCK_SIZE);
    // block-peak envelope, then count its maxima
    let env: Vec<f32> = l.chunks(BLOCK_SIZE * 4).map(peak).collect();
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let centred: Vec<f32> = env.iter().map(|x| x - mean).collect();
    let f = zc_freq(&centred[centred.len() / 4..], sr / (BLOCK_SIZE * 4) as f32);
    assert!((f - 4.0).abs() < 0.3, "rotary tremolo at {f} Hz");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn rcp_emulation_matches_neon() {
    use crate::local_bb::ops::{frecpe, frecps};
    use core::arch::aarch64::{vrecpes_f32, vrecpss_f32};
    let mut x = 1u32;
    let mut checked = 0;
    while x < 0xffff_0000 {
        let f = f32::from_bits(x);
        let (want_e, want_s) = unsafe { (vrecpes_f32(f), vrecpss_f32(vrecpes_f32(f), f)) };
        let got_e = frecpe(f);
        assert!(
            got_e.to_bits() == want_e.to_bits() || (got_e.is_nan() && want_e.is_nan()),
            "frecpe({f:e}) {got_e:e} != {want_e:e}"
        );
        let got_s = frecps(got_e, f);
        assert!(
            got_s.to_bits() == want_s.to_bits()
                || (got_s.is_nan() && want_s.is_nan())
                || !f.is_finite()
                || !got_e.is_finite()
                || got_e == 0.0,
            "frecps({f:e}) {got_s:e} != {want_s:e}"
        );
        x = x.wrapping_add(4093);
        checked += 1;
    }
    assert!(checked > 1_000_000);
}

#[test]
fn nimbus_labels_defaults_and_dynamics() {
    use crate::nimbus::*;
    let p = make_params(FxType::Nimbus);
    let labels: Vec<&str> = p[..12].iter().map(|x| x.label).collect();
    assert_eq!(
        labels,
        [
            "Mode", "Quality", "Position", "Size", "Pitch", "Density", "Texture", "Spread",
            "Freeze", "Feedback", "Reverb", "Mix"
        ]
    );
    assert_eq!(p[NMB_MODE].ctrltype, Ct::nimbusmode);
    assert_eq!(p[NMB_MODE].val_max.i, 3);
    assert_eq!(
        p[NMB_SIZE].ctrltype,
        Ct::percent_bipolar_w_dynamic_unipolar_formatting
    );
    assert_eq!(p[NMB_SIZE].val_default.f, 0.0); // 0.5 overwritten by the metadata default
    assert_eq!(p[NMB_MIX].val_default.f, 0.5);
    assert_eq!(p[NMB_MIX].val.f, 0.5);
    assert_eq!(p[NMB_PITCH].ctrltype, Ct::pitch4oct);
    assert_eq!(p[NMB_FREEZE].ctrltype, Ct::float_toggle);
    assert_eq!(group_labels(FxType::Nimbus).unwrap()[3], ("Output", 27));
    let mut p = p;
    assert_eq!(dynamic_name(&p, NMB_DENSITY), Some("Density"));
    assert!(dynamic_bipolar(&p, NMB_DENSITY) && !dynamic_bipolar(&p, NMB_TEXTURE));
    assert!(!spread_dynamically_deactivated(&p));
    p[NMB_MODE].val.i = 2;
    assert_eq!(dynamic_name(&p, NMB_DENSITY), Some("Diffusion"));
    assert_eq!(dynamic_name(&p, NMB_TEXTURE), Some("Filter"));
    assert!(dynamic_bipolar(&p, NMB_TEXTURE));
    assert!(spread_dynamically_deactivated(&p));
    p[NMB_MODE].val.i = 3;
    assert_eq!(dynamic_name(&p, NMB_SIZE), Some("Warp"));
    assert_eq!(dynamic_name(&p, NMB_DENSITY), Some("Smear"));
    assert!(dynamic_bipolar(&p, NMB_DENSITY) && !dynamic_bipolar(&p, NMB_SIZE));
}

#[test]
fn nimbus_every_mode_and_quality() {
    use crate::nimbus::*;
    for sr in SRS {
        for mode in 0..4 {
            for quality in 0..4 {
                let mut p = make_params(FxType::Nimbus);
                p[NMB_MODE].val.i = mode;
                p[NMB_QUALITY].val.i = quality;
                p[NMB_MIX].val.f = 1.0;
                p[NMB_DENSITY].val.f = 0.5;
                p[NMB_FEEDBACK].val.f = 0.3;
                p[NMB_REVERB].val.f = 0.3;
                let what = alloc::format!("nimbus mode {mode} quality {quality} @ {sr}");
                let mut rig = Rig::with_params(FxType::Nimbus, sr, p.clone());
                let out = rig.run(&sine(sr, 330.0, 0.5), (sr as usize) / BLOCK_SIZE);
                assert_sane(&out, 4.0, &what);
                assert!(peak(&out[out.len() / 2..]) > 1e-2, "{what}: silent");
                // silence in -> silence out
                let mut rig = Rig::with_params(FxType::Nimbus, sr, p);
                let out = rig.run(&|_| 0.0, 300);
                assert_sane(&out, 1e-6, &alloc::format!("{what} silent input"));
            }
        }
    }
}

#[test]
fn nimbus_dry_at_zero_mix_and_pitch_shift_frequency() {
    use crate::nimbus::*;
    for sr in SRS {
        // mix 0: the wet path is faded out completely
        let mut p = make_params(FxType::Nimbus);
        p[NMB_MIX].val.f = 0.0;
        let mut rig = Rig::with_params(FxType::Nimbus, sr, p);
        let input = sine(sr, 440.0, 0.5);
        let (_, l, _) = rig.run_lr(&input, 400);
        let n = l.len();
        for i in n - 1000..n {
            assert!(
                (l[i] - input(i)).abs() < 1e-6,
                "nimbus mix 0 @ {sr}: {} vs {}",
                l[i],
                input(i)
            );
        }
        // Looping delay with open filters: the pitch shifter moves 440 Hz by the pitch param.
        for (pitch, want) in [(0.0f32, 440.0f32), (12.0, 880.0), (-12.0, 220.0)] {
            let mut p = make_params(FxType::Nimbus);
            p[NMB_MODE].val.i = 2;
            p[NMB_MIX].val.f = 1.0;
            p[NMB_TEXTURE].val.f = 0.0; // 0.5 after the bipolar mapping: lowpass and highpass open
            p[NMB_DENSITY].val.f = -1.0; // no diffusion
            p[NMB_SIZE].val.f = 1.0; // longest shifter window, fewest crossfade sidebands
            p[NMB_PITCH].val.f = pitch;
            let mut rig = Rig::with_params(FxType::Nimbus, sr, p);
            let (_, l, _) = rig.run_lr(&sine(sr, 440.0, 0.3), (2 * sr as usize) / BLOCK_SIZE);
            // The shifter's two crossfaded taps smear zero crossings; find the spectral peak.
            let tail = &l[l.len() / 2..];
            let mut best = (0.0f64, 0.0f32);
            for k in 20..=400 {
                let f = k as f32 * 5.0;
                let pw = goertzel(tail, sr, f);
                if pw > best.0 {
                    best = (pw, f);
                }
            }
            assert!(
                (best.1 / want - 1.0).abs() < 0.03,
                "nimbus pitch {pitch} @ {sr}: spectral peak {} Hz, want {want}",
                best.1
            );
        }
    }
}

fn goertzel(x: &[f32], sr: f32, hz: f32) -> f64 {
    let w = 2.0 * core::f64::consts::PI * hz as f64 / sr as f64;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (n, v) in x.iter().enumerate() {
        re += *v as f64 * (w * n as f64).cos();
        im -= *v as f64 * (w * n as f64).sin();
    }
    (re * re + im * im) / (x.len() as f64 * x.len() as f64)
}
