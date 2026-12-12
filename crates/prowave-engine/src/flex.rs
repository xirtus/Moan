//! Flex Time and Flex Pitch, offline: a recording moved in time (its parts sped up or slowed
//! down so that chosen points land where they should) or its notes moved in pitch, written to
//! a new file that the region then plays. Nothing here runs on the audio thread.
//!
//! - Time: a list of [`WarpPoint`]s says where moments of the recording (`src`, seconds into
//!   the file) go (`dst`, seconds into the result). Between points the sound is stretched by
//!   the mode's method: **Slicing** moves each piece as it is (gaps are silent, overlaps
//!   cut), **Speed** plays it faster or slower (the pitch follows, like tape), and the others
//!   keep the pitch with WSOLA (overlap-add of pieces chosen to line up with the sound before
//!   them), with a window that suits the material: short for **Monophonic** and
//!   **Rhythmic**, longer for **Polyphonic**, and long and without the lining up for
//!   **Tempophone**, which then sounds grainy on purpose.
//! - Pitch: [`pitch_track`] finds the pitch (YIN), [`detect_notes`] the notes between onsets,
//!   and [`shift_pitch`] moves stretches of the recording up or down (stretched with WSOLA,
//!   then resampled back to the original length).
use std::io::Write;
use std::path::Path;

/// How a Flex Time edit stretches the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlexMode {
    Slicing,
    #[default]
    Rhythmic,
    Monophonic,
    Polyphonic,
    Speed,
    Tempophone,
}

impl FlexMode {
    pub const ALL: [FlexMode; 6] = [
        FlexMode::Slicing,
        FlexMode::Rhythmic,
        FlexMode::Monophonic,
        FlexMode::Polyphonic,
        FlexMode::Speed,
        FlexMode::Tempophone,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FlexMode::Slicing => "Slicing",
            FlexMode::Rhythmic => "Rhythmic",
            FlexMode::Monophonic => "Monophonic",
            FlexMode::Polyphonic => "Polyphonic",
            FlexMode::Speed => "Speed",
            FlexMode::Tempophone => "Tempophone",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    /// The WSOLA window in seconds and how far a piece may move to line up, as a fraction of
    /// the window.
    fn window(self) -> (f64, f64) {
        match self {
            FlexMode::Monophonic => (0.030, 0.25),
            FlexMode::Rhythmic => (0.040, 0.25),
            FlexMode::Polyphonic => (0.080, 0.25),
            FlexMode::Tempophone => (0.120, 0.0),
            FlexMode::Slicing | FlexMode::Speed => (0.040, 0.25),
        }
    }
}

/// Where a moment of the recording goes: `src` seconds into the file lands at `dst` seconds
/// into the result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpPoint {
    pub src: f64,
    pub dst: f64,
}

/// The longest result made, in seconds (as long as the longest recording read), so a wild edit
/// cannot fill the memory.
pub const MAX_SECONDS: f64 = 600.0;
/// Most markers and pitch moves one edit uses; more are left out.
pub const MAX_POINTS: usize = 4096;

/// The time map: the points in order of `src`, both times rising, starting at (0, 0). After
/// the last point the recording goes on at its own speed.
fn clean_points(points: &[WarpPoint], src_len: f64) -> Vec<WarpPoint> {
    let mut v: Vec<WarpPoint> = points
        .iter()
        .copied()
        .take(MAX_POINTS * 4)
        .filter(|p| p.src.is_finite() && p.dst.is_finite() && p.src > 0.0 && p.src < src_len)
        .map(|p| WarpPoint {
            src: p.src,
            dst: p.dst.clamp(0.0, MAX_SECONDS),
        })
        .collect();
    v.sort_by(|a, b| a.src.total_cmp(&b.src));
    let mut out = vec![WarpPoint { src: 0.0, dst: 0.0 }];
    for p in v {
        if out.len() > MAX_POINTS {
            break;
        }
        let last = out[out.len() - 1];
        // Both must move forward by at least a millisecond, or the point is left out.
        if p.src > last.src + 0.001 && p.dst > last.dst + 0.001 {
            out.push(p);
        }
    }
    out
}

/// Where `src` lands.
fn forward(points: &[WarpPoint], src: f64) -> f64 {
    let i = points.partition_point(|p| p.src <= src).max(1) - 1;
    let a = points[i];
    match points.get(i + 1) {
        Some(b) => a.dst + (src - a.src) * (b.dst - a.dst) / (b.src - a.src),
        None => a.dst + (src - a.src),
    }
}

/// Which moment of the recording is heard at `dst`.
fn backward(points: &[WarpPoint], dst: f64) -> f64 {
    let i = points.partition_point(|p| p.dst <= dst).max(1) - 1;
    let a = points[i];
    match points.get(i + 1) {
        Some(b) => a.src + (dst - a.dst) * (b.src - a.src) / (b.dst - a.dst),
        None => a.src + (dst - a.dst),
    }
}

/// A stereo recording (interleaved) moved in time as `points` say.
pub fn warp(input: &[f32], sample_rate: u32, points: &[WarpPoint], mode: FlexMode) -> Vec<f32> {
    let sr = f64::from(sample_rate.max(1));
    let frames = input.len() / 2;
    let src_len = frames as f64 / sr;
    let map = clean_points(points, src_len);
    let dst_len = forward(&map, src_len).min(MAX_SECONDS);
    let out_frames = (dst_len * sr).round() as usize;
    if frames == 0 || out_frames == 0 {
        return Vec::new();
    }
    match mode {
        FlexMode::Slicing => slices(input, sr, &map, out_frames),
        FlexMode::Speed => varispeed(input, sr, &map, out_frames),
        _ => stretch_pieces(input, sr, &map, out_frames, mode),
    }
}

fn frame_at(input: &[f32], i: usize) -> (f32, f32) {
    match (input.get(2 * i), input.get(2 * i + 1)) {
        (Some(l), Some(r)) => (*l, *r),
        _ => (0.0, 0.0),
    }
}

/// Linear interpolation between frames at a fractional position.
fn frame_lerp(input: &[f32], pos: f64) -> (f32, f32) {
    if pos < 0.0 {
        return (0.0, 0.0);
    }
    let i = pos.floor() as usize;
    let f = (pos - i as f64) as f32;
    let (a, b) = (frame_at(input, i), frame_at(input, i + 1));
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// Each piece between two points moved as it is.
fn slices(input: &[f32], sr: f64, map: &[WarpPoint], out_frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; out_frames * 2];
    let fade = (0.003 * sr) as usize;
    let src_frames = input.len() / 2;
    for (k, a) in map.iter().enumerate() {
        let src_end = map.get(k + 1).map_or(src_frames, |b| (b.src * sr) as usize);
        let dst_end = map
            .get(k + 1)
            .map_or(out_frames, |b| ((b.dst * sr) as usize).min(out_frames));
        let (s0, d0) = ((a.src * sr) as usize, (a.dst * sr) as usize);
        let len = src_end.saturating_sub(s0).min(dst_end.saturating_sub(d0));
        let cut = src_end.saturating_sub(s0) > len;
        for j in 0..len {
            // A short fade in at a slice's start and a fade out where it is cut off.
            let mut g = 1.0f32;
            if k > 0 && j < fade {
                g = j as f32 / fade as f32;
            }
            if cut && len - j <= fade {
                g = g.min((len - j) as f32 / fade as f32);
            }
            let (l, r) = frame_at(input, s0 + j);
            out[2 * (d0 + j)] = l * g;
            out[2 * (d0 + j) + 1] = r * g;
        }
    }
    out
}

