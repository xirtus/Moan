// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `modulators/AHDSRShapedSC.h` (Copyright 2023 Paul Walker and the
//! Surge Synth Team, various authors; GPL-3.0-or-later).
//!
//! The ShortCircuit shaped (curved-segment) DAHDSR envelope. The C++ `static inline` exp LUT
//! lives behind [`RangeProvider::exp_lut`] and the `thread_local TwoToTheXProvider` is a
//! process-wide lazily built table here (private copy of `tables/TwoToTheXProvider.h`).

use core::ops::{Deref, DerefMut};

use super::discrete_stages_envelope::*;
use super::temposync_support::ZeroOne;
#[allow(unused_imports)]
use crate::util::*;

// ---- private copy of tables::TwoToTheXProvider (TODO(dedupe): bb::two_to_the_x_provider) ----
const TTX_INT_BASE: i32 = -15;
const TTX_PROVIDER_RANGE: usize = 32;
const TTX_N_INTERP: usize = 1001;

struct TwoToTheX {
    base_value: [f32; TTX_PROVIDER_RANGE],
    table_two_to_the: [f32; TTX_N_INTERP],
}

impl TwoToTheX {
    fn build() -> Self {
        let mut s = Self {
            base_value: [0.0; TTX_PROVIDER_RANGE],
            table_two_to_the: [0.0; TTX_N_INTERP],
        };
        for i in 0..TTX_PROVIDER_RANGE {
            s.base_value[i] = 2.0f64.powf((i as i32 + TTX_INT_BASE) as f64) as f32;
        }
        for i in 0..TTX_N_INTERP {
            let frac = i as f64 * 1.0 / (TTX_N_INTERP - 1) as f64;
            s.table_two_to_the[i] = 2.0f64.powf(frac) as f32;
        }
        s
    }

    fn get() -> &'static Self {
        static T: symp_dsp::no_std_math::OnceCell<TwoToTheX> =
            symp_dsp::no_std_math::OnceCell::new();
        T.get_or_init(Self::build)
    }

    #[inline]
    fn two_to_the(&self, x: f32) -> f32 {
        let xb = (x - TTX_INT_BASE as f32).clamp(0.0, TTX_PROVIDER_RANGE as f32);
        // the C++ indexes one past the table at the top of the range; clamp there
        let e = (xb as i16 as usize).min(TTX_PROVIDER_RANGE - 1);
        let a = xb - e as f32;

        let pow2pos = a * (TTX_N_INTERP - 1) as f32;
        let pow2idx = (pow2pos as usize).min(TTX_N_INTERP - 2);
        let pow2frac = pow2pos - pow2idx as f32;
        let pow2v = (1.0 - pow2frac) * self.table_two_to_the[pow2idx]
            + pow2frac * self.table_two_to_the[pow2idx + 1];

        self.base_value[e] * pow2v
    }
}

/// `aShapePositive` picks the sign convention of the attack stage's shape. The kernel treats a
/// positive shape as convex ("mostly 0" - the stage hugs its starting value). For the rising
/// attack that means a positive shape pushes the attack toward 0, while a positive
/// decay/release shape pushes those falling stages toward 1 (via their 1-kernel inversion).
/// Setting `A_SHAPE_POSITIVE = true` flips the attack shape internally so a positive shape
/// pushes *every* stage toward 1, a consistent "+shape => fuller segment" feel. Default false
/// preserves the historical per-stage-asymmetric convention.
#[derive(Clone)]
pub struct AHDSRShapedSC<
    const BLOCK_SIZE: usize,
    R: RangeProvider = TenSecondRange,
    const A_SHAPE_POSITIVE: bool = false,
