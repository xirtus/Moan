//! Audio-to-MIDI (Polyphonic DNA) and Paulstretch Extreme Ambient Time-Stretch UI actions,
//! backed by [`prowave_stretch::extract_polyphonic_notes`] and [`prowave_stretch::paulstretch`].

use crate::model::{AudioRegion, Note, Project, Region, RegionParams, TrackKind};
use prowave_engine::AudioFile;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Default MIDI pitch extraction range (C2..C7).
pub const DEFAULT_MIN_MIDI: u8 = 36;
pub const DEFAULT_MAX_MIDI: u8 = 96;
/// Default harmonic-summation onset threshold for polyphonic extraction.
pub const DEFAULT_POLY_MIDI_THRESHOLD: f32 = 0.08;
/// Default Paulstretch ambient stretch factor (8x).
pub const DEFAULT_PAULSTRETCH_FACTOR: f32 = 8.0;
/// Default Paulstretch analysis window duration in seconds.
pub const DEFAULT_PAULSTRETCH_WINDOW_SEC: f32 = 0.25;

static NEXT_PAUL_ID: AtomicU64 = AtomicU64::new(1);

fn paulstretch_cache_dir() -> PathBuf {
    std::env::temp_dir().join("moan-studio-paulstretch")
}

/// Converts a selected audio region's chords/melody into a new Software Instrument MIDI track
/// and MIDI region with beat-accurate timings and velocities using
/// [`prowave_stretch::extract_polyphonic_notes`].
///
/// Returns the index of the newly created MIDI track.
pub fn extract_midi_from_audio_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
) -> Result<usize, String> {
    let (region_name, start_bar, len_bars, audio) = {
        let r = p
            .tracks
            .get(track_idx)
            .and_then(|t| t.regions.get(region_idx))
            .ok_or_else(|| "Extract Polyphonic MIDI: selected region not found".to_string())?;
        let audio = r
            .audio
            .as_ref()
            .ok_or_else(|| "Extract Polyphonic MIDI: selected region has no audio".to_string())?;
        (r.name.clone(), r.start_bar, r.len_bars, audio.clone())
    };

    let sr = audio.file.sample_rate.max(1);
    let stereo = audio
        .file
        .read_stereo()
        .map_err(|e| format!("Extract Polyphonic MIDI: failed to read audio: {e}"))?;
    let (start_frame, len_frames) = audio.part();
    let sliced = slice_stereo_frames(&stereo, start_frame as usize, len_frames as usize);
    if sliced.is_empty() {
        return Err("Extract Polyphonic MIDI: audio buffer is empty".into());
    }
    let mono = stereo_to_mono(sliced);

    let detected = prowave_stretch::extract_polyphonic_notes(
        &mono,
        sr as f32,
        DEFAULT_MIN_MIDI,
        DEFAULT_MAX_MIDI,
        DEFAULT_POLY_MIDI_THRESHOLD,
    );

    let map = p.tempo_map();
    let region_start_beats = p.bar_to_beats(f64::from(start_bar) - 1.0);
    let mut notes: Vec<Note> = detected
        .into_iter()
        .map(|dn| {
            let s_beats = (map.advance(region_start_beats, f64::from(dn.start_sec.max(0.0)))
                - region_start_beats)
                .max(0.0);
            let e_beats = (map.advance(region_start_beats, f64::from(dn.end_sec.max(dn.start_sec)))
                - region_start_beats)
                .max(s_beats + 0.0625);
            Note {
                start: s_beats as f32,
                len: (e_beats - s_beats).max(0.0625) as f32,
                pitch: dn.midi,
                vel: dn.velocity.clamp(1, 127),
            }
        })
        .collect();
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));

    let new_track = p.add_track(TrackKind::Instrument);
    p.tracks[new_track].name = format!("{region_name} (MIDI)");
    p.tracks[new_track].regions.push(Region {
        name: format!("{region_name} MIDI"),
        start_bar,
        len_bars,
        notes,
        controls: Vec::new(),
        folder: None,
        audio: None,
        params: RegionParams::default(),
        generated: None,
    });
    p.song_rev += 1;

    Ok(new_track)
}

