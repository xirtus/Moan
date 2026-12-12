// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/ADSREnvelope.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! The ADSR envelope provider (digital and analog modes). The `SRProvider` is passed per call;
//! see [`SrProvider`]: `envelope_rate_linear_nowrap(v)` is `BLOCK_SIZE * 2^-v / samplerate`,
//! usually a table lookup like in `SurgeStorage`.

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
#[allow(unused_imports)]
use crate::util::*;

#[derive(Clone)]
pub struct ADSREnvelope<const BLOCK_SIZE: usize, R: RangeProvider = TenSecondRange> {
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

impl<const BLOCK_SIZE: usize, R: RangeProvider> Deref for ADSREnvelope<BLOCK_SIZE, R> {
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider> DerefMut for ADSREnvelope<BLOCK_SIZE, R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider> ADSREnvelope<BLOCK_SIZE, R> {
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

    pub fn attack_from(&mut self, fv: f32, _attack: f32, ashp: i32, isdig: bool) {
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
        self.base.stage = s_attack;
        self.is_digital = isdig;

        self.v_c1 = f;
        self.v_c1_delayed = f;
        self.discharge = false;

        self.base.reset_current();
    }

    #[inline]
    pub fn target_digital_adsr<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        s: f32,
        r: f32,
        _ashape: i32,
        dshape: i32,
        rshape: i32,
        gate_active: bool,
    ) -> f32 {
        if !gate_active && self.base.stage < s_release {
            self.r_from = self.base.output;

            match rshape {
                0 => self.r_from = self.r_from * self.r_from,
                2 => self.r_from = cbrt_d(self.r_from),
                _ => {}
            }

            self.base.stage = s_release;
            self.phase = 0.0;
        }
        match self.base.stage {
            s_attack => {
                self.phase += sr.envelope_rate_linear_nowrap(a * Self::ET_SCALE + Self::ET_MIN);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_decay;
                    return 1.0;
                }
                self.phase
            }
            s_decay => {
                self.phase += sr.envelope_rate_linear_nowrap(d * Self::ET_SCALE + Self::ET_MIN);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_sustain;
                    return s;
                }
                let mut ss = s;
                match dshape {
                    0 => ss = ss * ss,
                    2 => ss = cbrt_d(ss),
                    _ => {}
                }

                let d_norm = 1.0 - self.phase;
                // (float) * (1.0 - S) + S evaluates in double, then truncates back to float
                let d_norm = (d_norm as f64 * (1.0 - ss as f64) + ss as f64) as f32;
                // FIXME - deal with shapes
                d_norm
            }
            s_sustain => s,
            s_release => {
                self.phase += sr.envelope_rate_linear_nowrap(r * Self::ET_SCALE + Self::ET_MIN);
                if self.phase > 1.0 {
                    self.phase = 0.0;
                    self.base.stage = s_eoc;
                    self.base.eoc_countdown = eoc_samples(sr.samplerate());
                    return 0.0;
                }
                self.r_from * (1.0 - self.phase)
            }
            _ => {
                debug_assert!(false);
                0.0
            }
        }
    }

    #[inline]
    pub fn target_analog_adsr<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: i32,
        dshape: i32,
        rshape: i32,
        gate_active: bool,
    ) -> f32 {
        let coef_a =
            2.0f32.powf(0.0f32.min(self.coeff_offset - (a * Self::ET_SCALE + Self::ET_MIN)));
        let coef_d =
            2.0f32.powf(0.0f32.min(self.coeff_offset - (d * Self::ET_SCALE + Self::ET_MIN)));
        let coef_r = if self.base.stage >= s_eoc {
            6.0
        } else {
            2.0f32.powf(0.0f32.min(self.coeff_offset - (r * Self::ET_SCALE + Self::ET_MIN)))
        };

        let v_cc = 1.01f32;
        let v_gate = if gate_active { v_cc } else { 0.0 };

        // discharge = SIMD_MM(and_ps)(SIMD_MM(or_ps)(SIMD_MM(cmpgt_ss)(v_c1_delayed, one),
        // discharge), v_gate);
        self.discharge = (self.v_c1_delayed >= 1.0 || self.discharge) && gate_active;
        self.v_c1_delayed = self.v_c1;

        if self.base.stage == s_attack {
            self.phase += sr.envelope_rate_linear_nowrap(a * Self::ET_SCALE + Self::ET_MIN);
            if self.phase > 1.0 {
                self.base.stage = s_decay;
                self.phase = 0.0;
                self.discharge = true;
            }
        }

        let sparm = s.clamp(0.0, 1.0);
        let mut ss = sparm; // * sparm;
        match dshape {
            0 => ss = ss * ss,
            2 => ss = cbrt_d(ss),
            _ => {}
        }

        let v_attack = if self.discharge { 0.0 } else { v_gate };
        let v_decay = if self.discharge { ss } else { v_cc };
        let v_release = v_gate;

        let diff_v_a = 0.0f32.max(v_attack - self.v_c1);
        let diff_v_d = if self.discharge && gate_active {
            v_decay - self.v_c1
        } else {
            0.0f32.min(v_decay - self.v_c1)
        };
        let diff_v_r = 0.0f32.min(v_release - self.v_c1);

        self.v_c1 += diff_v_a * coef_a;
        self.v_c1 += diff_v_d * coef_d;
        self.v_c1 += diff_v_r * coef_r;

        if self.base.stage <= s_decay && !gate_active {
            let backout_shape = if self.base.stage == s_decay {
                dshape
            } else {
                ashape
            };
            // Back out the D scaling
            match backout_shape {
                0 => self.v_c1 = self.v_c1.sqrt(),
                2 => self.v_c1 = self.v_c1 * self.v_c1 * self.v_c1,
                _ => {}
            }

            self.base.stage = s_release;

            // put in the R scaling
            match rshape {
                0 => self.v_c1 = self.v_c1 * self.v_c1,
                2 => self.v_c1 = cbrt_d(self.v_c1), // fixme faster glitch
                _ => {}
            }
            self.phase = 0.0;
        }

        if self.base.stage == s_release {
            self.phase += sr.envelope_rate_linear_nowrap(r * Self::ET_SCALE + Self::ET_MIN);
            if self.phase > 1.0 {
                self.base.stage = s_analog_residual_release;
                self.base.eoc_countdown = eoc_samples(sr.samplerate());
            }
        }

        let mut res = self.v_c1;
        if !gate_active && !self.discharge && self.v_c1 < 1e-6 {
            if self.base.stage != s_analog_residual_release {
                res = 0.0;
                self.base.eoc_countdown = eoc_samples(sr.samplerate());
                self.base.stage = s_eoc;
            } else {
                self.base.stage = s_complete;
                self.base.eoc_countdown = 0;
            }
        }

        res
    }

    /// Per-sample call; recomputes the target once per `BLOCK_SIZE` samples.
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
        gate_active: bool,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        if self.base.current == BLOCK_SIZE {
            let mut target = if self.is_digital {
                self.target_digital_adsr(sr, a, d, s, r, ashape, dshape, rshape, gate_active)
            } else {
                self.target_analog_adsr(sr, a, d, s, r, 1, 1, 1, gate_active)
            };

            if self.is_digital {
                target = self.base.shape_target(target, ashape, dshape, rshape);
            }

            self.base.update_block_to(target);
        }

        self.base.step();
    }

    /// Once-per-block call; `output_cache` then holds the block.
    #[inline]
    pub fn process_block<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: i32,
        dshape: i32,
        rshape: i32,
        gate_active: bool,
    ) {
        self.base.current = BLOCK_SIZE;
        self.process(sr, a, d, s, r, ashape, dshape, rshape, gate_active);
        if self.base.stage == s_complete || self.base.stage == s_eoc {
            self.base.output_cache = [0.0; BLOCK_SIZE];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Storage;
    use crate::BLOCK_SIZE as BS;

    fn rate01(seconds: f32) -> f32 {
        // envelope time t = 2^x seconds; normalised a = (x - etMin) / etScale
        type D = DiscreteStagesEnvelope<BS, TenSecondRange>;
        (seconds.log2() - D::ET_MIN) / D::ET_SCALE
    }

    fn run(sr_hz: f32, digital: bool) {
        let st = Storage::new(sr_hz);
        let mut env = ADSREnvelope::<BS, TenSecondRange>::new(&*st);
        env.attack_from(0.0, 0.0, 1, digital);
        let (a, d, s, r) = (rate01(0.1), rate01(0.1), 0.5, rate01(0.2));
        let mut n = 0usize;
        // gate on for 0.5 s
        let on = (0.5 * sr_hz) as usize;
        let mut peak = 0.0f32;
        while n < on {
            env.process(&*st, a, d, s, r, 1, 1, 1, true);
            assert!(env.output.is_finite());
            peak = peak.max(env.output);
            n += 1;
        }
        assert!(peak > 0.95, "peak {peak}");
        assert!((env.output - 0.5).abs() < 0.02, "sustain {}", env.output);
        // release: about 0.2 s (analog decays exponentially, so allow more)
        let mut rel = 0usize;
        while env.stage != s_complete && rel < (5.0 * sr_hz) as usize {
            env.process(&*st, a, d, s, r, 1, 1, 1, false);
            assert!(env.output.is_finite() && env.output >= -1e-6 && env.output <= 1.02);
            rel += 1;
        }
        let t = rel as f32 / sr_hz;
        assert!(env.output.abs() < 1e-5);
        env.process(&*st, a, d, s, r, 1, 1, 1, false);
        assert_eq!(env.output, 0.0);
        if digital {
            // 0.2 s release + 10 ms eoc
            assert!((t - 0.21).abs() < 0.01, "release time {t}");
        } else {
            assert!(t > 0.1 && t < 1.5, "analog release time {t}");
        }
    }

    #[test]
    fn adsr_reaches_sustain_and_releases() {
        for sr in [44100.0, 48000.0, 96000.0] {
            run(sr, true);
            run(sr, false);
        }
    }

    #[test]
    fn adsr_shapes_finite() {
        let st = Storage::new(48000.0);
        for sh in 0..3 {
            for dig in [true, false] {
                let mut env = ADSREnvelope::<BS>::new(&*st);
                env.attack_from(0.3, 0.0, sh, dig);
                for i in 0..20000 {
                    env.process_block(&*st, 0.2, 0.3, 0.4, 0.2, sh, sh, sh, i < 10000);
                    for v in env.output_cache {
                        assert!(v.is_finite());
                    }
                }
            }
        }
    }

    /// Dumps the scenario of `/private/tmp/claude-501/riptide-ref/bb-mod/ref.cpp` for the C++
    /// comparison (`cargo test ... -- --ignored dump_ref`).
    #[test]
    #[ignore]
    fn dump_ref_adsr() {
        use super::super::discrete_stages_envelope::test_support::ExactSr;
        use std::io::Write;
        let mut f =
            std::fs::File::create("/private/tmp/claude-501/riptide-ref/bb-mod/rust_adsr.txt")
                .unwrap();
        for srv in [44100.0f32, 48000.0, 96000.0] {
            let sr = ExactSr::<16> { sr: srv };
            for dig in [false, true] {
                for sh in [[1, 1, 1], [0, 2, 0]] {
                    let mut env = ADSREnvelope::<16>::new(&sr);
                    env.attack_from(0.0, 0.0, sh[0], dig);
                    for i in 0..80000 {
                        env.process(&sr, 0.3, 0.4, 0.6, 0.35, sh[0], sh[1], sh[2], i < 30000);
                        writeln!(f, "{:.9e}", env.output).unwrap();
                    }
                }
            }
        }
    }
}
