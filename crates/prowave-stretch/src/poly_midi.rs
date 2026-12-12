//! Polyphonic Audio-to-MIDI / DNA Note Extractor.
//!
//! [`extract_polyphonic_notes`] analyzes mono audio with a 4096-point Hann STFT (1024-sample hop)
//! and performs Klapuri-style **harmonic summation with iterative spectral subtraction** across
//! MIDI pitches `min_midi..=max_midi`. Subtracting each detected fundamental and its harmonics
//! from the residual magnitude spectrum suppresses octave and fifth ghost detections, followed
//! by temporal median filtering and `>= 50 ms` onset-offset note segmentation.
//!
//! Zero external dependencies (pure-Rust radix-2 Cooley-Tukey FFT).

use std::f64::consts::TAU;

/// STFT window / FFT size.
const FFT_SIZE: usize = 4096;
/// STFT hop size (75% overlap).
const HOP_SIZE: usize = 1024;
/// Half-spectrum bin count (`FFT_SIZE / 2 + 1`).
const HALF_BINS: usize = FFT_SIZE / 2 + 1;
/// Maximum simultaneous polyphonic notes extracted per frame.
const MAX_POLYPHONY: usize = 8;
/// Number of harmonics summed in the pitch salience function.
const SALIENCE_HARMONICS: usize = 6;
/// Number of harmonics subtracted from the residual spectrum per detected note.
const SUBTRACT_HARMONICS: usize = 10;
/// Minimum note duration in seconds (50 ms).
const MIN_NOTE_DURATION_SEC: f32 = 0.05;

/// A single polyphonic note event extracted from audio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetectedNote {
    /// MIDI note number (`0..=127`, where `60 = C4`, `69 = A4 = 440 Hz`).
    pub midi: u8,
    /// Note onset time in seconds.
    pub start_sec: f32,
    /// Note offset time in seconds.
    pub end_sec: f32,
    /// Estimated MIDI velocity (`1..=127`).
    pub velocity: u8,
}

/// Converts a MIDI note number to frequency in Hz (`A4 = 69 -> 440.0 Hz`).
#[inline]
fn midi_to_hz(midi: u8) -> f64 {
    440.0 * 2.0_f64.powf((midi as f64 - 69.0) / 12.0)
}

