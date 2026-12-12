//! SMPTE 12M Broadcast Timecode engine (24, 25, 29.97 Drop-Frame, 30 fps) and
//! ITU-R BS.1770-4 / EBU R128 Broadcast LUFS target normalizer for mastering & export.
#![allow(dead_code)]

use std::f64::consts::PI;

/// Standard film, broadcast, and video SMPTE frame rates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl FrameRate {
    /// Exact playback rate in frames per second.
    #[inline]
    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop => 30_000.0 / 1001.0,
            Self::Fps30 => 30.0,
        }
    }

    /// Nominal integer timecode base (24, 25, or 30).
    #[inline]
    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    /// True for SMPTE 29.97 Drop-Frame timecode (uses `;` separator before frames).
    #[inline]
    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }
}

/// SMPTE 12M timecode `HH:MM:SS:FF` (or `HH:MM:SS;FF` for drop-frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl SmpteTimecode {
    /// Converts a non-negative time in seconds to a SMPTE timecode at `fps`.
    pub fn from_seconds(sec: f64, fps: FrameRate) -> Self {
        let s = if sec.is_finite() && sec > 0.0 {
            sec
        } else {
            0.0
        };
        let total_frames = (s * fps.exact_fps()).round().max(0.0) as u64;
        Self::from_frame_count(total_frames, fps)
    }

    /// Converts an exact 0-based frame count to a SMPTE timecode at `fps`.
    pub fn from_frame_count(frame_count: u64, fps: FrameRate) -> Self {
        match fps {
            FrameRate::Fps24 | FrameRate::Fps25 | FrameRate::Fps30 => {
                let base = fps.nominal_fps();
                let frames = (frame_count % base) as u8;
                let total_sec = frame_count / base;
                let seconds = (total_sec % 60) as u8;
                let total_min = total_sec / 60;
                let minutes = (total_min % 60) as u8;
                let hours = (total_min / 60) as u32;
                Self {
                    hours,
                    minutes,
                    seconds,
                    frames,
                }
            }
            FrameRate::Fps2997Drop => {
                // SMPTE 12M 29.97 Drop-Frame: drop frames 0 and 1 at the start of every minute
                // except every 10th minute (00, 10, 20, 30, 40, 50).
                const FRAMES_PER_10_MIN: u64 = 17_982;
                const FRAMES_PER_MIN_DROP: u64 = 1_798;
                let d = frame_count / FRAMES_PER_10_MIN;
                let m = frame_count % FRAMES_PER_10_MIN;
                let dropped = if m < 2 {
                    18 * d
                } else {
                    18 * d + 2 * ((m - 2) / FRAMES_PER_MIN_DROP)
                };
                let display_frames = frame_count + dropped;
                let frames = (display_frames % 30) as u8;
                let total_sec = display_frames / 30;
                let seconds = (total_sec % 60) as u8;
                let total_min = total_sec / 60;
                let minutes = (total_min % 60) as u8;
                let hours = (total_min / 60) as u32;
                Self {
                    hours,
                    minutes,
                    seconds,
                    frames,
                }
            }
        }
    }

    /// Converts this SMPTE timecode back to an exact 0-based frame count at `fps`.
    pub fn to_frame_count(self, fps: FrameRate) -> u64 {
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let base = fps.nominal_fps();
        let nominal = ((total_minutes * 60) + u64::from(self.seconds)) * base + u64::from(self.frames);
        match fps {
            FrameRate::Fps2997Drop => {
                let dropped = 2 * (total_minutes - total_minutes / 10);
                nominal.saturating_sub(dropped)
            }
            _ => nominal,
        }
    }

    /// Converts this SMPTE timecode to seconds at `fps`.
    pub fn to_seconds(self, fps: FrameRate) -> f64 {
        self.to_frame_count(fps) as f64 / fps.exact_fps()
    }

    /// Formats as `"HH:MM:SS:FF"` for non-drop rates or `"HH:MM:SS;FF"` for `Fps2997Drop`.
    pub fn format_tc(self, fps: FrameRate) -> String {
        let sep = if fps.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

/// 2nd-order DF-II Transposed biquad used for ITU-R BS.1770-4 K-weighting.
#[derive(Clone, Copy)]
struct Biquad64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad64 {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    /// Stage 1 ITU-R BS.1770-4 pre-filter (+4 dB high-shelf at ~1681.97 Hz).
    fn k_weight_shelf(sr: f64) -> Self {
        let db = 3.999_843_853_973_347;
        let f0 = 1681.974_450_955_533;
        let q = 0.707_175_236_955_419_6;
        let k = (PI * f0 / sr).tan();
        let vh = 10.0f64.powf(db / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        let b0 = (vh + vb * k / q + k * k) / a0;
        let b1 = 2.0 * (k * k - vh) / a0;
        let b2 = (vh - vb * k / q + k * k) / a0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / q + k * k) / a0;
        Self::new(b0, b1, b2, a1, a2)
    }

    /// Stage 2 ITU-R BS.1770-4 RLB high-pass filter (~38.135 Hz).
    fn k_weight_hp(sr: f64) -> Self {
        let f0 = 38.135_470_876_024_44;
        let q = 0.500_327_037_323_877_3;
        let k = (PI * f0 / sr).tan();
        let a0 = 1.0 + k / q + k * k;
        let b0 = 1.0 / a0;
        let b1 = -2.0 / a0;
        let b2 = 1.0 / a0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / q + k * k) / a0;
        Self::new(b0, b1, b2, a1, a2)
    }
}

