// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/QuadratureOscillators.h` (`SurgeQuadrOsc`,
//! `QuadratureOscillator`). Copyright the Surge Synth Team; Vember Audio (pre-2018).
// TODO(dedupe): move to core::bb

#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// Magic-circle complex rotator (`SurgeQuadrOsc<float>`).
#[derive(Clone, Copy, Debug)]
pub struct SurgeQuadrOsc {
    pub r: f32,
    pub i: f32,
    dr: f32,
    di: f32,
}

impl Default for SurgeQuadrOsc {
    fn default() -> Self {
        Self::new()
    }
}

impl SurgeQuadrOsc {
    pub const fn new() -> Self {
        Self {
            r: 0.0,
            i: -1.0,
            dr: 0.0,
            di: 0.0,
        }
    }
    #[inline]
    pub fn set_rate(&mut self, w: f32) {
        self.dr = w.cos();
        self.di = w.sin();
        let n = (1.0 / (self.r * self.r + self.i * self.i).sqrt()) as f64;
        self.r = (self.r as f64 * n) as f32;
        self.i = (self.i as f64 * n) as f32;
    }
    #[inline]
    pub fn set_phase(&mut self, w: f32) {
        self.r = w.sin();
        self.i = -w.cos();
    }
    #[inline]
    pub fn process(&mut self) {
        let lr = self.r;
        let li = self.i;
        self.r = self.dr * lr - self.di * li;
        self.i = self.dr * li + self.di * lr;
    }
}

/// Vicanek recurrence oscillator (`QuadratureOscillator<float>`), without the block-lerp API.
#[derive(Clone, Copy, Debug)]
pub struct QuadratureOscillator {
    /// cos
    pub u: f32,
    /// sin
    pub v: f32,
    pub k1: f32,
    pub k2: f32,
}

impl Default for QuadratureOscillator {
    fn default() -> Self {
        Self {
            u: 1.0,
            v: 0.0,
            k1: 0.0,
            k2: 0.0,
        }
    }
}

impl QuadratureOscillator {
    #[inline]
    pub fn set_rate(&mut self, omega: f32) {
        self.k1 = (omega * 0.5).tan();
        self.k2 = omega.sin();
    }
    #[inline]
    pub fn step(&mut self) {
        let w = self.u - self.k1 * self.v;
        self.v += self.k2 * w;
        self.u = w - self.k1 * self.v;
    }
    pub fn reset_phase(&mut self) {
        *self = Self::default();
    }
}
