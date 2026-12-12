// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/CombulatorEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Input (0), Combs (1-4), Mix (5-10; Tone, Comb 1-3 gains, Pan 2/3),
//! Output (11).
//!
//! Dynamic names (UI): see [`CombulatorEffect::dynamic_name`]; freq2/freq3 are bipolar
//! offsets unless `extend_range` is set.

use alloc::boxed::Box;
use alloc::vec;
use core::f64::consts::PI;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::filter_coeff::{CoeffKind, FilterCoefficientMaker, MAX_FB_COMB_EXTENDED};
use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::{Lag, LipolPsBlock};
use crate::local_bb::misc::{clamp01, clamp1bp, set_extend_range};
use crate::local_bb::noise::correlated_noise_o2mk2_supplied_value;
use crate::local_bb::waveshapers::{WsTables, WsType};

pub const COMBULATOR_NOISE_MIX: usize = 0;
pub const COMBULATOR_FREQ1: usize = 1;
pub const COMBULATOR_FREQ2: usize = 2;
pub const COMBULATOR_FREQ3: usize = 3;
pub const COMBULATOR_FEEDBACK: usize = 4;
pub const COMBULATOR_TONE: usize = 5;
pub const COMBULATOR_GAIN1: usize = 6;
pub const COMBULATOR_GAIN2: usize = 7;
pub const COMBULATOR_GAIN3: usize = 8;
pub const COMBULATOR_PAN2: usize = 9;
pub const COMBULATOR_PAN3: usize = 10;
pub const COMBULATOR_MIX: usize = 11;

const PANLAW_SIZE: usize = 4096; // power of 2 please
const DB_LEN: usize = MAX_FB_COMB_EXTENDED + FIRIPOL_N;

pub struct CombulatorEffect {
    #[allow(dead_code)]
    input: LipolPsBlock,
    mix: LipolPsBlock,
    negone: LipolPsBlock,
    halfband_out: HalfRateFilter,
    halfband_in: HalfRateFilter,
    coeff: [[FilterCoefficientMaker; 2]; 3],
    lp: BiquadFilter,
    hp: BiquadFilter,
    freq: [Lag<true>; 3],
    feedback: Lag<true>,
    gain: [Lag<true>; 3],
    pan2: Lag<true>,
    pan3: Lag<true>,
    tone: Lag<true>,
    noisemix: Lag<true>,
    /// `filterDelay[3][2][MAX_FB_COMB_EXTENDED + FIRipol_N]`, flattened.
    filter_delay: Box<[f32]>,
    wp: [[usize; 2]; 3],
    pan_l: Box<[f32]>,
    pan_r: Box<[f32]>,
    env_a: f32,
    env_r: f32,
    env_v: [f32; 2],
    noise_gen: [[f32; 2]; 2],
    tables: Box<WsTables>,
    /// Patch flag `correctlyTuneCombFilter` (true for patches saved by current versions).
    pub correctly_tune_comb_filter: bool,
    ringout: i32,
    pending_init: bool,
}

impl CombulatorEffect {
    pub fn new(storage: &Storage) -> Self {
        let mut pan_l = vec![0.0f32; PANLAW_SIZE].into_boxed_slice();
        let mut pan_r = vec![0.0f32; PANLAW_SIZE].into_boxed_slice();
        // http://www.cs.cmu.edu/~music/icm-online/readings/panlaws/
        for i in 0..PANLAW_SIZE {
            let piby2 = PI / 2.0;
            let pan_angle = 1.0 * i as f64 / (PANLAW_SIZE - 1) as f64 * piby2;
            pan_l[i] = ((piby2 - pan_angle) / piby2 * pan_angle.cos()).sqrt() as f32;
            pan_r[i] = (pan_angle * pan_angle.sin() / piby2).sqrt() as f32;
        }
        // A very simple envelope follower
        let env = 0.01f64.powf(1.0 / (5.0 * storage.dsamplerate_os * 0.001)) as f32;
        let mut s = Self {
            input: LipolPsBlock::new(),
            mix: LipolPsBlock::new(),
            negone: LipolPsBlock::new(),
            halfband_out: HalfRateFilter::new(6, true),
            halfband_in: HalfRateFilter::new(6, true),
            coeff: Default::default(),
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            freq: [Lag::default(); 3],
            feedback: Lag::default(),
            gain: [Lag::default(); 3],
            pan2: Lag::default(),
            pan3: Lag::default(),
            tone: Lag::default(),
            noisemix: Lag::default(),
            filter_delay: vec![0.0f32; 6 * DB_LEN].into_boxed_slice(),
            wp: [[0; 2]; 3],
            pan_l,
            pan_r,
            env_a: env,
            env_r: env,
            env_v: [0.0; 2],
            noise_gen: [[0.0; 2]; 2],
            tables: WsTables::new_boxed(),
            correctly_tune_comb_filter: true,
            ringout: 0,
            pending_init: false,
        };
        s.lp.set_block_size(BLOCK_SIZE);
        s.hp.set_block_size(BLOCK_SIZE);
        s.mix.set_blocksize(BLOCK_SIZE);
        s
    }

