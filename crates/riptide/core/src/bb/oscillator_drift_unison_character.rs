// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `sst/basic-blocks/dsp/OscillatorDriftUnisonCharacter.h` (Copyright
//! 2023 Paul Walker and the Surge Synth Team / various authors; derived from Surge, Vember
//! Audio), GPL-3.0-or-later.
//!
//! Upstream calls C `rand()`; here the random source is a [`SurgeRng`] (pass `&storage.rng`),
//! mapped to `rand() / RAND_MAX` the same way `Storage::rand` does. The `valtype` template
//! parameter is generic over [`DriftFloat`] (`f32` / `f64`).

use crate::bb::rng::SurgeRng;
#[allow(unused_imports)]
use crate::util::*;
use core::ops::{Add, Div, Mul, Neg, Sub};

const RAND_MAX: i32 = 0x7fff_ffff;

/// C `(float)rand() / (float)RAND_MAX` using the engine RNG.
#[inline]
fn rand01(rng: &SurgeRng) -> f32 {
    ((rng.next_u32() >> 1) as i32) as f32 / RAND_MAX as f32
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DriftLFO {
    pub d: f32,
    pub d2: f32,
}

impl DriftLFO {
    pub const fn new() -> Self {
        Self { d: 0.0, d2: 0.0 }
    }

    #[inline]
    pub fn init(&mut self, nzi: bool, rng: &SurgeRng) {
        self.d = 0.0;
        self.d2 = 0.0;
        if nzi {
            self.d2 = (0.0005 * rand01(rng) as f64) as f32;
        }
    }

    #[inline]
    pub fn drift_noise(lastval: &mut f32, rng: &SurgeRng) -> f32 {
        const FILTER: f32 = 0.00001;
        const M: f32 = 316.227766017; // 1.f / sqrt(filter);
        let rand11 = rand01(rng) * 2.0 - 1.0;

        *lastval = *lastval * (1.0 - FILTER) + rand11 * FILTER;

        *lastval * M
    }

    #[inline]
    pub fn next(&mut self, rng: &SurgeRng) -> f32 {
        self.d = Self::drift_noise(&mut self.d2, rng);
        self.d
    }

    #[inline]
    pub fn val(&self) -> f32 {
        self.d
    }
}

/// Scalar types for [`CharacterFilter`] / [`UnisonSetup`] (`f32` / `f64`).
pub trait DriftFloat:
    Copy
    + Default
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    fn from_f64(x: f64) -> Self;
    fn to_f64(self) -> f64;
    fn from_f32(x: f32) -> Self;
    fn to_f32(self) -> f32;
}

impl DriftFloat for f32 {
    #[inline]
    fn from_f64(x: f64) -> Self {
        x as f32
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self as f64
    }
    #[inline]
    fn from_f32(x: f32) -> Self {
        x
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
}

impl DriftFloat for f64 {
    #[inline]
    fn from_f64(x: f64) -> Self {
        x
    }
    #[inline]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline]
    fn from_f32(x: f32) -> Self {
        x as f64
    }
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32
    }
}

/// Generate coefficients and, in non-sse cases, operate the character filter.
///
/// Upstream reads `storage->dsamplerate_inv`; [`CharacterFilter::init`] takes it directly.
#[derive(Clone, Copy, Debug)]
pub struct CharacterFilter<T: DriftFloat = f32> {
    pub type_: i32,
    pub do_filter: bool,
    pub coef_b0: T,
    pub coef_b1: T,
    pub coef_a1: T,
    pub starting: bool,
    pub prior_y_l: T,
    pub prior_x_l: T,
    pub prior_y_r: T,
    pub prior_x_r: T,
}