/// Extracts polyphonic MIDI note events from mono `input` audio.
///
/// - `input`: mono audio samples.
/// - `sample_rate`: sample rate in Hz.
/// - `min_midi` / `max_midi`: inclusive MIDI note search range (clamped to `0..=127`).
/// - `threshold`: linear magnitude threshold for fundamental detection (e.g. `0.05` ≈ `-26 dBFS`).
pub fn extract_polyphonic_notes(
    input: &[f32],
    sample_rate: f32,
    min_midi: u8,
    max_midi: u8,
    threshold: f32,
) -> Vec<DetectedNote> {
    if input.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Vec::new();
    }

    let lo = min_midi.min(127);
    let hi = max_midi.min(127);
    if lo > hi {
        return Vec::new();
    }

    let peak_input = input
        .iter()
        .fold(0.0f32, |acc, &s| if s.is_finite() { acc.max(s.abs()) } else { acc });
    if peak_input < 1e-5 {
        return Vec::new();
    }

    let thresh = if threshold.is_finite() {
        threshold.clamp(1e-4, 1.0) as f64
    } else {
        0.05
    };

    let sr = sample_rate as f64;
    let bin_hz = sr / FFT_SIZE as f64;

    // Precompute Hann window and coherent amplitude normalization factor (`sum(hann) / 2`).
    let hann: Vec<f64> = (0..FFT_SIZE)
        .map(|n| 0.5 * (1.0 - (TAU * n as f64 / FFT_SIZE as f64).cos()))
        .collect();
    let norm_scale = 2.0 / hann.iter().sum::<f64>();

    let fft = PolyFft::new(FFT_SIZE);

    let num_frames = if input.len() <= FFT_SIZE {
        1
    } else {
        (input.len() - FFT_SIZE) / HOP_SIZE + 1
    };

    let pitch_count = (hi - lo) as usize + 1;
    // Per-pitch amplitude timeline: `pianoroll[pitch_idx * num_frames + frame]`.
    let mut pianoroll = vec![0.0f64; pitch_count * num_frames];

    let mut re = vec![0.0f64; FFT_SIZE];
    let mut im = vec![0.0f64; FFT_SIZE];
    let mut res_mag = vec![0.0f64; HALF_BINS];

    for frame in 0..num_frames {
        let start = frame * HOP_SIZE;
        let mut frame_energy = 0.0f64;
        for i in 0..FFT_SIZE {
            let raw = input.get(start + i).copied().unwrap_or(0.0);
            let s = if raw.is_finite() { raw as f64 } else { 0.0 };
            let ws = s * hann[i];
            frame_energy += ws * ws;
            re[i] = ws;
            im[i] = 0.0;
        }
        let frame_rms = (frame_energy / FFT_SIZE as f64).sqrt();
        if frame_rms < thresh * 0.1 {
            continue;
        }

        fft.fft(&mut re, &mut im);

        let mut max_bin_mag = 0.0f64;
        for k in 0..HALF_BINS {
            let m = re[k].hypot(im[k]) * norm_scale;
            res_mag[k] = m;
            if m > max_bin_mag {
                max_bin_mag = m;
            }
        }
        if max_bin_mag < thresh {
            continue;
        }

        // Iterative harmonic summation + spectral subtraction.
        let mut used = [false; 128];
        let mut frame_notes: Vec<(u8, f64)> = Vec::with_capacity(MAX_POLYPHONY);

        for _ in 0..MAX_POLYPHONY {
            let mut best_midi: Option<u8> = None;
            let mut best_score = 0.0f64;
            let mut best_fund_mag = 0.0f64;

            for midi in lo..=hi {
                if used[midi as usize] {
                    continue;
                }
                let f0 = midi_to_hz(midi);
                if f0 >= sr * 0.48 {
                    continue;
                }

                let m1 = local_peak_mag(&res_mag, f0, bin_hz);
                // Gate on genuine fundamental energy to prevent sub-octave ghosts.
                if m1 < thresh {
                    continue;
                }

                let mut score = m1;
                for h in 2..=SALIENCE_HARMONICS {
                    let fh = f0 * (h as f64);
                    if fh >= sr * 0.48 {
                        break;
                    }
                    let mh = local_peak_mag(&res_mag, fh, bin_hz);
                    // Cap harmonic contribution relative to fundamental so an upper note's
                    // energy cannot inflate a sub-octave candidate.
                    let capped = mh.min(m1 * 1.25);
                    let weight = 1.0 / (h as f64).powf(0.75);
                    score += weight * capped;
                }

                if score > best_score {
                    best_score = score;
                    best_midi = Some(midi);
                    best_fund_mag = m1;
                }
            }

            let Some(midi) = best_midi else {
                break;
            };
            if best_fund_mag < thresh {
                break;
            }

            used[midi as usize] = true;
            frame_notes.push((midi, best_fund_mag));

            // Subtract fundamental and harmonics (with Hann mainlobe width) from residual
            // spectrum so octave/fifth harmonics cannot trigger phantom notes.
            subtract_harmonic_series(&mut res_mag, midi_to_hz(midi), bin_hz, sr);
        }

        for (midi, amp) in frame_notes {
            let p_idx = (midi - lo) as usize;
            pianoroll[p_idx * num_frames + frame] = amp;
        }
    }

    // Temporal 3-frame median filter per pitch to remove isolated 1-frame glitches.
    let mut filtered = vec![0.0f64; pitch_count * num_frames];
    for p_idx in 0..pitch_count {
        let row_off = p_idx * num_frames;
        for f in 0..num_frames {
            let a = if f > 0 { pianoroll[row_off + f - 1] } else { pianoroll[row_off + f] };
            let b = pianoroll[row_off + f];
            let c = if f + 1 < num_frames {
                pianoroll[row_off + f + 1]
            } else {
                pianoroll[row_off + f]
            };
            filtered[row_off + f] = median3(a, b, c);
        }
    }

    // Segment active runs into `DetectedNote` events (>= 50 ms minimum duration).
    let total_sec = input.len() as f32 / sample_rate;
    let mut notes: Vec<DetectedNote> = Vec::new();

    for p_idx in 0..pitch_count {
        let midi = lo + p_idx as u8;
        let row = &filtered[p_idx * num_frames..(p_idx + 1) * num_frames];

        let mut f = 0;
        while f < num_frames {
            if row[f] < thresh {
                f += 1;
                continue;
            }
            let start_f = f;
            let mut peak_amp = row[f];
            while f < num_frames && row[f] >= thresh {
                if row[f] > peak_amp {
                    peak_amp = row[f];
                }
                f += 1;
            }
            let end_f = f;

            let start_sec = (start_f * HOP_SIZE) as f32 / sample_rate;
            let end_sec = (((end_f.saturating_sub(1)) * HOP_SIZE + FFT_SIZE) as f32 / sample_rate)
                .min(total_sec);

            if end_sec - start_sec >= MIN_NOTE_DURATION_SEC {
                // Map peak amplitude to MIDI velocity 1..=127.
                let norm_v = (peak_amp / (peak_input as f64).max(1e-6)).clamp(0.0, 1.0);
                let velocity = ((norm_v.sqrt() * 126.0).round() as u8).saturating_add(1).min(127);
                notes.push(DetectedNote {
                    midi,
                    start_sec,
                    end_sec,
                    velocity,
                });
            }
        }
    }

    notes.sort_by(|a, b| {
        a.start_sec
            .total_cmp(&b.start_sec)
            .then_with(|| a.midi.cmp(&b.midi))
    });
    notes
}

