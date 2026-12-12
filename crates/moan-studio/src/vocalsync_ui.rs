//! SONAR-style VocalSync UI action: aligns an audio region (dub) to the guide audio region
//! on the track directly above it using [`prowave_engine::vocalsync::align_vocal_dub`].

use crate::model::{AudioRegion, Project};
use prowave_engine::AudioFile;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Default VocalSync alignment tightness (`1.0` = full DTW warp to guide timing).
pub const DEFAULT_TIGHTNESS: f32 = 1.0;
/// Default maximum Sakoe–Chiba DTW shift window in milliseconds.
pub const DEFAULT_MAX_SHIFT_MS: f32 = 120.0;

static NEXT_SYNC_ID: AtomicU64 = AtomicU64::new(1);

fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("moan-studio-vocalsync")
}

/// Aligns the audio region `(track, region)` to the best matching audio region on `track - 1`
/// using [`prowave_engine::vocalsync::align_vocal_dub`], writes the aligned WAV to the VocalSync
/// cache, and replaces the region's audio source non-destructively in `Project`.
pub fn align_region_to_track_above(
    p: &mut Project,
    track: usize,
    region: usize,
    tightness: f32,
    max_shift_ms: f32,
) -> Result<String, String> {
    if track == 0 {
        return Err("VocalSync: no track above to use as guide".into());
    }
    let guide_track_idx = track - 1;

    let (dub_start, dub_len, dub_name, dub_audio) = {
        let r = p
            .tracks
            .get(track)
            .and_then(|t| t.regions.get(region))
            .ok_or_else(|| "VocalSync: selected region not found".to_string())?;
        let audio = r
            .audio
            .as_ref()
            .ok_or_else(|| "VocalSync: selected region has no audio".to_string())?;
        (r.start_bar, r.len_bars, r.name.clone(), audio.clone())
    };
    let dub_end = dub_start + dub_len;

    // Pick the overlapping audio region on the track above, falling back to its first audio region.
    let (guide_name, guide_audio) = {
        let above = p
            .tracks
            .get(guide_track_idx)
            .ok_or_else(|| "VocalSync: track above not found".to_string())?;
        let overlapping = above.regions.iter().find(|r| {
            r.audio.is_some() && r.start_bar < dub_end && (r.start_bar + r.len_bars) > dub_start
        });
        let chosen = overlapping
            .or_else(|| above.regions.iter().find(|r| r.audio.is_some()))
            .ok_or_else(|| "VocalSync: track above has no audio region to align to".to_string())?;
        (
            chosen.name.clone(),
            chosen.audio.as_ref().expect("checked is_some").clone(),
        )
    };

    let sr = guide_audio.file.sample_rate.max(1);
    let guide_stereo = guide_audio
        .file
        .read_stereo()
        .map_err(|e| format!("VocalSync: failed to read guide audio: {e}"))?;
    let dub_stereo = dub_audio
        .file
        .read_stereo()
        .map_err(|e| format!("VocalSync: failed to read dub audio: {e}"))?;

    let (g_start, g_len) = guide_audio.part();
    let (d_start, d_len) = dub_audio.part();

    let guide_slice = slice_stereo_frames(&guide_stereo, g_start as usize, g_len as usize);
    let dub_slice = slice_stereo_frames(&dub_stereo, d_start as usize, d_len as usize);

    if guide_slice.is_empty() || dub_slice.is_empty() {
        return Err("VocalSync: audio buffer is empty".into());
    }

    let guide_mono = stereo_to_mono(guide_slice);
    let (dub_l, dub_r) = split_stereo(dub_slice);

    let is_mono_dub = dub_l
        .iter()
        .zip(dub_r.iter())
        .all(|(l, r)| (l - r).abs() <= 1e-6);

    let aligned_l = prowave_engine::vocalsync::align_vocal_dub(
        &guide_mono,
        &dub_l,
        sr as f32,
        tightness,
        max_shift_ms,
    );
    let aligned_r = if is_mono_dub {
        aligned_l.clone()
    } else {
        prowave_engine::vocalsync::align_vocal_dub(
            &guide_mono,
            &dub_r,
            sr as f32,
            tightness,
            max_shift_ms,
        )
    };

    let aligned_stereo = interleave_stereo(&aligned_l, &aligned_r);

    let dir = cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("VocalSync: cannot create cache dir: {e}"))?;
    let seq = NEXT_SYNC_ID.fetch_add(1, Ordering::Relaxed);
    let out_path = dir.join(format!("vocalsync-{}-{seq}.wav", std::process::id()));
    prowave_engine::write_wav(&out_path, &aligned_stereo, sr)
        .map_err(|e| format!("VocalSync: failed to write aligned WAV: {e}"))?;

    let aligned_file = AudioFile::open(&out_path)
        .map_err(|e| format!("VocalSync: failed to open aligned WAV: {e}"))?;
    let peaks = Arc::new(OnceLock::new());
    if let Ok(v) = aligned_file.peaks(256) {
        let _ = peaks.set(v);
    }

    let map = p.tempo_map();
    let start_bar0 = f64::from(dub_start) - 1.0;
    let start_beats = p.bar_to_beats(start_bar0);
    let end_beats = map.advance(start_beats, aligned_file.duration_secs());
    let new_len_bars = ((p.beats_to_bar(end_beats) - start_bar0) as f32).max(0.25);

    if let Some(r) = p.tracks.get_mut(track).and_then(|t| t.regions.get_mut(region)) {
        r.audio = Some(AudioRegion::whole(aligned_file, peaks));
        r.len_bars = new_len_bars;
        p.song_rev += 1;
    }

    Ok(format!("VocalSync: aligned '{dub_name}' to '{guide_name}'"))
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
    use crate::model::{Region, RegionParams, TrackKind};
    use std::f32::consts::PI;

    fn synth_vocal_syllables(sample_rate: f32, duration_s: f32, shift_ms: f32) -> Vec<f32> {
        let n = (sample_rate * duration_s).round() as usize;
        let shift_s = shift_ms / 1000.0;
        let syllables: &[(f32, f32, f32)] = &[
            (0.15, 0.14, 180.0),
            (0.38, 0.16, 220.0),
            (0.65, 0.12, 195.0),
            (0.88, 0.18, 240.0),
            (1.18, 0.15, 200.0),
        ];
        let mut buf = vec![0.0f32; n];
        for (i, sample) in buf.iter_mut().enumerate() {
            let t = i as f32 / sample_rate - shift_s;
            let mut val = 0.0f32;
            for &(start, dur, f0) in syllables {
                if t >= start && t <= start + dur {
                    let local = (t - start) / dur;
                    let env = 0.5 * (1.0 - (2.0 * PI * local).cos());
                    let harmonic = 0.55 * (2.0 * PI * f0 * t).sin()
                        + 0.30 * (2.0 * PI * 2.0 * f0 * t).sin()
                        + 0.15 * (2.0 * PI * 3.0 * f0 * t).sin();
                    val += env * harmonic;
                }
            }
            *sample = val * 0.7;
        }
        buf
    }

    fn envelope_peak_lag_ms(guide: &[f32], dub: &[f32], sample_rate: f32, max_lag_ms: f32) -> f32 {
        let hop = ((sample_rate * 0.002).round() as usize).max(1);
        let env = |sig: &[f32]| -> Vec<f32> {
            sig.chunks(hop)
                .map(|c| {
                    let sum: f32 = c.iter().map(|s| s * s).sum();
                    (sum / c.len() as f32).sqrt()
                })
                .collect()
        };
        let eg = env(guide);
        let ed = env(dub);
        let n = eg.len().min(ed.len());
        let max_lag = ((max_lag_ms / 2.0).ceil() as isize).min((n / 2) as isize);
        let mut best_lag = 0isize;
        let mut best_corr = f32::NEG_INFINITY;
        for lag in -max_lag..=max_lag {
            let mut corr = 0.0f32;
            for i in 0..n {
                let j = i as isize + lag;
                if j >= 0 && (j as usize) < n {
                    corr += eg[i] * ed[j as usize];
                }
            }
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }
        best_lag as f32 * (hop as f32 / sample_rate) * 1000.0
    }

    fn make_audio_region(name: &str, mono: &[f32], sr: u32, path: &std::path::Path) -> Region {
        let stereo = interleave_stereo(mono, mono);
        prowave_engine::write_wav(path, &stereo, sr).expect("write test wav");
        let file = AudioFile::open(path).expect("open test wav");
        Region {
            name: name.to_string(),
            start_bar: 1.0,
            len_bars: 2.0,
            notes: Vec::new(),
            controls: Vec::new(),
            folder: None,
            audio: Some(AudioRegion::whole(file, Arc::new(OnceLock::new()))),
            params: RegionParams::default(),
            generated: None,
        }
    }

    #[test]
    fn vocalsync_align_to_track_above_reduces_lag_between_two_audio_regions() {
        let sr = 44_100u32;
        let guide_mono = synth_vocal_syllables(sr as f32, 1.6, 0.0);
        let dub_mono = synth_vocal_syllables(sr as f32, 1.6, 65.0);

        let lag_before = envelope_peak_lag_ms(&guide_mono, &dub_mono, sr as f32, 120.0);
        assert!(
            lag_before > 50.0,
            "expected ~65 ms initial lag, got {lag_before:.2} ms"
        );

        let tmp = std::env::temp_dir().join(format!("moan-vs-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let guide_wav = tmp.join("lead.wav");
        let dub_wav = tmp.join("dub.wav");

        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.add_track(TrackKind::Audio);
        p.tracks[0]
            .regions
            .push(make_audio_region("Lead Vocal", &guide_mono, sr, &guide_wav));
        p.tracks[1]
            .regions
            .push(make_audio_region("Backing Dub", &dub_mono, sr, &dub_wav));

        let rev_before = p.song_rev;
        let msg = align_region_to_track_above(&mut p, 1, 0, DEFAULT_TIGHTNESS, DEFAULT_MAX_SHIFT_MS)
            .expect("VocalSync alignment should succeed");
        assert!(msg.contains("Backing Dub") && msg.contains("Lead Vocal"));
        assert!(p.song_rev > rev_before, "song_rev must bump after alignment");

        let aligned_audio = p.tracks[1].regions[0]
            .audio
            .as_ref()
            .expect("aligned region must still have audio");
        let aligned_path = aligned_audio.file.path.clone();
        let aligned_stereo = aligned_audio
            .file
            .read_stereo()
            .expect("read aligned wav");
        let aligned_mono = stereo_to_mono(&aligned_stereo);

        let lag_after = envelope_peak_lag_ms(&guide_mono, &aligned_mono, sr as f32, 120.0);
        assert!(
            lag_after.abs() < 15.0 && lag_after.abs() < lag_before.abs() * 0.3,
            "VocalSync must dramatically reduce lag: before={lag_before:.2} ms -> after={lag_after:.2} ms"
        );

        let _ = std::fs::remove_file(&aligned_path);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vocalsync_errors_gracefully_on_track_zero_or_missing_guide() {
        let mut p = Project::empty();
        p.tracks.clear();
        p.add_track(TrackKind::Audio);
        p.add_track(TrackKind::Audio);

        assert!(align_region_to_track_above(&mut p, 0, 0, 1.0, 120.0).is_err());
        assert!(align_region_to_track_above(&mut p, 1, 0, 1.0, 120.0).is_err());
    }
}
