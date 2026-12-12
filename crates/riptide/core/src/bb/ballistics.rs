// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/Ballistics.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later). Thanks Jatin!
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct BallisticCoeffs {
    pub a1: f32,
    pub b0: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ballistics {
    pub attack_coeffs: BallisticCoeffs,
    pub release_coeffs: BallisticCoeffs,
    pub neg_sample_rate_inv: f32,
    pub z_l: f32,
    pub z_r: f32,
}

impl Ballistics {
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.neg_sample_rate_inv = -1.0 / sample_rate;
    }
    pub fn set_attack(&mut self, time_seconds: f32) {
        let a1 = (self.neg_sample_rate_inv / time_seconds).exp();
        self.attack_coeffs = BallisticCoeffs { a1, b0: 1.0 - a1 };
    }
    pub fn set_release(&mut self, time_seconds: f32) {
        let a1 = (self.neg_sample_rate_inv / time_seconds).exp();
        self.release_coeffs = BallisticCoeffs { a1, b0: 1.0 - a1 };
    }

    /// Mono: returns the new level.
    #[inline]
    pub fn process_sample(&mut self, abs_x: f32) -> f32 {
        let b0 = if abs_x > self.z_l {
            self.attack_coeffs.b0
        } else {
            self.release_coeffs.b0
        };
        self.z_l += b0 * (abs_x - self.z_l);
        self.z_l
    }

    /// Stereo: returns `(resL, resR)`.
    #[inline]
    pub fn process_sample_stereo(&mut self, abs_x_l: f32, abs_x_r: f32) -> (f32, f32) {
        let b0_l = if abs_x_l > self.z_l {
            self.attack_coeffs.b0
        } else {
            self.release_coeffs.b0
        };
        let b0_r = if abs_x_r > self.z_r {
            self.attack_coeffs.b0
        } else {
            self.release_coeffs.b0
        };
        self.z_l += b0_l * (abs_x_l - self.z_l);
        self.z_r += b0_r * (abs_x_r - self.z_r);
        (self.z_l, self.z_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attack_release() {
        let mut b = Ballistics::default();
        b.set_sample_rate(48000.0);
        b.set_attack(0.001);
        b.set_release(0.1);
        let mut r = 0.0;
        for _ in 0..4800 {
            r = b.process_sample(1.0);
        }
        assert!((r - 1.0).abs() < 1e-4);
        let r2 = b.process_sample(0.0);
        assert!(r2 > 0.99 && r2 < 1.0);
        let (l, rr) = b.process_sample_stereo(0.0, 1.0);
        assert!(l < r2 && rr > 0.0 && rr.is_finite());
    }
}
