//! Real-time streaming transient-preserving time-stretch and pitch-shift engine.
//!
//! [`ElasticWarp`] combines:
//! - **Spectral-flux transient detection** to identify percussive onsets and lock transient
//!   frames to `1:1` time/phase alignment so drum attacks and impulses never smear.
//! - **Identity phase-locked phase vocoder + WSOLA boundary alignment** for sustained harmonic
//!   frames, supporting time-stretch ratios in `0.25..=4.0` and pitch shifts in `-24.0..=24.0`
//!   semitones.
//! - **Zero external dependencies**: pure-Rust radix-2 Cooley-Tukey FFT and streaming cubic
//!   Hermite resampler.

use std::f64::consts::{PI, TAU};

/// FFT window size (power of 2).
const FFT_SIZE: usize = 1024;
/// Half-spectrum bin count (`FFT_SIZE / 2 + 1`).
const HALF_BINS: usize = FFT_SIZE / 2 + 1;
/// Fixed synthesis hop size (75% overlap for Hann COLA).
const SYNTH_HOP: usize = 256;
/// Number of consecutive hops locked 1:1 when a transient is detected (`FFT_SIZE / SYNTH_HOP`).
const TRANSIENT_LOCK_HOPS: usize = FFT_SIZE / SYNTH_HOP;
/// Cooldown hops after a transient trigger to prevent re-triggering on window exit.
const TRANSIENT_COOLDOWN_HOPS: usize = TRANSIENT_LOCK_HOPS + 2;
/// Small WSOLA search radius (samples) used to align sustained frames after a transient lock.
const WSOLA_RADIUS: isize = 32;

/// Minimum supported time-stretch ratio (`4x` faster / shorter).
pub const MIN_TIME_RATIO: f32 = 0.25;
/// Maximum supported time-stretch ratio (`4x` slower / longer).
pub const MAX_TIME_RATIO: f32 = 4.0;
/// Minimum supported pitch shift in semitones (`-2` octaves).
pub const MIN_PITCH_SEMITONES: f32 = -24.0;
/// Maximum supported pitch shift in semitones (`+2` octaves).
pub const MAX_PITCH_SEMITONES: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    #[inline]
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    fn from_polar(mag: f64, phase: f64) -> Self {
        Self {
            re: mag * phase.cos(),
            im: mag * phase.sin(),
        }
    }

    #[inline]
    fn norm(self) -> f64 {
        self.re.hypot(self.im)
    }

    #[inline]
    fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
}

/// Precomputed radix-2 Cooley-Tukey FFT plan for `FFT_SIZE`.
struct Radix2Fft {
    bit_rev: Vec<usize>,
    twiddles_fwd: Vec<Complex>,
    twiddles_inv: Vec<Complex>,
}

impl Radix2Fft {
    fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two());
        let bits = size.trailing_zeros();
        let bit_rev = (0..size)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();

        let half = size / 2;
        let mut twiddles_fwd = Vec::with_capacity(half);
        let mut twiddles_inv = Vec::with_capacity(half);
        for k in 0..half {
            let angle = TAU * (k as f64) / (size as f64);
            let (s, c) = angle.sin_cos();
            twiddles_fwd.push(Complex::new(c, -s));
            twiddles_inv.push(Complex::new(c, s));
        }

        Self {
            bit_rev,
            twiddles_fwd,
            twiddles_inv,
        }
    }

    fn fft(&self, buf: &mut [Complex]) {
        self.transform(buf, false);
    }

    fn ifft(&self, buf: &mut [Complex]) {
        self.transform(buf, true);
        let inv_n = 1.0 / (buf.len() as f64);
        for c in buf.iter_mut() {
            c.re *= inv_n;
            c.im *= inv_n;
        }
    }

    fn transform(&self, buf: &mut [Complex], inverse: bool) {
        let n = buf.len();
        for (i, &rev) in self.bit_rev.iter().enumerate() {
            if i < rev {
                buf.swap(i, rev);
            }
        }

        let twiddles = if inverse {
            &self.twiddles_inv
        } else {
            &self.twiddles_fwd
        };

        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0;
            while start < n {
                for j in 0..half {
                    let w = twiddles[j * step];
                    let u = buf[start + j];
                    let v = buf[start + j + half];
                    let t_re = w.re * v.re - w.im * v.im;
                    let t_im = w.re * v.im + w.im * v.re;
                    buf[start + j] = Complex::new(u.re + t_re, u.im + t_im);
                    buf[start + j + half] = Complex::new(u.re - t_re, u.im - t_im);
                }
                start += len;
            }
            len <<= 1;
        }
    }
}

/// Wraps an angle in radians into `(-PI, PI]`.
#[inline]
fn wrap_phase(mut phase: f64) -> f64 {
    phase = (phase + PI).rem_euclid(TAU) - PI;
    phase
}

