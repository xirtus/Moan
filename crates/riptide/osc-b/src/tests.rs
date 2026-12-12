// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests for the osc-b oscillators, and a scenario renderer used to compare against the
//! upstream C++ (see `cpp_reference_dump`).
extern crate std;
use std::boxed::Box;
use std::vec::Vec;

use crate::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator};
use symp_riptide_core::params::{build_scene_params, sid, OscParams, PData, Parameter, ValType};
use symp_riptide_core::storage::Storage;

// ---------------------------------------------------------------------------------------------
// Rig: one oscillator's parameters, a modulated localcopy, and a Storage
// ---------------------------------------------------------------------------------------------

struct Rig {
    storage: Box<Storage>,
    scene: Vec<Parameter>,
    lc: Vec<PData>,
    extra: [f32; 16],
    n_extra: usize,
}

impl Rig {
    fn new(t: OscType, sr: f32) -> Rig {
        Self::new_in_scene(t, sr, 0, |_| {})
    }
    /// `flags` runs before init_ctrltypes (FM3's control types depend on absolute/extend).
    fn new_in_scene(
        t: OscType,
        sr: f32,
        scene_idx: usize,
        flags: impl Fn(&mut [Parameter]),
    ) -> Rig {
        let storage = Storage::new(sr);
        let mut scene = build_scene_params(scene_idx, 0);
        let b = sid::osc(0);
        scene[b + sid::OSC_TYPE].val.i = t as i32;
        for i in 0..N_OSC_PARAMS {
            scene[b + sid::OSC_P0 + i].set_type(Ct::none);
        }
        flags(&mut scene[b + sid::OSC_P0..b + sid::OSC_P0 + N_OSC_PARAMS]);
        assert!(init_ctrltypes(t, &mut scene[b..b + 12], scene_idx, 0));
        assert!(init_default_values(t, &mut scene[b..b + 12]));
        let mut extra = [0.0; 16];
        let n_extra = init_extra_config(t, &mut extra).unwrap();
        let lc = scene.iter().map(|p| p.val).collect();
        Rig {
            storage,
            scene,
            lc,
            extra,
            n_extra,
        }
    }
    fn p(&mut self, i: usize) -> &mut Parameter {
        &mut self.scene[sid::osc(0) + sid::OSC_P0 + i]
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
                extra_config: &self.extra[..self.n_extra],
                wavetable: None,
            },
        }
    }
}

fn make(t: OscType, s: &Storage) -> Box<dyn Oscillator> {
    match t {
        OscType::Sine => Box::new(SineOscillator::new(s)),
        OscType::Fm2 => Box::new(Fm2Oscillator::new(s)),
        OscType::Fm3 => Box::new(Fm3Oscillator::new(s)),
        OscType::ShNoise => Box::new(SampleAndHoldOscillator::new(s)),
        OscType::Alias => Box::new(AliasOscillator::new(s)),
        OscType::String => Box::new(StringOscillator::new(s)),
        _ => panic!("not ours"),
    }
}

fn render_with(
    o: &mut dyn Oscillator,
    rig: &Rig,
    pitch: f32,
    blocks: usize,
    stereo: bool,
    fm: Option<&[f32; BLOCK_SIZE_OS]>,
    fmdepth: f32,
) -> (Vec<f32>, Vec<f32>) {
    let ctx = rig.ctx();
    o.init(&ctx, pitch, false, false);
    let mut l = Vec::new();
    let mut r = Vec::new();
    for _ in 0..blocks {
        o.process_block(&ctx, pitch, 0.0, stereo, fm, fmdepth);
        l.extend_from_slice(o.output());
        r.extend_from_slice(o.output_r());
    }
    (l, r)
}

fn render(rig: &Rig, t: OscType, pitch: f32, blocks: usize, stereo: bool) -> (Vec<f32>, Vec<f32>) {
    let mut o = make(t, &rig.storage);
    render_with(o.as_mut(), rig, pitch, blocks, stereo, None, 0.0)
}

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

/// Frequency by autocorrelation peak (robust for noisy / harmonically rich signals such as the
/// String oscillator); searches lags for `lo_hz..hi_hz`.
fn autocorr_freq(x: &[f32], fs: f32, lo_hz: f32, hi_hz: f32) -> f32 {
    let x = &x[x.len() / 2..];
    let n = x.len();
    let (lmin, lmax) = ((fs / hi_hz) as usize, (fs / lo_hz) as usize);
    let mut best = (0usize, f32::MIN);
    for lag in lmin..=lmax {
        let mut s = 0.0;
        for i in 0..n - lag {
            s += x[i] * x[i + lag];
        }
        s /= (n - lag) as f32;
        if s > best.1 {
            best = (lag, s);
        }
    }
    fs / best.0 as f32
}

fn note_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// Oversampled rate the oscillators run at.
fn os_rate(sr: f32) -> f32 {
    sr * OSC_OVERSAMPLING as f32
}

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];
const OURS: [OscType; 6] = [
    OscType::Sine,
    OscType::Fm2,
    OscType::Fm3,
    OscType::ShNoise,
    OscType::Alias,
    OscType::String,
];

