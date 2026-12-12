// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/ConditionerEffect.{h,cpp}`.
//! Copyright the Surge Synth Team; Vember Audio / Claes Johanson (pre-2018).
//!
//! Parameter groups: EQ (0-1), Stereo (2, 3, 8), Limiter (4-6), Output (7).
//! VU meters (`vu`): 0 = input stereo, 1 = gain reduction, 2 = output stereo.

use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::biquad::BiquadFilter;
use crate::local_bb::lipol::LipolPsBlock;
use crate::local_bb::misc::{block_abs_max, clamp1bp, decode_ms, encode_ms};

pub const COND_BASS: usize = 0;
pub const COND_TREBLE: usize = 1;
pub const COND_WIDTH: usize = 2;
pub const COND_BALANCE: usize = 3;
pub const COND_THRESHOLD: usize = 4;
pub const COND_ATTACK: usize = 5;
pub const COND_RELEASE: usize = 6;
pub const COND_GAIN: usize = 7;
pub const COND_HPWIDTH: usize = 8;

const LOOKAHEAD_BITS: usize = 7;
const LOOKAHEAD: usize = 1 << 7;

pub struct ConditionerEffect {
    amp_l: LipolPsBlock,
    amp_r: LipolPsBlock,
    width: LipolPsBlock,
    postamp: LipolPsBlock,
    /// Stereo VU pairs (upstream `vu[3][2]`).
    pub vu: [[f32; 2]; 3],
    band1: BiquadFilter,
    band2: BiquadFilter,
    hp: BiquadFilter,
    lamax: [f32; LOOKAHEAD << 1],
    delayed: [[f32; LOOKAHEAD]; 2],
    bufpos: usize,
    filtered_lamax: f32,
    filtered_lamax2: f32,
    gain: f32,
    ringout: i32,
    pending_init: bool,
}

impl ConditionerEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            amp_l: LipolPsBlock::new(),
            amp_r: LipolPsBlock::new(),
            width: LipolPsBlock::new(),
            postamp: LipolPsBlock::new(),
            vu: [[0.0; 2]; 3],
            band1: BiquadFilter::new(),
            band2: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            lamax: [0.0; LOOKAHEAD << 1],
            delayed: [[0.0; LOOKAHEAD]; 2],
            bufpos: 0,
            filtered_lamax: 1.0,
            filtered_lamax2: 1.0,
            gain: 1.0,
            ringout: 0,
            pending_init: false,
        };
        s.amp_l.set_blocksize(BLOCK_SIZE);
        s.amp_r.set_blocksize(BLOCK_SIZE);
        s.width.set_blocksize(BLOCK_SIZE);
        s.postamp.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx) {
        let s = ctx.storage;
        let fx = &ctx.fx;
        let om = self.band1.calc_omega(s, -2.5);
        self.band1.coeff_peak_eq(s, om, 2.0, fx.f(COND_BASS) as f64);
        let om = self.band2.calc_omega(s, 4.75);
        self.band2
            .coeff_peak_eq(s, om, 2.0, fx.f(COND_TREBLE) as f64);
        let om = self.hp.calc_omega(s, fx.f(COND_HPWIDTH) as f64 / 12.0);
        self.hp.coeff_hp(om, 0.4);
    }

    fn rates(ctx: &FxCtx) -> (f32, f32) {
        let am = 1.0 + 0.9 * ctx.fx.f(COND_ATTACK);
        let rm = 1.0 + 0.9 * ctx.fx.f(COND_RELEASE);
        (0.001 * am * am, 0.0001 * rm * rm)
    }

    fn vu_falloff(&mut self, a: f32) {
        self.vu[0][0] = (a * self.vu[0][0]).min(8.0);
        self.vu[0][1] = (a * self.vu[0][1]).min(8.0);
        self.vu[2][0] = (a * self.vu[2][0]).min(8.0);
        self.vu[2][1] = (a * self.vu[2][1]).min(8.0);
    }
}

