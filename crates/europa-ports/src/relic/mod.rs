// SPDX-License-Identifier: GPL-3.0-or-later
//! **Relic** family: ports of MockbaModular (GPL-3.0-or-later, Copyright (C) 2019-2021 Mockba the
//! Borg): phase-distortion and vintage-style oscillators, a 4-pole filter, an envelope, logic
//! gates, faders, pan, crossfade, selectors and dividers. The network clock modules are left out.
//! Panels and names are our own.

pub mod osc;
pub mod util;

use core::sync::atomic::{AtomicU32, Ordering};

use crate::rack::Origin;

pub(crate) const fn origin(model: &'static str) -> Origin {
    Origin {
        plugin: "MockbaModular",
        model,
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2019-2021 Mockba the Borg",
    }
}

/// Number of glibc `rand()` draws made so far by all Relic oscillators. Upstream draws its
/// oscillator detune from the C library's shared `rand()` stream (never seeded, so seed 1); we
/// replay that stream so the n-th oscillator added gets the same detune it gets upstream.
static RAND_DRAWS: AtomicU32 = AtomicU32::new(0);

use crate::dsp::crand::GlibcRand;

/// Upstream `detune()` x4 (`(rand()/RAND_MAX - 0.5) * 0.002`), taken from the shared stream.
pub(crate) fn detune4() -> [f32; 4] {
    let start = RAND_DRAWS.fetch_add(4, Ordering::Relaxed);
    let mut g = GlibcRand::new(1);
    for _ in 0..start {
        g.next();
    }
    let mut d = [0.0f32; 4];
    for x in d.iter_mut() {
        let rf = g.next() as f32 / 2147483647i32 as f32;
        *x = (rf - 0.5) * 0.002;
    }
    d
}

/// `mmCos` on `float_4` lanes (the 1/2pi constant rounded to float).
#[inline]
pub(crate) fn mm_cos4(x: f32) -> f32 {
    let mut x = x * 0.159154943092f64 as f32;
    x -= 0.25 + libm::floorf(x + 0.25);
    x * (16.0 * (libm::fabsf(x) - 0.5))
}

/// `mmCos` on a scalar `float` (the 1/2pi multiply happens in double).
#[inline]
pub(crate) fn mm_cos1(x: f32) -> f32 {
    let mut x = (x as f64 * 0.159154943092) as f32;
    x -= 0.25 + libm::floorf(x + 0.25);
    x * (16.0 * (libm::fabsf(x) - 0.5))
}

/// `mmSin` on a scalar `float`.
#[inline]
pub(crate) fn mm_sin1(x: f32) -> f32 {
    let x = (x as f64 - core::f64::consts::FRAC_PI_2) as f32;
    mm_cos1(x)
}

/// Rack `simd::fmod` on lanes: a - floor(a / b) * b.
#[inline]
pub(crate) fn fmod4(a: f32, b: f32) -> f32 {
    a - libm::floorf(a / b) * b
}

/// Rack `simd::sgn` on lanes (keeps the sign of zero).
#[inline]
pub(crate) fn sgn4(x: f32) -> f32 {
    if x == 0.0 { x } else if x > 0.0 { 1.0 } else { -1.0 }
}

/// `_mm_min_ps` / `_mm_max_ps`.
#[inline]
pub(crate) fn fmin4(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
#[inline]
pub(crate) fn fmax4(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// Rack `dsp::quadraticBipolar` on a float.
#[inline]
pub(crate) fn quadratic_bipolar(x: f32) -> f32 {
    let s = if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 };
    s * (x * x)
}

/// jansson `json_integer_value(...) != 0` (0 for anything that is not an integer).
#[cfg(feature = "std")]
pub(crate) fn json_int_flag(j: &serde_json::Value, key: &str) -> Option<bool> {
    j.get(key).map(|v| v.as_i64().unwrap_or(0) != 0)
}