/// Faster or slower, with the pitch, like tape.
fn varispeed(input: &[f32], sr: f64, map: &[WarpPoint], out_frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(out_frames * 2);
    for j in 0..out_frames {
        let src = backward(map, j as f64 / sr) * sr;
        let (l, r) = frame_lerp(input, src);
        out.push(l);
        out.push(r);
    }
    out
}

/// Each piece between two points stretched on its own with WSOLA, starting exactly at its
/// point: the points are usually on the hits, and a hit then lands where it was asked to go
/// instead of being lost between two windows.
fn stretch_pieces(
    input: &[f32],
    sr: f64,
    map: &[WarpPoint],
    out_frames: usize,
    mode: FlexMode,
) -> Vec<f32> {
    let src_frames = input.len() / 2;
    let mut out = vec![0.0f32; out_frames * 2];
    for (k, a) in map.iter().enumerate() {
        let (s0, d0) = ((a.src * sr) as usize, (a.dst * sr) as usize);
        let (s1, d1) = match map.get(k + 1) {
            Some(b) => (
                (b.src * sr) as usize,
                ((b.dst * sr) as usize).min(out_frames),
            ),
            None => (src_frames, out_frames),
        };
        if d1 <= d0 || s1 <= s0 || s0 >= src_frames {
            continue;
        }
        let ratio = (s1 - s0) as f64 / (d1 - d0) as f64;
        let piece = wsola(&input[2 * s0..], sr, d1 - d0, mode, |t| t * ratio);
        out[2 * d0..2 * d1].copy_from_slice(&piece[..2 * (d1 - d0)]);
    }
    out
}

/// The pitch kept, the time moved: WSOLA. `src_at(dst seconds)` is the moment of the
/// recording wanted at each moment of the result.
fn wsola(
    input: &[f32],
    sr: f64,
    out_frames: usize,
    mode: FlexMode,
    src_at: impl Fn(f64) -> f64,
) -> Vec<f32> {
    let (window_s, search) = mode.window();
    let w = ((window_s * sr) as usize).max(16) & !1;
    let hop = w / 2;
    let delta = (w as f64 * search) as isize;
    let src_frames = input.len() / 2;
    // Hann window: two of them half a window apart add up to one.
    let hann: Vec<f32> = (0..w)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / w as f32).cos())
        .collect();
    // A mono copy, every other sample, for lining the pieces up quickly.
    let mono = |i: isize| -> f32 {
        if i < 0 {
            return 0.0;
        }
        let (l, r) = frame_at(input, i as usize);
        l + r
    };
    let mut out = vec![0.0f32; (out_frames + w) * 2];
    let mut norm = vec![0.0f32; out_frames + w];
    // Where the previous piece came from; its natural continuation is a hop later.
    let mut prev: Option<isize> = None;
    let mut o = 0usize;
    while o < out_frames {
        let centre = o as f64 + hop as f64;
        // The first piece starts exactly at the start (often a hit); the others are placed by
        // their middles.
        let want = if o == 0 {
            (src_at(0.0) * sr) as isize
        } else {
            (src_at(centre / sr) * sr) as isize - hop as isize
        };
        let pos = match prev {
            Some(p) if delta > 0 => {
                // The piece near `want` that best continues the sound so far.
                let natural = p + hop as isize;
                let mut best = (f32::NEG_INFINITY, want);
                let mut k = -delta;
                while k <= delta {
                    let cand = want + k;
                    let mut c = 0.0f32;
                    let mut i = 0;
                    while i < hop {
                        c += mono(cand + i as isize) * mono(natural + i as isize);
                        i += 4;
                    }
                    if c > best.0 {
                        best = (c, cand);
                    }
                    k += 2;
                }
                best.1
            }
            _ => want,
        };
        for i in 0..w {
            let s = pos + i as isize;
            if s < 0 || s as usize >= src_frames {
                continue;
            }
            let (l, r) = frame_at(input, s as usize);
            let g = hann[i];
            out[2 * (o + i)] += l * g;
            out[2 * (o + i) + 1] += r * g;
            norm[o + i] += g;
        }
        prev = Some(pos);
        o += hop;
    }
    // Where the windows do not add up to one (the very start), even it out.
    for (i, n) in norm.iter().enumerate().take(out_frames) {
        if *n > 1e-3 && (*n - 1.0).abs() > 1e-3 {
            out[2 * i] /= n;
            out[2 * i + 1] /= n;
        }
    }
    out.truncate(out_frames * 2);
    out
}

/// A stretch of the recording (seconds) moved by some semitones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchShift {
    pub start: f64,
    pub end: f64,
    pub semitones: f32,
}

/// The recording with each stretch in `shifts` moved in pitch, the same length as before. The
/// stretches fade in and out over 5 ms against the rest.
pub fn shift_pitch(
    input: &[f32],
    sample_rate: u32,
    shifts: &[PitchShift],
    mode: FlexMode,
) -> Vec<f32> {
    let sr = f64::from(sample_rate.max(1));
    let frames = input.len() / 2;
    let mut out = input.to_vec();
    let fade = (0.005 * sr) as usize;
    for s in shifts.iter().take(MAX_POINTS) {
        if !(s.semitones.is_finite() && s.semitones.abs() > 0.001 && s.end > s.start) {
            continue;
        }
        let semis = s.semitones.clamp(-24.0, 24.0);
        let a = ((s.start.max(0.0) * sr) as usize).min(frames);
        let b = ((s.end * sr) as usize).min(frames);
        if b <= a + 16 {
            continue;
        }
        // A little either side, so the fades have sound to work with.
        let (pa, pb) = (a.saturating_sub(fade), (b + fade).min(frames));
        let piece = &input[2 * pa..2 * pb];
        let factor = 2f64.powf(f64::from(semis) / 12.0);
        // Stretch by the factor keeping the pitch, then play it back by the factor faster:
        // the original length at the new pitch.
        let n = pb - pa;
        let stretched_frames = (n as f64 * factor).round() as usize;
        let stretched = wsola(piece, sr, stretched_frames, mode, |t| t / factor);
        for j in 0..n {
            let (l, r) = frame_lerp(&stretched, j as f64 * factor);
            let at = pa + j;
            // 0 outside the stretch, 1 inside, fading over `fade` at each end.
            let g = if at < a {
                1.0 - (a - at) as f32 / fade.max(1) as f32
            } else if at >= b {
                1.0 - (at - b + 1) as f32 / fade.max(1) as f32
            } else {
                1.0
            }
            .clamp(0.0, 1.0);
            out[2 * at] = out[2 * at] * (1.0 - g) + l * g;
            out[2 * at + 1] = out[2 * at + 1] * (1.0 - g) + r * g;
        }
    }
    out
}