> {
    pub base: DiscreteStagesEnvelope<BLOCK_SIZE, R>,

    pub last_d_phase_x: f32,
    pub last_d_phase: f32,
    pub last_sr: f32,

    /// set per-block by process_core; consumed by d_phase. temposync_ratio == bpm/120.
    pub temposync_active: bool,
    pub temposync_ratio: f32,

    pub phase: f32,
    pub attack_start_value: f32,
    pub release_start_value: f32,
    pub delay_value: f32,
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const ASP: bool> Deref
    for AHDSRShapedSC<BLOCK_SIZE, R, ASP>
{
    type Target = DiscreteStagesEnvelope<BLOCK_SIZE, R>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<const BLOCK_SIZE: usize, R: RangeProvider, const ASP: bool> DerefMut
    for AHDSRShapedSC<BLOCK_SIZE, R, ASP>
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const ASP: bool> Default
    for AHDSRShapedSC<BLOCK_SIZE, R, ASP>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const BLOCK_SIZE: usize, R: RangeProvider, const A_SHAPE_POSITIVE: bool>
    AHDSRShapedSC<BLOCK_SIZE, R, A_SHAPE_POSITIVE>
{
    pub const N_TABLES: usize = 64;
    pub const N_LUT_POINTS: usize = 256;
    pub const EXP_LUT_SIZE: usize = EXP_LUT_SIZE;

    const ET_SCALE: f32 = DiscreteStagesEnvelope::<BLOCK_SIZE, R>::ET_SCALE;
    const ET_MIN: f32 = DiscreteStagesEnvelope::<BLOCK_SIZE, R>::ET_MIN;

    pub fn new() -> Self {
        Self::initialize_luts();
        Self {
            base: DiscreteStagesEnvelope::new(),
            last_d_phase_x: -1234.56789,
            last_d_phase: 0.0,
            last_sr: 0.0,
            temposync_active: false,
            temposync_ratio: 1.0,
            phase: 0.0,
            attack_start_value: 0.0,
            release_start_value: 0.0,
            delay_value: 0.0,
        }
    }

    pub fn time_in_seconds_from_param(p: f64) -> f64 {
        debug_assert!(R::PHASE_STRATEGY == DPhaseStrategies::ENVTIME_EXP);
        ((R::A + p * (R::B - R::A)).exp() + R::C) / R::D
    }

    pub fn initialize_luts() {
        if R::PHASE_STRATEGY == DPhaseStrategies::ENVTIME_EXP {
            let _ = R::exp_lut();
            let _ = TwoToTheX::get();
        }
    }

    #[inline]
    pub fn is_zero(f: f32) -> bool {
        f < 1e-6
    }

    pub fn attack_from_with_delay(&mut self, from: f32, delay: f32, attack: f32) {
        if Self::is_zero(delay) {
            self.attack_from(from, Self::is_zero(attack));
        } else {
            self.phase = 0.0;
            self.delay_value = from;
            self.base.out_block0 = self.delay_value;
            self.base.stage = s_delay;
        }
    }

    pub fn attack_from(&mut self, fv: f32, skip_attack: bool) {
        if skip_attack {
            self.phase = 0.0;
            self.attack_start_value = fv;
            self.base.out_block0 = 1.0;
            self.base.stage = s_hold;
        } else {
            self.phase = 0.0;
            self.attack_start_value = fv;
            self.base.out_block0 = fv;
            self.base.stage = s_attack;
        }
    }

    #[inline]
    pub fn d_phase<P: SrProvider>(&mut self, sr: &P, x: f32) -> f32 {
        match R::PHASE_STRATEGY {
            DPhaseStrategies::ENVTIME_2TWOX => {
                let rate = sr.envelope_rate_linear_nowrap(x * Self::ET_SCALE + Self::ET_MIN);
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
                        return 1.0; // zero stage -> instant (matches the x==0 convention)
                    }
                    return (BLOCK_SIZE as f64
                        * sr.sample_rate_inv()
                        * 2.0
                        * self.temposync_ratio as f64
                        / beats) as f32;
                }

                if x == 0.0 {
                    return 1.0;
                }

                if x == self.last_d_phase_x && self.last_sr as f64 == sr.sample_rate() {
                    return self.last_d_phase;
                }

                let two_to_x = TwoToTheX::get();

                // First few luts do it exactly
                if x < 2.0 / 1024.0 {
                    let time_in_seconds = ((R::A + x as f64 * (R::B - R::A)).exp() - R::C) / R::D;

                    let check_v = 1.0 / time_in_seconds;

                    let d_phase = (BLOCK_SIZE as f64 * sr.sample_rate_inv() * check_v) as f32;
                    self.last_d_phase_x = x;
                    self.last_d_phase = d_phase;

                    return d_phase;
                }

                let exp_lut = R::exp_lut().expect("ENVTIME_EXP range needs an exp_lut");
                let xp = (x as f64).clamp(0.0, 0.9999999999) * (EXP_LUT_SIZE - 1) as f64;
                let xpi = xp as usize;
                let xpf = xp - xpi as f64;
                let interp = (1.0 - xpf) * exp_lut[xpi] as f64 + xpf * exp_lut[xpi + 1] as f64;
                let res = two_to_x.two_to_the(interp as f32);

                let d_phase = (BLOCK_SIZE as f64 * sr.sample_rate_inv() * res as f64) as f32;

                self.last_d_phase_x = x;
                self.last_d_phase = d_phase;
                self.last_sr = sr.sample_rate() as f32;

                d_phase
            }
        }
    }

    /// from https://martin.ankerl.com/2012/01/25/optimized-approximative-pow-in-c-and-cpp/
    #[inline]
    pub fn fast_pow(a: f64, b: f64) -> f64 {
        let bits = a.to_bits();
        let hi = (bits >> 32) as i32;
        let hi = (b * (hi - 1072632447) as f64 + 1072632447.0) as i32;
        f64::from_bits((hi as u32 as u64) << 32)
    }

    /// Shape is -1,1; phase is 0,1
    #[inline]
    pub fn kernel(&self, p: f32, shape: f32) -> f32 {
        let fshape = shape.abs();
        if fshape < 1e-4 {
            // e^ax-1 -> 1 + ax + (ax)^2/2 + ...
            // so ax + (ax^2)/2 / ( a + a^2/2)
            // but since we square shape anyway we can just
            // drop the second order term here, avoid the divide by zero, and
            // (upstream returns the member phase here, not p)
            return self.phase;
        }

        // TODO: We probably want a LUT or other approximation here
        const SCALE: f32 = 8.0;
        // Square it for better response
        let scsh = SCALE * shape * fshape;
        ((scsh * p).exp() - 1.0) / (scsh.exp() - 1.0)
    }

    #[inline]
    pub fn cross_stage_phase_scale(prior_d_phase: f32, d_phase: f32) -> f32 {
        // We sometimes need to scale back the jump. If attack is super fast and
        // decay is super short for instance we can jump too far in with just + dPhase -= 1
        // so do this by scaling back by the relative phases. But never go further. A slow
        // attack into a quick decay we don't need to push forwards (or it is more risk if we do)
        (d_phase / prior_d_phase).min(1.0)
    }

    #[inline]
    pub fn process_core<P: SrProvider>(
        &mut self,
        sr: &P,
        delay: f32,
        a: f32,
        h: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: f32,
        dshape: f32,
        rshape: f32,
        gate_active: bool,
        needs_curve: bool,
        rate_mul: f32,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.temposync_active = is_temposync;
        self.temposync_ratio = temposync_ratio;
        let mut target: f32;

        // short circuit a bunch of code for the held case
        if self.base.stage == s_sustain && gate_active {
            if needs_curve {
                self.base.update_block_to_no_cube(s);
            } else {
                self.base.out_block0 = s;
                self.base.current = 0;
            }
        }

        if !gate_active && self.base.stage < s_release {
            if r == 0.0 {
                self.base.stage = s_complete;
            } else {
                self.base.stage = s_release;
                if needs_curve {
                    self.release_start_value = self.base.output_cache[0];
                } else {
                    self.release_start_value = self.base.out_block0;
                }
                self.phase = 0.0;
            }
        }

        // Accelerate traversal through the state machien for the 0 case
        if Self::is_zero(delay) && self.base.stage == s_delay {
            self.phase = 0.0;
            self.base.stage = s_attack;
        }
        if Self::is_zero(a) && self.base.stage == s_attack {
            self.phase = 0.0;
            self.base.stage = s_hold;
        }
        if Self::is_zero(h) && self.base.stage == s_hold {
            self.phase = 0.0;
            self.base.stage = s_decay;
        }
        if Self::is_zero(d) && self.base.stage == s_decay {
            self.phase = 0.0;
            self.base.stage = s_sustain;
        }

        match self.base.stage {
            s_delay => {
                let dph = self.d_phase(sr, delay);
                self.phase += rate_mul * dph;

                target = self.delay_value;
                if self.phase > 1.0 {
                    self.phase -= self.phase.floor();
                    if a > 0.0 {
                        let nd = self.d_phase(sr, a);
                        self.phase *= Self::cross_stage_phase_scale(dph, nd);
                        self.attack_start_value = self.delay_value;
                        // If the delay is very very small (so the dphase is big)
                        // then you end up starting too far alng the attack, which
                        // really isn't the intent. So make it so delay->attack start
                        // adjustment gets you at most 2% into the attack. This is just
                        // empirically set by looking at very short delays.
                        //
                        // The above should compensate but leave this here anyway.
                        self.phase = self.phase.min(0.02);
                        self.base.stage = s_attack;
                    } else if h > 0.0 {
                        let nd = self.d_phase(sr, h);
                        self.phase *= Self::cross_stage_phase_scale(dph, nd);
                        self.base.stage = s_hold;
                        target = 1.0;
                    } else if d > 0.0 {
                        let nd = self.d_phase(sr, d);
                        self.phase *= Self::cross_stage_phase_scale(dph, nd);
                        self.base.stage = s_decay;
                        // See above
                        self.phase = self.phase.min(0.02);
                        target = 1.0;
                    } else {
                        self.base.stage = s_sustain;
                        target = s;
                    }
                }
            }
            s_attack => {
                let dph = self.d_phase(sr, a);
                self.phase += rate_mul * dph;
                if self.phase > 1.0 {
                    let ndf = if h > 0.0 {
                        self.base.stage = s_hold;
                        self.d_phase(sr, h)
                    } else {
                        self.base.stage = s_decay;
                        self.d_phase(sr, d)
                    };
                    self.phase -= self.phase.floor();
                    self.phase *= Self::cross_stage_phase_scale(dph, ndf);
                    target = 1.0;
                } else {
                    // A_SHAPE_POSITIVE flips the attack shape so a positive shape pushes this
                    // rising stage toward 1 (see the struct comment). Attack is the only rising
                    // stage, so it is the only one that needs the flip.
                    let ash = if A_SHAPE_POSITIVE { -ashape } else { ashape };
                    target = self.kernel(self.phase, ash) * (1.0 - self.attack_start_value)
                        + self.attack_start_value;
                }
            }
            s_hold => {
                let dph = self.d_phase(sr, h);
                self.phase += rate_mul * dph;

                target = 1.0;
                if self.phase > 1.0 {
                    if d > 0.0 {
                        self.base.stage = s_decay;
                        self.phase -= self.phase.floor();
                        let nd = self.d_phase(sr, d);
                        self.phase *= Self::cross_stage_phase_scale(dph, nd);
                    } else {
                        self.base.stage = s_sustain;
                        target = s;
                    }
                }
            }
            s_decay => {
                let dph = self.d_phase(sr, d);
                self.phase += rate_mul * dph;
                if self.phase > 1.0 {
                    self.base.stage = s_sustain;
                    target = s;
                } else {
                    target = ((1.0 - self.kernel(self.phase, dshape) as f64) * (1.0 - s as f64)
                        + s as f64) as f32;
                }
            }
            s_sustain => {
                target = s;
            }
            s_release => {
                let dph = self.d_phase(sr, r);
                self.phase += rate_mul * dph;
                if self.phase > 1.0 {
                    self.base.stage = s_complete;
                    target = 0.0;
                } else {
                    target = (1.0 - self.kernel(self.phase, rshape)) * self.release_start_value;
                }
            }
            _ => {
                target = 0.0;
            }
        }

        if needs_curve {
            self.base.update_block_to_no_cube(target);
        } else {
            self.base.out_block0 = target;
            self.base.current = 0;
        }
    }

    /// Per-sample call (delay 0).
    #[inline]
    pub fn process<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        h: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: f32,
        dshape: f32,
        rshape: f32,
        gate_active: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        if self.base.pre_block_check() {
            return;
        }

        if self.base.current == BLOCK_SIZE {
            self.process_core(
                sr,
                0.0,
                a,
                h,
                d,
                s,
                r,
                ashape,
                dshape,
                rshape,
                gate_active,
                true,
                1.0,
                is_temposync,
                temposync_ratio,
            );
        }

        self.base.step();
    }

    #[inline]
    pub fn process_block<P: SrProvider>(
        &mut self,
        sr: &P,
        a: f32,
        h: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: f32,
        dshape: f32,
        rshape: f32,
        gate_active: bool,
        needs_curve: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.process_core(
            sr,
            0.0,
            a,
            h,
            d,
            s,
            r,
            ashape,
            dshape,
            rshape,
            gate_active,
            needs_curve,
            1.0,
            is_temposync,
            temposync_ratio,
        );
    }

    #[inline]
    pub fn process_block_with_delay<P: SrProvider>(
        &mut self,
        sr: &P,
        delay: f32,
        a: f32,
        h: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: f32,
        dshape: f32,
        rshape: f32,
        gate_active: bool,
        needs_curve: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.process_core(
            sr,
            delay,
            a,
            h,
            d,
            s,
            r,
            ashape,
            dshape,
            rshape,
            gate_active,
            needs_curve,
            1.0,
            is_temposync,
            temposync_ratio,
        );
    }

    #[inline]
    pub fn process_block_with_delay_and_rate_mul<P: SrProvider>(
        &mut self,
        sr: &P,
        delay: f32,
        a: f32,
        h: f32,
        d: f32,
        s: f32,
        r: f32,
        ashape: f32,
        dshape: f32,
        rshape: f32,
        rate_mul: f32,
        gate_active: bool,
        needs_curve: bool,
        is_temposync: bool,
        temposync_ratio: f32,
    ) {
        self.process_core(
            sr,
            delay,
            a,
            h,
            d,
            s,
            r,
            ashape,
            dshape,
            rshape,
            gate_active,
            needs_curve,
            rate_mul,
            is_temposync,
            temposync_ratio,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sr(f64);
    impl SrProvider for Sr {
        fn envelope_rate_linear_nowrap(&self, f: f32) -> f32 {
            (16.0 * 2f64.powf(-f as f64) / self.0) as f32
        }
        fn samplerate(&self) -> f32 {
            self.0 as f32
        }
    }

    /// 0..1 parameter for a time in seconds in TwentyFiveSecondExp (inverse of dPhase's map)
    fn p_for(t: f64) -> f32 {
        let a = TwentyFiveSecondExp::A;
        let b = TwentyFiveSecondExp::B;
        (((t * TwentyFiveSecondExp::D + TwentyFiveSecondExp::C).ln() - a) / (b - a)) as f32
    }

    #[test]
    fn exp_lut_matches_exact_rate() {
        let sr = Sr(48000.0);
        let mut e = AHDSRShapedSC::<16, TwentyFiveSecondExp>::new();
        for i in 1..100 {
            let x = i as f32 / 100.0;
            let lut = e.d_phase(&sr, x) as f64;
            let t = ((TwentyFiveSecondExp::A
                + x as f64 * (TwentyFiveSecondExp::B - TwentyFiveSecondExp::A))
                .exp()
                + TwentyFiveSecondExp::C)
                / TwentyFiveSecondExp::D;
            let exact = 16.0 / 48000.0 / t;
            // the LUT uses timeInSecondsFromParam (+C) while the x < 2/1024 exact path uses -C,
            // as upstream
            assert!(
                (lut / exact - 1.0).abs() < 2e-3,
                "x {x} lut {lut} exact {exact}"
            );
        }
    }

    #[test]
    fn ahdsr_sustain_release() {
        for srhz in [44100.0f64, 48000.0, 96000.0] {
            let sr = Sr(srhz);
            for shp in [-0.8f32, 0.0, 0.7] {
                let mut e = AHDSRShapedSC::<16, TwentyFiveSecondExp>::new();
                e.attack_from_with_delay(0.0, p_for(0.02), p_for(0.05));
                let (dl, a, h, d, s, r) = (
                    p_for(0.02),
                    p_for(0.05),
                    p_for(0.05),
                    p_for(0.1),
                    0.4f32,
                    p_for(0.2),
                );
                let on = (0.5 * srhz / 16.0) as usize;
                let mut peak = 0.0f32;
                for _ in 0..on {
                    e.process_block_with_delay(
                        &sr, dl, a, h, d, s, r, shp, shp, shp, true, true, false, 1.0,
                    );
                    for v in e.output_cache {
                        assert!(v.is_finite() && (-1e-6..=1.0 + 1e-6).contains(&v));
                        peak = peak.max(v);
                    }
                }
                assert!(peak > 0.99, "peak {peak}");
                assert!((e.out_block0 - s).abs() < 1e-6);
                let mut n = 0;
                while e.stage != s_complete && n < 100000 {
                    e.process_block_with_delay(
                        &sr, dl, a, h, d, s, r, shp, shp, shp, false, true, false, 1.0,
                    );
                    n += 1;
                }
                let t = n as f64 * 16.0 / srhz;
                // C = -2 in the LUT (+C) path shortens times by 2 ms vs the nominal value
                assert!((t - 0.2).abs() < 0.02, "release {t}");
                assert_eq!(e.out_block0, 0.0);
            }
        }
    }

    #[test]
    fn temposync_rate() {
        let sr = Sr(48000.0);
        let mut e = AHDSRShapedSC::<16, TwentyFiveSecondExp>::new();
        e.temposync_active = true;
        e.temposync_ratio = 1.0; // 120 bpm
                                 // quarter note (index 15 in the table) = 0.5 s at 120 bpm
        let x = ZeroOne::zero_one_from_index(16);
        let beats = ZeroOne::beats_from_float(x, true);
        let dp = e.d_phase(&sr, x) as f64;
        let secs = 16.0 / 48000.0 / dp;
        assert!((secs - beats * 0.5).abs() < 1e-6);
    }

    #[test]
    fn two_twox_range_works() {
        let st = crate::storage::Storage::new(48000.0);
        let mut e = AHDSRShapedSC::<{ crate::BLOCK_SIZE }>::new();
        e.attack_from(0.0, false);
        for i in 0..20000 {
            e.process(
                &*st,
                0.3,
                0.2,
                0.3,
                0.5,
                0.3,
                0.2,
                0.2,
                0.2,
                i < 10000,
                false,
                1.0,
            );
            assert!(e.output.is_finite());
        }
        assert_eq!(e.stage, s_complete);
    }

    #[test]
    fn two_twox_temposync_no_panic_and_scales_rate() {
        let st = crate::storage::Storage::new(48000.0);
        let mut e = AHDSRShapedSC::<{ crate::BLOCK_SIZE }>::new();
        e.temposync_active = false;
        let base_rate = e.d_phase(&*st, 0.4);
        e.temposync_active = true;
        e.temposync_ratio = 2.0; // 240 BPM
        let synced_rate = e.d_phase(&*st, 0.4);
        assert!((synced_rate - base_rate * 2.0).abs() < 1e-6);

        e.attack_from(0.0, false);
        for i in 0..4000 {
            e.process(
                &*st,
                0.2,
                0.1,
                0.2,
                0.5,
                0.2,
                0.0,
                0.0,
                0.0,
                i < 1500,
                true,
                1.5,
            );
            assert!(e.output.is_finite());
        }
    }
}
