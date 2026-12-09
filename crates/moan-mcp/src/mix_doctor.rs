// SPDX-License-Identifier: GPL-3.0-only
//! Audio-aware Mix Doctor: ITU-R BS.1770-4 LUFS & 4x True Peak (via `moan_core::loudness`),
//! crest factor, 6-band spectral tilt, stereo phase correlation & M/S ratio, transient density,
//! and pre-FX vs post-FX delta comparison.

use moan_core::loudness::{LoudnessMeter, SILENCE_LUFS};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
use std::fs::File;
use std::io::Read;
use std::path::Path;

const FFT_SIZE: usize = 4096;
const MAX_WAV_BYTES: u64 = 256 * 1024 * 1024;
const SILENCE_FLOOR_DB: f32 = -120.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixDoctorError {
    pub message: String,
}

impl MixDoctorError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for MixDoctorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MixDoctorError {}

/// 6-band spectral balance (dB PSD per bin) and linear-regression spectral tilt (dB/octave).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectralBands {
    /// 20 - 80 Hz
    pub sub_db: f32,
    /// 80 - 250 Hz
    pub bass_db: f32,
    /// 250 - 1000 Hz
    pub low_mid_db: f32,
    /// 1 - 4 kHz
    pub high_mid_db: f32,
    /// 4 - 10 kHz
    pub presence_db: f32,
    /// 10 - 20 kHz
    pub air_db: f32,
    /// Ordinary least-squares slope in dB/octave across active bands.
    pub tilt_db_per_octave: f32,
}

impl SpectralBands {
    pub fn as_array(&self) -> [f32; 6] {
        [
            self.sub_db,
            self.bass_db,
            self.low_mid_db,
            self.high_mid_db,
            self.presence_db,
            self.air_db,
        ]
    }
}

/// High-frequency weighted spectral-flux onset statistics.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransientMetrics {
    pub onsets_per_sec: f32,
    pub onset_count: usize,
    pub average_sharpness: f32,
}

/// Complete Mix Doctor acoustic & loudness analysis for a stereo buffer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MixDoctorReport {
    pub sample_rate: u32,
    pub frames: usize,
    pub duration_secs: f32,
    pub integrated_lufs: f32,
    pub momentary_max_lufs: f32,
    pub short_term_max_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_dbtp: f32,
    pub true_peak_linear: f32,
    pub sample_peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub crest_factor_db: f32,
    pub spectral_bands: SpectralBands,
    /// Pearson stereo phase correlation in `[-1.0, +1.0]`.
    pub stereo_correlation: f32,
    /// Mid/Side energy ratio in dB (`+` = center-heavy, `-` = wide/out-of-phase).
    pub ms_ratio_db: f32,
    pub transients: TransientMetrics,
    pub diagnostics: Vec<String>,
}

/// Signed pre-FX to post-FX comparison (`post - pre`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrePostDeltaReport {
    pub pre: MixDoctorReport,
    pub post: MixDoctorReport,
    pub delta_lufs: f32,
    pub delta_dbtp: f32,
    pub delta_crest_db: f32,
    /// `[sub, bass, low_mid, high_mid, presence, air]` signed deltas in dB.
    pub delta_bands: [f32; 6],
    pub delta_tilt_db_per_octave: f32,
    pub delta_correlation: f32,
    pub delta_ms_ratio_db: f32,
    pub delta_transient_density: f32,
    pub diagnostics: Vec<String>,
}

