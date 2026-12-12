//! Render SYMP Poly-5 factory patches to WAV for listening checks (files only, nothing is played).
//! cargo run -p symp-dsp --release --example render_poly5 -- OUT_DIR [patch-name ...]
use std::io::Write;
use symp_dsp::poly5_pro::SympPoly5ProEngine;
use symp_dsp::poly5_pro_presets::POLY5_BANK;
use symp_model::{SympEvent, SympEventKind, SympInstrument};

fn write_wav(path: &str, l: &[f32], r: &[f32], sr: u32) {
    let mut f = std::fs::File::create(path).unwrap();
    let n = l.len() as u32;
    let data_len = n * 4;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_len).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&sr.to_le_bytes()).unwrap();
    f.write_all(&(sr * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_len.to_le_bytes()).unwrap();
    for i in 0..l.len() {
        for s in [l[i], r[i]] {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            f.write_all(&v.to_le_bytes()).unwrap();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| ".".into());
    let wanted: Vec<String> = args.iter().skip(2).cloned().collect();
    let sr = 48_000u32;
    let mut eng = SympPoly5ProEngine::new(sr as f32);
    let ev = |o: u32, k| SympEvent { sample_offset: o, kind: k };
    let on = |n: u8| SympEventKind::NoteOn { note: n, velocity: 0.8 };
    let off = |n: u8| SympEventKind::NoteOff { note: n };
    // A short phrase: chord, then a melody line, then release tail.
    let s = sr;
    let events = vec![
        ev(0, on(57)), ev(0, on(60)), ev(0, on(64)), ev(0, on(69)),
        ev(s * 3 / 2, off(57)), ev(s * 3 / 2, off(60)), ev(s * 3 / 2, off(64)), ev(s * 3 / 2, off(69)),
        ev(s * 2, on(45)), ev(s * 2 + s / 4, off(45)), ev(s * 2 + s / 4, on(52)), ev(s * 2 + s / 2, off(52)),
        ev(s * 2 + s / 2, on(57)), ev(s * 2 + 3 * s / 4, off(57)), ev(s * 2 + 3 * s / 4, on(64)),
        ev(s * 3 + s / 2, off(64)),
    ];
    for (i, p) in POLY5_BANK.iter().enumerate() {
        if !wanted.is_empty() && !wanted.iter().any(|w| w == p.name) {
            continue;
        }
        eng.reset();
        eng.load_preset(i);
        let len = (s * 5) as usize;
        let mut l = vec![0.0; len];
        let mut r = vec![0.0; len];
        eng.process(&events, &mut l, &mut r);
        let safe: String = p.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = format!("{out}/{:03}_{}_{}.wav", p.number, safe, p.category);
        write_wav(&path, &l, &r, sr);
        let peak = l.iter().chain(r.iter()).fold(0.0f32, |a, &b| a.max(b.abs()));
        println!("{path} peak={peak:.3}");
    }
}