// ------------------------------------------------------------------ pitch detection

/// Pitch frames per second of [`pitch_track`].
pub const PITCH_RATE: f64 = 100.0;
/// The lowest and highest pitch looked for, in Hz.
const MIN_HZ: f64 = 55.0;
const MAX_HZ: f64 = 1400.0;

/// The pitch every 10 ms of a mono recording, in Hz, or `None` where there is no clear pitch
/// (silence, noise, drums). YIN on a copy at about 11 kHz.
pub fn pitch_track(mono: &[f32], sample_rate: u32) -> Vec<Option<f32>> {
    let sr = f64::from(sample_rate.max(1));
    // Average groups of samples down to about 11 kHz (also a gentle low-pass).
    let step = ((sr / 11_025.0).round() as usize).max(1);
    let rate = sr / step as f64;
    let low: Vec<f32> = mono
        .chunks(step)
        .map(|c| {
            c.iter()
                .map(|x| if x.is_finite() { *x } else { 0.0 })
                .sum::<f32>()
                / c.len() as f32
        })
        .collect();
    let max_tau = (rate / MIN_HZ).ceil() as usize;
    let min_tau = ((rate / MAX_HZ).floor() as usize).max(2);
    let w = max_tau + 16;
    let hop = (rate / PITCH_RATE).round().max(1.0) as usize;
    let mut out = Vec::new();
    let mut start = 0;
    let mut d = vec![0.0f32; max_tau + 2];
    while start + w + max_tau + 1 < low.len() {
        let frame = &low[start..start + w + max_tau + 1];
        let energy: f32 = frame[..w].iter().map(|x| x * x).sum::<f32>() / w as f32;
        if energy < 1e-6 {
            out.push(None);
            start += hop;
            continue;
        }
        // Difference function, then its cumulative mean normalised form.
        let mut running = 0.0f32;
        d[0] = 1.0;
        for tau in 1..=max_tau {
            let mut s = 0.0f32;
            for i in 0..w {
                let e = frame[i] - frame[i + tau];
                s += e * e;
            }
            running += s;
            d[tau] = if running > 0.0 {
                s * tau as f32 / running
            } else {
                1.0
            };
        }
        // The first dip under the threshold, followed to its bottom.
        let mut found = None;
        let mut tau = min_tau;
        while tau < max_tau {
            if d[tau] < 0.15 {
                while tau + 1 < max_tau && d[tau + 1] < d[tau] {
                    tau += 1;
                }
                found = Some(tau);
                break;
            }
            tau += 1;
        }
        out.push(found.map(|t| {
            // A parabola through the dip gives a fraction of a sample.
            let (a, b, c) = (d[t - 1], d[t], d[t + 1]);
            let den = a - 2.0 * b + c;
            let shift = if den.abs() > 1e-9 {
                0.5 * (a - c) / den
            } else {
                0.0
            };
            (rate / (t as f64 + f64::from(shift.clamp(-0.5, 0.5)))) as f32
        }));
        start += hop;
    }
    out
}

/// The MIDI note number (with a fraction) of a frequency.
pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// A note found in a recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetectedNote {
    /// Seconds from the start of the file.
    pub start: f64,
    pub end: f64,
    /// The MIDI note number it is sung or played at, with the fraction (a pitch that is off).
    pub pitch: f32,
    /// How loud it is, 0 to 1 (its peak).
    pub level: f32,
}

/// The notes of a mono recording: the stretches between `onsets` (and where the pitch breaks)
/// that have a steady enough pitch, at the median of their pitch.
pub fn detect_notes(mono: &[f32], sample_rate: u32, onsets: &[f64]) -> Vec<DetectedNote> {
    let sr = f64::from(sample_rate.max(1));
    let track = pitch_track(mono, sample_rate);
    let len = mono.len() as f64 / sr;
    let mut cuts: Vec<f64> = onsets
        .iter()
        .copied()
        .filter(|t| *t > 0.0 && *t < len)
        .collect();
    cuts.insert(0, 0.0);
    cuts.push(len);
    cuts.dedup();
    let mut notes = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (fa, fb) = (
            (a * PITCH_RATE) as usize,
            ((b * PITCH_RATE) as usize).min(track.len()),
        );
        // Runs of frames with a pitch inside this stretch, each its own note when the pitch
        // jumps by more than a semitone.
        let mut run: Vec<(usize, f32)> = Vec::new();
        let flush = |run: &mut Vec<(usize, f32)>, notes: &mut Vec<DetectedNote>| {
            if run.len() >= 5 {
                let mut p: Vec<f32> = run.iter().map(|r| r.1).collect();
                p.sort_by(f32::total_cmp);
                let pitch = p[p.len() / 2];
                let start = run[0].0 as f64 / PITCH_RATE;
                let end = (run[run.len() - 1].0 + 1) as f64 / PITCH_RATE;
                let (sa, sb) = ((start * sr) as usize, ((end * sr) as usize).min(mono.len()));
                let level = mono[sa.min(sb)..sb].iter().fold(0.0f32, |m, x| {
                    if x.is_finite() {
                        m.max(x.abs())
                    } else {
                        m
                    }
                });
                notes.push(DetectedNote {
                    start,
                    end,
                    pitch,
                    level: level.min(1.0),
                });
            }
            run.clear();
        };
        for (f, frame) in track.iter().enumerate().take(fb).skip(fa) {
            match *frame {
                Some(hz) => {
                    let m = hz_to_midi(hz);
                    if run.last().is_some_and(|r| (r.1 - m).abs() > 1.0) {
                        flush(&mut run, &mut notes);
                    }
                    run.push((f, m));
                }
                None => flush(&mut run, &mut notes),
            }
        }
        flush(&mut run, &mut notes);
    }
    notes
}

// ------------------------------------------------------------------ Melodyne-class vocal tuning

/// In-place radix-2 Cooley-Tukey FFT (`inverse = false`) or IFFT (`inverse = true`).
#[allow(dead_code)]
fn fft_in_place(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0f32 } else { -1.0f32 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = sign * std::f32::consts::TAU / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        let inv_n = 1.0 / n as f32;
        for i in 0..n {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }
}

