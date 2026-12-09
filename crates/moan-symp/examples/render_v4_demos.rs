// SPDX-License-Identifier: GPL-3.0-only
//! Renders V4 acoustic demos for the 5 flagship solo instruments + DDSP Neural Violin,
//! plus paired `v3_before_vs_v4_after` 16-bit PCM stereo WAV audition comparisons.

use moan_symp::{
    instantiate_instrument, SympEvent, SympEventKind, SympInstrument,
};
use std::path::{Path, PathBuf};

const SAMPLE_RATE_U32: u32 = 48_000;
const SAMPLE_RATE_F32: f32 = 48_000.0;
const BLOCK_FRAMES: usize = 128;
const SILENCE_GAP_S: f32 = 0.5;

fn encode_wav_header(sr: u32, data_bytes: u32) -> [u8; 44] {
    let mut hdr = [0u8; 44];
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&1u16.to_le_bytes());
    hdr[22..24].copy_from_slice(&2u16.to_le_bytes());
    hdr[24..28].copy_from_slice(&sr.to_le_bytes());
    hdr[28..32].copy_from_slice(&(sr * 4).to_le_bytes());
    hdr[32..34].copy_from_slice(&4u16.to_le_bytes());
    hdr[34..36].copy_from_slice(&16u16.to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    hdr
}

fn write_wav_i16_stereo(path: &Path, sr: u32, l: &[f32], r: &[f32]) {
    let n = l.len().min(r.len());
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(&encode_wav_header(sr, data_bytes));

    // Normalize gently to -1.5 dBFS peak so every demo matches render_v3_demos.rs.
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

struct WavPcmStereo48k {
    pcm_bytes: Vec<u8>,
}

fn read_verified_wav_i16_stereo_48k(path: &Path) -> WavPcmStereo48k {
    let bytes = std::fs::read(path).unwrap_or_else(|e| {
        panic!("failed to read WAV {}: {e}", path.display());
    });
    assert!(
        bytes.len() >= 44 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "invalid RIFF/WAVE header in {}",
        path.display()
    );

    let mut pos = 12usize;
    let mut fmt_ok = false;
    let mut pcm_bytes: Option<Vec<u8>> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start
            .checked_add(chunk_size)
            .expect("chunk size overflow");
        assert!(
            payload_end <= bytes.len(),
            "truncated WAV chunk in {}",
            path.display()
        );

        if chunk_id == b"fmt " {
            assert!(
                chunk_size >= 16,
                "invalid fmt chunk size in {}",
                path.display()
            );
            let p = &bytes[payload_start..payload_end];
            let audio_format = u16::from_le_bytes([p[0], p[1]]);
            let channels = u16::from_le_bytes([p[2], p[3]]);
            let sample_rate = u32::from_le_bytes([p[4], p[5], p[6], p[7]]);
            let bits_per_sample = u16::from_le_bytes([p[14], p[15]]);
            assert_eq!(
                audio_format, 1,
                "expected PCM format=1 in {}",
                path.display()
            );
            assert_eq!(
                channels, 2,
                "expected stereo channels=2 in {}",
                path.display()
            );
            assert_eq!(
                sample_rate, SAMPLE_RATE_U32,
                "expected 48000 Hz sample rate in {}",
                path.display()
            );
            assert_eq!(
                bits_per_sample, 16,
                "expected 16-bit PCM in {}",
                path.display()
            );
            fmt_ok = true;
        } else if chunk_id == b"data" {
            assert_eq!(
                chunk_size % 4,
                0,
                "unaligned stereo 16-bit data length in {}",
                path.display()
            );
            pcm_bytes = Some(bytes[payload_start..payload_end].to_vec());
        }

        // RIFF chunks are word-aligned (padded to even byte count).
        pos = payload_end + (chunk_size & 1);
    }

    assert!(fmt_ok, "missing fmt chunk in {}", path.display());
    let pcm_bytes = pcm_bytes.unwrap_or_else(|| panic!("missing data chunk in {}", path.display()));
    assert!(
        !pcm_bytes.is_empty(),
        "empty PCM data chunk in {}",
        path.display()
    );
    WavPcmStereo48k { pcm_bytes }
}

