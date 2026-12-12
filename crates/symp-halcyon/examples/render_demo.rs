//! cargo run --release --example render_demo -- <out.wav> [bank.syx]
//! Renders every factory preset (and optionally the first 8 tones of a bank)
//! playing a short chord phrase, to a 16-bit stereo WAV. Nothing is played aloud.
use symp_halcyon::SympHalcyonEngine;
use symp_model::{SympEvent, SympEventKind, SympInstrument};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "halcyon_demo.wav".into());
    let sr = 48_000.0;
    let mut e = SympHalcyonEngine::new(sr);
    if let Some(bank) = args.get(2) {
        let n = e.import_sysex(&std::fs::read(bank).expect("read bank"));
        eprintln!("imported {n} tones");
    }
    let factory = symp_halcyon::presets::FACTORY.len();
    let count = e.preset_count().min(factory + 8);
    let mut pcm: Vec<i16> = Vec::new();
    let chords: [&[u8]; 2] = [&[48, 55, 60, 64, 67], &[45, 52, 57, 60, 64]];
    for p in 0..count {
        e.reset();
        e.load_preset(p);
        let label = if p < factory { e.preset_meta(p).name.to_string() } else { e.user_bank()[p - factory].name_str().to_string() };
        eprintln!("{p:2}: {label}");
        for ch in chords {
            let solo = e.get_param(symp_halcyon::pid::ASSIGN as u32) >= 1.0;
            let notes: Vec<u8> = if solo { ch.iter().map(|n| n - 12).take(1).collect() } else { ch.to_vec() };
            let on: Vec<_> = notes.iter().map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: n, velocity: 0.85 } }).collect();
            let off: Vec<_> = notes.iter().map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: n } }).collect();
            let mut l = [0.0f32; 480];
            let mut r = [0.0f32; 480];
            for b in 0..200 {
                let ev: &[SympEvent] = if b == 0 { &on } else if b == 120 { &off } else { &[] };
                e.process(ev, &mut l, &mut r);
                for i in 0..480 {
                    pcm.push((l[i].clamp(-1.0, 1.0) * 30000.0) as i16);
                    pcm.push((r[i].clamp(-1.0, 1.0) * 30000.0) as i16);
                }
            }
        }
    }
    let data_len = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&(sr as u32).to_le_bytes());
    w.extend_from_slice(&((sr as u32) * 4).to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm { w.extend_from_slice(&s.to_le_bytes()); }
    std::fs::write(&out, w).unwrap();
    eprintln!("wrote {out}");
}
