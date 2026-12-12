// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/DiscreteStagesEnvelope.h` (Copyright 2023 Paul Walker and
//! the Surge Synth Team, various authors; GPL-3.0-or-later). Also defines [`SrProvider`], the
//! Rust form of the `SRProvider` template parameter every sst modulator takes.
//!
//! C++ inheritance (`ADSREnvelope : DiscreteStagesEnvelope`) becomes composition plus
//! `Deref`/`DerefMut` to the base, so `env.output`, `env.stage` etc. read as upstream.
#![allow(non_camel_case_types, non_upper_case_globals)]

#[allow(unused_imports)]
use crate::util::*;
use core::marker::PhantomData;

/// What the sst modulators require of their `SRProvider` template argument.
///
/// * `envelope_rate_linear_nowrap(f)` = `BLOCK_SIZE * 2^-f / samplerate` (usually a table
///   lookup, as in `SurgeStorage`).
/// * `samplerate()` is Surge's `storage->samplerate` (float member).
/// * `sample_rate()` / `sample_rate_inv()` are the `sampleRate` / `sampleRateInv` members the
///   exp-time (`ENVTIME_EXP`) envelopes use.
///
/// Providers are passed per call as `&P` (instead of the C++ held pointer) so the envelopes can
/// live inside structs which also own other state.
pub trait SrProvider {
    fn envelope_rate_linear_nowrap(&self, f: f32) -> f32;
    fn samplerate(&self) -> f32;
    fn sample_rate(&self) -> f64 {
        self.samplerate() as f64
    }
    fn sample_rate_inv(&self) -> f64 {
        1.0 / self.sample_rate()
    }
}

/// `SurgeStorage` is the canonical provider. Its `envelope_rate_linear_nowrap` is built for
/// Surge's `BLOCK_SIZE` (as in the C++), so use the envelopes with
/// [`crate::consts::BLOCK_SIZE`] when the provider is `Storage`.
impl SrProvider for crate::storage::Storage {
    #[inline]
    fn envelope_rate_linear_nowrap(&self, f: f32) -> f32 {
        crate::storage::Storage::envelope_rate_linear_nowrap(self, f)
    }
    #[inline]
    fn samplerate(&self) -> f32 {
        self.samplerate
    }
    #[inline]
    fn sample_rate(&self) -> f64 {
        self.dsamplerate
    }
    #[inline]
    fn sample_rate_inv(&self) -> f64 {
        self.dsamplerate_inv
    }
}

