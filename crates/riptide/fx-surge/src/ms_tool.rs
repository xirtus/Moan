// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/MSToolEffect.{h,cpp}`.
//! Copyright the Surge Synth Team.
//!
//! Parameter groups: Options (0), Mid Filter (1-4), Side Filter (5-8), Output (9-11).
//! Dynamic deactivation (UI only): Frequency follows the band's Gain `deactivated` flag; see
//! [`MSToolEffect::dynamic_deactivation_driver`].

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx, SLOWRATE};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::{clamp1bp, decode_ms, encode_ms};

pub const MSTL_MATRIX: usize = 0;
pub const MSTL_HPM: usize = 1;
pub const MSTL_PQM: usize = 2;
pub const MSTL_FREQM: usize = 3;
pub const MSTL_LPM: usize = 4;
pub const MSTL_HPS: usize = 5;
pub const MSTL_PQS: usize = 6;
pub const MSTL_FREQS: usize = 7;
pub const MSTL_LPS: usize = 8;
pub const MSTL_MGAIN: usize = 9;
pub const MSTL_SGAIN: usize = 10;
pub const MSTL_OUTGAIN: usize = 11;

pub struct MSToolEffect {
    amp_m: LipolPsBlock,
    amp_s: LipolPsBlock,
    #[allow(dead_code)]
    width: LipolPsBlock,
    postamp_l: LipolPsBlock,
    postamp_r: LipolPsBlock,
    hpm: BiquadFilter,
    hps: BiquadFilter,
    lpm: BiquadFilter,
    lps: BiquadFilter,
    bandm: BiquadFilter,
    bands: BiquadFilter,
    ringout: i32,
    pending_init: bool,
}

impl MSToolEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            amp_m: LipolPsBlock::new(),
            amp_s: LipolPsBlock::new(),
            width: LipolPsBlock::new(),
            postamp_l: LipolPsBlock::new(),
            postamp_r: LipolPsBlock::new(),
            hpm: BiquadFilter::new(),
            hps: BiquadFilter::new(),
            lpm: BiquadFilter::new(),
            lps: BiquadFilter::new(),
            bandm: BiquadFilter::new(),
            bands: BiquadFilter::new(),
            ringout: 0,
            pending_init: false,
        };
        s.amp_m.set_blocksize(BLOCK_SIZE);
        s.amp_s.set_blocksize(BLOCK_SIZE);
        s.postamp_l.set_blocksize(BLOCK_SIZE);
        s.postamp_r.set_blocksize(BLOCK_SIZE);
        for b in [
            &mut s.hpm,
            &mut s.bandm,
            &mut s.lpm,
            &mut s.hps,
            &mut s.bands,
            &mut s.lps,
        ] {
            b.set_block_size(BLOCK_SIZE * SLOWRATE);
        }
        s
    }

    /// The parameter whose `deactivated` flag greys out `idx` (upstream `MidSideDeactivator`).
    pub fn dynamic_deactivation_driver(idx: usize) -> Option<usize> {
        match idx {
            MSTL_FREQM => Some(MSTL_PQM),
            MSTL_FREQS => Some(MSTL_PQS),
            _ => None,
        }
    }

    fn setvars(&mut self, ctx: &FxCtx, init: bool) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        if init {
            let om = self
                .bandm
                .calc_omega(s, (fx.f(MSTL_FREQM) * (1.0 / 12.0)) as f64);
            self.bandm.coeff_peak_eq(s, om, 1.0, 1.0);
            let om = self
                .bands
                .calc_omega(s, (fx.f(MSTL_FREQS) * (1.0 / 12.0)) as f64);
            self.bands.coeff_peak_eq(s, om, 1.0, 1.0);
            for b in [
                &mut self.hpm,
                &mut self.bandm,
                &mut self.lpm,
                &mut self.hps,
                &mut self.bands,
                &mut self.lps,
            ] {
                b.coeff_instantize();
            }
            self.amp_m.set_target(1.0);
            self.amp_s.set_target(1.0);
            self.postamp_l.set_target(-1.0);
            self.postamp_r.set_target(1.0);
            self.amp_m.instantize();
            self.amp_s.instantize();
            self.postamp_l.instantize();
            self.postamp_r.instantize();
        } else {
            let om = self.hpm.calc_omega(s, fx.f(MSTL_HPM) as f64 / 12.0);
            self.hpm.coeff_hp(om, 0.4);
            let om = self
                .bandm
                .calc_omega(s, (fx.f(MSTL_FREQM) * (1.0 / 12.0)) as f64);
            self.bandm.coeff_peak_eq(s, om, 1.0, fx.f(MSTL_PQM) as f64);
            let om = self.lpm.calc_omega(s, fx.f(MSTL_LPM) as f64 / 12.0);
            self.lpm.coeff_lp(om, 0.4);
            let om = self.hps.calc_omega(s, fx.f(MSTL_HPS) as f64 / 12.0);
            self.hps.coeff_hp(om, 0.4);
            let om = self
                .bands
                .calc_omega(s, (fx.f(MSTL_FREQS) * (1.0 / 12.0)) as f64);
            self.bands.coeff_peak_eq(s, om, 1.0, fx.f(MSTL_PQS) as f64);
            let om = self.lps.calc_omega(s, fx.f(MSTL_LPS) as f64 / 12.0);
            self.lps.coeff_lp(om, 0.4);
        }
    }
}

