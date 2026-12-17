// SPDX-License-Identifier: GPL-3.0-or-later
//! The `SympInstrument` surface, rendered silently into buffers.
use symp_model::{SympEvent, SympEventKind, SympInstrument};
use symp_riptide::Riptide;

#[test]
fn scene_b_extends_the_native_controls_without_aliasing_scene_a() {
    let mut synth = Riptide::new(48_000.0);
    let specs = synth.param_specs();
    assert_eq!(specs.len(), 216);
    assert!(specs.iter().enumerate().all(|(i, spec)| spec.id == i as u32));
    synth.set_param(17, 0.35);
    synth.set_param(53, 0.82);
    synth.set_param(45, 8.0);
    assert!((synth.get_param(17) - 0.35).abs() < 0.001);
    assert!((synth.get_param(53) - 0.82).abs() < 0.001);
    assert_eq!(synth.get_param(45), 8.0);
    assert_ne!(synth.get_param(9), 8.0);
    synth.set_param(79, 1.0);
    assert_eq!(synth.get_param(79), 1.0);
}

#[test]
fn surface_presets_and_render() {
    let mut r = Riptide::new(48000.0);
    assert_eq!(r.instrument_id(), "org.symp.riptide");
    assert!(!r.display_name().to_lowercase().contains("surge"));
    for s in r.param_specs() {
        assert!(!s.name.to_lowercase().contains("surge"));
        let v = s.clamp(s.default);
        r.set_param(s.id, v);
        let back = r.get_param(s.id);
        assert!((back - v).abs() < 0.02, "{} set {v} got {back}", s.name);
    }
    assert!(r.preset_count() >= 1);
    for i in 0..r.preset_count() {
        r.load_preset(i);
        let mut l = vec![0.0; 1000];
        let mut rr = vec![0.0; 1000];
        let ev = [SympEvent { sample_offset: 10, kind: SympEventKind::NoteOn { note: 60, velocity: 0.8 } }];
        r.process(&ev, &mut l, &mut rr);
        let mut peak = 0.0f32;
        for _ in 0..20 {
            r.process(&[], &mut l, &mut rr);
            for x in l.iter().chain(rr.iter()) {
                assert!(x.is_finite());
                peak = peak.max(x.abs());
            }
        }
        assert!(peak > 0.001, "preset {i} ({}) audible: {peak}", r.preset_meta(i).name);
        r.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: 60 } }], &mut l, &mut rr);
    }
}

/// Every bundled library patch decodes, loads and renders without NaN; most make sound.
#[cfg(feature = "library")]
#[test]
fn whole_library_loads_and_renders() {
    use symp_model::{SympEvent, SympEventKind, SympInstrument};
    let mut r = symp_riptide::Riptide::with_library(48000.0);
    let n = r.preset_count();
    assert!(n > 3500, "library has {n} presets");
    let (mut l, mut rr) = (vec![0.0f32; 256], vec![0.0f32; 256]);
    let mut silent = Vec::new();
    for i in 0..n {
        r.load_preset(i);
        let ev = [SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 0.8 } }];
        let mut peak = 0.0f32;
        for b in 0..24 {
            r.process(if b == 0 { &ev } else { &[] }, &mut l, &mut rr);
            for s in l.iter().chain(rr.iter()) {
                assert!(s.is_finite(), "preset {i} {:?} produced non-finite output", r.preset_meta(i).name);
                peak = peak.max(s.abs());
            }
        }
        r.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: 60 } }], &mut l, &mut rr);
        if peak < 1e-4 {
            silent.push(r.preset_meta(i).name);
        }
    }
    eprintln!("{} of {} presets silent on a 0.13 s middle-C test: {:?}", silent.len(), n, &silent[..silent.len().min(40)]);
    assert!(silent.len() < n / 5, "too many silent presets: {}", silent.len());
}

#[test]
fn channel_volume_tracks_host_offset() {
    let mut synth = Riptide::new(48000.0);
    let mut l = vec![0.0; 4096];
    let mut r = l.clone();
    let events = [
        SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 0.9 } },
        SympEvent { sample_offset: 1871, kind: SympEventKind::ControlChange { cc: 7, value: 0.0 } },
    ];
    synth.process(&events, &mut l, &mut r);
    assert!(l[..1871].iter().any(|x| x.abs() > 1e-4));
    assert!(l[2110..].iter().chain(&r[2110..]).all(|x| *x == 0.0));
    synth.process(&[SympEvent { sample_offset: 11, kind: SympEventKind::ControlChange { cc: 7, value: 1.0 } }], &mut l, &mut r);
    assert!(l[..11].iter().all(|x| *x == 0.0));
    assert!(l[251..].iter().any(|x| x.abs() > 1e-4));
}

#[test]
fn studio_models_preserve_scene_and_fx_bindings() {
    use symp_riptide::instrument::{fx_controls, osc_controls, EXTRA_BASE, EXTRA_STRIDE, FX_BASE, FX_STRIDE};
    let mut r = Riptide::new(48000.);
    for scene in 0..2 {
        let first = EXTRA_BASE + scene * EXTRA_STRIDE;
        let other = EXTRA_BASE + (1 - scene) * EXTRA_STRIDE;
        r.set_param(first as u32, 2.);
        assert_eq!(r.get_param(first as u32), 2.);
        assert_eq!(r.get_param(other as u32), 0.);
        r.set_param(first as u32, 0.);
        for osc in 0..3 {
            let model = (9 + 2 * osc + 36 * scene) as u32;
            for kind in 0..12 {
                r.set_param(model, kind as f32);
                assert_eq!(r.get_param(model), kind as f32);
                for (j, meta) in osc_controls(scene, osc, kind).iter().enumerate() {
                    let id = (first + 8 * osc + 1 + j) as u32;
                    if meta.disabled { continue; }
                    r.set_param(id, 0.83);
                    let value = r.get_param(id);
                    assert!(value.is_finite() && (0.0..=1.0).contains(&value));
                    r.set_param(model, kind as f32);
                    assert_eq!(r.get_param(id), value);
                }
            }
        }
        for i in 26..32 {
            let prior = r.get_param((other + i) as u32);
            r.set_param((first + i) as u32, 1.);
            assert_eq!(r.get_param((first + i) as u32), 1.);
            assert_eq!(r.get_param((other + i) as u32), prior);
            r.set_param((first + i) as u32, 0.);
        }
    }
    for slot in 0..4 {
        let id = (FX_BASE + slot * FX_STRIDE) as u32;
        for kind in 0..32 {
            r.set_param(id, kind as f32);
            assert_eq!(r.get_param(id), kind as f32);
            for (j, meta) in fx_controls(kind).iter().enumerate() {
                let key = id + 1 + j as u32;
                r.set_param(key, 0.61);
                let v = r.get_param(key);
                assert!(v.is_finite() && (0.0..=1.0).contains(&v), "FX {kind} {}", meta.label);
                r.set_param(id, kind as f32);
                assert_eq!(r.get_param(key), v);
            }
        }
    }
}
