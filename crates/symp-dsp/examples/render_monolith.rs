//! Render SYMP Monolith 4 presets to WAV and print levels (files only, nothing is played).
//! cargo run -p symp-dsp --release --example render_monolith -- OUT_DIR [index ...]
use std::io::Write;
use symp_dsp::semimod::SympMonolithEngine;
use symp_model::{SympEvent, SympEventKind, SympInstrument};

fn write_wav(path: &str, l: &[f32], r: &[f32], sr: u32) {
    let mut f = std::fs::File::create(path).unwrap();
    let data_len = (l.len() * 4) as u32;
    for chunk in [&b"RIFF"[..], &(36 + data_len).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(),
        &2u16.to_le_bytes(), &sr.to_le_bytes(), &(sr * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(),
        b"data", &data_len.to_le_bytes()] {
        f.write_all(chunk).unwrap();
    }
    for i in 0..l.len() {
        for s in [l[i], r[i]] {
            f.write_all(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).unwrap();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| ".".into());
    let wanted: Vec<usize> = args.iter().skip(2).filter_map(|a| a.parse().ok()).collect();
    let sr = 48_000u32;
    let mut eng = SympMonolithEngine::new(sr as f32);
    let ev = |o: u32, k| SympEvent { sample_offset: o, kind: k };
    let on = |n: u8| SympEventKind::NoteOn { note: n, velocity: 0.85 };
    let off = |n: u8| SympEventKind::NoteOff { note: n };
    let s = sr;
    let line = [36u8, 48, 43, 39, 36, 31, 34, 36];
    let mut events = Vec::new();
    for (k, &n) in line.iter().enumerate() {
        let t = k as u32 * s / 4;
        events.push(ev(t, on(n)));
        events.push(ev(t + s / 5, off(n)));
    }
    events.push(ev(s * 2 + s / 4, on(48)));
    events.push(ev(s * 3 + s / 2, off(48)));
    for i in 0..eng.preset_count() {
        if !wanted.is_empty() && !wanted.contains(&i) {
            continue;
        }
        eng.reset();
        eng.load_preset(i);
        let len = (s * 4) as usize;
        let (mut l, mut r) = (vec![0.0; len], vec![0.0; len]);
        eng.process(&events, &mut l, &mut r);
        let rms = (l.iter().map(|x| x * x).sum::<f32>() / len as f32).sqrt();
        let m = eng.preset_meta(i);
        println!("{i}\t{}\t{}\t{rms:.4}", m.name, m.category);
        if !wanted.is_empty() {
            let safe: String = m.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
            write_wav(&format!("{out}/mono_{i:03}_{safe}.wav"), &l, &r, sr);
        }
    }
}