impl Effect for ConditionerEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.band1.suspend();
        self.band2.suspend();
        self.hp.suspend();
        self.setvars(ctx);
        self.bufpos = 0;
        self.filtered_lamax = 1.0;
        self.filtered_lamax2 = 1.0;
        self.gain = 1.0;
        self.lamax = [0.0; LOOKAHEAD << 1];
        self.delayed = [[0.0; LOOKAHEAD]; 2];
        self.vu = [[0.0, 0.0], [1.0, 0.0], [0.0, 0.0]];
    }

    fn process_only_control(&mut self, ctx: &FxCtx) {
        if self.pending_init {
            self.pending_init = false;
            self.init(ctx);
        }
        let (attack, release) = Self::rates(ctx);
        self.vu_falloff(ctx.storage.vu_falloff);
        for _ in 0..BLOCK_SIZE {
            self.filtered_lamax = (1.0 - attack) * self.filtered_lamax + attack;
            self.filtered_lamax2 =
                (1.0 - release) * self.filtered_lamax2 + release * self.filtered_lamax;
            if self.filtered_lamax > self.filtered_lamax2 {
                self.filtered_lamax2 = self.filtered_lamax;
            }
            self.gain = 1.0 / self.filtered_lamax2;
        }
        self.vu[1][0] = self.gain;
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
        let (attack, release) = Self::rates(ctx);
        self.vu_falloff(s.vu_falloff);

        self.setvars(ctx);

        if !fx.p(COND_BASS).deactivated {
            self.band1.process_block(data_l, data_r);
        }
        if !fx.p(COND_TREBLE).deactivated {
            self.band2.process_block(data_l, data_r);
        }

        let pregain = s.db_to_linear(-fx.f(COND_THRESHOLD));
        self.amp_l
            .set_target_smoothed(pregain * 0.5 * clamp1bp(1.0 - fx.f(COND_BALANCE)));
        self.amp_r
            .set_target_smoothed(pregain * 0.5 * clamp1bp(1.0 + fx.f(COND_BALANCE)));
        self.width.set_target_smoothed(clamp1bp(fx.f(COND_WIDTH)));
        self.postamp
            .set_target_smoothed(s.db_to_linear(fx.f(COND_GAIN)));

        let mut m = [0.0f32; BLOCK_SIZE];
        let mut sd = [0.0f32; BLOCK_SIZE];
        encode_ms(data_l, data_r, &mut m, &mut sd);
        if !fx.p(COND_HPWIDTH).deactivated {
            self.hp.process_block_mono(&mut sd);
        }
        self.width.multiply_block(&mut sd);
        decode_ms(&m, &sd, data_l, data_r);
        self.amp_l.multiply_block(data_l);
        self.amp_r.multiply_block(data_r);

        self.vu[0][0] = self.vu[0][0].max(block_abs_max(data_l));
        self.vu[0][1] = self.vu[0][1].max(block_abs_max(data_r));

        for k in 0..BLOCK_SIZE {
            let d_l = self.delayed[0][self.bufpos];
            let d_r = self.delayed[1][self.bufpos];

            let mut la = self.lamax[LOOKAHEAD - 2];
            la = (2.0 * la).sqrt(); // RMS test
            la = la.max(1.0);
            self.filtered_lamax = (1.0 - attack) * self.filtered_lamax + attack * la;
            self.filtered_lamax2 =
                (1.0 - release) * self.filtered_lamax2 + release * self.filtered_lamax;
            if self.filtered_lamax > self.filtered_lamax2 {
                self.filtered_lamax2 = self.filtered_lamax;
            }
            // upstream: mech::rcp (approximate reciprocal); exact here
            self.gain = 1.0 / self.filtered_lamax2;

            self.delayed[0][self.bufpos] = data_l[k];
            self.delayed[1][self.bufpos] = data_r[k];

            let v = data_l[k].abs().max(data_r[k].abs());
            self.lamax[self.bufpos] = v * v; // RMS

            let mut of = 0usize;
            for i in 0..LOOKAHEAD_BITS {
                let nextof = of + (LOOKAHEAD >> i);
                self.lamax[nextof + (self.bufpos >> (i + 1))] = self.lamax[of + (self.bufpos >> i)]
                    .max(self.lamax[of + ((self.bufpos >> i) ^ 0x1)]);
                of = nextof;
            }
            data_l[k] = self.gain * d_l;
            data_r[k] = self.gain * d_r;
            self.bufpos = (self.bufpos + 1) & (LOOKAHEAD - 1);
        }

        self.postamp.multiply_2_blocks(data_l, data_r);
        self.vu[1][0] = self.gain;
        self.vu[2][0] = self.vu[2][0].max(block_abs_max(data_l));
        self.vu[2][1] = self.vu[2][1].max(block_abs_max(data_r));
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn get_ringout_decay(&self) -> i32 {
        100
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for ConditionerEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[COND_BASS].set_type_with_label(Ct::decibel_extra_narrow_deactivatable, "Bass");
        p[COND_TREBLE].set_type_with_label(Ct::decibel_extra_narrow_deactivatable, "Treble");
        p[COND_WIDTH].set_type_with_label(Ct::percent_bipolar, "Width");
        p[COND_HPWIDTH].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Side Low Cut");
        p[COND_BALANCE].set_type_with_label(Ct::percent_bipolar, "Balance");
        p[COND_THRESHOLD].set_type_with_label(Ct::decibel_attenuation, "Threshold");
        p[COND_ATTACK].set_type_with_label(Ct::percent_bipolar, "Attack Rate");
        p[COND_RELEASE].set_type_with_label(Ct::percent_bipolar, "Release Rate");
        p[COND_GAIN].set_type_with_label(Ct::decibel_attenuation, "Gain");
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[COND_BASS].deactivated = false;
        p[COND_TREBLE].deactivated = false;
        p[COND_HPWIDTH].val.f = -60.0;
        p[COND_HPWIDTH].deactivated = true;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 15 {
            p[COND_BASS].deactivated = false;
            p[COND_TREBLE].deactivated = false;
        }
        if srev <= 16 {
            p[COND_HPWIDTH].val.f = -60.0;
            p[COND_HPWIDTH].deactivated = true;
        }
    }
}