/// Analyzes stereo float audio (`samples_l`, `samples_r`) at `sample_rate` Hz.
pub fn analyze_audio(
    samples_l: &[f32],
    samples_r: &[f32],
    sample_rate: u32,
) -> Result<MixDoctorReport, MixDoctorError> {
    if samples_l.len() != samples_r.len() {
        return Err(MixDoctorError::new(format!(
            "channel length mismatch: left={} vs right={}",
            samples_l.len(),
            samples_r.len()
        )));
    }
    if samples_l.is_empty() {
        return Err(MixDoctorError::new("cannot analyze empty audio buffer"));
    }

    let mut meter = LoudnessMeter::with_sample_rate(sample_rate)
        .map_err(|e| MixDoctorError::new(format!("invalid sample_rate {sample_rate}: {e:?}")))?;

    let frames = samples_l.len();
    let duration_secs = frames as f32 / sample_rate as f32;

    let mut sample_peak = 0.0f64;
    let mut sum_sq_l = 0.0f64;
    let mut sum_sq_r = 0.0f64;
    let mut sum_lr = 0.0f64;
    let mut sum_mid_sq = 0.0f64;
    let mut sum_side_sq = 0.0f64;

    for (&raw_l, &raw_r) in samples_l.iter().zip(samples_r.iter()) {
        let l = if raw_l.is_finite() { raw_l } else { 0.0 };
        let r = if raw_r.is_finite() { raw_r } else { 0.0 };
        meter.process_frame_f32([l, r]);

        let lf = f64::from(l);
        let rf = f64::from(r);
        sample_peak = sample_peak.max(lf.abs()).max(rf.abs());
        sum_sq_l += lf * lf;
        sum_sq_r += rf * rf;
        sum_lr += lf * rf;

        let mid = 0.5 * (lf + rf);
        let side = 0.5 * (lf - rf);
        sum_mid_sq += mid * mid;
        sum_side_sq += side * side;
    }

    let loudness = meter.finish();

    let mean_sq = 0.5 * (sum_sq_l + sum_sq_r) / (frames as f64);
    let rms = mean_sq.sqrt();
    let sample_peak_dbfs = lin_to_db(sample_peak);
    let rms_dbfs = lin_to_db(rms);
    let crest_factor_db = if rms > 1e-12 && sample_peak > 1e-12 {
        (20.0 * (sample_peak / rms).log10()) as f32
    } else {
        0.0
    };

    let denom = (sum_sq_l * sum_sq_r).sqrt();
    let stereo_correlation = if denom > 1e-18 {
        (sum_lr / denom).clamp(-1.0, 1.0) as f32
    } else {
        0.0
    };

    let ms_ratio_db = if sum_mid_sq <= 1e-18 && sum_side_sq <= 1e-18 {
        0.0
    } else {
        let ratio = (sum_mid_sq + 1e-18) / (sum_side_sq + 1e-18);
        (10.0 * ratio.log10()).clamp(-60.0, 60.0) as f32
    };

    let spectral_bands = compute_spectral_bands(samples_l, samples_r, sample_rate);
    let transients = compute_transient_metrics(samples_l, samples_r, sample_rate);

    let mut report = MixDoctorReport {
        sample_rate,
        frames,
        duration_secs,
        integrated_lufs: loudness.integrated_lufs,
        momentary_max_lufs: loudness.momentary_max_lufs,
        short_term_max_lufs: loudness.short_term_max_lufs,
        loudness_range_lu: loudness.loudness_range_lu,
        true_peak_dbtp: loudness.true_peak_dbtp,
        true_peak_linear: loudness.true_peak_linear,
        sample_peak_dbfs,
        rms_dbfs,
        crest_factor_db,
        spectral_bands,
        stereo_correlation,
        ms_ratio_db,
        transients,
        diagnostics: Vec::new(),
    };
    report.diagnostics = build_single_diagnostics(&report);
    Ok(report)
}

/// Compares dry pre-FX audio against wet post-FX audio and produces signed deltas + diagnostics.
pub fn compare_pre_post_fx(
    pre_l: &[f32],
    pre_r: &[f32],
    post_l: &[f32],
    post_r: &[f32],
    sample_rate: u32,
) -> Result<PrePostDeltaReport, MixDoctorError> {
    let pre = analyze_audio(pre_l, pre_r, sample_rate)?;
    let post = analyze_audio(post_l, post_r, sample_rate)?;

    let pre_bands = pre.spectral_bands.as_array();
    let post_bands = post.spectral_bands.as_array();
    let mut delta_bands = [0.0f32; 6];
    for i in 0..6 {
        delta_bands[i] = post_bands[i] - pre_bands[i];
    }

    let delta_lufs = post.integrated_lufs - pre.integrated_lufs;
    let delta_dbtp = post.true_peak_dbtp - pre.true_peak_dbtp;
    let delta_crest_db = post.crest_factor_db - pre.crest_factor_db;
    let delta_tilt_db_per_octave =
        post.spectral_bands.tilt_db_per_octave - pre.spectral_bands.tilt_db_per_octave;
    let delta_correlation = post.stereo_correlation - pre.stereo_correlation;
    let delta_ms_ratio_db = post.ms_ratio_db - pre.ms_ratio_db;
    let delta_transient_density = post.transients.onsets_per_sec - pre.transients.onsets_per_sec;

    let mut report = PrePostDeltaReport {
        pre,
        post,
        delta_lufs,
        delta_dbtp,
        delta_crest_db,
        delta_bands,
        delta_tilt_db_per_octave,
        delta_correlation,
        delta_ms_ratio_db,
        delta_transient_density,
        diagnostics: Vec::new(),
    };
    report.diagnostics = build_delta_diagnostics(&report);
    Ok(report)
}