fn sanitize_time_ratio(ratio: f32) -> f32 {
    if !ratio.is_finite() {
        return 1.0;
    }
    ratio.clamp(MIN_TIME_RATIO, MAX_TIME_RATIO)
}

fn sanitize_pitch_semitones(semitones: f32) -> f32 {
    if !semitones.is_finite() {
        return 0.0;
    }
    semitones.clamp(MIN_PITCH_SEMITONES, MAX_PITCH_SEMITONES)
}

/// Real-time streaming transient-preserving time-stretch and pitch-shift engine.
///
/// Feed arbitrary-sized mono audio blocks into [`ElasticWarp::process_block`] and call
/// [`ElasticWarp::flush`] at end-of-stream to drain buffered audio.
pub struct ElasticWarp {
    sample_rate: f32,
    time_ratio: f32,
    pitch_semitones: f32,

    fft: Radix2Fft,
    /// Shifted Hann window (`w[n] > 0` for all `n`, exact COLA sum = 2.0 at 75% overlap).
    hann: Vec<f32>,
    /// Square-root Hann window for analysis and synthesis in phase-vocoder frames.
    sqrt_hann: Vec<f32>,

    /// Streaming input FIFO.
    in_buf: Vec<f32>,
    /// Actual analysis read cursor inside `in_buf` (samples).
    actual_in_pos: f64,
    /// Ideal target analysis read cursor inside `in_buf` (samples), incremented by
    /// `SYNTH_HOP / effective_stretch` on each synthesis frame.
    target_in_pos: f64,
    /// Analysis position of the previous frame (for exact `h_a` in PV).
    prev_in_pos: f64,
    /// Whether at least one frame has been processed.
    has_prev_frame: bool,
    /// Whether the previous frame was transient-locked (triggers WSOLA alignment on exit).
    prev_was_locked: bool,

    /// Overlap-add output accumulator and window-sum normalizer.
    ola_buf: Vec<f32>,
    ola_norm: Vec<f32>,

    /// Scratch buffers to avoid per-frame allocations.
    fft_buf: Vec<Complex>,
    mag: Vec<f64>,
    prev_mag: Vec<f64>,
    ana_phase: Vec<f64>,
    prev_ana_phase: Vec<f64>,
    synth_phase: Vec<f64>,
    prev_synth_phase: Vec<f64>,
    peaks: Vec<usize>,
    frame_time: Vec<f32>,

    /// Spectral-flux transient detector state.
    flux_ema: f64,
    transient_lock_remaining: usize,
    transient_cooldown: usize,
    transients_detected: u64,

    /// Streaming cubic Hermite resampler buffer (used when `pitch_semitones != 0.0`).
    resample_buf: Vec<f32>,
    resample_pos: f64,

    /// Running expected output sample counter (for accurate end-of-stream flush).
    expected_out_acc: f64,
    emitted_out: usize,
}

impl ElasticWarp {
    /// Creates a new `ElasticWarp` instance at `sample_rate` Hz with `time_ratio = 1.0`
    /// and `pitch_semitones = 0.0`.
    pub fn new(sample_rate: f32) -> Self {
        Self::with_params(sample_rate, 1.0, 0.0)
    }

    /// Creates a new `ElasticWarp` instance with the given `time_ratio` (`0.25..=4.0`) and
    /// `pitch_semitones` (`-24.0..=24.0`).
    pub fn with_params(sample_rate: f32, time_ratio: f32, pitch_semitones: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };

        // Shifted periodic Hann window: strictly positive at all indices and satisfies
        // exact COLA (sum of 4 overlapping windows = 2.0 everywhere).
        let hann: Vec<f32> = (0..FFT_SIZE)
            .map(|n| {
                let phase = TAU * (n as f64 + 0.5) / (FFT_SIZE as f64);
                (0.5 * (1.0 - phase.cos())) as f32
            })
            .collect();
        let sqrt_hann: Vec<f32> = hann.iter().map(|&w| w.sqrt()).collect();

