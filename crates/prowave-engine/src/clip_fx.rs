//! Non-destructive Clip Gain & Curved Fade Engine.
//!
//! Applies per-clip base gain, piecewise dB automation breakpoints ([`ClipGainPoint`]), and
//! curved fade-in / fade-out ramps ([`FadeCurve`]) in-place on stereo audio buffers with
//! strictly zero heap allocations on the audio thread.

use std::f32::consts::FRAC_PI_2;

/// Fade-in / fade-out curve shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadeCurve {
    /// Straight linear amplitude ramp.
    Linear,
    /// Constant-power sine/cosine curve (`fade_in^2 + fade_out^2 == 1.0`).
    #[default]
    EqualPower,
    /// Concave cubic curve (slow initial rise / fast initial drop).
    Exponential,
    /// Convex cubic curve (fast initial rise / gentle initial drop).
    Logarithmic,
}

impl FadeCurve {
    /// Evaluates a fade-in multiplier in `0.0..=1.0` for normalized progress `t` in `0.0..=1.0`.
    #[inline]
    pub fn eval_in(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * FRAC_PI_2).sin(),
            Self::Exponential => t * t * t,
            Self::Logarithmic => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
        }
    }

    /// Evaluates a fade-out multiplier in `0.0..=1.0` for normalized progress `t` in `0.0..=1.0`
    /// (`t = 0.0` returns `1.0`, `t = 1.0` returns `0.0`).
    #[inline]
    pub fn eval_out(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - t,
            Self::EqualPower => (t * FRAC_PI_2).cos(),
            Self::Exponential => {
                let u = 1.0 - t;
                u * u * u
            }
            Self::Logarithmic => 1.0 - t * t * t,
        }
    }
}

/// A single piecewise clip-gain automation breakpoint (sample offset relative to clip start).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipGainPoint {
    pub sample: usize,
    pub gain_db: f32,
}

impl ClipGainPoint {
    #[inline]
    pub const fn new(sample: usize, gain_db: f32) -> Self {
        Self { sample, gain_db }
    }
}

/// Non-destructive clip-level gain, curved fades, and piecewise clip-gain automation envelope.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipEnvelope {
    pub base_gain_db: f32,
    pub fade_in_samples: usize,
    pub fade_in_curve: FadeCurve,
    pub fade_out_samples: usize,
    pub fade_out_curve: FadeCurve,
    /// Breakpoints ordered by ascending `sample` offset.
    pub points: Vec<ClipGainPoint>,
}

impl Default for ClipEnvelope {
    fn default() -> Self {
        Self {
            base_gain_db: 0.0,
            fade_in_samples: 0,
            fade_in_curve: FadeCurve::EqualPower,
            fade_out_samples: 0,
            fade_out_curve: FadeCurve::EqualPower,
            points: Vec::new(),
        }
    }
}

impl ClipEnvelope {
    /// Returns a neutral (unity-gain, no fades, no breakpoints) envelope.
    pub fn neutral() -> Self {
        Self::default()
    }

    /// Returns `true` if this envelope leaves audio completely unchanged.
    #[inline]
    pub fn is_neutral(&self) -> bool {
        self.base_gain_db == 0.0
            && self.fade_in_samples == 0
            && self.fade_out_samples == 0
            && self.points.is_empty()
    }

    /// Inserts a clip-gain breakpoint while keeping `points` sorted by `sample`.
    /// (Call from UI/control thread only — allocates if `points` grows.)
    pub fn insert_point(&mut self, sample: usize, gain_db: f32) {
        let idx = self.points.partition_point(|p| p.sample < sample);
        if let Some(existing) = self.points.get_mut(idx) {
            if existing.sample == sample {
                existing.gain_db = gain_db;
                return;
            }
        }
        self.points.insert(idx, ClipGainPoint { sample, gain_db });
    }

    /// Evaluates the combined linear amplitude multiplier at clip-relative `sample`.
    #[inline]
    pub fn gain_at(&self, sample: usize, total_clip_samples: usize) -> f32 {
        let mut db = if self.base_gain_db.is_finite() {
            self.base_gain_db
        } else {
            0.0
        };
        if !self.points.is_empty() {
            db += eval_points_db(&self.points, sample);
        }
        let mut gain = db_to_linear(db);
        gain *= self.fade_multiplier(sample, total_clip_samples);
        gain
    }