/// Detects unvoiced consonants (`s/t/k/f/sh/ch`) and breath frames using zero-crossing rate
/// (ZCR) and high-frequency energy ratio (`> 4 kHz` vs total AC spectral energy).
///
/// Unvoiced frames should bypass pitch shifting so sibilance and breath transients stay crisp.
#[allow(dead_code)]
pub fn is_unvoiced_frame(frame: &[f32], sample_rate: f32) -> bool {
    let n = frame.len();
    if n < 4 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return false;
    }
    let mut energy = 0.0f32;
    let mut crossings = 0usize;
    let mut prev = if frame[0].is_finite() { frame[0] } else { 0.0 };
    energy += prev * prev;
    for &raw in &frame[1..] {
        let cur = if raw.is_finite() { raw } else { 0.0 };
        energy += cur * cur;
        if (prev >= 0.0) != (cur >= 0.0) {
            crossings += 1;
        }
        prev = cur;
    }
    let mean_energy = energy / n as f32;
    if mean_energy < 1e-10 {
        return false;
    }

    let zcr_hz = (crossings as f32 / (n - 1) as f32) * (sample_rate * 0.5);

    // Hann-windowed FFT to measure > 4 kHz energy vs total AC energy.
    let n_fft = n.next_power_of_two().clamp(64, 4096);
    let take = n.min(n_fft);
    let mut re = vec![0.0f32; n_fft];
    let mut im = vec![0.0f32; n_fft];
    let denom = (take.saturating_sub(1)).max(1) as f32;
    for i in 0..take {
        let s = if frame[i].is_finite() { frame[i] } else { 0.0 };
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / denom).cos();
        re[i] = s * w;
    }
    fft_in_place(&mut re, &mut im, false);

    let nyquist_bin = n_fft / 2;
    let bin_hz = sample_rate / n_fft as f32;
    let cutoff_bin = ((4000.0 / bin_hz).ceil() as usize).clamp(1, nyquist_bin + 1);
    let mut total_spec = 0.0f32;
    let mut hf_spec = 0.0f32;
    for k in 1..=nyquist_bin {
        let p = re[k] * re[k] + im[k] * im[k];
        total_spec += p;
        if k >= cutoff_bin {
            hf_spec += p;
        }
    }
    let hf_ratio = if total_spec > 1e-12 {
        hf_spec / total_spec
    } else {
        0.0
    };

    (hf_ratio > 0.45 && zcr_hz > 2500.0)
        || hf_ratio > 0.65
        || (zcr_hz > 4500.0 && hf_ratio > 0.25)
}

/// Decomposed vocal pitch contour in cents: mean pitch center, slow drift (`< 2.5 Hz`),
/// and natural vibrato (`4.0–8.0 Hz`).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub struct PitchContourParts {
    pub center_cents: f32,
    pub drift_cents: Vec<f32>,
    pub vibrato_cents: Vec<f32>,
}

/// Zero-phase forward-backward 2nd-order Butterworth low-pass filter with odd-symmetric
/// boundary reflection so linear pitch drifts have minimal edge distortion.
#[allow(dead_code)]
fn zero_phase_lowpass(signal: &[f32], fs: f32, fc: f32) -> Vec<f32> {
    let n = signal.len();
    if n <= 2 || !fs.is_finite() || fs <= 0.0 || !fc.is_finite() || fc <= 0.0 {
        return signal.to_vec();
    }
    let fs64 = f64::from(fs);
    let fc64 = f64::from(fc).clamp(0.01, 0.45 * fs64);
    let w0 = std::f64::consts::TAU * fc64 / fs64;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 * std::f64::consts::FRAC_1_SQRT_2;
    let a0 = 1.0 + alpha;
    let b0 = ((1.0 - cos_w0) * 0.5) / a0;
    let b1 = (1.0 - cos_w0) / a0;
    let b2 = b0;
    let a1 = (-2.0 * cos_w0) / a0;
    let a2 = (1.0 - alpha) / a0;

    let pad = ((fs64 / fc64).round() as usize * 2)
        .min(n - 1)
        .min(256);
    let mut buf = Vec::with_capacity(n + 2 * pad);
    let first = f64::from(signal[0]);
    for k in (1..=pad).rev() {
        buf.push(2.0 * first - f64::from(signal[k]));
    }
    for &x in signal {
        buf.push(f64::from(x));
    }
    let last = f64::from(signal[n - 1]);
    for k in 1..=pad {
        buf.push(2.0 * last - f64::from(signal[n - 1 - k]));
    }

    let filter_pass = |data: &mut [f64]| {
        let init = data[0];
        let (mut x1, mut x2) = (init, init);
        let (mut y1, mut y2) = (init, init);
        for v in data.iter_mut() {
            let x0 = *v;
            let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            *v = y0;
        }
    };

    filter_pass(&mut buf);
    buf.reverse();
    filter_pass(&mut buf);
    buf.reverse();

    buf[pad..pad + n].iter().map(|&v| v as f32).collect()
}

/// Separates a note's pitch contour (in cents) into its mean `center_cents`, slow `< 2.5 Hz`
/// `drift_cents`, and `4.0–8.0 Hz` `vibrato_cents`.
#[allow(dead_code)]
pub fn decompose_pitch_contour(cents: &[f32], frame_hz: f32) -> PitchContourParts {
    let n = cents.len();
    if n == 0 {
        return PitchContourParts {
            center_cents: 0.0,
            drift_cents: Vec::new(),
            vibrato_cents: Vec::new(),
        };
    }
    let clean: Vec<f32> = cents
        .iter()
        .map(|&x| if x.is_finite() { x } else { 0.0 })
        .collect();
    let center_cents = clean.iter().sum::<f32>() / n as f32;
    let centered: Vec<f32> = clean.iter().map(|&x| x - center_cents).collect();

    if !frame_hz.is_finite() || frame_hz <= 0.0 || n <= 2 {
        return PitchContourParts {
            center_cents,
            drift_cents: vec![0.0; n],
            vibrato_cents: vec![0.0; n],
        };
    }

    // Slow drift (< 2.5 Hz, 4th-order zero-phase Butterworth at 2.2 Hz).
    let drift_cents = zero_phase_lowpass(&centered, frame_hz, 2.2);

    // Band-limited vibrato (4.0–8.0 Hz passband: drift removed, then low-passed at 11.0 Hz).
    let after_drift: Vec<f32> = centered
        .iter()
        .zip(&drift_cents)
        .map(|(c, d)| c - d)
        .collect();
    let vibrato_cents = zero_phase_lowpass(&after_drift, frame_hz, 11.0);

    PitchContourParts {
        center_cents,
        drift_cents,
        vibrato_cents,
    }
}

/// Sculpts a pitch contour independently by pitch center correction (`0.0` = original center,
/// `1.0` = centered at `0` cents), drift scale (`0.0` = flat drift, `1.0` = original drift),
/// and vibrato scale (`1.0` = natural vibrato 100% intact, `0.0` = flattened vibrato).
#[allow(dead_code)]
pub fn sculpt_pitch_contour(
    cents: &[f32],
    frame_hz: f32,
    center_correction: f32,
    drift_scale: f32,
    vibrato_scale: f32,
) -> Vec<f32> {
    if cents.is_empty() {
        return Vec::new();
    }
    let parts = decompose_pitch_contour(cents, frame_hz);
    let cc = if center_correction.is_finite() {
        center_correction
    } else {
        0.0
    };
    let ds = if drift_scale.is_finite() {
        drift_scale
    } else {
        1.0
    };
    let vs = if vibrato_scale.is_finite() {
        vibrato_scale
    } else {
        1.0
    };
    let new_center = parts.center_cents * (1.0 - cc);
    cents
        .iter()
        .enumerate()
        .map(|(i, &raw)| {
            let x = if raw.is_finite() { raw } else { 0.0 };
            let residual = (x - parts.center_cents) - parts.drift_cents[i] - parts.vibrato_cents[i];
            new_center
                + parts.drift_cents[i] * ds
                + (parts.vibrato_cents[i] + residual) * vs
        })
        .collect()
}

