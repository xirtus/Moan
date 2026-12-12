// SPDX-License-Identifier: GPL-3.0-or-later
//! Tuning providers for the filter coefficient makers: port of sst-filters `TuningProvider.h`
//! (`detail::BasicTuningProvider`) and sst-basic-blocks `tables/TwoToTheXProvider.h`, plus the
//! adapter that lets the Riptide [`Storage`] act as the provider exactly like `SurgeStorage` does
//! upstream. sst-filters / sst-basic-blocks: Copyright 2019-2025 the Surge Synth Team,
//! GPL-3.0-or-later.

use crate::local_bb::{clampf, OnceCell, PI};
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::Storage;

/// `TuningProvider::MIDI_0_FREQ` (440 * 2^(-69/12)).
pub const MIDI_0_FREQ: f64 = 8.17579891564371;

/// Everything the coefficient makers ask of their tuning provider.
///
/// Pitches are in Surge's semitone units relative to A440 (`note 0` = 440 Hz) unless a method
/// says otherwise. Implemented for [`Storage`] (table based, the Surge behaviour; the
/// `sample_rate` argument of [`note_to_omega_ignoring_tuning`](Self::note_to_omega_ignoring_tuning)
/// is ignored and the table's oversampled rate is used, as in `SurgeStorage`) and for
/// [`BasicTuningProvider`] (pure math, honours `sample_rate`).
pub trait TuningProvider {
    /// 2^(x/12), tuned (Riptide is 12-TET, so identical to the ignoring-tuning variant).
    fn note_to_pitch(&self, x: f32) -> f32;
    /// 2^(x/12).
    fn note_to_pitch_ignoring_tuning(&self, x: f32) -> f32;
    /// 2^(-x/12).
    fn note_to_pitch_inv_ignoring_tuning(&self, x: f32) -> f32;
    /// (sin, cos) of 2 pi min(0.5, 440 * 2^(x/12) / sample_rate).
    fn note_to_omega_ignoring_tuning(&self, x: f32, sample_rate: f32) -> (f32, f32);
    /// Upstream `MakeCoeffs(..., tuningAdjusted = true)` with a provider in `RETUNE_ALL` mode
    /// remaps the cutoff through the current scale. Return the remapped value; the default (and
    /// 12-TET) is the identity.
    fn retune_filter_cutoff(&self, freq: f32) -> f32 {
        freq
    }
    /// Surge patch flag `correctlyTuneCombFilter` (false for patches from before Surge 1.9's
    /// comb tuning fix: the comb delay is then shortened by `FIRoffset` samples).
    fn correctly_tune_comb_filter(&self) -> bool {
        true
    }
}

impl TuningProvider for Storage {
    #[inline]
    fn note_to_pitch(&self, x: f32) -> f32 {
        Storage::note_to_pitch(self, x)
    }
    #[inline]
    fn note_to_pitch_ignoring_tuning(&self, x: f32) -> f32 {
        Storage::note_to_pitch_ignoring_tuning(self, x)
    }
    #[inline]
    fn note_to_pitch_inv_ignoring_tuning(&self, x: f32) -> f32 {
        Storage::note_to_pitch_inv_ignoring_tuning(self, x)
    }
    #[inline]
    fn note_to_omega_ignoring_tuning(&self, x: f32, _sample_rate: f32) -> (f32, f32) {
        Storage::note_to_omega_ignoring_tuning(self, x)
    }
}

/// Wraps any provider to override the comb tuning flag (for legacy patches).
pub struct LegacyCombTuning<'a, P: TuningProvider + ?Sized>(pub &'a P, pub bool);

