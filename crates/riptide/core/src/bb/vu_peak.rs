// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/VUPeak.h` (Copyright 2019-2026 Paul Walker and the Surge Synth
//! Team, GPL-3.0-or-later).
use crate::bb::block_ops::block_abs_max;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone, Copy, Debug)]
pub struct VUPeak {
    pub sample_rate: f32,
    pub falloff: f32,
    pub vu_peak: [f32; 2],
}

impl Default for VUPeak {
    fn default() -> Self {
        Self {
            sample_rate: 0.0,
            falloff: 1.0,
            vu_peak: [0.0, 0.0],
        }
    }
}

/// `std::min(a, b)`: `(b < a) ? b : a`
#[inline]
fn std_min(a: f32, b: f32) -> f32 {
    if b < a {
        b
    } else {
        a
    }
}
/// `std::max(a, b)`: `(a < b) ? b : a`
#[inline]
fn std_max(a: f32, b: f32) -> f32 {
    if a < b {
        b
    } else {
        a
    }
}

impl VUPeak {
    pub fn new() -> Self {
        Self::default()
    }

    /// `cutoff_hz` defaults to 60 upstream.
    pub fn set_sample_rate(&mut self, sr: f32, cutoff_hz: f32) {
        self.sample_rate = sr;
        // This factor used to be hardcoded to 0.997, which thanks to some reverse engineering by
        // @selenologist was deduced to be the factor of a one pole lowpass with a ~21 Hz cutoff.
        // But this made the meters fall off at different rates depending on sample rate we're
        // running at, so we unrolled this into an equation to make the VU meters have identical
        // ballistics at any sample rate! We have also decided to make the meters less sluggish,
        // so we increased the cutoff to 60 Hz
        self.falloff =
            F64Ext::exp(-2.0 * core::f64::consts::PI * (cutoff_hz / self.sample_rate) as f64)
                as f32;
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) {
        self.vu_peak[0] = std_min(2.0, self.falloff * self.vu_peak[0]);
        self.vu_peak[1] = std_min(2.0, self.falloff * self.vu_peak[1]);
        self.vu_peak[0] = std_max(self.vu_peak[0], l.abs());
        self.vu_peak[1] = std_max(self.vu_peak[1], r.abs());
    }

    #[inline]
    pub fn process_block<const BLOCK_SIZE: usize>(&mut self, l: &[f32], r: &[f32]) {
        self.vu_peak[0] = std_min(2.0, self.falloff * self.vu_peak[0]);
        self.vu_peak[1] = std_min(2.0, self.falloff * self.vu_peak[1]);
        self.vu_peak[0] = std_max(self.vu_peak[0], block_abs_max::<BLOCK_SIZE>(l));
        self.vu_peak[1] = std_max(self.vu_peak[1], block_abs_max::<BLOCK_SIZE>(r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peak_and_fall() {
        let mut v = VUPeak::new();
        v.set_sample_rate(48000.0, 60.0);
        let l = [0.0, -0.8, 0.3, 0.0];
        let r = [0.0f32; 4];
        v.process_block::<4>(&l, &r);
        assert_eq!(v.vu_peak, [0.8, 0.0]);
        for _ in 0..48000 {
            v.process(0.0, 0.0);
        }
        assert!(v.vu_peak[0] < 1e-6);
    }
}
