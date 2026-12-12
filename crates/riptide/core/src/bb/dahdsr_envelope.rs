// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/DAHDSREnvelope.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! A gated delay / attack / hold / decay / sustain / release envelope. Time arguments of the
//! `*ScaledAD` calls are in natural (2^x) units; `process_block01_ad` takes 0..1 values.

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone)]
pub struct DAHDSREnvelope<
    const BLOCK_SIZE: usize,
    R: RangeProvider = TenSecondRange,
    const PROCESS_EVERY_SAMPLE: bool = true,
> {
    pub base: DiscreteStagesEnvelope<BLOCK_SIZE, R>,
    pub phase: f32,
    pub start: f32,
    pub release_scale: f32,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const PES: bool> Deref
    for DAHDSREnvelope<BLOCK_SIZE, R, PES>
{
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider, const PES: bool> DerefMut
    for DAHDSREnvelope<BLOCK_SIZE, R, PES>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const PES: bool> Default
    for DAHDSREnvelope<BLOCK_SIZE, R, PES>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const PROCESS_EVERY_SAMPLE: bool>
    DAHDSREnvelope<BLOCK_SIZE, R, PROCESS_EVERY_SAMPLE>
{
    pub fn new() -> Self {
        Self {
            base: DiscreteStagesEnvelope::new(),
            phase: 0.0,
            start: 0.0,
            release_scale: 1.0,
        }
    }

    pub fn attack(&mut self, d: f32) {
        self.phase = 0.0;
        self.release_scale = 1.0;
        if d > 0.0 {
            self.base.stage = s_delay;
        } else {
            self.base.stage = s_attack;
        }

        self.base.reset_current();
    }

    #[inline]
    pub fn step_digital<P: SrProvider, const GATED: bool>(
        &mut self,
        sr: &P,
        dl: f32,
        a: f32,
        h: f32,
        dc: f32,
        s: f32,
        r: f32,
    ) -> f32 {
        let mut target = 0.0f32;
        match self.base.stage {
            s_delay => {
                self.phase += sr.envelope_rate_linear_nowrap(dl);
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
                self.phase += sr.envelope_rate_linear_nowrap(a);
                target = self.phase;
                if !GATED {
                    self.base.stage = s_release;
                } else if self.phase >= 1.0 {
                    target = 1.0;
                    self.base.stage = s_hold;
                    self.phase -= 1.0;
                }
            }
            s_hold => {
                self.phase += sr.envelope_rate_linear_nowrap(h);

                target = 1.0;
                if !GATED {
                    self.base.stage = s_release;
                    self.phase = 1.0;
                } else if self.phase >= 1.0 {
                    self.base.stage = s_decay;
                    self.phase -= 1.0;
                }
            }
            s_decay => {
                self.phase += sr.envelope_rate_linear_nowrap(dc);
                target = (1.0 - self.phase) * (1.0 - s) + s;
                if !GATED {
                    self.base.stage = s_release;
                    self.phase = 1.0;
                    self.release_scale = target;
                } else if self.phase >= 1.0 {
                    self.phase = 1.0;
                    target = s;
                    self.base.stage = s_sustain;
                }
            }
            s_sustain => {
                target = s;
                if !GATED {
                    self.base.stage = s_release;
                    self.release_scale = s;
                    self.phase = 1.0;
                }
            }
            s_release => {
                self.phase -= sr.envelope_rate_linear_nowrap(r);
                if self.phase <= 0.0 {
                    self.phase = 0.0;
                    self.base.stage = s_eoc;
                    self.base.eoc_countdown = eoc_samples(sr.samplerate());
                }
                target = self.phase * self.release_scale;
            }
            _ => {}
        }
        target
    }

    #[inline]
    fn step_gated<P: SrProvider>(
        &mut self,
        sr: &P,
        dl: f32,
        a: f32,
        h: f32,
        dc: f32,
        s: f32,
        r: f32,
        gate_active: bool,
    ) -> f32 {
        if gate_active {
            self.step_digital::<P, true>(sr, dl, a, h, dc, s, r)
        } else {
            self.step_digital::<P, false>(sr, dl, a, h, dc, s, r)
        }
    }

    #[inline]
    pub fn process_block01_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        dl: f32,
        a: f32,
        h: f32,
        dc: f32,
        s: f32,
        r: f32,
        gate_active: bool,
    ) {
        let b = &self.base;
        let (dl, a, h, dc, r) = (
            b.rate_from01(dl),
            b.rate_from01(a),
            b.rate_from01(h),
            b.rate_from01(dc),
            b.rate_from01(r),
        );
        self.process_block_scaled_ad(sr, dl, a, h, dc, s, r, gate_active);
    }

    #[inline]
    pub fn process_block_scaled_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        dl: f32,
        a: f32,
        h: f32,
        dc: f32,
        s: f32,
        r: f32,
        gate_active: bool,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        let target = self.step_gated(sr, dl, a, h, dc, s, r, gate_active);

        self.base.update_block_to(target);
        self.base.step();
    }

    #[inline]
    pub fn process_scaled_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        dl: f32,
        a: f32,
        h: f32,
        dc: f32,
        s: f32,
        r: f32,
        gate_active: bool,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        if !PROCESS_EVERY_SAMPLE || self.base.current == BLOCK_SIZE {
            let target = self.step_gated(sr, dl, a, h, dc, s, r, gate_active);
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
    fn dahdsr_sustain_and_release() {
        for srhz in [44100.0f32, 48000.0, 96000.0] {
            let st = Storage::new(srhz);
            let mut env = DAHDSREnvelope::<BS>::new();
            // natural units: time = 2^x s
            let (dl, a, h, dc, s, r) = (
                0.05f32.log2(),
                0.05f32.log2(),
                0.05f32.log2(),
                0.1f32.log2(),
                0.6f32,
                0.2f32.log2(),
            );
            env.attack(1.0); // delay stage is entered for d > 0
            let on = (0.6 * srhz) as usize;
            let mut peak = 0.0f32;
            for _ in 0..on {
                env.process_scaled_ad(&*st, dl, a, h, dc, s, r, true);
                assert!(env.output.is_finite());
                peak = peak.max(env.output);
            }
            assert!(peak > 0.99);
            assert!((env.output - s).abs() < 1e-3, "sustain {}", env.output);
            let mut n = 0usize;
            while env.stage != s_complete && n < (2.0 * srhz) as usize {
                env.process_scaled_ad(&*st, dl, a, h, dc, s, r, false);
                assert!(env.output >= 0.0 && env.output <= s + 1e-6);
                n += 1;
            }
            let t = n as f32 / srhz;
            assert!((t - 0.21).abs() < 0.01, "release {t}");
            assert_eq!(env.output, 0.0);
        }
    }
}