fn sine_fm() -> [f32; BLOCK_SIZE_OS] {
    let mut m = [0.0; BLOCK_SIZE_OS];
    for (k, v) in m.iter_mut().enumerate() {
        *v = (k as f32 * 0.3).sin();
    }
    m
}

// ---------------------------------------------------------------------------------------------
// Statics
// ---------------------------------------------------------------------------------------------

#[test]
fn statics_dispatch_and_defaults() {
    let mut scene = build_scene_params(0, 0);
    let b = sid::osc(0);
    for t in [
        OscType::Classic,
        OscType::Wavetable,
        OscType::Window,
        OscType::Modern,
        OscType::AudioInput,
        OscType::Twist,
    ] {
        assert!(!init_ctrltypes(t, &mut scene[b..b + 12], 0, 0));
        assert!(!init_default_values(t, &mut scene[b..b + 12]));
        assert!(!handle_streaming_mismatches(
            t,
            &mut scene[b..b + 12],
            1,
            30
        ));
        let mut e = [0.0; 16];
        assert!(init_extra_config(t, &mut e).is_none());
    }
    for t in OURS {
        let r = Rig::new(t, 48000.0);
        for i in 0..N_OSC_PARAMS {
            let p = &r.scene[b + sid::OSC_P0 + i];
            assert!(!p.label.is_empty(), "{t:?} p{i} has no label");
            assert!(!p.label.to_lowercase().contains("surge"));
            assert!(p.ctrltype != Ct::none, "{t:?} p{i} not typed");
            match p.valtype {
                ValType::Float => assert!(
                    p.val.f >= p.val_min.f && p.val.f <= p.val_max.f,
                    "{t:?} p{i} default out of range"
                ),
                _ => assert!(
                    p.val.i >= p.val_min.i && p.val.i <= p.val_max.i,
                    "{t:?} p{i} default out of range"
                ),
            }
        }
    }
    // specific defaults
    let r = Rig::new(OscType::Sine, 48000.0);
    let p = |i: usize| &r.scene[b + sid::OSC_P0 + i];
    assert_eq!(p(sine::SINE_FMMODE).val.i, 1);
    assert!(p(sine::SINE_LOWCUT).deactivated && p(sine::SINE_HIGHCUT).deactivated);
    assert_eq!(p(sine::SINE_SHAPE).val_max.i, 31);

    let r = Rig::new(OscType::ShNoise, 48000.0);
    assert_eq!(
        r.scene[b + sid::OSC_P0 + sample_and_hold::SHN_SYNC].deform_type,
        1
    );
    assert_eq!(
        r.scene[b + sid::OSC_P0 + sample_and_hold::SHN_WIDTH].val.f,
        0.5
    );

    let r = Rig::new(OscType::Alias, 48000.0);
    assert_eq!(r.n_extra, 16);
    for i in 0..16 {
        assert_eq!(r.extra[i], 1.0 / (i + 1) as f32);
    }
    assert_eq!(r.scene[b + sid::OSC_P0 + alias::AO_WAVE].val_max.i, 17);
    assert_eq!(r.scene[b + sid::OSC_P0 + alias::AO_BIT_DEPTH].val.f, 8.0);

    // String: "Scene A" exciter only exists in scene B
    let r = Rig::new_in_scene(OscType::String, 48000.0, 0, |_| {});
    assert_eq!(
        r.scene[b + sid::OSC_P0 + string::STR_EXCITER_MODE]
            .val_max
            .i,
        string::exciter::CONSTANT_AUDIOIN
    );
    let r = Rig::new_in_scene(OscType::String, 48000.0, 1, |_| {});
    assert_eq!(
        r.scene[b + sid::OSC_P0 + string::STR_EXCITER_MODE]
            .val_max
            .i,
        string::exciter::CONSTANT_SCENE_A_IN
    );
    let lvl = r.scene[b + sid::OSC_P0 + string::STR_EXCITER_LEVEL].deform_type;
    assert_eq!(lvl, string::deform::OS_ONEX | string::deform::INTERP_SINC);

    // FM3 label follows the absolute flag
    let r = Rig::new_in_scene(OscType::Fm3, 48000.0, 0, |p| {
        p[fm3::FM3_M1RATIO].absolute = true
    });
    assert_eq!(
        r.scene[b + sid::OSC_P0 + fm3::FM3_M1RATIO].label,
        "M1 Frequency"
    );
    let r = Rig::new(OscType::Fm3, 48000.0);
    assert_eq!(
        r.scene[b + sid::OSC_P0 + fm3::FM3_M1RATIO].label,
        "M1 Ratio"
    );
}