impl<T: SrProvider + ?Sized> SrProvider for &T {
    #[inline]
    fn envelope_rate_linear_nowrap(&self, f: f32) -> f32 {
        (**self).envelope_rate_linear_nowrap(f)
    }
    #[inline]
    fn samplerate(&self) -> f32 {
        (**self).samplerate()
    }
    #[inline]
    fn sample_rate(&self) -> f64 {
        (**self).sample_rate()
    }
    #[inline]
    fn sample_rate_inv(&self) -> f64 {
        (**self).sample_rate_inv()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DPhaseStrategies {
    /// SR Provider provides envelope_rate_linear_nowrap(f) = blockSize * 2^-f / sampleRate
    /// and we scale into units in the 2^x space
    ENVTIME_2TWOX,
    /// SRProvider isn't consulted. Instead we use an exp table (probably. For now use exp)
    ENVTIME_EXP,
}

/// Size of the exp-time LUT used by `AHDSRShapedSC` for `ENVTIME_EXP` ranges.
pub const EXP_LUT_SIZE: usize = 1024;

/// The `RangeProvider` template parameter: envelope time ranges.
pub trait RangeProvider {
    const PHASE_STRATEGY: DPhaseStrategies;
    /// `etMin` / `etMax` (only meaningful for `ENVTIME_2TWOX`).
    const ET_MIN: f32 = 0.0;
    const ET_MAX: f32 = 0.0;
    /// `A`, `B`, `C`, `D` (only meaningful for `ENVTIME_EXP`).
    const A: f64 = 0.0;
    const B: f64 = 0.0;
    const C: f64 = 0.0;
    const D: f64 = 0.0;
    /// The (C++ `static inline`) per-range `expLut` of `AHDSRShapedSC`, shared process-wide.
    /// Only `ENVTIME_EXP` ranges need it; the default builds nothing.
    fn exp_lut() -> Option<&'static [f32; EXP_LUT_SIZE]> {
        None
    }
}

/// 0.0039s -> 10s
pub struct TenSecondRange;
impl RangeProvider for TenSecondRange {
    const PHASE_STRATEGY: DPhaseStrategies = DPhaseStrategies::ENVTIME_2TWOX;
    const ET_MIN: f32 = -8.0;
    const ET_MAX: f32 = 3.32192809489;
}

/// 0.0039s -> 32s
pub struct ThirtyTwoSecondRange;
impl RangeProvider for ThirtyTwoSecondRange {
    const PHASE_STRATEGY: DPhaseStrategies = DPhaseStrategies::ENVTIME_2TWOX;
    const ET_MIN: f32 = -8.0;
    const ET_MAX: f32 = 5.0;
}

/// 0.0039s -> 120s
pub struct TwoMinuteRange;
impl RangeProvider for TwoMinuteRange {
    const PHASE_STRATEGY: DPhaseStrategies = DPhaseStrategies::ENVTIME_2TWOX;
    const ET_MIN: f32 = -8.0;
    const ET_MAX: f32 = 6.90689059561;
}

pub struct TwentyFiveSecondExp;
impl RangeProvider for TwentyFiveSecondExp {
    const PHASE_STRATEGY: DPhaseStrategies = DPhaseStrategies::ENVTIME_EXP;
    const A: f64 = 0.6931471824646;
    const B: f64 = 10.1267113685608;
    const C: f64 = -2.0;
    const D: f64 = 1000.0;
    fn exp_lut() -> Option<&'static [f32; EXP_LUT_SIZE]> {
        static LUT: symp_dsp::no_std_math::OnceCell<[f32; EXP_LUT_SIZE]> =
            symp_dsp::no_std_math::OnceCell::new();
        Some(LUT.get_or_init(build_exp_lut::<TwentyFiveSecondExp>))
    }
}

