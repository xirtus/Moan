// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/QuadratureOscillators.h` (Copyright 2023
//! Paul Walker and the Surge Synth Team / various authors), GPL-3.0-or-later.
//!
//! The C++ `template <typename T>` (float or double) becomes a generic over [`QuadFloat`],
//! implemented for `f32` and `f64`, reproducing C++'s float/double promotion rules.

#[allow(unused_imports)]
use crate::util::*;
use core::ops::{Add, Div, Mul, Sub};

/// The scalar types the quadrature oscillators run on (`f32` / `f64`).
pub trait QuadFloat:
    Copy
    + Default
    + PartialEq
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
{
    fn from_f64(x: f64) -> Self;
    fn to_f64(self) -> f64;
    /// C++ `sin(T)` / `cos(T)` / `sqrt(T)` (overload on T).
    fn sin_t(self) -> Self;
    fn cos_t(self) -> Self;
    fn sqrt_t(self) -> Self;
}

impl QuadFloat for f32 {
    #[inline]
    fn from_f64(x: f64) -> Self {
        x as f32
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self as f64
    }
    #[inline]
    fn sin_t(self) -> Self {
        self.sin()
    }
    #[inline]
    fn cos_t(self) -> Self {
        self.cos()
    }
    #[inline]
    fn sqrt_t(self) -> Self {
        self.sqrt()
    }
}

impl QuadFloat for f64 {
    #[inline]
    fn from_f64(x: f64) -> Self {
        x
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline]
    fn sin_t(self) -> Self {
        self.sin()
    }
    #[inline]
    fn cos_t(self) -> Self {
        self.cos()
    }
    #[inline]
    fn sqrt_t(self) -> Self {
        self.sqrt()
    }
}

/// Private copy of sst `lipol_sse<blockSize>` (only what the quadrature oscillator uses).
#[derive(Clone, Copy, Debug)]
struct LipolSse<const BS: usize> {
    target: f32,
    current: f32,
    first_run: bool,
}

impl<const BS: usize> LipolSse<BS> {
    const fn new() -> Self {
        Self {
            target: 0.0,
            current: 0.0,
            first_run: true,
        }
    }
    fn set_target(&mut self, f: f32, line: &mut [f32; BS]) {
        self.current = self.target;
        self.target = f;
        if self.first_run {
            self.first_run = false;
            self.current = f;
        }
        self.update_line(line);
    }
    fn update_line(&mut self, line: &mut [f32; BS]) {
        let register_size_inv = 1.0f32 / (BS >> 2) as f32;
        let zbq = [0.25f32, 0.5, 0.75, 1.0];
        let cs = self.current;
        let dy0 = (self.target - self.current) * register_size_inv;
        let mut dy = [dy0 * zbq[0], dy0 * zbq[1], dy0 * zbq[2], dy0 * zbq[3]];
        for i in 0..(BS >> 2) {
            for j in 0..4 {
                line[i * 4 + j] = cs + dy[j];
                dy[j] += dy0;
            }
        }
        self.current = self.target;
    }
}

/// The recurrence oscillator from <https://vicanek.de/articles/QuadOsc.pdf>.
#[derive(Clone, Debug)]
pub struct QuadratureOscillator<T: QuadFloat = f32, const BLOCK_SIZE: usize = 32> {
    /// u == cos
    pub u: T,
    /// v == sin
    pub v: T,
    pub k1: T,
    pub k2: T,
    k1_lerp: LipolSse<BLOCK_SIZE>,
    k2_lerp: LipolSse<BLOCK_SIZE>,
    pub k1_block: [f32; BLOCK_SIZE],
    pub k2_block: [f32; BLOCK_SIZE],
    pub pos_in_block: usize,
}

impl<T: QuadFloat, const BLOCK_SIZE: usize> Default for QuadratureOscillator<T, BLOCK_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: QuadFloat, const BLOCK_SIZE: usize> QuadratureOscillator<T, BLOCK_SIZE> {
    pub fn new() -> Self {
        Self {
            u: T::from_f64(1.0),
            v: T::from_f64(0.0),
            k1: T::default(),
            k2: T::default(),
            k1_lerp: LipolSse::new(),
            k2_lerp: LipolSse::new(),
            k1_block: [0.0; BLOCK_SIZE],
            k2_block: [0.0; BLOCK_SIZE],
            pos_in_block: 0,
        }
    }

    #[inline]
    pub fn set_rate(&mut self, omega: T) {
        // tan(omega * 0.5) is evaluated in double (0.5 is a double literal upstream)
        self.k1 = T::from_f64((omega.to_f64() * 0.5).tan());
        self.k2 = omega.sin_t();
    }

