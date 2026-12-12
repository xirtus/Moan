// SPDX-License-Identifier: GPL-3.0-or-later
//! sst-basic-blocks helpers for the filters. `dsp/FastMath.h` and `dsp/Clippers.h` are
//! re-exported from `core::bb`. The rest are private copies not yet in `core::bb`: the
//! single-lane SSE semantics of `mechanics/simd-ops.h` (`min_ps`/`max_ps` NaN rules,
//! `cvtps_epi32`, `packs_epi32`), `fasttanh_clamped`, the shared sinc table accessor, and `F4`,
//! a 4-lane float standing in for `SIMD_M128`.
//! sst-basic-blocks / sst-filters: Copyright 2019-2025 Paul Walker and the Surge Synth Team,
//! GPL-3.0-or-later.
//!
//! TODO(dedupe): move to core::bb
#![allow(dead_code)]

#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub use symp_dsp::no_std_math::OnceCell;

// ------------------------------------------------------------------------------------------------
// SSE semantics
// ------------------------------------------------------------------------------------------------

#[inline(always)]
pub fn fabs(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}
#[inline(always)]
pub fn dabs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

/// `_mm_min_ps` lane semantics: `a < b ? a : b` (returns `b` if either is NaN).
#[inline(always)]
pub fn min_ps(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}
/// `_mm_max_ps` lane semantics: `a > b ? a : b` (returns `b` if either is NaN).
#[inline(always)]
pub fn max_ps(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}
/// `std::clamp(v, lo, hi)` (asserts lo <= hi upstream).
#[inline(always)]
pub fn clampf(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if hi < v {
        hi
    } else {
        v
    }
}
#[inline(always)]
pub fn clampd(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if hi < v {
        hi
    } else {
        v
    }
}

/// Round to nearest, ties to even (the default MXCSR mode used by `cvtps_epi32`).
#[inline(always)]
pub fn round_ties_even(x: f32) -> f32 {
    let ax = fabs(x);
    if !(ax < 8_388_608.0) {
        return x; // already integral (or NaN/inf)
    }
    let t = (ax + 8_388_608.0) - 8_388_608.0;
    f32::from_bits(t.to_bits() | (x.to_bits() & 0x8000_0000))
}

/// `_mm_cvtps_epi32` for one lane: round-to-nearest-even, out of range / NaN gives
/// the "integer indefinite" 0x80000000.
#[inline(always)]
pub fn cvtps_epi32(x: f32) -> i32 {
    if !(x > -2_147_483_648.0 && x < 2_147_483_648.0) {
        return i32::MIN;
    }
    round_ties_even(x) as i32
}

/// `_mm_cvttps_epi32` for one lane (truncation; out of range / NaN gives 0x80000000).
#[inline(always)]
pub fn cvttps_epi32(x: f32) -> i32 {
    if !(x > -2_147_483_648.0 && x < 2_147_483_648.0) {
        return i32::MIN;
    }
    x as i32
}

/// `_mm_packs_epi32` for one lane: saturate an i32 to i16.
#[inline(always)]
pub fn packs_epi32(x: i32) -> i16 {
    x.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

// ------------------------------------------------------------------------------------------------
// FastMath.h / Clippers.h: from core::bb (identical arithmetic; verified bit-exact against the
// C++ by tests/cpp_compare*.rs)
// ------------------------------------------------------------------------------------------------

pub use symp_riptide_core::bb::clippers::{softclip, softclip8};
pub use symp_riptide_core::bb::fast_math::{fastcos, fastexp, fastsin, fasttan, fasttanh};

/// `fasttanhSSEclamped` on one lane: clamp to [-5, 5] then [`fasttanh`].
#[inline]
pub fn fasttanh_clamped(x: f32) -> f32 {
    fasttanh(min_ps(5.0, max_ps(-5.0, x)))
}

// ------------------------------------------------------------------------------------------------
// F4: a 4-lane float, stand-in for SIMD_M128 in the standalone (stereo/quad) filters
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F4(pub [f32; 4]);

impl F4 {
    pub const ZERO: F4 = F4([0.0; 4]);
    #[inline(always)]
    pub const fn splat(v: f32) -> F4 {
        F4([v; 4])
    }
    /// `_mm_set_ps(e3, e2, e1, e0)` (note the reversed argument order).
    #[inline(always)]
    pub const fn set_ps(e3: f32, e2: f32, e1: f32, e0: f32) -> F4 {
        F4([e0, e1, e2, e3])
    }
    #[inline(always)]
    pub fn map(self, f: impl Fn(f32) -> f32) -> F4 {
        F4([f(self.0[0]), f(self.0[1]), f(self.0[2]), f(self.0[3])])
    }
    #[inline(always)]
    pub fn zip(self, o: F4, f: impl Fn(f32, f32) -> f32) -> F4 {
        F4([
            f(self.0[0], o.0[0]),
            f(self.0[1], o.0[1]),
            f(self.0[2], o.0[2]),
            f(self.0[3], o.0[3]),
        ])
    }
    #[inline(always)]
    pub fn min(self, o: F4) -> F4 {
        self.zip(o, min_ps)
    }
    #[inline(always)]
    pub fn max(self, o: F4) -> F4 {
        self.zip(o, max_ps)
    }
}

impl core::ops::Add for F4 {
    type Output = F4;
    #[inline(always)]
    fn add(self, o: F4) -> F4 {
        self.zip(o, |a, b| a + b)
    }
}
impl core::ops::Sub for F4 {
    type Output = F4;
    #[inline(always)]
    fn sub(self, o: F4) -> F4 {
        self.zip(o, |a, b| a - b)
    }
}
impl core::ops::Mul for F4 {
    type Output = F4;
    #[inline(always)]
    fn mul(self, o: F4) -> F4 {
        self.zip(o, |a, b| a * b)
    }
}
impl core::ops::Div for F4 {
    type Output = F4;
    #[inline(always)]
    fn div(self, o: F4) -> F4 {
        self.zip(o, |a, b| a / b)
    }
}
impl core::ops::Index<usize> for F4 {
    type Output = f32;
    #[inline(always)]
    fn index(&self, i: usize) -> &f32 {
        &self.0[i]
    }
}
impl core::ops::IndexMut<usize> for F4 {
    #[inline(always)]
    fn index_mut(&mut self, i: usize) -> &mut f32 {
        &mut self.0[i]
    }
}

// ------------------------------------------------------------------------------------------------
// sst-filters utilities/SincTable.h (globalSincTable)
// ------------------------------------------------------------------------------------------------

pub use symp_riptide_core::bb::sinc::{SurgeSincTables, FIRIPOL_N};
/// `SincTable::FIRoffset`.
pub const FIROFFSET: i32 = (FIRIPOL_N >> 1) as i32;

static SINC: OnceCell<alloc::boxed::Box<SurgeSincTables>> = OnceCell::new();

/// The process-wide sinc table (sst-filters `utilities::globalSincTable`). Its construction is
/// identical to sst-filters' `SincTable` constructor (core ports the same table).
#[inline]
pub fn global_sinc_table() -> &'static SurgeSincTables {
    SINC.get_or_init(SurgeSincTables::new_boxed)
}

// ------------------------------------------------------------------------------------------------
// misc
// ------------------------------------------------------------------------------------------------

pub const PI: f64 = core::f64::consts::PI;
pub const PI_F: f32 = core::f32::consts::PI;