/// `AHDSRShapedSC::initializeLuts` for an `ENVTIME_EXP` range: `log2(1 / timeInSeconds)` over
/// the 0..1 parameter. (Uses `timeInSecondsFromParam`, i.e. `+ C`, as upstream.)
pub fn build_exp_lut<R: RangeProvider>() -> [f32; EXP_LUT_SIZE] {
    let mut lut = [0.0f32; EXP_LUT_SIZE];
    for (i, l) in lut.iter_mut().enumerate() {
        let x = 1.0 * i as f64 / (EXP_LUT_SIZE - 1) as f64;
        let time_in_seconds = ((R::A + x * (R::B - R::A)).exp() + R::C) / R::D;
        let inv_time = 1.0 / time_in_seconds;
        *l = inv_time.log2() as f32;
    }
    lut
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum Stage {
    /// skipped in ADSR
    s_delay,
    s_attack,
    s_hold,
    /// Skipped in DAHD
    s_decay,
    /// Ignored in DAHD
    s_sustain,
    s_release,
    s_analog_residual_decay,
    s_analog_residual_release,
    s_eoc,
    s_complete,
}
pub use Stage::*;

#[derive(Clone)]
pub struct DiscreteStagesEnvelope<const BLOCK_SIZE: usize, R: RangeProvider> {
    pub output: f32,
    pub output_cubed: f32,
    pub eoc_output: f32,
    pub output_cache: [f32; BLOCK_SIZE],
    pub out_block0: f32,
    pub output_cache_cubed: [f32; BLOCK_SIZE],
    pub current: usize,
    pub eoc_countdown: i32,
    pub stage: Stage,
    _r: PhantomData<R>,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> Default for DiscreteStagesEnvelope<BLOCK_SIZE, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> DiscreteStagesEnvelope<BLOCK_SIZE, R> {
    const fn etmin_v() -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_2TWOX => R::ET_MIN,
            DPhaseStrategies::ENVTIME_EXP => 0.0,
        }
    }
    const fn etmax_v() -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_2TWOX => R::ET_MAX,
            DPhaseStrategies::ENVTIME_EXP => 1.0,
        }
    }
    pub const ET_MIN: f32 = Self::etmin_v();
    pub const ET_MAX: f32 = Self::etmax_v();
    pub const ET_SCALE: f32 = Self::ET_MAX - Self::ET_MIN;

    const BLOCK_SIZE_CHECK: () = assert!(
        BLOCK_SIZE >= 8 && (BLOCK_SIZE & (BLOCK_SIZE - 1)) == 0,
        "Block size must be power of 2 8 or above."
    );
    pub const BLOCK_SIZE_INV: f32 = 1.0 / BLOCK_SIZE as f32;

    pub fn new() -> Self {
        #[allow(clippy::let_unit_value)]
        let _ = Self::BLOCK_SIZE_CHECK;
        Self {
            output: 0.0,
            output_cubed: 0.0,
            eoc_output: 0.0,
            output_cache: [0.0; BLOCK_SIZE],
            out_block0: 0.0,
            output_cache_cubed: [0.0; BLOCK_SIZE],
            current: BLOCK_SIZE,
            eoc_countdown: 0,
            stage: s_complete,
            _r: PhantomData,
        }
    }

    pub fn reset_current(&mut self) {
        self.current = BLOCK_SIZE;
        self.eoc_output = 0.0;
        self.eoc_countdown = 0;
    }

    pub fn pre_block_check(&mut self) -> bool {
        if self.stage == s_complete {
            self.output = 0.0;
            return true;
        }

        if self.stage == s_eoc {
            self.output = 0.0;
            self.eoc_output = 1.0;

            self.eoc_countdown -= 1;
            if self.eoc_countdown == 0 {
                self.eoc_output = 0.0;
                self.stage = s_complete;
            }
            return true;
        }
        self.eoc_output = 0.0;

        if (self.stage == s_analog_residual_release || self.stage == s_analog_residual_decay)
            && self.eoc_countdown != 0
        {
            self.eoc_output = 1.0;
            self.eoc_countdown -= 1;
        }
        false
    }

    pub fn shape_target(&self, mut target: f32, ashape: i32, dshape: i32, rshape: i32) -> f32 {
        let shp = if self.stage == s_attack {
            ashape
        } else if self.stage == s_decay {
            dshape
        } else if self.stage == s_release || self.stage == s_analog_residual_release {
            rshape
        } else {
            return target;
        };
        match shp {
            0 => target = target.sqrt(),
            2 => target = target * target * target,
            _ => {}
        }
        target
    }

    pub fn update_block_to(&mut self, target: f32) {
        let d_o = (target - self.out_block0) * Self::BLOCK_SIZE_INV;
        for i in 0..BLOCK_SIZE {
            self.output_cache[i] = self.out_block0 + d_o * i as f32;
            self.output_cache_cubed[i] =
                self.output_cache[i] * self.output_cache[i] * self.output_cache[i];
        }
        self.out_block0 = target;
        self.current = 0;
    }

    pub fn update_block_to_no_cube(&mut self, target: f32) {
        let d_o = (target - self.out_block0) * Self::BLOCK_SIZE_INV;
        for i in 0..BLOCK_SIZE {
            self.output_cache[i] = self.out_block0 + d_o * i as f32;
        }
        self.out_block0 = target;
        self.current = 0;
    }

    #[inline]
    pub fn step(&mut self) {
        // the C++ reads past the cache if step() is called without a refill; clamp instead
        let c = self.current.min(BLOCK_SIZE - 1);
        self.output = self.output_cache[c];
        self.output_cubed = self.output_cache_cubed[c];
        self.current += 1;
    }

    pub fn immediately_silence(&mut self) {
        self.output = 0.0;
        self.output_cubed = 0.0;
        self.stage = s_complete;
        self.eoc_output = 0.0;
        self.eoc_countdown = 0;
        self.current = BLOCK_SIZE;
        self.out_block0 = 0.0;
        self.output_cache = [0.0; BLOCK_SIZE];
        self.output_cache_cubed = [0.0; BLOCK_SIZE];
    }

    pub fn rate_from01(&self, r01: f32) -> f32 {
        // EXP works entirely in normalized params
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_EXP => r01,
            DPhaseStrategies::ENVTIME_2TWOX => r01 * Self::ET_SCALE + Self::ET_MIN,
        }
    }
    pub fn rate_to01(&self, r: f32) -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_EXP => r,
            DPhaseStrategies::ENVTIME_2TWOX => (r - Self::ET_MIN) / Self::ET_SCALE,
        }
    }
    pub fn delta_to01(&self, d: f32) -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_EXP => d,
            DPhaseStrategies::ENVTIME_2TWOX => d / Self::ET_SCALE,
        }
    }
}