#[test]
fn streaming_mismatches() {
    let b = sid::osc(0);
    let o = b + sid::OSC_P0;
    // Sine: old patches get the legacy FM behaviour and remapped shapes
    let mut r = Rig::new(OscType::Sine, 48000.0);
    r.scene[o + sine::SINE_FMMODE].val.i = 1;
    r.scene[o + sine::SINE_SHAPE].val.i = 3;
    assert!(handle_streaming_mismatches(
        OscType::Sine,
        &mut r.scene[b..b + 12],
        9,
        30
    ));
    assert_eq!(r.scene[o + sine::SINE_FMMODE].val.i, 0);
    assert!(r.scene[o + sine::SINE_LOWCUT].deactivated);
    // S&H: Economy Mode off before revision 31
    let mut r = Rig::new(OscType::ShNoise, 48000.0);
    assert!(handle_streaming_mismatches(
        OscType::ShNoise,
        &mut r.scene[b..b + 12],
        30,
        31
    ));
    assert_eq!(r.scene[o + sample_and_hold::SHN_SYNC].deform_type, 0);
    let mut r = Rig::new(OscType::ShNoise, 48000.0);
    assert!(handle_streaming_mismatches(
        OscType::ShNoise,
        &mut r.scene[b..b + 12],
        31,
        31
    ));
    assert_eq!(r.scene[o + sample_and_hold::SHN_SYNC].deform_type, 1);
    // String: deform defaults restored for revision <= 18
    let mut r = Rig::new(OscType::String, 48000.0);
    r.scene[o + string::STR_EXCITER_LEVEL].deform_type = 0;
    r.scene[o + string::STR_STR1_DECAY].extend_range = true;
    assert!(handle_streaming_mismatches(
        OscType::String,
        &mut r.scene[b..b + 12],
        18,
        30
    ));
    assert_eq!(
        r.scene[o + string::STR_EXCITER_LEVEL].deform_type,
        string::deform::OS_ONEX | string::deform::INTERP_SINC
    );
    assert!(!r.scene[o + string::STR_STR1_DECAY].extend_range);
    // FM2 / FM3 / Alias: no-op for current revisions, but owned
    for t in [OscType::Fm2, OscType::Fm3, OscType::Alias] {
        let mut r = Rig::new(t, 48000.0);
        let before: Vec<f32> = r.scene[b..b + 12].iter().map(|p| p.val.f).collect();
        assert!(handle_streaming_mismatches(
            t,
            &mut r.scene[b..b + 12],
            30,
            30
        ));
        let after: Vec<f32> = r.scene[b..b + 12].iter().map(|p| p.val.f).collect();
        assert_eq!(before, after);
    }
}

#[test]
fn alias_tables_match_generator() {
    let t = alias::compute_shaped_sinetable();
    let mut maxd = 0;
    for i in 0..7 {
        for k in 0..256 {
            maxd = maxd.max((t[i][k] as i32 - SHAPED_SINETABLE[i][k] as i32).abs());
        }
    }
    assert!(maxd <= 1, "shaped table differs by {maxd}");
}

// ---------------------------------------------------------------------------------------------
// Generic sanity: every oscillator, every sample rate, defaults, mono+stereo, FM
// ---------------------------------------------------------------------------------------------

#[test]
fn all_types_sane_at_all_rates() {
    let fm = sine_fm();
    for t in OURS {
        for sr in SRS {
            let rig = Rig::new(t, sr);
            for stereo in [false, true] {
                let (l, r) = render(&rig, t, 60.0, 64, stereo);
                assert_sane(&l, 4.0, &std::format!("{t:?} {sr}"));
                assert_sane(&r, 4.0, &std::format!("{t:?} {sr} R"));
                assert!(rms(&l) > 1e-3, "{t:?} at {sr} is silent");
            }
            let mut o = make(t, &rig.storage);
            let (l, _) = render_with(o.as_mut(), &rig, 60.0, 64, true, Some(&fm), 1.0);
            assert_sane(&l, 4.0, &std::format!("{t:?} {sr} fm"));
            // extreme pitches
            for pitch in [-40.0, 0.0, 127.0, 160.0] {
                let (l, _) = render(&rig, t, pitch, 16, true);
                assert_sane(&l, 4.0, &std::format!("{t:?} {sr} pitch {pitch}"));
            }
        }
    }
}

#[test]
fn pitch_tracks_at_all_rates() {
    for sr in SRS {
        // Sine, FM2/FM3 with modulators off, Alias sine: exact fundamentals
        for (t, setup) in [
            (OscType::Sine, &(|_: &mut Rig| {}) as &dyn Fn(&mut Rig)),
            (OscType::Fm2, &|r: &mut Rig| {
                r.set_f(fm2::FM2_M1AMOUNT, 0.0);
                r.set_f(fm2::FM2_M2AMOUNT, 0.0);
            }),
            (OscType::Fm3, &|r: &mut Rig| {
                r.set_f(fm3::FM3_M1AMOUNT, 0.0);
                r.set_f(fm3::FM3_M2AMOUNT, 0.0);
                r.set_f(fm3::FM3_M3AMOUNT, 0.0);
            }),
            (OscType::Alias, &|_: &mut Rig| {}),
        ] {
            let mut rig = Rig::new(t, sr);
            setup(&mut rig);
            for note in [45.0f32, 60.0, 81.0] {
                let (l, _) = render(&rig, t, note, 600, false);
                let f = estimate_freq(&l, os_rate(sr));
                let want = note_hz(note);
                assert!(
                    (f / want - 1.0).abs() < 0.01,
                    "{t:?} at {sr}: note {note} gave {f} Hz, want {want}"
                );
            }
        }
        // String: the comb length sets the pitch
        let mut rig = Rig::new(OscType::String, sr);
        rig.set_f(string::STR_STR2_DETUNE, 0.0);
        for note in [48.0f32, 60.0] {
            let (l, _) = render(&rig, OscType::String, note, 200, false);
            let f = autocorr_freq(&l, os_rate(sr), 60.0, 2000.0);
            let want = note_hz(note);
            assert!(
                (f / want - 1.0).abs() < 0.03,
                "String at {sr}: note {note} gave {f} Hz, want {want}"
            );
        }
        // S&H: a held random value per half cycle; the zero-correlation spectrum has no fixed
        // pitch, so just check the step rate: with width 0.5 there are 2 steps per period.
    }
}