/// Measures ITU-R BS.1770-4 integrated stereo loudness in LUFS (returns `-70.0` for silence).
pub fn measure_integrated_lufs(l: &[f32], r: &[f32], sample_rate: f32) -> f32 {
    let n = l.len().min(r.len());
    if n == 0 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return -70.0;
    }
    let sr = f64::from(sample_rate);
    let mut s1_l = Biquad64::k_weight_shelf(sr);
    let mut s2_l = Biquad64::k_weight_hp(sr);
    let mut s1_r = Biquad64::k_weight_shelf(sr);
    let mut s2_r = Biquad64::k_weight_hp(sr);

    let mut yl = Vec::with_capacity(n);
    let mut yr = Vec::with_capacity(n);
    for i in 0..n {
        let xl = if l[i].is_finite() { f64::from(l[i]) } else { 0.0 };
        let xr = if r[i].is_finite() { f64::from(r[i]) } else { 0.0 };
        yl.push(s2_l.tick(s1_l.tick(xl)));
        yr.push(s2_r.tick(s1_r.tick(xr)));
    }

    // 400 ms gating blocks with 100 ms hop (75% overlap).
    let block_len = ((0.4 * sr).round() as usize).max(1).min(n);
    let hop = ((0.1 * sr).round() as usize).max(1);
    let mut block_powers = Vec::new();
    let mut start = 0usize;
    while start + block_len <= n {
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        for i in start..start + block_len {
            sum_l += yl[i] * yl[i];
            sum_r += yr[i] * yr[i];
        }
        let z = (sum_l + sum_r) / block_len as f64;
        if z > 1e-12 {
            let lufs = -0.691 + 10.0 * z.log10();
            if lufs > -70.0 {
                block_powers.push(z);
            }
        }
        start += hop;
    }

    if block_powers.is_empty() {
        return -70.0;
    }

    // Relative gate at -10 LU below ungated mean loudness.
    let mean_abs = block_powers.iter().sum::<f64>() / block_powers.len() as f64;
    let rel_thresh_lufs = (-0.691 + 10.0 * mean_abs.log10()) - 10.0;
    let rel_thresh_z = 10.0f64.powf((rel_thresh_lufs + 0.691) / 10.0);

    let mut gated_sum = 0.0f64;
    let mut gated_cnt = 0usize;
    for &z in &block_powers {
        if z >= rel_thresh_z {
            gated_sum += z;
            gated_cnt += 1;
        }
    }
    if gated_cnt == 0 {
        return -70.0;
    }
    let final_z = gated_sum / gated_cnt as f64;
    ((-0.691 + 10.0 * final_z.log10()) as f32).max(-70.0)
}

/// Normalizes a stereo buffer in place to `target_lufs` (e.g. `-14.0` LUFS) while enforcing a
/// strict ceiling of `ceiling_dbtp` (e.g. `-1.0` dBFS) via smooth peak limiting.
///
/// Returns `(achieved_lufs, applied_gain_db)`.
pub fn normalize_stereo_to_lufs(
    l: &mut [f32],
    r: &mut [f32],
    sample_rate: f32,
    target_lufs: f32,
    ceiling_dbtp: f32,
) -> (f32, f32) {
    let n = l.len().min(r.len());
    if n == 0 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return (-70.0, 0.0);
    }
    let current = measure_integrated_lufs(l, r, sample_rate);
    if current <= -69.5 {
        return (current, 0.0);
    }

    let gain_db = (target_lufs - current).clamp(-36.0, 36.0);
    let gain_lin = 10.0f32.powf(gain_db / 20.0);
    let ceiling_lin = 10.0f32.powf(ceiling_dbtp.min(0.0) / 20.0);

    for i in 0..n {
        let sl = if l[i].is_finite() { l[i] * gain_lin } else { 0.0 };
        let sr_v = if r[i].is_finite() { r[i] * gain_lin } else { 0.0 };
        l[i] = soft_limit_ceiling(sl, ceiling_lin);
        r[i] = soft_limit_ceiling(sr_v, ceiling_lin);
    }

    let achieved = measure_integrated_lufs(l, r, sample_rate);
    (achieved, gain_db)
}