/// Computes the smooth log-magnitude spectral envelope of a Hann-windowed FFT spectrum
/// via real-cepstrum liftering.
#[allow(dead_code)]
fn cepstral_log_envelope(re: &[f32], im: &[f32], sample_rate: f32) -> Vec<f32> {
    let n_fft = re.len();
    let nyquist = n_fft / 2;
    let mut cep_re = vec![0.0f32; n_fft];
    let mut cep_im = vec![0.0f32; n_fft];
    for k in 0..=nyquist {
        let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
        let lm = (mag + 1e-6).ln();
        cep_re[k] = lm;
        if k > 0 && k < nyquist {
            cep_re[n_fft - k] = lm;
        }
    }
    fft_in_place(&mut cep_re, &mut cep_im, true);

    // Lifter low quefrencies (vocal-tract formants) with a smooth raised-cosine roll-off.
    let q_max = ((sample_rate / 700.0).round() as usize).clamp(8, (nyquist / 4).max(8));
    let mut liftered_re = vec![0.0f32; n_fft];
    let mut liftered_im = vec![0.0f32; n_fft];
    liftered_re[0] = cep_re[0];
    for q in 1..q_max {
        let w = 0.5 + 0.5 * (std::f32::consts::PI * q as f32 / q_max as f32).cos();
        liftered_re[q] = cep_re[q] * w;
        liftered_re[n_fft - q] = cep_re[n_fft - q] * w;
    }
    fft_in_place(&mut liftered_re, &mut liftered_im, false);
    liftered_re[..=nyquist].to_vec()
}

/// Formant-preserving mono pitch shifter with unvoiced sibilance/breath bypass.
///
/// Unvoiced frames detected by [`is_unvoiced_frame`] pass through untouched so sibilants and
/// breaths keep their natural energy without metallic distortion, while voiced frames are
/// pitch-shifted by `semitones` and compensated with a cepstral spectral-envelope formant lock
/// (shifted independently by `formant_shift_semitones`).
#[allow(dead_code)]
pub fn pitch_shift_formant_locked(
    input: &[f32],
    sample_rate: f32,
    semitones: f32,
    formant_shift_semitones: f32,
) -> Vec<f32> {
    let len = input.len();
    if len == 0 {
        return Vec::new();
    }
    let clean: Vec<f32> = input
        .iter()
        .map(|&x| if x.is_finite() { x } else { 0.0 })
        .collect();
    if !sample_rate.is_finite() || sample_rate <= 0.0 || !semitones.is_finite() {
        return clean;
    }
    let semis = semitones.clamp(-24.0, 24.0);
    let formant_semis = if formant_shift_semitones.is_finite() {
        formant_shift_semitones.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    if semis.abs() < 1e-4 && formant_semis.abs() < 1e-4 {
        return clean;
    }

    // 1. Pitch-shift mono audio via WSOLA + resampling.
    let shifted: Vec<f32> = if semis.abs() >= 1e-4 {
        let mut stereo = Vec::with_capacity(len * 2);
        for &s in &clean {
            stereo.push(s);
            stereo.push(s);
        }
        let sr = f64::from(sample_rate);
        let factor = 2f64.powf(f64::from(semis) / 12.0);
        let stretched_frames = ((len as f64 * factor).round() as usize).max(1);
        let stretched = wsola(&stereo, sr, stretched_frames, FlexMode::Monophonic, |t| {
            t / factor
        });
        (0..len)
            .map(|j| frame_lerp(&stretched, j as f64 * factor).0)
            .collect()
    } else {
        clean.clone()
    };

    // 2. STFT overlap-add with unvoiced bypass & cepstral formant envelope locking.
    let n_fft = 1024usize;
    let hop = n_fft / 4;
    let pad = n_fft / 2;
    let nyquist = n_fft / 2;
    let formant_ratio = 2f32.powf(formant_semis / 12.0);

    let hann: Vec<f32> = (0..n_fft)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n_fft as f32).cos())
        .collect();

    let padded_len = len + 2 * pad;
    let mut pad_src = vec![0.0f32; padded_len];
    let mut pad_sh = vec![0.0f32; padded_len];
    pad_src[pad..pad + len].copy_from_slice(&clean);
    pad_sh[pad..pad + len].copy_from_slice(&shifted);

    let mut out = vec![0.0f32; padded_len + n_fft];
    let mut norm = vec![0.0f32; padded_len + n_fft];

    let mut src_re = vec![0.0f32; n_fft];
    let mut src_im = vec![0.0f32; n_fft];
    let mut sh_re = vec![0.0f32; n_fft];
    let mut sh_im = vec![0.0f32; n_fft];

    let mut pos = 0usize;
    while pos + n_fft <= padded_len + hop {
        let end = (pos + n_fft).min(padded_len);
        let avail = end.saturating_sub(pos);
        if avail == 0 {
            break;
        }
        let src_slice = &pad_src[pos..end];
        let sh_slice = &pad_sh[pos..end];

        if is_unvoiced_frame(src_slice, sample_rate) {
            // Bypass pitch shift on unvoiced sibilants/breaths with exact COLA windowing.
            for i in 0..avail {
                let w2 = hann[i] * hann[i];
                out[pos + i] += src_slice[i] * w2;
                norm[pos + i] += w2;
            }
        } else {
            src_re.fill(0.0);
            src_im.fill(0.0);
            sh_re.fill(0.0);
            sh_im.fill(0.0);
            for i in 0..avail {
                let w = hann[i];
                src_re[i] = src_slice[i] * w;
                sh_re[i] = sh_slice[i] * w;
            }
            fft_in_place(&mut src_re, &mut src_im, false);
            fft_in_place(&mut sh_re, &mut sh_im, false);

            let env_src = cepstral_log_envelope(&src_re, &src_im, sample_rate);
            let env_sh = cepstral_log_envelope(&sh_re, &sh_im, sample_rate);

            for k in 0..=nyquist {
                let src_bin = (k as f32 / formant_ratio).clamp(0.0, nyquist as f32);
                let b0 = (src_bin.floor() as usize).min(nyquist);
                let b1 = (b0 + 1).min(nyquist);
                let frac = src_bin - b0 as f32;
                let target_env = env_src[b0] + (env_src[b1] - env_src[b0]) * frac;
                let gain = (target_env - env_sh[k]).clamp(-1.8, 1.8).exp();
                sh_re[k] *= gain;
                sh_im[k] *= gain;
                if k > 0 && k < nyquist {
                    sh_re[n_fft - k] *= gain;
                    sh_im[n_fft - k] *= gain;
                }
            }

            fft_in_place(&mut sh_re, &mut sh_im, true);

            for i in 0..avail {
                let w = hann[i];
                out[pos + i] += sh_re[i] * w;
                norm[pos + i] += w * w;
            }
        }
        pos += hop;
    }

    let mut result = Vec::with_capacity(len);
    for i in 0..len {
        let n_val = norm[pad + i];
        let v = if n_val > 1e-6 {
            out[pad + i] / n_val
        } else {
            clean[i]
        };
        result.push(if v.is_finite() { v.clamp(-2.0, 2.0) } else { 0.0 });
    }
    result
}

