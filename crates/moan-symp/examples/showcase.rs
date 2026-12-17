//! The Last Tram • 100 BPM. Render eight coordinated performances at 48 kHz,
//! plus their stereo mix and a format-1 MIDI score with one track per part.
use moan_symp::{instantiate_instrument, SympEvent, SympEventKind::*};
use std::{fs, io, path::Path};
const SAMPLES: usize = 1_008_000;
const PARTS: [&str; 8] = [
    "spool", "mosaic", "folio", "pinfield", "poly5", "monolith", "freyja", "halcyon",
];
fn score(part: usize) -> Vec<SympEvent> {
    let mut e = vec![];
    let roots = [38, 34, 41, 36, 38, 34, 43, 38];
    let chords = [
        [57, 60, 65, 69],
        [57, 62, 65, 69],
        [57, 60, 64, 67],
        [55, 60, 64, 67],
        [57, 60, 65, 69],
        [57, 62, 65, 69],
        [58, 62, 65, 69],
        [57, 60, 65, 69],
    ];
    for bar in 0..8 {
        let c = chords[bar];
        let r = roots[bar];
        let time = |t: f32| ((16. * bar as f32 + t) * 7200.).round() as u32;
        let mut play = |t: f32, len: f32, note: u8, v: f32| {
            e.push(SympEvent {
                sample_offset: time(t),
                kind: NoteOn { note, velocity: v },
            });
            e.push(SympEvent {
                sample_offset: time(t + len),
                kind: NoteOff { note },
            });
        };
        match part {
            0 | 4 => {
                for (j, n) in c.iter().enumerate() {
                    let start = j as f32 * 0.09 + if part == 4 { 1.8 } else { 0. };
                    play(
                        start,
                        if part == 4 { 6.5 } else { 15.4 },
                        *n - if part == 4 { 12 } else { 0 },
                        0.72 + 0.035 * j as f32,
                    );
                    if part == 4 {
                        play(10. + j as f32 * 0.08, 3., *n - 12, 0.49);
                    }
                }
            }
            1 => {
                for (t, len, k, v) in [
                    (0., 3., 0, 0.76),
                    (0.11, 2.7, 1, 0.62),
                    (2.2, 1., 3, 0.55),
                    (5.1, 1.9, 2, 0.89),
                    (6.2, 1.5, 1, 0.67),
                    (8., 3.6, 3, 0.71),
                    (8.09, 3., 0, 0.63),
                    (11.2, 1., 1, 0.5),
                    (14., 1.6, 2, 0.86),
                ] {
                    play(t, len, c[k], v)
                }
            }
            2 => {
                for (j, k) in [0, 2, 1, 3, 2, 1, 2, 3].iter().enumerate() {
                    play(
                        j as f32 * 2. + 0.13 * (j % 2) as f32,
                        1.2,
                        c[*k] + 12,
                        [0.74, 0.43, 0.58, 0.5][j % 4],
                    );
                }
            }
            3 | 5 => {
                for (t, len, n, v) in [
                    (0., 2.7, r, 0.94),
                    (3.2, 0.6, r + 12, 0.57),
                    (5., 1.7, r + 7, 0.78),
                    (8., 2.3, r, 0.88),
                    (11., 0.84, r + 12, 0.66),
                    (13.1, 1.3, r + 7, 0.61),
                    (15., 0.84, roots[(bar + 1) % 8] - 1, 0.56),
                ] {
                    play(t, len, n + if part == 3 { 12 } else { 0 }, v)
                }
            }
            _ => {
                let line = [
                    [69, 72, 74, 76, 74],
                    [77, 76, 74, 72, 69],
                    [69, 67, 65, 67, 69],
                    [72, 74, 76, 72, 67],
                    [77, 76, 74, 69, 72],
                    [74, 72, 69, 65, 62],
                    [67, 69, 70, 74, 77],
                    [76, 72, 74, 69, 74],
                ][bar];
                for (j, (t, len)) in [(0., 3.3), (3.45, 1.6), (5., 4.4), (10., 1.6), (12., 3.8)]
                    .iter()
                    .enumerate()
                {
                    play(
                        *t,
                        *len,
                        line[j] + if part == 7 { 12 } else { 0 },
                        [0.83, 0.56, 0.74, 0.64, 0.87][j],
                    );
                }
            }
        }
        if part >= 6 || part == 3 {
            for i in 0..25 {
                let u = i as f32 / 24.;
                e.push(SympEvent {
                    sample_offset: time(5. + u),
                    kind: PitchBend {
                        semitones: -0.56 * (1. - u).powi(2),
                    },
                });
            }
        }
        for i in 0..32 {
            let u = i as f32 / 32.;
            e.push(SympEvent {
                sample_offset: time(u * 16.),
                kind: ControlChange {
                    cc: 1,
                    value: 0.24 * (std::f32::consts::PI * u).sin().powi(2),
                },
            });
        }
    }
    e.sort_by_key(|e| e.sample_offset);
    e
}
fn vlq(buf: &mut Vec<u8>, x: u32) {
    if x >= 128 {
        vlq(buf, x >> 7);
        *buf.last_mut().unwrap() |= 128;
    }
    buf.push((x & 127) as u8);
}
fn track(m: &mut Vec<u8>, channel: u8, id: &str, e: &[SympEvent]) {
    let mut b = vec![0, 255, 3, id.len() as u8];
    b.extend(id.as_bytes());
    if channel == 0 {
        b.extend([0, 255, 81, 3, 9, 39, 192]);
    }
    let mut t = 0;
    for ev in e {
        let when = ev.sample_offset / 60;
        vlq(&mut b, when - t);
        t = when;
        b.extend(match ev.kind {
            NoteOn { note, velocity } => [144 + channel, note, (127. * velocity).round() as u8],
            NoteOff { note } => [128 + channel, note, 0],
            PitchBend { semitones } => {
                let v = (8192. + 4096. * semitones) as u16;
                [224 + channel, (v & 127) as u8, (v >> 7) as u8]
            }
            ControlChange { cc, value } => [176 + channel, cc, (127. * value).round() as u8],
            _ => unreachable!(),
        });
    }
    vlq(&mut b, 8 * 4 * 480 - t);
    b.extend([255, 47, 0]);
    m.extend(b"MTrk");
    m.extend((b.len() as u32).to_be_bytes());
    m.extend(b);
}
fn wav(path: &Path, id: &str, data: &mut [f32]) -> io::Result<()> {
    let peak = data.iter().fold(0f32, |a, b| a.max(b.abs()));
    let rms =
        (data.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / data.len() as f64).sqrt() as f32;
    assert!(rms > 0.00001 && peak.is_finite());
    let gain = (0.81 / peak).min(0.115 / rms);
    println!("{id} peak={peak:.5} rms={rms:.5} gain={gain:.5}");
    let mut bytes = Vec::from(*b"RIFF");
    let size = data.len() as u32 * 3;
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([1, 0, 2, 0]);
    bytes.extend(48000u32.to_le_bytes());
    bytes.extend(288000u32.to_le_bytes());
    bytes.extend([6, 0, 24, 0]);
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for v in data.iter_mut() {
        *v *= gain;
        bytes.extend(&((*v * 8388607.) as i32).to_le_bytes()[..3]);
    }
    let peaks: Vec<u8> = data
        .chunks_exact(4200)
        .map(|frame| (255. * frame.iter().fold(0f32, |p, v| p.max(v.abs()))) as u8)
        .collect();
    fs::write(
        path.join(format!("{id}.js")),
        format!("peaks.{id}={peaks:?}"),
    )?;
    fs::write(path.join(format!("{id}.wav")), bytes)
}
fn main() -> io::Result<()> {
    let path = std::env::args().nth(1).unwrap_or("out/showcase".into());
    let path = Path::new(&path);
    fs::create_dir_all(path)?;
    let mut midi = Vec::from(*b"MThd\0\0\0\x06\0\x01\0\x08\x01\xe0");
    let mut mix = vec![0.; SAMPLES * 2];
    let score_only = std::env::args().nth(2).as_deref() == Some("--midi-only");
    for (i, id) in PARTS.iter().enumerate() {
        let e = score(i);
        track(&mut midi, i as u8, &format!("org.symp.{id}"), &e);
        if score_only {
            continue;
        }
        let mut inst = instantiate_instrument(&format!("org.symp.{id}"), 48000.).unwrap();
        let mut data = Vec::with_capacity(SAMPLES * 2);
        let mut j = 0;
        for t in (0..SAMPLES).step_by(128) {
            let mut ev = vec![];
            while j < e.len() && (e[j].sample_offset as usize) < t + 128 {
                let mut x = e[j];
                x.sample_offset -= t as u32;
                ev.push(x);
                j += 1;
            }
            let (mut l, mut r) = ([0.; 128], [0.; 128]);
            inst.process(&ev, &mut l, &mut r);
            for k in 0..128 {
                let g = ((SAMPLES - t - k) as f32 / 18000.).min(1.);
                data.extend([l[k] * g, r[k] * g]);
            }
        }
        wav(path, id, &mut data)?;
        let pan = [0.22, -0.35, 0.3, -0.1, -0.22, 0., 0.04, 0.32][i];
        for (k, v) in data.iter().enumerate() {
            let t = k as f32 / 96000.;
            let start = [0., 0., 4.8, 9.6, 9.6, 0., 0., 9.6][i];
            let end = [22., 22., 19.2, 19.2, 19.2, 22., 22., 19.2][i];
            let g = ((t - start) * 24.).clamp(0., 1.) * ((end - t) * 4.).clamp(0., 1.);
            mix[k] += g
                * v
                * [0.51, 0.71, 0.32, 0.37, 0.35, 0.78, 0.82, 0.23][i]
                * (1. + if k % 2 == 0 { -pan } else { pan });
        }
    }
    fs::write(path.join("tram.mid"), midi)?;
    if score_only {
        return Ok(());
    }
    wav(path, "ensemble", &mut mix)?;
    fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/examples/showcase.html"),
        path.join("index.html"),
    )?;
    Ok(())
}