    /// Upstream `DynTexDynamicNameBip::getName` (UI).
    pub fn dynamic_name(p: &[Parameter; N_FX_PARAMS], idx: usize) -> &'static str {
        match idx {
            COMBULATOR_FREQ1 => {
                if p[COMBULATOR_FREQ2].extend_range && p[COMBULATOR_FREQ3].extend_range {
                    "Frequency 1"
                } else {
                    "Center"
                }
            }
            COMBULATOR_FREQ2 => {
                if p[COMBULATOR_FREQ2].extend_range {
                    "Frequency 2"
                } else {
                    "Offset 2"
                }
            }
            COMBULATOR_FREQ3 => {
                if p[COMBULATOR_FREQ3].extend_range {
                    "Frequency 3"
                } else {
                    "Offset 3"
                }
            }
            _ => p[idx].label,
        }
    }

    /// Upstream `DynTexDynamicNameBip::getValue` (UI bipolarity of freq2/freq3).
    pub fn dynamic_bipolar(p: &[Parameter; N_FX_PARAMS], idx: usize) -> bool {
        !p[idx].extend_range
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let fx = &ctx.fx;
        for i in 0..3 {
            if i == 0 {
                self.freq[i].new_value(fx.f(COMBULATOR_FREQ1));
            } else if fx.p(COMBULATOR_FREQ1 + i).extend_range {
                self.freq[i].new_value(fx.f(COMBULATOR_FREQ1 + i));
            } else {
                self.freq[i].new_value(fx.f(COMBULATOR_FREQ1) + fx.f(COMBULATOR_FREQ1 + i));
            }
            self.gain[i].new_value(amp_to_linear(limit_range(
                fx.f(COMBULATOR_GAIN1 + i),
                0.0,
                2.0,
            )));
        }
        self.noisemix.new_value(clamp01(fx.f(COMBULATOR_NOISE_MIX)));
        self.feedback.new_value(fx.f(COMBULATOR_FEEDBACK));
        self.tone.new_value(clamp1bp(fx.f(COMBULATOR_TONE)));
        self.pan2.new_value(clamp1bp(fx.f(COMBULATOR_PAN2)));
        self.pan3.new_value(clamp1bp(fx.f(COMBULATOR_PAN3)));
        self.negone.set_target(-1.0);

        if init {
            for i in 0..3 {
                self.freq[i].instantize();
                self.gain[i].instantize();
            }
            self.feedback.instantize();
            self.pan2.instantize();
            self.pan3.instantize();
            self.tone.instantize();
            self.noisemix.instantize();
            self.mix.set_target(1.0);
            self.mix.instantize();
            self.negone.set_target(-1.0);
            self.negone.instantize();
            self.lp.coeff_instantize();
            self.hp.coeff_instantize();
            self.halfband_out.reset();
            self.halfband_in.reset();
        } else {
            let s = ctx.storage;
            // lowpass range is from MIDI note 136 down to 57 (~21.1 kHz down to 220 Hz)
            // highpass range is from MIDI note 34 to 136 (~61 Hz to ~21.1 kHz)
            let (clo, cmid, chi) = (-12.0f32, 67.0f32, -33.0f32);
            let mut hp_cutoff = chi;
            let mut lp_cutoff = cmid;
            if self.tone.v > 0.0 {
                let tv = self.tone.v;
                hp_cutoff = tv * (cmid - chi) + chi;
            } else {
                let tv = -self.tone.v;
                lp_cutoff = tv * (clo - cmid) + cmid;
            }
            let om = self.lp.calc_omega(s, (lp_cutoff as f64 / 12.0) - 2.0);
            self.lp.coeff_lp(om, 0.707);
            let om = self.hp.calc_omega(s, (hp_cutoff as f64 / 12.0) - 2.0);
            self.hp.coeff_hp(om, 0.707);
        }
    }
}

