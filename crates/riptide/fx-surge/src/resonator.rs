// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/ResonatorEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Band 1 (0-2), Band 2 (3-5), Band 3 (6-8), Output (9-11).

use alloc::boxed::Box;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, SLOWRATE_M1};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::filter_coeff::{CoeffKind, FilterCoefficientMaker, N_FILTER_REGISTERS};
use crate::local_bb::halfrate::HalfRateFilter;
use crate::local_bb::lipol::{Lag, LipolPsBlock};
use crate::local_bb::misc::clamp1bp;
use crate::local_bb::waveshapers::{WsTables, WsType};

pub const RESONATOR_FREQ1: usize = 0;
pub const RESONATOR_RES1: usize = 1;
pub const RESONATOR_GAIN1: usize = 2;
pub const RESONATOR_MODE: usize = 9;
pub const RESONATOR_GAIN: usize = 10;
pub const RESONATOR_MIX: usize = 11;

/// `resonator_modes`
pub const RM_LOWPASS: i32 = 0;
pub const RM_BANDPASS: i32 = 1;
pub const RM_BANDPASS_N: i32 = 2;
pub const RM_HIGHPASS: i32 = 3;

pub struct ResonatorEffect {
    gain: LipolPsBlock,
    mix: LipolPsBlock,
    halfband_out: HalfRateFilter,
    halfband_in: HalfRateFilter,
    coeff: [[FilterCoefficientMaker; 2]; 3],
    cutoff: [Lag<true>; 3],
    resonance: [Lag<true>; 3],
    band_gain: [Lag<true>; 3],
    reg: [[[f32; N_FILTER_REGISTERS]; 2]; 3],
    bi: usize,
    tables: Box<WsTables>,
    ringout: i32,
    pending_init: bool,
}

impl ResonatorEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            gain: LipolPsBlock::new(),
            mix: LipolPsBlock::new(),
            halfband_out: HalfRateFilter::new(6, true),
            halfband_in: HalfRateFilter::new(6, true),
            coeff: Default::default(),
            cutoff: [Lag::default(); 3],
            resonance: [Lag::default(); 3],
            band_gain: [Lag::default(); 3],
            reg: [[[0.0; N_FILTER_REGISTERS]; 2]; 3],
            bi: 0,
            tables: WsTables::new_boxed(),
            ringout: 0,
            pending_init: false,
        };
        s.gain.set_blocksize(BLOCK_SIZE);
        s.mix.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let fx = &ctx.fx;
        if init {
            for i in 0..3 {
                self.cutoff[i].instantize();
                self.resonance[i].instantize();
                self.band_gain[i].instantize();
            }
            self.gain.set_target(1.0);
            self.mix.set_target(1.0);
            self.gain.instantize();
            self.mix.instantize();
            self.halfband_out.reset();
            self.halfband_in.reset();
        } else {
            for i in 0..3 {
                let f = RESONATOR_FREQ1 + i * 3;
                let r = RESONATOR_RES1 + i * 3;
                self.cutoff[i].new_value(fx.p(f).get_extended(fx.f(f)));
                self.resonance[i].new_value(fx.p(r).get_extended(fx.f(r)));
                self.band_gain[i].new_value(amp_to_linear(fx.f(RESONATOR_GAIN1 + i * 3)));
            }
        }
    }
}

