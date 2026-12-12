use symp_halcyon::{tone, SympHalcyonEngine, Tone, NUM_PARAMS, PARAMS, TONE_PARAMS};
use symp_model::{SympEvent, SympEventKind, SympInstrument};

const SR: f32 = 48_000.0;

fn play(e: &mut SympHalcyonEngine, notes: &[u8], secs: f32) -> (f32, f32) {
    let on: Vec<SympEvent> = notes
        .iter()
        .map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: n, velocity: 0.8 } })
        .collect();
    let off: Vec<SympEvent> = notes
        .iter()
        .map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: n } })
        .collect();
    let mut l = vec![0.0; 256];
    let mut r = vec![0.0; 256];
    let blocks = (secs * SR / 256.0) as usize;
    let (mut peak, mut energy) = (0.0f32, 0.0f32);
    for b in 0..blocks * 2 {
        let ev: &[SympEvent] = if b == 0 { &on } else if b == blocks { &off } else { &[] };
        e.process(ev, &mut l, &mut r);
        for i in 0..256 {
            assert!(l[i].is_finite() && r[i].is_finite(), "non-finite output");
            peak = peak.max(l[i].abs()).max(r[i].abs());
            energy += l[i] * l[i];
        }
    }
    (peak, energy)
}

#[test]
fn factory_presets_sound_and_stay_bounded() {
    let mut e = SympHalcyonEngine::new(SR);
    for i in 0..e.preset_count() {
        e.reset();
        e.load_preset(i);
        let name = e.preset_meta(i).name;
        let (peak, energy) = play(&mut e, &[48, 55, 60, 64], 1.0);
        assert!(energy > 1e-3, "{name} is silent");
        assert!(peak < 1.6, "{name} peaks at {peak}");
    }
}

#[test]
fn assign_modes_work() {
    let mut e = SympHalcyonEngine::new(SR);
    for mode in 0..3 {
        e.reset();
        e.load_preset(0);
        e.set_param(symp_halcyon::pid::ASSIGN as u32, mode as f32);
        let (_, energy) = play(&mut e, &[60, 67], 0.5);
        assert!(energy > 1e-3, "assign mode {mode} silent");
    }
}

#[test]
fn sysex_round_trip() {
    let e = SympHalcyonEngine::new(SR);
    let t = e.current_tone("ROUNDTRIP");
    let msg = t.to_sysex(0);
    let parsed = tone::parse_sysex(&msg);
    assert_eq!(parsed.len(), 1);
    let p = parsed[0];
    assert_eq!(p.name_str(), "ROUNDTRIP");
    for i in 0..TONE_PARAMS {
        let tol = if i == 9 { 1.0 } else { 0.51 };
        assert!((p.params[i] - t.params[i]).abs() <= tol, "param {i}: {} vs {}", p.params[i], t.params[i]);
    }
}

#[test]
fn param_table_is_consistent_and_trademark_clean() {
    assert_eq!(PARAMS.len(), NUM_PARAMS);
    for (i, p) in PARAMS.iter().enumerate() {
        assert_eq!(p.id as usize, i);
        assert!(p.min <= p.default && p.default <= p.max, "{}", p.name);
    }
    let e = SympHalcyonEngine::new(SR);
    let bad = ["roland", "jx", "pg-8x", "pg8x", "juno", "korg", "moog", "prophet"];
    for i in 0..e.preset_count() {
        let n = e.preset_meta(i).name.to_ascii_lowercase();
        for b in bad { assert!(!n.contains(b), "{n} contains {b}"); }
    }
    for b in bad { assert!(!e.display_name().to_ascii_lowercase().contains(b)); }
}

/// Optional: HALCYON_SYX_DIR=<folder of .syx banks> checks that every tone in
/// a user's own collection imports and plays without blowing up.
#[test]
fn external_banks_import_and_play() {
    let Ok(dir) = std::env::var("HALCYON_SYX_DIR") else { return };
    let mut files = vec![];
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for ent in std::fs::read_dir(d).unwrap().flatten() {
            let p = ent.path();
            if p.is_dir() { stack.push(p) } else if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("syx")) { files.push(p) }
        }
    }
    let mut e = SympHalcyonEngine::new(SR);
    let mut total = 0;
    let mut silent = vec![];
    let mut loud = vec![];
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        let tones: Vec<Tone> = tone::parse_sysex(&bytes);
        for t in tones {
            e.reset();
            e.apply_tone(&t);
            let (peak, energy) = play(&mut e, &[48, 60, 64, 67], 0.6);
            total += 1;
            if energy < 1e-5 { silent.push(t.name_str().to_string()); }
            if peak > 1.6 { loud.push(format!("{} {peak:.2}", t.name_str())); }
        }
    }
    eprintln!("imported+played {total} tones; silent {}: {:?}; hot {}: {:?}", silent.len(), silent, loud.len(), loud);
    assert!(total > 0);
    assert!(loud.is_empty());
}