    /// Applies base gain, piecewise dB breakpoints, and fade-in / fade-out curves in place
    /// across stereo buffers `left` and `right` starting at clip-relative `start_sample`.
    ///
    /// Strictly zero heap allocations (audio-thread safe).
    pub fn apply_in_place(
        &self,
        start_sample: usize,
        total_clip_samples: usize,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let frames = left.len().min(right.len());
        if frames == 0 || self.is_neutral() {
            return;
        }

        let base_db = if self.base_gain_db.is_finite() {
            self.base_gain_db
        } else {
            0.0
        };
        let pts = &self.points;
        let has_pts = !pts.is_empty();
        // Start segment cursor at the rightmost point with `sample <= start_sample`.
        let mut seg = if has_pts {
            pts.partition_point(|p| p.sample <= start_sample)
                .saturating_sub(1)
        } else {
            0
        };

        for i in 0..frames {
            let pos = start_sample.saturating_add(i);
            let mut db = base_db;
            if has_pts {
                while seg + 1 < pts.len() && pts[seg + 1].sample <= pos {
                    seg += 1;
                }
                db += eval_points_from_cursor(pts, seg, pos);
            }
            let gain = db_to_linear(db) * self.fade_multiplier(pos, total_clip_samples);
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    #[inline]
    fn fade_multiplier(&self, sample: usize, total_clip_samples: usize) -> f32 {
        let mut mult = 1.0_f32;
        if self.fade_in_samples > 0 && sample < self.fade_in_samples {
            let t = sample as f32 / self.fade_in_samples as f32;
            mult *= self.fade_in_curve.eval_in(t);
        }
        if self.fade_out_samples > 0 && total_clip_samples > 0 {
            let fade_start = total_clip_samples.saturating_sub(self.fade_out_samples);
            if sample >= total_clip_samples {
                mult = 0.0;
            } else if sample >= fade_start {
                let t = (sample - fade_start) as f32 / self.fade_out_samples as f32;
                mult *= self.fade_out_curve.eval_out(t);
            }
        }
        mult
    }
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= -96.0 {
        return 0.0;
    }
    if db == 0.0 {
        return 1.0;
    }
    10.0_f32.powf(db.clamp(-96.0, 36.0) * 0.05)
}

#[inline]
fn eval_points_db(points: &[ClipGainPoint], sample: usize) -> f32 {
    if points.is_empty() {
        return 0.0;
    }
    let seg = points
        .partition_point(|p| p.sample <= sample)
        .saturating_sub(1);
    eval_points_from_cursor(points, seg, sample)
}

#[inline]
fn eval_points_from_cursor(points: &[ClipGainPoint], seg: usize, sample: usize) -> f32 {
    let p0 = points[seg];
    if sample <= p0.sample || seg + 1 >= points.len() {
        return if p0.gain_db.is_finite() { p0.gain_db } else { 0.0 };
    }
    let p1 = points[seg + 1];
    let span = p1.sample.saturating_sub(p0.sample);
    if span == 0 {
        return if p1.gain_db.is_finite() { p1.gain_db } else { 0.0 };
    }
    let frac = (sample - p0.sample) as f32 / span as f32;
    let g0 = if p0.gain_db.is_finite() { p0.gain_db } else { 0.0 };
    let g1 = if p1.gain_db.is_finite() { p1.gain_db } else { 0.0 };
    g0 + frac * (g1 - g0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_envelope_is_bit_identical() {
        let env = ClipEnvelope::neutral();
        assert!(env.is_neutral());
        let orig_l: Vec<f32> = (0..512).map(|i| ((i as f32) * 0.07).sin() * 0.8).collect();
        let orig_r: Vec<f32> = (0..512).map(|i| ((i as f32) * 0.11).cos() * 0.6).collect();
        let mut l = orig_l.clone();
        let mut r = orig_r.clone();
        env.apply_in_place(0, 512, &mut l, &mut r);
        assert_eq!(l, orig_l);
        assert_eq!(r, orig_r);
    }

    #[test]
    fn equal_power_crossfade_sums_to_unity_within_1e5() {
        for i in 0..=1000 {
            let t = i as f32 / 1000.0;
            let f_in = FadeCurve::EqualPower.eval_in(t);
            let f_out = FadeCurve::EqualPower.eval_out(t);
            let power = f_in * f_in + f_out * f_out;
            assert!(
                (power - 1.0).abs() < 1e-5,
                "EqualPower sum mismatch at t={t}: {power}"
            );
        }

        // All fade curves start at 0 -> 1 on fade-in and 1 -> 0 on fade-out monotonically.
        for curve in [
            FadeCurve::Linear,
            FadeCurve::EqualPower,
            FadeCurve::Exponential,
            FadeCurve::Logarithmic,
        ] {
            assert!(curve.eval_in(0.0).abs() < 1e-6);
            assert!((curve.eval_in(1.0) - 1.0).abs() < 1e-6);
            assert!((curve.eval_out(0.0) - 1.0).abs() < 1e-6);
            assert!(curve.eval_out(1.0).abs() < 1e-6);
            let mut prev_in = -1.0_f32;
            let mut prev_out = 2.0_f32;
            for i in 0..=100 {
                let t = i as f32 / 100.0;
                let vi = curve.eval_in(t);
                let vo = curve.eval_out(t);
                assert!(vi >= prev_in - 1e-6);
                assert!(vo <= prev_out + 1e-6);
                prev_in = vi;
                prev_out = vo;
            }
        }
    }

    #[test]
    fn piecewise_clip_gain_tracks_minus6_to_plus6_db_across_chunk_boundaries() {
        let total = 1024usize;
        let mut env = ClipEnvelope {
            base_gain_db: 0.0,
            fade_in_samples: 0,
            fade_in_curve: FadeCurve::Linear,
            fade_out_samples: 0,
            fade_out_curve: FadeCurve::Linear,
            points: Vec::new(),
        };
        env.insert_point(0, -6.0);
        env.insert_point(total - 1, 6.0);

        // Single-shot reference.
        let mut ref_l = vec![0.5_f32; total];
        let mut ref_r = vec![-0.5_f32; total];
        env.apply_in_place(0, total, &mut ref_l, &mut ref_r);

        // Chunked (64-sample blocks) must match single-shot bit-identically.
        let mut chunk_l = vec![0.5_f32; total];
        let mut chunk_r = vec![-0.5_f32; total];
        for start in (0..total).step_by(64) {
            let end = (start + 64).min(total);
            env.apply_in_place(start, total, &mut chunk_l[start..end], &mut chunk_r[start..end]);
        }
        assert_eq!(chunk_l, ref_l);
        assert_eq!(chunk_r, ref_r);

        // Verify exact dB endpoints and midpoint (0 dB).
        let g_start = chunk_l[0] / 0.5;
        let g_mid = chunk_l[total / 2] / 0.5;
        let g_end = chunk_l[total - 1] / 0.5;
        assert!((20.0 * g_start.log10() - (-6.0)).abs() < 1e-3);
        assert!((20.0 * g_mid.log10()).abs() < 0.02);
        assert!((20.0 * g_end.log10() - 6.0).abs() < 1e-3);
    }

    #[test]
    fn apply_in_place_is_strictly_zero_alloc() {
        let total = 2048usize;
        let env = ClipEnvelope {
            base_gain_db: -1.5,
            fade_in_samples: 256,
            fade_in_curve: FadeCurve::EqualPower,
            fade_out_samples: 256,
            fade_out_curve: FadeCurve::Exponential,
            points: vec![
                ClipGainPoint::new(0, -6.0),
                ClipGainPoint::new(1024, 3.0),
                ClipGainPoint::new(2047, -2.0),
            ],
        };
        let mut l = vec![0.4_f32; 256];
        let mut r = vec![-0.4_f32; 256];

        assert_no_alloc::assert_no_alloc(|| {
            for blk in 0..8 {
                l.fill(0.4);
                r.fill(-0.4);
                env.apply_in_place(blk * 256, total, &mut l, &mut r);
            }
        });
        assert!(l.iter().chain(r.iter()).all(|s| s.is_finite()));
    }
}
