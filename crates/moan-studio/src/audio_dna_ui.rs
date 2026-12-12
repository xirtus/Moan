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
/// Default AudioSnap quantization grid (1/4-beat = 16th note) and strength (85%).
pub const DEFAULT_AUDIOSNAP_GRID_BEATS: f64 = 0.25;
pub const DEFAULT_AUDIOSNAP_STRENGTH: f32 = 0.85;
pub const DEFAULT_AUDIOSNAP_SENSITIVITY: f32 = 0.5;
/// Default De-Click & De-Clip thresholds.
pub const DEFAULT_DECLICK_SIGMA: f32 = 6.0;
pub const DEFAULT_DECLICK_MAX_SAMPLES: usize = 12;
pub const DEFAULT_DECLIP_THRESHOLD: f32 = 0.98;
/// Default 60 Hz mains hum removal settings (60, 120, 180, 240 Hz).
pub const DEFAULT_HUM_MAINS_HZ: f32 = 60.0;
pub const DEFAULT_HUM_HARMONICS: usize = 4;
pub const DEFAULT_HUM_Q: f32 = 25.0;
/// Default Spectral De-Reverb settings (amount = 0.75, room decay = 220 ms).
pub const DEFAULT_DEREVERB_AMOUNT: f32 = 0.75;
pub const DEFAULT_DEREVERB_DECAY_MS: f32 = 220.0;

static NEXT_PAUL_ID: AtomicU64 = AtomicU64::new(1);

fn paulstretch_cache_dir() -> PathBuf {
    std::env::temp_dir().join("moan-studio-paulstretch")
}

fn restoration_cache_dir() -> PathBuf {
    std::env::temp_dir().join("moan-studio-audio-tools")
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

/// Phase-locked AudioSnap transient quantization at the project BPM and 1/4-beat (16th-note)
/// grid with 85% strength using [`prowave_stretch::quantize_group_phase_locked`].
pub fn audiosnap_quantize_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
) -> Result<String, String> {
    let (region_name, start_bar, sr, l, r) = read_region_stereo_channels(p, track_idx, region_idx, "AudioSnap")?;
    let bpm = f64::from(p.tempo.max(20.0));
    let quantized = prowave_stretch::quantize_group_phase_locked(
        &[&l, &r],
        sr as f32,
        bpm,
        DEFAULT_AUDIOSNAP_GRID_BEATS,
        DEFAULT_AUDIOSNAP_STRENGTH,
        DEFAULT_AUDIOSNAP_SENSITIVITY,
    );
    if quantized.len() != 2 || quantized[0].is_empty() {
        return Err("AudioSnap: quantization produced empty output".into());
    }
    let interleaved = interleave_stereo(&quantized[0], &quantized[1]);
    replace_region_audio(p, track_idx, region_idx, start_bar, "audiosnap", &interleaved, sr)?;
    Ok(format!("AudioSnap: quantized '{region_name}' at {bpm:.1} BPM"))
}

/// Repairs impulsive clicks/pops and flat-top digital clipping on an audio region using
/// [`prowave_stretch::repair_clicks`] followed by [`prowave_stretch::repair_clips`].
pub fn repair_declick_declip_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
) -> Result<String, String> {
    let (region_name, start_bar, sr, l, r) = read_region_stereo_channels(p, track_idx, region_idx, "Repair")?;
    let l_clean = prowave_stretch::repair_clips(
        &prowave_stretch::repair_clicks(&l, DEFAULT_DECLICK_SIGMA, DEFAULT_DECLICK_MAX_SAMPLES),
        DEFAULT_DECLIP_THRESHOLD,
    );
    let r_clean = prowave_stretch::repair_clips(
        &prowave_stretch::repair_clicks(&r, DEFAULT_DECLICK_SIGMA, DEFAULT_DECLICK_MAX_SAMPLES),
        DEFAULT_DECLIP_THRESHOLD,
    );
    let interleaved = interleave_stereo(&l_clean, &r_clean);
    replace_region_audio(p, track_idx, region_idx, start_bar, "declick-declip", &interleaved, sr)?;
    Ok(format!("Repair: de-clicked & de-clipped '{region_name}'"))
}