impl Effect for CombulatorEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.sample_rate_reset(ctx);
        self.setvars(ctx, true);
        self.lp.suspend();
        self.filter_delay.fill(0.0);
        self.env_v = [0.0; 2];
        self.noise_gen = [[0.0; 2]; 2];
    }

    fn sample_rate_reset(&mut self, ctx: &FxCtx) {
        for e in self.coeff.iter_mut() {
            for c in e.iter_mut() {
                c.set_sample_rate_and_block_size(ctx.storage.dsamplerate_os as f32, BLOCK_SIZE_OS);
            }
        }
    }

    fn process(
        &mut self,
        ctx: &FxCtx,
        data_l: &mut [f32; BLOCK_SIZE],
        data_r: &mut [f32; BLOCK_SIZE],
    ) {
        if self.pending_init {
            self.pending_init = false;
            self.init(ctx);
        }
        let s = ctx.storage;
        let fx = &ctx.fx;
        self.setvars(ctx, false);

        let mut os = [[0.0f32; BLOCK_SIZE_OS]; 2];
        {
            let (a, b) = os.split_at_mut(1);
            self.halfband_in
                .process_block_u2(data_l, data_r, &mut a[0], &mut b[0], BLOCK_SIZE_OS);
        }

        let fbscaled =
            (if self.feedback.v < 0.0 { -1.0 } else { 1.0 }) * self.feedback.v.abs().sqrt();
        // tuningAdjusted (freq1 extend_range) only matters with non-12-TET tuning
        for e in 0..3 {
            for c in 0..2 {
                self.coeff[e][c].make_coeffs(
                    self.freq[e].v,
                    fbscaled,
                    CoeffKind::CombPos100Extended,
                    s,
                    self.correctly_tune_comb_filter,
                );
            }
        }

        let mut noise = [0.0f32; 2];
        for sidx in 0..BLOCK_SIZE_OS {
            // Envelope follower update
            for c in 0..2 {
                let v = os[c][sidx];
                let mut e = self.env_v[c];
                if v > e {
                    e = self.env_a * (e - v) + v;
                } else {
                    e = self.env_r * (e - v) + v;
                }
                self.env_v[c] = e;
                let (g0, g1) = self.noise_gen[c].split_at_mut(1);
                noise[c] = self.noisemix.v
                    * 3.0
                    * self.env_v[c]
                    * correlated_noise_o2mk2_supplied_value(
                        &mut g0[0],
                        &mut g1[0],
                        0.0,
                        s.rand_pm1(),
                    );
            }

            // FIXME (upstream) - we want to interpolate the non-integral part
            let pan_index2 = (((limit_range(self.pan2.v, -1.0, 1.0) + 1.0)
                * ((PANLAW_SIZE - 1) / 2) as f32) as i32 as usize)
                & (PANLAW_SIZE - 1);
            let pan_index3 = (((limit_range(self.pan3.v, -1.0, 1.0) + 1.0)
                * ((PANLAW_SIZE - 1) / 2) as f32) as i32 as usize)
                & (PANLAW_SIZE - 1);

            let mut tl = [0.0f32; 3];
            let mut tr = [0.0f32; 3];
            let in_l = os[0][sidx] + noise[0];
            let in_r = os[1][sidx] + noise[1];
            for e in 0..3 {
                let base_l = (e * 2) * DB_LEN;
                let base_r = (e * 2 + 1) * DB_LEN;
                tl[e] = self.coeff[e][0].comb::<MAX_FB_COMB_EXTENDED>(
                    s,
                    &mut self.filter_delay[base_l..base_l + DB_LEN],
                    &mut self.wp[e][0],
                    in_l,
                );
                tr[e] = self.coeff[e][1].comb::<MAX_FB_COMB_EXTENDED>(
                    s,
                    &mut self.filter_delay[base_r..base_r + DB_LEN],
                    &mut self.wp[e][1],
                    in_r,
                );
            }

            let mut mixl = 0.0f32;
            let mut mixr = 0.0f32;
            for i in 0..3 {
                let (mut panl, mut panr) = (0.59f32, 0.59f32);
                if i == 1 {
                    panl = self.pan_l[pan_index2];
                    panr = self.pan_r[pan_index2];
                } else if i == 2 {
                    // The other way!
                    panl = self.pan_l[pan_index3];
                    panr = self.pan_r[pan_index3];
                }
                mixl = (mixl as f64 + (tl[i] * self.gain[i].v * panl) as f64 / 0.59) as f32;
                mixr = (mixr as f64 + (tr[i] * self.gain[i].v * panr) as f64 / 0.59) as f32;
            }
            // soft-clip output for good measure
            os[0][sidx] = self.tables.lookup(WsType::soft, mixl);
            os[1][sidx] = self.tables.lookup(WsType::soft, mixr);

            // lag class only works at BLOCK_SIZE time, so call process every other sample
            if sidx % 2 == 0 {
                for i in 0..3 {
                    self.freq[i].process();
                    self.gain[i].process();
                    if i == 0 {
                        self.feedback.process();
                        self.pan2.process();
                        self.pan3.process();
                        self.tone.process();
                        self.noisemix.process();
                    }
                }
            }
        }

        {
            let (a, b) = os.split_at_mut(1);
            self.halfband_out
                .process_block_d2(&mut a[0], &mut b[0], BLOCK_SIZE_OS);
        }
        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        l.copy_from_slice(&os[0][..BLOCK_SIZE]);
        r.copy_from_slice(&os[1][..BLOCK_SIZE]);

        if !fx.p(COMBULATOR_TONE).deactivated {
            self.lp.process_block(&mut l, &mut r);
            self.hp.process_block(&mut l, &mut r);
        }

        let cm = clamp01(fx.f(COMBULATOR_MIX));
        self.mix.set_target_smoothed(cm);
        self.mix.fade_2_blocks_inplace(data_l, &l, data_r, &r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn get_ringout_decay(&self) -> i32 {
        -1
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for CombulatorEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[COMBULATOR_NOISE_MIX].set_type_with_label(Ct::percent, "Extra Noise");
        p[COMBULATOR_FREQ1].set_type_with_label(Ct::freq_audible_very_low_minval, "Center");
        // freq2/freq3 have dynamic names only upstream; these are the non-extended names
        p[COMBULATOR_FREQ2].set_type_with_label(Ct::pitch_extendable_very_low_minval, "Offset 2");
        p[COMBULATOR_FREQ3].set_type_with_label(Ct::pitch_extendable_very_low_minval, "Offset 3");
        p[COMBULATOR_FEEDBACK].set_type_with_label(Ct::percent_bipolar, "Feedback");
        p[COMBULATOR_TONE].set_type_with_label(Ct::percent_bipolar_deactivatable, "Tone");
        p[COMBULATOR_GAIN1].set_type_with_label(Ct::amplitude, "Comb 1");
        p[COMBULATOR_GAIN2].set_type_with_label(Ct::amplitude, "Comb 2");
        p[COMBULATOR_GAIN3].set_type_with_label(Ct::amplitude, "Comb 3");
        p[COMBULATOR_PAN2].set_type_with_label(Ct::percent_bipolar_pan, "Pan 2");
        p[COMBULATOR_PAN3].set_type_with_label(Ct::percent_bipolar_pan, "Pan 3");
        p[COMBULATOR_MIX].set_type_with_label(Ct::percent, "Mix");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[COMBULATOR_NOISE_MIX].val.f = 0.0;
        p[COMBULATOR_FREQ1].val.f = -9.0;
        p[COMBULATOR_FREQ2].val.f = 0.25;
        set_extend_range(&mut p[COMBULATOR_FREQ2], false);
        p[COMBULATOR_FREQ3].val.f = -0.25;
        set_extend_range(&mut p[COMBULATOR_FREQ3], false);
        p[COMBULATOR_FEEDBACK].val.f = 0.75;
        p[COMBULATOR_TONE].val.f = p[COMBULATOR_TONE].val_max.f;
        p[COMBULATOR_GAIN1].val.f = 0.7937005; // -6 dB on the dot
        p[COMBULATOR_GAIN2].val.f = 0.7937005;
        p[COMBULATOR_GAIN3].val.f = 0.7937005;
        p[COMBULATOR_PAN2].val.f = 0.25;
        p[COMBULATOR_PAN3].val.f = -0.25;
        p[COMBULATOR_TONE].val.f = 0.0;
        p[COMBULATOR_TONE].deactivated = false;
        p[COMBULATOR_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 17 {
            p[COMBULATOR_TONE].deactivated = false;
        }
        if srev <= 20 {
            set_extend_range(&mut p[COMBULATOR_FREQ2], false);
            set_extend_range(&mut p[COMBULATOR_FREQ3], false);
        }
    }
}
