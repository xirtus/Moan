// SPDX-License-Identifier: GPL-3.0-or-later
//! Random numbers: port of sst-basic-blocks `dsp/RNG.h` and Surge's `SurgeStorage::rngGen`
//! (both wrap `std::minstd_rand`). Interior mutability (`Cell`) lets DSP code draw numbers
//! through a shared `&Storage`, as the C++ does through its storage pointer.
use core::cell::Cell;
#[allow(unused_imports)]
use crate::util::*;

/// `std::minstd_rand` (Park-Miller, a = 48271, m = 2^31 - 1) with the distributions Surge uses.
#[derive(Clone, Debug)]
pub struct SurgeRng {
    state: Cell<u32>,
    spare_gauss: Cell<Option<f32>>,
}

impl SurgeRng {
    pub fn new(seed: u32) -> Self {
        let s = seed % 2147483647;
        SurgeRng { state: Cell::new(if s == 0 { 1 } else { s }), spare_gauss: Cell::new(None) }
    }
    pub fn reseed(&self, seed: u32) {
        let s = seed % 2147483647;
        self.state.set(if s == 0 { 1 } else { s });
    }
    /// Raw minstd output in 1..2^31-1.
    #[inline]
    pub fn next_raw(&self) -> u32 {
        let x = (self.state.get() as u64 * 48271) % 2147483647;
        self.state.set(x as u32);
        x as u32
    }
    #[inline]
    pub fn next_u32(&self) -> u32 {
        // two draws, like uniform_int_distribution<uint32_t>(0, 0xFFFFFFFF) over minstd
        let a = self.next_raw() as u64;
        let b = self.next_raw() as u64;
        ((a << 16) ^ b) as u32
    }
    /// Uniform in [0, 1).
    #[inline]
    pub fn unif01(&self) -> f32 {
        let v = (self.next_raw() - 1) as f32 * (1.0 / 2147483646.0);
        if v >= 1.0 { 0.99999994 } else { v }
    }
    /// Uniform in [-1, 1).
    #[inline]
    pub fn unifpm1(&self) -> f32 {
        self.unif01() * 2.0 - 1.0
    }
    #[inline]
    pub fn unif(&self, min: f32, max: f32) -> f32 {
        min + self.unif01() * (max - min)
    }
    /// Normal with mean 0 and sd 1/3 (sst `normPM1`).
    pub fn norm_pm1(&self) -> f32 {
        if let Some(g) = self.spare_gauss.take() {
            return g;
        }
        // Box-Muller
        let mut u1 = self.unif01();
        if u1 < 1e-12 {
            u1 = 1e-12;
        }
        let u2 = self.unif01();
        let r = (-2.0 * u1.ln()).sqrt();
        let th = 2.0 * core::f32::consts::PI * u2;
        self.spare_gauss.set(Some(r * th.sin() * 0.33333));
        r * th.cos() * 0.33333
    }
    /// |normPM1| (sst `half01`).
    pub fn half01(&self) -> f32 {
        self.norm_pm1().abs()
    }
    /// Integer in [min, max).
    pub fn unif_int(&self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        min + (self.next_raw() % (max - min) as u32) as i32
    }
    pub fn boolean(&self) -> bool {
        self.unif01() < 0.5
    }
    /// -1, 0 or 1.
    pub fn ternary(&self) -> i32 {
        self.unif_int(-1, 2)
    }
}

impl Default for SurgeRng {
    fn default() -> Self {
        SurgeRng::new(0x5EED_1234)
    }
}
