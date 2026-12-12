// SPDX-License-Identifier: GPL-3.0-or-later
//! Real FFT with Rack `dsp::RealFFT` ordering and scaling ("canonical" order:
//! `[F(0), F(n/2), re F(1), im F(1), ...]`; `irfft(rfft(x)) = n * x`). Computed in f64 with an
//! in-place radix-2 transform, so results match pffft to float precision, not bit for bit.

use alloc::vec;
use alloc::vec::Vec;

pub struct RealFft {
    n: usize,
    re: Vec<f64>,
    im: Vec<f64>,
    tw: Vec<(f64, f64)>,
}

impl RealFft {
    /// `n` must be a power of two.
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 2);
        let tw = (0..n / 2)
            .map(|k| {
                let a = -2.0 * core::f64::consts::PI * k as f64 / n as f64;
                (libm::cos(a), libm::sin(a))
            })
            .collect();
        RealFft { n, re: vec![0.0; n], im: vec![0.0; n], tw }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    fn transform(&mut self, inverse: bool) {
        let n = self.n;
        let (re, im) = (&mut self.re, &mut self.im);
        let mut j = 0usize;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for i in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (c, s) = self.tw[k * step];
                    let s = if inverse { -s } else { s };
                    let (a, b) = (i + k, i + k + len / 2);
                    let vr = re[b] * c - im[b] * s;
                    let vi = re[b] * s + im[b] * c;
                    re[b] = re[a] - vr;
                    im[b] = im[a] - vi;
                    re[a] += vr;
                    im[a] += vi;
                }
            }
            len <<= 1;
        }
    }

    /// `input`: n samples. `output`: n values in canonical order.
    pub fn rfft(&mut self, input: &[f32], output: &mut [f32]) {
        let n = self.n;
        for i in 0..n {
            self.re[i] = input[i] as f64;
            self.im[i] = 0.0;
        }
        self.transform(false);
        output[0] = self.re[0] as f32;
        output[1] = self.re[n / 2] as f32;
        for k in 1..n / 2 {
            output[2 * k] = self.re[k] as f32;
            output[2 * k + 1] = self.im[k] as f32;
        }
    }

    /// `input`: n values in canonical order. `output`: n samples, scaled by n.
    pub fn irfft(&mut self, input: &[f32], output: &mut [f32]) {
        let n = self.n;
        self.re[0] = input[0] as f64;
        self.im[0] = 0.0;
        self.re[n / 2] = input[1] as f64;
        self.im[n / 2] = 0.0;
        for k in 1..n / 2 {
            self.re[k] = input[2 * k] as f64;
            self.im[k] = input[2 * k + 1] as f64;
            self.re[n - k] = self.re[k];
            self.im[n - k] = -self.im[k];
        }
        self.transform(true);
        for i in 0..n {
            output[i] = self.re[i] as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut f = RealFft::new(64);
        let x: Vec<f32> = (0..64).map(|i| libm::sinf(i as f32 * 0.37) + 0.1 * i as f32).collect();
        let mut y = vec![0.0; 64];
        let mut z = vec![0.0; 64];
        f.rfft(&x, &mut y);
        f.irfft(&y, &mut z);
        for i in 0..64 {
            assert!((z[i] / 64.0 - x[i]).abs() < 1e-5);
        }
    }
}