#[inline]
fn median3(a: f64, b: f64, c: f64) -> f64 {
    let lo = a.min(b);
    let hi = a.max(b);
    c.clamp(lo, hi)
}

/// Finds the maximum magnitude in `mag` within ±40% of a semitone (at least ±1 bin) of `freq_hz`.
fn local_peak_mag(mag: &[f64], freq_hz: f64, bin_hz: f64) -> f64 {
    let center = (freq_hz / bin_hz).round() as isize;
    let tol_hz = freq_hz * 0.023; // ~40 cents
    let radius = ((tol_hz / bin_hz).ceil() as isize).max(1);
    let lo = (center - radius).max(1) as usize;
    let hi = (center + radius).min((mag.len() - 1) as isize) as usize;
    if lo > hi {
        return 0.0;
    }
    let mut best = 0.0f64;
    for &m in &mag[lo..=hi] {
        if m > best {
            best = m;
        }
    }
    best
}

/// Subtracts the fundamental and harmonics (`h = 1..=SUBTRACT_HARMONICS`) of `f0` from `res_mag`,
/// attenuating a Hann-window mainlobe neighborhood (`±2` bins) around each harmonic peak.
fn subtract_harmonic_series(res_mag: &mut [f64], f0: f64, bin_hz: f64, sr: f64) {
    // Approximate Hann mainlobe attenuation profile at offsets 0, ±1, ±2 bins.
    const LOBE: [f64; 3] = [1.0, 0.65, 0.25];
    let max_bin = res_mag.len().saturating_sub(1);

    for h in 1..=SUBTRACT_HARMONICS {
        let fh = f0 * (h as f64);
        if fh >= sr * 0.48 {
            break;
        }
        let center = (fh / bin_hz).round() as isize;
        let tol_hz = fh * 0.025;
        let search_r = ((tol_hz / bin_hz).ceil() as isize).max(1);
        let lo = (center - search_r).max(1) as usize;
        let hi = (center + search_r).min(max_bin as isize) as usize;
        if lo > hi {
            continue;
        }

        // Locate exact harmonic peak bin.
        let mut peak_bin = lo;
        let mut peak_val = 0.0f64;
        for (offset, &m) in res_mag[lo..=hi].iter().enumerate() {
            if m > peak_val {
                peak_val = m;
                peak_bin = lo + offset;
            }
        }
        if peak_val <= 1e-9 {
            continue;
        }

        // Subtract Hann mainlobe around `peak_bin`.
        for (d, &gain) in LOBE.iter().enumerate() {
            let sub = peak_val * gain;
            if peak_bin >= d {
                let idx = peak_bin - d;
                res_mag[idx] = (res_mag[idx] - sub).max(0.0);
            }
            if d > 0 && peak_bin + d <= max_bin {
                let idx = peak_bin + d;
                res_mag[idx] = (res_mag[idx] - sub).max(0.0);
            }
        }
    }
}

/// Precomputed radix-2 Cooley-Tukey FFT plan for `FFT_SIZE`.
struct PolyFft {
    bit_rev: Vec<usize>,
    tw_re: Vec<f64>,
    tw_im: Vec<f64>,
}

