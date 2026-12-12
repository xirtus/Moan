// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/DAREnvelope.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! DAREnvelope is a gated delay attack sustain-at-one release envelope.

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
use super::temposync_support::ZeroOne;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone)]
pub struct DAREnvelope<const BLOCK_SIZE: usize, R: RangeProvider = TenSecondRange> {
    pub base: DiscreteStagesEnvelope<BLOCK_SIZE, R>,
    pub phase: f32,
    pub start: f32,

    /// set per-block by the process methods; consumed by d_phase. temposync_ratio == bpm/120.
    pub temposync_active: bool,
    pub temposync_ratio: f32,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> Deref for DAREnvelope<BLOCK_SIZE, R> {
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> DerefMut for DAREnvelope<BLOCK_SIZE, R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> Default for DAREnvelope<BLOCK_SIZE, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> DAREnvelope<BLOCK_SIZE, R> {
    pub fn new() -> Self {
        Self {
            base: DiscreteStagesEnvelope::new(),
            phase: 0.0,
            start: 0.0,
            temposync_active: false,
            temposync_ratio: 1.0,
        }
    }

    pub fn attack(&mut self, d: f32) {
        self.phase = 0.0;
        if d > 0.0 {
            self.base.stage = s_delay;
        } else {
            self.base.stage = s_attack;
        }

        self.base.reset_current();
    }

    /// The value here is in natural units by now
    #[inline]
    pub fn d_phase<P: SrProvider>(&self, sr: &P, x: f32) -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_2TWOX => {
                let rate = sr.envelope_rate_linear_nowrap(x);
                if self.temposync_active {
                    rate * self.temposync_ratio.max(0.0)
                } else {
                    rate
                }
            }
            DPhaseStrategies::ENVTIME_EXP => {
                if self.temposync_active {
                    // seconds = beats * 60 / bpm; bpm = 120 * ratio; so dPhase =
                    // BLOCK_SIZE * sampleRateInv / seconds = BLOCK_SIZE * sampleRateInv * 2 *
                    // ratio / beats. Use the interpolated (not snapped) beats so a modulated
                    // time glides between notes; an unmodulated, UI-snapped value still lands
                    // exactly on a note.
                    let beats = ZeroOne::interpolated_beats_from_float(x, true);
                    if beats <= 0.0 {
                        return 1.0; // zero stage -> instant
                    }
                    return (BLOCK_SIZE as f64
                        * sr.sample_rate_inv()
                        * 2.0
                        * self.temposync_ratio as f64
                        / beats) as f32;
                }

                let time_in_seconds = ((R::A + x as f64 * (R::B - R::A)).exp() - R::C) / R::D;
                (BLOCK_SIZE as f64 * sr.sample_rate_inv() / time_in_seconds) as f32
            }
        }
    }

    #[inline]
    pub fn step_digital<P: SrProvider, const GATED: bool>(
        &mut self,
        sr: &P,
        d: f32,
        a: f32,
        r: f32,
    ) -> f32 {
        let mut target = 0.0f32;
        match self.base.stage {
            s_delay => {
                self.phase += self.d_phase(sr, d);
                if self.phase >= 1.0 {
                    if GATED {
                        self.phase -= 1.0;
                        self.base.stage = s_attack;
                    } else {
                        self.base.stage = s_eoc;
                        self.base.eoc_countdown = eoc_samples(sr.samplerate());
                    }
                }
            }
            s_attack => {
                self.phase += self.d_phase(sr, a);
                if self.phase >= 1.0 {
                    self.phase = 1.0;
                    if GATED {
                        self.base.stage = s_hold;
                    } else {
                        self.base.stage = s_release;
                    }
                }
                if !GATED {
                    self.base.stage = s_release;
                }
                target = self.phase;
            }
            s_hold => {
                target = 1.0;
                if !GATED {
                    self.base.stage = s_release;
                    self.phase = 1.0;
                }
            }
            s_release => {
                self.phase -= self.d_phase(sr, r);
                if self.phase <= 0.0 {
                    self.phase = 0.0;
                    self.base.stage = s_eoc;
                    self.base.eoc_countdown = eoc_samples(sr.samplerate());
                }
                target = self.phase;
            }
            _ => {}
        }
        target
    }

    #[inline]
    fn step_gated<P: SrProvider>(&mut self, sr: &P, d: f32, a: f32, r: f32, gate: bool) -> f32 {
        if gate {
            self.step_digital::<P, true>(sr, d, a, r)
        } else {
            self.step_digital::<P, false>(sr, d, a, r)
        }
    }