// ------------------------------------------------------------------ writing

/// Writes interleaved stereo as a 32-bit float WAV.
pub fn write_wav(path: &Path, stereo: &[f32], sample_rate: u32) -> std::io::Result<()> {
    let frames = stereo.len() / 2;
    let data_len =
        u32::try_from(frames * 8).map_err(|_| std::io::Error::other("too long for a WAV file"))?;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 8).to_le_bytes());
    b.extend_from_slice(&8u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in &stereo[..frames * 2] {
        let v = if s.is_finite() { *s } else { 0.0 };
        b.extend_from_slice(&v.to_le_bytes());
    }
    // Written next to its final name first, so a reader never sees half a file.
    let tmp = path.with_extension("wav.part");
    std::fs::File::create(&tmp)?.write_all(&b)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const SR: u32 = 44_100;

    fn sine(hz: f64, seconds: f64) -> Vec<f32> {
        let n = (seconds * f64::from(SR)) as usize;
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (std::f64::consts::TAU * hz * i as f64 / f64::from(SR)).sin() as f32 * 0.5;
            v.push(s);
            v.push(s);
        }
        v
    }

    fn mono(stereo: &[f32]) -> Vec<f32> {
        stereo.chunks(2).map(|c| (c[0] + c[1]) * 0.5).collect()
    }

    /// The pitch in the middle of a stereo signal.
    fn pitch_of(stereo: &[f32]) -> f32 {
        let t = pitch_track(&mono(stereo), SR);
        let mut v: Vec<f32> = t.iter().flatten().copied().collect();
        assert!(!v.is_empty(), "no pitch found");
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    /// A click (a 2 ms burst) at each of `times`, in a silent stereo signal.
    fn clicks_at(times: &[f64], seconds: f64) -> Vec<f32> {
        let n = (seconds * f64::from(SR)) as usize;
        let mut v = vec![0.0f32; n * 2];
        for t in times {
            let a = (t * f64::from(SR)) as usize;
            for k in 0..88 {
                if a + k < n {
                    v[2 * (a + k)] = 0.8;
                    v[2 * (a + k) + 1] = 0.8;
                }
            }
        }
        v
    }

    /// Where the clicks of a signal are (the start of each run of loud samples).
    fn click_times(stereo: &[f32]) -> Vec<f64> {
        let m = mono(stereo);
        let mut out = Vec::new();
        let mut quiet_for = usize::MAX;
        for (i, x) in m.iter().enumerate() {
            if x.abs() > 0.3 {
                if quiet_for > 400 {
                    out.push(i as f64 / f64::from(SR));
                }
                quiet_for = 0;
            } else {
                quiet_for = quiet_for.saturating_add(1);
            }
        }
        out
    }

    #[test]
    fn the_time_map_goes_both_ways_and_ignores_nonsense() {
        let map = clean_points(
            &[
                WarpPoint { src: 2.0, dst: 3.0 },
                WarpPoint { src: 1.0, dst: 1.0 },
                WarpPoint { src: 1.5, dst: 0.5 }, // goes back in time: left out
                WarpPoint {
                    src: f64::NAN,
                    dst: 1.0,
                },
                WarpPoint { src: 9.0, dst: 9.0 }, // past the end
            ],
            5.0,
        );
        assert_eq!(map.len(), 3);
        assert_eq!(forward(&map, 1.5), 2.0);
        assert_eq!(backward(&map, 2.0), 1.5);
        // After the last point, one second is one second.
        assert_eq!(forward(&map, 4.0), 5.0);
        for t in [0.0, 0.3, 1.0, 1.7, 2.0, 3.3] {
            assert!((backward(&map, forward(&map, t)) - t).abs() < 1e-9);
        }
    }

    #[test]
    fn slicing_moves_each_hit_to_its_place() {
        let input = clicks_at(&[0.5, 1.0, 1.6], 2.5);
        // The second hit is late: pull it to 0.9; the third goes to 1.5.
        let points = [
            WarpPoint { src: 1.0, dst: 0.9 },
            WarpPoint { src: 1.6, dst: 1.5 },
        ];
        let out = warp(&input, SR, &points, FlexMode::Slicing);
        let found = click_times(&out);
        let want = [0.5, 0.9, 1.5];
        assert_eq!(found.len(), 3, "{found:?}");
        for (f, w) in found.iter().zip(want) {
            assert!((f - w).abs() < 0.003, "{found:?}");
        }
        assert!((out.len() as f64 / 2.0 / f64::from(SR) - 2.4).abs() < 0.01);
    }

    #[test]
    fn stretching_keeps_the_pitch_and_speed_does_not() {
        let input = sine(440.0, 2.0);
        // Half as fast: two seconds become four.
        let points = [WarpPoint { src: 1.9, dst: 3.8 }];
        for mode in [
            FlexMode::Rhythmic,
            FlexMode::Monophonic,
            FlexMode::Polyphonic,
        ] {
            let out = warp(&input, SR, &points, mode);
            assert!((out.len() as f64 / 2.0 / f64::from(SR) - 3.9).abs() < 0.01);
            let p = pitch_of(&out);
            assert!((p - 440.0).abs() < 5.0, "{mode:?}: {p}");
            // No loud jumps where the pieces join.
            let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak < 0.75, "{mode:?}: {peak}");
        }
        let out = warp(&input, SR, &points, FlexMode::Speed);
        let p = pitch_of(&out[..(1.5 * f64::from(SR)) as usize * 2]);
        assert!((p - 220.0).abs() < 4.0, "speed: {p}");
        // Tempophone stretches too, grainy but at the pitch.
        let out = warp(&input, SR, &points, FlexMode::Tempophone);
        assert!((pitch_of(&out) - 440.0).abs() < 10.0);
    }

    #[test]
    fn faster_works_too_and_hits_land_where_asked() {
        let input = clicks_at(&[0.25, 0.75, 1.25, 1.75], 2.0);
        // Everything twice as fast, with a point on every hit (as Flex markers are).
        let points: Vec<WarpPoint> = [0.25, 0.75, 1.25, 1.75]
            .into_iter()
            .map(|t| WarpPoint {
                src: t,
                dst: t / 2.0,
            })
            .collect();
        let out = warp(&input, SR, &points, FlexMode::Rhythmic);
        let found = click_times(&out);
        assert_eq!(found.len(), 4, "{found:?}");
        for (f, w) in found.iter().zip([0.125, 0.375, 0.625, 0.875]) {
            assert!((f - w).abs() < 0.025, "{found:?}");
        }
    }

    #[test]
    fn pitch_is_found_and_moved() {
        for hz in [82.4, 110.0, 220.0, 440.0, 987.8] {
            let p = pitch_of(&sine(hz, 0.5));
            assert!((p - hz as f32).abs() / (hz as f32) < 0.01, "{hz}: {p}");
        }
        assert!(pitch_track(&vec![0.0; 44_100], SR)
            .iter()
            .all(Option::is_none));
        let input = sine(440.0, 1.0);
        for semis in [-12.0f32, -2.0, 3.0, 7.0] {
            let out = shift_pitch(
                &input,
                SR,
                &[PitchShift {
                    start: 0.0,
                    end: 1.0,
                    semitones: semis,
                }],
                FlexMode::Monophonic,
            );
            assert_eq!(out.len(), input.len(), "same length");
            let want = 440.0 * 2f32.powf(semis / 12.0);
            let p = pitch_of(&out[4410..out.len() - 4410]);
            assert!((p - want).abs() / want < 0.015, "{semis}: {p} vs {want}");
        }
        // Only the stretch asked for moves.
        let out = shift_pitch(
            &sine(440.0, 2.0),
            SR,
            &[PitchShift {
                start: 1.0,
                end: 2.0,
                semitones: 12.0,
            }],
            FlexMode::Monophonic,
        );
        let half = out.len() / 2;
        assert!((pitch_of(&out[..half - 4410]) - 440.0).abs() < 5.0);
        assert!((pitch_of(&out[half + 4410..]) - 880.0).abs() < 12.0);
    }

    #[test]
    fn notes_are_found_with_their_pitch() {
        // A4 for half a second, then E5, with an onset between.
        let mut s = sine(440.0, 0.5);
        s.extend(sine(659.25, 0.5));
        let notes = detect_notes(&mono(&s), SR, &[0.5]);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!((notes[0].pitch - 69.0).abs() < 0.2, "{notes:?}");
        assert!((notes[1].pitch - 76.0).abs() < 0.2, "{notes:?}");
        assert!(notes[0].start < 0.1 && (notes[1].start - 0.5).abs() < 0.05);
        assert!(notes.iter().all(|n| n.level > 0.3 && n.end > n.start));
        // A slightly flat note reads as flat.
        let flat = detect_notes(&mono(&sine(440.0 * 2f64.powf(-0.3 / 12.0), 0.6)), SR, &[]);
        assert!((flat[0].pitch - 68.7).abs() < 0.1, "{flat:?}");
        // Silence has no notes.
        assert!(detect_notes(&vec![0.0; 44_100], SR, &[0.3]).is_empty());
    }

    #[test]
    fn odd_input_does_not_break_anything() {
        assert!(warp(&[], SR, &[], FlexMode::Rhythmic).is_empty());
        let mut s = sine(440.0, 0.3);
        s[100] = f32::NAN;
        for mode in FlexMode::ALL {
            let _ = warp(
                &s,
                SR,
                &[WarpPoint {
                    src: 0.1,
                    dst: 10.0,
                }],
                mode,
            );
            let _ = warp(
                &s,
                0,
                &[WarpPoint {
                    src: 0.1,
                    dst: 0.0001,
                }],
                mode,
            );
            let _ = shift_pitch(
                &s,
                SR,
                &[PitchShift {
                    start: -1.0,
                    end: 9.0,
                    semitones: 99.0,
                }],
                mode,
            );
        }
        // A wild point cannot make an endless file.
        let out = warp(
            &s,
            SR,
            &[WarpPoint {
                src: 0.2,
                dst: 1.0e12,
            }],
            FlexMode::Slicing,
        );
        assert!(out.len() as f64 / 2.0 / f64::from(SR) <= MAX_SECONDS + 1.0);
        assert!(pitch_track(&[0.5; 10], SR).is_empty());
        for m in FlexMode::ALL {
            assert_eq!(FlexMode::from_name(m.name()), Some(m));
        }
    }

    #[test]
    fn huge_edits_are_cut_to_a_size_that_finishes() {
        let input = sine(220.0, 3.0);
        let began = std::time::Instant::now();
        let points: Vec<WarpPoint> = (1..200_000)
            .map(|k| WarpPoint {
                src: k as f64 * 1.0e-5,
                dst: k as f64 * 1.1e-5,
            })
            .collect();
        for mode in [FlexMode::Slicing, FlexMode::Rhythmic] {
            let _ = warp(&input, SR, &points, mode);
        }
        let shifts: Vec<PitchShift> = (0..200_000)
            .map(|k| PitchShift {
                start: k as f64 * 1.0e-5,
                end: k as f64 * 1.0e-5 + 0.05,
                semitones: 1.0,
            })
            .collect();
        let _ = shift_pitch(&input, SR, &shifts, FlexMode::Monophonic);
        assert!(began.elapsed().as_secs() < 60, "{:?}", began.elapsed());
    }

    #[test]
    fn a_written_file_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flex.wav");
        let s = sine(330.0, 0.5);
        write_wav(&path, &s, SR).unwrap();
        let f = crate::AudioFile::open(&path).unwrap();
        assert_eq!((f.sample_rate, f.channels, f.frames), (SR, 2, 22_050));
        let back = f.read_stereo().unwrap();
        assert_eq!(back.len(), s.len());
        assert!(back.iter().zip(&s).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    /// Deterministic high-passed white noise burst (> `cutoff_hz`), modelling an unvoiced sibilant.
    fn highpass_noise(len: usize, sr: f32, cutoff_hz: f32, amp: f32) -> Vec<f32> {
        let mut state: u64 = 0x5EED_CAFE_BABE_1234;
        let mut white = Vec::with_capacity(len);
        for _ in 0..len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let u = ((state >> 40) as f32 / ((1u64 << 24) as f32)) * 2.0 - 1.0;
            white.push(u * amp);
        }
        // 2nd-order Butterworth high-pass filter.
        let w0 = std::f64::consts::TAU * f64::from(cutoff_hz) / f64::from(sr);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 + cos_w0) * 0.5) / a0;
        let b1 = -(1.0 + cos_w0) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha) / a0;

        let mut out = Vec::with_capacity(len);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for &s in &white {
            let x0 = f64::from(s);
            let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            out.push(y0 as f32);
        }
        out
    }

    fn rms(xs: &[f32]) -> f32 {
        if xs.is_empty() {
            return 0.0;
        }
        (xs.iter().map(|x| x * x).sum::<f32>() / xs.len() as f32).sqrt()
    }

    #[test]
    fn unvoiced_guard_distinguishes_voiced_tones_from_sibilant_noise() {
        let sr = SR as f32;
        let n = 1024usize;
        // Pure 220 Hz sine -> voiced (false).
        let sine220: Vec<f32> = (0..n)
            .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / sr).sin() * 0.5)
            .collect();
        assert!(
            !is_unvoiced_frame(&sine220, sr),
            "220 Hz sine must be classified as voiced"
        );

        // Pure 220 Hz sawtooth -> voiced (false).
        let saw220: Vec<f32> = (0..n)
            .map(|i| {
                let phase = (220.0 * i as f32 / sr).fract();
                (2.0 * phase - 1.0) * 0.5
            })
            .collect();
        assert!(
            !is_unvoiced_frame(&saw220, sr),
            "220 Hz sawtooth must be classified as voiced"
        );

        // High-passed noise burst (> 5 kHz) -> unvoiced (true).
        let sibilant = highpass_noise(n, sr, 5500.0, 0.5);
        assert!(
            is_unvoiced_frame(&sibilant, sr),
            "> 5 kHz noise burst must be classified as unvoiced"
        );

        // Silence -> false.
        assert!(!is_unvoiced_frame(&vec![0.0; n], sr));
    }

    #[test]
    fn contour_decomposition_and_sculpting_preserves_vibrato_while_removing_drift() {
        let frame_hz = 100.0f32;
        let n = 200usize; // 2.0 seconds of a sung 220 Hz note contour in cents
        let center_offset = -18.0f32;
        let mut true_drift = Vec::with_capacity(n);
        let mut true_vibrato = Vec::with_capacity(n);
        let mut contour = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / frame_hz;
            // +25c slow linear drift across the note (-12.5c -> +12.5c)
            let drift = 25.0 * (i as f32 / (n - 1) as f32 - 0.5);
            // ±40c 5.5 Hz natural vocal vibrato
            let vibrato = 40.0 * (std::f32::consts::TAU * 5.5 * t).sin();
            true_drift.push(drift);
            true_vibrato.push(vibrato);
            contour.push(center_offset + drift + vibrato);
        }

        let parts = decompose_pitch_contour(&contour, frame_hz);
        assert!(
            (parts.center_cents - center_offset).abs() < 2.0,
            "center_cents={}",
            parts.center_cents
        );

        // Sculpt: fix pitch center (1.0), flatten drift (0.0), keep natural vibrato (1.0).
        let sculpted = sculpt_pitch_contour(&contour, frame_hz, 1.0, 0.0, 1.0);
        assert_eq!(sculpted.len(), n);

        // Re-decompose sculpted contour to measure remaining drift vs preserved vibrato.
        let sculpted_parts = decompose_pitch_contour(&sculpted, frame_hz);
        let orig_drift_rms = rms(&true_drift);
        let rem_drift_rms = rms(&sculpted_parts.drift_cents);
        let drift_reduction = 1.0 - (rem_drift_rms / orig_drift_rms);
        assert!(
            drift_reduction > 0.80,
            "expected > 80% drift reduction, got {:.1}% (orig_rms={orig_drift_rms:.2}, rem_rms={rem_drift_rms:.2})",
            drift_reduction * 100.0
        );

        let orig_vib_rms = rms(&true_vibrato);
        let sculpted_vib_rms = rms(&sculpted);
        let vib_retention = sculpted_vib_rms / orig_vib_rms;
        assert!(
            vib_retention > 0.85 && vib_retention < 1.15,
            "expected > 85% vibrato RMS retention, got {:.1}% (orig={orig_vib_rms:.2}, sculpted={sculpted_vib_rms:.2})",
            vib_retention * 100.0
        );

        // Identity sculpting (center=0, drift=1, vibrato=1) reproduces input.
        let identity = sculpt_pitch_contour(&contour, frame_hz, 0.0, 1.0, 1.0);
        let max_err = contour
            .iter()
            .zip(&identity)
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(max_err < 1e-4, "identity max_err={max_err}");
    }

    #[test]
    fn formant_locked_pitch_shift_shifts_voiced_and_preserves_sibilance() {
        let sr = SR as f32;
        let voiced_len = (0.45 * sr) as usize;
        let sibilant_len = (0.25 * sr) as usize;

        // Voiced 220 Hz vowel-like harmonic tone (fundamental + 2nd + 3rd harmonics).
        let mut signal = Vec::with_capacity(voiced_len + sibilant_len);
        for i in 0..voiced_len {
            let t = i as f32 / sr;
            let s = 0.35 * (std::f32::consts::TAU * 220.0 * t).sin()
                + 0.20 * (std::f32::consts::TAU * 440.0 * t).sin()
                + 0.10 * (std::f32::consts::TAU * 660.0 * t).sin();
            signal.push(s);
        }
        // Append > 5 kHz unvoiced sibilant burst.
        let sibilant = highpass_noise(sibilant_len, sr, 5500.0, 0.35);
        signal.extend_from_slice(&sibilant);

        let shifted = pitch_shift_formant_locked(&signal, sr, 3.0, 0.0);
        assert_eq!(shifted.len(), signal.len());
        assert!(
            shifted.iter().all(|x| x.is_finite() && x.abs() <= 2.0),
            "output must be finite and bounded"
        );

        // Voiced middle region should be shifted up +3 semitones (~261.63 Hz).
        let voiced_mid = &shifted[4410..voiced_len - 4410];
        let mut pitches: Vec<f32> = pitch_track(voiced_mid, SR)
            .into_iter()
            .flatten()
            .collect();
        assert!(!pitches.is_empty(), "voiced shifted section should track pitch");
        pitches.sort_by(f32::total_cmp);
        let median_hz = pitches[pitches.len() / 2];
        let want_hz = 220.0 * 2f32.powf(3.0 / 12.0);
        assert!(
            (median_hz - want_hz).abs() / want_hz < 0.03,
            "expected ~{want_hz:.1} Hz, got {median_hz:.1} Hz"
        );

        // Sibilant interior should bypass pitch shift and preserve energy cleanly.
        let sib_start = voiced_len + 2048;
        let sib_end = signal.len() - 2048;
        let orig_sib_rms = rms(&signal[sib_start..sib_end]);
        let out_sib_rms = rms(&shifted[sib_start..sib_end]);
        let energy_ratio = out_sib_rms / orig_sib_rms.max(1e-6);
        assert!(
            (0.85..=1.15).contains(&energy_ratio),
            "sibilant energy ratio out of range: {energy_ratio:.3} (orig={orig_sib_rms:.4}, out={out_sib_rms:.4})"
        );
        // Sample-level fidelity in bypassed sibilant interior should be near-exact.
        let max_sib_diff = signal[sib_start..sib_end]
            .iter()
            .zip(&shifted[sib_start..sib_end])
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(
            max_sib_diff < 1e-3,
            "sibilant interior should bypass cleanly without distortion, max_diff={max_sib_diff}"
        );
    }
}