/// Shared helper for the analog / digital shape back-outs: `pow(f, 1.0 / 3.0)` evaluated in
/// double as the C++ does (`pow(float, double)`).
#[inline]
pub(crate) fn cbrt_d(f: f32) -> f32 {
    (f as f64).powf(1.0 / 3.0) as f32
}

/// `(int)std::round(samplerate * 0.01)`: the 10 ms end-of-cycle countdown.
#[inline]
pub(crate) fn eoc_samples(samplerate: f32) -> i32 {
    (samplerate as f64 * 0.01).round() as i32
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::SrProvider;
    #[allow(unused_imports)]
    use crate::util::*;

    /// Exact `envelope_rate_linear_nowrap = BLOCK_SIZE * 2^-f / samplerate` provider.
    pub struct ExactSr<const BS: usize> {
        pub sr: f32,
    }
    impl<const BS: usize> SrProvider for ExactSr<BS> {
        fn envelope_rate_linear_nowrap(&self, f: f32) -> f32 {
            (BS as f64 * 2f64.powf(-f as f64) / self.sr as f64) as f32
        }
        fn samplerate(&self) -> f32 {
            self.sr
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Dse = DiscreteStagesEnvelope<16, TenSecondRange>;

    #[test]
    fn ranges() {
        assert_eq!(Dse::ET_MIN, -8.0);
        assert!((Dse::ET_SCALE - 11.32192809489).abs() < 1e-5);
        assert_eq!(
            DiscreteStagesEnvelope::<16, TwentyFiveSecondExp>::ET_SCALE,
            1.0
        );
        let e = Dse::new();
        assert!((e.rate_to01(e.rate_from01(0.3)) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn block_ramp_and_eoc() {
        let mut e = Dse::new();
        e.stage = s_attack;
        e.update_block_to(1.0);
        for i in 0..16 {
            e.step();
            assert!((e.output - i as f32 / 16.0).abs() < 1e-6);
        }
        e.stage = s_eoc;
        e.eoc_countdown = 2;
        assert!(e.pre_block_check());
        assert_eq!(e.eoc_output, 1.0);
        assert!(e.pre_block_check());
        assert_eq!(e.stage, s_complete);
        e.immediately_silence();
        assert_eq!(e.output_cache, [0.0; 16]);
    }

    #[test]
    fn exp_lut_builds() {
        let l = TwentyFiveSecondExp::exp_lut().unwrap();
        assert!(l.iter().all(|x| x.is_finite()));
        assert!(l[0] > l[EXP_LUT_SIZE - 1]);
    }
}
