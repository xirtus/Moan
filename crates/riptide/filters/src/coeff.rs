// SPDX-License-Identifier: GPL-3.0-or-later
//! Filter coefficient maker: port of sst-filters `FilterCoefficientMaker.h` and
//! `FilterCoefficientMaker_Impl.h` (Copyright 2019-2025 the Surge Synth Team; the biquad, SVF,
//! ladder, comb and S&H coefficient code originated in Surge by Claes Johanson / Vember Audio),
//! GPL-3.0-or-later.

use crate::config::{st, FilterType, EXTENDED_COMB, FUT_K35_SATURATIONS, UNMASK_SUBTYPE};
use crate::local_bb::{clampd, clampf, dabs, FIRIPOL_N, FIROFFSET, PI};
use crate::models;
use crate::tuning::TuningProvider;
use crate::unit::FilterUnitState;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

/// `n_cm_coeffs`.
pub const N_CM_COEFFS: usize = 8;

/// `MAX_FB_COMB` (2048 * SST_FILTERS_COMB_EXTENSION_FACTOR(2)); must be 2^n.
pub const MAX_FB_COMB: usize = 2048 * 2;
/// `MAX_FB_COMB_EXTENDED`.
pub const MAX_FB_COMB_EXTENDED: usize = 2048 * 64;

/// Low-pass factor applied to the target coefficients each block.
const SMOOTH: f32 = 0.2;

/// sst `db_to_linear<float>`: full precision 10^(x/20) (not the storage table).
#[inline]
pub(crate) fn db_to_linear_f(x: f32) -> f32 {
    10f32.powf(0.05f32 * x)
}

/// Port of `FilterCoefficientMaker`. One per filter slot per voice.
///
/// The usual per-block flow (mirroring `SurgeVoice::SetQFB` / `GetQFB` and `QuadFilterChain`):
/// 1. [`make_coeffs`](Self::make_coeffs) computes the new target coefficients and, unless this
///    is the first run after [`reset`](Self::reset), low-passes them into `tc` and sets
///    `dc = (tc - c) / block_size`.
/// 2. [`update_state`](Self::update_state) copies `c` and `dc` into the unit state.
/// 3. The unit's process function adds `dc` to its own `c` every sample.
/// 4. [`update_coefficients`](Self::update_coefficients) copies the state's `c` back here, so the
///    next block ramps from where this one ended.
#[derive(Clone, Debug)]
pub struct FilterCoefficientMaker {
    /// Current filter coefficients.
    pub c: [f32; N_CM_COEFFS],
    /// Per-sample coefficient delta.
    pub dc: [f32; N_CM_COEFFS],
    /// "Target" (smoothed) coefficients.
    pub tc: [f32; N_CM_COEFFS],
    /// Last array handed to [`from_direct`](Self::from_direct).
    pub from_direct_last: [f32; N_CM_COEFFS],
    first_run: bool,
    sample_rate: f32,
    sample_rate_inv: f32,
    block_size: i32,
    block_size_inv: f32,
}

impl Default for FilterCoefficientMaker {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterCoefficientMaker {
    pub fn new() -> Self {
        FilterCoefficientMaker {
            c: [0.0; N_CM_COEFFS],
            dc: [0.0; N_CM_COEFFS],
            tc: [0.0; N_CM_COEFFS],
            from_direct_last: [0.0; N_CM_COEFFS],
            first_run: true,
            sample_rate: 48000.0,
            sample_rate_inv: 1.0 / 48000.0,
            block_size: 32,
            block_size_inv: 1.0 / 32.0,
        }
    }

    /// Sets the sample rate and block size. For the synth's filter bank pass the oversampled
    /// voice rate (`dsamplerate_os`) and `BLOCK_SIZE_OS`.
    pub fn set_sample_rate_and_block_size(&mut self, sample_rate: f32, block_size: i32) {
        self.sample_rate = sample_rate;
        self.sample_rate_inv = 1.0 / sample_rate;
        self.block_size = block_size;
        self.block_size_inv = 1.0 / block_size as f32;
    }

    #[inline]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }
    #[inline]
    pub fn sample_rate_inv(&self) -> f32 {
        self.sample_rate_inv
    }
    #[inline]
    pub fn block_size(&self) -> i32 {
        self.block_size
    }

