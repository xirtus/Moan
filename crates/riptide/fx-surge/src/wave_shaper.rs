// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/WaveShaperEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Pre-Shaper (0-1), Shaper (2-4), Post-Shaper (5-6), Output (7-8).

use alloc::boxed::Box;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::{Lag, LipolPsBlock};
use crate::local_bb::misc::{clamp01, clamp1bp, db_to_amp_unbound, set_extend_range};
use crate::local_bb::waveshapers::{ws_state_reset, WsState, WsTables, WsType};

pub const WS_PRELOWCUT: usize = 0;
pub const WS_PREHIGHCUT: usize = 1;
pub const WS_SHAPER: usize = 2;
pub const WS_BIAS: usize = 3;
pub const WS_DRIVE: usize = 4;
pub const WS_POSTLOWCUT: usize = 5;
pub const WS_POSTHIGHCUT: usize = 6;
pub const WS_POSTBOOST: usize = 7;
pub const WS_MIX: usize = 8;

pub struct WaveShaperEffect {
    last_shape: WsType,
    wss: WsState,
    halfband_out: HalfRateFilter,
    halfband_in: HalfRateFilter,
    lp_pre: BiquadFilter,
    hp_pre: BiquadFilter,
    lp_post: BiquadFilter,
    hp_post: BiquadFilter,
    mix: LipolPsBlock,
    boost: LipolPsBlock,
    drive: Lag<true>,
    bias: Lag<true>,
    tables: Box<WsTables>,
    ringout: i32,
    pending_init: bool,
}

impl WaveShaperEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            last_shape: WsType::none,
            wss: Default::default(),
            halfband_out: HalfRateFilter::new(6, true),
            halfband_in: HalfRateFilter::new(6, true),
            lp_pre: BiquadFilter::new(),
            hp_pre: BiquadFilter::new(),
            lp_post: BiquadFilter::new(),
            hp_post: BiquadFilter::new(),
            mix: LipolPsBlock::new(),
            boost: LipolPsBlock::new(),
            drive: Lag::default(),
            bias: Lag::default(),
            tables: WsTables::new_boxed(),
            ringout: 0,
            pending_init: false,
        };
        s.mix.set_blocksize(BLOCK_SIZE);
        s.boost.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        if !init {
            return;
        }
        let s = ctx.storage;
        let fx = &ctx.fx;
        self.halfband_out.reset();
        self.halfband_in.reset();
        self.lp_pre.suspend();
        self.hp_pre.suspend();
        self.lp_post.suspend();
        self.hp_post.suspend();

        let om = self.hp_pre.calc_omega(s, fx.f(WS_PRELOWCUT) as f64 / 12.0);
        self.hp_pre.coeff_hp(om, 0.707);
        self.hp_pre.coeff_instantize();
        let om = self.lp_pre.calc_omega(s, fx.f(WS_PREHIGHCUT) as f64 / 12.0);
        self.lp_pre.coeff_lp2b(om, 0.707);
        self.lp_pre.coeff_instantize();
        let om = self.hp_pre.calc_omega(s, fx.f(WS_POSTLOWCUT) as f64 / 12.0);
        self.hp_post.coeff_hp(om, 0.707);
        self.hp_post.coeff_instantize();
        let om = self
            .lp_post
            .calc_omega(s, fx.f(WS_POSTHIGHCUT) as f64 / 12.0);
        self.lp_post.coeff_lp2b(om, 0.707);
        self.lp_post.coeff_instantize();

        self.mix.instantize();
        self.boost.instantize();

        self.drive
            .new_value(db_to_amp(fx.p(WS_DRIVE).get_extended(fx.p(WS_DRIVE).val.f)));
        self.bias.new_value(clamp1bp(fx.f(WS_BIAS)));
        self.bias.instantize();
        self.drive.instantize();
    }
}