#[inline]
fn soft_limit_ceiling(x: f32, ceiling: f32) -> f32 {
    if ceiling <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    let knee = ceiling * 0.92;
    if ax <= knee {
        x
    } else {
        let head = (ceiling - knee).max(1e-6);
        let y = knee + head * ((ax - knee) / head).tanh();
        y.min(ceiling).copysign(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smpte_24_25_30_and_2997_drop_frame_roundtrip_and_formatting() {
        for fps in [
            FrameRate::Fps24,
            FrameRate::Fps25,
            FrameRate::Fps30,
            FrameRate::Fps2997Drop,
        ] {
            for &sec in &[0.0, 1.5, 59.99, 60.0, 600.0, 3661.25] {
                let tc = SmpteTimecode::from_seconds(sec, fps);
                let back = tc.to_seconds(fps);
                let frame_period = 1.0 / fps.exact_fps();
                assert!(
                    (back - sec).abs() <= frame_period + 1e-6,
                    "round-trip error at {fps:?} sec={sec}: tc={} back={back}",
                    tc.format_tc(fps)
                );
            }
        }

        // Exact formatting checks: non-drop uses ':', drop-frame uses ';'.
        let tc30 = SmpteTimecode::from_frame_count(30 * 60, FrameRate::Fps30);
        assert_eq!(tc30.format_tc(FrameRate::Fps30), "00:01:00:00");

        let tc24 = SmpteTimecode::from_frame_count(24 * 3661 + 12, FrameRate::Fps24);
        assert_eq!(tc24.format_tc(FrameRate::Fps24), "01:01:01:12");

        // SMPTE 12M 29.97 Drop-Frame boundary: frame 1799 is 00:00:59;29,
        // frame 1800 skips ;00 and ;01 to become 00:01:00;02!
        let f1799 = SmpteTimecode::from_frame_count(1799, FrameRate::Fps2997Drop);
        let f1800 = SmpteTimecode::from_frame_count(1800, FrameRate::Fps2997Drop);
        assert_eq!(f1799.format_tc(FrameRate::Fps2997Drop), "00:00:59;29");
        assert_eq!(f1800.format_tc(FrameRate::Fps2997Drop), "00:01:00;02");
        assert_eq!(f1800.to_frame_count(FrameRate::Fps2997Drop), 1800);

        // 10th minute (frame 17,982) does NOT drop: 00:10:00;00.
        let m10 = SmpteTimecode::from_frame_count(17_982, FrameRate::Fps2997Drop);
        assert_eq!(m10.format_tc(FrameRate::Fps2997Drop), "00:10:00;00");
        assert_eq!(m10.to_frame_count(FrameRate::Fps2997Drop), 17_982);
    }

    #[test]
    fn broadcast_lufs_normalization_hits_minus14_lufs_and_respects_ceiling() {
        let sr = 48_000.0f32;
        let n = (sr * 1.5) as usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        for i in 0..n {
            let t = i as f32 / sr;
            // Quiet -26 dBFS stereo test tone.
            l[i] = 0.05 * (2.0 * std::f32::consts::PI * 1000.0 * t).sin();
            r[i] = 0.05 * (2.0 * std::f32::consts::PI * 997.0 * t).sin();
        }

        let before = measure_integrated_lufs(&l, &r, sr);
        assert!(before < -22.0, "expected quiet input, got {before:.2} LUFS");

        let (achieved, gain_db) = normalize_stereo_to_lufs(&mut l, &mut r, sr, -14.0, -1.0);
        assert!(gain_db > 5.0);
        assert!(
            (achieved - (-14.0)).abs() <= 0.5,
            "expected -14.0 LUFS ± 0.5 dB, got {achieved:.2} LUFS"
        );

        let ceiling_lin = 10.0f32.powf(-1.0 / 20.0);
        let peak = l
            .iter()
            .chain(r.iter())
            .map(|s| {
                assert!(s.is_finite());
                s.abs()
            })
            .fold(0.0f32, f32::max);
        assert!(
            peak <= ceiling_lin + 1e-5,
            "peak {peak:.5} exceeded -1.0 dBFS ceiling ({ceiling_lin:.5})"
        );

        // Silent buffer stays silent without NaN.
        let mut sl = vec![0.0f32; 4096];
        let mut sr_buf = vec![0.0f32; 4096];
        let (silent_lufs, silent_gain) = normalize_stereo_to_lufs(&mut sl, &mut sr_buf, sr, -14.0, -1.0);
        assert_eq!(silent_lufs, -70.0);
        assert_eq!(silent_gain, 0.0);
    }
}
