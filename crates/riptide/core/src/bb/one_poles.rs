// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/OnePoles.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later): `DCBlocker`, `OnePoleLP`, `OnePoleHP`.
//!
//! The one-pole family. These are deliberately tiny, allocation-free building blocks; for
//! tunable musical filtering use sst-filters.
#[allow(unused_imports)]
use crate::util::*;

/// DCBlocker is a leaky-differentiator one-pole highpass:
///   y[n] = x[n] - x[n-1] + fac * y[n-1]
/// The default fac = 0.9993 puts the corner near 5 Hz at 48k. Use it to strip DC; for a tunable
/// highpass use OnePoleHP.
#[derive(Clone, Copy, Debug)]
pub struct DCBlocker<const BLOCKSIZE: usize> {
    pub x_n1: f32,
    pub y_n1: f32,
    pub fac: f32,
}

impl<const BLOCKSIZE: usize> Default for DCBlocker<BLOCKSIZE> {
    fn default() -> Self {
        Self::new(0.9993)
    }
}

impl<const BLOCKSIZE: usize> DCBlocker<BLOCKSIZE> {
    pub fn new(f: f32) -> Self {
        let mut r = Self {
            x_n1: 0.0,
            y_n1: 0.0,
            fac: f,
        };
        r.reset();
        r
    }
    pub fn reset(&mut self) {
        self.x_n1 = 0.0;
        self.y_n1 = 0.0;
    }
    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let dx = x - self.x_n1;
        let fv = dx + self.fac * self.y_n1;
        self.x_n1 = x;
        self.y_n1 = fv;
        fv
    }
    /// BLOCK_SIZE samples from `from` into `to`.
    #[inline]
    pub fn filter(&mut self, from: &[f32], to: &mut [f32]) {
        for i in 0..BLOCKSIZE {
            to[i] = self.step(from[i]);
        }
    }
    /// In-place variant of [`filter`](Self::filter) (upstream allows `from == to`).
    #[inline]
    pub fn filter_inplace(&mut self, buf: &mut [f32]) {
        for i in 0..BLOCKSIZE {
            buf[i] = self.step(buf[i]);
        }
    }
}

#[inline]
fn tpt_coeff(fc: f32, sample_rate: f32) -> f32 {
    // std::tan(M_PI * fc / sampleRate): double math, then narrowed
    let g = F64Ext::tan(core::f64::consts::PI * fc as f64 / sample_rate as f64);
    (g / (1.0f32 as f64 + g)) as f32
}

/// TPT (topology-preserving transform) one-pole lowpass. The bilinear prewarp
/// (g = tan(pi*fc/fs)) places the -3 dB point exactly at fc, with unity DC gain.
/// Call set_cutoff before use; reset() zeroes the state but leaves the coeff.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePoleLP {
    /// g / (1 + g)
    pub a: f32,
    /// integrator state
    pub s: f32,
}

impl OnePoleLP {
    pub fn set_cutoff(&mut self, fc: f32, sample_rate: f32) {
        self.a = tpt_coeff(fc, sample_rate);
    }
    pub fn reset(&mut self) {
        self.s = 0.0;
    }
    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let v = (x - self.s) * self.a;
        let lp = v + self.s;
        self.s = lp + v;
        lp
    }
}

/// TPT one-pole highpass: the same integrator, output is x - lowpass. -3 dB at fc, unity gain
/// well above the corner. Distinct from DCBlocker, whose corner is fixed by fac; use this when
/// the corner must track a parameter.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePoleHP {
    /// g / (1 + g)
    pub a: f32,
    /// integrator state
    pub s: f32,
}

impl OnePoleHP {
    pub fn set_cutoff(&mut self, fc: f32, sample_rate: f32) {
        self.a = tpt_coeff(fc, sample_rate);
    }
    pub fn reset(&mut self) {
        self.s = 0.0;
    }
    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let v = (x - self.s) * self.a;
        let lp = v + self.s;
        self.s = lp + v;
        x - lp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc_blocker_removes_dc() {
        let mut d = DCBlocker::<32>::default();
        let input = [0.5f32; 32];
        let mut out = [0.0f32; 32];
        for _ in 0..2000 {
            d.filter(&input, &mut out);
        }
        assert!(out[31].abs() < 1e-3, "{}", out[31]);
    }

    #[test]
    fn lp_hp_complement() {
        let mut lp = OnePoleLP::default();
        let mut hp = OnePoleHP::default();
        lp.set_cutoff(1000.0, 48000.0);
        hp.set_cutoff(1000.0, 48000.0);
        let mut y = 0.0;
        let mut h = 0.0;
        for _ in 0..10000 {
            y = lp.step(1.0);
            h = hp.step(1.0);
        }
        assert!((y - 1.0).abs() < 1e-4);
        assert!(h.abs() < 1e-4);
        // -3 dB at fc
        lp.reset();
        let w = 2.0 * core::f32::consts::PI * 1000.0 / 48000.0;
        let mut peak = 0.0f32;
        for n in 0..48000 {
            let o = lp.step((w * n as f32).sin());
            if n > 24000 {
                peak = peak.max(o.abs());
            }
        }
        assert!(
            (peak - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-2,
            "{peak}"
        );
    }
}
