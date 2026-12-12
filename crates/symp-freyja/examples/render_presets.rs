//! Render every factory preset to WAV (no audio playback) and print level statistics.
//! Usage: cargo run --release --example render_presets -- <out_dir> [filter]
use std::sync::Arc;
use symp_freyja::presets::FACTORY;
use symp_freyja::tables::WtBank;
use symp_freyja::{Freyja, MidiEvent};

fn write_wav(path: &str, l: &[f32], r: &[f32], sr: u32) {
    let mut d = Vec::with_capacity(44 + l.len() * 4);
    let n = l.len() as u32;
    d.extend_from_slice(b"RIFF");
    d.extend_from_slice(&(36 + n * 4).to_le_bytes());
    d.extend_from_slice(b"WAVEfmt ");
    d.extend_from_slice(&16u32.to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&2u16.to_le_bytes());
    d.extend_from_slice(&sr.to_le_bytes());
    d.extend_from_slice(&(sr * 4).to_le_bytes());
    d.extend_from_slice(&4u16.to_le_bytes());
    d.extend_from_slice(&16u16.to_le_bytes());
    d.extend_from_slice(b"data");
    d.extend_from_slice(&(n * 4).to_le_bytes());
    for i in 0..l.len() {
        for s in [l[i], r[i]] {
            d.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    std::fs::write(path, d).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "/tmp/freyja_renders".into());
    let filter = args.get(2).cloned().unwrap_or_default();
    std::fs::create_dir_all(&out).unwrap();
    let sr = 44_100.0;
    let bank = Arc::new(WtBank::new(sr));
    let block = 256;
    let secs = 4.0;
    let total = (sr * secs) as usize;
    let mut bad = 0;
    println!("category\tname\tpeak\trms\tnan\tvoices_at_end");
    let files: Vec<(String, String, Vec<u8>)> = if args.len() > 3 && args[2] == "--files" {
        args[3..]
            .iter()
            .map(|p| {
                let pb = std::path::Path::new(p);
                let cat = pb.parent().and_then(|d| d.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let name = pb.file_stem().unwrap().to_string_lossy().into_owned();
                (cat, name, std::fs::read(p).unwrap())
            })
            .collect()
    } else {
        FACTORY.iter().map(|(c, n, b)| (c.to_string(), n.to_string(), b.to_vec())).collect()
    };
    for (cat, name, bytes) in &files {
        let (cat, name) = (cat.as_str(), name.as_str());
        if !filter.is_empty() && filter != "--files" && !name.contains(&filter) && !cat.contains(&filter) {
            continue;
        }
        let mut s = Freyja::with_bank(bank.clone(), sr);
        assert!(s.load_odin(bytes), "parse failed: {name}");
        // 1 s silent pre-roll (same as the reference harness) so LFOs/FX free-run identically.
        {
            let (mut a, mut b) = (vec![0.0f32; block], vec![0.0f32; block]);
            let mut p = 0;
            while p < sr as usize {
                s.process(&mut a, &mut b, &[]);
                p += block;
            }
        }
        let mut l = vec![0.0f32; total];
        let mut r = vec![0.0f32; total];
        let mut pos = 0;
        while pos < total {
            let n = block.min(total - pos);
            let mut ev = Vec::new();
            let t = pos as f32 / sr;
            let t2 = (pos + n) as f32 / sr;
            let at = |x: f32| ((x - t) * sr) as usize;
            // C minor triad held 2.5 s.
            if t <= 0.0 && 0.0 < t2 {
                for k in [48u8, 51, 55] {
                    ev.push((at(0.0), MidiEvent::NoteOn { note: k, velocity: 100 }));
                }
            }
            if t <= 2.5 && 2.5 < t2 {
                for k in [48u8, 51, 55] {
                    ev.push((at(2.5), MidiEvent::NoteOff { note: k }));
                }
            }
            s.process(&mut l[pos..pos + n], &mut r[pos..pos + n], &ev);
            pos += n;
        }
        let nan = l.iter().chain(r.iter()).filter(|x| !x.is_finite()).count();
        let peak = l.iter().chain(r.iter()).fold(0.0f32, |a, &x| a.max(x.abs()));
        let rms = (l.iter().chain(r.iter()).map(|x| (x * x) as f64).sum::<f64>() / (2 * total) as f64).sqrt();
        if nan > 0 || peak < 1e-4 || peak > 4.0 {
            bad += 1;
        }
        println!("{cat}\t{name}\t{peak:.3}\t{rms:.4}\t{nan}\t{}", s.active_voices());
        let fname = format!("{out}/{}__{}.wav", cat.replace(' ', "_").replace('&', "and"), name.replace(['/', ' '], "_"));
        write_wav(&fname, &l, &r, sr as u32);
    }
    eprintln!("suspicious: {bad}");
}