/// Strips 60 Hz mains hum and its first 4 harmonics (60, 120, 180, 240 Hz) using a zero-phase
/// cascaded notch bank via [`prowave_stretch::remove_hum_harmonics`].
pub fn repair_remove_60hz_hum_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
) -> Result<String, String> {
    let (region_name, start_bar, sr, l, r) = read_region_stereo_channels(p, track_idx, region_idx, "Repair")?;
    let l_clean = prowave_stretch::remove_hum_harmonics(
        &l,
        sr as f32,
        DEFAULT_HUM_MAINS_HZ,
        DEFAULT_HUM_HARMONICS,
        DEFAULT_HUM_Q,
    );
    let r_clean = prowave_stretch::remove_hum_harmonics(
        &r,
        sr as f32,
        DEFAULT_HUM_MAINS_HZ,
        DEFAULT_HUM_HARMONICS,
        DEFAULT_HUM_Q,
    );
    let interleaved = interleave_stereo(&l_clean, &r_clean);
    replace_region_audio(p, track_idx, region_idx, start_bar, "dehum60", &interleaved, sr)?;
    Ok(format!("Repair: removed 60 Hz hum from '{region_name}'"))
}

/// Suppresses muddy late room-reverb tails while preserving direct dry transients using
/// [`prowave_stretch::suppress_reverb_tail`].
pub fn repair_dereverb_region(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
    amount: f32,
    decay_ms: f32,
) -> Result<String, String> {
    let (region_name, start_bar, sr, l, r) =
        read_region_stereo_channels(p, track_idx, region_idx, "De-Reverb")?;
    let amt = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        DEFAULT_DEREVERB_AMOUNT
    };
    let dec = if decay_ms.is_finite() && decay_ms > 0.0 {
        decay_ms
    } else {
        DEFAULT_DEREVERB_DECAY_MS
    };
    let l_clean = prowave_stretch::suppress_reverb_tail(&l, sr as f32, amt, dec);
    let r_clean = prowave_stretch::suppress_reverb_tail(&r, sr as f32, amt, dec);
    let interleaved = interleave_stereo(&l_clean, &r_clean);
    replace_region_audio(p, track_idx, region_idx, start_bar, "dereverb", &interleaved, sr)?;
    Ok(format!("Repair: de-reverbed '{region_name}'"))
}

fn read_region_stereo_channels(
    p: &Project,
    track_idx: usize,
    region_idx: usize,
    label: &str,
) -> Result<(String, f32, u32, Vec<f32>, Vec<f32>), String> {
    let (region_name, start_bar, audio) = {
        let r = p
            .tracks
            .get(track_idx)
            .and_then(|t| t.regions.get(region_idx))
            .ok_or_else(|| format!("{label}: selected region not found"))?;
        let audio = r
            .audio
            .as_ref()
            .ok_or_else(|| format!("{label}: selected region has no audio"))?;
        (r.name.clone(), r.start_bar, audio.clone())
    };
    let sr = audio.file.sample_rate.max(1);
    let stereo = audio
        .file
        .read_stereo()
        .map_err(|e| format!("{label}: failed to read audio: {e}"))?;
    let (start_frame, len_frames) = audio.part();
    let sliced = slice_stereo_frames(&stereo, start_frame as usize, len_frames as usize);
    if sliced.is_empty() {
        return Err(format!("{label}: audio buffer is empty"));
    }
    let (l, r) = split_stereo(sliced);
    Ok((region_name, start_bar, sr, l, r))
}

