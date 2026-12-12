// SPDX-License-Identifier: GPL-3.0-or-later
//! The `SympInstrument` surface, rendered silently into buffers.
use symp_model::{SympEvent, SympEventKind, SympInstrument};
use symp_riptide::Riptide;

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