/// Reads an uncompressed PCM (16/24/32-bit int) or 32-bit IEEE float RIFF/WAVE file into stereo `f32` channels.
pub fn read_wav_file(path: &Path) -> Result<(Vec<f32>, Vec<f32>, u32), MixDoctorError> {
    let meta = std::fs::metadata(path)
        .map_err(|e| MixDoctorError::new(format!("cannot stat {}: {e}", path.display())))?;
    if meta.len() > MAX_WAV_BYTES {
        return Err(MixDoctorError::new(format!(
            "WAV file {} exceeds {} MiB limit",
            path.display(),
            MAX_WAV_BYTES >> 20
        )));
    }
    let mut file = File::open(path)
        .map_err(|e| MixDoctorError::new(format!("cannot open {}: {e}", path.display())))?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut bytes)
        .map_err(|e| MixDoctorError::new(format!("failed reading {}: {e}", path.display())))?;

    parse_wav_bytes(&bytes)
}

/// Parses WAV container bytes (useful for both disk files and in-memory tests).
pub fn parse_wav_bytes(bytes: &[u8]) -> Result<(Vec<f32>, Vec<f32>, u32), MixDoctorError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(MixDoctorError::new("not a valid RIFF/WAVE file"));
    }

    let mut pos = 12usize;
    let mut audio_format: Option<u16> = None;
    let mut channels: Option<u16> = None;
    let mut sample_rate: Option<u32> = None;
    let mut bits_per_sample: Option<u16> = None;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(chunk_len).min(bytes.len());
        let payload = &bytes[payload_start..payload_end];

        if chunk_id == b"fmt " && payload.len() >= 16 {
            let fmt = u16::from_le_bytes([payload[0], payload[1]]);
            let ch = u16::from_le_bytes([payload[2], payload[3]]);
            let sr = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
            let bps = u16::from_le_bytes([payload[14], payload[15]]);
            // Handle WAVE_FORMAT_EXTENSIBLE (0xFFFE) subformat GUID if present.
            let resolved_fmt = if fmt == 0xFFFE && payload.len() >= 26 {
                u16::from_le_bytes([payload[24], payload[25]])
            } else {
                fmt
            };
            audio_format = Some(resolved_fmt);
            channels = Some(ch);
            sample_rate = Some(sr);
            bits_per_sample = Some(bps);
        } else if chunk_id == b"data" {
            data_slice = Some(payload);
        }

        // RIFF chunks are word-aligned (padded to even byte count).
        let padded = chunk_len.saturating_add(chunk_len & 1);
        let next = payload_start.saturating_add(padded);
        if next <= pos {
            break;
        }
        pos = next;
    }

    let fmt = audio_format.ok_or_else(|| MixDoctorError::new("WAV missing fmt chunk"))?;
    let ch = channels.ok_or_else(|| MixDoctorError::new("WAV missing channel count"))?;
    let sr = sample_rate.ok_or_else(|| MixDoctorError::new("WAV missing sample rate"))?;
    let bps = bits_per_sample.ok_or_else(|| MixDoctorError::new("WAV missing bit depth"))?;
    let data = data_slice.ok_or_else(|| MixDoctorError::new("WAV missing data chunk"))?;

    if ch == 0 || ch > 32 {
        return Err(MixDoctorError::new(format!("unsupported WAV channel count {ch}")));
    }
    if !(8000..=192_000).contains(&sr) {
        return Err(MixDoctorError::new(format!("unsupported WAV sample rate {sr}")));
    }

    let bytes_per_sample = usize::from(bps) / 8;
    if bytes_per_sample == 0 || !matches!((fmt, bps), (1, 16) | (1, 24) | (1, 32) | (3, 32)) {
        return Err(MixDoctorError::new(format!(
            "unsupported WAV encoding: format={fmt}, bits_per_sample={bps}"
        )));
    }

    let frame_stride = bytes_per_sample * usize::from(ch);
    let num_frames = data.len() / frame_stride;
    if num_frames == 0 {
        return Err(MixDoctorError::new("WAV data chunk contains 0 frames"));
    }

    let mut left = Vec::with_capacity(num_frames);
    let mut right = Vec::with_capacity(num_frames);

    for frame_bytes in data.chunks_exact(frame_stride) {
        let s0 = decode_wav_sample(&frame_bytes[0..bytes_per_sample], fmt, bps);
        let s1 = if ch >= 2 {
            decode_wav_sample(
                &frame_bytes[bytes_per_sample..bytes_per_sample * 2],
                fmt,
                bps,
            )
        } else {
            s0
        };
        left.push(s0);
        right.push(s1);
    }

    Ok((left, right, sr))
}