    /// Resets the coefficients to zero; the next `make_coeffs` snaps instead of ramping.
    pub fn reset(&mut self) {
        self.first_run = true;
        self.c = [0.0; N_CM_COEFFS];
        self.dc = [0.0; N_CM_COEFFS];
        self.tc = [0.0; N_CM_COEFFS];
    }

    /// Copies `c` / `dc` (and the sample rate) into a unit state (`updateState`).
    pub fn update_state(&self, state: &mut FilterUnitState) {
        state.c = self.c;
        state.dc = self.dc;
        state.sample_rate = self.sample_rate;
        state.sample_rate_inv = self.sample_rate_inv;
    }

    /// Reads the (ramped) current coefficients back from a unit state (`updateCoefficients`).
    pub fn update_coefficients(&mut self, state: &FilterUnitState) {
        self.c = state.c;
    }

    /// `FromDirect`: install raw coefficients, snapping on the first run, otherwise smoothing the
    /// target and computing the per-sample delta.
    pub fn from_direct(&mut self, n: &[f32; N_CM_COEFFS]) {
        self.from_direct_last = *n;
        if self.first_run {
            self.dc = [0.0; N_CM_COEFFS];
            self.c = *n;
            self.tc = *n;
            self.first_run = false;
        } else {
            for i in 0..N_CM_COEFFS {
                self.tc[i] = (1.0 - SMOOTH) * self.tc[i] + SMOOTH * n[i];
                self.dc[i] = (self.tc[i] - self.c[i]) * self.block_size_inv;
            }
        }
    }

