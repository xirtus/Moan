// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimum-phase band-limited steps (minBLEP) and ramps (minBLAMP).
//!
//! [`MinBlep`] / [`MinBlepBuffer`] port Fundamental 2.6's tables (GPL-3.0-or-later, (c) VCV);
//! [`MinBlepGenerator`] ports Rack's older `dsp::MinBlepGenerator`, still used by many plugins.
//! Algorithm: Eli Brandt, "Hard Sync Without Aliasing" (2001).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    fn mul(self, o: C) -> C {
        C { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
}

/// Fundamental's radix-2 Cooley-Tukey FFT (n power of two).
fn fft(x: &mut [C], inverse: bool) {
    let n = x.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            x.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = if inverse { 1.0 } else { -1.0 } * 2.0 * PI / len as f64;
        let wn = C { re: libm::cos(ang), im: libm::sin(ang) };
        let mut i = 0;
        while i < n {
            let mut w = C { re: 1.0, im: 0.0 };
            for k in 0..len / 2 {
                let u = x[i + k];
                let v = x[i + k + len / 2].mul(w);
                x[i + k] = C { re: u.re + v.re, im: u.im + v.im };
                x[i + k + len / 2] = C { re: u.re - v.re, im: u.im - v.im };
                w = w.mul(wn);
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        for v in x.iter_mut() {
            v.re /= n as f64;
            v.im /= n as f64;
        }
    }
}

fn blackman_harris(p: f64) -> f64 {
    0.35875 - 0.48829 * libm::cos(2.0 * PI * p) + 0.14128 * libm::cos(4.0 * PI * p) - 0.01168 * libm::cos(6.0 * PI * p)
}

/// Fundamental 2.6 `minBlepImpulse`: step rising 0 -> 1, length `2*z*o`.
pub fn min_blep_impulse(z: usize, o: usize) -> Vec<f32> {
    let n = 2 * z * o;
    let mut x: Vec<C> = (0..n)
        .map(|i| {
            let p = i as f64 / o as f64 - z as f64;
            let s = if p == 0.0 { 1.0 } else { libm::sin(PI * p) / (PI * p) };
            C { re: s * blackman_harris(i as f64 / (n - 1) as f64), im: 0.0 }
        })
        .collect();
    fft(&mut x, false);
    for v in x.iter_mut() {
        *v = C { re: libm::log(libm::hypot(v.re, v.im)), im: 0.0 };
    }
    fft(&mut x, true);
    for v in x.iter_mut().take(n / 2).skip(1) {
        v.re *= 2.0;
        v.im *= 2.0;
    }
    for v in x.iter_mut().skip(n / 2) {
        *v = C::default();
    }
    fft(&mut x, false);
    for v in x.iter_mut() {
        let e = libm::exp(v.re);
        *v = C { re: e * libm::cos(v.im), im: e * libm::sin(v.im) };
    }
    fft(&mut x, true);
    // Upstream stores the running sum as f32, then divides it (as f64) by the f64 total.
    let mut out = vec![0.0f32; n];
    let mut total = 0.0;
    for i in 0..n {
        out[i] = total as f32;
        total += x[i].re / o as f64;
    }
    out.iter().map(|&v| (v as f64 / total) as f32).collect()
}

/// Fundamental 2.6 `MinBlep<Z, O>`: reordered minBLEP (step) and minBLAMP (ramp) tables.
pub struct MinBlep {
    z: usize,
    o: usize,
    /// `[o][2z + 4]`
    impulse: Vec<f32>,
    ramp: Vec<f32>,
}

impl MinBlep {
    pub fn new(z: usize, o: usize) -> Self {
        let n = 2 * z * o;
        let mut impulse = min_blep_impulse(z, o);
        for v in impulse.iter_mut() {
            *v -= 1.0;
        }
        let mut ramp = vec![0.0f32; n];
        let mut total = 0.0f64;
        for i in 0..n {
            ramp[i] = total as f32;
            total += (impulse[i] / o as f32) as f64;
        }
        for i in 0..n {
            ramp[i] = (ramp[i] as f64 - (i as f32 / n as f32) as f64 * total) as f32;
        }
        let w = 2 * z + 4;
        let mut ir = vec![0.0f32; o * w];
        let mut rr = vec![0.0f32; o * w];
        for oo in 0..o {
            for zz in 0..2 * z {
                ir[oo * w + zz] = impulse[zz * o + oo];
                rr[oo * w + zz] = ramp[zz * o + oo];
            }
        }
        MinBlep { z, o, impulse: ir, ramp: rr }
    }

    /// Discontinuity of `magnitude` at `0 < subsample <= 1` into `out[0..2z]`.
    #[inline]
    pub fn insert_discontinuity(&self, subsample: f32, magnitude: f32, out: &mut [f32]) {
        Self::insert(&self.impulse, self.z, self.o, subsample, magnitude, out);
    }
    #[inline]
    pub fn insert_slope_discontinuity(&self, subsample: f32, magnitude: f32, out: &mut [f32]) {
        Self::insert(&self.ramp, self.z, self.o, subsample, magnitude, out);
    }
    fn insert(table: &[f32], z: usize, o: usize, subsample: f32, magnitude: f32, out: &mut [f32]) {
        if !(0.0 < subsample && subsample <= 1.0) {
            return;
        }
        let w = 2 * z + 4;
        let mut t = (1.0 - subsample) * o as f32;
        let mut oi = t as usize;
        t -= oi as f32;
        if oi >= o {
            // (1 - subsample) rounded to 1.0: upstream reads past its table here.
            oi = o - 1;
            t = 1.0;
        }
        let o2 = (oi + 1) % o;
        let zoff = (oi + 1) / o;
        for zz in 0..2 * z {
            let y1 = table[oi * w + zz];
            let y2 = table[o2 * w + zz + zoff];
            out[zz] += (y1 + t * (y2 - y1)) * magnitude;
        }
    }
}

/// Fundamental 2.6 `MinBlepBuffer<N>`: lets a generator write up to N future samples.
#[derive(Clone, Debug)]
pub struct MinBlepBuffer {
    n: usize,
    buf: Box<[f32]>,
    index: usize,
}

impl MinBlepBuffer {
    pub fn new(n: usize) -> Self {
        MinBlepBuffer { n, buf: vec![0.0; 2 * n].into_boxed_slice(), index: 0 }
    }
    #[inline]
    pub fn start_data(&mut self) -> &mut [f32] {
        &mut self.buf[self.index..]
    }
    #[inline]
    pub fn shift(&mut self) -> f32 {
        let v = self.buf[self.index];
        self.index += 1;
        if self.index >= self.n {
            let n = self.n;
            self.buf.copy_within(n..2 * n, 0);
            for x in &mut self.buf[n..] {
                *x = 0.0;
            }
            self.index = 0;
        }
        v
    }
}

/// Rack `minBlepImpulse` (the pffft cepstrum variant used by `MinBlepGenerator`), length `2*z*o`.
pub fn rack_min_blep_impulse(z: usize, o: usize) -> Vec<f32> {
    if z == 16 && o == 16 {
        return crate::dsp::minblep_tables::RACK_MINBLEP_16_16.iter().map(|&b| f32::from_bits(b)).collect();
    }
    if z == 16 && o == 32 {
        return crate::dsp::minblep_tables::RACK_MINBLEP_16_32.iter().map(|&b| f32::from_bits(b)).collect();
    }
    let n = 2 * z * o;
    let mut x: Vec<C> = (0..n)
        .map(|i| {
            let p = crate::dsp::rescale(i as f32, 0.0, (n - 1) as f32, -(z as f32), z as f32);
            C { re: crate::dsp::sinc(p) as f64, im: 0.0 }
        })
        .collect();
    // Rack's blackmanHarrisWindow(x, n): a0 - a1 cos(2 pi i/(n-1)) + ...
    for (i, v) in x.iter_mut().enumerate() {
        v.re *= blackman_harris(i as f64 / (n - 1) as f64);
    }
    // Real cepstrum: log |X|, keep the real part only (pffft packs bins 0..n/2).
    fft(&mut x, false);
    for k in 0..n {
        let m = if k <= n / 2 { libm::hypot(x[k].re, x[k].im) } else { 0.0 };
        x[k] = C { re: libm::log(m).max(-30.0), im: 0.0 };
    }
    // pffft irfft only uses bins 0..=n/2 (Hermitian): mirror them.
    for k in n / 2 + 1..n {
        x[k] = x[n - k];
    }
    fft(&mut x, true);
    for v in x.iter_mut().take(n / 2).skip(1) {
        v.re *= 2.0;
    }
    for v in x.iter_mut().skip(n.div_ceil(2)) {
        v.re = 0.0;
    }
    for v in x.iter_mut() {
        v.im = 0.0;
    }
    fft(&mut x, false);
    for k in 0..=n / 2 {
        let e = libm::exp(x[k].re);
        x[k] = if k == 0 || k == n / 2 { C { re: e, im: 0.0 } } else { C { re: e * libm::cos(x[k].im), im: e * libm::sin(x[k].im) } };
    }
    for k in n / 2 + 1..n {
        x[k] = C { re: x[n - k].re, im: -x[n - k].im };
    }
    fft(&mut x, true);
    let mut out = vec![0.0f32; n];
    let mut total = 0.0f32;
    for i in 0..n {
        total += x[i].re as f32;
        out[i] = total;
    }
    let norm = 1.0 / out[n - 1];
    out.iter_mut().for_each(|v| *v *= norm);
    out
}

/// Rack `dsp::MinBlepGenerator<Z, O>` (discontinuity at `-1 < p <= 0`).
#[derive(Clone, Debug)]
pub struct MinBlepGenerator {
    z: usize,
    o: usize,
    buf: Box<[f32]>,
    pos: usize,
    impulse: alloc::sync::Arc<[f32]>,
}

impl MinBlepGenerator {
    pub fn new(z: usize, o: usize) -> Self {
        let mut imp = rack_min_blep_impulse(z, o);
        imp.push(1.0);
        Self::with_impulse(z, o, imp.into())
    }
    /// Share one impulse table between generators.
    pub fn with_impulse(z: usize, o: usize, impulse: alloc::sync::Arc<[f32]>) -> Self {
        MinBlepGenerator { z, o, buf: vec![0.0; 2 * z].into_boxed_slice(), pos: 0, impulse }
    }
    pub fn impulse(&self) -> alloc::sync::Arc<[f32]> {
        self.impulse.clone()
    }
    pub fn insert_discontinuity(&mut self, p: f32, x: f32) {
        if !(-1.0 < p && p <= 0.0) {
            return;
        }
        let len = 2 * self.z;
        for j in 0..len {
            let idx = (j as f32 - p) * self.o as f32;
            let index = (self.pos + j) % len;
            self.buf[index] += x * (-1.0 + interpolate_linear(&self.impulse, idx));
        }
    }
    #[inline]
    pub fn process(&mut self) -> f32 {
        let v = self.buf[self.pos];
        self.buf[self.pos] = 0.0;
        self.pos = (self.pos + 1) % (2 * self.z);
        v
    }
}

/// Rack `math::interpolateLinear` (no bounds beyond the table).
#[inline]
pub fn interpolate_linear(p: &[f32], x: f32) -> f32 {
    let xi = x as usize;
    let xf = x - xi as f32;
    if xi + 1 >= p.len() {
        return p[p.len() - 1];
    }
    p[xi] + (p[xi + 1] - p[xi]) * xf
}
