// SPDX-License-Identifier: GPL-3.0-or-later
use symp_hexafm::{cart, core::EngineKind, lfo::Lfo, note::{Controllers, Dx7Note}, presets, tables::{SrCtx, Tables, N}, HexaFm, PRESET_COUNT};
use symp_model::{SympEvent, SympEventKind, SympInstrument};

fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h = (*h ^ b as u64).wrapping_mul(0x100000001b3);
    }
}

/// Golden hashes produced by Dexed's own C++ core (MSFA + EngineMkI/EngineOpl, 48 kHz,
/// 200 blocks, key up at block 150, mod wheel 64). Matching them means bit-exact output.
#[test]
fn bit_exact_against_dexed_reference() {
    let cases: [(usize, usize, u32, i32, i32, u64); 3] = [
        (0, 0, 0, 60, 100, 0x16c5564d08fcaaa5),
        (6, 12, 1, 48, 90, 0x351ab5c9467c7baa),
        (21, 3, 2, 72, 120, 0x821c47c26a108315),
    ];
    let t = Tables::new();
    let ctx = SrCtx::new(48000.0);
    for (bank, v, eng, note, vel, want) in cases {
        let d = presets::BANKS[bank];
        let p = cart::unpack(&d[6 + v * 128..6 + v * 128 + 128]);
        let mut c = Controllers::default();
        c.modwheel_cc = 64;
        c.refresh();
        let mut lfo = Lfo::default();
        lfo.reset(&p[137..143], &ctx);
        lfo.keydown();
        let mut n = Dx7Note::default();
        n.init(&p, note, vel, &ctx);
        if p[136] != 0 {
            n.osc_sync();
        }
        let mut b = [[0i32; N]; 3];
        let mut h = 0xcbf29ce484222325u64;
        for blk in 0..200 {
            if blk == 150 {
                n.keyup();
            }
            b[0] = [0; N];
            let lv = lfo.getsample(&t);
            let ld = lfo.getdelay();
            n.compute(EngineKind::from_index(eng), &t, &ctx, &mut b, lv, ld, &c);
            for s in b[0] {
                fnv(&mut h, &s.to_le_bytes());
            }
        }
        assert_eq!(h, want, "bank {bank} voice {v} engine {eng}");
    }
}

#[test]
fn every_factory_voice_is_finite_bounded_and_audible() {
    let mut s = HexaFm::new(48000.0);
    let mut l = vec![0f32; 4096];
    let mut r = vec![0f32; 4096];
    let mut silent = 0;
    for i in 0..PRESET_COUNT {
        s.reset();
        s.load_preset(i);
        let on = [SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 0.8 } }];
        s.process(&on, &mut l, &mut r);
        let mut peak = 0f32;
        s.process(&[], &mut l, &mut r);
        for &x in &l {
            assert!(x.is_finite());
            peak = peak.max(x.abs());
        }
        assert!(peak <= 4.0, "preset {i} peak {peak}");
        if peak < 1e-4 {
            silent += 1;
        }
    }
    // A few factory voices are deliberately quiet/slow-attack or effect patches.
    assert!(silent < 40, "{silent} silent voices");
}

#[test]
fn names_and_cartridge_round_trip() {
    assert_eq!(PRESET_COUNT, 1056);
    let s = HexaFm::new(44100.0);
    assert!(!s.preset_meta(0).name.is_empty());
    let voices: Vec<_> = (0..32).map(HexaFm::factory_voice).collect();
    let bank = cart::encode_bank(&voices);
    assert_eq!(bank.len(), 4104);
    let (back, ok) = cart::parse(&bank).unwrap();
    assert!(ok);
    assert_eq!(back, voices);
    let single = cart::encode_single(&voices[3]);
    let (one, ok1) = cart::parse(&single).unwrap();
    assert!(ok1);
    assert_eq!(one[0][..155], voices[3][..155]);
}

#[test]
fn sustain_mono_and_release() {
    let mut s = HexaFm::new(48000.0);
    s.load_preset(0);
    s.set_param(symp_hexafm::pid::MONO, 1.0);
    let mut l = vec![0f32; 2048];
    let mut r = vec![0f32; 2048];
    let ev = [
        SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 1.0 } },
        SympEvent { sample_offset: 100, kind: SympEventKind::NoteOn { note: 64, velocity: 1.0 } },
    ];
    s.process(&ev, &mut l, &mut r);
    assert_eq!(s.active_voices(), 1);
    s.set_param(symp_hexafm::pid::MONO, 0.0);
    s.panic();
    s.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::ControlChange { cc: 64, value: 1.0 } }, SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 60, velocity: 1.0 } }, SympEvent { sample_offset: 10, kind: SympEventKind::NoteOff { note: 60 } }], &mut l, &mut r);
    assert_eq!(s.active_voices(), 1);
    let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
    assert!(rms(&l) > 1e-3);
}

#[test]
fn filter_and_engines_stay_finite() {
    let mut s = HexaFm::new(96000.0);
    s.load_preset(40);
    s.set_param(symp_hexafm::pid::CUTOFF, 0.3);
    s.set_param(symp_hexafm::pid::RESO, 0.9);
    let mut l = vec![0f32; 8192];
    let mut r = vec![0f32; 8192];
    for e in 0..3 {
        s.set_param(symp_hexafm::pid::ENGINE, e as f32);
        s.process(&[SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: 36 + e * 12, velocity: 1.0 } }], &mut l, &mut r);
        assert!(l.iter().all(|x| x.is_finite() && x.abs() < 8.0));
    }
}

#[test]
fn channel_volume_tracks_host_offset() {
    let mut synth = HexaFm::new(48000.0);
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