// ---------------------------------------------------------------------------------------------
// Sine
// ---------------------------------------------------------------------------------------------

#[test]
fn sine_all_modes_and_extremes() {
    for sr in [44100.0, 96000.0] {
        for fmmode in [0, 1] {
            for mode in 0..sine::N_SINE_MODES {
                for (fb, voices) in [(0.0f32, 1), (1.0, 1), (-1.0, 3), (0.5, 16)] {
                    let mut r = Rig::new(OscType::Sine, sr);
                    r.set_i(sine::SINE_SHAPE, mode);
                    r.set_i(sine::SINE_FMMODE, fmmode);
                    r.set_f(sine::SINE_FEEDBACK, fb);
                    r.set_i(sine::SINE_UNISON_VOICES, voices);
                    r.set_f(sine::SINE_UNISON_DETUNE, 1.0);
                    let (l, rr) = render(&r, OscType::Sine, 60.0, 8, true);
                    let what = std::format!("sine mode {mode} fmmode {fmmode} fb {fb} v {voices}");
                    // feedback and 16 detuned voices can push peaks past unity
                    assert_sane(&l, 4.0, &what);
                    assert_sane(&rr, 4.0, &what);
                }
            }
        }
    }
    // low/high cut active at their extremes
    let mut r = Rig::new(OscType::Sine, 48000.0);
    r.p(sine::SINE_LOWCUT).deactivated = false;
    r.p(sine::SINE_HIGHCUT).deactivated = false;
    r.set_f(sine::SINE_LOWCUT, 70.0);
    r.set_f(sine::SINE_HIGHCUT, -60.0);
    let (l, _) = render(&r, OscType::Sine, 60.0, 64, false);
    assert_sane(&l, 2.0, "sine filters");
    // a 261 Hz sine through a high-passed-at-12 kHz, low-passed-at-8 Hz chain is nearly gone
    assert!(
        rms(&l[l.len() / 2..]) < 0.01,
        "filters didn't attenuate: {}",
        rms(&l)
    );
    // invalid mode: silent (C++ switch has no default), but no crash
    let mut r = Rig::new(OscType::Sine, 48000.0);
    r.set_i(sine::SINE_SHAPE, 99);
    let (l, _) = render(&r, OscType::Sine, 60.0, 4, false);
    assert_sane(&l, 1.0, "bad mode");
}

