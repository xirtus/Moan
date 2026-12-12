// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/FollowSlewAndSmooth.h` (Copyright 2019-2026 Paul Walker and
//! the Surge Synth Team, GPL-3.0-or-later): `LowPassEnvelopeFollower`, `SlewLimiter`,
//! `RunningAverage`.
#[allow(unused_imports)]
use crate::util::*;
use alloc::vec::Vec;

/// An LPF on the abs of the signal; equivalent roughly to the BogAudio PucketEnvelopeFollower
#[derive(Clone, Copy, Debug)]
pub struct LowPassEnvelopeFollower {
    pub yp: [f32; 2],
    pub xp: [f32; 2],
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub xc: [f32; 3],
    pub yc: [f32; 3],
}

impl Default for LowPassEnvelopeFollower {
    fn default() -> Self {
        Self::new()
    }
}

impl LowPassEnvelopeFollower {
    pub fn new() -> Self {
        let mut r = Self {
            yp: [0.0; 2],
            xp: [0.0; 2],
            a: [1.0, 0.0, 0.0],
            b: [1.0, 0.0, 0.0],
            xc: [0.0; 3],
            yc: [0.0; 3],
        };
        r.reset();
        r
    }

    pub fn set_sensitivity01(&mut self, sens01: f32, sample_rate: f32) {
        const MAX_CUTOFF: f32 = 10000.0;
        const MIN_CUTOFF: f32 = 100.0;
        let s01 = if sens01 < 0.0 {
            0.0
        } else if 1.0 < sens01 {
            1.0
        } else {
            sens01
        };
        let co = (MAX_CUTOFF - MIN_CUTOFF) * s01 + MIN_CUTOFF;

        // todo - setup coefficients here
        const Q: f32 = 0.001;
        let omega = 2.0 * core::f64::consts::PI * co as f64 / sample_rate as f64;
        let alpha = F64Ext::sin(omega) / (2.0 * Q as f64);
        let cosw = F64Ext::cos(omega);

        self.a[0] = (1.0 + alpha) as f32;
        self.a[1] = (-2.0 * cosw) as f32;
        self.a[2] = (1.0 - alpha) as f32;
        self.b[0] = ((1.0 - cosw) / 2.0) as f32;
        self.b[1] = 2.0 * self.b[0];
        self.b[2] = self.b[0];
        self.reset_coeff();
    }

    pub fn reset(&mut self) {
        self.a = [1.0, 0.0, 0.0];
        self.b = [1.0, 0.0, 0.0];
        self.yp = [0.0; 2];
        self.xp = [0.0; 2];
        self.reset_coeff();
    }

    pub fn reset_coeff(&mut self) {
        let oa0 = 1.0 / self.a[0] as f64;
        self.xc[0] = (self.b[0] as f64 * oa0) as f32;
        self.xc[1] = (self.b[1] as f64 * oa0) as f32;
        self.xc[2] = (self.b[2] as f64 * oa0) as f32;

        self.yc[0] = 0.0;
        self.yc[1] = (-self.a[1] as f64 * oa0) as f32;
        self.yc[2] = (-self.a[2] as f64 * oa0) as f32;
    }

    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let x = x.abs();
        let r = self.xc[0] * x
            + self.xc[1] * self.xp[0]
            + self.xc[2] * self.xp[1]
            + self.yc[1] * self.yp[0]
            + self.yc[2] * self.yp[1];

        self.yp[1] = self.yp[0];
        self.yp[0] = r;
        self.xp[1] = self.xp[0];
        self.xp[0] = x;
        r
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SlewLimiter {
    pub delta: f32,
    pub last: f32,
}

impl SlewLimiter {
    pub fn set_params(&mut self, ms: f32, range: f32, sample_rate: f32) {
        self.delta = range / ((ms / 1000.0) * sample_rate);
    }
    pub fn set_last(&mut self, l: f32) {
        self.last = l;
    }
    pub fn reset(&mut self) {
        self.set_last(0.0);
    }
    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let mut res = x;
        if x > self.last {
            let a = self.last + self.delta;
            res = if x < a { x } else { a }; // std::min(a, x)
        } else if x < self.last {
            let a = self.last - self.delta;
            res = if a < x { x } else { a }; // std::max(a, x)
        }
        self.last = res;
        res
    }
}

/// A boxcar running average over a ring of `n_points` (the C++ version borrows the storage; here
/// it is owned).
#[derive(Clone, Debug)]
pub struct RunningAverage {
    pub storage: Vec<f32>,
    pub n_points: usize,
    pub head: usize,
    pub tail: usize,
    pub avg: f32,
    pub one_over_n: f32,
}

impl Default for RunningAverage {
    fn default() -> Self {
        Self {
            storage: Vec::new(),
            n_points: 0,
            head: 0,
            tail: 0,
            avg: 0.0,
            one_over_n: 1.0,
        }
    }
}

impl RunningAverage {
    /// Takes `s` as the ring storage (its contents are used as-is, as upstream).
    pub fn set_storage(&mut self, s: Vec<f32>) {
        self.reset();
        self.n_points = s.len();
        self.storage = s;
        self.one_over_n = (1.0 / (self.n_points as f64 - 1.0)) as f32;
    }
    /// Convenience: allocate zeroed storage of `np` points.
    pub fn set_storage_size(&mut self, np: usize) {
        self.set_storage(alloc::vec![0.0; np]);
    }

    pub fn reset(&mut self) {
        self.storage.fill(0.0);
        self.head = 0;
        self.tail = 1;
        self.avg = 0.0;
    }

    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        self.storage[self.head] = x;
        self.avg += (self.storage[self.head] - self.storage[self.tail]) * self.one_over_n;
        self.head += 1;
        if self.head >= self.n_points {
            self.head = 0;
        }
        self.tail += 1;
        if self.tail >= self.n_points {
            self.tail = 0;
        }
        self.avg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follower_tracks_abs() {
        let mut f = LowPassEnvelopeFollower::new();
        f.set_sensitivity01(0.5, 48000.0);
        let mut r = 0.0;
        for i in 0..48000 {
            r = f.step(if i % 2 == 0 { 0.5 } else { -0.5 });
            assert!(r.is_finite());
        }
        assert!((r - 0.5).abs() < 0.05, "{r}");
    }
    #[test]
    fn slew() {
        let mut s = SlewLimiter::default();
        s.set_params(10.0, 1.0, 1000.0);
        assert!((s.step(1.0) - 0.1).abs() < 1e-6);
        for _ in 0..20 {
            s.step(1.0);
        }
        assert_eq!(s.last, 1.0);
        assert!((s.step(-1.0) - 0.9).abs() < 1e-6);
    }
    #[test]
    fn running_avg() {
        let mut r = RunningAverage::default();
        r.set_storage_size(11);
        let mut a = 0.0;
        for _ in 0..100 {
            a = r.step(2.0);
        }
        assert!((a - 2.0).abs() < 1e-4, "{a}");
    }
}
