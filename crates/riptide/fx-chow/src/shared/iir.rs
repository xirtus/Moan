// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/chowdsp_IIR.h`, `Shelf.h` and `BilinearUtils.h` (Surge XT,
//! GPL-3.0-or-later; Jatin Chowdhury).
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `IIRFilter<order, float>`: Transposed Direct Form II
/// (<https://ccrma.stanford.edu/~jos/fp/Transposed_Direct_Forms.html>).
#[derive(Clone, Copy, Debug)]
pub struct IirFilter<const N1: usize> {
    pub a: [f32; N1],
    pub b: [f32; N1],
    pub z: [f32; N1],
}

impl<const N1: usize> Default for IirFilter<N1> {
    fn default() -> Self {
        IirFilter {
            a: [0.0; N1],
            b: [0.0; N1],
            z: [0.0; N1],
        }
    }
}

impl<const N1: usize> IirFilter<N1> {
    const ORDER: usize = N1 - 1;

    /// Reset filter state.
    pub fn reset(&mut self) {
        self.z = [0.0; N1];
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let order = Self::ORDER;
        let y = self.z[1] + x * self.b[0];
        if order == 2 {
            self.z[1] = self.z[2] + x * self.b[1] - y * self.a[1];
        } else if order > 2 {
            for i in 1..order {
                self.z[i] = self.z[i + 1] + x * self.b[i] - y * self.a[i];
            }
        }
        self.z[order] = x * self.b[order] - y * self.a[order];
        y
    }

    pub fn process_block(&mut self, block: &mut [f32]) {
        for x in block.iter_mut() {
            *x = self.process_sample(*x);
        }
    }

    pub fn set_coefs(&mut self, b: &[f32; N1], a: &[f32; N1]) {
        self.b = *b;
        self.a = *a;
    }
}

/// `Bilinear::BilinearTransform<float, 2>` (first order).
#[inline]
pub fn bilinear_1st(b: &mut [f32; 2], a: &mut [f32; 2], bs: &[f32; 2], as_: &[f32; 2], k: f32) {
    let a0 = as_[0] * k + as_[1];
    b[0] = (bs[0] * k + bs[1]) / a0;
    b[1] = (-bs[0] * k + bs[1]) / a0;
    a[0] = 1.0;
    a[1] = (-as_[0] * k + as_[1]) / a0;
}

/// `Bilinear::BilinearTransform<float, 3>` (second order).
#[inline]
pub fn bilinear_2nd(b: &mut [f32; 3], a: &mut [f32; 3], bs: &[f32; 3], as_: &[f32; 3], k: f32) {
    let ksq = k * k;
    let a0 = as_[0] * ksq + as_[1] * k + as_[2];
    a[0] = 1.0;
    a[1] = 2.0 * (as_[2] - as_[0] * ksq) / a0;
    a[2] = (as_[0] * ksq - as_[1] * k + as_[2]) / a0;
    b[0] = (bs[0] * ksq + bs[1] * k + bs[2]) / a0;
    b[1] = 2.0 * (bs[2] - bs[0] * ksq) / a0;
    b[2] = (bs[0] * ksq - bs[1] * k + bs[2]) / a0;
}

/// `Bilinear::calcPoleFreq`.
pub fn calc_pole_freq(a: f32, b: f32, c: f32) -> f32 {
    let radicand = b * b - 4.0 * a * c;
    if radicand >= 0.0 {
        return 0.0;
    }
    (-radicand).sqrt() / (2.0 * a)
}

/// `ShelfFilter<float>`: first-order shelf with a set gain at DC, a set gain at high
/// frequencies and a transition frequency (Abel and Berners, dsp4dae, p. 249).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShelfFilter {
    pub iir: IirFilter<2>,
}

impl ShelfFilter {
    pub fn reset(&mut self) {
        self.iir.reset();
    }

    pub fn calc_coefs(&mut self, low_gain: f32, high_gain: f32, fc: f32, fs: f32) {
        // reduce to simple gain element
        if low_gain == high_gain {
            self.iir.b[0] = low_gain;
            self.iir.b[1] = 0.0;
            self.iir.a[0] = 1.0;
            self.iir.a[1] = 0.0;
            return;
        }
        let rho = (high_gain / low_gain).sqrt();
        // (T)1 / std::tan(M_PI * fc / fs): double arithmetic, narrowed when passed as K
        let k = (1.0f64 / (core::f64::consts::PI * fc as f64 / fs as f64).tan()) as f32;
        let bs = [high_gain / rho, low_gain];
        let as_ = [1.0 / rho, 1.0];
        bilinear_1st(&mut self.iir.b, &mut self.iir.a, &bs, &as_, k);
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        self.iir.process_sample(x)
    }

    pub fn process_block(&mut self, block: &mut [f32]) {
        self.iir.process_block(block)
    }
}