impl Effect for ResonatorEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.sample_rate_reset(ctx);
        self.setvars(ctx, true);
        self.bi = 0;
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
        if self.bi == 0 {
            self.setvars(ctx, false);
        }
        self.bi = (self.bi + 1) & SLOWRATE_M1;

        let mut os_l = [0.0f32; BLOCK_SIZE_OS];
        let mut os_r = [0.0f32; BLOCK_SIZE_OS];
        self.halfband_in
            .process_block_u2(data_l, data_r, &mut os_l, &mut os_r, BLOCK_SIZE_OS);

        let which_model = fx.i(RESONATOR_MODE);
        let kind = match which_model {
            RM_LOWPASS => CoeffKind::Lp12Driven,
            RM_BANDPASS | RM_BANDPASS_N => CoeffKind::Bp12LegacyDriven,
            RM_HIGHPASS => CoeffKind::Hp12Driven,
            _ => CoeffKind::None,
        };
        let rescomp = [0.75f32, 0.9, 0.9, 0.75]; // prevent self-oscillation
        let rc = rescomp[which_model.clamp(0, 3) as usize];

        for i in 0..3 {
            let fp = fx.p(RESONATOR_FREQ1 + i * 3);
            let rp = fx.p(RESONATOR_RES1 + i * 3);
            let boundcutoff = limit_range(
                fp.get_extended(fx.f(RESONATOR_FREQ1 + i * 3)),
                fp.val_min.f,
                fp.val_max.f,
            );
            let resval = if rp.extend_range {
                fx.f(RESONATOR_RES1 + i * 3)
            } else {
                limit_range(fx.f(RESONATOR_RES1 + i * 3), rp.val_min.f, rp.val_max.f)
            };
            self.cutoff[i].new_value(boundcutoff);
            self.resonance[i].new_value(resval);
            self.band_gain[i].new_value(amp_to_linear(fx.f(RESONATOR_GAIN1 + i * 3)));
        }

        for e in 0..3 {
            for c in 0..2 {
                self.coeff[e][c].make_coeffs(
                    self.cutoff[e].v,
                    self.resonance[e].v * rc,
                    kind,
                    s,
                    true,
                );
            }
        }

        for sidx in 0..BLOCK_SIZE_OS {
            // preprocess audio in through asymmetric waveshaper
            // this mimics Polymoog's power supply which only operated on positive rails
            os_l[sidx] = self.tables.lookup(WsType::asym, os_l[sidx]);
            os_r[sidx] = self.tables.lookup(WsType::asym, os_r[sidx]);

            let mut tl = [0.0f32; 3];
            let mut tr = [0.0f32; 3];
            for e in 0..3 {
                if kind != CoeffKind::None {
                    tl[e] = self.coeff[e][0].iir12cfc(&mut self.reg[e][0], os_l[sidx]);
                    tr[e] = self.coeff[e][1].iir12cfc(&mut self.reg[e][1], os_r[sidx]);
                } else {
                    tl[e] = os_l[sidx];
                    tr[e] = os_r[sidx];
                }
            }

            let mut mixl = 0.0f32;
            let mut mixr = 0.0f32;
            for i in 0..3 {
                if which_model == 2 && i == 1 {
                    mixl -= tl[i] * self.band_gain[i].v;
                    mixr -= tr[i] * self.band_gain[i].v;
                } else {
                    mixl += tl[i] * self.band_gain[i].v;
                    mixr += tr[i] * self.band_gain[i].v;
                }
                // soft-clip output for good measure
                mixl = self.tables.lookup(WsType::soft, mixl);
                mixr = self.tables.lookup(WsType::soft, mixr);
                // lag class only works at BLOCK_SIZE time, so call process every other sample
                if sidx % 2 == 0 {
                    self.cutoff[i].process();
                    self.resonance[i].process();
                    self.band_gain[i].process();
                }
            }
            os_l[sidx] = mixl;
            os_r[sidx] = mixr;
        }

        self.halfband_out
            .process_block_d2(&mut os_l, &mut os_r, BLOCK_SIZE_OS);
        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        l.copy_from_slice(&os_l[..BLOCK_SIZE]);
        r.copy_from_slice(&os_r[..BLOCK_SIZE]);

        self.gain
            .set_target_smoothed(db_to_linear(fx.f(RESONATOR_GAIN)));
        self.gain.multiply_2_blocks(&mut l, &mut r);
        self.mix.set_target_smoothed(clamp1bp(fx.f(RESONATOR_MIX)));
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

impl EffectStatics for ResonatorEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        let bands = [
            Ct::freq_reson_band1,
            Ct::freq_reson_band2,
            Ct::freq_reson_band3,
        ];
        let names = [
            ["Frequency 1", "Resonance 1", "Gain 1"],
            ["Frequency 2", "Resonance 2", "Gain 2"],
            ["Frequency 3", "Resonance 3", "Gain 3"],
        ];
        for i in 0..3 {
            p[RESONATOR_FREQ1 + i * 3].set_type_with_label(bands[i], names[i][0]);
            p[RESONATOR_RES1 + i * 3].set_type_with_label(Ct::reson_res_extendable, names[i][1]);
            p[RESONATOR_RES1 + i * 3].val_default.f = 0.75;
            p[RESONATOR_GAIN1 + i * 3].set_type_with_label(Ct::amplitude, names[i][2]);
            p[RESONATOR_GAIN1 + i * 3].val_default.f = 0.7937005;
        }
        p[RESONATOR_MODE].set_type_with_label(Ct::reson_mode, "Mode");
        p[RESONATOR_GAIN].set_type_with_label(Ct::decibel, "Gain");
        p[RESONATOR_MIX].set_type_with_label(Ct::percent, "Mix");
        p[RESONATOR_MIX].val_default.f = 1.0;
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        let freqs = [-18.6305f32, 8.038216, 35.90135]; // 150 Hz, 700 Hz, 3500 Hz
        for i in 0..3 {
            p[RESONATOR_FREQ1 + i * 3].val.f = freqs[i];
            p[RESONATOR_RES1 + i * 3].val.f = 0.75;
            p[RESONATOR_GAIN1 + i * 3].val.f = 0.7937005; // -6 dB on the dot
        }
        p[RESONATOR_MODE].val.i = 1;
        p[RESONATOR_GAIN].val.f = 0.0;
        p[RESONATOR_MIX].val.f = 1.0;
    }
}