        Self {
            sample_rate: sr,
            time_ratio: sanitize_time_ratio(time_ratio),
            pitch_semitones: sanitize_pitch_semitones(pitch_semitones),

            fft: Radix2Fft::new(FFT_SIZE),
            hann,
            sqrt_hann,

            in_buf: Vec::with_capacity(FFT_SIZE * 4),
            actual_in_pos: 0.0,
            target_in_pos: 0.0,
            prev_in_pos: 0.0,
            has_prev_frame: false,
            prev_was_locked: false,

            ola_buf: vec![0.0; FFT_SIZE + SYNTH_HOP],
            ola_norm: vec![0.0; FFT_SIZE + SYNTH_HOP],

            fft_buf: vec![Complex::default(); FFT_SIZE],
            mag: vec![0.0; HALF_BINS],
            prev_mag: vec![0.0; HALF_BINS],
            ana_phase: vec![0.0; HALF_BINS],
            prev_ana_phase: vec![0.0; HALF_BINS],
            synth_phase: vec![0.0; HALF_BINS],
            prev_synth_phase: vec![0.0; HALF_BINS],
            peaks: Vec::with_capacity(HALF_BINS / 2),
            frame_time: vec![0.0; FFT_SIZE],

            flux_ema: 0.0,
            transient_lock_remaining: 0,
            transient_cooldown: 0,
            transients_detected: 0,

            resample_buf: vec![0.0; 2],
            resample_pos: 1.0,

            expected_out_acc: 0.0,
            emitted_out: 0,
        }
    }

    /// Returns the configured sample rate in Hz.
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Returns the current time-stretch ratio (`0.25..=4.0`).
    pub fn time_ratio(&self) -> f32 {
        self.time_ratio
    }

    /// Returns the current pitch shift in semitones (`-24.0..=24.0`).
    pub fn pitch_semitones(&self) -> f32 {
        self.pitch_semitones
    }

    /// Sets the time-stretch ratio, clamped to `0.25..=4.0`.
    pub fn set_time_ratio(&mut self, ratio: f32) {
        self.time_ratio = sanitize_time_ratio(ratio);
    }

    /// Sets the pitch shift in semitones, clamped to `-24.0..=24.0`.
    pub fn set_pitch_semitones(&mut self, semitones: f32) {
        self.pitch_semitones = sanitize_pitch_semitones(semitones);
    }

    /// Returns the total number of transient onsets detected since construction or last [`reset`](Self::reset).
    pub fn transients_detected(&self) -> u64 {
        self.transients_detected
    }

    /// Clears all streaming buffers and phase/detector state while keeping current parameters.
    pub fn reset(&mut self) {
        self.in_buf.clear();
        self.actual_in_pos = 0.0;
        self.target_in_pos = 0.0;
        self.prev_in_pos = 0.0;
        self.has_prev_frame = false;
        self.prev_was_locked = false;

        self.ola_buf.fill(0.0);
        self.ola_norm.fill(0.0);
        self.prev_mag.fill(0.0);
        self.prev_ana_phase.fill(0.0);
        self.prev_synth_phase.fill(0.0);

        self.flux_ema = 0.0;
        self.transient_lock_remaining = 0;
        self.transient_cooldown = 0;
        self.transients_detected = 0;

        self.resample_buf.clear();
        self.resample_buf.resize(2, 0.0);
        self.resample_pos = 1.0;

        self.expected_out_acc = 0.0;
        self.emitted_out = 0;
    }

    /// Processes a block of mono input samples, appending stretched/pitch-shifted output to `out`.
    pub fn process_block(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        self.expected_out_acc += (input.len() as f64) * (self.time_ratio as f64);
        self.in_buf.reserve(input.len());
        for &s in input {
            self.in_buf.push(if s.is_finite() { s } else { 0.0 });
        }

        self.drain_ready_frames(out);
    }

    /// Flushes remaining buffered audio at the end of a stream, appending to `out`.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let target_total = self.expected_out_acc.round() as usize;
        if target_total <= self.emitted_out {
            return;
        }

        // Pad input with enough zeros so all remaining real samples can be synthesized.
        let needed_hops = ((target_total - self.emitted_out) as f64 * self.pitch_factor()
            / SYNTH_HOP as f64)
            .ceil() as usize
            + 4;
        let pad_len = FFT_SIZE + needed_hops * SYNTH_HOP;
        self.in_buf.resize(self.in_buf.len() + pad_len, 0.0);

        let mut temp = Vec::new();
        while self.emitted_out + temp.len() < target_total {
            let before = temp.len();
            if self.actual_in_pos.round() as usize + FFT_SIZE > self.in_buf.len() {
                break;
            }
            self.process_one_frame(&mut temp);
            if temp.len() == before {
                // Ensure the resampler has enough lookahead to emit the final samples.
                self.resample_buf.push(0.0);
                self.drain_resampler(&mut temp);
                if temp.len() == before {
                    break;
                }
            }
        }

        let want = target_total - self.emitted_out;
        if temp.len() > want {
            temp.truncate(want);
        }
        self.emitted_out += temp.len();
        out.extend_from_slice(&temp);
    }

    #[inline]
    fn pitch_factor(&self) -> f64 {
        2.0_f64.powf(self.pitch_semitones as f64 / 12.0)
    }

    #[inline]
    fn effective_stretch(&self) -> f64 {
        (self.time_ratio as f64) * self.pitch_factor()
    }

    fn drain_ready_frames(&mut self, out: &mut Vec<f32>) {
        // Reserve a small lookahead margin for WSOLA search when needed.
        let lookahead = FFT_SIZE + WSOLA_RADIUS as usize;
        while (self.actual_in_pos.round().max(0.0) as usize) + lookahead <= self.in_buf.len() {
            let before = out.len();
            self.process_one_frame(out);
            self.emitted_out += out.len() - before;
            self.compact_input();
        }
    }

    fn compact_input(&mut self) {
        const COMPACT_THRESHOLD: usize = FFT_SIZE * 2;
        let safe_pos = self
            .actual_in_pos
            .min(self.prev_in_pos)
            .floor()
            .max(0.0) as usize;
        if safe_pos >= COMPACT_THRESHOLD + WSOLA_RADIUS as usize {
            let drop_count = safe_pos - WSOLA_RADIUS as usize;
            self.in_buf.drain(..drop_count);
            let d = drop_count as f64;
            self.actual_in_pos -= d;
            self.target_in_pos -= d;
            self.prev_in_pos -= d;
        }
    }

    fn process_one_frame(&mut self, out: &mut Vec<f32>) {
        let effective_stretch = self.effective_stretch();
        let is_identity_stretch = (effective_stretch - 1.0).abs() < 1e-6;

        // 1. Choose analysis frame start index (with optional WSOLA alignment when exiting
        //    a transient lock into sustained harmonic synthesis).
        let mut read_idx = self.actual_in_pos.round().max(0.0) as usize;
        if !is_identity_stretch
            && self.has_prev_frame
            && self.prev_was_locked
            && self.transient_lock_remaining == 0
        {
            read_idx = self.wsola_align(read_idx);
            self.actual_in_pos = read_idx as f64;
        }

        if read_idx + FFT_SIZE > self.in_buf.len() {
            return;
        }

        // 2. Copy time-domain frame & compute RMS + analysis FFT.
        let mut energy = 0.0f64;
        for i in 0..FFT_SIZE {
            let s = self.in_buf[read_idx + i];
            self.frame_time[i] = s;
            let w = self.sqrt_hann[i];
            let ws = (s * w) as f64;
            energy += ws * ws;
            self.fft_buf[i] = Complex::new(ws, 0.0);
        }
        let rms = (energy / FFT_SIZE as f64).sqrt();

        self.fft.fft(&mut self.fft_buf);

        // 3. Extract magnitudes, phases, and half-wave rectified spectral flux.
        let mut flux = 0.0f64;
        let mut mag_sum = 0.0f64;
        for k in 0..HALF_BINS {
            let c = self.fft_buf[k];
            let m = c.norm();
            self.mag[k] = m;
            self.ana_phase[k] = c.arg();
            mag_sum += m;
            if self.has_prev_frame {
                let diff = m - self.prev_mag[k];
                if diff > 0.0 {
                    flux += diff;
                }
            }
        }

        // 4. Spectral-flux transient detection.
        if self.transient_cooldown > 0 {
            self.transient_cooldown -= 1;
        }
        let flux_ratio = flux / (mag_sum + 1e-9);
        let flux_threshold = (self.flux_ema * 2.2).max(1e-3);
        let detected = self.has_prev_frame
            && self.transient_cooldown == 0
            && rms > 1e-4
            && ((flux > flux_threshold && flux_ratio > 0.25)
                || (flux > 5e-3 && flux_ratio > 0.45));

        if detected {
            self.transient_lock_remaining = TRANSIENT_LOCK_HOPS;
            self.transient_cooldown = TRANSIENT_COOLDOWN_HOPS;
            self.transients_detected += 1;
        }

        // Update exponential moving average of spectral flux (clamped during attacks so a
        // huge spike doesn't blind the detector to the next hit).
        let clamped_flux = if self.flux_ema > 0.0 {
            flux.min(self.flux_ema * 3.0)
        } else {
            flux
        };
        self.flux_ema = if self.has_prev_frame {
            0.85 * self.flux_ema + 0.15 * clamped_flux
        } else {
            flux
        };

        // 5. Synthesize frame:
        //    - Identity stretch (ratio == 1.0) or transient-locked frames: 1:1 time-domain
        //      pass-through with phase reset so drum hits / impulses never smear.
        //    - Sustained harmonic frames: identity phase-locked phase vocoder.
        let lock_frame = is_identity_stretch || self.transient_lock_remaining > 0 || !self.has_prev_frame;

        if lock_frame {
            if self.transient_lock_remaining > 0 {
                self.transient_lock_remaining -= 1;
            }
            // Exact time-domain Hann overlap-add (zero phase smearing).
            for i in 0..FFT_SIZE {
                let w = self.hann[i];
                self.ola_buf[i] += self.frame_time[i] * w;
                self.ola_norm[i] += w;
            }
            // Reset synthesis phases to analysis phases so handoff back to PV is coherent.
            self.synth_phase.copy_from_slice(&self.ana_phase);
            self.prev_was_locked = true;
        } else {
            let actual_ha = (read_idx as f64 - self.prev_in_pos).max(1.0);
            self.synthesize_phase_locked_pv(actual_ha);
            self.prev_was_locked = false;
        }

        // 6. Save frame history for next hop.
        self.prev_mag.copy_from_slice(&self.mag);
        self.prev_ana_phase.copy_from_slice(&self.ana_phase);
        self.prev_synth_phase.copy_from_slice(&self.synth_phase);
        self.prev_in_pos = read_idx as f64;
        self.has_prev_frame = true;

        // 7. Advance analysis cursors:
        //    - `target_in_pos` always advances at the true stretch rate.
        //    - During transient lock, `actual_in_pos` advances 1:1 (`SYNTH_HOP`).
        //    - During sustained frames, `actual_in_pos` smoothly catches up to `target_in_pos`.
        let ha_nominal = (SYNTH_HOP as f64) / effective_stretch;
        self.target_in_pos += ha_nominal;

        if is_identity_stretch {
            self.actual_in_pos += SYNTH_HOP as f64;
            self.target_in_pos = self.actual_in_pos;
        } else if lock_frame {
            self.actual_in_pos = (read_idx + SYNTH_HOP) as f64;
        } else {
            let drift = self.target_in_pos - self.actual_in_pos;
            let min_ha = (ha_nominal * 0.5).max(1.0);
            let max_ha = (ha_nominal * 1.5).max(SYNTH_HOP as f64 * 4.0);
            let ha = (ha_nominal + drift * 0.25).clamp(min_ha, max_ha);
            self.actual_in_pos += ha;
        }

        // 8. Emit `SYNTH_HOP` completed samples from the overlap-add buffer.
        self.emit_hop(out);
    }

    /// Identity phase-locked phase vocoder (Laroche & Dolson) for sustained harmonic frames.
    fn synthesize_phase_locked_pv(&mut self, h_a: f64) {
        let n_f = FFT_SIZE as f64;
        let hs_f = SYNTH_HOP as f64;

        // Find spectral peaks (local magnitude maxima).
        self.peaks.clear();
        for k in 1..(HALF_BINS - 1) {
            let m = self.mag[k];
            if m > 1e-12 && m >= self.mag[k - 1] && m >= self.mag[k + 1] {
                self.peaks.push(k);
            }
        }

        if self.peaks.is_empty() {
            // Flat / silent spectrum: advance each bin at its nominal frequency.
            for k in 0..HALF_BINS {
                let omega = TAU * (k as f64) / n_f;
                let expected = omega * h_a;
                let delta = wrap_phase(self.ana_phase[k] - self.prev_ana_phase[k] - expected);
                let true_freq = omega + delta / h_a;
                self.synth_phase[k] = wrap_phase(self.prev_synth_phase[k] + true_freq * hs_f);
            }
        } else {
            // Advance peak phases using instantaneous frequency, then lock neighboring bins
            // in each peak's region of influence to that peak's phase rotation.
            let num_peaks = self.peaks.len();
            for p_idx in 0..num_peaks {
                let p = self.peaks[p_idx];
                let omega = TAU * (p as f64) / n_f;
                let expected = omega * h_a;
                let delta = wrap_phase(self.ana_phase[p] - self.prev_ana_phase[p] - expected);
                let true_freq = omega + delta / h_a;
                let new_peak_phase = wrap_phase(self.prev_synth_phase[p] + true_freq * hs_f);
                let rotation = new_peak_phase - self.ana_phase[p];

                let region_start = if p_idx == 0 {
                    0
                } else {
                    (self.peaks[p_idx - 1] + p) / 2 + 1
                };
                let region_end = if p_idx + 1 == num_peaks {
                    HALF_BINS
                } else {
                    (p + self.peaks[p_idx + 1]) / 2 + 1
                };

                for k in region_start..region_end {
                    self.synth_phase[k] = wrap_phase(self.ana_phase[k] + rotation);
                }
            }
        }

        // Rebuild Hermitian-symmetric complex spectrum.
        self.fft_buf[0] = Complex::new(self.mag[0] * self.synth_phase[0].cos(), 0.0);
        self.fft_buf[FFT_SIZE / 2] = Complex::new(
            self.mag[FFT_SIZE / 2] * self.synth_phase[FFT_SIZE / 2].cos(),
            0.0,
        );
        for k in 1..(FFT_SIZE / 2) {
            let c = Complex::from_polar(self.mag[k], self.synth_phase[k]);
            self.fft_buf[k] = c;
            self.fft_buf[FFT_SIZE - k] = Complex::new(c.re, -c.im);
        }

        self.fft.ifft(&mut self.fft_buf);

        // Synthesis windowing (sqrt_hann * sqrt_hann = hann) and overlap-add.
        for i in 0..FFT_SIZE {
            let w_syn = self.sqrt_hann[i];
            let s = (self.fft_buf[i].re as f32) * w_syn;
            if s.is_finite() {
                self.ola_buf[i] += s;
            }
            self.ola_norm[i] += self.hann[i];
        }
    }

    /// Small-radius WSOLA normalized cross-correlation alignment against the existing
    /// overlap tail in `ola_buf`.
    fn wsola_align(&self, nominal: usize) -> usize {
        let overlap = SYNTH_HOP;
        let mut best_idx = nominal;
        let mut best_score = f64::NEG_INFINITY;

        let min_start = (nominal as isize - WSOLA_RADIUS).max(0) as usize;
        let max_start = (nominal + WSOLA_RADIUS as usize)
            .min(self.in_buf.len().saturating_sub(FFT_SIZE));

        if min_start > max_start {
            return nominal;
        }

        // Compare against normalized already-written overlap tail.
        let mut out_energy = 1e-12f64;
        for i in 0..overlap {
            let norm = self.ola_norm[i].max(1e-6);
            let y = (self.ola_buf[i] / norm) as f64;
            out_energy += y * y;
        }
        if out_energy < 1e-9 {
            return nominal;
        }

        let mut cand = min_start;
        while cand <= max_start {
            let mut dot = 0.0f64;
            let mut in_energy = 1e-12f64;
            for i in 0..overlap {
                let norm = self.ola_norm[i].max(1e-6);
                let y = (self.ola_buf[i] / norm) as f64;
                let x = self.in_buf[cand + i] as f64;
                dot += y * x;
                in_energy += x * x;
            }
            let score = dot / (in_energy * out_energy).sqrt();
            if score > best_score {
                best_score = score;
                best_idx = cand;
            }
            cand += 2;
        }
        best_idx
    }

    fn emit_hop(&mut self, out: &mut Vec<f32>) {
        let pitch_factor = self.pitch_factor();
        let bypass_resample = (pitch_factor - 1.0).abs() < 1e-6;

        if bypass_resample {
            out.reserve(SYNTH_HOP);
            for i in 0..SYNTH_HOP {
                let norm = self.ola_norm[i];
                let s = if norm > 1e-7 {
                    self.ola_buf[i] / norm
                } else {
                    0.0
                };
                out.push(if s.is_finite() { s } else { 0.0 });
            }
        } else {
            self.resample_buf.reserve(SYNTH_HOP);
            for i in 0..SYNTH_HOP {
                let norm = self.ola_norm[i];
                let s = if norm > 1e-7 {
                    self.ola_buf[i] / norm
                } else {
                    0.0
                };
                self.resample_buf.push(if s.is_finite() { s } else { 0.0 });
            }
            self.drain_resampler(out);
        }

        // Shift overlap-add buffers left by `SYNTH_HOP`.
        let remain = self.ola_buf.len() - SYNTH_HOP;
        self.ola_buf.copy_within(SYNTH_HOP.., 0);
        self.ola_buf[remain..].fill(0.0);
        self.ola_norm.copy_within(SYNTH_HOP.., 0);
        self.ola_norm[remain..].fill(0.0);
    }

    /// 4-point Catmull-Rom cubic Hermite streaming resampler.
    fn drain_resampler(&mut self, out: &mut Vec<f32>) {
        let pitch_factor = self.pitch_factor();
        let len = self.resample_buf.len();
        while self.resample_pos + 2.0 < len as f64 {
            let idx = self.resample_pos.floor() as usize;
            let frac = (self.resample_pos - idx as f64) as f32;
            let y0 = self.resample_buf[idx - 1];
            let y1 = self.resample_buf[idx];
            let y2 = self.resample_buf[idx + 1];
            let y3 = self.resample_buf[idx + 2];

            let c0 = y1;
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            let sample = ((c3 * frac + c2) * frac + c1) * frac + c0;
            out.push(if sample.is_finite() { sample } else { 0.0 });

            self.resample_pos += pitch_factor;
        }

        if self.resample_pos >= 1024.0 {
            let drop_count = (self.resample_pos.floor() as usize).saturating_sub(1);
            self.resample_buf.drain(..drop_count);
            self.resample_pos -= drop_count as f64;
        }
    }
}