    #[inline]
    pub fn process_block01_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        d: f32,
        a: f32,
        r: f32,
        gate_active: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        let (d, a, r) = (
            self.base.rate_from01(d),
            self.base.rate_from01(a),
            self.base.rate_from01(r),
        );
        self.process_block_scaled_ad(sr, d, a, r, gate_active, is_temposync, temposync_ratio);
    }

    #[inline]
    pub fn process_block_scaled_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        d: f32,
        a: f32,
        r: f32,
        gate_active: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.temposync_active = is_temposync;
        self.temposync_ratio = temposync_ratio;

        if self.base.pre_block_check() {
            return;
        }

        let target = self.step_gated(sr, d, a, r, gate_active);

        self.base.update_block_to(target);
        self.base.step();
    }

    #[inline]
    pub fn process_scaled_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        d: f32,
        a: f32,
        r: f32,
        gate_active: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.temposync_active = is_temposync;
        self.temposync_ratio = temposync_ratio;

        if self.base.pre_block_check() {
            return;
        }

        if self.base.current == BLOCK_SIZE {
            let target = self.step_gated(sr, d, a, r, gate_active);
            self.base.update_block_to(target);
        }

        self.base.step();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Storage;
    use crate::BLOCK_SIZE as BS;

    #[test]
    fn dar_two_twox() {
        for srhz in [44100.0f32, 48000.0, 96000.0] {
            let st = Storage::new(srhz);
            let mut e = DAREnvelope::<BS>::new();
            let (d, a, r) = (0.05f32.log2(), 0.1f32.log2(), 0.2f32.log2());
            // upstream enters the delay stage only for d > 0 (callers pass the 0..1 value)
            e.attack(1.0);
            let mut peak_at = None;
            for n in 0..(0.5 * srhz) as usize {
                e.process_scaled_ad(&*st, d, a, r, true, false, 1.0);
                assert!(e.output.is_finite() && (0.0..=1.0).contains(&e.output));
                if peak_at.is_none() && e.output >= 0.999 {
                    peak_at = Some(n);
                }
            }
            let tp = peak_at.unwrap() as f32 / srhz;
            assert!((tp - 0.15).abs() < 0.01, "peak {tp}");
            let mut n = 0;
            while e.stage != s_complete && n < 100000 {
                e.process_scaled_ad(&*st, d, a, r, false, false, 1.0);
                n += 1;
            }
            let t = n as f32 / srhz;
            assert!((t - 0.21).abs() < 0.01, "release {t}");
            assert_eq!(e.output, 0.0);
        }
    }

    #[test]
    fn dar_exp_and_temposync() {
        struct Sr;
        impl SrProvider for Sr {
            fn envelope_rate_linear_nowrap(&self, _f: f32) -> f32 {
                0.0
            }
            fn samplerate(&self) -> f32 {
                48000.0
            }
        }
        let mut e = DAREnvelope::<16, TwentyFiveSecondExp>::new();
        // x such that (exp(A + x (B-A)) - C)/D = 0.1 s
        let x = ((0.1 * 1000.0 - 2.0f64).ln() - TwentyFiveSecondExp::A)
            / (TwentyFiveSecondExp::B - TwentyFiveSecondExp::A);
        let dp = e.d_phase(&Sr, x as f32) as f64;
        assert!((16.0 / 48000.0 / dp - 0.1).abs() < 1e-5);
        e.temposync_active = true;
        e.temposync_ratio = 1.0;
        let q = ZeroOne::zero_one_from_index(16); // quarter: 0.5 s at 120 bpm
        let dp = e.d_phase(&Sr, q) as f64;
        assert!((16.0 / 48000.0 / dp - 0.5).abs() < 1e-5);
        e.attack(0.0);
        for _ in 0..10000 {
            e.process_block01_ad(&Sr, 0.0, 0.2, 0.3, false, false, 1.0);
            assert!(e.output.is_finite());
        }
        assert_eq!(e.stage, s_complete);
    }

    #[test]
    fn dar_two_twox_temposync_no_panic_and_scales_rate() {
        let st = Storage::new(48000.0);
        let mut e = DAREnvelope::<BS>::new();
        let x = 0.1f32.log2();
        e.temposync_active = false;
        let base_rate = e.d_phase(&*st, x);
        e.temposync_active = true;
        e.temposync_ratio = 1.5; // 180 BPM
        let synced_rate = e.d_phase(&*st, x);
        assert!((synced_rate - base_rate * 1.5).abs() < 1e-6);

        e.attack(0.0);
        for i in 0..4000 {
            e.process_scaled_ad(&*st, -8.0, x, x, i < 1500, true, 1.5);
            assert!(e.output.is_finite());
        }
    }
}