fn write_before_vs_after_comparison(v3_path: &Path, v4_path: &Path, out_path: &Path) {
    let v3 = read_verified_wav_i16_stereo_48k(v3_path);
    let v4 = read_verified_wav_i16_stereo_48k(v4_path);
    let silence_frames = (SAMPLE_RATE_F32 * SILENCE_GAP_S).round() as usize;
    let silence_bytes = silence_frames * 4;
    let total_data_bytes = v3.pcm_bytes.len() + silence_bytes + v4.pcm_bytes.len();
    let total_data_u32 = u32::try_from(total_data_bytes).expect("WAV payload fits u32");

    let mut out = Vec::with_capacity(44 + total_data_bytes);
    out.extend_from_slice(&encode_wav_header(SAMPLE_RATE_U32, total_data_u32));
    out.extend_from_slice(&v3.pcm_bytes);
    out.resize(out.len() + silence_bytes, 0u8);
    out.extend_from_slice(&v4.pcm_bytes);
    std::fs::write(out_path, out).expect("write comparison wav");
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

    let mut pos = 0usize;
    while pos < total_frames {
        let end = (pos + BLOCK_FRAMES).min(total_frames);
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
    let sr = SAMPLE_RATE_F32;
    let v3_dir = PathBuf::from("/Users/xmacbookm5/Projects/Moan/demos_v3");
    let v4_dir = PathBuf::from("/Users/xmacbookm5/Projects/Moan/demos_v4");
    let cmp_dir = v4_dir.join("comparisons");
    std::fs::create_dir_all(&v4_dir).expect("mkdir demos_v4");
    std::fs::create_dir_all(&cmp_dir).expect("mkdir demos_v4/comparisons");

    // 1. Bowed Strings V3/V4 — Solo Violin (preset 0)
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
    write_wav_i16_stereo(&v4_dir.join("01_bowed_v3_violin.wav"), SAMPLE_RATE_U32, &l, &r);

    // 2. Bowed Strings V3/V4 — Solo Cello (preset 7)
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
    write_wav_i16_stereo(&v4_dir.join("02_bowed_v3_cello.wav"), SAMPLE_RATE_U32, &l, &r);

    // 3. Winds & Brass V3/V4 — Tenor Sax Jazz Solo (preset 0)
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
    write_wav_i16_stereo(&v4_dir.join("03_winds_v3_tenor_sax.wav"), SAMPLE_RATE_U32, &l, &r);

    // 4. Winds & Brass V3/V4 — Concert Trumpet (preset 7)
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
    write_wav_i16_stereo(&v4_dir.join("04_winds_v3_trumpet.wav"), SAMPLE_RATE_U32, &l, &r);

    // 5. Unsampled Grand Piano (preset 0 — Concert Grand with sustain pedal)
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
    write_wav_i16_stereo(&v4_dir.join("05_unsampled_grand.wav"), SAMPLE_RATE_U32, &l, &r);

    // 9. Neural-Physical DDSP — Solo Violin Neural (preset 0)
    let mut ddsp = instantiate_instrument("org.symp.ddsp_neural", sr).unwrap();
    ddsp.load_preset(0);
    let (l, r) = render_phrase(&mut ddsp, sr, 4.8, &violin_melody, true, false);
    write_wav_i16_stereo(&v4_dir.join("09_ddsp_neural_violin.wav"), SAMPLE_RATE_U32, &l, &r);

    // Generate paired v3_before_vs_v4_after 16-bit PCM stereo audition WAVs.
    let pairs = [
        ("01_bowed_v3_violin.wav", "01_violin_v3_before_vs_v4_after.wav"),
        ("02_bowed_v3_cello.wav", "02_cello_v3_before_vs_v4_after.wav"),
        ("03_winds_v3_tenor_sax.wav", "03_tenor_sax_v3_before_vs_v4_after.wav"),
        ("04_winds_v3_trumpet.wav", "04_trumpet_v3_before_vs_v4_after.wav"),
        ("05_unsampled_grand.wav", "05_grand_piano_v3_before_vs_v4_after.wav"),
        ("09_ddsp_neural_violin.wav", "09_ddsp_violin_v3_before_vs_v4_after.wav"),
    ];
    for (demo_name, cmp_name) in pairs {
        write_before_vs_after_comparison(
            &v3_dir.join(demo_name),
            &v4_dir.join(demo_name),
            &cmp_dir.join(cmp_name),
        );
    }

    println!(
        "Rendered 6 V4 demos to {} and 6 before/after comparisons to {}",
        v4_dir.display(),
        cmp_dir.display()
    );
}
