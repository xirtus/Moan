// SPDX-License-Identifier: GPL-3.0-only
//! Renders expressive, human-phrased 16-bit PCM stereo WAV showcases for SYMP Acoustic V5 (Hybrid SMS).

use moan_symp::{instantiate_instrument, SympEvent, SympEventKind, SympInstrument};
use std::path::PathBuf;

fn write_wav_i16_stereo(path: &std::path::Path, sr: u32, l: &[f32], r: &[f32]) {
    let n = l.len().min(r.len());
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let peak = l
        .iter()
        .chain(r.iter())
        .fold(0.0f32, |acc, &x| acc.max(x.abs()));
    let gain = if peak > 1e-4 {
        (0.86 / peak).min(4.0)
    } else {
        1.0
    };
    for i in 0..n {
        let sl = ((l[i] * gain).clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let sr_s = ((r[i] * gain).clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&sl.to_le_bytes());
        buf.extend_from_slice(&sr_s.to_le_bytes());
    }
    std::fs::write(path, buf).expect("write wav");
}

struct NoteSpec {
    start_s: f32,
    dur_s: f32,
    note: u8,
    vel: f32,
}

fn render_expressive(
    inst: &mut Box<dyn SympInstrument + Send>,
    sr: f32,
    total_s: f32,
    notes: &[NoteSpec],
    hairpin_cc11: bool,
    sustain_pedal: bool,
) -> (Vec<f32>, Vec<f32>) {
    let total_frames = (sr * total_s) as usize;
    let mut out_l = vec![0.0f32; total_frames];
    let mut out_r = vec![0.0f32; total_frames];
    let block = 128usize;

    let mut pos = 0usize;
    while pos < total_frames {
        let end = (pos + block).min(total_frames);
        let mut evs: Vec<SympEvent> = Vec::new();
        if pos == 0 && sustain_pedal {
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange { cc: 64, value: 1.0 },
            });
        }
        if hairpin_cc11 {
            let t = pos as f32 / sr;
            // Expressive musical arch: rises from mp -> f -> swells to ff -> tapers to mp
            let u = (t / total_s).clamp(0.0, 1.0);
            let arch = 0.38 + 0.58 * (u * std::f32::consts::PI).sin().powf(0.85);
            let micro = 0.06 * (t * 2.1).sin();
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange {
                    cc: 11,
                    value: (arch + micro).clamp(0.20, 0.98),
                },
            });
        }
        for n in notes {
            let on_f = (n.start_s * sr) as usize;
            let off_f = ((n.start_s + n.dur_s) * sr) as usize;
            if on_f >= pos && on_f < end {
                evs.push(SympEvent {
                    sample_offset: (on_f - pos) as u32,
                    kind: SympEventKind::NoteOn {
                        note: n.note,
                        velocity: n.vel,
                    },
                });
            }
            if off_f >= pos && off_f < end {
                evs.push(SympEvent {
                    sample_offset: (off_f - pos) as u32,
                    kind: SympEventKind::NoteOff { note: n.note },
                });
            }
        }
        inst.process(&evs, &mut out_l[pos..end], &mut out_r[pos..end]);
        pos = end;
    }
    (out_l, out_r)
}