/// Offline transient-locked time-stretch convenience wrapper over [`ElasticWarp`].
///
/// Stretches mono `input` (sampled at `sr` Hz) by `ratio` (clamped to `0.25..=4.0`, where
/// `> 1.0` lengthens and `< 1.0` shortens) while preserving sharp drum/percussive transients.
pub fn stretch_transient_locked(input: &[f32], sr: f32, ratio: f32) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let ratio = sanitize_time_ratio(ratio);
    let expected = ((input.len() as f64) * (ratio as f64)).round().max(1.0) as usize;
    let mut warp = ElasticWarp::with_params(sr, ratio, 0.0);
    let mut out = Vec::with_capacity(expected + SYNTH_HOP);

    for chunk in input.chunks(512) {
        warp.process_block(chunk, &mut out);
    }
    warp.flush(&mut out);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine_wave(hz: f64, frames: usize, sr: f64) -> Vec<f32> {
        (0..frames)
            .map(|i| (TAU * hz * i as f64 / sr).sin() as f32)
            .collect()
    }

    fn goertzel_magnitude(samples: &[f32], hz: f64, sr: f64) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }
        let coeff = 2.0 * (TAU * hz / sr).cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &x in samples {
            let s0 = x as f64 + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coeff * s1 * s2
    }

    fn crest_factor(samples: &[f32]) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }
        let peak = samples
            .iter()
            .fold(0.0f64, |acc, &s| acc.max((s as f64).abs()));
        let rms = (samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>()
            / samples.len() as f64)
            .sqrt();
        if rms <= 1e-12 {
            0.0
        } else {
            peak / rms
        }
    }

    #[test]
    fn fft_roundtrip_is_exact() {
        let fft = Radix2Fft::new(FFT_SIZE);
        let original: Vec<f64> = (0..FFT_SIZE)
            .map(|i| (TAU * 7.0 * i as f64 / FFT_SIZE as f64).sin() + 0.3 * (i as f64 * 0.1).cos())
            .collect();
        let mut buf: Vec<Complex> = original.iter().map(|&x| Complex::new(x, 0.0)).collect();
        fft.fft(&mut buf);
        fft.ifft(&mut buf);
        for (a, b) in original.iter().zip(buf.iter()) {
            assert!((a - b.re).abs() < 1e-10, "re mismatch: {a} vs {}", b.re);
            assert!(b.im.abs() < 1e-10, "im mismatch: {}", b.im);
        }
    }

    #[test]
    fn ratio_one_preserves_signal_cleanly() {
        let frames = 24_000;
        let input: Vec<f32> = (0..frames)
            .map(|i| {
                let t = i as f64 / SR as f64;
                (0.6 * (TAU * 440.0 * t).sin() + 0.3 * (TAU * 1320.0 * t).sin()) as f32
            })
            .collect();

        let output = stretch_transient_locked(&input, SR, 1.0);
        assert_eq!(output.len(), input.len());
        assert!(output.iter().all(|s| s.is_finite()));

        // Verify near-exact waveform reconstruction on the interior.
        let mut dot = 0.0f64;
        let mut a_sq = 0.0f64;
        let mut b_sq = 0.0f64;
        let mut err_sq = 0.0f64;
        for i in 512..(frames - 512) {
            let a = input[i] as f64;
            let b = output[i] as f64;
            dot += a * b;
            a_sq += a * a;
            b_sq += b * b;
            err_sq += (a - b).powi(2);
        }
        let corr = dot / (a_sq.sqrt() * b_sq.sqrt()).max(1e-12);
        let rmse = (err_sq / (frames - 1024) as f64).sqrt();
        assert!(corr > 0.999, "expected correlation > 0.999, got {corr}");
        assert!(rmse < 1e-3, "expected RMSE < 1e-3, got {rmse}");
    }

    #[test]
    fn ratios_125_and_08_produce_accurate_length_and_bounded_audio() {
        let frames = 24_000;
        let input = sine_wave(440.0, frames, SR as f64);

        for ratio in [1.25f32, 0.8f32, 0.25f32, 4.0f32] {
            let output = stretch_transient_locked(&input, SR, ratio);
            let expected = (frames as f64 * ratio as f64).round() as usize;
            let rel_err = (output.len() as f64 - expected as f64).abs() / expected as f64;
            assert!(
                rel_err <= 0.02,
                "ratio {ratio}: got {} samples, expected {expected} (err {:.3}%)",
                output.len(),
                rel_err * 100.0
            );
            assert!(
                output.iter().all(|s| s.is_finite()),
                "ratio {ratio}: non-finite sample"
            );
            let peak = output.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
            assert!(
                peak <= 2.0 && peak > 0.3,
                "ratio {ratio}: unexpected peak {peak}"
            );

            // Pitch should stay centered on 440 Hz.
            let target = goertzel_magnitude(&output, 440.0, SR as f64);
            let other = goertzel_magnitude(&output, 300.0, SR as f64)
                + goertzel_magnitude(&output, 660.0, SR as f64);
            assert!(
                target > other * 3.0,
                "ratio {ratio}: 440 Hz ({target}) did not dominate other ({other})"
            );
        }
    }

    #[test]
    fn streaming_process_block_matches_offline_length_within_two_percent() {
        let frames = 24_000;
        let input = sine_wave(330.0, frames, SR as f64);

        for ratio in [1.25f32, 0.8f32] {
            let mut warp = ElasticWarp::with_params(SR, ratio, 0.0);
            let mut out = Vec::new();
            for chunk in input.chunks(256) {
                warp.process_block(chunk, &mut out);
            }
            warp.flush(&mut out);

            let expected = (frames as f64 * ratio as f64).round() as usize;
            let rel_err = (out.len() as f64 - expected as f64).abs() / expected as f64;
            assert!(
                rel_err <= 0.02,
                "streaming ratio {ratio}: got {}, expected {expected}",
                out.len()
            );
            assert!(out.iter().all(|s| s.is_finite()));
        }
    }

    #[test]
    fn drum_transient_train_preserves_sharp_crest_factor() {
        // Synthesize a percussive drum/impulse train: sharp attack hits every 0.25s (12,000 samples).
        let frames = 48_000;
        let mut input = vec![0.0f32; frames];
        let hit_spacing = 12_000;
        for hit_idx in 0..4 {
            let start = 2_000 + hit_idx * hit_spacing;
            // Sharp percussive transient: 1-sample click + fast-decaying 180 Hz body (~8 ms).
            for n in 0..600 {
                if start + n >= frames {
                    break;
                }
                let env = (-(n as f64) / 80.0).exp();
                let click = if n == 0 { 0.95 } else { 0.0 };
                let body = 0.65 * env * (TAU * 180.0 * n as f64 / SR as f64).sin();
                input[start + n] = (click + body).clamp(-1.0, 1.0) as f32;
            }
        }

        let in_crest = crest_factor(&input);
        assert!(in_crest > 8.0, "test signal crest factor should be sharp: {in_crest}");

        for ratio in [1.25f32, 0.8f32] {
            let mut warp = ElasticWarp::with_params(SR, ratio, 0.0);
            let mut output = Vec::new();
            for chunk in input.chunks(512) {
                warp.process_block(chunk, &mut output);
            }
            warp.flush(&mut output);

            assert!(
                warp.transients_detected() >= 3,
                "ratio {ratio}: expected >=3 transients detected, got {}",
                warp.transients_detected()
            );
            assert!(output.iter().all(|s| s.is_finite()));

            let out_crest = crest_factor(&output);
            // Adjust expected crest factor for global RMS dilution/compression from time-stretch:
            // Stretching sparse hits by `ratio` scales RMS by `1 / sqrt(ratio)` while keeping peak
            // constant, so ideal crest factor scales by `sqrt(ratio)`.
            let ideal_crest = in_crest * (ratio as f64).sqrt();
            assert!(
                out_crest >= ideal_crest * 0.70,
                "ratio {ratio}: transient smeared! out_crest={out_crest:.2}, ideal={ideal_crest:.2} (in_crest={in_crest:.2})"
            );

            // Peak amplitude of drum attacks should be preserved (not smeared down).
            let out_peak = output.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
            assert!(
                out_peak >= 0.75,
                "ratio {ratio}: transient peak smeared to {out_peak}"
            );
        }
    }

    #[test]
    fn pitch_shift_changes_frequency_and_keeps_duration() {
        let frames = 24_000;
        let input = sine_wave(440.0, frames, SR as f64);

        for (semitones, expected_hz) in [(12.0f32, 880.0f64), (-12.0f32, 220.0f64)] {
            let mut warp = ElasticWarp::with_params(SR, 1.0, semitones);
            let mut out = Vec::new();
            for chunk in input.chunks(512) {
                warp.process_block(chunk, &mut out);
            }
            warp.flush(&mut out);

            let rel_err = (out.len() as f64 - frames as f64).abs() / frames as f64;
            assert!(
                rel_err <= 0.02,
                "pitch {semitones}: length {} vs {frames}",
                out.len()
            );
            assert!(out.iter().all(|s| s.is_finite()));

            let target = goertzel_magnitude(&out, expected_hz, SR as f64);
            let orig = goertzel_magnitude(&out, 440.0, SR as f64);
            assert!(
                target > orig * 3.0,
                "pitch {semitones}: expected {expected_hz} Hz ({target}) > 440 Hz ({orig})"
            );
        }
    }

    #[test]
    fn dynamic_automation_and_edge_cases_stay_finite() {
        assert!(stretch_transient_locked(&[], SR, 1.25).is_empty());

        let mut warp = ElasticWarp::new(SR);
        warp.set_time_ratio(f32::NAN);
        assert_eq!(warp.time_ratio(), 1.0);
        warp.set_time_ratio(100.0);
        assert_eq!(warp.time_ratio(), MAX_TIME_RATIO);
        warp.set_time_ratio(0.01);
        assert_eq!(warp.time_ratio(), MIN_TIME_RATIO);
        warp.set_pitch_semitones(f32::INFINITY);
        assert_eq!(warp.pitch_semitones(), 0.0);
        warp.set_pitch_semitones(-99.0);
        assert_eq!(warp.pitch_semitones(), MIN_PITCH_SEMITONES);

        // Automate time_ratio and pitch_semitones across streaming blocks.
        warp.reset();
        let input = sine_wave(440.0, 16_384, SR as f64);
        let mut out = Vec::new();
        for (idx, chunk) in input.chunks(512).enumerate() {
            let t = idx as f32 / 32.0;
            warp.set_time_ratio(0.75 + 0.75 * t);
            warp.set_pitch_semitones(-6.0 + 12.0 * t);
            warp.process_block(chunk, &mut out);
        }
        warp.flush(&mut out);
        assert!(!out.is_empty());
        assert!(out.iter().all(|s| s.is_finite()));
        let peak = out.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
        assert!(peak <= 2.5, "automated peak too high: {peak}");
    }
}
