// SPDX-License-Identifier: GPL-3.0-or-later
//! Silent render tests: the engine renders into buffers that are only inspected, never played.
use symp_riptide::synth::Synth;
use symp_riptide_core::consts::*;
use symp_riptide_core::params::{sid, PData};

fn render(s: &mut Synth, blocks: usize) -> (f32, bool) {
    let mut peak = 0.0f32;
    let mut finite = true;
    for _ in 0..blocks {
        s.process();
        for ch in 0..2 {
            for &x in &s.output[ch] {
                finite &= x.is_finite();
                peak = peak.max(x.abs());
            }
        }
    }
    (peak, finite)
}

#[test]
fn init_patch_note_sounds_and_releases() {
    let mut s = Synth::new(48000.0);
    let (p0, _) = render(&mut s, 10);
    assert_eq!(p0, 0.0, "silent before any note");
    s.play_note(0, 60, 100, 0, -1, -1);
    let (p, f) = render(&mut s, 200);
    assert!(f, "finite");
    assert!(p > 0.01 && p < 4.0, "note audible and bounded, peak {p}");
    assert_eq!(s.voice_count(0), 1);
    s.release_note(0, 60, 0, -1);
    render(&mut s, 3000);
    assert_eq!(s.voice_count(0), 0, "voice frees after release");
}

#[test]
fn chords_mono_modes_and_all_osc_types() {
    for pm in 0..6 {
        let mut s = Synth::new(44100.0);
        s.set_scene_param(0, sid::POLYMODE, PData { i: pm, f: 0.0 });
        for k in [48, 55, 60, 64] {
            s.play_note(0, k, 90, 0, -1, -1);
            render(&mut s, 4);
        }
        let (p, f) = render(&mut s, 100);
        assert!(f && p > 0.0, "polymode {pm}: peak {p}");
        for k in [48, 55, 60, 64] {
            s.release_note(0, k, 0, -1);
            render(&mut s, 2);
        }
        render(&mut s, 50);
    }
    for t in 0..N_OSC_TYPES as i32 {
        let mut s = Synth::new(48000.0);
        s.set_osc_type(0, 0, OscType::from_i32(t));
        s.play_note(0, 57, 100, 0, -1, -1);
        let (_, f) = render(&mut s, 60);
        assert!(f, "osc type {t} finite");
    }
}

#[test]
fn every_filter_config_and_fm_mode_stays_finite() {
    for cfg in 0..8 {
        for fm in 0..4 {
            let mut s = Synth::new(48000.0);
            s.set_scene_param(0, sid::FB_CONFIG, PData { i: cfg, f: 0.0 });
            s.set_scene_param(0, sid::FM_SWITCH, PData { i: fm, f: 0.0 });
            s.set_scene_param(0, sid::F1_TYPE, PData { i: 1, f: 0.0 });
            s.set_scene_param(0, sid::F2_TYPE, PData { i: 2, f: 0.0 });
            s.play_note(0, 60, 100, 0, -1, -1);
            s.play_note(0, 67, 100, 0, -1, -1);
            let (p, f) = render(&mut s, 80);
            assert!(f, "cfg {cfg} fm {fm} finite");
            assert!(p < 16.0, "cfg {cfg} fm {fm} bounded: {p}");
        }
    }
}

#[test]
fn every_effect_type_in_an_insert_slot() {
    for t in 1..N_FX_TYPES as i32 {
        let mut s = Synth::new(48000.0);
        s.set_fx_type(0, FxType::from_i32(t));
        s.play_note(0, 60, 100, 0, -1, -1);
        let (p, f) = render(&mut s, 150);
        assert!(f, "fx type {t} finite");
        assert!(p < 64.0, "fx type {t} bounded: {p}");
        s.release_note(0, 60, 0, -1);
        let (_, f) = render(&mut s, 50);
        assert!(f, "fx type {t} tail finite");
    }
}