fn main() {
    let sr = 48_000.0f32;
    let out_dir = PathBuf::from("/Users/xmacbookm5/Projects/Moan/demos_v5");
    std::fs::create_dir_all(&out_dir).expect("mkdir demos_v5");

    // 1. Solo Violin V5.2 (Single-Session Anechoic Harmonics + Continuous Real Looping Bow-Hair Residual)
    let violin_notes = [
        NoteSpec { start_s: 0.05, dur_s: 0.95, note: 69, vel: 0.72 }, // A4
        NoteSpec { start_s: 0.96, dur_s: 0.72, note: 72, vel: 0.80 }, // C5 (legato overlap)
        NoteSpec { start_s: 1.64, dur_s: 1.05, note: 76, vel: 0.90 }, // E5
        NoteSpec { start_s: 2.65, dur_s: 0.68, note: 74, vel: 0.82 }, // D5
        NoteSpec { start_s: 3.30, dur_s: 1.45, note: 72, vel: 0.76 }, // C5
    ];
    let mut eng = instantiate_instrument("org.symp.sms_v5", sr).unwrap();
    eng.load_preset(0);
    let (l, r) = render_expressive(&mut eng, sr, 5.2, &violin_notes, true, false);
    write_wav_i16_stereo(&out_dir.join("01_sms_v5_violin.wav"), 48_000, &l, &r);

    // 2. Solo Cello V5.2 (Single-Session Anechoic Harmonics + Continuous Real Looping Bow-Hair Residual)
    let cello_notes = [
        NoteSpec { start_s: 0.05, dur_s: 0.98, note: 43, vel: 0.76 }, // G2
        NoteSpec { start_s: 0.99, dur_s: 0.76, note: 50, vel: 0.84 }, // D3
        NoteSpec { start_s: 1.72, dur_s: 1.05, note: 55, vel: 0.90 }, // G3
        NoteSpec { start_s: 2.74, dur_s: 0.68, note: 53, vel: 0.82 }, // F3
        NoteSpec { start_s: 3.38, dur_s: 1.45, note: 50, vel: 0.78 }, // D3
    ];
    eng.load_preset(1);
    let (l, r) = render_expressive(&mut eng, sr, 5.2, &cello_notes, true, false);
    write_wav_i16_stereo(&out_dir.join("02_sms_v5_cello.wav"), 48_000, &l, &r);

    // 3. Tenor Sax V5/V6 — Deep, Brassy Studio MTG Tenor Sax (Trumpet-grade hybrid SMS)
    let sax_notes = [
        NoteSpec { start_s: 0.05, dur_s: 0.62, note: 50, vel: 0.78 }, // D3 (deep brassy tenor!)
        NoteSpec { start_s: 0.64, dur_s: 0.52, note: 55, vel: 0.84 }, // G3
        NoteSpec { start_s: 1.13, dur_s: 0.56, note: 58, vel: 0.90 }, // Bb3
        NoteSpec { start_s: 1.66, dur_s: 0.44, note: 62, vel: 0.95 }, // D4
        NoteSpec { start_s: 2.07, dur_s: 0.72, note: 60, vel: 0.88 }, // C4
        NoteSpec { start_s: 2.76, dur_s: 1.55, note: 58, vel: 0.84 }, // Bb3
    ];
    eng.load_preset(2);
    let (l, r) = render_expressive(&mut eng, sr, 4.8, &sax_notes, true, false);
    write_wav_i16_stereo(&out_dir.join("03_sms_v5_tenor_sax.wav"), 48_000, &l, &r);

    // 4. Concert Trumpet V5 — pp velvet -> ff heroic fanfare
    let tpt_notes = [
        NoteSpec { start_s: 0.05, dur_s: 0.58, note: 60, vel: 0.48 }, // C4 pp
        NoteSpec { start_s: 0.68, dur_s: 0.48, note: 67, vel: 0.76 }, // G4 mf
        NoteSpec { start_s: 1.20, dur_s: 0.48, note: 72, vel: 0.88 }, // C5 f
        NoteSpec { start_s: 1.72, dur_s: 0.38, note: 76, vel: 0.95 }, // E5 ff
        NoteSpec { start_s: 2.14, dur_s: 1.60, note: 79, vel: 0.98 }, // G5 ff
    ];
    eng.load_preset(3);
    let (l, r) = render_expressive(&mut eng, sr, 4.4, &tpt_notes, true, false);
    write_wav_i16_stereo(&out_dir.join("04_sms_v5_trumpet.wav"), 48_000, &l, &r);

    // 5. Concert Grand Piano V5 — Expressive neo-soul arpeggio with sustain pedal
    let grand_notes = [
        NoteSpec { start_s: 0.05, dur_s: 2.0, note: 48, vel: 0.72 },
        NoteSpec { start_s: 0.28, dur_s: 1.8, note: 55, vel: 0.66 },
        NoteSpec { start_s: 0.50, dur_s: 1.6, note: 60, vel: 0.70 },
        NoteSpec { start_s: 0.72, dur_s: 1.4, note: 63, vel: 0.76 },
        NoteSpec { start_s: 0.94, dur_s: 1.2, note: 67, vel: 0.82 },
        NoteSpec { start_s: 1.16, dur_s: 2.0, note: 70, vel: 0.85 },
        NoteSpec { start_s: 1.95, dur_s: 2.0, note: 44, vel: 0.74 },
        NoteSpec { start_s: 2.18, dur_s: 1.8, note: 56, vel: 0.68 },
        NoteSpec { start_s: 2.40, dur_s: 1.6, note: 60, vel: 0.74 },
        NoteSpec { start_s: 2.62, dur_s: 1.8, note: 67, vel: 0.86 },
    ];
    eng.load_preset(4);
    let (l, r) = render_expressive(&mut eng, sr, 4.8, &grand_notes, false, true);
    write_wav_i16_stereo(&out_dir.join("05_sms_v5_grand.wav"), 48_000, &l, &r);

    println!("Rendered all 5 SYMP Acoustic V5 (Hybrid SMS) demos to {}", out_dir.display());
}