impl Effect for WaveShaperEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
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
        self.mix.set_target_smoothed(clamp01(fx.f(WS_MIX)));
        self.boost.set_target_smoothed(db_to_amp_unbound(
            fx.p(WS_POSTBOOST).get_extended(fx.p(WS_POSTBOOST).val.f),
        ));

        // The halfband network attenuates the input before the shaper, which matters for
        // waveshapers. Compensate for the scale factor and for the halfband drop so that the
        // FX shaper matches the filter-bank shaper at the same drive.
        let scalef = 3.0f32;
        let oscalef = 1.0f32 / 3.0;
        let hbf_comp = 2.0f32;

        let x = scalef * fx.p(WS_DRIVE).get_extended(fx.p(WS_DRIVE).val.f);
        let dnv = db_to_amp_unbound(x);
        self.drive.new_value(dnv);
        self.bias.new_value(clamp1bp(fx.f(WS_BIAS)));

        let mut wet_l = *data_l;
        let mut wet_r = *data_r;

        let om = self.hp_pre.calc_omega(s, fx.f(WS_PRELOWCUT) as f64 / 12.0);
        self.hp_pre.coeff_hp(om, 0.707);
        let om = self.lp_pre.calc_omega(s, fx.f(WS_PREHIGHCUT) as f64 / 12.0);
        self.lp_pre.coeff_lp2b(om, 0.707);

        if !fx.p(WS_PREHIGHCUT).deactivated {
            self.lp_pre.process_block(&mut wet_l, &mut wet_r);
        }
        if !fx.p(WS_PRELOWCUT).deactivated {
            self.hp_pre.process_block(&mut wet_l, &mut wet_r);
        }

        let new_shape = WsType::from_i32(fx.i(WS_SHAPER));
        if new_shape != self.last_shape {
            self.last_shape = new_shape;
            // initializeWaveshaperRegister zeroes R; init = all ones
            ws_state_reset(&mut self.wss);
        }

        let mut os_l = [0.0f32; BLOCK_SIZE_OS];
        let mut os_r = [0.0f32; BLOCK_SIZE_OS];
        self.halfband_in
            .process_block_u2(&wet_l, &wet_r, &mut os_l, &mut os_r, BLOCK_SIZE_OS);

        if self.last_shape != WsType::none {
            for i in 0..BLOCK_SIZE_OS {
                let din = [
                    hbf_comp * scalef * os_l[i] + self.bias.v,
                    hbf_comp * scalef * os_r[i] + self.bias.v,
                    0.0,
                    0.0,
                ];
                let res =
                    self.tables
                        .shape4(self.last_shape, &mut self.wss, din, [self.drive.v; 4]);
                os_l[i] = res[0] * oscalef;
                os_r[i] = res[1] * oscalef;
                self.bias.process();
                self.drive.process();
            }
        }

        self.halfband_out
            .process_block_d2(&mut os_l, &mut os_r, BLOCK_SIZE_OS);
        wet_l.copy_from_slice(&os_l[..BLOCK_SIZE]);
        wet_r.copy_from_slice(&os_r[..BLOCK_SIZE]);

        // upstream computes both post omegas from hpPre / lpPre (same storage, same result)
        let om = self.hp_pre.calc_omega(s, fx.f(WS_POSTLOWCUT) as f64 / 12.0);
        self.hp_post.coeff_hp(om, 0.707);
        let om = self
            .lp_pre
            .calc_omega(s, fx.f(WS_POSTHIGHCUT) as f64 / 12.0);
        self.lp_post.coeff_lp2b(om, 0.707);

        if !fx.p(WS_POSTHIGHCUT).deactivated {
            self.lp_post.process_block(&mut wet_l, &mut wet_r);
        }
        if !fx.p(WS_POSTLOWCUT).deactivated {
            self.hp_post.process_block(&mut wet_l, &mut wet_r);
        }

        self.boost.multiply_2_blocks(&mut wet_l, &mut wet_r);
        self.mix
            .fade_2_blocks_inplace(data_l, &wet_l, data_r, &wet_r);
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

impl EffectStatics for WaveShaperEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[WS_PRELOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[WS_PREHIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        // upstream also attaches a WaveShaperSelectorMapper (UI menu grouping) here
        p[WS_SHAPER].set_type_with_label(Ct::wstype, "Shape");
        p[WS_BIAS].set_type_with_label(Ct::percent_bipolar, "Bias");
        p[WS_DRIVE].set_type_with_label(Ct::decibel_narrow_short_extendable, "Drive");
        p[WS_POSTLOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[WS_POSTHIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[WS_POSTBOOST].set_type_with_label(Ct::decibel_narrow_short_extendable, "Gain");
        p[WS_MIX].set_type_with_label(Ct::percent, "Mix");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[WS_PRELOWCUT].val.f = p[WS_PRELOWCUT].val_min.f;
        p[WS_PRELOWCUT].deactivated = true;
        p[WS_PREHIGHCUT].val.f = p[WS_PREHIGHCUT].val_max.f;
        p[WS_PREHIGHCUT].deactivated = true;
        p[WS_SHAPER].val.i = 0;
        p[WS_BIAS].val.f = 0.0;
        p[WS_DRIVE].val.f = p[WS_DRIVE].val_default.f;
        p[WS_DRIVE].extend_range = false;
        p[WS_POSTLOWCUT].val.f = p[WS_POSTLOWCUT].val_min.f;
        p[WS_POSTLOWCUT].deactivated = false;
        p[WS_POSTHIGHCUT].val.f = p[WS_POSTHIGHCUT].val_max.f;
        p[WS_POSTHIGHCUT].deactivated = false;
        p[WS_POSTBOOST].val.f = p[WS_DRIVE].val_default.f;
        p[WS_POSTBOOST].extend_range = false;
        p[WS_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev < 27 {
            set_extend_range(&mut p[WS_DRIVE], false);
            set_extend_range(&mut p[WS_POSTBOOST], false);
        }
    }
}
