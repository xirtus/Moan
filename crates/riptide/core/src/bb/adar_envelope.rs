// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/ADAREnvelope.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! ADAREnvelope is an attack decay or a gated attack release envelope, the only difference
//! being a hold-while-gated approach. Times for `process_scaled_ad` are in natural (2^x) units.

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone)]
pub struct ADAREnvelope<const BLOCK_SIZE: usize, R: RangeProvider = TenSecondRange> {
    pub base: DiscreteStagesEnvelope<BLOCK_SIZE, R>,

    pub is_digital: bool,
    pub is_gated: bool,

    pub phase: f32,
    pub start: f32,

    // Analog Mode
    pub v_c1: f32,
    pub v_c1_delayed: f32,
    pub discharge: bool,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> Deref for ADAREnvelope<BLOCK_SIZE, R> {
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> DerefMut for ADAREnvelope<BLOCK_SIZE, R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> Default for ADAREnvelope<BLOCK_SIZE, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> ADAREnvelope<BLOCK_SIZE, R> {
    pub fn new() -> Self {
        Self {
            base: DiscreteStagesEnvelope::new(),
            is_digital: true,
            is_gated: false,
            phase: 0.0,
            start: 0.0,
            v_c1: 0.0,
            v_c1_delayed: 0.0,
            discharge: false,
        }
    }

    pub fn attack_from(&mut self, fv: f32, ashp: i32, id: bool, ig: bool) {
        let mut f = fv;

        if id {
            match ashp {
                // target = sqrt(target);
                0 => f = f * f,
                // target = target * target * target;
                2 => f = cbrt_d(f),
                _ => {}
            }
        }
        self.phase = f;
        self.base.stage = s_attack;
        self.is_digital = id;
        self.is_gated = ig;

        self.v_c1 = f;
        self.v_c1_delayed = f;
        self.discharge = false;

        self.base.reset_current();
    }

    #[inline]
    pub fn step_digital<P: SrProvider, const GATED: bool>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        gate_active: bool,
    ) -> f32 {
        let mut target = 0.0f32;
        match self.base.stage {
            s_attack => {
                self.phase += sr.envelope_rate_linear_nowrap(a);
                if self.phase >= 1.0 {
                    self.phase = 1.0;
                    if GATED {
                        self.base.stage = s_hold;
                    } else {
                        self.base.stage = s_decay;
                    }
                }
                if GATED && !gate_active {
                    self.base.stage = s_decay;
                }
                target = self.phase;
            }
            s_decay => {
                self.phase -= sr.envelope_rate_linear_nowrap(d);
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

    /// Upstream passes `rateFrom01(1)` (not `a`) as the attack here; kept verbatim.
    #[inline]
    pub fn process01_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        _a: f32,
        d: f32,
        ashape: i32,
        dshape: i32,
        gate_active: bool,
    ) {
        let (a, d) = (self.base.rate_from01(1.0), self.base.rate_from01(d));
        self.process_scaled_ad(sr, a, d, ashape, dshape, gate_active);
    }

    #[inline]
    pub fn process_scaled_ad<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        ashape: i32,
        dshape: i32,
        gate_active: bool,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        if self.base.current == BLOCK_SIZE {
            let mut target: f32;
            if self.is_gated && self.base.stage == s_hold {
                target = 1.0;

                if !gate_active {
                    self.phase = 1.0;
                    self.base.stage = s_decay;
                }
            } else if self.is_digital {
                target = if self.is_gated {
                    self.step_digital::<P, true>(sr, a, d, gate_active)
                } else {
                    self.step_digital::<P, false>(sr, a, d, gate_active)
                };
            } else {
                let coeff_offset = 2.0
                    - (sr.samplerate() * DiscreteStagesEnvelope::<BLOCK_SIZE, R>::BLOCK_SIZE_INV)
                        .log2();

                let mut ndc = self.v_c1_delayed >= 0.99999;
                if ndc && !self.discharge {
                    self.phase = 1.0;
                    self.base.stage = if self.is_gated { s_hold } else { s_decay };
                }

                if self.is_gated && !self.discharge {
                    ndc = !gate_active;
                }
                self.discharge = ndc || self.discharge;
                self.v_c1_delayed = self.v_c1;

                const V_GATE: f32 = 1.02;
                let v_attack = if !self.discharge { V_GATE } else { 0.0 };
                let v_decay = if !self.discharge { V_GATE } else { 0.0 };

                // In this case we only need the coefs in their this->stage
                let coef_a = if !self.discharge {
                    2.0f32.powf(0.0f32.min(coeff_offset - a))
                } else {
                    0.0
                };
                let coef_d = if self.discharge {
                    2.0f32.powf(0.0f32.min(coeff_offset - d))
                } else {
                    0.0
                };

                let diff_v_a = 0.0f32.max(v_attack - self.v_c1);
                let diff_v_d = 0.0f32.min(v_decay - self.v_c1);

                self.v_c1 = self.v_c1 + diff_v_a * coef_a + diff_v_d * coef_d;
                target = self.v_c1;

                if self.base.stage == s_decay {
                    self.phase -= sr.envelope_rate_linear_nowrap(d);
                    if self.phase <= 0.0 {
                        self.base.eoc_countdown = eoc_samples(sr.samplerate());
                        self.base.stage = s_analog_residual_decay;
                    }
                }
                if self.v_c1 < 1e-6 && self.discharge {
                    self.v_c1 = 0.0;
                    self.v_c1_delayed = 0.0;
                    self.discharge = false;
                    target = 0.0;
                    if self.base.stage != s_analog_residual_decay {
                        self.base.eoc_countdown = eoc_samples(sr.samplerate());
                        self.base.stage = s_eoc;
                    } else {
                        self.base.stage = s_complete;
                        self.base.eoc_countdown = 0;
                    }
                }
            }

            if self.is_digital {
                target = self.base.shape_target(target, ashape, dshape, 0);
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

    #[test]
    fn adar_modes() {
        for srhz in [44100.0f32, 48000.0, 96000.0] {
            let st = Storage::new(srhz);
            let (a, d) = (0.05f32.log2(), 0.2f32.log2());
            for digital in [true, false] {
                for gated in [false, true] {
                    let mut e = ADAREnvelope::<BS>::new();
                    e.attack_from(0.0, 1, digital, gated);
                    let gate_len = (0.3 * srhz) as usize;
                    let mut n = 0usize;
                    let mut peak = 0.0f32;
                    let mut peak_at = 0;
                    while e.stage != s_complete && n < (5.0 * srhz) as usize {
                        e.process_scaled_ad(&*st, a, d, 1, 1, n < gate_len);
                        assert!(e.output.is_finite() && e.output >= -1e-6 && e.output <= 1.02);
                        if e.output > peak {
                            peak = e.output;
                            peak_at = n;
                        }
                        n += 1;
                    }
                    assert!(peak > 0.99, "peak {peak}");
                    let t = n as f32 / srhz;
                    let tp = peak_at as f32 / srhz;
                    if digital {
                        assert!((tp - 0.05).abs() < 0.01, "peak at {tp}");
                        let expect = if gated {
                            0.3 + 0.2 + 0.01
                        } else {
                            0.05 + 0.2 + 0.01
                        };
                        assert!((t - expect).abs() < 0.01, "g {gated} total {t}");
                    } else {
                        assert!(t > 0.1 && t < 4.0, "analog total {t}");
                    }
                }
            }
        }
    }
}