impl<T: DriftFloat> Default for CharacterFilter<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: DriftFloat> CharacterFilter<T> {
    pub fn new() -> Self {
        Self {
            type_: 1,
            do_filter: false,
            coef_b0: T::from_f64(1.0),
            coef_b1: T::from_f64(0.0),
            coef_a1: T::from_f64(0.0),
            starting: false,
            prior_y_l: T::default(),
            prior_x_l: T::default(),
            prior_y_r: T::default(),
            prior_x_r: T::default(),
        }
    }

    /// `itype`: 0 = warm (one-pole LP at 5k), 1 = neutral, 2 = bright (HF boost).
    pub fn init(&mut self, itype: i32, dsamplerate_inv: f64) {
        self.type_ = itype;
        match itype {
            0 => {
                let mut filt = T::from_f64(1.0 - 2.0 * 5000.0 * dsamplerate_inv);
                filt = filt * filt;
                self.coef_b0 = T::from_f64(1.0 - filt.to_f64());
                self.coef_b1 = T::from_f64(0.0);
                self.coef_a1 = filt;
                self.do_filter = true;
            }
            2 => {
                let mut filt = T::from_f64(1.0 - 2.0 * 5000.0 * dsamplerate_inv);
                filt = filt * filt;
                let a0 = T::from_f64(1.0 / (1.0 - filt.to_f64()));
                self.coef_b0 = T::from_f64(1.0 * a0.to_f64());
                self.coef_b1 = -filt * a0;
                self.coef_a1 = T::from_f64(0.0);
                self.do_filter = true;
            }
            _ => {
                self.coef_b0 = T::from_f64(1.0);
                self.coef_b1 = T::from_f64(0.0);
                self.coef_a1 = T::from_f64(0.0);
                self.do_filter = false;
            }
        }
    }

    pub fn process_block(&mut self, output: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = T::from_f32(output[0]);
            self.prior_x_l = T::from_f32(output[0]);
        }
        self.starting = false;
        for o in output.iter_mut() {
            let x = T::from_f32(*o);
            let pf_l =
                self.coef_a1 * self.prior_y_l + self.coef_b0 * x + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf_l;
            self.prior_x_l = x;
            *o = pf_l.to_f32();
        }
    }

    pub fn process_block_stereo(&mut self, output: &mut [f32], output_r: &mut [f32]) {
        if !self.do_filter {
            return;
        }
        if self.starting {
            self.prior_y_l = T::from_f32(output[0]);
            self.prior_x_l = T::from_f32(output[0]);
            self.prior_y_r = T::from_f32(output_r[0]);
            self.prior_x_r = T::from_f32(output_r[0]);
        }
        self.starting = false;
        let n = output.len().min(output_r.len());
        for i in 0..n {
            let x = T::from_f32(output[i]);
            let pf_l =
                self.coef_a1 * self.prior_y_l + self.coef_b0 * x + self.coef_b1 * self.prior_x_l;
            self.prior_y_l = pf_l;
            self.prior_x_l = x;
            output[i] = pf_l.to_f32();

            let x = T::from_f32(output_r[i]);
            let pf_r =
                self.coef_a1 * self.prior_y_r + self.coef_b0 * x + self.coef_b1 * self.prior_x_r;
            self.prior_y_r = pf_r;
            self.prior_x_r = x;
            output_r[i] = pf_r.to_f32();
        }
    }
}

/// Unison voice spread: detune offsets, pan law and level attenuation.
#[derive(Clone, Copy, Debug)]
pub struct UnisonSetup<T: DriftFloat = f32> {
    pub odd: bool,
    pub mid: T,
    pub half: i32,
    pub n_unison: i32,
    pub sqrt_uni: f64,
    pub sqrt_uni_inv: f64,
    pub bias: f64,
}

impl<T: DriftFloat> UnisonSetup<T> {
    pub fn new(nv: i32) -> Self {
        let voices = nv;
        let sqrt_uni = (1.0 * nv as f64).sqrt();
        let sqrt_uni_inv = 1.0 / sqrt_uni;
        let bias = if nv == 1 { 1.0 } else { 2.0 / (nv - 1) as f64 };
        Self {
            odd: voices & 1 != 0,
            mid: T::from_f64(voices as f64 * 0.5 - 0.5),
            half: voices >> 1,
            n_unison: nv,
            sqrt_uni,
            sqrt_uni_inv,
            bias,
        }
    }

