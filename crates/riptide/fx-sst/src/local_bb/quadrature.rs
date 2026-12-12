// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/QuadratureOscillators.h::SurgeQuadrOsc<float>` (Copyright
//! 2019-2026 Paul Walker and the Surge Synth Team; originally Surge, Vember Audio),
//! GPL-3.0-or-later. TODO(dedupe): move to core::bb.
#[allow(unused_imports)]
use symp_riptide_core::util::*;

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
    pub fn new() -> Self {
        SurgeQuadrOsc {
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
        // `double n = 1 / sqrt(r * r + i * i)` with float sqrt
        let n = (1.0f32 / (self.r * self.r + self.i * self.i).sqrt()) as f64;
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