/// Applies Audacity-class Paulstretch extreme ambient time-stretching to an audio region
/// using [`prowave_stretch::paulstretch`], writing the stretched WAV to cache and updating
/// the region's audio source and bar length non-destructively.
pub fn paulstretch_audio_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
    factor: f32,
) -> Result<String, String> {
    let (region_name, start_bar, audio) = {
        let r = p
            .tracks
            .get(track_idx)
            .and_then(|t| t.regions.get(region_idx))
            .ok_or_else(|| "Paulstretch: selected region not found".to_string())?;
        let audio = r
            .audio
            .as_ref()
            .ok_or_else(|| "Paulstretch: selected region has no audio".to_string())?;
        (r.name.clone(), r.start_bar, audio.clone())
    };

    let factor = if factor.is_finite() {
        factor.clamp(
            prowave_stretch::MIN_PAULSTRETCH_FACTOR,
            prowave_stretch::MAX_PAULSTRETCH_FACTOR,
        )
    } else {
        DEFAULT_PAULSTRETCH_FACTOR
    };

    let sr = audio.file.sample_rate.max(1);
    let stereo = audio
        .file
        .read_stereo()
        .map_err(|e| format!("Paulstretch: failed to read audio: {e}"))?;
    let (start_frame, len_frames) = audio.part();
    let sliced = slice_stereo_frames(&stereo, start_frame as usize, len_frames as usize);
    if sliced.is_empty() {
        return Err("Paulstretch: audio buffer is empty".into());
    }

    let (l, r) = split_stereo(sliced);
    let stretched_l = prowave_stretch::paulstretch(
        &l,
        sr as f32,
        factor,
        DEFAULT_PAULSTRETCH_WINDOW_SEC,
        0x5041_554C_0001,
    );
    let stretched_r = prowave_stretch::paulstretch(
        &r,
        sr as f32,
        factor,
        DEFAULT_PAULSTRETCH_WINDOW_SEC,
        0x5041_554C_0002,
    );
    let interleaved = interleave_stereo(&stretched_l, &stretched_r);
    if interleaved.is_empty() {
        return Err("Paulstretch: produced empty output".into());
    }

    let dir = paulstretch_cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Paulstretch: cannot create cache dir: {e}"))?;
    let seq = NEXT_PAUL_ID.fetch_add(1, Ordering::Relaxed);
    let out_path = dir.join(format!("paulstretch-{}-{seq}.wav", std::process::id()));
    prowave_engine::write_wav(&out_path, &interleaved, sr)
        .map_err(|e| format!("Paulstretch: failed to write stretched WAV: {e}"))?;

    let stretched_file = AudioFile::open(&out_path)
        .map_err(|e| format!("Paulstretch: failed to open stretched WAV: {e}"))?;
    let peaks = Arc::new(OnceLock::new());
    if let Ok(v) = stretched_file.peaks(256) {
        let _ = peaks.set(v);
    }

    let map = p.tempo_map();
    let start_bar0 = f64::from(start_bar) - 1.0;
    let start_beats = p.bar_to_beats(start_bar0);
    let end_beats = map.advance(start_beats, stretched_file.duration_secs());
    let new_len_bars = ((p.beats_to_bar(end_beats) - start_bar0) as f32).max(0.25);

    if let Some(reg) = p
        .tracks
        .get_mut(track_idx)
        .and_then(|t| t.regions.get_mut(region_idx))
    {
        reg.audio = Some(AudioRegion::whole(stretched_file, peaks));
        reg.len_bars = new_len_bars;
        p.song_rev += 1;
    }

    Ok(format!("Paulstretch ({factor:.1}x): stretched '{region_name}'"))
}

fn slice_stereo_frames(interleaved: &[f32], start_frame: usize, len_frames: usize) -> &[f32] {
    let total_frames = interleaved.len() / 2;
    let s = start_frame.min(total_frames);
    let e = (s + len_frames).min(total_frames);
    &interleaved[s * 2..e * 2]
}

fn stereo_to_mono(interleaved: &[f32]) -> Vec<f32> {
    interleaved
        .chunks_exact(2)
        .map(|lr| 0.5 * (lr[0] + lr[1]))
        .collect()
}

fn split_stereo(interleaved: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let n = interleaved.len() / 2;
    let mut l = Vec::with_capacity(n);
    let mut r = Vec::with_capacity(n);
    for lr in interleaved.chunks_exact(2) {
        l.push(lr[0]);
        r.push(lr[1]);
    }
    (l, r)
}