fn replace_region_audio(
    p: &mut Project,
    track_idx: usize,
    region_idx: usize,
    start_bar: f32,
    tag: &str,
    interleaved: &[f32],
    sr: u32,
) -> Result<(), String> {
    let dir = restoration_cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("{tag}: cannot create cache dir: {e}"))?;
    let seq = NEXT_PAUL_ID.fetch_add(1, Ordering::Relaxed);
    let out_path = dir.join(format!("{tag}-{}-{seq}.wav", std::process::id()));
    prowave_engine::write_wav(&out_path, interleaved, sr)
        .map_err(|e| format!("{tag}: failed to write WAV: {e}"))?;
    let file = AudioFile::open(&out_path)
        .map_err(|e| format!("{tag}: failed to open WAV: {e}"))?;
    let peaks = Arc::new(OnceLock::new());
    if let Ok(v) = file.peaks(256) {
        let _ = peaks.set(v);
    }

    let map = p.tempo_map();
    let start_bar0 = f64::from(start_bar) - 1.0;
    let start_beats = p.bar_to_beats(start_bar0);
    let end_beats = map.advance(start_beats, file.duration_secs());
    let new_len_bars = ((p.beats_to_bar(end_beats) - start_bar0) as f32).max(0.25);

    if let Some(reg) = p
        .tracks
        .get_mut(track_idx)
        .and_then(|t| t.regions.get_mut(region_idx))
    {
        reg.audio = Some(AudioRegion::whole(file, peaks));
        reg.len_bars = new_len_bars;
        p.song_rev += 1;
    }
    Ok(())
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

    fn make_mono_region(name: &str, path: &std::path::Path, mono: &[f32], sr: u32) -> Region {
        let stereo = interleave_stereo(mono, mono);
        prowave_engine::write_wav(path, &stereo, sr).expect("write test wav");
        let file = AudioFile::open(path).expect("open test wav");
        Region {
            name: name.to_string(),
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
    fn audiosnap_quantize_region_warps_and_bumps_rev() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("drums.wav");

        // 1.0 s at 120 BPM (1/4-beat grid = 0.125 s); inject crisp drum hits slightly off-grid.
        let n = sr as usize;
        let mut mono = vec![0.0f32; n];
        for &hit_sec in &[0.145f32, 0.395, 0.640, 0.890] {
            let start = (hit_sec * sr as f32) as usize;
            for k in 0..1200 {
                if start + k < n {
                    let decay = (-(k as f32) / 180.0).exp();
                    mono[start + k] += 0.85 * decay * (2.0 * PI * 180.0 * k as f32 / sr as f32).sin();
                }
            }
        }

        let mut p = Project::empty();
        p.tracks.clear();
        p.tempo = 120.0;
        p.add_track(TrackKind::Audio);
        p.tracks[0].regions.push(make_mono_region("Drums", &wav, &mono, sr));

        let rev_before = p.song_rev;
        let msg = audiosnap_quantize_region(&mut p, 0, 0).expect("AudioSnap should succeed");
        assert!(msg.contains("Drums"));
        assert!(p.song_rev > rev_before);

        let out_audio = p.tracks[0].regions[0].audio.as_ref().unwrap();
        let out_path = out_audio.file.path.clone();
        let samples = out_audio.file.read_stereo().unwrap();
        assert!(!samples.is_empty());
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 2.0));
        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn repair_declick_declip_region_removes_pop_and_bumps_rev() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("clicked.wav");

        let n = 16_384usize;
        let clean: Vec<f32> = (0..n)
            .map(|i| 0.35 * (2.0 * PI * 440.0 * i as f32 / sr as f32).sin())
            .collect();
        let mut dirty = clean.clone();
        // Inject a 3-sample +0.95 pop at sample 4000.
        dirty[4000] = 0.95;
        dirty[4001] = 0.95;
        dirty[4002] = 0.95;

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.tracks[0].regions.push(make_mono_region("Vocal", &wav, &dirty, sr));

        let rev_before = p.song_rev;
        let msg = repair_declick_declip_region(&mut p, 0, 0).expect("De-Click/De-Clip should succeed");
        assert!(msg.contains("Vocal"));
        assert!(p.song_rev > rev_before);

        let out_audio = p.tracks[0].regions[0].audio.as_ref().unwrap();
        let out_path = out_audio.file.path.clone();
        let repaired = stereo_to_mono(&out_audio.file.read_stereo().unwrap());
        assert!(repaired.iter().all(|s| s.is_finite() && s.abs() <= 1.5));
        let err_before = (dirty[4001] - clean[4001]).abs();
        let err_after = (repaired[4001] - clean[4001]).abs();
        assert!(
            err_after < err_before * 0.1,
            "pop should be repaired cleanly: err_before={err_before:.4}, err_after={err_after:.4}"
        );
        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn repair_remove_60hz_hum_region_strips_mains_and_preserves_440hz() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("hum.wav");

        let n = sr as usize; // 1.0 s
        let mut mono = vec![0.0f32; n];
        for (i, s) in mono.iter_mut().enumerate() {
            let t = i as f32 / sr as f32;
            let hum = 0.30 * (2.0 * PI * 60.0 * t).sin()
                + 0.15 * (2.0 * PI * 120.0 * t).sin()
                + 0.10 * (2.0 * PI * 180.0 * t).sin();
            let vocal = 0.35 * (2.0 * PI * 440.0 * t).sin();
            *s = hum + vocal;
        }

        let tone_mag = |buf: &[f32], freq: f32| -> f32 {
            let slice = &buf[4410..buf.len() - 4410];
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, &x) in slice.iter().enumerate() {
                let ang = 2.0 * std::f64::consts::PI * f64::from(freq) * i as f64 / f64::from(sr);
                re += f64::from(x) * ang.cos();
                im += f64::from(x) * ang.sin();
            }
            ((re * re + im * im).sqrt() / slice.len() as f64) as f32
        };

        let hum60_before = tone_mag(&mono, 60.0);
        let tone440_before = tone_mag(&mono, 440.0);

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.tracks[0].regions.push(make_mono_region("Guitar Amp", &wav, &mono, sr));

        let rev_before = p.song_rev;
        let msg = repair_remove_60hz_hum_region(&mut p, 0, 0).expect("Hum removal should succeed");
        assert!(msg.contains("Guitar Amp"));
        assert!(p.song_rev > rev_before);

        let out_audio = p.tracks[0].regions[0].audio.as_ref().unwrap();
        let out_path = out_audio.file.path.clone();
        let cleaned = stereo_to_mono(&out_audio.file.read_stereo().unwrap());
        assert!(cleaned.iter().all(|s| s.is_finite() && s.abs() <= 1.5));

        let hum60_after = tone_mag(&cleaned, 60.0);
        let tone440_after = tone_mag(&cleaned, 440.0);
        let hum_drop_db = 20.0 * (hum60_before / hum60_after.max(1e-7)).log10();
        let tone_diff_db = (20.0 * (tone440_after / tone440_before.max(1e-7)).log10()).abs();
        assert!(hum_drop_db > 15.0, "expected >15 dB 60 Hz hum drop, got {hum_drop_db:.2} dB");
        assert!(tone_diff_db < 0.5, "440 Hz tone must stay intact (diff={tone_diff_db:.2} dB)");
        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn repair_dereverb_region_suppresses_room_tail_and_preserves_direct_peak() {
        let sr = 44_100u32;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("room.wav");

        // Dry transient burst at t = 0.15 s followed by an exponential noisy room tail.
        let n = (sr as f32 * 0.9) as usize;
        let mut mono = vec![0.0f32; n];
        let hit_start = (0.15 * sr as f32) as usize;
        for k in 0..400 {
            let env = 0.5 * (1.0 - (2.0 * PI * k as f32 / 400.0).cos());
            mono[hit_start + k] += 0.85 * env * (2.0 * PI * 900.0 * k as f32 / sr as f32).sin();
        }
        // Deterministic LCG noise shaped with 220 ms exponential room decay starting right after hit.
        let mut rng = 0x1234_5678_9abc_def0u64;
        let tail_start = hit_start + 400;
        let tau = 0.22 * sr as f32;
        for (k, sample) in mono[tail_start..].iter_mut().enumerate() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let noise = (((rng >> 33) as f32) / (u32::MAX as f32 / 2.0)) - 1.0;
            *sample += 0.28 * (-(k as f32) / tau).exp() * noise;
        }

        let peak_window = |buf: &[f32]| -> f32 {
            buf[hit_start..hit_start + 500]
                .iter()
                .map(|s| s.abs())
                .fold(0.0f32, f32::max)
        };
        let tail_rms = |buf: &[f32]| -> f32 {
            let s = &buf[hit_start + 4410..hit_start + 18_000];
            (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
        };

        let peak_before = peak_window(&mono);
        let tail_before = tail_rms(&mono);

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.tracks[0].regions.push(make_mono_region("Room Mic", &wav, &mono, sr));

        let rev_before = p.song_rev;
        let msg = repair_dereverb_region(&mut p, 0, 0, 0.9, 220.0)
            .expect("De-Reverb should succeed");
        assert!(msg.contains("Room Mic"));
        assert!(p.song_rev > rev_before);

        let out_audio = p.tracks[0].regions[0].audio.as_ref().unwrap();
        let out_path = out_audio.file.path.clone();
        let cleaned = stereo_to_mono(&out_audio.file.read_stereo().unwrap());
        assert!(cleaned.iter().all(|s| s.is_finite() && s.abs() <= 1.5));

        let peak_after = peak_window(&cleaned);
        let tail_after = tail_rms(&cleaned);
        let tail_drop_db = 20.0 * (tail_before / tail_after.max(1e-7)).log10();
        let peak_diff_db = (20.0 * (peak_after / peak_before.max(1e-7)).log10()).abs();
        assert!(
            tail_drop_db > 6.0,
            "expected >6 dB room tail suppression, got {tail_drop_db:.2} dB"
        );
        assert!(
            peak_diff_db < 2.5,
            "direct transient peak should be preserved (diff={peak_diff_db:.2} dB)"
        );
        let _ = std::fs::remove_file(&out_path);
    }
}