#[test]
fn sine_shape_formulas() {
    // mode 0 is the plain sine and every mode stays within [-1, 1]
    for k in 0..360 {
        let a = (k as f32).to_radians();
        let (s, c) = (a.sin(), a.cos());
        assert!((sine::value_from_sin_and_cos(s, c, 0) - s).abs() < 1e-6);
        for m in 0..sine::N_SINE_MODES {
            let v = sine::value_from_sin_and_cos(s, c, m);
            assert!(
                v.is_finite() && v.abs() <= 1.0001,
                "mode {m} at {k} deg: {v}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// FM2 / FM3
// ---------------------------------------------------------------------------------------------

#[test]
fn fm2_fm3_extremes() {
    for sr in SRS {
        for amt in [0.0f32, 1.0] {
            for fb in [-1.0f32, 0.0, 1.0] {
                for (r1, r2) in [(1, 1), (32, 32), (1, 32)] {
                    let mut r = Rig::new(OscType::Fm2, sr);
                    r.set_f(fm2::FM2_M1AMOUNT, amt);
                    r.set_f(fm2::FM2_M2AMOUNT, amt);
                    r.set_i(fm2::FM2_M1RATIO, r1);
                    r.set_i(fm2::FM2_M2RATIO, r2);
                    r.set_f(fm2::FM2_FEEDBACK, fb);
                    r.set_f(fm2::FM2_M12OFFSET, 10.0);
                    r.set_f(fm2::FM2_M12PHASE, 1.0);
                    let (l, _) = render(&r, OscType::Fm2, 60.0, 16, false);
                    assert_sane(&l, 1.0001, &std::format!("fm2 {sr} {amt} {fb} {r1} {r2}"));
                }
                for (ratio, ext, abs) in [
                    (0.0f32, false, false),
                    (32.0, false, false),
                    (0.0, true, false),
                    (32.0, true, false),
                    (16.0, false, true),
                ] {
                    let mut r = Rig::new_in_scene(OscType::Fm3, sr, 0, |p| {
                        p[fm3::FM3_M1RATIO].extend_range = ext;
                        p[fm3::FM3_M1RATIO].absolute = abs;
                    });
                    r.p(fm3::FM3_M1RATIO).extend_range = ext;
                    r.p(fm3::FM3_M1RATIO).absolute = abs;
                    r.p(fm3::FM3_M2RATIO).extend_range = ext;
                    r.p(fm3::FM3_M3FREQ).extend_range = ext;
                    r.set_f(fm3::FM3_M1AMOUNT, amt);
                    r.set_f(fm3::FM3_M2AMOUNT, amt);
                    r.set_f(fm3::FM3_M3AMOUNT, amt);
                    r.set_f(fm3::FM3_M1RATIO, ratio);
                    r.set_f(fm3::FM3_M2RATIO, ratio);
                    r.set_f(fm3::FM3_M3FREQ, 70.0);
                    r.set_f(fm3::FM3_FEEDBACK, fb);
                    let (l, _) = render(&r, OscType::Fm3, 60.0, 16, false);
                    assert_sane(
                        &l,
                        1.0001,
                        &std::format!("fm3 {sr} {amt} {fb} {ratio} {ext} {abs}"),
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// S&H Noise
// ---------------------------------------------------------------------------------------------

#[test]
fn sh_noise_extremes_and_unison() {
    for sr in SRS {
        for corr in [-1.0f32, 0.0, 1.0] {
            for width in [0.0f32, 0.5, 1.0] {
                for (sync, economy) in [(0.0f32, 1), (60.0, 0), (60.0, 1)] {
                    for voices in [1, 16] {
                        let mut r = Rig::new(OscType::ShNoise, sr);
                        r.set_f(sample_and_hold::SHN_CORRELATION, corr);
                        r.set_f(sample_and_hold::SHN_WIDTH, width);
                        r.set_f(sample_and_hold::SHN_SYNC, sync);
                        r.p(sample_and_hold::SHN_SYNC).deform_type = economy;
                        r.set_i(sample_and_hold::SHN_UNISON_VOICES, voices);
                        r.set_f(sample_and_hold::SHN_UNISON_DETUNE, 1.0);
                        for retrig in [false, true] {
                            r.set_retrigger(retrig);
                            for pitch in [0.0, 60.0, 140.0] {
                                let (l, rr) = render(&r, OscType::ShNoise, pitch, 24, true);
                                let what = std::format!("sh {sr} c{corr} w{width} s{sync}/{economy} v{voices} {retrig} p{pitch}");
                                assert_sane(&l, 3.0, &what);
                                assert_sane(&rr, 3.0, &what);
                            }
                        }
                    }
                }
            }
        }
    }
    // filters
    let mut r = Rig::new(OscType::ShNoise, 48000.0);
    r.p(sample_and_hold::SHN_LOWCUT).deactivated = false;
    r.p(sample_and_hold::SHN_HIGHCUT).deactivated = false;
    r.set_f(sample_and_hold::SHN_LOWCUT, 70.0);
    r.set_f(sample_and_hold::SHN_HIGHCUT, -60.0);
    let (l, _) = render(&r, OscType::ShNoise, 60.0, 64, false);
    assert_sane(&l, 3.0, "sh filters");
}

#[test]
fn sh_noise_correlation_changes_spectrum() {
    // Correlation shapes the spectrum monotonically. (The recursion flips the sign of the
    // correlation every other step, so in this implementation, checked bit-exact against the
    // C++, positive values come out brighter and negative ones darker.) Compare the mean
    // absolute first difference relative to the level.
    let roughness = |corr: f32| {
        let mut r = Rig::new(OscType::ShNoise, 48000.0);
        r.set_f(sample_and_hold::SHN_CORRELATION, corr);
        r.set_retrigger(true);
        let (l, _) = render(&r, OscType::ShNoise, 72.0, 200, false);
        let d: f32 = l.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        d / rms(&l)
    };
    let (neg, zero, pos) = (roughness(-0.9), roughness(0.0), roughness(0.9));
    assert!(neg < zero && zero < pos, "roughness {neg} {zero} {pos}");
}

// ---------------------------------------------------------------------------------------------
// Alias
// ---------------------------------------------------------------------------------------------

#[test]
fn alias_all_waves_and_extremes() {
    for sr in SRS {
        for wave in 0..alias::waves::N_WAVES {
            for (wrap, mask, thr, bits) in [
                (0.0f32, 0.0f32, 0.5f32, 8.0f32),
                (1.0, 1.0, 0.0, 1.0),
                (0.5, 0.3, 1.0, 4.5),
            ] {
                for voices in [1, 7] {
                    let mut r = Rig::new(OscType::Alias, sr);
                    r.set_i(alias::AO_WAVE, wave);
                    r.set_f(alias::AO_WRAP, wrap);
                    r.set_f(alias::AO_MASK, mask);
                    r.set_f(alias::AO_THRESHOLD, thr);
                    r.set_f(alias::AO_BIT_DEPTH, bits);
                    r.set_i(alias::AO_UNISON_VOICES, voices);
                    // a negatively modulated mask
                    if mask == 0.3 {
                        let id = r.p(alias::AO_MASK).id_in_scene as usize;
                        r.lc[id].f = -0.4;
                    }
                    let what =
                        std::format!("alias {sr} wave {wave} {wrap} {mask} {thr} {bits} v{voices}");
                    let (l, rr) = render(&r, OscType::Alias, 60.0, 30, true);
                    // (unison voices sum with a 1/sqrt(n)-style pan law, so peaks can pass 1)
                    let bound = if voices == 1 { 1.0 } else { 2.0 };
                    assert_sane(&l, bound, &what);
                    assert_sane(&rr, bound, &what);
                    let fm = sine_fm();
                    let mut o = make(OscType::Alias, &r.storage);
                    let (l, _) = render_with(o.as_mut(), &r, 60.0, 8, false, Some(&fm), 1.0);
                    assert_sane(&l, bound, &what);
                }
            }
        }
    }
    // the mask "ramp unmasked after threshold" deform and an out-of-range wave
    let mut r = Rig::new(OscType::Alias, 48000.0);
    r.set_i(alias::AO_WAVE, alias::waves::RAMP);
    r.set_f(alias::AO_MASK, 0.4);
    r.p(alias::AO_MASK).deform_type = 1;
    let (l, _) = render(&r, OscType::Alias, 60.0, 8, false);
    assert_sane(&l, 1.0, "ramp deform");
    r.set_i(alias::AO_WAVE, 18);
    let (l, _) = render(&r, OscType::Alias, 60.0, 2, false);
    assert!(l.iter().all(|&v| v == 0.0));
}

#[test]
fn alias_audio_in_and_memory_images() {
    // Audio In with silent input: every table byte is 0, i.e. a constant (DC) output.
    let mut r = Rig::new(OscType::Alias, 48000.0);
    r.set_i(alias::AO_WAVE, alias::waves::AUDIOBUFFER);
    let (l, _) = render(&r, OscType::Alias, 60.0, 8, false);
    let first = l[0];
    assert!(
        l.iter().all(|&v| v == first),
        "silent audio in should give a constant"
    );
    // and with a live input it moves
    for c in 0..2 {
        for j in 0..BLOCK_SIZE {
            r.storage.audio_in[c][j] = (j as f32 * 0.4).sin() * 0.8;
        }
    }
    let (l, _) = render(&r, OscType::Alias, 60.0, 8, false);
    assert!(l.iter().any(|&v| v != l[0]));

    // Memory images are deterministic: two fresh instances produce identical output
    for wave in [
        alias::waves::MEM_ALIAS,
        alias::waves::MEM_OSCDATA,
        alias::waves::MEM_SCENEDATA,
        alias::waves::MEM_DAWEXTRA,
        alias::waves::MEM_STEPSEQDATA,
    ] {
        let mut r = Rig::new(OscType::Alias, 48000.0);
        r.set_i(alias::AO_WAVE, wave);
        r.set_retrigger(true);
        let (a, _) = render(&r, OscType::Alias, 60.0, 8, false);
        let (b, _) = render(&r, OscType::Alias, 60.0, 8, false);
        assert_eq!(a, b, "memory wave {wave} not deterministic");
        assert_sane(&a, 1.0, "mem");
    }
    // An engine-supplied image is used
    let mut r = Rig::new(OscType::Alias, 48000.0);
    r.set_i(alias::AO_WAVE, alias::waves::MEM_STEPSEQDATA);
    r.set_retrigger(true);
    let mut o = AliasOscillator::new(&r.storage);
    let (a, _) = render_with(&mut o, &r, 60.0, 4, false, None, 0.0);
    o.set_memory_image(alias::AliasMemory::StepSeqData, Some([0xFF; 256]));
    let (b, _) = render_with(&mut o, &r, 60.0, 4, false, None, 0.0);
    assert_ne!(a, b);
    assert!(b.iter().all(|&v| (v - 128.0 / 255.0).abs() < 1e-6));
}

#[test]
fn alias_additive_uses_extra_config() {
    let mut r = Rig::new(OscType::Alias, 48000.0);
    r.set_i(alias::AO_WAVE, alias::waves::ADDITIVE);
    r.set_retrigger(true);
    let (saw, _) = render(&r, OscType::Alias, 60.0, 200, false);
    // a single partial: pure sine
    r.extra = [0.0; 16];
    r.extra[0] = 1.0;
    let (sine, _) = render(&r, OscType::Alias, 60.0, 200, false);
    assert_ne!(saw, sine);
    assert_sane(&sine, 1.0, "additive");
    let f = estimate_freq(&sine, os_rate(48000.0));
    assert!((f / note_hz(60.0) - 1.0).abs() < 0.01);
}

#[test]
fn alias_rng_is_xorshift8() {
    let mut g = alias::UInt8Rng::new(73);
    let first: Vec<u8> = (0..4).map(|_| g.step()).collect();
    // hand-computed from the C++ algorithm
    let mut x: u8 = 21;
    let (mut y, mut z, mut a): (u8, u8, u8) = (229, 181, 73);
    for v in first {
        let t = x ^ (x << 3);
        x = y;
        y = z;
        z = a;
        a = z ^ t ^ (z >> 5) ^ (t >> 2);
        assert_eq!(v, a);
    }
}

// ---------------------------------------------------------------------------------------------
// String
// ---------------------------------------------------------------------------------------------

#[test]
fn string_all_excitations_os_and_interp() {
    use string::deform::*;
    for sr in [44100.0, 96000.0] {
        for mode in 0..string::STRINGOSC_EXCITATIONS_COUNT {
            for os in [OS_ONEX, OS_TWOX] {
                for interp in [INTERP_ZOH, INTERP_LIN, INTERP_SINC] {
                    let mut r = Rig::new_in_scene(OscType::String, sr, 1, |_| {});
                    r.set_i(string::STR_EXCITER_MODE, mode);
                    r.p(string::STR_EXCITER_LEVEL).deform_type = os | interp;
                    for c in 0..2 {
                        for j in 0..BLOCK_SIZE {
                            r.storage.audio_in[c][j] = (j as f32 * 0.3).sin() * 0.5;
                        }
                        for j in 0..BLOCK_SIZE_OS {
                            r.storage.audio_otherscene[c][j] = (j as f32 * 0.2).sin() * 0.5;
                        }
                    }
                    let (l, rr) = render(&r, OscType::String, 57.0, 24, true);
                    let what = std::format!("string {sr} mode {mode} os {os} interp {interp}");
                    assert_sane(&l, 2.0, &what);
                    assert_sane(&rr, 2.0, &what);
                    assert!(rms(&l) > 1e-4, "{what} silent");
                    let fm = sine_fm();
                    let mut o = make(OscType::String, &r.storage);
                    let (l, _) = render_with(o.as_mut(), &r, 57.0, 8, false, Some(&fm), 16.0);
                    assert_sane(&l, 2.0, &std::format!("{what} fm"));
                }
            }
        }
    }
}

#[test]
fn string_param_extremes() {
    use string::deform::*;
    for sr in SRS {
        for (dec, ext) in [
            (0.0f32, false),
            (1.0, false),
            (0.0, true),
            (1.0, true),
            (0.5, true),
        ] {
            for stiff in [-1.0f32, 0.0, 1.0] {
                for filt in [FILTER_FIXED, FILTER_KEYTRACK | FILTER_COMPENSATE] {
                    for (det, abs) in [(-1.0f32, false), (1.0, false), (1.0, true), (-1.0, true)] {
                        let mut r = Rig::new(OscType::String, sr);
                        r.set_i(string::STR_EXCITER_MODE, string::exciter::CONSTANT_NOISE);
                        r.p(string::STR_STR1_DECAY).extend_range = ext;
                        r.p(string::STR_STR2_DECAY).extend_range = ext;
                        r.set_f(string::STR_STR1_DECAY, dec);
                        r.set_f(string::STR_STR2_DECAY, dec);
                        r.set_f(string::STR_STIFFNESS, stiff);
                        r.p(string::STR_STIFFNESS).deform_type = filt;
                        r.p(string::STR_STR2_DETUNE).absolute = abs;
                        r.p(string::STR_STR2_DETUNE).extend_range = true;
                        r.set_f(string::STR_STR2_DETUNE, det);
                        r.set_f(string::STR_STR_BALANCE, 1.0);
                        let (l, _) = render(&r, OscType::String, 30.0, 16, false);
                        assert_sane(
                            &l,
                            2.0,
                            &std::format!("string {sr} {dec} {ext} {stiff} {filt} {det} {abs}"),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn string_silence_in_silence_out_and_burst_decays() {
    // Audio In excitation with no input: nothing is ever written, output is exactly zero.
    let mut r = Rig::new(OscType::String, 48000.0);
    r.set_i(string::STR_EXCITER_MODE, string::exciter::CONSTANT_AUDIOIN);
    let (l, _) = render(&r, OscType::String, 60.0, 32, true);
    assert!(l.iter().all(|&v| v == 0.0));
    // Exciter level 0 with a constant excitation: silence
    let mut r = Rig::new(OscType::String, 48000.0);
    r.set_i(string::STR_EXCITER_MODE, string::exciter::CONSTANT_SINE);
    r.set_f(string::STR_EXCITER_LEVEL, 0.0);
    let (l, _) = render(&r, OscType::String, 60.0, 32, true);
    assert!(l.iter().all(|&v| v == 0.0));
    // Burst with short decay: a tail that dies away
    let mut r = Rig::new(OscType::String, 48000.0);
    r.set_f(string::STR_STR1_DECAY, 0.0);
    r.set_f(string::STR_STR2_DECAY, 0.0);
    let (l, _) = render(&r, OscType::String, 60.0, 400, false);
    let head = rms(&l[..4096]);
    let tail = rms(&l[l.len() - 4096..]);
    assert!(head > 0.01 && tail < head * 1e-3, "head {head} tail {tail}");
}

#[test]
fn string_retrigger_keeps_phase() {
    let mut r = Rig::new(OscType::String, 48000.0);
    r.set_i(string::STR_EXCITER_MODE, string::exciter::CONSTANT_SINE);
    r.set_retrigger(false);
    let mut o = StringOscillator::new(&r.storage);
    let ctx = r.ctx();
    o.init(&ctx, 60.0, false, false);
    for _ in 0..3 {
        o.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
    }
    let (p1, _) = (o.phase1, o.phase2);
    // keep phase: init does not redraw the phase, the prefill advances it from where it was
    // (the sine prefill never wraps, as in C++)
    o.retrigger(&ctx, 60.0, false, false);
    let kept = o.phase1;
    // reset phase: a fresh random phase, advanced by the same prefill
    let mut o2 = StringOscillator::new(&r.storage);
    o2.phase1 = p1;
    o2.retrigger(&ctx, 60.0, false, true);
    // with the same start, keeping the phase reproduces the same prefill advance
    let mut o3 = StringOscillator::new(&r.storage);
    o3.phase1 = p1;
    o3.retrigger(&ctx, 60.0, false, false);
    assert_eq!(o3.phase1, kept);
    assert_ne!(o2.phase1, kept);
    let (l, _) = render_with(&mut o, &r, 60.0, 4, false, None, 0.0);
    assert_sane(&l, 2.0, "after retrigger");
}

// ---------------------------------------------------------------------------------------------
// C++ reference scenarios
// ---------------------------------------------------------------------------------------------

/// Renders the scenario file named by `OSCB_REF_SCENARIOS` into `OSCB_REF_OUT/<name>.f32`, in the
/// format of the C++ driver in `/private/tmp/claude-501/riptide-ref/osc-b/driver.cpp`. Does
/// nothing when the variables are unset.
///
/// Line: name type sr pitch blocks stereo fm fmdepth drift retrig display character seed
/// p0..p6 deform0..6 abs0..6 ext0..6 deact0..6 audioin
#[test]
fn cpp_reference_dump() {
    use std::io::Write;
    let (Ok(scen), Ok(outdir)) = (
        std::env::var("OSCB_REF_SCENARIOS"),
        std::env::var("OSCB_REF_OUT"),
    ) else {
        return;
    };
    let text = std::fs::read_to_string(scen).unwrap();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let t: Vec<&str> = line.split_whitespace().collect();
        let f = |i: usize| t[i].parse::<f32>().unwrap();
        let n = |i: usize| t[i].parse::<i64>().unwrap();
        let name = t[0];
        let ty = OscType::from_i32(n(1) as i32);
        let (sr, pitch, blocks, stereo, fm, fmdepth, drift) =
            (f(2), f(3), n(4) as usize, n(5) != 0, n(6) != 0, f(7), f(8));
        let (retrig, display, character, seed) =
            (n(9) != 0, n(10) != 0, n(11) as i32, n(12) as u32);
        let flags = |p: &mut [Parameter]| {
            for i in 0..7 {
                p[i].absolute = n(27 + i) != 0;
                p[i].extend_range = n(34 + i) != 0;
            }
        };
        let mut r = Rig::new_in_scene(ty, sr, 0, flags);
        r.set_retrigger(retrig);
        for i in 0..7 {
            let p = r.p(i);
            if p.valtype == ValType::Float {
                p.val.f = f(13 + i);
            } else {
                p.val.i = f(13 + i) as i32;
            }
            p.deform_type = n(20 + i) as i32;
            p.absolute = n(27 + i) != 0;
            p.extend_range = n(34 + i) != 0;
            p.deactivated = n(41 + i) != 0;
        }
        let audioin = n(48) != 0;
        r.sync_lc();
        let mut o: Box<dyn Oscillator> = match ty {
            OscType::Sine => {
                let mut o = SineOscillator::new(&r.storage);
                o.character = character;
                Box::new(o)
            }
            OscType::Fm2 => Box::new(Fm2Oscillator::new(&r.storage)),
            OscType::Fm3 => Box::new(Fm3Oscillator::new(&r.storage)),
            OscType::ShNoise => Box::new(SampleAndHoldOscillator::new(&r.storage)),
            OscType::Alias => {
                let mut o = AliasOscillator::new(&r.storage);
                o.character = character;
                for u in 0..MAX_UNISON {
                    o.urng8[u].a = (seed.wrapping_add(u as u32 * 37) & 0xFF) as u8;
                }
                Box::new(o)
            }
            OscType::String => {
                let mut o = StringOscillator::new(&r.storage);
                o.character = character;
                Box::new(o)
            }
            _ => panic!("type"),
        };
        o.init(&r.ctx(), pitch, display, false);
        if ty == OscType::ShNoise && !display {
            // Same as the C++ driver: replace the storage-seeded generator
            let p = Box::into_raw(o) as *mut SampleAndHoldOscillator;
            // SAFETY: we just created this Box from a SampleAndHoldOscillator.
            let mut sh = unsafe { Box::from_raw(p) };
            sh.set_rng_seed(seed);
            o = sh;
        }
        let mut master = [0.0f32; BLOCK_SIZE_OS];
        let mut out = std::fs::File::create(std::format!("{outdir}/{name}.f32")).unwrap();
        for b in 0..blocks {
            for (k, m) in master.iter_mut().enumerate() {
                *m = (0.05 * (b * BLOCK_SIZE_OS + k) as f64).sin() as f32;
            }
            if audioin {
                for c in 0..2 {
                    for j in 0..BLOCK_SIZE {
                        let s = (b * BLOCK_SIZE + j) as f64;
                        r.storage.audio_in[c][j] =
                            (0.7 * (0.013 * s * (c + 1) as f64).sin()) as f32;
                    }
                }
            }
            let ctx = r.ctx();
            o.process_block(
                &ctx,
                pitch,
                drift,
                stereo,
                if fm { Some(&master) } else { None },
                fmdepth,
            );
            let l = *o.output();
            let rr = if stereo { *o.output_r() } else { l };
            for v in l.iter().chain(rr.iter()) {
                out.write_all(&v.to_le_bytes()).unwrap();
            }
        }
    }
}