    #[inline]
    pub fn step(&mut self) {
        let w = self.u - self.k1 * self.v;
        self.v = self.v + self.k2 * w;
        self.u = w - self.k1 * self.v;
    }

    /// Call one of these, followed by `BLOCK_SIZE` calls of [`Self::block_step`].
    #[inline]
    pub fn set_rate_for_block(&mut self, omega: T) {
        self.k1_lerp
            .set_target((omega.to_f64() * 0.5).tan() as f32, &mut self.k1_block);
        self.k2_lerp
            .set_target(omega.sin_t().to_f64() as f32, &mut self.k2_block);
        self.pos_in_block = 0;
    }

    #[inline]
    pub fn maintain_rate_for_block(&mut self) {
        let k1 = self.k1.to_f64() as f32;
        let k2 = self.k2.to_f64() as f32;
        self.k1_block = [k1; BLOCK_SIZE];
        self.k2_block = [k2; BLOCK_SIZE];
        self.pos_in_block = 0;
    }

    #[inline]
    pub fn block_step(&mut self) {
        self.k1 = T::from_f64(self.k1_block[self.pos_in_block] as f64);
        self.k2 = T::from_f64(self.k2_block[self.pos_in_block] as f64);
        self.step();
        if self.pos_in_block < BLOCK_SIZE - 1 {
            self.pos_in_block += 1;
        }
    }

    #[inline]
    pub fn reset_phase(&mut self, _p: T) {
        self.u = T::from_f64(1.0);
        self.v = T::from_f64(0.0);
        self.k1 = T::default();
        self.k2 = T::default();
    }
}

/// `double n = 1 / sqrt(r*r + i*i); r *= n; i *= n;` with C++ promotion rules.
#[inline]
fn normalize<T: QuadFloat>(r: &mut T, i: &mut T) {
    let n = (T::from_f64(1.0) / (*r * *r + *i * *i).sqrt_t()).to_f64();
    *r = T::from_f64(r.to_f64() * n);
    *i = T::from_f64(i.to_f64() * n);
}

/// The Surge Magic Circle style Oscillator.
#[derive(Clone, Copy, Debug)]
pub struct SurgeQuadrOsc<T: QuadFloat = f32> {
    pub r: T,
    pub i: T,
    dr: T,
    di: T,
}

impl<T: QuadFloat> Default for SurgeQuadrOsc<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: QuadFloat> SurgeQuadrOsc<T> {
    pub fn new() -> Self {
        Self {
            r: T::from_f64(0.0),
            i: T::from_f64(-1.0),
            dr: T::default(),
            di: T::default(),
        }
    }

    #[inline]
    pub fn set_rate(&mut self, w: T) {
        self.dr = w.cos_t();
        self.di = w.sin_t();

        // normalize vector
        normalize(&mut self.r, &mut self.i);
    }

    /// API compatability
    #[inline]
    pub fn set_rate_compat(&mut self, w: T) {
        self.set_rate(w);
    }

    #[inline]
    pub fn set_phase(&mut self, w: T) {
        self.r = w.sin_t();
        self.i = T::from_f64(0.0) - w.cos_t();
    }

    #[inline]
    pub fn process(&mut self) {
        // upstream stores the prior state in `float` even when T is double
        let lr = T::from_f64(self.r.to_f64() as f32 as f64);
        let li = T::from_f64(self.i.to_f64() as f32 as f64);
        self.r = self.dr * lr - self.di * li;
        self.i = self.dr * li + self.di * lr;
    }

    #[inline]
    pub fn step(&mut self) {
        self.process();
    }
}

/// SurgeQuadrOsc with a rate that ramps linearly across a block, rather than stepping at the
/// block boundary. A stepped rate puts sidebands at multiples of the block rate around the
/// oscillator's frequency whenever the rate is modulated, and on anything the oscillator phase
/// modulates.
///
/// Call set_rate() once per block, then process() blockSize times.
///
/// Rather than evaluating cos and sin every sample, the per-sample rotation is itself rotated by
/// the per-sample change in rate. That is still a pure rotation, so the amplitude is preserved
/// however large the change in rate is.
///
/// The ramp is centered on the new rate instead of starting from the prior one, so a block
/// advances the phase by exactly as much as SurgeQuadrOsc would with the rate held constant.
#[derive(Clone, Copy, Debug)]
pub struct SurgeQuadrOscRamped<T: QuadFloat, const BLOCK_SIZE: usize> {
    pub r: T,
    pub i: T,
    dr: T,
    di: T,
    ddr: T,
    ddi: T,
    prior_rate: T,
    primed: bool,
}