    #[inline]
    pub fn detune_bias(&self) -> T {
        T::from_f64(self.bias)
    }
    #[inline]
    pub fn detune_offset(&self) -> T {
        if self.n_unison == 1 {
            return T::from_f64(0.0);
        }
        T::from_f64(-1.0)
    }
    #[inline]
    pub fn detune(&self, voice: i32) -> T {
        self.detune_bias() * T::from_f64(voice as f64) + self.detune_offset()
    }

    /// Returns `(panL, panR)`.
    #[inline]
    pub fn pan_law(&self, voice: i32) -> (T, T) {
        if self.n_unison == 1 {
            return (T::from_f64(1.0), T::from_f64(1.0));
        }
        let diff = T::from_f64(voice as f64) - self.mid;
        let ad = if diff < T::default() { -diff } else { diff };
        let mut d: f32 = (ad / self.mid).to_f32();
        if self.odd && voice >= self.half {
            d = -d;
        }
        if voice & 1 != 0 {
            d = -d;
        }
        (T::from_f32(1.0 - d), T::from_f32(1.0 + d))
    }

    #[inline]
    pub fn attenuation(&self) -> T {
        T::from_f64(self.sqrt_uni_inv)
    }

    #[inline]
    pub fn attenuation_inv(&self) -> T {
        T::from_f64(self.sqrt_uni)
    }

    /// Returns attenuated `(panL, panR)`.
    #[inline]
    pub fn attenuated_pan_law(&self, voice: i32) -> (T, T) {
        let (l, r) = self.pan_law(voice);
        (l * self.attenuation(), r * self.attenuation())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_lfo_bounded() {
        let rng = SurgeRng::new(1234);
        let mut d = DriftLFO::new();
        d.init(true, &rng);
        let mut mx = 0.0f32;
        for _ in 0..200000 {
            let v = d.next(&rng);
            assert!(v.is_finite());
            mx = mx.max(v.abs());
        }
        assert!(mx < 5.0 && mx > 0.0, "{mx}");
        assert_eq!(d.val(), d.d);
    }

    #[test]
    fn unison_setup() {
        let u = UnisonSetup::<f32>::new(1);
        assert_eq!(u.detune(0), 0.0);
        assert_eq!(u.pan_law(0), (1.0, 1.0));
        let u = UnisonSetup::<f32>::new(3);
        assert_eq!(u.detune(0), -1.0);
        assert_eq!(u.detune(1), 0.0);
        assert_eq!(u.detune(2), 1.0);
        let (l, r) = u.pan_law(0);
        assert_eq!((l, r), (0.0, 2.0));
        let (l, r) = u.pan_law(1);
        assert_eq!((l, r), (1.0, 1.0));
        let (l, r) = u.pan_law(2);
        assert_eq!((l, r), (2.0, 0.0));
        assert!((u.attenuation() - 1.0 / 3f32.sqrt()).abs() < 1e-6);
        let (l, _) = u.attenuated_pan_law(2);
        assert!((l - 2.0 / 3f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn character_filter() {
        for t in 0..3 {
            let mut c = CharacterFilter::<f32>::new();
            c.init(t, 1.0 / 96000.0);
            c.starting = true;
            let mut buf = [1.0f32; 64];
            c.process_block(&mut buf);
            // DC gain is unity for all three
            assert!((buf[63] - 1.0).abs() < 1e-3, "{t} {}", buf[63]);
            let mut l = [0.5f32; 64];
            let mut r = [-0.5f32; 64];
            c.process_block_stereo(&mut l, &mut r);
            assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        }
    }
}
