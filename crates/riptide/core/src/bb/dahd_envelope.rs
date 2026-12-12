// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/DAHDEnvelope.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! The DAHD envelope provider (digital and analog modes). See [`SrProvider`] for the provider.
//! Note: as upstream, `process(a, d, s, r, ...)` forwards its four time arguments as
//! (delay, attack, hold, decay).

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone)]
pub struct DAHDEnvelope<const BLOCK_SIZE: usize, R: RangeProvider = TenSecondRange> {
    pub base: DiscreteStagesEnvelope<BLOCK_SIZE, R>,

    pub is_digital: bool,
    pub phase: f32,
    pub start: f32,

    // Analog Mode
    pub v_c1: f32,
    pub v_c1_delayed: f32,
    pub discharge: bool,

    pub coeff_offset: f32,
    pub r_from: f32,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> Deref for DAHDEnvelope<BLOCK_SIZE, R> {
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> DerefMut for DAHDEnvelope<BLOCK_SIZE, R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> DAHDEnvelope<BLOCK_SIZE, R> {
    const ET_SCALE: f32 = DiscreteStagesEnvelope::<BLOCK_SIZE, R>::ET_SCALE;
    const ET_MIN: f32 = DiscreteStagesEnvelope::<BLOCK_SIZE, R>::ET_MIN;

    pub fn new<P: SrProvider>(sr: &P) -> Self {
        let mut s = Self {
            base: DiscreteStagesEnvelope::new(),
            is_digital: true,
            phase: 0.0,
            start: 0.0,
            v_c1: 0.0,
            v_c1_delayed: 0.0,
            discharge: false,
            coeff_offset: 0.0,
            r_from: 0.0,
        };
        s.on_sample_rate_changed(sr);
        s
    }

    pub fn on_sample_rate_changed<P: SrProvider>(&mut self, sr: &P) {
        self.coeff_offset = 2.0
            - (sr.samplerate() * DiscreteStagesEnvelope::<BLOCK_SIZE, R>::BLOCK_SIZE_INV).log2();
    }

    pub fn attack_from(&mut self, fv: f32, attack: f32, ashp: i32, isdig: bool) {
        let mut f = fv;

        if isdig {
            match ashp {
                // target = sqrt(target);
                0 => f = f * f,
                // target = target * target * target;
                2 => f = cbrt_d(f),
                _ => {}
            }
        }
        self.phase = f;
        if attack as f64 > 0.0001 {
            self.base.stage = s_delay;
        } else {
            self.base.stage = s_attack;
        }
        self.is_digital = isdig;

        self.v_c1 = f;
        self.v_c1_delayed = f;
        self.discharge = false;

        self.base.reset_current();
    }

    #[inline]
    fn rate<P: SrProvider>(sr: &P, x: f32) -> f32 {
        sr.envelope_rate_linear_nowrap(x * Self::ET_SCALE + Self::ET_MIN)
    }

    #[inline]
    pub fn target_digital_dahd<P: SrProvider>(
        &mut self,
        sr: &P,
        dly: f32,
        a: f32,
        h: f32,
        d: f32,
        _ashape: i32,
        _dshape: i32,
        _rshape: i32,
    ) -> f32 {
        match self.base.stage {
            s_delay => {
                self.phase += Self::rate(sr, dly);
                if self.phase > 1.0 {
                    self.base.stage = s_attack;
                    self.phase -= 1.0;
                    return self.phase;
                }
                0.0
            }
            s_attack => {
                self.phase += Self::rate(sr, a);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_sustain;
                    return 1.0;
                }
                self.phase
            }
            s_sustain => {
                self.phase += Self::rate(sr, h);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_release;
                    return 1.0 - self.phase;
                }
                1.0
            }
            s_release => {
                self.phase += Self::rate(sr, d);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_eoc;
                    self.base.eoc_countdown = eoc_samples(sr.samplerate());
                    return 0.0;
                }
                1.0 - self.phase
            }
            _ => {
                debug_assert!(false);
                0.0
            }
        }
    }

    #[inline]
    pub fn target_analog_dahd<P: SrProvider>(
        &mut self,
        sr: &P,
        dly: f32,
        a: f32,
        h: f32,
        d: f32,
        _ashape: i32,
        _dshape: i32,
        _rshape: i32,
    ) -> f32 {
        if self.base.stage == s_delay {
            self.phase += Self::rate(sr, dly);
            if self.phase > 1.0 {
                self.base.stage = s_attack;
                self.phase -= 1.0;
            }
            return 0.0;
        }

        if self.base.stage == s_sustain {
            self.phase += Self::rate(sr, h);
            if self.phase > 1.0 {
                self.base.stage = s_release;
                self.phase = 1.0;
            }
            return 1.0;
        }

        let ndc = self.v_c1_delayed >= 0.99999;
        if ndc && !self.discharge {
            self.phase = 0.0;
            self.base.stage = s_sustain;
        }

        self.discharge = ndc || self.discharge;
        self.v_c1_delayed = self.v_c1;

        const V_GATE: f32 = 1.02;
        let v_attack = if !self.discharge { V_GATE } else { 0.0 };
        let v_decay = if !self.discharge { V_GATE } else { 0.0 };

        // In this case we only need the coefs in their stage
        let coef_a = if !self.discharge {
            2.0f32.powf(0.0f32.min(self.coeff_offset - (a * Self::ET_SCALE + Self::ET_MIN)))
        } else {
            0.0
        };
        let coef_d = if self.discharge {
            2.0f32.powf(0.0f32.min(self.coeff_offset - (d * Self::ET_SCALE + Self::ET_MIN)))
        } else {
            0.0
        };

        let diff_v_a = 0.0f32.max(v_attack - self.v_c1);
        let diff_v_d = 0.0f32.min(v_decay - self.v_c1);

        self.v_c1 = self.v_c1 + diff_v_a * coef_a + diff_v_d * coef_d;
        let mut res = self.v_c1;

        if self.base.stage == s_release {
            self.phase -= Self::rate(sr, d);
            if self.phase <= 0.0 {
                self.base.eoc_countdown = eoc_samples(sr.samplerate());
                self.base.stage = s_analog_residual_release;
            }
        }
        if self.v_c1 < 1e-6 && self.discharge {
            self.v_c1 = 0.0;
            self.v_c1_delayed = 0.0;
            self.discharge = false;
            res = 0.0;
            if self.base.stage != s_analog_residual_release {
                self.base.eoc_countdown = eoc_samples(sr.samplerate());
                self.base.stage = s_eoc;
            } else {
                self.base.stage = s_complete;
                self.base.eoc_countdown = 0;
            }
        }
        if self.base.stage == s_sustain {
            1.0
        } else {
            res
        }
    }

    /// Per-sample call. The time arguments are (delay, attack, hold, decay) despite the
    /// upstream names; `_gate_active` is unused upstream too.
    #[inline]
    pub fn process<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: i32,
        dshape: i32,
        rshape: i32,
        _gate_active: bool,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        if self.base.current == BLOCK_SIZE {
            let mut target = if self.is_digital {
                self.target_digital_dahd(sr, a, d, s, r, ashape, dshape, rshape)
            } else {
                self.target_analog_dahd(sr, a, d, s, r, 1, 1, 1)
            };

            if self.is_digital {
                target = self.base.shape_target(target, ashape, dshape, rshape);
            }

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

    fn rate01(seconds: f32) -> f32 {
        type D = DiscreteStagesEnvelope<BS, TenSecondRange>;
        (seconds.log2() - D::ET_MIN) / D::ET_SCALE
    }

    #[test]
    fn dahd_runs_to_completion() {
        for srhz in [44100.0f32, 48000.0, 96000.0] {
            for digital in [true, false] {
                let st = Storage::new(srhz);
                let mut env = DAHDEnvelope::<BS>::new(&*st);
                let (dl, a, h, d) = (rate01(0.05), rate01(0.05), rate01(0.1), rate01(0.2));
                env.attack_from(0.0, 1.0, 1, digital);
                assert_eq!(env.stage, s_delay);
                let mut n = 0usize;
                let mut peak = 0.0f32;
                let mut peak_at = 0usize;
                while env.stage != s_complete && n < (3.0 * srhz) as usize {
                    env.process(&*st, dl, a, h, d, 1, 1, 1, true);
                    assert!(env.output.is_finite() && env.output >= -1e-6 && env.output <= 1.02);
                    if env.output > peak {
                        peak = env.output;
                        peak_at = n;
                    }
                    n += 1;
                }
                let t = n as f32 / srhz;
                assert!(peak > 0.99);
                let tp = peak_at as f32 / srhz;
                if digital {
                    // delay + attack = 0.1 s; total 0.4 s + 10 ms eoc
                    assert!((tp - 0.1).abs() < 0.01, "peak at {tp}");
                    assert!((t - 0.41).abs() < 0.01, "total {t}");
                } else {
                    assert!(t > 0.2 && t < 2.5, "analog total {t}");
                }
                assert!(env.output.abs() < 1e-5);
            }
        }
    }
}
