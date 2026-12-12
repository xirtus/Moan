// SPDX-License-Identifier: GPL-3.0-or-later
//! Ports of VCV Rack's `include/dsp` helpers (GPL-3.0-or-later, (c) 2016-2023 VCV), scalar
//! versions. Ported modules process their SIMD lanes one channel at a time with these.

pub mod crand;
pub mod digital;
pub mod fft;
pub mod filter;
pub mod minblep;
pub mod minblep_tables;
pub mod simdmath;
pub mod src_fastest_coeffs;
pub mod src_sinc;
pub mod ringbuffer;
pub mod speex;

pub const FREQ_C4: f32 = 261.6256;
pub const FREQ_A4: f32 = 440.0;
pub const FREQ_SEMITONE: f32 = 1.059_463_1;

pub use digital::*;
pub use filter::*;

/// Rack `exp2Floor`: `2^floor(x)` and the fractional part.
#[inline]
pub fn exp2_floor(x: f32) -> (f32, f32) {
    let x = x + 127.0;
    let xi = x as i32;
    let xf = x - xi as f32;
    (f32::from_bits((xi << 23) as u32), xf)
}

/// Rack `exp2_taylor5`: 2^x with at most 6e-6 relative error.
#[inline]
pub fn exp2_taylor5(x: f32) -> f32 {
    let (yi, xf) = exp2_floor(x);
    const A: [f32; 6] = [1.0, 0.69315169353961, 0.2401595990753, 0.055817908652, 0.008991698010, 0.001879100722];
    let mut y = A[5];
    for n in 1..6 {
        y = A[5 - n] + y * xf;
    }
    yi * y
}

/// Normalised sinc.
#[inline]
pub fn sinc(x: f32) -> f32 {
    if x == 0.0 {
        return 1.0;
    }
    let x = x * core::f32::consts::PI;
    libm::sinf(x) / x
}

#[inline]
pub fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    x.min(hi).max(lo)
}

/// Rack `math::rescale`.
#[inline]
pub fn rescale(x: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> f32 {
    y0 + (x - x0) / (x1 - x0) * (y1 - y0)
}

/// Rack `math::crossfade`.
#[inline]
pub fn crossfade(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

/// Rack `math::eucMod` for ints.
#[inline]
pub fn euc_mod(a: i32, b: i32) -> i32 {
    let m = a % b;
    if m < 0 {
        m + b
    } else {
        m
    }
}

/// Rack `simd::sgn`.
#[inline]
pub fn sgn(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[inline]
pub fn db_to_amplitude(db: f32) -> f32 {
    libm::powf(10.0, db / 20.0)
}

#[inline]
pub fn amplitude_to_db(a: f32) -> f32 {
    libm::log10(a as f64) as f32 * 20.0
}

/// Rack's `random::Xoroshiro128Plus` with Rack's `uniform()` / `normal()` / `u32()` conversions.
/// Each module owns one (Rack shares a global generator; the statistics are the same).
#[derive(Clone, Debug)]
pub struct Random {
    s: [u64; 2],
}

impl Default for Random {
    fn default() -> Self {
        Random::new(0x1234_5678, 0x9abc_def0)
    }
}

impl Random {
    pub fn new(s0: u64, s1: u64) -> Self {
        let mut r = Random { s: [s0, s1] };
        r.u64();
        r
    }
    #[inline]
    pub fn u64(&mut self) -> u64 {
        let (s0, mut s1) = (self.s[0], self.s[1]);
        let result = s0.wrapping_add(s1);
        s1 ^= s0;
        self.s[0] = s0.rotate_left(55) ^ s1 ^ (s1 << 14);
        self.s[1] = s1.rotate_left(36);
        result
    }
    #[inline]
    pub fn u32(&mut self) -> u32 {
        (self.u64() >> 32) as u32
    }
    #[inline]
    pub fn bool(&mut self) -> bool {
        (self.u64() >> 63) != 0
    }
    /// Uniform in [0, 1).
    #[inline]
    pub fn uniform(&mut self) -> f32 {
        self.u32() as f32 * 2.32830629e-10
    }
    /// Standard normal (Box-Muller), as Rack `random::normal()`.
    #[inline]
    pub fn normal(&mut self) -> f32 {
        // Upstream: float radius = sqrt(-2 log(1 - u)); float theta = 2.f * M_PI * u (in double).
        // logf/sinf are evaluated in double and rounded, as glibc does for these.
        let radius = libm::sqrtf(-2.0 * libm::log((1.0 - self.uniform()) as f64) as f32);
        let theta = (2.0 * core::f64::consts::PI * self.uniform() as f64) as f32;
        radius * libm::sin(theta as f64) as f32
    }
}

/// `std::pow(float, float)` as glibc computes it (via double precision, then rounded), so ports
/// match upstream builds bit for bit in practice.
#[inline]
pub fn powf_std(a: f32, b: f32) -> f32 {
    libm::pow(a as f64, b as f64) as f32
}

/// Rack `VuMeter2` (peak / RMS LED meter).
#[derive(Clone, Copy, Debug)]
pub struct VuMeter2 {
    pub rms: bool,
    pub v: f32,
    /// Inverse time constant, 1/s.
    pub lambda: f32,
}

impl Default for VuMeter2 {
    fn default() -> Self {
        VuMeter2 { rms: false, v: 0.0, lambda: 30.0 }
    }
}

impl VuMeter2 {
    pub fn reset(&mut self) {
        self.v = 0.0;
    }
    pub fn process(&mut self, delta_time: f32, value: f32) {
        if self.rms {
            let value = value * value;
            self.v += (value - self.v) * self.lambda * delta_time;
        } else {
            let value = value.abs();
            if value >= self.v {
                self.v = value;
            } else {
                self.v += (value - self.v) * self.lambda * delta_time;
            }
        }
    }
    /// LED brightness between `db_min` (off) and `db_max` (full); equal bounds = clip light.
    pub fn brightness(&self, db_min: f32, db_max: f32) -> f32 {
        let db = amplitude_to_db(if self.rms { libm::sqrtf(self.v) } else { self.v });
        if db >= db_max {
            1.0
        } else if db <= db_min {
            0.0
        } else {
            rescale(db, db_min, db_max, 0.0, 1.0)
        }
    }
}