impl<P: TuningProvider + ?Sized> TuningProvider for LegacyCombTuning<'_, P> {
    fn note_to_pitch(&self, x: f32) -> f32 {
        self.0.note_to_pitch(x)
    }
    fn note_to_pitch_ignoring_tuning(&self, x: f32) -> f32 {
        self.0.note_to_pitch_ignoring_tuning(x)
    }
    fn note_to_pitch_inv_ignoring_tuning(&self, x: f32) -> f32 {
        self.0.note_to_pitch_inv_ignoring_tuning(x)
    }
    fn note_to_omega_ignoring_tuning(&self, x: f32, sr: f32) -> (f32, f32) {
        self.0.note_to_omega_ignoring_tuning(x, sr)
    }
    fn retune_filter_cutoff(&self, freq: f32) -> f32 {
        self.0.retune_filter_cutoff(freq)
    }
    fn correctly_tune_comb_filter(&self) -> bool {
        self.1
    }
}

/// sst-basic-blocks `TwoToTheXProvider`: 2^x by table for x in [-15, 17].
pub struct TwoToTheXProvider {
    base_value: [f32; 32],
    table_two_to_the: [f32; 1001],
}

impl TwoToTheXProvider {
    pub const INT_BASE: i32 = -15;
    pub const PROVIDER_RANGE: i32 = 32;
    pub const N_INTERP: usize = 1001;

    pub fn new() -> Self {
        let mut s = TwoToTheXProvider {
            base_value: [0.0; 32],
            table_two_to_the: [0.0; 1001],
        };
        for i in 0..32 {
            s.base_value[i] = 2f64.powf((i as i32 + Self::INT_BASE) as f64) as f32;
        }
        for i in 0..Self::N_INTERP {
            let frac = i as f64 * 1.0 / (Self::N_INTERP - 1) as f64;
            s.table_two_to_the[i] = 2f64.powf(frac) as f32;
        }
        s
    }

    pub fn two_to_the(&self, x: f32) -> f32 {
        let xb = clampf(x - Self::INT_BASE as f32, 0.0, Self::PROVIDER_RANGE as f32);
        let e = xb as i16 as i32;
        if e >= Self::PROVIDER_RANGE {
            // upstream indexes one past the end here; the value it means is 2^17
            return 131072.0;
        }
        let a = xb - e as f32;
        let pow2pos = a * (Self::N_INTERP - 1) as f32;
        let pow2idx = pow2pos as i32 as usize;
        let pow2frac = pow2pos - pow2idx as f32;
        let nxt = (pow2idx + 1).min(Self::N_INTERP - 1);
        let pow2v = (1.0 - pow2frac) * self.table_two_to_the[pow2idx]
            + pow2frac * self.table_two_to_the[nxt];
        self.base_value[e as usize] * pow2v
    }
}

impl Default for TwoToTheXProvider {
    fn default() -> Self {
        Self::new()
    }
}

static TWO_TO_THE: OnceCell<TwoToTheXProvider> = OnceCell::new();

/// sst-filters `detail::BasicTuningProvider`: 12-TET by math, no tables owned by the caller.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicTuningProvider;

impl BasicTuningProvider {
    #[inline]
    pub fn two_to_the(x: f32) -> f32 {
        TWO_TO_THE.get_or_init(TwoToTheXProvider::new).two_to_the(x)
    }
}

impl TuningProvider for BasicTuningProvider {
    fn note_to_pitch(&self, x: f32) -> f32 {
        self.note_to_pitch_ignoring_tuning(x)
    }
    fn note_to_pitch_ignoring_tuning(&self, x: f32) -> f32 {
        Self::two_to_the(x / 12.0)
    }
    fn note_to_pitch_inv_ignoring_tuning(&self, x: f32) -> f32 {
        Self::two_to_the(-x / 12.0)
    }
    fn note_to_omega_ignoring_tuning(&self, x: f32, sample_rate: f32) -> (f32, f32) {
        let pitch = self.note_to_pitch_ignoring_tuning(x);
        let lim = 440.0 * pitch / sample_rate;
        let arg = 2.0f32 * (PI as f32) * if lim < 0.5 { lim } else { 0.5 };
        (arg.sin(), arg.cos())
    }
}