impl PolyFft {
    fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two());
        let bits = size.trailing_zeros();
        let bit_rev = (0..size)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        let half = size / 2;
        let mut tw_re = Vec::with_capacity(half);
        let mut tw_im = Vec::with_capacity(half);
        for k in 0..half {
            let angle = TAU * (k as f64) / (size as f64);
            let (s, c) = angle.sin_cos();
            tw_re.push(c);
            tw_im.push(-s);
        }
        Self {
            bit_rev,
            tw_re,
            tw_im,
        }
    }

    fn fft(&self, re: &mut [f64], im: &mut [f64]) {
        let n = re.len();
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                re.swap(i, rev);
                im.swap(i, rev);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0;
            while start < n {
                for j in 0..half {
                    let wr = self.tw_re[j * step];
                    let wi = self.tw_im[j * step];
                    let u_r = re[start + j];
                    let u_i = im[start + j];
                    let v_r = re[start + j + half];
                    let v_i = im[start + j + half];
                    let t_r = wr * v_r - wi * v_i;
                    let t_i = wr * v_i + wi * v_r;
                    re[start + j] = u_r + t_r;
                    im[start + j] = u_i + t_i;
                    re[start + j + half] = u_r - t_r;
                    im[start + j + half] = u_i - t_i;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const SR: f32 = 48_000.0;

    /// Synthesizes a harmonic-rich note (5 harmonics decaying as 1/h^1.2) into `buf[start..end]`.
    fn add_harmonic_note(buf: &mut [f32], midi: u8, start: usize, end: usize, amp: f64) {
        let f0 = midi_to_hz(midi);
        let len = end.saturating_sub(start);
        if len == 0 {
            return;
        }
        let capped_end = end.min(buf.len());
        let fade = (SR as usize / 100).min(len / 4).max(1);
        for (offset, slot) in buf[start..capped_end].iter_mut().enumerate() {
            let env = if offset < fade {
                offset as f64 / fade as f64
            } else if offset + fade >= len {
                (len - offset) as f64 / fade as f64
            } else {
                1.0
            };
            let t = offset as f64 / SR as f64;
            let mut s = 0.0f64;
            for h in 1..=5 {
                s += (TAU * f0 * h as f64 * t).sin() / (h as f64).powf(1.2);
            }
            *slot += (amp * env * s) as f32;
        }
    }

    #[test]
    fn c_major_triad_extracts_exact_notes_with_zero_octave_ghosts() {
        let frames = 24_000; // 0.5 s
        let mut buf = vec![0.0f32; frames];
        for &midi in &[60u8, 64, 67] {
            add_harmonic_note(&mut buf, midi, 1_000, frames - 1_000, 0.28);
        }

        let notes = extract_polyphonic_notes(&buf, SR, 36, 96, 0.08);
        let pitch_set: BTreeSet<u8> = notes.iter().map(|n| n.midi).collect();
        let expected: BTreeSet<u8> = [60, 64, 67].into_iter().collect();
        assert_eq!(
            pitch_set, expected,
            "expected exact C-major triad {{60, 64, 67}} with no octave ghosts, got {:?}",
            notes
        );
        assert_eq!(notes.len(), 3, "expected 3 note events, got {:?}", notes);
        for n in &notes {
            assert!(n.end_sec - n.start_sec >= 0.30, "note too short: {:?}", n);
            assert!(n.velocity > 0 && n.velocity <= 127);
        }
    }

    #[test]
    fn two_chord_progression_extracts_separate_timed_events() {
        // 1.1 s clip: C major (60, 64, 67) in [0.05s..0.45s], silence gap, A minor (57, 60, 64) in [0.55s..1.00s].
        let frames = (SR as usize * 11) / 10;
        let mut buf = vec![0.0f32; frames];

        let c_start = (0.05 * SR) as usize;
        let c_end = (0.45 * SR) as usize;
        for &midi in &[60u8, 64, 67] {
            add_harmonic_note(&mut buf, midi, c_start, c_end, 0.25);
        }

        let a_start = (0.55 * SR) as usize;
        let a_end = (1.00 * SR) as usize;
        for &midi in &[57u8, 60, 64] {
            add_harmonic_note(&mut buf, midi, a_start, a_end, 0.25);
        }

        let notes = extract_polyphonic_notes(&buf, SR, 36, 96, 0.08);

        let first_chord: BTreeSet<u8> = notes
            .iter()
            .filter(|n| n.start_sec < 0.25)
            .map(|n| n.midi)
            .collect();
        let second_chord: BTreeSet<u8> = notes
            .iter()
            .filter(|n| n.start_sec >= 0.45)
            .map(|n| n.midi)
            .collect();

        assert_eq!(
            first_chord,
            [60, 64, 67].into_iter().collect(),
            "first chord mismatch: {:?}",
            notes
        );
        assert_eq!(
            second_chord,
            [57, 60, 64].into_iter().collect(),
            "second chord mismatch: {:?}",
            notes
        );
        assert_eq!(notes.len(), 6, "expected 6 separate note events, got {:?}", notes);
    }

    #[test]
    fn silence_and_empty_input_return_empty() {
        assert!(extract_polyphonic_notes(&[], SR, 36, 96, 0.05).is_empty());
        let silence = vec![0.0f32; 24_000];
        assert!(extract_polyphonic_notes(&silence, SR, 36, 96, 0.05).is_empty());
    }
}