impl Effect for MSToolEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
        for b in [
            &mut self.hpm,
            &mut self.bandm,
            &mut self.lpm,
            &mut self.hps,
            &mut self.bands,
            &mut self.lps,
        ] {
            b.suspend();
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
        self.setvars(ctx, false);
        let s = ctx.storage;
        let fx = &ctx.fx;

        self.amp_m
            .set_target_smoothed(s.db_to_linear(fx.f(MSTL_MGAIN)));
        self.amp_s
            .set_target_smoothed(s.db_to_linear(fx.f(MSTL_SGAIN)));
        self.postamp_l
            .set_target_smoothed(clamp1bp(1.0 - fx.f(MSTL_OUTGAIN)));
        self.postamp_r
            .set_target_smoothed(clamp1bp(1.0 + fx.f(MSTL_OUTGAIN)));

        let mut m = [0.0f32; BLOCK_SIZE];
        let mut sd = [0.0f32; BLOCK_SIZE];
        let io = fx.i(MSTL_MATRIX);
        match io {
            0 | 1 => encode_ms(data_l, data_r, &mut m, &mut sd),
            2 => {
                m = *data_l;
                sd = *data_r;
            }
            _ => {}
        }

        if !fx.p(MSTL_HPM).deactivated {
            self.hpm.process_block_mono(&mut m);
        }
        if !fx.p(MSTL_PQM).deactivated {
            self.bandm.process_block_mono(&mut m);
        }
        if !fx.p(MSTL_LPM).deactivated {
            self.lpm.process_block_mono(&mut m);
        }
        if !fx.p(MSTL_HPS).deactivated {
            self.hps.process_block_mono(&mut sd);
        }
        if !fx.p(MSTL_PQS).deactivated {
            self.bands.process_block_mono(&mut sd);
        }
        if !fx.p(MSTL_LPS).deactivated {
            self.lps.process_block_mono(&mut sd);
        }

        self.amp_m.multiply_block(&mut m);
        self.amp_s.multiply_block(&mut sd);

        match io {
            0 | 2 => decode_ms(&m, &sd, data_l, data_r),
            1 => {
                *data_l = m;
                *data_r = sd;
            }
            _ => {}
        }

        self.postamp_l.multiply_block(data_l);
        self.postamp_r.multiply_block(data_r);
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for MSToolEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[MSTL_MATRIX].set_type_with_label(Ct::mscodec, "Matrix");
        p[MSTL_HPM].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[MSTL_PQM].set_type_with_label(Ct::decibel_narrow_deactivatable, "Gain");
        p[MSTL_FREQM].set_type_with_label(Ct::freq_audible, "Frequency");
        p[MSTL_LPM].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[MSTL_HPS].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[MSTL_PQS].set_type_with_label(Ct::decibel_narrow_deactivatable, "Gain");
        p[MSTL_FREQS].set_type_with_label(Ct::freq_audible, "Frequency");
        p[MSTL_LPS].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[MSTL_MGAIN].set_type_with_label(Ct::decibel_attenuation_plus12, "Mid Gain");
        p[MSTL_SGAIN].set_type_with_label(Ct::decibel_attenuation_plus12, "Side Gain");
        p[MSTL_OUTGAIN].set_type_with_label(Ct::percent_bipolar_stereo, "Balance");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[MSTL_MATRIX].val.i = 0;
        p[MSTL_HPM].val.f = -60.0;
        p[MSTL_HPM].deactivated = true;
        p[MSTL_PQM].val.f = 0.0;
        p[MSTL_PQM].deactivated = true;
        p[MSTL_FREQM].val.f = -6.63049;
        p[MSTL_LPM].val.f = 70.0;
        p[MSTL_LPM].deactivated = true;
        p[MSTL_HPS].val.f = -60.0;
        p[MSTL_HPS].deactivated = true;
        p[MSTL_PQS].val.f = 0.0;
        p[MSTL_PQS].deactivated = true;
        p[MSTL_FREQS].val.f = 50.2131;
        p[MSTL_LPS].val.f = 70.0;
        p[MSTL_LPS].deactivated = true;
        p[MSTL_MGAIN].val.f = 0.0;
        p[MSTL_SGAIN].val.f = 0.0;
        p[MSTL_OUTGAIN].val.f = 0.0;
    }

    // Upstream handleStreamingMismatches is an empty `<= 17` block.
}