#[inline]
fn decode_wav_sample(raw: &[u8], fmt: u16, bps: u16) -> f32 {
    match (fmt, bps) {
        (1, 16) => {
            let v = i16::from_le_bytes([raw[0], raw[1]]);
            f32::from(v) / 32768.0
        }
        (1, 24) => {
            let sign = if raw[2] & 0x80 != 0 { 0xFF } else { 0x00 };
            let v = i32::from_le_bytes([raw[0], raw[1], raw[2], sign]);
            (v as f32) / 8_388_608.0
        }
        (1, 32) => {
            let v = i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            (v as f64 / 2_147_483_648.0) as f32
        }
        (3, 32) => {
            let v = f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            if v.is_finite() {
                v
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

#[inline]
fn lin_to_db(x: f64) -> f32 {
    if !x.is_finite() || x <= 1e-12 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * x.log10()).max(f64::from(SILENCE_FLOOR_DB)) as f32
    }
}

fn compute_spectral_bands(samples_l: &[f32], samples_r: &[f32], sample_rate: u32) -> SpectralBands {
    let n = FFT_SIZE;
    let hop = n / 2;
    let total = samples_l.len();

    let mut window = vec![0.0f64; n];
    let mut win_sq_sum = 0.0f64;
    for (i, w) in window.iter_mut().enumerate() {
        let v = 0.5 * (1.0 - (TAU * i as f64 / n as f64).cos());
        *w = v;
        win_sq_sum += v * v;
    }
    let power_norm = (win_sq_sum * n as f64).max(1e-12);

    let mut accum_power = vec![0.0f64; n / 2 + 1];
    let mut frame_count = 0usize;
    let mut re = vec![0.0f64; n];
    let mut im = vec![0.0f64; n];

    let mut offset = 0usize;
    loop {
        re.fill(0.0);
        im.fill(0.0);
        let available = (total - offset).min(n);
        for i in 0..available {
            let l = if samples_l[offset + i].is_finite() {
                f64::from(samples_l[offset + i])
            } else {
                0.0
            };
            let r = if samples_r[offset + i].is_finite() {
                f64::from(samples_r[offset + i])
            } else {
                0.0
            };
            re[i] = 0.5 * (l + r) * window[i];
        }

        fft_radix2(&mut re, &mut im);

        for (k, acc) in accum_power.iter_mut().enumerate() {
            let mag2 = re[k] * re[k] + im[k] * im[k];
            *acc += mag2 / power_norm;
        }
        frame_count += 1;

        if offset + n >= total {
            break;
        }
        offset += hop;
    }

    let inv_frames = 1.0 / (frame_count.max(1) as f64);
    let nyquist = f64::from(sample_rate) * 0.5;

    let band_ranges: [(f64, f64); 6] = [
        (20.0, 80.0),
        (80.0, 250.0),
        (250.0, 1000.0),
        (1000.0, 4000.0),
        (4000.0, 10_000.0),
        (10_000.0, 20_000.0),
    ];

    let mut band_dbs = [SILENCE_FLOOR_DB; 6];
    let mut active_points: Vec<(f64, f64)> = Vec::with_capacity(6);

    for (idx, &(lo, hi)) in band_ranges.iter().enumerate() {
        if lo >= nyquist {
            continue;
        }
        let eff_hi = hi.min(nyquist);
        let k_lo = ((lo * n as f64) / f64::from(sample_rate))
            .ceil()
            .max(1.0) as usize;
        let k_hi = ((eff_hi * n as f64) / f64::from(sample_rate))
            .floor()
            .min((n / 2) as f64) as usize;

        if k_hi < k_lo {
            continue;
        }
        let mut sum_psd = 0.0f64;
        let bin_count = (k_hi - k_lo + 1) as f64;
        for bin in &accum_power[k_lo..=k_hi] {
            sum_psd += *bin * inv_frames;
        }
        let mean_psd = (sum_psd / bin_count).max(1e-18);
        let db = (10.0 * mean_psd.log10()).max(f64::from(SILENCE_FLOOR_DB));
        band_dbs[idx] = db as f32;

        if mean_psd > 1e-14 {
            let center_hz = (lo * eff_hi).sqrt();
            active_points.push((center_hz.log2(), db));
        }
    }

    let tilt_db_per_octave = if active_points.len() >= 2 {
        let len = active_points.len() as f64;
        let mean_x = active_points.iter().map(|p| p.0).sum::<f64>() / len;
        let mean_y = active_points.iter().map(|p| p.1).sum::<f64>() / len;
        let mut num = 0.0f64;
        let mut den = 0.0f64;
        for &(x, y) in &active_points {
            let dx = x - mean_x;
            num += dx * (y - mean_y);
            den += dx * dx;
        }
        if den > 1e-12 {
            (num / den) as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    SpectralBands {
        sub_db: band_dbs[0],
        bass_db: band_dbs[1],
        low_mid_db: band_dbs[2],
        high_mid_db: band_dbs[3],
        presence_db: band_dbs[4],
        air_db: band_dbs[5],
        tilt_db_per_octave,
    }
}

/// In-place iterative radix-2 Cooley-Tukey FFT (`re.len() == im.len()`, power of 2).
fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    debug_assert_eq!(n, im.len());
    debug_assert!(n.is_power_of_two());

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

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / (len as f64);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0f64;
            let mut w_im = 0.0f64;
            for k in 0..half {
                let even = start + k;
                let odd = even + half;
                let t_re = re[odd] * w_re - im[odd] * w_im;
                let t_im = re[odd] * w_im + im[odd] * w_re;
                re[odd] = re[even] - t_re;
                im[odd] = im[even] - t_im;
                re[even] += t_re;
                im[even] += t_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
        }
        len <<= 1;
    }
}

fn compute_transient_metrics(
    samples_l: &[f32],
    samples_r: &[f32],
    sample_rate: u32,
) -> TransientMetrics {
    let total = samples_l.len();
    let duration_secs = total as f32 / sample_rate as f32;
    let hop = ((sample_rate as usize) / 100).max(1); // 10 ms hop
    let win = (hop * 2).max(2);

    if total < hop {
        return TransientMetrics {
            onsets_per_sec: 0.0,
            onset_count: 0,
            average_sharpness: 0.0,
        };
    }

    // High-pass differentiated mono energy per 10 ms hop emphasizes crisp transients.
    let mut energies = Vec::with_capacity(total / hop + 1);
    let mut prev_mono = 0.0f64;
    let mut pos = 0usize;
    while pos < total {
        let end = (pos + win).min(total);
        let count = (end - pos) as f64;
        let mut hp_sq = 0.0f64;
        let mut peak = 0.0f64;
        for i in pos..end {
            let l = if samples_l[i].is_finite() {
                f64::from(samples_l[i])
            } else {
                0.0
            };
            let r = if samples_r[i].is_finite() {
                f64::from(samples_r[i])
            } else {
                0.0
            };
            let mono = 0.5 * (l + r);
            let hp = mono - prev_mono;
            prev_mono = mono;
            hp_sq += hp * hp;
            peak = peak.max(mono.abs());
        }
        let rms = (hp_sq / count.max(1.0)).sqrt();
        energies.push((rms, peak));
        pos += hop;
    }

    if energies.len() < 2 {
        return TransientMetrics {
            onsets_per_sec: 0.0,
            onset_count: 0,
            average_sharpness: 0.0,
        };
    }

    let mut flux = vec![0.0f64; energies.len()];
    for i in 1..energies.len() {
        flux[i] = (energies[i].0 - energies[i - 1].0).max(0.0);
    }

    let min_refractory_hops = 3usize; // 30 ms minimum spacing
    let mut last_onset = None::<usize>;
    let mut onset_count = 0usize;
    let mut sharpness_sum = 0.0f64;

    for i in 1..flux.len() {
        let lo = i.saturating_sub(6);
        let hi = (i + 6).min(flux.len());
        let local_mean = flux[lo..hi].iter().sum::<f64>() / ((hi - lo) as f64);
        let threshold = (local_mean * 2.2).max(0.008);

        let is_peak = flux[i] > threshold
            && flux[i] >= flux[i - 1]
            && (i + 1 >= flux.len() || flux[i] >= flux[i + 1]);

        if is_peak && last_onset.is_none_or(|prev| i - prev >= min_refractory_hops) {
            last_onset = Some(i);
            onset_count += 1;
            let local_rms = energies[i].0.max(1e-6);
            sharpness_sum += (energies[i].1 / local_rms).min(20.0);
        }
    }

    let onsets_per_sec = if duration_secs > 0.0 {
        onset_count as f32 / duration_secs
    } else {
        0.0
    };
    let average_sharpness = if onset_count > 0 {
        (sharpness_sum / (onset_count as f64)) as f32
    } else {
        0.0
    };

    TransientMetrics {
        onsets_per_sec,
        onset_count,
        average_sharpness,
    }
}

fn build_single_diagnostics(r: &MixDoctorReport) -> Vec<String> {
    let mut out = Vec::new();
    if r.integrated_lufs <= SILENCE_LUFS + 1.0 {
        out.push("Audio is effectively silent; verify routing or note velocity.".into());
        return out;
    }
    if r.true_peak_dbtp > -1.0 {
        out.push(format!(
            "True peak is {:.2} dBTP (above -1.0 dBTP streaming ceiling); reduce master/track gain or add brickwall limiting.",
            r.true_peak_dbtp
        ));
    }
    if r.stereo_correlation < 0.0 {
        out.push(format!(
            "Negative stereo phase correlation ({:.2}); mono fold-down cancellation risk.",
            r.stereo_correlation
        ));
    }
    if r.crest_factor_db < 6.0 && r.rms_dbfs > -40.0 {
        out.push(format!(
            "Low crest factor ({:.1} dB); mix may be over-compressed or heavily clipped.",
            r.crest_factor_db
        ));
    }
    let b = &r.spectral_bands;
    if b.low_mid_db > b.high_mid_db + 8.0 && b.low_mid_db > -60.0 {
        out.push(
            "Low-mid buildup (250-1000 Hz) relative to upper mids; consider a de-mud cut.".into(),
        );
    }
    if b.tilt_db_per_octave < -6.0 {
        out.push(format!(
            "Dark spectral tilt ({:.1} dB/oct); consider an air or presence boost.",
            b.tilt_db_per_octave
        ));
    } else if b.tilt_db_per_octave > 1.5 {
        out.push(format!(
            "Bright/thin spectral tilt ({:+.1} dB/oct); consider warmth or low-shelf support.",
            b.tilt_db_per_octave
        ));
    }
    if out.is_empty() {
        out.push("Loudness, dynamics, phase correlation, and spectral tilt are within balanced targets.".into());
    }
    out
}

fn build_delta_diagnostics(d: &PrePostDeltaReport) -> Vec<String> {
    let mut out = Vec::new();
    if d.delta_lufs.abs() >= 0.5 {
        out.push(format!(
            "Integrated loudness shifted by {:+.2} LUFS ({:.2} -> {:.2} LUFS).",
            d.delta_lufs, d.pre.integrated_lufs, d.post.integrated_lufs
        ));
    }
    if d.post.true_peak_dbtp > -1.0 && d.delta_dbtp > 0.2 {
        out.push(format!(
            "Post-FX true peak rose {:+.2} dB to {:.2} dBTP (exceeds -1.0 dBTP ceiling).",
            d.delta_dbtp, d.post.true_peak_dbtp
        ));
    }
    if d.delta_crest_db <= -2.0 {
        out.push(format!(
            "Dynamic crest factor tightened by {:.2} dB (compression/limiting active).",
            -d.delta_crest_db
        ));
    } else if d.delta_crest_db >= 2.0 {
        out.push(format!(
            "Dynamic crest factor expanded by +{:.2} dB.",
            d.delta_crest_db
        ));
    }

    const BAND_NAMES: [&str; 6] = ["Sub", "Bass", "Low-Mid", "High-Mid", "Presence", "Air"];
    for (name, &delta) in BAND_NAMES.iter().zip(&d.delta_bands) {
        if delta.abs() >= 1.5 {
            out.push(format!("{name} band shifted by {delta:+.2} dB."));
        }
    }

    if d.delta_correlation <= -0.15 {
        out.push(format!(
            "Stereo correlation narrowed/widened downward by {:.2} (check stereo phase).",
            d.delta_correlation
        ));
    }
    if d.delta_transient_density.abs() >= 0.5 {
        out.push(format!(
            "Transient onset density changed by {:+.2} onsets/sec.",
            d.delta_transient_density
        ));
    }
    if out.is_empty() {
        out.push("FX chain produced minimal measurable change across loudness, spectrum, and phase.".into());
    }
    out
}
