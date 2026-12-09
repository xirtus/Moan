// SPDX-License-Identifier: GPL-3.0-only
//! Renders musical 16-bit PCM stereo WAV showcases for all new SYMP V3 & Supplemental engines.

use moan_symp::{
    instantiate_instrument, SympEvent, SympEventKind, SympInstrument,
};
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

    // Normalize gently to -1.5 dBFS peak so every demo is balanced and pleasant to audition.
    let peak = l
        .iter()
        .chain(r.iter())
        .fold(0.0f32, |acc, &x| acc.max(x.abs()));
    let gain = if peak > 1e-4 {
        (0.84 / peak).min(4.0)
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

fn render_phrase(
    inst: &mut Box<dyn SympInstrument + Send>,
    sr: f32,
    total_s: f32,
    notes: &[NoteSpec],
    expr_swell: bool,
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
                kind: SympEventKind::ControlChange {
                    cc: 64,
                    value: 1.0,
                },
            });
        }
        if expr_swell {
            let t = pos as f32 / sr;
            let swell = 0.48 + 0.44 * (0.5 - 0.5 * (t * std::f32::consts::PI * 0.85).cos());
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange {
                    cc: 11,
                    value: swell.clamp(0.15, 0.98),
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
    let out_dir = PathBuf::from("/Users/xmacbookm5/Projects/Moan/demos_v3");
    std::fs::create_dir_all(&out_dir).expect("mkdir demos_v3");

    // 1. Bowed Strings V3 — Cremona Solo Violin (preset 0)
    let violin_melody = [
        NoteSpec { start_s: 0.05, dur_s: 0.85, note: 69, vel: 0.78 }, // A4
        NoteSpec { start_s: 0.88, dur_s: 0.65, note: 72, vel: 0.82 }, // C5
        NoteSpec { start_s: 1.50, dur_s: 0.95, note: 76, vel: 0.88 }, // E5
        NoteSpec { start_s: 2.42, dur_s: 0.60, note: 74, vel: 0.80 }, // D5
        NoteSpec { start_s: 3.00, dur_s: 1.35, note: 72, vel: 0.76 }, // C5
    ];
    let mut vln = instantiate_instrument("org.symp.bowed_v3", sr).unwrap();
    vln.load_preset(0);
    let (l, r) = render_phrase(&mut vln, sr, 4.8, &violin_melody, true, false);
    write_wav_i16_stereo(&out_dir.join("01_bowed_v3_violin.wav"), 48_000, &l, &r);

    // 2. Bowed Strings V3 — Deep Roma Cello (preset 7)
    let cello_melody = [
        NoteSpec { start_s: 0.05, dur_s: 0.90, note: 43, vel: 0.80 }, // G2
        NoteSpec { start_s: 0.92, dur_s: 0.70, note: 50, vel: 0.84 }, // D3
        NoteSpec { start_s: 1.60, dur_s: 0.95, note: 55, vel: 0.88 }, // G3
        NoteSpec { start_s: 2.52, dur_s: 0.65, note: 53, vel: 0.82 }, // F3
        NoteSpec { start_s: 3.15, dur_s: 1.25, note: 50, vel: 0.78 }, // D3
    ];
    let mut cel = instantiate_instrument("org.symp.bowed_v3", sr).unwrap();
    cel.load_preset(7);
    let (l, r) = render_phrase(&mut cel, sr, 4.8, &cello_melody, true, false);
    write_wav_i16_stereo(&out_dir.join("02_bowed_v3_cello.wav"), 48_000, &l, &r);

    // 3. Winds & Brass V3 — Tenor Sax Jazz Solo (preset 0)
    let sax_lick = [
        NoteSpec { start_s: 0.05, dur_s: 0.55, note: 58, vel: 0.75 }, // Bb3
        NoteSpec { start_s: 0.62, dur_s: 0.45, note: 62, vel: 0.82 }, // D4
        NoteSpec { start_s: 1.08, dur_s: 0.50, note: 65, vel: 0.86 }, // F4
        NoteSpec { start_s: 1.60, dur_s: 0.35, note: 68, vel: 0.90 }, // Ab4
        NoteSpec { start_s: 1.98, dur_s: 0.65, note: 67, vel: 0.84 }, // G4
        NoteSpec { start_s: 2.66, dur_s: 1.35, note: 65, vel: 0.78 }, // F4
    ];
    let mut sax = instantiate_instrument("org.symp.winds_v3", sr).unwrap();
    sax.load_preset(0);
    let (l, r) = render_phrase(&mut sax, sr, 4.5, &sax_lick, true, false);
    write_wav_i16_stereo(&out_dir.join("03_winds_v3_tenor_sax.wav"), 48_000, &l, &r);

    // 4. Winds & Brass V3 — Concert Bb Trumpet (preset 7)
    let tpt_fanfare = [
        NoteSpec { start_s: 0.05, dur_s: 0.55, note: 60, vel: 0.55 }, // C4 pp
        NoteSpec { start_s: 0.65, dur_s: 0.45, note: 67, vel: 0.78 }, // G4 mf
        NoteSpec { start_s: 1.15, dur_s: 0.45, note: 72, vel: 0.90 }, // C5 f
        NoteSpec { start_s: 1.65, dur_s: 0.35, note: 76, vel: 0.95 }, // E5 ff
        NoteSpec { start_s: 2.05, dur_s: 1.50, note: 79, vel: 0.98 }, // G5 ff shockwave
    ];
    let mut tpt = instantiate_instrument("org.symp.winds_v3", sr).unwrap();
    tpt.load_preset(7);
    let (l, r) = render_phrase(&mut tpt, sr, 4.2, &tpt_fanfare, true, false);
    write_wav_i16_stereo(&out_dir.join("04_winds_v3_trumpet.wav"), 48_000, &l, &r);

    // 5. Unsampled Grand Piano (preset 0 — Concert Grand 9ft with sustain pedal)
    let piano_notes = [
        NoteSpec { start_s: 0.05, dur_s: 1.8, note: 48, vel: 0.74 },
        NoteSpec { start_s: 0.25, dur_s: 1.6, note: 55, vel: 0.68 },
        NoteSpec { start_s: 0.45, dur_s: 1.4, note: 60, vel: 0.72 },
        NoteSpec { start_s: 0.65, dur_s: 1.2, note: 63, vel: 0.76 },
        NoteSpec { start_s: 0.85, dur_s: 1.0, note: 67, vel: 0.80 },
        NoteSpec { start_s: 1.05, dur_s: 1.8, note: 70, vel: 0.82 },
        NoteSpec { start_s: 1.75, dur_s: 1.8, note: 44, vel: 0.76 },
        NoteSpec { start_s: 1.95, dur_s: 1.6, note: 56, vel: 0.70 },
        NoteSpec { start_s: 2.15, dur_s: 1.4, note: 60, vel: 0.74 },
        NoteSpec { start_s: 2.35, dur_s: 1.6, note: 67, vel: 0.84 },
    ];
    let mut grand = instantiate_instrument("org.symp.unsampled_grand", sr).unwrap();
    grand.load_preset(0);
    let (l, r) = render_phrase(&mut grand, sr, 4.5, &piano_notes, false, true);
    write_wav_i16_stereo(&out_dir.join("05_unsampled_grand.wav"), 48_000, &l, &r);

    // 6. Pipa & World Pluck (preset 0 — Electric Pipa Concert)
    let pipa_notes = [
        NoteSpec { start_s: 0.05, dur_s: 0.45, note: 62, vel: 0.85 },
        NoteSpec { start_s: 0.45, dur_s: 0.40, note: 64, vel: 0.82 },
        NoteSpec { start_s: 0.82, dur_s: 0.45, note: 67, vel: 0.88 },
        NoteSpec { start_s: 1.25, dur_s: 0.60, note: 69, vel: 0.90 },
        NoteSpec { start_s: 1.85, dur_s: 0.35, note: 74, vel: 0.92 },
        NoteSpec { start_s: 2.20, dur_s: 1.20, note: 69, vel: 0.86 },
    ];
    let mut pipa = instantiate_instrument("org.symp.pipa_pluck", sr).unwrap();
    pipa.load_preset(0);
    let (l, r) = render_phrase(&mut pipa, sr, 4.0, &pipa_notes, false, false);
    write_wav_i16_stereo(&out_dir.join("06_pipa_pluck.wav"), 48_000, &l, &r);

    // 7. Kelly-Lochbaum Vocal Tract (preset 0 — Warm Soprano Ah)
    let vocal_notes = [
        NoteSpec { start_s: 0.05, dur_s: 1.10, note: 64, vel: 0.78 },
        NoteSpec { start_s: 1.15, dur_s: 1.10, note: 67, vel: 0.82 },
        NoteSpec { start_s: 2.25, dur_s: 1.50, note: 71, vel: 0.86 },
    ];
    let mut voc = instantiate_instrument("org.symp.vocal_tract", sr).unwrap();
    voc.load_preset(0);
    let (l, r) = render_phrase(&mut voc, sr, 4.3, &vocal_notes, true, false);
    write_wav_i16_stereo(&out_dir.join("07_vocal_tract.wav"), 48_000, &l, &r);

    // 8. FDTD Nonlinear Plate — Concert Timpani (preset 2) pp -> ff pitch glide + Gong (preset 0)
    let timp_hits = [
        NoteSpec { start_s: 0.05, dur_s: 0.8, note: 45, vel: 0.35 },
        NoteSpec { start_s: 0.85, dur_s: 0.8, note: 45, vel: 0.70 },
        NoteSpec { start_s: 1.65, dur_s: 1.2, note: 45, vel: 0.98 },
        NoteSpec { start_s: 2.60, dur_s: 1.4, note: 40, vel: 0.95 },
    ];
    let mut fdtd = instantiate_instrument("org.symp.fdtd_plate", sr).unwrap();
    fdtd.load_preset(2);
    let (l, r) = render_phrase(&mut fdtd, sr, 4.4, &timp_hits, false, false);
    write_wav_i16_stereo(&out_dir.join("08_fdtd_plate_timpani.wav"), 48_000, &l, &r);

    // 9. Neural-Physical DDSP — Solo Violin Neural (preset 0)
    let mut ddsp = instantiate_instrument("org.symp.ddsp_neural", sr).unwrap();
    ddsp.load_preset(0);
    let (l, r) = render_phrase(&mut ddsp, sr, 4.8, &violin_melody, true, false);
    write_wav_i16_stereo(&out_dir.join("09_ddsp_neural_violin.wav"), 48_000, &l, &r);

    println!("Rendered 9 V3 & Supplemental demos to {}", out_dir.display());
}