fn interleave_stereo(l: &[f32], r: &[f32]) -> Vec<f32> {
    let n = l.len().min(r.len());
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        out.push(l[i]);
        out.push(r[i]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::f32::consts::PI;

    fn midi_to_hz(midi: u8) -> f32 {
        440.0 * 2.0f32.powf((midi as f32 - 69.0) / 12.0)
    }

    fn synth_chord_wav(path: &std::path::Path, sr: u32, midis: &[u8], dur_s: f32) -> Region {
        let n = (sr as f32 * dur_s).round() as usize;
        let mut mono = vec![0.0f32; n];
        for (i, sample) in mono.iter_mut().enumerate() {
            let t = i as f32 / sr as f32;
            // Smooth 20 ms fade-in/out envelope.
            let fade = (t / 0.02).min(1.0).min(((dur_s - t) / 0.02).clamp(0.0, 1.0));
            let mut val = 0.0f32;
            for &m in midis {
                let f0 = midi_to_hz(m);
                val += 0.6 * (2.0 * PI * f0 * t).sin()
                    + 0.25 * (2.0 * PI * 2.0 * f0 * t).sin()
                    + 0.12 * (2.0 * PI * 3.0 * f0 * t).sin();
            }
            *sample = (val / midis.len().max(1) as f32) * 0.7 * fade;
        }
        let stereo = interleave_stereo(&mono, &mono);
        prowave_engine::write_wav(path, &stereo, sr).expect("write test chord wav");
        let file = AudioFile::open(path).expect("open test chord wav");
        Region {
            name: "Piano Chord".to_string(),
            start_bar: 1.0,
            len_bars: 1.0,
            notes: Vec::new(),
            controls: Vec::new(),
            folder: None,
            audio: Some(AudioRegion::whole(file, Arc::new(OnceLock::new()))),
            params: RegionParams::default(),
            generated: None,
        }
    }

    #[test]
    fn extract_midi_from_audio_region_detects_c_major_triad() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("cmaj.wav");

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.tracks[0]
            .regions
            .push(synth_chord_wav(&wav, sr, &[60, 64, 67], 0.8));

        let rev_before = p.song_rev;
        let midi_track = extract_midi_from_audio_region(&mut p, 0, 0)
            .expect("polyphonic MIDI extraction should succeed");
        assert!(p.song_rev > rev_before);
        assert_eq!(p.tracks[midi_track].kind, TrackKind::Instrument);
        assert_eq!(p.tracks[midi_track].regions.len(), 1);

        let extracted_pitches: BTreeSet<u8> = p.tracks[midi_track].regions[0]
            .notes
            .iter()
            .map(|n| n.pitch)
            .collect();
        let expected: BTreeSet<u8> = [60, 64, 67].into_iter().collect();
        assert_eq!(
            extracted_pitches, expected,
            "C-major chord WAV should extract exact MIDI notes {{60, 64, 67}}, got {extracted_pitches:?}"
        );
        assert!(
            p.tracks[midi_track].regions[0]
                .notes
                .iter()
                .all(|n| n.len > 0.0 && n.vel >= 1),
            "every extracted note must have positive length and velocity"
        );
    }

    #[test]
    fn paulstretch_audio_region_produces_longer_finite_ambient_wav() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("pad.wav");

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.tracks[0]
            .regions
            .push(synth_chord_wav(&wav, sr, &[60, 64, 67], 0.5));
        let orig_frames = p.tracks[0].regions[0].audio.as_ref().unwrap().file.frames;
        let orig_len_bars = p.tracks[0].regions[0].len_bars;

        let rev_before = p.song_rev;
        let msg = paulstretch_audio_region(&mut p, 0, 0, DEFAULT_PAULSTRETCH_FACTOR)
            .expect("Paulstretch should succeed");
        assert!(msg.contains("8.0x"));
        assert!(p.song_rev > rev_before);

        let stretched = p.tracks[0].regions[0]
            .audio
            .as_ref()
            .expect("region must keep audio");
        let out_path = stretched.file.path.clone();
        assert!(
            stretched.file.frames > orig_frames * 6,
            "8x paulstretch must be substantially longer: orig={orig_frames}, out={}",
            stretched.file.frames
        );
        assert!(
            p.tracks[0].regions[0].len_bars > orig_len_bars,
            "region bar length must expand after 8x stretch"
        );

        let samples = stretched.file.read_stereo().expect("read stretched wav");
        assert!(!samples.is_empty());
        assert!(
            samples.iter().all(|s| s.is_finite() && s.abs() <= 1.5),
            "stretched ambient audio must be finite and bounded"
        );
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        assert!(rms > 0.01, "stretched ambient audio must retain energy (rms={rms})");

        let _ = std::fs::remove_file(&out_path);
    }
}