    /// `MakeCoeffs`: compute coefficients for `ty`/`subtype`.
    ///
    /// * `freq`: cutoff in semitones relative to A440 (Surge's cutoff parameter units, 0 = 440 Hz).
    /// * `reso`: resonance, nominally 0..1.
    /// * `tuning_adjusted`: the parameter's `extend_range` flag; with a retuning provider the
    ///   cutoff is remapped through the scale.
    /// * `extra`: comb mix (continuous comb subtypes), OB-Xd morph / Xpander, K35 continuous
    ///   saturation, Cytomic bell/shelf amplitude. `extra2`, `extra3`: unused by current models.
    #[allow(clippy::too_many_arguments)]
    pub fn make_coeffs<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        ty: FilterType,
        subtype: i32,
        provider: &P,
        tuning_adjusted: bool,
        extra: f32,
        _extra2: f32,
        _extra3: f32,
    ) {
        let freq = if tuning_adjusted {
            provider.retune_filter_cutoff(freq)
        } else {
            freq
        };
        let sr = self.sample_rate;
        let sri = self.sample_rate_inv;
        use FilterType::*;
        match ty {
            Lp12 => {
                if subtype == st::Standard {
                    self.coeff_svf(freq, reso, false, provider)
                } else {
                    self.coeff_lp12(freq, reso, subtype, provider)
                }
            }
            Hp12 => {
                if subtype == st::Standard {
                    self.coeff_svf(freq, reso, false, provider)
                } else {
                    self.coeff_hp12(freq, reso, subtype, provider)
                }
            }
            Bp12 => {
                if subtype == st::Standard {
                    self.coeff_svf(freq, reso, false, provider)
                } else if subtype == st::bp12_LegacyDriven {
                    // This used to be missing a break and would fall through to BP24
                    self.coeff_bp12(freq, reso, st::Driven, provider);
                    self.coeff_bp24(freq, reso, st::Driven, provider);
                } else if subtype == st::bp12_LegacyClean {
                    self.coeff_bp12(freq, reso, st::Clean, provider);
                    self.coeff_bp24(freq, reso, st::Clean, provider);
                } else {
                    self.coeff_bp12(freq, reso, subtype, provider)
                }
            }
            Bp24 => {
                if subtype == st::Standard {
                    // this false has been there forever (upstream comment): eternal typo or a
                    // smart choice in some regime
                    self.coeff_svf(freq, reso, false, provider)
                } else {
                    self.coeff_bp24(freq, reso, subtype, provider)
                }
            }
            Notch12 | Notch24 => self.coeff_notch(freq, reso, subtype, provider),
            Apf => self.coeff_apf(freq, reso, subtype, provider),
            Lp24 => {
                if subtype == st::Standard {
                    self.coeff_svf(freq, reso, true, provider)
                } else {
                    self.coeff_lp24(freq, reso, subtype, provider)
                }
            }
            Hp24 => {
                if subtype == st::Standard {
                    self.coeff_svf(freq, reso, true, provider)
                } else {
                    self.coeff_hp24(freq, reso, subtype, provider)
                }
            }
            LpMoog => self.coeff_lp4l(freq, reso, subtype, provider),
            // +ve feedback is the first 2 subtypes, -ve the next 2
            CombPos => self.coeff_comb(freq, reso, subtype, extra, provider),
            CombNeg => self.coeff_comb(freq, reso, subtype + 2, extra, provider),
            SNH => self.coeff_snh(freq, reso, subtype, provider),
            VintageLadder => match subtype {
                st::vintage_type1 | st::vintage_type1_compensated => {
                    models::vintage_ladders::rk::make_coefficients(
                        self,
                        freq,
                        reso,
                        sr,
                        subtype == st::vintage_type1_compensated,
                        provider,
                    )
                }
                st::vintage_type2 | st::vintage_type2_compensated => {
                    models::vintage_ladders::huov::make_coefficients(
                        self,
                        freq,
                        reso,
                        sr,
                        sri,
                        subtype == st::vintage_type2_compensated,
                        provider,
                    )
                }
                st::vintage_type3 | st::vintage_type3_compensated => {
                    models::vintage_ladders::huov2010::make_coefficients(
                        self,
                        freq,
                        reso,
                        sr,
                        sri,
                        subtype == st::vintage_type3_compensated,
                        provider,
                    )
                }
                _ => {}
            },
            // When OB-Xd was split, the old 8 settings (L, B, H, N, L+, B+, H+, N+) became two
            // subtypes per type; reconstruct the old subtype for the coefficient maker.
            ObxdTwoPoleLp => models::obxd::make_coefficients(
                self,
                models::obxd::Poles::TwoPole,
                freq,
                reso,
                subtype * 4,
                sri,
                provider,
                false,
                0.0,
            ),
            ObxdTwoPoleBp => models::obxd::make_coefficients(
                self,
                models::obxd::Poles::TwoPole,
                freq,
                reso,
                subtype * 4 + 1,
                sri,
                provider,
                false,
                0.0,
            ),
            ObxdTwoPoleHp => models::obxd::make_coefficients(
                self,
                models::obxd::Poles::TwoPole,
                freq,
                reso,
                subtype * 4 + 2,
                sri,
                provider,
                false,
                0.0,
            ),
            ObxdTwoPoleN => models::obxd::make_coefficients(
                self,
                models::obxd::Poles::TwoPole,
                freq,
                reso,
                subtype * 4 + 3,
                sri,
                provider,
                false,
                0.0,
            ),
            ObxdFourPole => {
                let use_m = subtype == st::obxd4pole_morph;
                let broken3 = subtype == st::obxd4pole_broken24dB;
                let s = if use_m {
                    0
                } else if broken3 {
                    3
                } else {
                    subtype
                };
                models::obxd::make_coefficients(
                    self,
                    models::obxd::Poles::FourPole,
                    freq,
                    reso,
                    s,
                    sri,
                    provider,
                    use_m,
                    extra,
                )
            }
            ObxdXpander => models::obxd::make_coefficients(
                self,
                models::obxd::Poles::Xpander,
                freq,
                reso,
                0,
                sri,
                provider,
                false,
                extra,
            ),
            K35Lp | K35Hp => {
                let sat = if subtype == st::k35_continuous {
                    extra * FUT_K35_SATURATIONS[st::k35_extreme as usize]
                } else {
                    FUT_K35_SATURATIONS[subtype.clamp(0, 4) as usize]
                };
                models::k35::make_coefficients(
                    self,
                    freq,
                    reso,
                    ty == K35Lp,
                    sat,
                    sr,
                    sri,
                    provider,
                )
            }
            Diode => models::diode_ladder::make_coefficients(self, freq, reso, sr, sri, provider),
            CutoffWarpLp | CutoffWarpHp | CutoffWarpN | CutoffWarpBp | CutoffWarpAp => {
                models::cutoff_warp::make_coefficients(self, freq, reso, ty, subtype, sr, provider)
            }
            ResonanceWarpLp | ResonanceWarpHp | ResonanceWarpN | ResonanceWarpBp
            | ResonanceWarpAp => {
                models::resonance_warp::make_coefficients(self, freq, reso, ty, sr, provider)
            }
            TriPole => models::tripole::make_coefficients(self, freq, reso, ty, sr, provider),
            CytomicSvf => models::cytomic_quadform::make_coefficients(
                self, freq, reso, subtype, sr, sri, provider, extra,
            ),
            CytomicCascadeLp | CytomicCascadeHp | CytomicCascadeBp | CytomicCascadeN
            | CytomicCascadePk | CytomicCascadeAp => {
                models::cytomic_cascade::make_coefficients_quadform(
                    self, freq, reso, subtype, sri, provider,
                )
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------------------------------
    // the original Surge filters
    // ------------------------------------------------------------------------------------------

    fn coeff_svf<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        four_pole: bool,
        p: &P,
    ) {
        let f = (440.0f32 * p.note_to_pitch_ignoring_tuning(freq)) as f64;
        let lim = f * (0.5 * self.sample_rate_inv as f64);
        let f1 = 2.0 * (PI * if lim < 0.11 { lim } else { 0.11 }).sin(); // 2x oversampling

        let reso = clampf(reso, 0.0, 1.0).sqrt() as f64;

        let overshoot = if four_pole { 0.1 } else { 0.15 };
        let mut q1 = 2.0 - reso * (2.0 + overshoot) + f1 * f1 * overshoot * 0.9;
        let lim2 = 2.00 - 1.52 * f1;
        let lim2 = if lim2 < 2.00 { lim2 } else { 2.00 };
        q1 = if lim2 < q1 { lim2 } else { q1 };

        let clip_damp = 0.1 * reso * f1;
        let a = 0.65;
        let gain = 1.0 - a * reso;

        let mut c = [0.0f32; N_CM_COEFFS];
        c[0] = f1 as f32;
        c[1] = q1 as f32;
        c[2] = clip_damp as f32;
        c[3] = gain as f32;
        self.from_direct(&c);
    }

    /// Shared body of the LP/HP/BP 12/24 biquad coefficient makers.
    #[allow(clippy::too_many_arguments)]
    fn finish_biquad(
        &mut self,
        a0inv: f64,
        a1: f64,
        a2: f64,
        b0: f64,
        b1: f64,
        b2: f64,
        gain: f32,
        freq: f32,
        subtype: i32,
    ) {
        let g = gain as f64;
        if subtype == st::Clean {
            self.to_normalized_lattice(
                a0inv,
                a1,
                a2,
                b0 * g,
                b1 * g,
                b2 * g,
                clipscale(freq, subtype) as f64,
            );
        } else {
            self.to_coupled_form(
                a0inv,
                a1,
                a2,
                b0 * g,
                b1 * g,
                b2 * g,
                clipscale(freq, subtype) as f64,
            );
        }
    }

    fn omega<P: TuningProvider + ?Sized>(&self, freq: f32, p: &P) -> (f32, f32) {
        p.note_to_omega_ignoring_tuning(freq, self.sample_rate)
    }

    fn coeff_lp12<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let mut alpha = sinu as f64 * map_2pole_resonance(reso as f64, freq as f64, subtype);
        if subtype != st::Clean {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = (1.0f32 - cosi) as f64 * 0.5;
        let b1 = (1.0f32 - cosi) as f64;
        let b2 = (1.0f32 - cosi) as f64 * 0.5;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_lp24<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let q2inv = map_4pole_resonance(reso as f64, freq as f64, subtype);
        let mut alpha = sinu as f64 * q2inv;
        if subtype != st::Clean {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = (1.0f32 - cosi) as f64 * 0.5;
        let b1 = (1.0f32 - cosi) as f64;
        let b2 = (1.0f32 - cosi) as f64 * 0.5;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_hp12<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let q2inv = map_2pole_resonance(reso as f64, freq as f64, subtype);
        let mut alpha = sinu as f64 * q2inv;
        if subtype != 0 {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = (1.0f32 + cosi) as f64 * 0.5;
        let b1 = (-(1.0f32 + cosi)) as f64;
        let b2 = (1.0f32 + cosi) as f64 * 0.5;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_hp24<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let gain = resoscale(reso, subtype);
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let q2inv = map_4pole_resonance(reso as f64, freq as f64, subtype);
        let mut alpha = sinu as f64 * q2inv;
        if subtype != 0 {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = (1.0f32 + cosi) as f64 * 0.5;
        let b1 = (-(1.0f32 + cosi)) as f64;
        let b2 = (1.0f32 + cosi) as f64 * 0.5;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_bp12<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let mut gain = resoscale(reso, subtype);
        if subtype == st::Driven {
            gain *= 2.0;
        }
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let q2inv = map_2pole_resonance(reso as f64, freq as f64, subtype);
        let q = 0.5 / q2inv;
        let mut alpha = sinu as f64 * q2inv;
        if subtype != 0 {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = q * alpha;
        let b1 = 0.0;
        let b2 = -q * alpha;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_bp24<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let mut gain = resoscale(reso, subtype);
        if subtype == st::Driven {
            gain *= 2.0;
        }
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let q2inv = map_4pole_resonance(reso as f64, freq as f64, subtype);
        let q = 0.5 / q2inv;
        let mut alpha = sinu as f64 * q2inv;
        if subtype != 0 {
            alpha = dmin(alpha, (1.0 - (cosi * cosi) as f64).sqrt() - 0.0001);
        }
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = q * alpha;
        let b1 = 0.0;
        let b2 = -q * alpha;
        self.finish_biquad(a0inv, a1, a2, b0, b1, b2, gain, freq, subtype);
    }

    fn coeff_notch<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        subtype: i32,
        p: &P,
    ) {
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let r = clampd(
            (1.0f32 - (1.0f32 - reso) * (1.0f32 - reso)) as f64,
            0.0,
            1.0,
        );
        let q2inv = if subtype == st::NotchMild {
            1.00 - 0.99 * r
        } else {
            2.5 - 2.49 * r
        };
        let alpha = sinu as f64 * q2inv;
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = 1.0;
        let b1 = (-2.0f32 * cosi) as f64;
        let b2 = 1.0;
        self.to_normalized_lattice(a0inv, a1, a2, b0, b1, b2, 0.005);
    }

    fn coeff_apf<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        _subtype: i32,
        p: &P,
    ) {
        let freq = bound_freq(freq);
        let (sinu, cosi) = self.omega(freq, p);
        let r = clampd(
            (1.0f32 - (1.0f32 - reso) * (1.0f32 - reso)) as f64,
            0.0,
            1.0,
        );
        let q2inv = 2.5 - 2.49 * r;
        let alpha = sinu as f64 * q2inv;
        let a0 = 1.0 + alpha;
        let a0inv = 1.0 / a0;
        let a1 = (-2.0f32 * cosi) as f64;
        let a2 = 1.0 - alpha;
        let b0 = 1.0 - alpha;
        let b1 = (-2.0f32 * cosi) as f64;
        let b2 = 1.0 + alpha;
        self.to_normalized_lattice(a0inv, a1, a2, b0, b1, b2, 0.005);
    }

    fn coeff_lp4l<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        _subtype: i32,
        p: &P,
    ) {
        let gg = clampd(
            440.0 * p.note_to_pitch_ignoring_tuning(freq) as f64 * self.sample_rate_inv as f64,
            0.0,
            0.187,
        );
        let t_b1 = 1.0f32 - (-2.0 * PI * gg).exp() as f32;
        let a = 2.15f32 * clampf(reso, 0.0, 1.0);
        let b = 0.5f32 / (t_b1 * t_b1 * t_b1 * t_b1);
        let q = if b < a { b } else { a };

        let mut c = [0.0f32; N_CM_COEFFS];
        c[0] = 3.0 / (3.0 - q);
        c[1] = t_b1;
        c[2] = q;
        self.from_direct(&c);
    }

    fn coeff_comb<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        isubtype: i32,
        cmix: f32,
        p: &P,
    ) {
        let subtype = isubtype & UNMASK_SUBTYPE;
        let extended = (isubtype & EXTENDED_COMB) != 0;
        let comb_length = if extended {
            MAX_FB_COMB_EXTENDED
        } else {
            MAX_FB_COMB
        } as f32;

        let mut dtime = (1.0f32 / 440.0f32) * p.note_to_pitch_inv_ignoring_tuning(freq);
        dtime *= self.sample_rate;

        // See comment in SurgeStorage and issue #3248
        if !p.correctly_tune_comb_filter() {
            dtime -= FIROFFSET as f32;
        }

        dtime = clampf(dtime, FIRIPOL_N as f32, comb_length - FIRIPOL_N as f32);
        let mut reso = reso;
        if extended {
            // extended use is not from the filter bank so allow greater feedback range
            reso = clampf(reso, -2.0, 2.0);
        } else if subtype == st::comb_continuous_pos || subtype == st::comb_continuous_neg {
            reso = clampf(reso, 0.0, 1.0);
            reso *= if subtype == st::comb_continuous_pos {
                1.0
            } else {
                -1.0
            };
        } else if subtype == st::comb_continuous_posneg {
            reso = (if cmix < 0.0 { -1.0 } else { 1.0 }) * clampf(reso, 0.0, 1.0);
        } else {
            reso = (if subtype & 2 != 0 { -1.0f32 } else { 1.0f32 }) * clampf(reso, 0.0, 1.0);
        }

        let mut c = [0.0f32; N_CM_COEFFS];
        c[0] = dtime;
        c[1] = reso;
        if subtype == st::comb_continuous_pos
            || subtype == st::comb_continuous_neg
            || subtype == st::comb_continuous_posneg
        {
            c[2] = clampf(1.0 - crate::local_bb::fabs(cmix), 0.0, 1.0);
        } else {
            c[2] = if subtype & 1 != 0 { 0.0 } else { 0.5 }; // combmix
        }
        c[3] = 1.0 - c[2];
        self.from_direct(&c);
    }

    fn coeff_snh<P: TuningProvider + ?Sized>(
        &mut self,
        freq: f32,
        reso: f32,
        _subtype: i32,
        p: &P,
    ) {
        let dtime = (1.0f32 / 440.0f32) * p.note_to_pitch_ignoring_tuning(-freq) * self.sample_rate;
        let v1 = 1.0 / dtime;
        let mut c = [0.0f32; N_CM_COEFFS];
        c[0] = v1;
        c[1] = reso;
        self.from_direct(&c);
    }

    #[allow(clippy::too_many_arguments)]
    fn to_normalized_lattice(
        &mut self,
        a0inv: f64,
        a1: f64,
        a2: f64,
        b0: f64,
        b1: f64,
        b2: f64,
        g: f64,
    ) {
        let b0 = b0 * a0inv;
        let b1 = b1 * a0inv;
        let b2 = b2 * a0inv;
        let a1 = a1 * a0inv;
        let a2 = a2 * a0inv;

        let k1 = a1 / (1.0 + a2);
        let k2 = a2;

        let q1 = dabs(1.0 - k1 * k1).sqrt();
        let q2 = dabs(1.0 - k2 * k2).sqrt();

        let v3 = b2;
        let v2 = (b1 - a1 * v3) / q2;
        let v1 = (b0 - k1 * v2 * q2 - k2 * v3) / (q1 * q2);

        let n = [
            k1 as f32, k2 as f32, q1 as f32, q2 as f32, v1 as f32, v2 as f32, v3 as f32, g as f32,
        ];
        self.from_direct(&n);
    }

    #[allow(clippy::too_many_arguments)]
    fn to_coupled_form(&mut self, a0inv: f64, a1: f64, a2: f64, b0: f64, b1: f64, b2: f64, g: f64) {
        let b0 = b0 * a0inv;
        let b1 = b1 * a0inv;
        let b2 = b2 * a0inv;
        let a1 = a1 * a0inv;
        let a2 = a2 * a0inv;

        let mut sq = a1 * a1 - 4.0 * a2;
        let ar = 0.5 * -a1;
        sq = dmin(0.0, sq);
        let mut ai = 0.5 * (-sq).sqrt();
        ai = dmax(ai, 8.0 * 1.192092896e-07f32 as f64);

        let bb1 = b1 - a1 * b0;
        let bb2 = b2 - a2 * b0;

        let d = b0;
        let c1 = bb1;
        let c2 = (bb1 * ar + bb2) / ai;

        let mut n = [0.0f32; N_CM_COEFFS];
        n[0] = ar as f32;
        n[1] = ai as f32;
        n[2] = 1.0;
        n[4] = c1 as f32;
        n[5] = c2 as f32;
        n[6] = d as f32;
        n[7] = g as f32;
        self.from_direct(&n);
    }
}

/// `std::min(a, b)` for doubles.
#[inline(always)]
fn dmin(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}
/// `std::max(a, b)` for doubles.
#[inline(always)]
fn dmax(a: f64, b: f64) -> f64 {
    if a < b {
        b
    } else {
        a
    }
}

/// `clipscale`.
pub fn clipscale(freq: f32, subtype: i32) -> f32 {
    match subtype {
        st::Driven => (1.0f32 / 64.0f32) * db_to_linear_f(freq * 0.55),
        st::Clean => 1.0 / 1024.0,
        _ => 0.0,
    }
}

/// `boundFreq`.
#[inline]
pub fn bound_freq(freq: f32) -> f32 {
    clampf(freq, -55.0, 75.0)
}

/// `Map2PoleResonance`.
pub fn map_2pole_resonance(reso: f64, freq: f64, subtype: i32) -> f64 {
    let mut reso = reso;
    match subtype {
        st::Medium => {
            reso *= dmax(0.0, 1.0 - dmax(0.0, (freq - 58.0) * 0.05));
            0.99 - 1.0 * clampd(1.0 - (1.0 - reso) * (1.0 - reso), 0.0, 1.0)
        }
        st::Driven => {
            reso *= dmax(0.0, 1.0 - dmax(0.0, (freq - 58.0) * 0.05));
            1.0 - 1.05 * clampd(1.0 - (1.0 - reso) * (1.0 - reso), 0.001, 1.0)
        }
        _ => 2.5 - 2.45 * clampd(1.0 - (1.0 - reso) * (1.0 - reso), 0.0, 1.0),
    }
}

/// `Map2PoleResonance_noboost`.
pub fn map_2pole_resonance_noboost(reso: f64, _freq: f64, subtype: i32) -> f64 {
    if subtype == st::Driven {
        1.0 - 0.99 * clampd(1.0 - (1.0 - reso) * (1.0 - reso), 0.001, 1.0)
    } else {
        0.99 - 0.98 * clampd(1.0 - (1.0 - reso) * (1.0 - reso), 0.0, 1.0)
    }
}

/// `Map4PoleResonance`.
pub fn map_4pole_resonance(reso: f64, freq: f64, subtype: i32) -> f64 {
    let mut reso = reso;
    match subtype {
        st::Medium => {
            reso *= dmax(0.0, 1.0 - dmax(0.0, (freq - 58.0) * 0.05));
            0.99 - 0.9949 * clampd(reso, 0.0, 1.0)
        }
        st::Driven => {
            reso *= dmax(0.0, 1.0 - dmax(0.0, (freq - 58.0) * 0.05));
            1.0 - 1.05 * clampd(reso, 0.001, 1.0)
        }
        _ => 2.5 - 2.3 * clampd(reso, 0.0, 1.0),
    }
}

/// `resoscale<float>`.
pub fn resoscale(reso: f32, subtype: i32) -> f32 {
    match subtype {
        st::Medium => 1.0 - 0.75 * reso * reso,
        st::Driven => 1.0 - 0.5 * reso * reso,
        st::Clean => 1.0 - 0.25 * reso * reso,
        _ => 1.0,
    }
}

/// `resoscale4Pole<float>`.
pub fn resoscale_4pole(reso: f32, subtype: i32) -> f32 {
    match subtype {
        st::Medium => 1.0 - 0.75 * reso,
        st::Driven => 1.0 - 0.5 * reso * reso,
        st::Clean => 1.0 - 0.5 * reso,
        _ => 1.0,
    }
}