impl<T: QuadFloat, const BLOCK_SIZE: usize> Default for SurgeQuadrOscRamped<T, BLOCK_SIZE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: QuadFloat, const BLOCK_SIZE: usize> SurgeQuadrOscRamped<T, BLOCK_SIZE> {
    pub fn new() -> Self {
        Self {
            r: T::from_f64(0.0),
            i: T::from_f64(-1.0),
            dr: T::from_f64(1.0),
            di: T::from_f64(0.0),
            ddr: T::from_f64(1.0),
            ddi: T::from_f64(0.0),
            prior_rate: T::from_f64(0.0),
            primed: false,
        }
    }

    #[inline]
    pub fn set_rate(&mut self, w: T) {
        // the first block after a phase reset has nothing to ramp from
        if !self.primed {
            self.prior_rate = w;
            self.primed = true;
        }

        let step = (w - self.prior_rate) / T::from_f64(BLOCK_SIZE as f64);
        let start = w - step * T::from_f64(0.5) * T::from_f64((BLOCK_SIZE - 1) as f64);
        self.prior_rate = w;

        self.dr = start.cos_t();
        self.di = start.sin_t();
        self.ddr = step.cos_t();
        self.ddi = step.sin_t();

        // normalize vector
        normalize(&mut self.r, &mut self.i);
    }

    #[inline]
    pub fn set_phase(&mut self, w: T) {
        self.r = w.sin_t();
        self.i = T::from_f64(0.0) - w.cos_t();
        self.primed = false;
    }

    #[inline]
    pub fn process(&mut self) {
        let lr = self.r;
        let li = self.i;
        self.r = self.dr * lr - self.di * li;
        self.i = self.dr * li + self.di * lr;

        let ldr = self.dr;
        let ldi = self.di;
        self.dr = self.ddr * ldr - self.ddi * ldi;
        self.di = self.ddr * ldi + self.ddi * ldr;
    }

    #[inline]
    pub fn step(&mut self) {
        self.process();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vicanek_stays_on_unit_circle_and_has_frequency() {
        let mut q = QuadratureOscillator::<f32, 32>::new();
        let w = 2.0 * core::f32::consts::PI * 440.0 / 48000.0;
        q.set_rate(w);
        let mut crossings = 0;
        let mut lastv = 0.0f32;
        for n in 0..48000 {
            q.step();
            let r = (q.u * q.u + q.v * q.v).sqrt();
            assert!((r - 1.0).abs() < 1e-3, "n={n} r={r}");
            if lastv <= 0.0 && q.v > 0.0 {
                crossings += 1;
            }
            lastv = q.v;
        }
        assert!((crossings as i32 - 440).abs() <= 1, "{crossings}");
        // block-rate path
        let mut q2 = QuadratureOscillator::<f32, 32>::new();
        for b in 0..1000 {
            q2.set_rate_for_block(w * (1.0 + 0.5 * ((b as f32) * 0.01).sin()));
            for _ in 0..32 {
                q2.block_step();
            }
            let r = (q2.u * q2.u + q2.v * q2.v).sqrt();
            assert!((r - 1.0).abs() < 1e-2, "{r}");
        }
        q2.maintain_rate_for_block();
        q2.block_step();
        assert!(q2.u.is_finite());
    }

    #[test]
    fn surge_quadr_osc_unit_circle() {
        let mut q = SurgeQuadrOsc::<f32>::new();
        q.set_phase(0.3);
        let w = 0.05f32;
        for _ in 0..2000 {
            q.set_rate(w);
            for _ in 0..32 {
                q.process();
            }
            let r = (q.r * q.r + q.i * q.i).sqrt();
            assert!((r - 1.0).abs() < 1e-4, "{r}");
        }
        let mut qd = SurgeQuadrOsc::<f64>::new();
        qd.set_rate(0.01);
        for _ in 0..1000 {
            qd.process();
        }
        assert!(((qd.r * qd.r + qd.i * qd.i).sqrt() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn ramped_matches_unramped_when_constant() {
        let mut a = SurgeQuadrOsc::<f64>::new();
        let mut b = SurgeQuadrOscRamped::<f64, 32>::new();
        a.set_phase(0.0);
        b.set_phase(0.0);
        for k in 0..100 {
            let w = 0.02 + if k > 50 { 0.03 } else { 0.0 };
            a.set_rate(w);
            b.set_rate(w);
            for _ in 0..32 {
                a.process();
                b.process();
                let r = (b.r * b.r + b.i * b.i).sqrt();
                assert!((r - 1.0).abs() < 1e-6);
            }
            if k == 40 {
                assert!((a.r - b.r).abs() < 1e-5 && (a.i - b.i).abs() < 1e-5);
            }
        }
    }
}
